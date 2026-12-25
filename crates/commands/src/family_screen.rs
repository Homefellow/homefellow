//! The projection seen from a Family Screen on both personal and shared tablets.
//! A screen can only undo a recent action from this layout on this copy.
use crate::{
    args::Args,
    error::{Code, Failure},
    Commands,
};
use homefellow_core::apps::{App, Surface};
use homefellow_core::limits::Role;
use homefellow_core::DeviceAccess;
use homefellow_protocol::{RowId, Value};
use serde_json::{json, Value as Json};
use std::time::{Duration, Instant};

const SCREEN_UNDO_WINDOW: Duration = Duration::from_secs(5);

/// The device apps use the household's rounded weather coordinates and
/// V1 list status fields. The demo and initial person selector do not.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FamilyFields {
    Basic,
    Tablet,
}

/// Proof of a currently permitted target. Held only for the duration of a command.
pub struct ScreenAction {
    target: ScreenTarget,
    context: DeviceAccess,
    undo_token: Option<String>,
}

pub(crate) type ScreenEdits = std::collections::HashMap<String, (Instant, ScreenAction)>;

enum ScreenTarget {
    List(RowId),
    Todo(RowId),
    Chore,
    Event,
}

fn screen_app(store: &homefellow_core::Store, app: App, surface: Surface) -> Result<bool, Failure> {
    Ok(
        store.app_access()?.app_access.get(app.key()) == Some(&surface)
            && store.household_apps()?.get(app.key()) == Some(&true),
    )
}

impl ScreenTarget {
    fn visible(&self, store: &homefellow_core::Store) -> Result<bool, Failure> {
        Ok(match self {
            // Store::list applies Family Screen privacy to both types of tablet,
            // even when the person using this tablet owns the private list.
            Self::List(id) => {
                screen_app(store, App::Lists, Surface::Board)? && store.list(id)?.is_some()
            }
            Self::Todo(id) => {
                store.this_device_settings()?.todos
                    && store.row("todo", id)?.is_some_and(|row| {
                        !["private", "gone"]
                            .iter()
                            .any(|key| matches!(row.get(key), Value::Bool(true) | Value::Number(1)))
                    })
            }
            Self::Chore => screen_app(store, App::Chores, Surface::Board)?,
            Self::Event => store.this_device_settings()?.events_edit != "off",
        })
    }
}

impl Commands {
    /// Call before dispatch, including before using a recorded reply.
    pub fn on_family_screen(&mut self) -> Result<bool, Failure> {
        let screen = self.device.store().on_family_screen()?;
        if !screen {
            self.screen_edits.clear();
        } else if !self.screen_edits.is_empty() {
            let here = self.device_access()?;
            self.screen_edits.retain(|_, (when, offer)| {
                when.elapsed() < SCREEN_UNDO_WINDOW && offer.context == here
            });
        }
        Ok(screen)
    }

    fn device_access(&self) -> Result<DeviceAccess, Failure> {
        Ok(self.device.store().device_access()?)
    }

    /// An opaque comparison key for the local UI. Never grants authority.
    /// The store and screen checks still run for every accepted request.
    pub fn access_revision(&self) -> Result<Option<String>, Failure> {
        if !matches!(
            self.device.status()?,
            homefellow_core::Status::Member { .. }
        ) {
            return Ok(None);
        }
        Ok(Some(self.device_access()?.revision()))
    }

    /// A queued action belongs to the snapshot in which the user chose it.
    /// Check before touching the journal, including before replaying a reply.
    pub fn check_access(&self, expected: &Json) -> Result<(), Failure> {
        let Some(value) = expected
            .as_str()
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        else {
            return Err(Failure::arg("if_access must be a status access_revision"));
        };
        if self.access_revision()?.as_deref() != Some(value) {
            return Err(Failure::new(
                Code::RecordChanged,
                "This device changed. Open the latest view and try again.",
            ));
        }
        Ok(())
    }

