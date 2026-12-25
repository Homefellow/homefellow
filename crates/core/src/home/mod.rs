//! The home: the household row, its entities (people, animals, vehicles, appliances, providers), their details,
//! other names, who looks after what, and dated notes. Typed functions over the one door; each saves only what
//! changed, takes an optional save token, and says which entry to undo.

mod appliance;
pub use appliance::{
    appliance_plan, ApplianceChoices, AppliancePlan, ApplianceReview, ApplianceTask, CareHistory,
    CareReason, CareState, PlannedReminder,
};
mod areas;
pub use areas::{AreaGuide, AreaInventory};
pub(crate) mod fields;
pub(crate) mod installation;
mod service;
mod supplies;
pub(crate) use service::jobs as service_jobs;
pub use service::{ServiceDraft, ServiceHistory, ServiceRecord, ServiceReminder};
pub use supplies::HouseholdSupply;
mod types;
mod views;
mod writes;
pub(crate) use writes::{check_revision, new_app, row_revision};

pub(crate) use types::{is_gone, known_zone, row_id_of, text_of, time_zone};
pub use types::{
    left_line, AddedWith, AnimalFields, ApplianceFields, CustomEdit, EntityChange, EntityType,
    Household, HouseholdChange, KindFields, NewEntity, NewUse, NoteChange, PageEdit, PersonFields,
    ProviderFields, ValueKind, VehicleFields, MAX_PER_SAVE, MAX_TODOS_WITH_ENTITY,
};
pub use views::{
    details_for, DetailField, EntityPage, EntitySummary, FreeDetail, HomeLists, Job, Left,
    NoteView, OtherName, Shown,
};
