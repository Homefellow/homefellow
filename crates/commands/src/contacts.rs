//! The address book's commands: list households, read one, add, change and remove one, set its tags and a year's
//! card, and preview, import and export CSV. Each saving command passes its command id to the core as the save's
//! token. On a family screen every one is refused (`not_on_a_screen`); on a child's phone the reads and the export
//! work and the rest are refused (`childs_device`). Each command's fields and reply are in docs/ffi.md.

use homefellow_core::contacts::MAX_TAGS;
use homefellow_core::{CardYearChange, Contact, CsvExported, CsvImported, CsvPreview, Done};
use homefellow_protocol::RowId;
use serde_json::Value as Json;

use crate::args::Args;
use crate::catalog::{
    AddContact, AddedContact, ChangeContact, ContactGet, Contacts, ContactsExportCsv,
    ContactsImportCsv, ContactsList, ContactsPreviewCsv, RemoveContact, SetCardYear,
    SetContactTags,
};
use crate::error::{Code, Failure};
use crate::Commands;

/// The V1 patch is flat. Missing fields keep their value. Null clears.
pub(crate) struct CardYearForm {
    contact: RowId,
    year: String,
    change: CardYearChange,
}

impl Args<'_> {
    pub(crate) fn card_form(&self, _name: &str) -> Result<CardYearForm, Failure> {
        let contact = self.row("contact")?;
        let year = self.text("year")?;
        let fields = ["include", "sent_on", "received_on"]
            .into_iter()
            .filter_map(|key| self.raw(key).map(|value| (key.into(), value.clone())))
            .collect();
        Ok(CardYearForm {
            contact,
            year,
            change: homefellow_core::from_json(&Json::Object(fields).to_string())?,
        })
    }

    // Twice the store's bound so the store can still accept duplicates.
    pub(crate) fn contact_tags(&self, name: &str) -> Result<Vec<String>, Failure> {
        let Some(Json::Array(list)) = self.raw(name) else {
            return Err(Failure::arg(format!("{name:?} must be a list of text")));
        };
        let max = 2 * MAX_TAGS;
        if list.len() > max {
            return Err(Failure::arg(format!("{name:?} holds more than {max}")));
        }
        list.iter()
            .map(|v| {
                v.as_str().map(str::to_owned).ok_or_else(|| {
                    Failure::arg(format!("{name:?} holds something that isn't text"))
                })
            })
            .collect()
    }
}

impl ContactGet {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Contact, Failure> {
        session
            .device
            .store()
            .contact_get(&self.contact)?
            .ok_or_else(|| {
                Failure::new(
                    Code::NotThere,
                    format!("no contacts_household {}", self.contact.to_text()),
                )
            })
    }
}

impl AddContact {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<AddedContact, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(AddedContact(session.device.store_mut().add_contact(
            &by,
            &self.contact,
            &opts,
        )?))
    }
}

impl ChangeContact {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session
            .device
            .store_mut()
            .change_contact(&by, &self.contact, &self.change, &opts)?)
    }
}

impl RemoveContact {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session
            .device
            .store_mut()
            .remove_contact(&by, &self.contact, &opts)?)
    }
}

impl SetContactTags {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session
            .device
            .store_mut()
            .set_contact_tags(&by, &self.contact, &self.tags, &opts)?)
    }
}

impl Commands {
    /// Runs one of the address book's commands, or says it isn't one.
    pub(crate) fn contacts_command(
        &mut self,
        name: &str,
        a: &Args,
    ) -> Option<Result<Json, Failure>> {
        Some(match name {
            ContactsList::NAME => ContactsList::handle(self, a),
            ContactGet::NAME => ContactGet::handle(self, a),
            AddContact::NAME => AddContact::handle(self, a),
            ChangeContact::NAME => ChangeContact::handle(self, a),
            RemoveContact::NAME => RemoveContact::handle(self, a),
            SetContactTags::NAME => SetContactTags::handle(self, a),
            SetCardYear::NAME => SetCardYear::handle(self, a),
            ContactsPreviewCsv::NAME => ContactsPreviewCsv::handle(self, a),
            ContactsImportCsv::NAME => ContactsImportCsv::handle(self, a),
            ContactsExportCsv::NAME => ContactsExportCsv::handle(self, a),
            _ => return None,
        })
    }
}

impl ContactsList {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Contacts, Failure> {
        Ok(Contacts(
            session.device.store().contacts_list(&self.filter)?,
        ))
    }
}

impl SetCardYear {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        let card = self.card;
        Ok(session.device.store_mut().set_card_year(
            &by,
            &card.contact,
            &card.year,
            &card.change,
            &opts,
        )?)
    }
}

impl ContactsPreviewCsv {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<CsvPreview, Failure> {
        Ok(session.device.store().contacts_preview_csv(&self.file)?)
    }
}

impl ContactsImportCsv {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<CsvImported, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session
            .device
            .store_mut()
            .contacts_import_csv(&by, &self.file, &opts)?)
    }
}

impl ContactsExportCsv {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<CsvExported, Failure> {
        Ok(session.device.store().contacts_export_csv(&self.options)?)
    }
}
