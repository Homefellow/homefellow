//! Who belongs: starting a household, inviting, joining, removing a device, setting the recovery code and
//! recovering with it. Each needs signal. Each can be asked again after a lost answer.

use homefellow_protocol::mailbox::{
    Delivery, DeliveryItem, LeaveInvite, LookupRecovery, ReadMembers, RemoveRequest,
};
use homefellow_protocol::membership::{
    Authorisation, DeviceKeys, InviteCode, Join, RecoveryPublic, Remove, SetRecovery, Signed,
    Start, UseRecovery, WelcomePackage,
};
use homefellow_protocol::{
    DeviceId, HouseholdId, HouseholdKey, KeyRing, Kind, MailboxError, MemberList, Moment,
    RecoveryCode, RowId, Value,
};
use zeroize::Zeroizing;

use super::{setting, Device, Event, MailboxAddress, Person, SyncError, SyncReport, SyncResult};
use crate::keys::{self, Identity, KeyItem};
use crate::{CoreError, Done, SaveOptions, Who, Write};

/// How many times a membership request is made again after the list moved on underneath it.
const MAX_MEMBERSHIP_TRIES: usize = 4;

/// An invite: where the mailbox is, the household and the one-time code. Its text goes in a link or a code to
/// scan.
pub struct Invite {
    /// The household's mailbox.
    pub mailbox: MailboxAddress,
    /// The household to join.
    pub household: HouseholdId,
    pub(super) code: InviteCode,
}

impl std::fmt::Debug for Invite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Invite")
            .field("mailbox", &self.mailbox)
            .field("household", &self.household)
            .finish_non_exhaustive()
    }
}

/// What an invite's text starts with: the format's name and version.
const INVITE_PREFIX: &str = "hf1";

impl Invite {
    /// The text for a link or a scan (formats section 9: the mailbox's address, the household's id and the
    /// code): `hf1-<household, 32 hex>-<code, 32 base32>-<the address's bytes in hex>`. Only lower-case letters,
    /// digits and hyphens, so it passes unchanged through a URL (as a path segment, query value or fragment)
    /// and a QR code; read back in either case and with surrounding spaces trimmed.
    pub fn to_text(&self) -> Zeroizing<String> {
        let address: String = self
            .mailbox
            .as_str()
            .bytes()
            .map(|b| format!("{b:02x}"))
            .collect();
        Zeroizing::new(format!(
            "{INVITE_PREFIX}-{}-{}-{address}",
            self.household.to_text(),
            self.code.to_text().as_str()
        ))
    }
    /// Reads the text back.
    pub fn parse(text: &str) -> Result<Invite, SyncError> {
        let text = text.trim().to_ascii_lowercase();
        let mut parts = text.split('-');
        let (Some(prefix), Some(h), Some(c), Some(a), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(SyncError::BadInvite);
        };
        if prefix != INVITE_PREFIX || a.len() % 2 != 0 || a.len() > 512 {
            return Err(SyncError::BadInvite);
        }
        let household = HouseholdId::parse(h).map_err(|_| SyncError::BadInvite)?;
        let code = InviteCode::parse(c).map_err(|_| SyncError::BadInvite)?;
        let bytes = (0..a.len())
            .step_by(2)
            .map(|i| a.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()))
            .collect::<Option<Vec<u8>>>()
            .ok_or(SyncError::BadInvite)?;
        let address = String::from_utf8(bytes).map_err(|_| SyncError::BadInvite)?;
        let mailbox = MailboxAddress::parse(&address).map_err(|_| SyncError::BadInvite)?;
        Ok(Invite {
            mailbox,
            household,
            code,
        })
    }
}

/// What a device keeps until its own row in `device` is recorded.
#[derive(serde::Serialize, serde::Deserialize)]
struct OwnRow {
    name: String,
    person: Option<String>,
    /// The person's name, when the person is to be added with this device.
    #[serde(default)]
    new_person: Option<String>,
    household_name: Option<String>,
    /// Persist the founding draft across an interrupted admission. No roster
    /// for an older client or any joining or recovering device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    setup_children: Option<bool>,
    /// The new person's role: adult for the one starting the household; when it's said after joining
    /// (`set_device_person`), child on a child's device.
    #[serde(default)]
    new_role: Option<String>,
    /// Whether the new person lives here: yes for the one starting the household.
    #[serde(default)]
    new_lives_here: Option<bool>,
    /// What kind of device it is, as the app said; none when it didn't.
    #[serde(default)]
    device_type: Option<crate::DeviceType>,
}

impl Device {
    fn keys_of(id: &Identity) -> DeviceKeys {
        DeviceKeys {
            device: id.device,
            signing_key: id.signing.verifying_key(),
            sealing_key: id.sealing.public_key(),
        }
    }

    /// This device's identity, made and kept in secure storage the first time, so a request asked again after a
    /// lost answer carries the same keys.
    pub(super) fn ensure_identity(&mut self) -> SyncResult<()> {
        if self.identity.is_none() {
            let id = Identity::generate(self.device_id()?);
            keys::write_identity(&mut *self.keys, &id)?;
            self.identity = Some(id);
        }
        Ok(())
    }

    /// Before starting, joining or recovering: there must be no household yet. A device restored from a backup,
    /// or one that was removed, starts over as a new device first, keeping nothing from the old identity.
    ///
    /// A recovery stopped after it was admitted but before its household was recorded leaves its flag and a
    /// listed identity behind: recovering again carries on with that identity (it is let in as already there);
    /// anything else starts over as a new device.
    fn fresh(&mut self, recovering: bool) -> SyncResult<()> {
        match self.status()? {
            super::Status::NotSetUp => {
                // A device with no household points at no mailbox but the one being tried.
                self.store.local_remove(setting::MAILBOX)?;
                if self.local(setting::RECOVERING)?.is_some() {
                    if recovering {
                        self.store.local_remove(setting::RECOVERING)?;
                        self.keys.delete(KeyItem::RecoveryCodeInUse)?;
                    } else {
                        self.store.start_over_as_new_device()?;
                        keys::forget_all(&mut *self.keys)?;
                        self.identity = None;
                    }
                }
                Ok(())
            }
            super::Status::Member { .. } if self.local(setting::RECOVERING)?.is_some() => {
                Err(SyncError::RecoveryInProgress)
            }
            // A restored phone, or a removed one being invited again, starts over as a new device.
            super::Status::NeedsInvite | super::Status::Removed { .. } => {
                self.store.start_over_as_new_device()?;
                keys::forget_all(&mut *self.keys)?;
                self.identity = None;
                Ok(())
            }
            _ => Err(SyncError::AlreadySetUp),
        }
    }

