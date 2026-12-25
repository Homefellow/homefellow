//! The Immich photo bridge's routes, for the household's own devices (a family screen, a phone making a holiday
//! card). Every request is signed by one of the household's devices and every answer sealed under the household
//! key ([`crate::hub_auth`]); a refusal is a short plain message that says nothing about the household.
//!
//! | Request | Sealed answer |
//! |---|---|
//! | `GET /api/v1/photos/albums` | `{"albums": [{id, name, asset_count, feed_url}]}` |
//! | `GET /api/v1/photos/feed?album=<id>` | `{"album", "assets": [{asset_id, source_ref: "immich:<id>", taken_at, width, height, entity_ids, album_ids, is_favorite, thumb_url, display_url, original_url}]}` (every album's, newest first, without `album`) |
//! | `GET /api/v1/photos/asset/<id>?size=thumb\|display\|original` | the picture, its own content type sealed in with it |
//! | `GET /api/v1/photos/people` | `{"people": [{id, name, entity_id, is_favorite}], "library_search_enabled"}` |
//! | `GET /api/v1/photos/search?people=<id>,<id>&year=<YYYY>&favorites=true&query=<words>&album=<id>&page=<n>&limit=<n>` | `{"assets": [... as the feed's], "page", "has_more", "library_search_enabled"}` |
//!
//! A family screen sees the albums, their feeds and their pictures, nothing more: people and search are refused
//! it (`403`), as is a picture only a search gave (`404`, as for any picture not shown).

use homefellow_protocol::RowId;
use serde_json::json;

use super::{sealed_answer, verify_signed, ApiState, Signed};
use crate::connectors::immich::{PhotoError, SearchQuery, Size};
use crate::http::{path_decode, Request, Response};

/// Answers a request under `/api/v1/photos/`.
pub fn route(state: &ApiState, req: &Request) -> Response {
    let Some(bridge) = &state.photos else {
        return Response::error(
            404,
            "photos aren't turned on on this hub ([immich] enabled = false)",
        );
    };
    if req.method != "GET" {
        return Response::error(405, "only GET").with("Allow", "GET");
    }
    let signed = match verify_signed(state, req) {
        Ok(s) => s,
        Err(refused) => return refused,
    };
    let answer = match req.path.as_str() {
        "/api/v1/photos/albums" => Ok((
            "application/json".to_owned(),
            json_bytes(&json!({ "albums": bridge.albums() })),
        )),
        "/api/v1/photos/feed" => {
            let album = req.param("album").filter(|a| !a.is_empty());
            bridge.feed(album).map(|assets| {
                (
                    "application/json".to_owned(),
                    json_bytes(&json!({ "album": album, "assets": assets })),
                )
            })
        }
        "/api/v1/photos/people" => {
            if let Err(refused) = not_on_a_family_screen(state, &signed) {
                return refused;
            }
            Ok((
                "application/json".to_owned(),
                json_bytes(&json!({
                    "people": bridge.people(),
                    "library_search_enabled": bridge.library_search(),
                })),
            ))
        }
        "/api/v1/photos/search" => {
            if let Err(refused) = not_on_a_family_screen(state, &signed) {
                return refused;
            }
            SearchQuery::from_params(&req.query)
                .and_then(|q| bridge.search(&q))
                .map(|page| ("application/json".to_owned(), json_bytes(&json!(page))))
        }
        p => match p.strip_prefix("/api/v1/photos/asset/") {
            Some(id) if !id.is_empty() && !id.contains('/') => {
                let Some(size) = Size::parse(req.param("size").unwrap_or("thumb")) else {
                    return Response::error(400, "size is thumb, display or original");
                };
                // A picture only a search gave is for the devices that may search.
                bridge
                    .asset(&path_decode(id), size, || {
                        is_family_screen(state, &signed) == Ok(false)
                    })
                    .map(|p| (p.content_type, p.bytes))
            }
            _ => Err(PhotoError::NotFound),
        },
    };
    let (content_type, body) = match answer {
        Ok(a) => a,
        Err(PhotoError::NotFound) => {
            return Response::error(404, &PhotoError::NotFound.to_string())
        }
        Err(e @ PhotoError::Unreachable(_)) => return Response::error(502, &e.to_string()),
        Err(e @ PhotoError::BadSearch(_)) => return Response::error(400, &e.to_string()),
    };
    sealed_answer(&signed, 200, &content_type, &body)
}

/// Whether the device that signed is a family screen (as `device_settings` has it); `Err(())` if the household
/// can't be read just now.
fn is_family_screen(state: &ApiState, signed: &Signed) -> Result<bool, ()> {
    let device = RowId::from_bytes(*signed.verified.device.as_bytes());
    state
        .ctx
        .read(|s| {
            s.device_is_shared(&device)
                .map_err(|e| crate::NodeError::Sync(e.into()))
        })
        .map_err(|_| ())
}

/// `403` for a family screen: it sees the albums, nothing more of the library. `503` if that can't be told.
fn not_on_a_family_screen(state: &ApiState, signed: &Signed) -> Result<(), Response> {
    match is_family_screen(state, signed) {
        Ok(false) => Ok(()),
        Ok(true) => Err(Response::error(
            403,
            "a family screen shows the albums; searching photos is for the household's phones",
        )),
        Err(()) => Err(Response::error(
            503,
            "the hub can't read the household just now",
        )),
    }
}

fn json_bytes(v: &serde_json::Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap_or_else(|_| b"{}".to_vec())
}
