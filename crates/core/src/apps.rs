//! Built-in destinations. Membership and device settings decide which surfaces a
//! device is allowed to use. A household switch and an installed view are separate
//! requirements. An app never grants permission to read a row or make a change.

use crate::{limits::Role, Result, Store};
use serde::Serialize;
use std::collections::BTreeMap;

/// A frame is a passive photo display. Only a board can be a Family Screen tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Personal,
    Board,
    Frame,
    Hidden,
}

#[derive(Clone, Copy)]
enum Screen {
    Lists,
    Chores,
    Frames,
    Never,
}

#[derive(Clone, Copy)]
enum Start {
    Always,
    WithChildren,
    Off,
}

macro_rules! built_ins {
    ($($app:ident: $key:literal, $title:literal, $detail:literal, $screen:ident, $start:ident;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum App { $($app,)* }

        pub const KEYS: &[&str] = &[$($key,)*];

        impl App {
            pub const ALL: &'static [Self] = &[$(Self::$app,)*];

            pub fn from_key(key: &str) -> Option<Self> {
                match key {
                    $($key => Some(Self::$app),)*
                    _ => None,
                }
            }

            pub const fn key(self) -> &'static str {
                match self { $(Self::$app => $key,)* }
            }

            pub const fn title(self) -> &'static str {
                match self { $(Self::$app => $title,)* }
            }

            pub const fn detail(self) -> &'static str {
                match self { $(Self::$app => $detail,)* }
            }

            fn start(self) -> Start {
                match self { $(Self::$app => Start::$start,)* }
            }

            const fn screen(self) -> Screen {
                match self { $(Self::$app => Screen::$screen,)* }
            }
        }
    };
}

// scripts/contracts/apps.py checks the typed IDs and library copy in each client.
built_ins! {
    Lists: "lists", "Lists", "Groceries and shared lists", Lists, Always;
    Chores: "chores", "Chores", "Chore charts, stars and rewards", Chores, WithChildren;
    Contacts: "contacts", "Address book", "Contacts and holiday cards", Never, Off;
    Photos: "photos", "Photos", "Shared photos and family frames", Frames, Off;
}

/// Only the roster on the founding device supplies this choice. Neither an
/// edit to the family nor a read of a legacy household consults setup again.
pub(crate) fn starting_apps(has_children: bool) -> Vec<&'static str> {
    App::ALL
        .iter()
        .copied()
        .filter(|app| match app.start() {
            Start::Always => true,
            Start::WithChildren => has_children,
            Start::Off => false,
        })
        .map(App::key)
        .collect()
}

/// Authorization only. A client intersects this with household.apps and
/// the destinations it actually supports. An unknown key never matches.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct AppAccess {
    pub app_access: BTreeMap<&'static str, Surface>,
    pub can_manage_apps: bool,
}

#[derive(Clone, Copy)]
struct Board {
    lists: bool,
    chores: bool,
}

impl AppAccess {
    fn for_device(role: Role, board: Option<Board>) -> Self {
        let surface = |app: App| match (role, board) {
            (Role::Node, _) | (Role::Shared, None) => Surface::Hidden,
            (Role::GrownUp | Role::Child, None) => Surface::Personal,
            (_, Some(settings)) => match app.screen() {
                Screen::Lists if settings.lists => Surface::Board,
                Screen::Chores if settings.chores => Surface::Board,
                Screen::Frames => Surface::Frame,
                _ => Surface::Hidden,
            },
        };
        Self {
            app_access: App::ALL
                .iter()
                .map(|&app| (app.key(), surface(app)))
                .collect(),
            can_manage_apps: role == Role::GrownUp && board.is_none(),
        }
    }
}

impl Store {
    /// Uses the role and settings of this copy, including a personal tablet
    /// temporarily displaying the Family Screen. Never accept these from a UI.
    pub fn app_access(&self) -> Result<AppAccess> {
        let role = self.role()?;
        let board = if self.on_family_screen()? {
            let settings = self.this_device_settings()?;
            Some(Board {
                lists: settings.lists,
                chores: settings.chores,
            })
        } else {
            None
        };
        Ok(AppAccess::for_device(role, board))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_keys_are_unique_and_unrecognized_keys_do_not_resolve() {
        let entries = AppAccess::for_device(Role::GrownUp, None).app_access;
        assert_eq!(entries.len(), crate::schema::HOUSEHOLD_APPS.len());
        for &app in App::ALL {
            assert_eq!(App::from_key(app.key()), Some(app));
            assert!(!app.title().is_empty());
            assert!(!app.detail().is_empty());
        }
        for unknown in ["", "groceries", "List", "list ", "constructor", "__proto__"] {
            assert!(App::from_key(unknown).is_none());
            assert!(!entries.contains_key(unknown));
        }
    }

    #[test]
    fn the_role_and_each_screen_switch_apply_before_local_registration() {
        use Surface::*;
        for role in [Role::GrownUp, Role::Child, Role::Shared, Role::Node] {
            let personal = AppAccess::for_device(role, None);
            assert_eq!(personal.can_manage_apps, role == Role::GrownUp);
            let expected = if matches!(role, Role::Shared | Role::Node) {
                Hidden
            } else {
                Personal
            };
            assert!(personal.app_access.values().all(|s| *s == expected));
            for lists in [false, true] {
                for chores in [false, true] {
                    let screen = AppAccess::for_device(role, Some(super::Board { lists, chores }));
                    assert!(!screen.can_manage_apps);
                    let apps = screen.app_access;
                    assert_eq!(
                        apps["lists"],
                        if lists && role != Role::Node {
                            Board
                        } else {
                            Hidden
                        }
                    );
                    assert_eq!(
                        apps["chores"],
                        if chores && role != Role::Node {
                            Board
                        } else {
                            Hidden
                        }
                    );
                    assert_eq!(apps["contacts"], Hidden);
                    assert_eq!(
                        apps["photos"],
                        if role == Role::Node { Hidden } else { Frame }
                    );
                }
            }
        }
    }
}