    fn keep_own_row(
        &mut self,
        name: &str,
        person: &Person,
        household_name: Option<&str>,
        setup_children: Option<bool>,
    ) -> SyncResult<()> {
        // The one who starts a household is a grown-up who lives here, recorded so with them on every surface.
        let starts = household_name.is_some() && matches!(person, Person::New { .. });
        if matches!(person, Person::Later) {
            self.set_local(crate::save::PERSON_PENDING, "1")?;
        }
        if self.as_shared {
            // The household's, shared, from the start, before a grown-up's phone says so: its door refuses what a
            // shared device may not do.
            self.set_local(crate::limits::SHARED_SETTING, "1")?;
        }
        if self.as_node {
            // The household's home hub from the start, before a grown-up's phone says so: its door refuses what a
            // hub may not write.
            self.set_local(crate::limits::NODE_SETTING, "1")?;
        }
        let new_person = match person {
            Person::New { name, .. } => Some(name.clone()),
            _ => None,
        };
        let row = OwnRow {
            name: name.to_owned(),
            person: person.id().map(RowId::to_text),
            new_person,
            household_name: household_name.map(str::to_owned),
            setup_children,
            new_role: starts.then(|| "adult".to_owned()),
            new_lives_here: starts.then_some(true),
            device_type: Some(self.own_type).filter(|t| *t != crate::DeviceType::Unknown),
        };
        let json = serde_json::to_string(&row).map_err(homefellow_protocol::Error::from)?;
        self.set_local(setting::OWN_ROW, &json)
    }

    /// Records this device's own row in `device` (and the household's name, for the first device) once it has
    /// collected its own admission, through the record's door for membership entries.
    pub(super) fn record_own_row(&mut self) -> SyncResult<()> {
        let Some(json) = self.local(setting::OWN_ROW)? else {
            return Ok(());
        };
        let me = self.device_id()?;
        let Some(list) = self.members()? else {
            return Ok(());
        };
        let Some(member) = list.get(&me).cloned() else {
            return Ok(());
        };
        let row: OwnRow = serde_json::from_str(&json).map_err(homefellow_protocol::Error::from)?;
        let added: Option<serde_json::Value> = self
            .local(setting::ADDED)?
            .and_then(|s| serde_json::from_str(&s).ok());
        let person = row.person.as_deref().map(RowId::parse).transpose()?;
        let mut values = vec![
            ("name", Value::text(&row.name)),
            ("adult", Value::Bool(member.adult)),
            ("signing_key", key_text(&member.signing_key)?),
            ("sealing_key", key_text(&member.sealing_key)?),
            (
                "rules_version",
                Value::Number(i64::from(self.store.rules_version()?)),
            ),
            ("app_version", Value::text(env!("CARGO_PKG_VERSION"))),
        ];
        if let Some(p) = &person {
            values.push(("person", Value::text(&p.to_text())));
        }
        if let Some(t) = row.device_type {
            values.push(("type", t.value()));
        }
        if let Some(by) = added
            .as_ref()
            .and_then(|a| a.get("by"))
            .and_then(|b| b.as_str())
        {
            values.push(("added_by", Value::text(by)));
        }
        if let Some(at) = added
            .as_ref()
            .and_then(|a| a.get("at"))
            .and_then(|b| b.as_str())
        {
            values.push(("added_at", Value::text(at)));
        }
        let mut writes = Vec::new();
        if let Some(name) = &row.household_name {
            writes.push(Write::add("household", [("name", Value::text(name))]));
            // A fixed set of defaults, attributed to the adult creating this
            // household. These rows and the first person are one admission.
            if let Some(children) = row
                .setup_children
                .filter(|_| member.adult && row.new_person.is_some())
            {
                for app in crate::apps::starting_apps(children) {
                    writes.push(crate::home::new_app(app, true));
                }
            }
        }
        // The person comes in the same entry as the device, so nothing can separate them.
        if let (Some(p), Some(name)) = (&person, &row.new_person) {
            writes.push(Write::add_with_id(
                "entity",
                p.clone(),
                [("type", Value::text("person")), ("name", Value::text(name))],
            ));
            let mut person_values = Vec::new();
            if let Some(role) = &row.new_role {
                person_values.push(("role", Value::text(role)));
            }
            if let Some(here) = row.new_lives_here {
                person_values.push(("lives_here", Value::Bool(here)));
            }
            if !person_values.is_empty() {
                writes.push(Write::set("person", p.clone(), person_values));
            }
        }
        writes.push(Write::add_with_id(
            "device",
            RowId::from_bytes(*me.as_bytes()),
            values,
        ));
        self.store
            .save_membership(who(person), Kind::Join, writes)?;
        Ok(self.store.local_remove(setting::OWN_ROW)?)
    }

    /// A setup draft is for a new device. Only admission can put it on a member row.
    /// A stale start, join or recovery must leave the current membership alone, even on a retry.
    pub fn setup_device_type(&mut self, kind: crate::DeviceType) -> SyncResult<()> {
        if !matches!(self.status()?, super::Status::Member { .. }) {
            self.own_type = kind;
        }
        Ok(())
    }

    /// Explicitly records this device's kind, including an existing member upgrading from an older
    /// client. `Unknown` records nothing. Setup uses [Self::setup_device_type] instead.
    pub fn say_device_type(&mut self, kind: crate::DeviceType) -> SyncResult<()> {
        self.own_type = kind;
        if matches!(self.status()?, super::Status::Member { .. }) {
            self.advertise_version()?;
        }
        Ok(())
    }

    /// What kind of device this is, as its own row says, or as the app said if its row doesn't yet.
    pub fn device_type(&self) -> SyncResult<crate::DeviceType> {
        let me = RowId::from_bytes(*self.device_id()?.as_bytes());
        Ok(match self.store.device_type(&me)? {
            crate::DeviceType::Unknown => self.own_type,
            t => t,
        })
    }

    /// Advertises this device's current `rules_version` and `app_version` on its own `device` row when either
    /// has changed since it was last recorded (e.g. after an app update), so the household can tell when every
    /// member device understands a newer rules version; and its `type`, when the app said one the row doesn't have.
    pub(super) fn advertise_version(&mut self) -> SyncResult<()> {
        if self.removed()? || self.local(setting::NEEDS_INVITE)?.is_some() {
            return Ok(());
        }
        let me = RowId::from_bytes(*self.device_id()?.as_bytes());
        let Some(row) = self.store.row("device", &me)? else {
            return Ok(());
        };
        let rules = i64::from(self.store.rules_version()?);
        let app = env!("CARGO_PKG_VERSION");
        let cur_rules = match row.get("rules_version") {
            Value::Number(n) => Some(*n),
            _ => None,
        };
        let cur_app = row.get("app_version").as_text();
        let kind = self.own_type;
        let new_type =
            kind != crate::DeviceType::Unknown && crate::DeviceType::of(row.get("type")) != kind;
        if cur_rules == Some(rules) && cur_app == Some(app) && !new_type {
            return Ok(());
        }
        let who = match self.person()? {
            Some(p) => Who::person(p),
            None => Who::actor("device"),
        };
        self.store.save(
            who,
            Kind::Edit,
            vec![Write::set("device", me, {
                let mut values = vec![
                    ("rules_version", Value::Number(rules)),
                    ("app_version", Value::text(app)),
                ];
                if new_type {
                    values.push(("type", kind.value()));
                }
                values
            })],
        )?;
        Ok(())
    }

