//! Forgetting a household on this phone: everything of it this device holds (the record, the local tables, its
//! files and its keys) goes, so the app is back to before there's a household.

use super::{setting, Device, FileProblem, SyncError, SyncResult};
use crate::keys;

impl Device {
    /// Refuses forgetting on a device that still belongs, unless the person asked (`StillBelongs`).
    pub fn check_forget(&self, asked: bool) -> SyncResult<()> {
        if matches!(self.status()?, super::Status::Member { .. }) && !asked {
            return Err(SyncError::StillBelongs);
        }
        Ok(())
    }

    /// Deletes this device's copy of the household: the files folder, every key for it in secure storage, then
    /// every table of the record emptied and the database compacted so nothing deleted stays in the file. The
    /// device takes a new id and can start, join or recover again. For a phone that was removed, restored
    /// without its keys, or that gave up a refused recovery; on one that still belongs it's refused with
    /// `StillBelongs` unless `asked` says the person asked for it (then nothing it hasn't sent reaches anyone).
    ///
    /// Stopped anywhere it's safe: the record goes last, so until then the phone still shows the household (as
    /// one needing an invite, once its keys are gone) and forgetting can be asked again; and `open` clears a
    /// files folder left with no household, so nothing of an old household passes to a new one.
    pub fn forget_household(&mut self, asked: bool) -> SyncResult<()> {
        self.check_forget(asked)?;
        // A key this device knows is stale goes before the device forgets how it knows.
        self.drop_stale_kept_key()?;
        self.remove_files_folder()?;
        keys::forget_all(&mut *self.keys)?;
        self.identity = None;
        self.store.start_over_as_new_device()?;
        self.store.compact()?;
        self.mailbox = None;
        self.trying = None;
        self.missing.clear();
        Ok(())
    }

    /// Removes the files folder beside the database, if there is one.
    pub(crate) fn remove_files_folder(&self) -> SyncResult<()> {
        let dir = self.files_dir();
        if dir.exists() {
            std::fs::remove_dir_all(&dir)
                .map_err(|e| SyncError::File(FileProblem::Folder(e.kind())))?;
        }
        Ok(())
    }

    /// On opening: a files folder with no household beside it is what a forgetting stopped part way left.
    pub(crate) fn clear_leftovers(&self) -> SyncResult<()> {
        if self.local(setting::HOUSEHOLD)?.is_none() {
            self.remove_files_folder()?;
        }
        Ok(())
    }
}
