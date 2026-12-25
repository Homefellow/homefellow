//! App-specific requests on personal devices. Check before delivering an
//! old reply as well as before running a new command. Family Screens have
//! stricter checks on each operation, its settings and the target row.
use crate::{
    args::Args,
    error::{Code, Failure},
    Commands,
};

use homefellow_core::apps::App;

impl Commands {
    pub fn check_personal_app(&self, name: &str, a: &Args) -> Result<(), Failure> {
        use crate::{browser_only, native_policy, AppGate};
        let policy = native_policy(name)
            .or_else(|| browser_only(name))
            .ok_or_else(|| Failure::new(Code::UnknownCommand, name))?;
        let app = match policy.app {
            AppGate::Global => return Ok(()),
            AppGate::Lists => App::Lists,
            AppGate::Chores => App::Chores,
            AppGate::Contacts => App::Contacts,
            AppGate::Photos => App::Photos,
            AppGate::Privacy => match a.raw("table").and_then(|v| v.as_str()) {
                Some("list") => App::Lists,
                _ => return Ok(()),
            },
            AppGate::Lookup => match a.raw("name").and_then(|v| v.as_str()) {
                Some("lists") => App::Lists,
                Some("address_book") => App::Contacts,
                _ => return Ok(()),
            },
        };
        if self.device.store().app_switched_off(app.key())? {
            return Err(Failure::new(
                Code::NotThere,
                "This app has been turned off.",
            ));
        }
        Ok(())
    }
}