    /// Starts a household with this device as its first, an adult's, at the mailbox at `mailbox`: makes the
    /// device's keys and the first household key, starts the household, and records the household, this device
    /// and its person (added, if new, as a grown-up who lives here) in one entry. Asked again after a lost answer, it carries on with the same
    /// household. The address becomes the device's only once the household is recorded.
    pub fn start_household(
        &mut self,
        mailbox: &str,
        household_name: &str,
        device_name: &str,
        person: Person,
    ) -> SyncResult<HouseholdId> {
        self.start_for_roster(mailbox, household_name, device_name, person, None)
    }

    pub(super) fn start_for_roster(
        &mut self,
        mailbox: &str,
        household_name: &str,
        device_name: &str,
        person: Person,
        setup_children: Option<bool>,
    ) -> SyncResult<HouseholdId> {
        let address = MailboxAddress::parse(mailbox)?;
        self.trying_mailbox(&address, |d| {
            d.start_household_at(household_name, device_name, &person, setup_children)
        })
    }

    fn start_household_at(
        &mut self,
        household_name: &str,
        device_name: &str,
        person: &Person,
        setup_children: Option<bool>,
    ) -> SyncResult<HouseholdId> {
        if self.local(setting::STARTING)?.is_none() {
            self.fresh(false)?;
        }
        self.ensure_identity()?;
        let household = match self.local(setting::STARTING)? {
            Some(h) => HouseholdId::parse(&h)?,
            None => {
                let h = HouseholdId::random();
                // A new household gets a new first key, whatever an unfinished join left behind.
                keys::write_ring(
                    &mut *self.keys,
                    &[HouseholdKey::generate(1)].into_iter().collect(),
                )?;
                self.set_local(setting::STARTING, &h.to_text())?;
                h
            }
        };
        let id = self.identity()?;
        let start = Signed::sign_self(
            Start {
                household,
                keys: Self::keys_of(id),
            },
            &id.signing,
        )?;
        match self.mailbox()?.start(&start) {
            Ok(_) => {}
            // Already there: the first try got through and its answer was lost. Collecting checks it's ours.
            Err(MailboxError::AlreadyExists) => {}
            Err(e) => return Err(SyncError::Mailbox(e)),
        }
        // The first device's list is its own start: it trusts itself, not the mailbox's answer.
        let id = self.identity()?;
        let me = homefellow_protocol::Member {
            device: id.device,
            signing_key: id.signing.verifying_key(),
            sealing_key: id.sealing.public_key(),
            adult: true,
            joined_at: 1,
            removed_at: None,
        };
        self.set_members(&MemberList::start(household, me))?;
        self.set_collected_to(0)?;
        self.keep_own_row(device_name, person, Some(household_name), setup_children)?;
        // The household's recovery key is made now and set once this device has collected its start (`sync`).
        self.set_local(super::copies::copy_setting::RECOVERY_AT_START, "1")?;
        self.record_household(household)?;
        self.store.local_remove(setting::STARTING)?;
        let report = self.catch_up()?;
        if report.stopped.is_none() {
            let me = self.device_id()?;
            if self.members()?.and_then(|l| l.get(&me).cloned()).is_none() {
                // The household with this id was started by someone else.
                return Err(SyncError::Membership(
                    homefellow_protocol::MembershipError::ListMismatch,
                ));
            }
        }
        self.sync()?;
        Ok(household)
    }

    /// The list as it stands, after collecting; refused for a device that isn't an adult's.
    fn current_list_as_adult(&mut self) -> SyncResult<MemberList> {
        self.ready()?;
        if self.removed()? {
            return Err(SyncError::Removed);
        }
        let report = self.catch_up()?;
        if let Some(stop) = report.stopped {
            return Err(match stop {
                super::Stop::Removed | super::Stop::NotAMember => SyncError::Removed,
                super::Stop::WaitUntil(t) => SyncError::WaitUntil(t),
                super::Stop::Offline => SyncError::Mailbox(MailboxError::Transport {
                    message: "no answer".into(),
                }),
                other => SyncError::Stopped(other),
            });
        }
        let list = self.members()?.ok_or(SyncError::NotSetUp)?;
        let me = self.device_id()?;
        match list.current_member(&me) {
            Ok(m) if m.adult => Ok(list),
            Ok(_) => Err(SyncError::NotAdult),
            Err(_) => Err(SyncError::Removed),
        }
    }

    pub(super) fn mailbox_now(&self) -> SyncResult<Moment> {
        Ok(self.offset()?.now(self.now())?)
    }

    /// Invites a device (an adult's or a child's): makes a one-time code, and leaves at the mailbox a welcome
    /// package sealed with it (the household, every household key so far and the member list as this device
    /// knows it), the ticket's hash and the signed authorisation. Adults only. The invite's text goes in a link
    /// or a code to scan; it works once and lasts a day.
    ///
    /// It also leaves a copy of the household with the invite (formats section 16), so the joining device starts
    /// from it rather than from the mailbox's history: `invite_with_copy` to say otherwise.
    pub fn invite(&mut self, adult: bool) -> SyncResult<Invite> {
        Ok(self.invite_with_copy(adult, true)?.0)
    }

    /// The invite alone, with no copy.
    /// An adult's invite carries the recovery words in its sealed package (formats section 9). `lasting` makes it
    /// last less than a day (side by side: minutes).
    pub(super) fn invite_only(&mut self, adult: bool, lasting: Option<i64>) -> SyncResult<Invite> {
        self.need_person_said()?;
        let code = InviteCode::generate();
        let household = self.household_id()?;
        let mailbox = self.mailbox_address()?.ok_or(SyncError::NoMailbox)?;
        let mut retried_transport = false;
        for _ in 0..MAX_MEMBERSHIP_TRIES {
            let list = self.current_list_as_adult()?;
            let id = self.identity()?;
            let now = self.mailbox_now()?;
            let body = match lasting {
                Some(ms) => Authorisation::lasting(&list, &code, adult, now, ms)?,
                None => Authorisation::new(&list, &code, adult, now)?,
            };
            let authorisation = Signed::sign(body, id.device, &id.signing)?;
            // The words never travel in a welcome package: an adult's device gets them once its join is collected.
            let welcome = WelcomePackage {
                household,
                keys: self.ring()?,
                members: list,
            }
            .seal(&code.wrap_key())?;
            let request = LeaveInvite {
                authorisation,
                welcome,
            };
            // A transport error can mean the mailbox stored the invite and the answer was lost.
            // Retry the same sealed bytes with fresh request authentication. Only a stale member
            // list requires rebuilding the welcome package.
            let send = |d: &mut Self| d.call(&request, |m, r| m.leave_invite(r));
            let result = match send(self) {
                Err(SyncError::Mailbox(MailboxError::Transport { .. })) if !retried_transport => {
                    retried_transport = true;
                    send(self)
                }
                other => other,
            };
            match result {
                Ok(_) => {
                    return Ok(Invite {
                        mailbox,
                        household,
                        code,
                    })
                }
                Err(SyncError::Mailbox(MailboxError::StaleList { .. })) => {}
                Err(e) => return Err(e),
            }
        }
        Err(SyncError::TooManyRounds)
    }

