//! The household's always-on home hub ("Home hub" in the apps): its photos (`homefellow-node`'s Immich bridge: its
//! albums, an album's feed, a photo at a size, the people Immich knows, and a search by people, year, favourites
//! and words), and Ask on the hub (a question left with it, its answer picked
//! up later), through the core's one signed-and-sealed hub client (`Device::hub_photo_albums`,
//! `Device::hub_ask_start` and the rest), so no app holds a copy of the crypto. The hub's address may be `http://`,
//! `https://` or its tunnel's `iroh://`. Each is a read: it changes nothing in the household and never waits behind
//! a change or a sync. A photo's bytes are written to the file the app names (`path`), never sent as JSON; a
//! thumbnail written there can be handed straight to `add_photo_pick` as its proof. Each command's fields and reply
//! are in docs/ffi.md.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use homefellow_core::{HubPhotoSearchQuery, HubPhotoSize};
use serde::Deserialize;
use serde_json::{json, Value as Json};

use crate::args::{to_json, Args, MAX_TEXT};
use crate::error::{Code, Failure};
use crate::session::Session;

/// Counts the files written beside their place, so no two writes share one.
static PARTS: AtomicU64 = AtomicU64::new(0);

/// The file `path` is written to first: beside it, named for this process and this write
/// (`<path>.part.<pid>.<n>`), so two fetches of the same photo at once never write into one another's.
fn part_path(path: &Path) -> PathBuf {
    let mut part = path.as_os_str().to_owned();
    part.push(format!(
        ".part.{}.{}",
        std::process::id(),
        PARTS.fetch_add(1, Ordering::Relaxed)
    ));
    PathBuf::from(part)
}

/// Writes `bytes` to `path`, beside it first and then renamed over it, so the app never reads half a photo.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    let unwritable = |e: std::io::Error| {
        Failure::new(
            Code::FileFolder,
            format!("can't write {}: {e}", path.display()),
        )
    };
    let part = part_path(path);
    let written = (|| {
        let mut f = std::fs::File::options()
            .write(true)
            .create_new(true)
            .open(&part)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&part, path)
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(unwritable(e));
    }
    Ok(())
}