    /// Native V1 also exposes filtered calendar, task and family-selector
    /// reads. Keep the older refusal codes while using the same target checks
    /// as the current clients. No personal editor can be opened from here.
    pub fn check_tablet_action(
        &mut self,
        name: &str,
        a: &Args,
    ) -> Result<Option<ScreenAction>, Failure> {
        let role = self.device.role()?;
        let store = self.device.store();
        let personal = role != Role::Shared;
        match name {
            "todos" | "todo" if store.this_device_settings()?.todos => return Ok(None),
            "events" => return Ok(None),
            "lookup"
                if personal
                    && a.text("name")? == "todos"
                    && store.this_device_settings()?.todos =>
            {
                return Ok(None)
            }
            "entity_page" | "notes" if personal => {
                let id = a.row("entity")?;
                let family = store.home_lists()?;
                if family
                    .people
                    .iter()
                    .chain(&family.animals)
                    .any(|p| p.id == id)
                {
                    return Ok(None);
                }
            }
            _ => {}
        }
        let failure = match self.check_screen_action(name, a) {
            Err(e) if e.code == Code::NotOnAScreen => e,
            other => return other,
        };
        let store = self.device.store();
        match name {
            "tick" if store.this_device_settings()?.todos => {
                Err(Failure::new(Code::NotThere, "This to-do is not available."))
            }
            "set_device_settings" | "remove_list_item" | "add_chore" if role == Role::Child => Err(
                Failure::new(Code::ChildsDevice, "Ask a grown-up to make this change."),
            ),
            // Pre-toggle native clients create Groceries with their first
            // item. An explicit off choice or a hidden widget always wins.
            "add_list_items"
                if a.opt_row("list")?.is_none()
                    && store.this_device_settings()?.lists
                    && store.household_apps()?.get("lists") == Some(&false)
                    && !store.app_switched_off(App::Lists.key())? =>
            {
                Ok(Some(ScreenAction {
                    target: ScreenTarget::List(homefellow_core::family_lists::groceries_id()),
                    context: self.device_access()?,
                    undo_token: None,
                }))
            }
            _ => Err(failure),
        }
    }

    /// Check the action against this screen's settings and the current data.
    pub fn check_screen_action(
        &mut self,
        name: &str,
        a: &Args,
    ) -> Result<Option<ScreenAction>, Failure> {
        self.screen_permission(name, a)?;
        self.screen_target(name, a)?
            .map(|target| {
                Ok(ScreenAction {
                    target,
                    context: self.device_access()?,
                    undo_token: None,
                })
            })
            .transpose()
    }

    /// Only a fresh save can offer Undo. Retrying a command never extends it.
    pub fn record_screen_action(&mut self, action: Option<ScreenAction>, reply: &Json) {
        if let Some(action) = action {
            if let Some(entry) = reply["entry"]
                .as_str()
                .filter(|_| reply["repeated"] != true)
            {
                self.screen_edits
                    .insert(entry.to_owned(), (Instant::now(), action));
            }
        }
    }

    fn screen_hubs(&self) -> Result<Vec<String>, Failure> {
        let mut hubs = Vec::new();
        if let Some(list) = self.device.members()? {
            for member in list.members.iter().filter(|m| m.removed_at.is_none()) {
                let id = RowId::from_bytes(*member.device.as_bytes());
                if self.device.store().node_settings(&id)?.node {
                    hubs.push((member.joined_at, id.to_text()));
                }
            }
        }
        hubs.sort();
        Ok(hubs.into_iter().map(|(_, id)| id).collect())
    }