    /// Joins the household an invite is for: makes this device's keys, signs them with the invite's key,
    /// joins, opens the welcome package, starts from the member list in it, then collects everything from the
    /// first item and applies it. A join whose answer was lost is asked again, by calling this again, with the
    /// same keys. A device restored from a backup joins as a new device.
    pub fn join(
        &mut self,
        invite: &str,
        device_name: &str,
        person: Person,
    ) -> SyncResult<SyncReport> {
        let invite = Invite::parse(invite)?;
        let address = invite.mailbox.clone();
        self.trying_mailbox(&address, |d| {
            d.join_at_with(invite, device_name, &person, &mut |d, invite, report| {
                // The copy left with the invite, if there is one: the device starts from it.
                d.take_invite_copy(&invite.code, report).map(|_| ())
            })
        })
    }

    /// Joins as the household's, shared, with an invite's text: no person, not a grown-up's (the invite says so).
    /// From then on its door refuses what a shared device may not do (`limits`), until a grown-up's phone says
    /// otherwise.
    pub fn join_as_shared(&mut self, invite: &str, device_name: &str) -> SyncResult<SyncReport> {
        self.as_shared = true;
        let result = self.join(invite, device_name, Person::Nobody);
        self.as_shared = false;
        result
    }

    /// Joins as the household's always-on home hub, with an invite's text for a device that isn't a grown-up's:
    /// no person. From then on its door refuses what a hub may not write (`limits`) until a grown-up's phone lets
    /// it, one kind at a time. If the invite was a grown-up's (the signed member list says so once it's collected
    /// its own admission), it deletes its keys and its copy of the household at once and says so
    /// (`GrownUpsDevice`): no grown-up's keys stay on a hub.
    pub fn join_as_node(&mut self, invite: &str, device_name: &str) -> SyncResult<SyncReport> {
        self.as_node = true;
        let result = self.join(invite, device_name, Person::Nobody);
        self.as_node = false;
        self.refuse_grown_ups_hub()?;
        result
    }

    /// Marks this device, already one of the household's and not a grown-up's, as the household's always-on home
    /// hub, as `join_as_node` does when it joins: for a hub that joined before hubs joined as such. A grown-up's
    /// phone can still say otherwise (`device_settings.node`). Refused on a grown-up's device (`GrownUpsDevice`).
    pub fn become_node(&mut self) -> SyncResult<()> {
        match self.status()? {
            super::Status::Member {
                adult: Some(true), ..
            } => Err(SyncError::GrownUpsDevice),
            super::Status::Member { .. } => self.set_local(crate::limits::NODE_SETTING, "1"),
            super::Status::NotSetUp => Err(SyncError::NotSetUp),
            super::Status::NeedsInvite => Err(SyncError::NeedsInvite),
            super::Status::Removed { .. } => Err(SyncError::Removed),
        }
    }

    /// After a hub's join: if the member list says it's a grown-up's, deletes everything it holds for the
    /// household (its keys first among them) and refuses.
    pub(super) fn refuse_grown_ups_hub(&mut self) -> SyncResult<()> {
        if matches!(
            self.status()?,
            super::Status::Member {
                adult: Some(true),
                ..
            }
        ) {
            self.forget_household(true)?;
            return Err(SyncError::GrownUpsDevice);
        }
        Ok(())
    }

    /// Whether this device is shared, a hub, a child's or a grown-up's.
    pub fn role(&self) -> SyncResult<crate::limits::Role> {
        Ok(self.store.role()?)
    }

    /// Joins, and before collecting, runs `first` (which loads a copy, when there is one).
    pub(super) fn join_at_with(
        &mut self,
        invite: Invite,
        device_name: &str,
        person: &Person,
        first: &mut dyn FnMut(&mut Device, &Invite, &mut SyncReport) -> SyncResult<()>,
    ) -> SyncResult<SyncReport> {
        self.fresh(false)?;
        self.store.local_remove(setting::STARTING)?;
        self.ensure_identity()?;
        let id = self.identity()?;
        let join = Join::new(invite.household, &invite.code, Self::keys_of(id))?;
        let request = Signed::sign_self(join, &id.signing)?;
        let response = self.mailbox()?.join(&request).map_err(SyncError::Mailbox)?;
        let welcome = response
            .welcome
            .open(&invite.code.wrap_key())
            .map_err(|_| SyncError::BadWelcome)?;
        if welcome.household != invite.household {
            return Err(SyncError::BadWelcome);
        }
        // Keys first: if this stops before the household is recorded, joining again gets the same package.
        keys::write_ring(&mut *self.keys, &welcome.keys)?;
        self.set_members(&welcome.members)?;
        self.set_collected_to(0)?;
        self.keep_own_row(device_name, person, None, None)?;
        self.set_local(setting::AUTO_NAME, device_name)?;
        self.record_household(invite.household)?;
        let mut before = SyncReport::default();
        if self.collected_to()? == 0 {
            first(self, &invite, &mut before)?;
        }
        let mut report = self.sync()?;
        before.events.append(&mut report.events);
        report.events = before.events;
        self.compare_with_mailbox(&mut report)?;
        Ok(report)
    }

    /// After collecting, compares the list this device worked out with the mailbox's.
    fn compare_with_mailbox(&mut self, report: &mut SyncReport) -> SyncResult<()> {
        if report.stopped.is_some() {
            return Ok(());
        }
        let household = self.household_id()?;
        let Some(mine) = self.members()? else {
            return Ok(());
        };
        match self.call(&ReadMembers { household }, |m, r| m.read_members(r)) {
            // The mailbox may have moved on since; only a list for the same point can be compared.
            Ok(theirs) if theirs.as_of == mine.as_of => {
                if mine.check_same(&theirs).is_err() {
                    report.events.push(Event::ListMismatch);
                }
                Ok(())
            }
            Ok(_) => Ok(()),
            Err(e) => self.soft(e, report),
        }
    }