impl Session {
    /// Runs one of the home hub's commands, or says it isn't one.
    pub(crate) fn hub_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        Some(match name {
            "hub_photo_albums" => self.hub_photo_albums(a),
            "hub_photo_feed" => self.hub_photo_feed(a),
            "hub_photo_asset" => self.hub_photo_asset(a),
            "hub_photo_people" => self.hub_photo_people(a),
            "hub_photo_search" => self.hub_photo_search(a),
            "hub_ask_start" => self.hub_ask_start(a),
            "hub_ask_poll" => self.hub_ask_poll(a),
            _ => return None,
        })
    }

    fn hub_photo_albums(&self, a: &Args) -> Result<Json, Failure> {
        let albums = self
            .ops
            .device
            .hub_photo_albums(&a.text("hub_url")?, &a.device("hub_device_id")?)?;
        Ok(json!({"albums": to_json(&albums)?}))
    }

    fn hub_photo_feed(&self, a: &Args) -> Result<Json, Failure> {
        let album = a.opt_text("album_id")?.unwrap_or_default();
        let feed = self.ops.device.hub_photo_feed(
            &a.text("hub_url")?,
            &a.device("hub_device_id")?,
            album.trim(),
        )?;
        to_json(&feed)
    }

    fn hub_photo_asset(&self, a: &Args) -> Result<Json, Failure> {
        let size = match a.opt_text("size")? {
            None => HubPhotoSize::Thumb,
            Some(word) => HubPhotoSize::parse(&word)
                .ok_or_else(|| Failure::arg("size is thumb, display or original"))?,
        };
        let path = PathBuf::from(a.text("path")?);
        let asset = self.ops.device.hub_photo_asset(
            &a.text("hub_url")?,
            &a.device("hub_device_id")?,
            &a.text("asset_id")?,
            size,
        )?;
        write_whole(&path, &asset.bytes)?;
        Ok(json!({
            "path": path.to_string_lossy(),
            "content_type": asset.content_type,
            "bytes": asset.bytes.len(),
        }))
    }

    fn hub_photo_people(&self, a: &Args) -> Result<Json, Failure> {
        let people = self
            .ops
            .device
            .hub_photo_people(&a.text("hub_url")?, &a.device("hub_device_id")?)?;
        to_json(&people)
    }

    fn hub_photo_search(&self, a: &Args) -> Result<Json, Failure> {
        let year = match a.raw("year") {
            None | Some(Json::Null) => None,
            Some(Json::Number(n)) => Some(n.to_string()),
            Some(_) => maybe_text(a, "year")?,
        };
        let query = HubPhotoSearchQuery {
            people: a.opt_json("people")?.unwrap_or_default(),
            year,
            favorites: a.flag("favorites", false)?,
            query: maybe_text(a, "query")?,
            album_id: maybe_text(a, "album_id")?,
            page: maybe_count(a, "page")?,
            limit: maybe_count(a, "limit")?,
        };
        let page = self.ops.device.hub_photo_search(
            &a.text("hub_url")?,
            &a.device("hub_device_id")?,
            &query,
        )?;
        to_json(&page)
    }

    fn hub_ask_start(&self, a: &Args) -> Result<Json, Failure> {
        /// One earlier turn of the chat.
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Turn {
            question: String,
            answer: String,
        }
        let history: Vec<Turn> = a.opt_json("history")?.unwrap_or_default();
        let history: Vec<(String, String)> = history
            .into_iter()
            .map(|t| (t.question, t.answer))
            .collect();
        let job = self.ops.device.hub_ask_start(
            &a.text("hub_url")?,
            &a.device("hub_device_id")?,
            &a.text("question")?,
            a.opt_date("today")?,
            &history,
        )?;
        to_json(&job)
    }

    fn hub_ask_poll(&self, a: &Args) -> Result<Json, Failure> {
        let job = self.ops.device.hub_ask_poll(
            &a.text("hub_url")?,
            &a.device("hub_device_id")?,
            &a.text("job_id")?,
        )?;
        to_json(&job)
    }
}

/// A text field that may be left out, null or empty (each the same: not given).
fn maybe_text(a: &Args, name: &str) -> Result<Option<String>, Failure> {
    match a.raw(name) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(s)) if s.trim().is_empty() => Ok(None),
        Some(Json::String(s)) if s.len() > MAX_TEXT => Err(Failure::arg(format!(
            "{name:?} is longer than {MAX_TEXT} bytes"
        ))),
        Some(Json::String(s)) => Ok(Some(s.trim().to_owned())),
        Some(_) => Err(Failure::arg(format!("{name:?} must be text"))),
    }
}

/// A count that may be left out: a whole number from 0.
fn maybe_count(a: &Args, name: &str) -> Result<Option<u32>, Failure> {
    match a.raw(name) {
        None | Some(Json::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .map(|n| Some(u32::try_from(n).unwrap_or(u32::MAX)))
            .ok_or_else(|| Failure::arg(format!("{name:?} must be a whole number"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetches_of_one_photo_at_once_each_write_beside_it_on_their_own() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("biscuit.webp");
        assert_ne!(
            part_path(&path),
            part_path(&path),
            "a name of its own each time"
        );
        let photos: Vec<Vec<u8>> = (0..8u8).map(|n| vec![n; 64 * 1024]).collect();
        std::thread::scope(|s| {
            for photo in &photos {
                let path = &path;
                s.spawn(move || {
                    for _ in 0..10 {
                        write_whole(path, photo).unwrap();
                    }
                });
            }
        });
        let kept = std::fs::read(&path).unwrap();
        assert!(photos.contains(&kept), "one whole photo, never two mixed");
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["biscuit.webp"], "nothing left beside it");
    }
}