    /// Only faces in the family selector and proofs in an enabled frame can
    /// be opened by file ID. The presence of the bytes alone grants no access.
    fn screen_file(&self, file: &RowId) -> Result<bool, Failure> {
        let store = self.device.store();
        let id = file.to_text();
        let people = store.home_lists()?;
        if people
            .people
            .iter()
            .chain(&people.animals)
            .any(|row| row.picture.as_ref() == Some(&id))
        {
            return Ok(true);
        }
        if store.household_apps()?.get("photos") == Some(&true) {
            for album in store.photo_collections(&Default::default())? {
                if store
                    .photo_collection(&album.id)?
                    .is_some_and(|frame| frame.picks.iter().any(|p| p.file.as_ref() == Some(file)))
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// These reads have smaller projections on a screen and when choosing a person.
    pub fn family_projection(
        &mut self,
        name: &str,
        a: &Args,
        fields: FamilyFields,
    ) -> Result<Json, Failure> {
        if name == "entity_page" && fields == FamilyFields::Tablet {
            // Old tablets can request a selector row as a page. Supply the
            // same face and public notes without any editable facts, links
            // or calendar data, even if the call reuses a personal read ID.
            let id = a.row("entity")?;
            a.date("today")?;
            let store = self.device.store();
            let family = store.home_lists()?;
            let row = family
                .people
                .iter()
                .chain(&family.animals)
                .find(|p| p.id == id)
                .ok_or_else(|| {
                    Failure::new(Code::NotOnAScreen, "Use a personal device for this.")
                })?;
            return Ok(json!({"page":{
                "id":row.id, "name":row.name, "picture":row.picture,"entity_type":row.entity_type,
                "left":null,"columns":[],"typed":[],"typed_unfilled":[],"free":[],"other_names":[],
                "providers":[],"looks_after":[],"notes":store.notes(&id)?, "supplies":[],"todos":[],"events":[]
            }}));
        }
        if name == "device_settings" {
            // A frame only needs to know whether its own copy has
            // a current hub for its local album choice. Keep the
            // device list and grants behind the personal boundary.
            let mut value = self.dispatch(name, a).expect("screen settings")?;
            let hubs = self.screen_hubs()?;
            if let Some(first) = hubs.first() {
                value["settings"]["hub_device"] = json!(first);
                if fields == FamilyFields::Tablet {
                    value["settings"]["hub_devices"] = json!(hubs);
                }
            }
            if fields == FamilyFields::Tablet {
                let own = RowId::from_bytes(*self.device.device_id()?.as_bytes());
                value["settings"]["device_type"] =
                    json!(self.device.store().device_type(&own)?.as_str());
            }
            return Ok(value);
        }
        if name == "home_lists" {
            // The family selector only needs names and faces. The rest of Home stays personal.
            // Never construct a personal guide or inherit a new group by default.
            let groups = self.device.store().home_lists()?;
            let mut value = json!({"lists": {
                "people": groups.people, "animals": groups.animals,
                "vehicles": [], "appliances": [], "providers": [], "gone": [],
                "people_list": groups.people_list, "animals_list": groups.animals_list,
                "vehicles_list": groups.vehicles_list,
            }});
            for group in ["people", "animals"] {
                if let Some(members) = value["lists"][group].as_array_mut() {
                    for member in members.iter_mut().filter_map(Json::as_object_mut) {
                        member.retain(|k, _| {
                            matches!(
                                k.as_str(),
                                "id" | "name"
                                    | "picture"
                                    | "colour"
                                    | "entity_type"
                                    | "kind"
                                    | "kind_label"
                                    | "lives_here"
                            )
                        });
                    }
                }
            }
            return Ok(value);
        }
        if name == "household" {
            let mut value = self.dispatch(name, a).expect("household")?;
            if let Some(row) = value["household"].as_object_mut() {
                row.retain(|k, _| {
                    matches!(
                        k.as_str(),
                        "name"
                            | "apps"
                            | "app_access"
                            | "can_manage_apps"
                            | "time_zone"
                            | "week_starts"
                            | "weather_place"
                            | "weather_unit"
                    ) || (fields == FamilyFields::Tablet
                        && matches!(
                            k.as_str(),
                            "people_list"
                                | "animals_list"
                                | "vehicles_list"
                                | "weather_lat"
                                | "weather_lon"
                        ))
                });
            }
            return Ok(value);
        }
        Err(Failure::new(
            Code::NotOnAScreen,
            "Use a personal device for this.",
        ))
    }

    // The core's write permissions follow the person's role on a personal
    // tablet. Recheck the current projection as well, including for stale
    // buttons after a sync and for the five-second Undo action.
    fn screen_target(&mut self, name: &str, a: &Args) -> Result<Option<ScreenTarget>, Failure> {
        let store = self.device.store();
        let refused = || Failure::new(Code::NotOnAScreen, "Use a personal device for this.");
        let target = match name {
            "add_list_items" => ScreenTarget::List(
                a.opt_row("list")?
                    .unwrap_or_else(homefellow_core::family_lists::groceries_id),
            ),
            "tick_list_item" => ScreenTarget::List(
                store
                    .row("list_item", &a.row("item")?)?
                    .and_then(|row| row.get("list").as_text().and_then(|v| RowId::parse(v).ok()))
                    .ok_or_else(refused)?,
            ),
            "tick" => ScreenTarget::Todo(a.row("todo")?),
            "tick_chore" => ScreenTarget::Chore,
            "add_event" => ScreenTarget::Event,
            "undo" | "undo_on_screen" => {
                let key = a.entry("entry")?.to_text();
                let (_, offer) = self
                    .screen_edits
                    .get_mut(&key)
                    .filter(|(when, offer)| {
                        when.elapsed() < SCREEN_UNDO_WINDOW
                            && (offer.undo_token.is_none() || offer.undo_token == self.current_id)
                    })
                    .ok_or_else(|| {
                        Failure::new(
                            Code::TooLateToUndo,
                            "This change can no longer be undone here.",
                        )
                    })?;
                if !offer.target.visible(store)? {
                    self.screen_edits.remove(&key);
                    return Err(refused());
                }
                // Only redelivery of this exact Undo can read its saved receipt.
                // The journal also verifies the original request's digest.
                if let Some(token) = &self.current_id {
                    offer.undo_token = Some(token.clone());
                } else {
                    self.screen_edits.remove(&key);
                }
                return Ok(None);
            }
            _ => return Ok(None),
        };
        if !target.visible(store)? {
            return Err(refused());
        }
        Ok(Some(target))
    }
    fn screen_permission(&self, name: &str, a: &Args) -> Result<(), Failure> {
        let refused = || Failure::new(Code::NotOnAScreen, "Use a personal device for this.");
        let id = RowId::from_bytes(*self.device.device_id()?.as_bytes());
        let store = self.device.store();
        if matches!(name, "device_settings" | "today_board" | "set_today_board")
            && a.opt_row("device")?.is_some_and(|v| v != id)
        {
            return Err(refused());
        }
        let personal = self.device.role()? != homefellow_core::limits::Role::Shared;
        let allowed = match name {
            // A personal tablet can leave the layout. Only change its own
            // switch. All other settings and screens stay in the personal UI.
            "set_device_settings" if personal => {
                a.row("device")? == id && a.raw("change") == Some(&json!({"family_screen":false}))
            }
            "undo" if personal => true,
            "undo_on_screen" if !personal => true,
            "due" | "today" | "event_todos" | "tick" => store.device_settings(&id)?.todos,
            "lists" | "list" | "add_list_items" | "tick_list_item" => {
                screen_app(store, App::Lists, Surface::Board)?
            }
            "chores" | "tick_chore" | "take_back_star" | "give_reward" => {
                screen_app(store, App::Chores, Surface::Board)?
            }
            "photo_collections" | "photo_collection" => {
                screen_app(store, App::Photos, Surface::Frame)?
            }
            "file_path" | "fetch_file" => self.screen_file(&a.row("file")?)?,
            "hub_photo_albums" | "hub_photo_feed" | "hub_photo_asset" => {
                self.screen_hubs()?
                    .contains(&a.device("hub_device_id")?.to_text())
                    && match name {
                        "hub_photo_feed" => a
                            .opt_text("album_id")?
                            .is_some_and(|id| !id.trim().is_empty()),
                        "hub_photo_asset" => matches!(
                            a.opt_text("size")?.as_deref(),
                            None | Some("thumb" | "display")
                        ),
                        _ => true,
                    }
            }
            "set_event_for" | "change_event" | "change_own_event" | "remove_own_event" => {
                store.this_device_settings()?.events_edit != "off"
            }
            "agenda" | "week_around" | "today_board" | "set_today_board" | "home_lists"
            | "household" | "colours" | "event" | "add_event" | "check_screen_code" | "status"
            | "device_settings" => true,
            _ => false,
        };
        allowed.then_some(()).ok_or_else(refused)
    }
}