    /// Removes a device (adults only): makes a new household key, seals it to each device that remains and to
    /// the recovery key, and sends the removal naming the list's version; on a stale list, collects and tries
    /// again. The new key is taken from the removal as collected. Records the device's row as removed.
    ///
    /// When a person leaves, change the recovery code (`set_recovery`) first and remove their devices second:
    /// the new key is sealed to the recovery key in force, which should already be one the leaver doesn't know.
    pub fn remove_device(&mut self, device: DeviceId, by: Option<RowId>) -> SyncResult<SyncReport> {
        self.need_person_said()?;
        let me = self.device_id()?;
        for attempt in 0..=MAX_MEMBERSHIP_TRIES {
            let list = self.current_list_as_adult()?;
            let target = list
                .get(&device)
                .cloned()
                .ok_or(SyncError::NotAMember(device))?;
            if target.removed_at.is_some() {
                // Done, perhaps by an earlier try whose answer was lost.
                return self.after_removal(device, by);
            }
            if attempt == MAX_MEMBERSHIP_TRIES {
                break;
            }
            let next = list
                .key_number
                .checked_add(1)
                .ok_or(SyncError::TooManyRounds)?;
            let key = HouseholdKey::generate(next);
            // An adult's device held the recovery key: the removal carries a new one, with the words for the adults'
            // devices that remain, applied first and together with it, so the new household key is sealed only to
            // it (formats section 9). Made again from the list as it stands on every try.
            let request = if target.adult && target.removed_at.is_none() && list.recovery.is_some()
            {
                let code = match self.pending_recovery_code()? {
                    Some(c) => c,
                    None => self.new_recovery_code()?,
                };
                let set = self.recovery_set(&list, &code, Some(device))?;
                let at = Delivery {
                    number: list.as_of.saturating_add(1),
                    received: self.mailbox_now()?,
                    item: DeliveryItem::RecoverySet {
                        set: set.set.clone(),
                        words_for: vec![],
                    },
                };
                let after = list.apply(&at).map_err(SyncError::Membership)?;
                let id = self.identity()?;
                let remove =
                    Signed::sign(Remove::build(&after, device, &key)?, id.device, &id.signing)?;
                RemoveRequest {
                    remove,
                    recovery: Some(Box::new(set)),
                }
            } else {
                let id = self.identity()?;
                RemoveRequest::from(Signed::sign(
                    Remove::build(&list, device, &key)?,
                    id.device,
                    &id.signing,
                )?)
            };
            match self.call(&request, |m, r| m.remove_device(r)) {
                Ok(list) if device == me => {
                    // This device removed itself (a phone handing over to its replacement). It can't collect its
                    // own removal any more, so the mailbox's answer is what it goes by.
                    if list.get(&me).is_some_and(|m| m.removed_at.is_some()) {
                        self.set_local(setting::REMOVED, "1")?;
                        // It set the new recovery key on its way out; it keeps no words of it. The kept item is left
                        // alone: a removed device never writes it, and the person's other devices share it.
                        self.keys.delete(KeyItem::RecoveryWords)?;
                    }
                    return Ok(SyncReport {
                        stopped: Some(super::Stop::Removed),
                        ..SyncReport::default()
                    });
                }
                Ok(_)
                | Err(SyncError::Mailbox(
                    MailboxError::StaleList { .. } | MailboxError::Transport { .. },
                )) => {}
                Err(e) => return Err(e),
            }
        }
        Err(SyncError::TooManyRounds)
    }

    fn after_removal(&mut self, device: DeviceId, by: Option<RowId>) -> SyncResult<SyncReport> {
        let row = RowId::from_bytes(*device.as_bytes());
        // Recorded once: by whichever adult's device first sees its row without it.
        let recorded = self
            .store
            .row("device", &row)?
            .is_some_and(|r| !r.get("removed_at").is_null());
        if !recorded {
            let write = Write::set(
                "device",
                row,
                [("removed_at", Value::text(&self.now().to_text()))],
            );
            match self
                .store
                .save_membership(who(by), Kind::Remove, vec![write])
            {
                // The removed device never recorded its own row; the member list still says it's gone.
                Ok(_) | Err(CoreError::RowNotThere { .. }) => {}
                Err(e) => return Err(e.into()),
            }
        }
        self.sync()
    }

    /// Sets or changes the recovery code (adults only): 24 words, with every household key so far sealed to the
    /// key they make. The words are kept in secure storage until `recovery_shown`, so asking again after a lost
    /// answer sets the same words, and so the screen can show them again.
    ///
    /// When a person leaves, call this before removing their devices (`remove_device`), so the key each removal
    /// makes is sealed to a code the leaver doesn't know.
    pub fn set_recovery(&mut self) -> SyncResult<Zeroizing<String>> {
        self.set_recovery_except(None)
    }

    /// Sets a new recovery code, its words sealed to every current adult's device but `except` (one being
    /// removed).
    fn set_recovery_except(&mut self, except: Option<DeviceId>) -> SyncResult<Zeroizing<String>> {
        self.need_person_said()?;
        // Confirmed a current grown-up's device (caught up first) before any words are made: a child's device, a
        // removed one, or one that can't reach the mailbox is refused and holds nothing.
        let mut checked = Some(self.current_list_as_adult()?);
        // Words kept from before are used again only to retry a request for them not yet seen to arrive; any
        // other time, asking means new words. So a code another adult has replaced never comes back.
        let mut code = match self.pending_recovery_code()? {
            Some(c) => c,
            None => self.new_recovery_code()?,
        };
        for attempt in 0..=MAX_MEMBERSHIP_TRIES {
            let list = match checked.take() {
                Some(l) => l,
                None => self.current_list_as_adult()?,
            };
            if list.recovery.as_ref() == Some(&code.public()) {
                // Collected: `note_recovery_set` kept it, with the number that set it.
                self.store.local_remove(setting::RECOVERY_PENDING)?;
                return Ok(code.words());
            }
            if self.local(setting::RECOVERY_PENDING)?.is_none() {
                // An earlier try did arrive and someone has replaced it since: make new words.
                code = self.new_recovery_code()?;
            }
            if attempt == MAX_MEMBERSHIP_TRIES {
                break;
            }
            let set = self.recovery_set(&list, &code, except)?;
            match self.call(&set, |m, r| m.set_recovery(r)) {
                Ok(_)
                | Err(SyncError::Mailbox(
                    MailboxError::StaleList { .. } | MailboxError::Transport { .. },
                )) => {}
                Err(e) => {
                    self.store.local_remove(setting::RECOVERY_PENDING)?;
                    return Err(e);
                }
            }
        }
        Err(SyncError::TooManyRounds)
    }

    fn new_recovery_code(&mut self) -> SyncResult<RecoveryCode> {
        let c = RecoveryCode::generate();
        self.keys
            .put(KeyItem::RecoveryWords, c.words().as_bytes())?;
        self.set_local(setting::RECOVERY_PENDING, "1")?;
        Ok(c)
    }

