//! Shared photo picks' commands: list collections, read one with its picks, make, change and remove one, pick a
//! photo into one (a proof by its path, a household file already kept, or a photo kept elsewhere by its
//! reference), take a photo out, and like or unlike one. Each saving command passes its command id to the core as
//! the save's token. A child's phone reads, picks and likes; a family screen reads only the collections made for it
//! (`frame`) and changes nothing (`not_on_a_screen`). Each command's fields and reply are in docs/ffi.md.

use std::io::Read;
use std::path::PathBuf;

use homefellow_core::photos::PHOTO_PICK_MAX_BYTES;
use homefellow_core::{Done, NewPhotoPick, PhotoCollectionPage, PhotoVoted};
use homefellow_protocol::RowId;
use serde_json::{Map, Value as Json};

use crate::args::Args;
use crate::catalog::{
    AddPhotoCollection, AddPhotoPick, AddedPhotoCollection, AddedPhotoPick, ChangePhotoCollection,
    ListPhotoCollections, PhotoCollections, ReadPhotoCollection, RemovePhotoCollection,
    RemovePhotoPick, TogglePhotoVote,
};
use crate::error::{Code, Failure};
use crate::Commands;

/// The fields of `add_photo_pick` that aren't the photo's own: the rest are read as a `NewPhotoPick`, so one it
/// doesn't have is `unknown_field`.
const NOT_PICK_FIELDS: &[&str] = &["do", "id", "collection", "path"];

fn pick_fields(a: &Args) -> Result<NewPhotoPick, Failure> {
    let fields: Map<String, Json> =
        a.0.iter()
            .filter(|(k, _)| !NOT_PICK_FIELDS.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
    Ok(homefellow_core::from_json(
        &Json::Object(fields).to_string(),
    )?)
}

/// The bytes of the proof at the command's `path`: one byte past a proof's limit at most, so a larger file is
/// refused by the core (`too_long`) without being read whole.
fn read_proof(path: &std::path::Path) -> Result<Vec<u8>, Failure> {
    let file = std::fs::File::open(path).map_err(|e| {
        Failure::new(
            Code::FileUnreadable,
            format!("can't open {}: {e}", path.display()),
        )
    })?;
    let mut bytes = Vec::new();
    file.take(PHOTO_PICK_MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| {
            Failure::new(
                Code::FileUnreadable,
                format!("can't read {}: {e}", path.display()),
            )
        })?;
    Ok(bytes)
}

pub(crate) struct PhotoPickForm {
    collection: RowId,
    pick: NewPhotoPick,
    path: Option<PathBuf>,
}

impl Args<'_> {
    pub(crate) fn photo_form(&self, _name: &str) -> Result<PhotoPickForm, Failure> {
        Ok(PhotoPickForm {
            collection: self.row("collection")?,
            pick: pick_fields(self)?,
            path: self.opt_text("path")?.map(PathBuf::from),
        })
    }

    pub(crate) fn vote_state(&self, name: &str) -> Result<Option<bool>, Failure> {
        match self.raw(name) {
            None | Some(Json::Null) => Ok(None),
            Some(Json::Bool(b)) => Ok(Some(*b)),
            Some(_) => Err(Failure::arg("on must be true, false or left out")),
        }
    }
}

impl Commands {
    pub(crate) fn photos_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        Some(match name {
            ListPhotoCollections::NAME => ListPhotoCollections::handle(self, a),
            ReadPhotoCollection::NAME => ReadPhotoCollection::handle(self, a),
            AddPhotoCollection::NAME => AddPhotoCollection::handle(self, a),
            ChangePhotoCollection::NAME => ChangePhotoCollection::handle(self, a),
            RemovePhotoCollection::NAME => RemovePhotoCollection::handle(self, a),
            AddPhotoPick::NAME => AddPhotoPick::handle(self, a),
            RemovePhotoPick::NAME => RemovePhotoPick::handle(self, a),
            TogglePhotoVote::NAME => TogglePhotoVote::handle(self, a),
            _ => return None,
        })
    }
}

impl ListPhotoCollections {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<PhotoCollections, Failure> {
        Ok(PhotoCollections(
            session.device.store().photo_collections(&self.filter)?,
        ))
    }
}

impl ReadPhotoCollection {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<PhotoCollectionPage, Failure> {
        session
            .device
            .store()
            .photo_collection(&self.collection)?
            .ok_or_else(|| {
                Failure::new(
                    Code::NotThere,
                    format!("no photos_collection {}", self.collection.to_text()),
                )
            })
    }
}

impl AddPhotoCollection {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<AddedPhotoCollection, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(AddedPhotoCollection(
            session
                .device
                .store_mut()
                .add_photo_collection(&by, &self.collection, &opts)?,
        ))
    }
}

impl ChangePhotoCollection {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session.device.store_mut().change_photo_collection(
            &by,
            &self.collection,
            &self.change,
            &opts,
        )?)
    }
}

impl RemovePhotoCollection {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session
            .device
            .store_mut()
            .remove_photo_collection_if_current(
                &by,
                &self.collection,
                self.revision.as_deref(),
                &opts,
            )?)
    }
}

impl AddPhotoPick {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<AddedPhotoPick, Failure> {
        let PhotoPickForm {
            collection,
            pick,
            path,
        } = self.photo;
        let proof = path.as_deref().map(read_proof).transpose()?;
        let (by, opts) = (session.author()?, session.save_options());
        let saved = match proof {
            Some(bytes) => {
                session
                    .device
                    .add_photo_pick_file(&by, &collection, &bytes, &pick, &opts)?
            }
            None => session
                .device
                .store_mut()
                .add_photo_pick(&by, &collection, &pick, &opts)?,
        };
        Ok(AddedPhotoPick(saved))
    }
}

impl RemovePhotoPick {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session
            .device
            .store_mut()
            .remove_photo_pick(&by, &self.pick, &opts)?)
    }
}

impl TogglePhotoVote {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<PhotoVoted, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session
            .device
            .store_mut()
            .toggle_photo_vote(&by, &self.pick, self.on, &opts)?)
    }
}
