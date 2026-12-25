//! The local MCP server: `POST /mcp`, JSON-RPC 2.0, answered as JSON (MCP's Streamable HTTP transport without a
//! stream: every answer is one JSON object). A token allowed `read:mcp` is needed.
//!
//! Its tools are Ask's read-only lookups, made from `homefellow_core::lookups::LOOKUPS` as they are listed — a
//! lookup added there is a tool here with nothing more written — except those that need a scope of their own
//! ([`SCOPED_TOOLS`]: `address_book` needs `read:contacts` too, as `GET /api/v1/contacts` does), which a token
//! without it is neither shown nor may call. Each call runs `Store::lookup_without_private`, which caps its answer,
//! reads only the household's shared tables (never what's kept on one device only) and, the MCP client being
//! outside the household, leaves out what's private (to-dos, notes and lists marked so), as the REST API does.
//!
//! Methods: `initialize`, `ping`, `tools/list`, `tools/call`; notifications (no `id`, such as
//! `notifications/initialized`) are taken with `202` and no body.

use homefellow_core::lookups::{LookupDesc, LOOKUPS};
use serde_json::{json, Map, Value as Json};

use super::{authorize, ApiState};
use crate::config::ApiTokenConfig;
use crate::http::{Request, Response};
use crate::NodeError;

/// The protocol versions this server speaks, newest first.
pub const PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
/// What the server calls itself.
pub const SERVER_NAME: &str = "homefellow-home-hub";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const INTERNAL_ERROR: i64 = -32603;

/// The lookups that need a scope besides `read:mcp`, as the REST API's own reads of the same things do.
pub const SCOPED_TOOLS: &[(&str, &str)] = &[("address_book", "read:contacts")];

/// The scope a lookup needs besides `read:mcp`, if any.
fn needs(name: &str) -> Option<&'static str> {
    SCOPED_TOOLS
        .iter()
        .find(|(tool, _)| *tool == name)
        .map(|(_, scope)| *scope)
}

/// Whether `scopes` may call the lookup `name` (given `read:mcp`).
fn allowed(scopes: &[String], name: &str) -> bool {
    needs(name).is_none_or(|scope| scopes.iter().any(|s| s == scope))
}

/// The lookups a token with `scopes` is offered, in `LOOKUPS`' order.
fn offered(scopes: &[String]) -> impl Iterator<Item = &'static LookupDesc> + '_ {
    LOOKUPS.iter().filter(|l| allowed(scopes, l.name))
}

/// What the server tells a client it's for: the names of the lookups it's offered, like the tools themselves.
fn instructions(scopes: &[String]) -> String {
    let names: Vec<&str> = offered(scopes).map(|l| l.name).collect();
    format!(
        "Read-only lookups over one household's Homefellow: {}. Each answer is small and says what it \
         matched; nothing is changed.",
        names.join(", ")
    )
}

/// Answers `/mcp`.
pub fn route(state: &ApiState, req: &Request) -> Response {
    if req.method != "POST" {
        return Response::error(405, "MCP is spoken with POST").with("Allow", "POST");
    }
    let token = match authorize(state, req, "read:mcp") {
        Ok(t) => t,
        Err(r) => return r,
    };
    let message: Json = match serde_json::from_slice(&req.body) {
        Ok(m) => m,
        Err(_) => return reply(error(Json::Null, PARSE_ERROR, "that isn't JSON")),
    };
    let Json::Object(m) = message else {
        // Batches went out of MCP in 2025-06-18; one message at a time.
        return reply(error(
            Json::Null,
            INVALID_REQUEST,
            "send one JSON-RPC message, not a batch",
        ));
    };
    if m.get("jsonrpc").and_then(Json::as_str) != Some("2.0") {
        return reply(error(
            m.get("id").cloned().unwrap_or(Json::Null),
            INVALID_REQUEST,
            "jsonrpc must be \"2.0\"",
        ));
    }
    let Some(method) = m.get("method").and_then(Json::as_str) else {
        // A response or something else from the client: nothing to answer.
        return if m.contains_key("result") || m.contains_key("error") {
            Response::new(202, "application/json", Vec::new())
        } else {
            reply(error(
                m.get("id").cloned().unwrap_or(Json::Null),
                INVALID_REQUEST,
                "a request names its method",
            ))
        };
    };
    let Some(id) = m.get("id").cloned() else {
        // A notification: taken, never answered.
        return Response::new(202, "application/json", Vec::new());
    };
    if !(id.is_string() || id.is_number()) {
        return reply(error(
            Json::Null,
            INVALID_REQUEST,
            "an id is a string or a number",
        ));
    }
    let params = m.get("params").cloned().unwrap_or(Json::Null);
    let outcome = match method {
        "initialize" => Ok(initialize(&params, &token.scopes)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools(&token.scopes) })),
        "tools/call" => call(state, token, &params),
        other => Err((
            METHOD_NOT_FOUND,
            format!(
                "there's no method {:?}",
                other.chars().take(64).collect::<String>()
            ),
        )),
    };
    match outcome {
        Ok(result) => reply(json!({ "jsonrpc": "2.0", "id": id, "result": result })),
        Err((code, message)) => reply(error(id, code, &message)),
    }
}

fn reply(v: Json) -> Response {
    Response::new(
        200,
        "application/json",
        serde_json::to_vec(&v).unwrap_or_default(),
    )
}