    /// The code a request is out for, not yet seen to arrive.
    fn pending_recovery_code(&self) -> SyncResult<Option<RecoveryCode>> {
        if self.local(setting::RECOVERY_PENDING)?.is_none() {
            return Ok(None);
        }
        let Some(w) = self.keys.get(KeyItem::RecoveryWords)? else {
            return Ok(None);
        };
        let words = std::str::from_utf8(&w).map_err(|_| SyncError::BadRecoveryCode)?;
        Ok(Some(
            RecoveryCode::parse(words).map_err(|_| SyncError::BadRecoveryCode)?,
        ))
    }

    /// A recovery change was collected: if it sets the code this device has a request out for, that request
    /// arrived, whatever has happened since.
    /// A change of recovery key was collected, numbered `number`, with its boxes beside it: keeps the key if this
    /// device set it, kept it already, or was given its words (a box is checked by opening it and comparing the key
    /// it makes); otherwise drops what it kept for this household, which opens nothing new. `changed`: the key
    /// isn't the one the list had (a code set again to share it is no change).
    pub(super) fn note_recovery_set(
        &mut self,
        signed: &Signed<SetRecovery>,
        words_for: &[homefellow_protocol::membership::SealedWords],
        number: u64,
        at: Moment,
        changed: bool,
    ) -> SyncResult<()> {
        let set = &signed.body;
        let household = self.household_id()?;
        let me = self.device_id()?;
        self.recovery_set_seen(signed.signer, words_for, changed, signed.signer == me)?;
        let public = &set.recovery_key;
        if let Some(code) = self.pending_recovery_code()? {
            if &code.public() == public {
                self.store.local_remove(setting::RECOVERY_PENDING)?;
                return self.keep_recovery_key(household, number, &code, at, signed.signer);
            }
        }
        if let Some((code, _)) = self.kept_key_for(Some(household))? {
            if &code.public() == public {
                return self.keep_recovery_key(household, number, &code, at, signed.signer);
            }
        }
        if let Some(sealed) = words_for.iter().find(|w| w.device == me) {
            if let Ok(code) = sealed.open(&self.identity()?.sealing) {
                if &code.public() == public {
                    return self.keep_recovery_key(household, number, &code, at, signed.signer);
                }
            }
        }
        if let Some((_, kept)) = self.kept_key_for(Some(household))? {
            if kept < number {
                self.drop_kept_key(household)?;
            }
        }
        Ok(())
    }

    /// Only words for the current key in the collected membership can be shown.
    pub fn recovery_words(&self) -> SyncResult<Option<Zeroizing<String>>> {
        let Some(current) = self.display_key()? else {
            return Ok(None);
        };
        if let Some(code) = self.waiting_code()?.filter(|c| c.public() == current) {
            return Ok(Some(code.words()));
        }
        // Another adult may have changed the code since these words were set.
        Ok(self
            .kept_key_for(None)?
            .filter(|(code, _)| code.public() == current)
            .map(|(code, _)| code.words()))
    }

    /// A code this device set and can still offer to write down.
    pub fn recovery_waiting(&self) -> SyncResult<bool> {
        let Some(waiting) = self.waiting_code()? else {
            return Ok(false);
        };
        Ok(self
            .display_key()?
            .is_some_and(|key| key == waiting.public()))
    }

    // A stale or unreadable display copy must not block status or hide a
    // confirmed key held separately in this device's secure storage.
    fn waiting_code(&self) -> SyncResult<Option<RecoveryCode>> {
        Ok(self
            .keys
            .get(KeyItem::RecoveryWords)?
            .and_then(|bytes| RecoveryCode::parse(std::str::from_utf8(&bytes).ok()?).ok()))
    }

    fn display_key(&self) -> SyncResult<Option<RecoveryPublic>> {
        // A restored database can have an old member list and a following key
        // before the device is admitted. Neither supplies its device identity.
        let Some(identity) = &self.identity else {
            return Ok(None);
        };
        // An interrupted request may have arrived. Keep its retry material private
        // and don't offer the previous code while the outcome is uncertain.
        if self.removed()? || self.local(setting::RECOVERY_PENDING)?.is_some() {
            return Ok(None);
        }
        let Some(list) = self.members()? else {
            return Ok(None);
        };
        if self.household_opt()? != Some(list.household)
            || identity.device != self.device_id()?
            || !list.current_member(&identity.device).is_ok_and(|m| m.adult)
        {
            return Ok(None);
        }
        Ok(list.recovery)
    }

    /// Whether the household has a recovery code at all, as the member list this device holds says.
    pub fn has_recovery_code(&self) -> SyncResult<bool> {
        Ok(self.members()?.is_some_and(|l| l.recovery.is_some()))
    }

    /// Dismissing a previous sheet must not discard a request still awaiting collection.
    pub fn recovery_shown(&mut self) -> SyncResult<()> {
        if self.local(setting::RECOVERY_PENDING)?.is_none() {
            self.keys.delete(KeyItem::RecoveryWords)?;
        }
        Ok(())
    }

    /// Recovers the household on this new device from the recovery code's words alone: asks which household
    /// they're for, is admitted as an adult's device, then collects the household's changes and takes its member
    /// list and keys only from what the words can check (`recover_from_changes`): the change that set this code,
    /// anchored by the code's own key, and every checked change since. Nothing else the mailbox says is used, and
    /// nothing is sealed until that has succeeded. If it fails, the report carries a `RecoveryRefused` event.
    /// Asked again after a lost answer, it carries on with the same keys; once admitted, `sync` carries on.
    pub fn recover(
        &mut self,
        mailbox: &str,
        words: &str,
        device_name: &str,
        person: Person,
    ) -> SyncResult<SyncReport> {
        let address = MailboxAddress::parse(mailbox)?;
        self.trying_mailbox(&address, |d| d.recover_at(words, device_name, &person))
    }

