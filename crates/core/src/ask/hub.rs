//! Ask on the household's always-on home hub (`homefellow-node`): a question a household device leaves with the hub
//! is answered there, by a model at an address the hub calls, with the same guidance and the same lookups as Ask on
//! the device. What the hub needs is here, so the two never drift: the guidance filled in for the device that asked
//! ([`guidance`]), the question with the chat's earlier turns ([`question`]), and every lookup as an
//! OpenAI-compatible function tool, from its one description in `lookups::LOOKUPS` ([`tools`]). The hub runs a
//! called tool with `Store::lookup`, as Ask here does; code never reads the question or changes the model's words.

use homefellow_protocol::{FullDate, RowId};
use serde_json::Value as Json;

use super::guidance::{self, Context};
use crate::error::Result;
use crate::home::row_id_of;
use crate::lookups::LOOKUPS;
use crate::store::Store;

/// The guidance a model at an address gets for a question from the device `device`, its person (when it has one)
/// named as the one asking: word for word what Ask on that device would give a model at an address.
pub fn guidance(store: &Store, today: FullDate, device: &RowId) -> Result<String> {
    let person = store
        .row("device", device)?
        .and_then(|r| row_id_of(r.get("person")));
    Ok(guidance::prompt_for(
        &Context::read(store, today, person.as_ref())?,
        false,
    ))
}

/// The question as the model first gets it: the chat's earlier (question, answer) turns that fit, oldest first, then
/// the question; the question alone with none.
pub fn question(question: &str, earlier: &[(String, String)]) -> String {
    guidance::with_earlier(question, earlier)
}

/// Every lookup as an OpenAI-compatible function tool (`{"type": "function", "function": {name, description,
/// parameters}}`), each argument a string, as Ask on the device registers them.
pub fn tools() -> Json {
    Json::Array(LOOKUPS.iter().map(super::tools::function).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_lookup_is_a_function_tool_from_its_one_description() {
        let tools = tools();
        let tools = tools.as_array().unwrap();
        assert_eq!(tools.len(), LOOKUPS.len());
        let book = tools
            .iter()
            .find(|t| t["function"]["name"] == "address_book")
            .expect("the address book");
        assert_eq!(book["type"], "function");
        assert_eq!(
            book["function"]["parameters"]["properties"]["query"]["type"],
            "string"
        );
        let page = tools
            .iter()
            .find(|t| t["function"]["name"] == "entity_page")
            .unwrap();
        assert_eq!(page["function"]["parameters"]["required"], json!(["name"]));
        assert_eq!(question("Where is Biscuit?", &[]), "Where is Biscuit?");
        assert!(question(
            "And his vet?",
            &[("Where is Biscuit?".into(), "At home.".into())]
        )
        .ends_with("The question now: And his vet?"));
    }
}