fn error(id: Json, code: i64, message: &str) -> Json {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn initialize(params: &Json, scopes: &[String]) -> Json {
    let asked = params.get("protocolVersion").and_then(Json::as_str);
    let version = asked
        .filter(|v| PROTOCOL_VERSIONS.contains(v))
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": SERVER_NAME, "version": crate::VERSION },
        "instructions": instructions(scopes),
    })
}

/// One tool from one lookup, as described in `LOOKUPS`.
fn tool(l: &LookupDesc) -> Json {
    let mut properties = Map::new();
    for a in l.args {
        properties.insert(
            a.name.to_owned(),
            json!({ "type": "string", "description": a.description }),
        );
    }
    let required: Vec<&str> = l
        .args
        .iter()
        .filter(|a| a.required)
        .map(|a| a.name)
        .collect();
    json!({
        "name": l.name,
        "description": l.description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
        },
        "annotations": { "readOnlyHint": true, "openWorldHint": false },
    })
}

/// Every lookup a token with `scopes` is offered, as a tool.
pub fn tools(scopes: &[String]) -> Vec<Json> {
    offered(scopes).map(tool).collect()
}

fn call(state: &ApiState, token: &ApiTokenConfig, params: &Json) -> Result<Json, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Json::as_str)
        .ok_or((INVALID_PARAMS, "tools/call names its tool".to_owned()))?;
    if !LOOKUPS.iter().any(|l| l.name == name) {
        return Err((
            INVALID_PARAMS,
            format!(
                "there's no tool {:?}; there are {}",
                name.chars().take(64).collect::<String>(),
                offered(&token.scopes)
                    .map(|l| l.name)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    if let Some(scope) = needs(name).filter(|_| !allowed(&token.scopes, name)) {
        state.refused();
        return Err((
            INVALID_PARAMS,
            format!(
                "this token isn't allowed {scope}, which {name} needs; make one that is with \
                 `homefellow-node api-token`"
            ),
        ));
    }
    let arguments = match params.get("arguments") {
        None | Some(Json::Null) => Json::Object(Map::new()),
        Some(a @ Json::Object(_)) => a.clone(),
        Some(_) => return Err((INVALID_PARAMS, "arguments is an object".to_owned())),
    };
    if !state.ctx.joined() {
        return Ok(tool_error("the hub isn't part of a household yet"));
    }
    let today = state.ctx.today().map_err(internal)?;
    let answer = state
        .ctx
        .read(|s| {
            s.lookup_without_private(name, &arguments, today, &s.calendar_events())
                .map_err(|e| NodeError::Sync(e.into()))
        })
        .map_err(internal)?;
    Ok(json!({
        "content": [{ "type": "text", "text": answer.to_text() }],
        "isError": false,
    }))
}

fn tool_error(text: &str) -> Json {
    json!({ "content": [{ "type": "text", "text": text }], "isError": true })
}

fn internal(e: impl std::fmt::Display) -> (i64, String) {
    log_line!("warn", "MCP: {e}");
    (
        INTERNAL_ERROR,
        "the household couldn't be read just now".to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scopes(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn every_lookup_is_a_tool_with_its_arguments() {
        let tools = tools(&scopes(&["read:mcp", "read:contacts"]));
        assert_eq!(tools.len(), LOOKUPS.len());
        for (t, l) in tools.iter().zip(LOOKUPS) {
            assert_eq!(t["name"], l.name);
            assert_eq!(t["inputSchema"]["type"], "object");
            for a in l.args {
                assert_eq!(t["inputSchema"]["properties"][a.name]["type"], "string");
                let required = t["inputSchema"]["required"].as_array().unwrap();
                assert_eq!(required.contains(&json!(a.name)), a.required);
            }
        }
    }

    #[test]
    fn the_address_book_is_offered_only_with_read_contacts() {
        let names = |s: &[&str]| -> Vec<String> {
            tools(&scopes(s))
                .iter()
                .map(|t| t["name"].as_str().unwrap().to_owned())
                .collect()
        };
        let mcp_only = names(&["read:mcp"]);
        assert!(!mcp_only.contains(&"address_book".to_owned()));
        assert_eq!(mcp_only.len(), LOOKUPS.len() - 1);
        assert!(!instructions(&scopes(&["read:mcp"])).contains("address_book"));
        assert!(names(&["read:mcp", "read:contacts"]).contains(&"address_book".to_owned()));
        assert!(instructions(&scopes(&["read:mcp", "read:contacts"])).contains("address_book"));
        for (tool, _) in SCOPED_TOOLS {
            assert!(
                LOOKUPS.iter().any(|l| l.name == *tool),
                "{tool} is a lookup"
            );
        }
    }

    #[test]
    fn initialize_speaks_the_version_asked_if_it_knows_it() {
        let s = scopes(&["read:mcp"]);
        assert_eq!(
            initialize(&json!({"protocolVersion": "2025-03-26"}), &s)["protocolVersion"],
            "2025-03-26"
        );
        assert_eq!(
            initialize(&json!({"protocolVersion": "1999-01-01"}), &s)["protocolVersion"],
            PROTOCOL_VERSIONS[0]
        );
        assert_eq!(
            initialize(&Json::Null, &s)["serverInfo"]["name"],
            SERVER_NAME
        );
    }
}