    fn recover_at(
        &mut self,
        words: &str,
        device_name: &str,
        person: &Person,
    ) -> SyncResult<SyncReport> {
        let code = RecoveryCode::parse(words).map_err(|_| SyncError::BadRecoveryCode)?;
        self.fresh(true)?;
        self.store.local_remove(setting::STARTING)?;
        self.ensure_identity()?;
        let mut admitted = None;
        for _ in 0..MAX_MEMBERSHIP_TRIES {
            let lookup = match self.mailbox()?.lookup_recovery(&LookupRecovery {
                ticket_hash: code.ticket().hash(),
            }) {
                Ok(l) => l,
                Err(MailboxError::TooManyTries { retry_after }) => {
                    return Err(SyncError::WaitUntil(
                        retry_after.min(self.wait_cap(self.now())),
                    ))
                }
                Err(e) => return Err(SyncError::Mailbox(e)),
            };
            let mailbox = self.mailbox()?;
            let id = self.identity()?;
            let body = UseRecovery::new(
                &code,
                lookup.household,
                lookup.list_version,
                Self::keys_of(id),
            )?;
            match mailbox.use_recovery(&Signed::sign_self(body, &id.signing)?) {
                Ok(r) if r.household == lookup.household => {
                    admitted = Some(r.household);
                    break;
                }
                Ok(_) => return Err(SyncError::Mailbox(MailboxError::UnknownHousehold)),
                // The list moved on between the lookup and now, or this device is in already (an earlier try
                // whose answer was lost): if the mailbox lets it read the list, it's in, without the keys.
                Err(MailboxError::StaleList { .. } | MailboxError::AlreadyExists) => {
                    if self.already_in(lookup.household)? {
                        admitted = Some(lookup.household);
                        break;
                    }
                }
                Err(MailboxError::TooManyTries { retry_after }) => {
                    return Err(SyncError::WaitUntil(
                        retry_after.min(self.wait_cap(self.now())),
                    ))
                }
                Err(e) => return Err(SyncError::Mailbox(e)),
            }
        }
        // What the mailbox answers (its list, the keys it hands back) isn't used: everything comes from the
        // changes the words can check, when the device next collects.
        let household = admitted.ok_or(SyncError::TooManyRounds)?;
        keys::write_ring(&mut *self.keys, &KeyRing::new())?;
        self.keys
            .put(KeyItem::RecoveryCodeInUse, code.words().as_bytes())?;
        self.set_local(setting::RECOVERING, "1")?;
        self.store.local_remove(setting::MEMBERS)?;
        self.set_collected_to(0)?;
        self.keep_own_row(device_name, person, None, None)?;
        self.set_local(setting::AUTO_NAME, device_name)?;
        self.record_household(household)?;
        let mut report = self.sync()?;
        self.compare_with_mailbox(&mut report)?;
        Ok(report)
    }

    /// Whether this device is on the household's list already: the mailbox lets only members read it.
    fn already_in(&mut self, household: HouseholdId) -> SyncResult<bool> {
        self.set_local(setting::HOUSEHOLD, &household.to_text())?;
        let read = self.call(&ReadMembers { household }, |m, r| m.read_members(r));
        self.store.local_remove(setting::HOUSEHOLD)?;
        match read {
            Ok(_) => Ok(true),
            Err(SyncError::Mailbox(MailboxError::NotAMember)) => Ok(false),
            Err(e) => Err(e),
        }
    }
}

fn who(person: Option<RowId>) -> Who {
    match person {
        Some(p) => Who::person(p),
        None => Who::actor("homefellow"),
    }
}

fn key_text<T: serde::Serialize>(key: &T) -> SyncResult<Value> {
    match serde_json::to_value(key).map_err(homefellow_protocol::Error::from)? {
        serde_json::Value::String(s) => Ok(Value::text(&s)),
        _ => Err(SyncError::Protocol(homefellow_protocol::Error::Format(
            "a public key is written as text".into(),
        ))),
    }
}

impl Device {
    /// This device's person, from its own row in `device`; none until it's said (joined or recovered with
    /// `Person::Nobody`) or before the row is recorded.
    pub fn person(&self) -> SyncResult<Option<RowId>> {
        let me = RowId::from_bytes(*self.device_id()?.as_bytes());
        Ok(self
            .store
            .row("device", &me)?
            .and_then(|r| r.get("person").as_text().and_then(|p| RowId::parse(p).ok())))
    }

    /// The author of a change made on this device: its person. `Refused(NoPerson)` while it hasn't said whose
    /// it is (joined or recovered with `Person::Nobody`); `NotSetUp` with no household.
    pub fn author(&self) -> SyncResult<RowId> {
        match self.person()? {
            Some(p) => Ok(p),
            None if self.household()?.is_some() => Err(SyncError::Core(CoreError::Refused(
                crate::edits::Refusal::NoPerson,
            ))),
            None => Err(SyncError::NotSetUp),
        }
    }

    /// Refuses a change to who belongs while this device hasn't said whose it is (`Refused(NoPerson)`).
    pub(crate) fn need_person_said(&self) -> SyncResult<()> {
        if crate::save::person_said(&self.store.conn)? {
            Ok(())
        } else {
            Err(SyncError::Core(CoreError::Refused(
                crate::edits::Refusal::NoPerson,
            )))
        }
    }

    /// Whether this device belongs as an adult's, by the member list it holds (else its own row).
    fn adults_device(&self) -> SyncResult<bool> {
        let me = self.device_id()?;
        if let Some(m) = self.members()?.and_then(|l| l.get(&me).cloned()) {
            return Ok(m.adult);
        }
        let row = RowId::from_bytes(*me.as_bytes());
        Ok(matches!(
            self.store
                .row("device", &row)?
                .map(|r| r.get("adult").clone()),
            Some(Value::Bool(true))
        ))
    }

    /// Says whose this device is, after joining or recovering (`Person::Later`): a person already in the household
    /// (`Person::Existing`, there and not gone) or a new one (`Person::New`, with an id the caller made), saved in
    /// one entry with the device's line, by that person. Who a device can be:
    ///
    /// - a child's device (its member row isn't an adult's) only a child: an existing person whose role is child,
    ///   or a new person, saved with role child; an adult's device anyone who isn't a child, or a new grown-up
    ///   (role adult). Otherwise `Refused(NotA)`, with or without `change`.
    /// - a new name that a person who is there already goes by (compared as the name search compares) is that
    ///   person (`existing`), so two phones typing "Nora" make one Nora once the second has the first's. Two
    ///   phones saying it at the same moment, before either has the other's, can still make two.
    /// - a device that already has a different person is refused (`Refused(PersonAlreadySet)`) unless `change`;
    ///   asking again for the person it has saves nothing.
    /// - a device whose name is still the one it joined or recovered with (or one this named it) is named for the
    ///   person in the same save: "Jo's iPhone", with `device_kind` the kind of device ("iPhone"). A name set
    ///   any other way is left alone.
    ///
    /// Also refused: `Person::Nobody` or `Later` (`Refused(Blank)`), a blank or long name, someone who isn't there
    /// (`Refused(NotThere)`), something that isn't a person (`Refused(NotA)`), and a device with no household,
    /// removed, or needing an invite.
    pub fn set_device_person(
        &mut self,
        person: Person,
        change: bool,
        device_kind: &str,
        opts: &SaveOptions,
    ) -> SyncResult<PersonSet> {
        use crate::edits::{refuse, short_text, Refusal};
        match self.status()? {
            super::Status::NotSetUp => return Err(SyncError::NotSetUp),
            super::Status::NeedsInvite => return Err(SyncError::NeedsInvite),
            super::Status::Removed { .. } => return Err(SyncError::Removed),
            super::Status::Member { .. } => {}
        }
        // A family screen belongs to no one.
        if self.store.role()? == crate::limits::Role::Shared {
            return Ok(refuse(Refusal::NotOnAScreen)?);
        }
        let adult = self.adults_device()?;
        let wanted_role = if adult { "adult" } else { "child" };
        let role_of = |d: &Device, p: &RowId| -> SyncResult<Option<String>> {
            Ok(d.store
                .row("person", p)?
                .and_then(|r| r.get("role").as_text().map(str::to_owned)))
        };
        let fits = |role: Option<&str>| {
            if adult {
                role != Some("child")
            } else {
                role == Some("child")
            }
        };
        // A new name a person here already goes by is that person.
        let person = match person {
            Person::New { id, name } => match self.person_named(&name)? {
                Some(found) => (Person::Existing(found), true),
                None => (Person::New { id, name }, false),
            },
            other => (other, false),
        };
        let (person, existing) = person;
        let (id, new_name) = match &person {
            Person::Nobody | Person::Later => {
                return Ok(refuse(Refusal::Blank { field: "person" })?)
            }
            Person::Existing(p) => {
                self.store
                    .need_entity(p, Some(crate::home::EntityType::Person))?;
                if !self.store.live("entity", p)? {
                    return Ok(refuse(Refusal::NotThere {
                        table: "entity",
                        id: p.to_text(),
                    })?);
                }
                if !fits(role_of(self, p)?.as_deref()) {
                    return Ok(refuse(Refusal::NotA {
                        id: p.to_text(),
                        wanted: if adult { "grown-up" } else { "child" },
                    })?);
                }
                (p.clone(), None)
            }
            Person::New { id, name } => (
                id.clone(),
                short_text("name", name)?.as_text().map(str::to_owned),
            ),
        };
        let done = |done: Done| PersonSet {
            id: done.id,
            entry: done.entry,
            repeated: done.repeated,
            existing,
        };
        // The device's new name, if its name is still one the core gave it.
        let auto_name = self.local(setting::AUTO_NAME)?;
        let person_name = match &new_name {
            Some(n) => Some(n.clone()),
            None => self
                .store
                .row("entity", &id)?
                .and_then(|r| r.get("name").as_text().map(str::to_owned)),
        };
        let named = person_name.map(|n| Self::device_named(&n, device_kind));
        // Not recorded yet (its admission not collected): the person goes into the row's own entry.
        if let Some(json) = self.local(setting::OWN_ROW)? {
            let mut row: OwnRow =
                serde_json::from_str(&json).map_err(homefellow_protocol::Error::from)?;
            row.person = Some(id.to_text());
            if let (Some(auto), Some(named)) = (&auto_name, &named) {
                if &row.name == auto {
                    row.name = named.clone();
                    self.set_local(setting::AUTO_NAME, named)?;
                }
            }
            row.new_role = new_name.as_ref().map(|_| wanted_role.to_owned());
            row.new_person = new_name;
            let json = serde_json::to_string(&row).map_err(homefellow_protocol::Error::from)?;
            self.set_local(setting::OWN_ROW, &json)?;
            self.record_own_row()?;
            return Ok(done(Done::nothing(id)));
        }
        if let Some(saved) = self.store.repeated(opts)? {
            return Ok(done(Done::from_saved(id, &saved)));
        }
        let me = RowId::from_bytes(*self.device_id()?.as_bytes());
        if self.store.row("device", &me)?.is_none() {
            return Err(SyncError::NotSetUp);
        }
        if let Some(current) = self.person()? {
            if current == id {
                return Ok(done(Done::nothing(current)));
            }
            if !change {
                return Ok(refuse(Refusal::PersonAlreadySet)?);
            }
        }
        let mut writes = Vec::new();
        let kind = match &new_name {
            Some(name) => {
                writes.push(Write::add_with_id(
                    "entity",
                    id.clone(),
                    [("type", Value::text("person")), ("name", Value::text(name))],
                ));
                writes.push(Write::set(
                    "person",
                    id.clone(),
                    [("role", Value::text(wanted_role))],
                ));
                Kind::Add
            }
            None => Kind::Edit,
        };
        let current_name = self
            .store
            .row("device", &me)?
            .and_then(|r| r.get("name").as_text().map(str::to_owned));
        let rename = match (&auto_name, &named, &current_name) {
            (Some(auto), Some(named), Some(current)) if current == auto && current != named => {
                Some(named.clone())
            }
            _ => None,
        };
        match &rename {
            Some(name) => writes.push(Write::set(
                "device",
                me,
                [
                    ("person", Value::text(&id.to_text())),
                    ("name", Value::text(name)),
                ],
            )),
            None => writes.push(Write::set(
                "device",
                me,
                [("person", Value::text(&id.to_text()))],
            )),
        }
        let saved = self
            .store
            .save_with(Who::person(id.clone()), kind, writes, opts)?;
        if let Some(name) = &rename {
            self.set_local(setting::AUTO_NAME, name)?;
        }
        self.store.local_remove(crate::save::PERSON_PENDING)?;
        Ok(done(Done::from_saved(id, &saved)))
    }

    /// The person who is there and not gone that a name names, compared as the name search compares names
    /// (`search::search_words`); the first by id if two do.
    /// "Jo's iPhone", "Biscuit's"-style: a name ending in s takes only the apostrophe ("Thomas' iPad").
    fn device_named(person: &str, kind: &str) -> String {
        let person = person.trim();
        let kind = if kind.trim().is_empty() {
            "device"
        } else {
            kind.trim()
        };
        if person.ends_with('s') || person.ends_with('S') {
            format!("{person}' {kind}")
        } else {
            format!("{person}'s {kind}")
        }
    }

    fn person_named(&self, name: &str) -> SyncResult<Option<RowId>> {
        let want = crate::search::search_words(name);
        if want.is_empty() {
            return Ok(None);
        }
        let rows = self.store.query_rows(r#"SELECT "id", "name" FROM "entity" WHERE "type" = 'person' AND "gone" IS NOT 1 ORDER BY "id""#, &[])?;
        Ok(rows
            .iter()
            .find(|r| {
                r.get(1)
                    .and_then(|v| v.as_text())
                    .is_some_and(|n| crate::search::search_words(n) == want)
            })
            .and_then(|r| {
                r.first()
                    .and_then(|v| v.as_text())
                    .and_then(|t| RowId::parse(t).ok())
            }))
    }
}

/// What saying whose a device is did: the person (`id`), the entry to undo (none when nothing changed),
/// `repeated` for a token used before, and `existing` when a new name named someone already here.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PersonSet {
    /// The person.
    pub id: RowId,
    /// The entry recorded, if anything changed.
    pub entry: Option<homefellow_protocol::EntryId>,
    /// A token already used: nothing more was saved.
    pub repeated: bool,
    /// The name given was a person already here, who was used.
    pub existing: bool,
}
