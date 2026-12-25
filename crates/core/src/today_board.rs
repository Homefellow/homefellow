//! The unified composable Today Bento board (ADR 006): shared widget placements, style variants,
//! starter presets, and deterministic sane defaults computed once in the core so macOS, iOS/iPadOS,
//! Android, and Family Screens all agree on the same layout contract.
//!
//! Each device stores an optional JSON [`TodayBoard`] in `device_settings.today_board`. When unset,
//! the core derives a balanced `12×2` board from the household's shape (whether children live here
//! and which `household_app` modules are enabled) and that device's screen-visibility toggles.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use homefellow_protocol::{Kind, RowId, Value};

use crate::edits::{refuse, Done, Refusal};
use crate::error::Result;
use crate::limits::{Role, Through};
use crate::save::{SaveOptions, Who, Write};
use crate::store::Store;

/// Maximum number of widget entries stored on one Today board.
pub const MAX_WIDGETS: usize = 24;
/// Maximum byte length of a serialized `device_settings.today_board` JSON payload.
pub const MAX_BOARD_BYTES: usize = 8192;
/// Maximum character length of a widget id, variant id, or preset id.
const MAX_IDENT_CHARS: usize = 40;

/// Grid footprint of one card in the landscape `12×2` Bento grid.
/// Portrait tablets/frames map these cleanly onto a `6×3` grid; phones stack cards vertically in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WidgetSize {
    /// 6 columns × 2 rows (full left or right half).
    #[serde(rename = "6x2")]
    LeftHalf,
    /// 12 columns × 1 row (full top or bottom band).
    #[serde(rename = "12x1")]
    TopWide,
    /// 8 columns × 1 row (wide horizontal card).
    #[serde(rename = "8x1")]
    Wide,
    /// 6 columns × 1 row (half-width row card).
    #[serde(rename = "6x1")]
    Medium,
    /// 4 columns × 1 row (one-third width card).
    #[serde(rename = "4x1")]
    Compact,
    /// 3 columns × 1 row (quarter-width card).
    #[serde(rename = "3x1")]
    Quarter,
}

/// One card placement on a Today Bento board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetPlacement {
    /// Widget identifier (e.g. `"schedule"`, `"todos"`, `"chores"`, `"groceries"`, `"photo"`, `"note"`).
    /// Unknown identifiers from newer builds are preserved round-trip so older builds don't drop them.
    pub id: String,
    /// Whether this card is currently shown on Today.
    pub on: bool,
    /// Visual style variant over the same underlying data (e.g. `"timeline"`, `"person"`, `"threeday"`).
    pub variant: String,
    /// Footprint in the `12×2` grid.
    pub size: WidgetSize,
}

/// A saved Today Bento configuration stored as JSON in `device_settings.today_board`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TodayBoard {
    /// Name of the starter preset if one was applied without further edits (`"family"`, `"nori"`,
    /// `"skylight"`, `"minimal"`), or `None` when customized by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Ordered card placements.
    pub widgets: Vec<WidgetPlacement>,
}

/// One selectable style variant for a widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VariantOption {
    pub id: &'static str,
    pub label: &'static str,
}

/// One selectable grid size for a widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SizeOption {
    pub size: WidgetSize,
    pub label: &'static str,
}

/// Metadata describing one built-in Today card and its supported variants and sizes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetSpec {
    pub id: &'static str,
    pub name: &'static str,
    /// Optional `household_app` required for this card (`None` for core cards always available).
    pub app: Option<&'static str>,
    pub variants: Vec<VariantOption>,
    pub sizes: Vec<SizeOption>,
}

/// Metadata for a starter Bento preset offered in Customize.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PresetSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
}

/// The resolved Today Bento board for one device, ready for any app to render.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolvedTodayBoard {
    /// The device this board belongs to.
    pub device: RowId,
    /// Whether a custom layout or preset has been explicitly saved on `device_settings.today_board`.
    pub customized: bool,
    /// Active preset id when matching a starter preset, else `None`.
    pub preset: Option<String>,
    /// Ordered placements, filtered to apps enabled for this household and device, with newly
    /// available household app cards appended (off) so Customize can toggle them on.
    pub widgets: Vec<WidgetPlacement>,
    /// Available starter presets.
    pub presets: Vec<PresetSpec>,
    /// Built-in card catalog (filtered to apps currently available on this device).
    pub catalog: Vec<WidgetSpec>,
}

/// Built-in widget catalog (core + currently shipped household apps).
pub fn full_catalog() -> Vec<WidgetSpec> {
    vec![
        WidgetSpec {
            id: "schedule",
            name: "Calendar",
            app: None,
            variants: vec![
                VariantOption {
                    id: "timeline",
                    label: "Timeline",
                },
                VariantOption {
                    id: "person",
                    label: "By person",
                },
                VariantOption {
                    id: "threeday",
                    label: "Three days",
                },
            ],
            sizes: vec![
                SizeOption {
                    size: WidgetSize::LeftHalf,
                    label: "Left half",
                },
                SizeOption {
                    size: WidgetSize::TopWide,
                    label: "Top wide",
                },
                SizeOption {
                    size: WidgetSize::Wide,
                    label: "Wide",
                },
            ],
        },
        WidgetSpec {
            id: "todos",
            name: "To-dos",
            app: None,
            variants: vec![
                VariantOption {
                    id: "list",
                    label: "Checklist",
                },
                VariantOption {
                    id: "compact",
                    label: "Compact",
                },
            ],
            sizes: vec![
                SizeOption {
                    size: WidgetSize::Medium,
                    label: "Medium",
                },
                SizeOption {
                    size: WidgetSize::Compact,
                    label: "Compact",
                },
                SizeOption {
                    size: WidgetSize::Quarter,
                    label: "Quarter",
                },
            ],
        },
        WidgetSpec {
            id: "chores",
            name: "Chores",
            app: Some("chores"),
            variants: vec![
                VariantOption {
                    id: "dots",
                    label: "Icon dots",
                },
                VariantOption {
                    id: "list",
                    label: "Named list",
                },
            ],
            sizes: vec![
                SizeOption {
                    size: WidgetSize::Medium,
                    label: "Medium",
                },
                SizeOption {
                    size: WidgetSize::Compact,
                    label: "Compact",
                },
                SizeOption {
                    size: WidgetSize::Quarter,
                    label: "Quarter",
                },
            ],
        },
        WidgetSpec {
            id: "groceries",
            name: "Groceries",
            app: Some("lists"),
            variants: vec![
                VariantOption {
                    id: "list",
                    label: "Checklist",
                },
                VariantOption {
                    id: "twocol",
                    label: "Two columns",
                },
            ],
            sizes: vec![
                SizeOption {
                    size: WidgetSize::Quarter,
                    label: "Quarter",
                },
                SizeOption {
                    size: WidgetSize::Compact,
                    label: "Compact",
                },
                SizeOption {
                    size: WidgetSize::Medium,
                    label: "Medium",
                },
            ],
        },
        WidgetSpec {
            id: "photo",
            name: "Family photo",
            app: Some("photos"),
            variants: vec![VariantOption {
                id: "frame",
                label: "Photo",
            }],
            sizes: vec![
                SizeOption {
                    size: WidgetSize::Quarter,
                    label: "Quarter",
                },
                SizeOption {
                    size: WidgetSize::Compact,
                    label: "Compact",
                },
            ],
        },
        WidgetSpec {
            id: "note",
            name: "Family note",
            app: None,
            variants: vec![VariantOption {
                id: "sticky",
                label: "Note",
            }],
            sizes: vec![
                SizeOption {
                    size: WidgetSize::Quarter,
                    label: "Quarter",
                },
                SizeOption {
                    size: WidgetSize::Compact,
                    label: "Compact",
                },
            ],
        },
    ]
}

/// Starter presets offered in Customize.
pub fn starter_presets() -> Vec<PresetSpec> {
    vec![
        PresetSpec {
            id: "family",
            label: "Young family",
            description: "Timeline on the left with to-dos, chores, and groceries beside it.",
        },
        PresetSpec {
            id: "nori",
            label: "By person",
            description: "One column per person across the top, with essentials below.",
        },
        PresetSpec {
            id: "skylight",
            label: "Three days",
            description: "Three-day calendar with weather across the top, lists and chores below.",
        },
        PresetSpec {
            id: "minimal",
            label: "Just the basics",
            description: "Calm timeline, to-dos, groceries, and a warm family photo.",
        },
    ]
}

/// Whether a widget is allowed given household apps and per-device visibility switches.
#[derive(Debug, Clone, Copy)]
pub struct Visibility {
    pub chores_app: bool,
    pub lists_app: bool,
    pub photos_app: bool,
    pub device_chores: bool,
    pub device_lists: bool,
    pub device_todos: bool,
}

impl Visibility {
    pub fn from_maps(
        apps: &BTreeMap<String, bool>,
        device_chores: bool,
        device_lists: bool,
        device_todos: bool,
    ) -> Self {
        Self {
            chores_app: apps.get("chores").copied().unwrap_or(false),
            lists_app: apps.get("lists").copied().unwrap_or(false),
            photos_app: apps.get("photos").copied().unwrap_or(false),
            device_chores,
            device_lists,
            device_todos,
        }
    }

    pub fn allows(&self, widget_id: &str) -> bool {
        match widget_id {
            "chores" => self.chores_app && self.device_chores,
            "groceries" => self.lists_app && self.device_lists,
            "todos" => self.device_todos,
            "photo" => self.photos_app,
            // Unknown future widgets pass through so newer builds keep them intact.
            _ => true,
        }
    }
}

fn wp(id: &str, on: bool, variant: &str, size: WidgetSize) -> WidgetPlacement {
    WidgetPlacement {
        id: id.into(),
        on,
        variant: variant.into(),
        size,
    }
}

/// Builds a named starter preset adapted to what is enabled for this household and device.
pub fn preset_board(name: &str, vis: Visibility) -> Option<TodayBoard> {
    let chores = vis.allows("chores");
    let groceries = vis.allows("groceries");
    let todos = vis.allows("todos");
    let photo = vis.allows("photo");

    let widgets = match name {
        "family" => {
            // Left half: Calendar timeline. Right half (6×2): balanced rows from enabled modules.
            let mut list = vec![wp("schedule", true, "timeline", WidgetSize::LeftHalf)];
            if todos {
                list.push(wp(
                    "todos",
                    true,
                    "list",
                    if chores {
                        WidgetSize::Quarter
                    } else {
                        WidgetSize::Medium
                    },
                ));
            }
            if chores {
                list.push(wp(
                    "chores",
                    true,
                    "dots",
                    if todos {
                        WidgetSize::Quarter
                    } else {
                        WidgetSize::Medium
                    },
                ));
            }
            if groceries {
                list.push(wp("groceries", true, "list", WidgetSize::Quarter));
            }
            if photo {
                list.push(wp(
                    "photo",
                    true,
                    "frame",
                    if groceries {
                        WidgetSize::Quarter
                    } else {
                        WidgetSize::Medium
                    },
                ));
            }
            list.push(wp(
                "note",
                !photo,
                "sticky",
                if groceries {
                    WidgetSize::Quarter
                } else {
                    WidgetSize::Medium
                },
            ));
            list
        }
        "nori" => {
            let bottom_count = usize::from(todos) + usize::from(chores) + usize::from(groceries);
            let bottom_size = match bottom_count {
                0 | 1 => WidgetSize::Medium,
                2 => WidgetSize::Medium,
                _ => WidgetSize::Compact,
            };
            let mut list = vec![wp("schedule", true, "person", WidgetSize::TopWide)];
            if todos {
                list.push(wp("todos", true, "list", bottom_size));
            }
            if chores {
                list.push(wp("chores", true, "dots", bottom_size));
            }
            if groceries {
                list.push(wp("groceries", true, "list", bottom_size));
            }
            if bottom_count < 2 {
                if photo {
                    list.push(wp("photo", true, "frame", WidgetSize::Medium));
                } else {
                    list.push(wp("note", true, "sticky", WidgetSize::Medium));
                }
            }
            list
        }
        "skylight" => {
            let bottom_count = usize::from(chores) + usize::from(groceries) + usize::from(todos);
            let bottom_size = if bottom_count >= 3 {
                WidgetSize::Compact
            } else {
                WidgetSize::Medium
            };
            let mut list = vec![wp("schedule", true, "threeday", WidgetSize::TopWide)];
            if chores {
                list.push(wp("chores", true, "list", bottom_size));
            }
            if groceries {
                list.push(wp("groceries", true, "list", bottom_size));
            }
            if todos {
                list.push(wp("todos", true, "list", bottom_size));
            }
            if bottom_count < 2 {
                if photo {
                    list.push(wp("photo", true, "frame", WidgetSize::Medium));
                } else {
                    list.push(wp("note", true, "sticky", WidgetSize::Medium));
                }
            }
            list
        }
        "minimal" => {
            let mut list = vec![wp("schedule", true, "timeline", WidgetSize::LeftHalf)];
            if todos {
                list.push(wp("todos", true, "list", WidgetSize::Medium));
            }
            if groceries {
                list.push(wp(
                    "groceries",
                    true,
                    "list",
                    if photo {
                        WidgetSize::Quarter
                    } else {
                        WidgetSize::Medium
                    },
                ));
            }
            if photo {
                list.push(wp(
                    "photo",
                    true,
                    "frame",
                    if groceries {
                        WidgetSize::Quarter
                    } else {
                        WidgetSize::Medium
                    },
                ));
            }
            if !groceries && !photo {
                list.push(wp("note", true, "sticky", WidgetSize::Medium));
            }
            list
        }
        _ => return None,
    };

    Some(TodayBoard {
        preset: Some(name.into()),
        widgets,
    })
}

/// Deterministic sane default Today board for a household and device.
pub fn default_board(has_children: bool, vis: Visibility) -> TodayBoard {
    let chosen = if has_children && vis.allows("chores") {
        "family"
    } else {
        "minimal"
    };
    preset_board(chosen, vis).expect("built-in preset")
}

/// Resolves a saved (or default) board against currently enabled apps and device visibility:
/// filters out widgets whose app is off, and appends newly available built-in widgets as `on: false`.
pub fn resolve_widgets(board: &TodayBoard, vis: Visibility) -> Vec<WidgetPlacement> {
    let mut out: Vec<WidgetPlacement> = board
        .widgets
        .iter()
        .filter(|w| vis.allows(&w.id))
        .cloned()
        .collect();
    let have: BTreeSet<String> = out.iter().map(|w| w.id.clone()).collect();
    for spec in full_catalog() {
        if !vis.allows(spec.id) || have.contains(spec.id) {
            continue;
        }
        let default_variant = spec.variants.first().map(|v| v.id).unwrap_or("list");
        let default_size = spec
            .sizes
            .first()
            .map(|s| s.size)
            .unwrap_or(WidgetSize::Quarter);
        out.push(wp(spec.id, false, default_variant, default_size));
    }
    out
}

fn valid_ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_IDENT_CHARS
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Validates a custom [`TodayBoard`] before writing it to `device_settings.today_board`.
pub fn validate_board(board: &TodayBoard) -> Result<()> {
    if board.widgets.is_empty() || board.widgets.len() > MAX_WIDGETS {
        return refuse(Refusal::OutOfRange {
            field: "today_board",
        });
    }
    if let Some(p) = &board.preset {
        if !valid_ident(p) {
            return refuse(Refusal::OutOfRange { field: "preset" });
        }
    }
    let mut seen = BTreeSet::new();
    for w in &board.widgets {
        if !valid_ident(&w.id) || !valid_ident(&w.variant) || !seen.insert(w.id.as_str()) {
            return refuse(Refusal::OutOfRange {
                field: "today_board",
            });
        }
        // For built-in widgets, verify the chosen variant is one of its known variants.
        if let Some(spec) = full_catalog().into_iter().find(|s| s.id == w.id) {
            if !spec.variants.iter().any(|v| v.id == w.variant) {
                return refuse(Refusal::OutOfRange {
                    field: "today_board",
                });
            }
        }
    }
    let serialized = serde_json::to_string(board).map_err(|_| {
        crate::error::CoreError::Refused(Refusal::OutOfRange {
            field: "today_board",
        })
    })?;
    if serialized.len() > MAX_BOARD_BYTES {
        return refuse(Refusal::OutOfRange {
            field: "today_board",
        });
    }
    Ok(())
}

impl Store {
    fn has_children_here(&self) -> Result<bool> {
        let found: bool = self.conn.query_row(
            r#"SELECT EXISTS (
                SELECT 1 FROM "entity" e
                JOIN "person" p ON p."entity" = e."id"
                WHERE p."role" = 'child' AND e."gone" IS NOT 1
            )"#,
            [],
            |r| r.get(0),
        )?;
        Ok(found)
    }

    fn stored_today_board(&self, device: &RowId) -> Result<Option<TodayBoard>> {
        let raw: Option<String> = self
            .conn
            .query_row(
                r#"SELECT "today_board" FROM "device_settings" WHERE "id" = ?1 AND "gone" IS NOT 1"#,
                [device.to_text()],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let Some(text) = raw else {
            return Ok(None);
        };
        // Corrupt or unreadable JSON falls back quietly to the sane default rather than crashing Today.
        Ok(serde_json::from_str::<TodayBoard>(&text).ok())
    }

    /// The resolved Today Bento board for `device`, filtered to enabled household apps and that
    /// device's visibility toggles.
    pub fn today_board(&self, device: &RowId) -> Result<ResolvedTodayBoard> {
        let settings = self.device_settings(device)?;
        let apps = self.household_apps()?;
        let vis = Visibility::from_maps(&apps, settings.chores, settings.lists, settings.todos);
        let stored = self.stored_today_board(device)?;
        let customized = stored.is_some();
        let base = match stored {
            Some(b) => b,
            None => default_board(self.has_children_here()?, vis),
        };
        let widgets = resolve_widgets(&base, vis);
        let catalog = full_catalog()
            .into_iter()
            .filter(|s| s.app.is_none_or(|_| vis.allows(s.id)) && vis.allows(s.id))
            .collect();
        Ok(ResolvedTodayBoard {
            device: device.clone(),
            customized,
            preset: base.preset,
            widgets,
            presets: starter_presets(),
            catalog,
        })
    }

    /// This device's own resolved Today Bento board.
    pub fn this_today_board(&self) -> Result<ResolvedTodayBoard> {
        let me = crate::limits::me(&self.conn)?;
        self.today_board(&me)
    }

    /// Sets (or resets) the Today Bento board for `device`, synced via `device_settings.today_board`.
    ///
    /// - Pass `board: Some(&b)` to save a custom layout, or `preset: Some("nori")` to apply a starter
    ///   preset, or `(None, None)` to reset back to the household's automatic default.
    /// - A grown-up may set their own device or any other device (such as a shared Family Screen).
    /// - A child's device may customize only its own board (`limits::OWN_SCREEN_SETTINGS`).
    /// - A shared Family Screen may customize its own board with the grown-ups' 4-digit `code`.
    pub fn set_today_board(
        &mut self,
        who: &Who,
        device: &RowId,
        board: Option<&TodayBoard>,
        preset: Option<&str>,
        code: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(device.clone(), &saved));
        }
        if board.is_some() && preset.is_some() {
            return refuse(Refusal::OutOfRange {
                field: "today_board",
            });
        }
        let me = crate::limits::me(&self.conn)?;
        let role = self.role()?;
        let (effective_who, through) = if role == Role::Shared {
            if *device != me {
                return refuse(Refusal::NotOnAScreen);
            }
            let Some(code) = code else {
                return refuse(Refusal::NeedsCode);
            };
            self.check_screen_code(code)?;
            (Who::actor("screen"), Through::ScreenCode)
        } else {
            (who.clone(), Through::Door)
        };

        let value = match (board, preset) {
            (Some(b), None) => {
                validate_board(b)?;
                let json = serde_json::to_string(b).map_err(|_| {
                    crate::error::CoreError::Refused(Refusal::OutOfRange {
                        field: "today_board",
                    })
                })?;
                Value::text(&json)
            }
            (None, Some(name)) => {
                let settings = self.device_settings(device)?;
                let apps = self.household_apps()?;
                let vis =
                    Visibility::from_maps(&apps, settings.chores, settings.lists, settings.todos);
                let Some(built) = preset_board(name, vis) else {
                    return refuse(Refusal::OutOfRange { field: "preset" });
                };
                let json = serde_json::to_string(&built).map_err(|_| {
                    crate::error::CoreError::Refused(Refusal::OutOfRange {
                        field: "today_board",
                    })
                })?;
                Value::text(&json)
            }
            (None, None) => Value::Null,
            (Some(_), Some(_)) => unreachable!(),
        };

        let there = self.live("device_settings", device)?;
        let write = if there {
            Write::set(
                "device_settings",
                device.clone(),
                vec![("today_board", value)],
            )
        } else {
            Write::add_with_id(
                "device_settings",
                device.clone(),
                vec![("device", Value::from(device)), ("today_board", value)],
            )
        };
        let saved = self.save_through(
            effective_who,
            if there { Kind::Edit } else { Kind::Add },
            vec![write],
            opts,
            through,
        )?;
        Ok(Done::from_saved(device.clone(), &saved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_board_switches_between_family_and_minimal() {
        let mut apps = BTreeMap::new();
        apps.insert("lists".into(), true);
        apps.insert("chores".into(), true);
        apps.insert("photos".into(), true);
        let vis = Visibility::from_maps(&apps, true, true, true);

        let with_kids = default_board(true, vis);
        assert_eq!(with_kids.preset.as_deref(), Some("family"));
        assert!(with_kids.widgets.iter().any(|w| w.id == "chores" && w.on));

        let no_kids = default_board(false, vis);
        assert_eq!(no_kids.preset.as_deref(), Some("minimal"));
        assert!(!no_kids.widgets.iter().any(|w| w.id == "chores" && w.on));
    }

    #[test]
    fn resolve_filters_disabled_apps_and_appends_new_ones_off() {
        let mut apps = BTreeMap::new();
        apps.insert("lists".into(), true);
        apps.insert("chores".into(), false);
        apps.insert("photos".into(), true);
        let vis = Visibility::from_maps(&apps, true, true, true);

        let saved = TodayBoard {
            preset: None,
            widgets: vec![
                wp("schedule", true, "person", WidgetSize::TopWide),
                wp("chores", true, "dots", WidgetSize::Compact),
                wp("groceries", true, "list", WidgetSize::Compact),
            ],
        };
        let resolved = resolve_widgets(&saved, vis);
        assert!(!resolved.iter().any(|w| w.id == "chores"));
        assert!(resolved
            .iter()
            .any(|w| w.id == "schedule" && w.on && w.variant == "person"));
        assert!(resolved.iter().any(|w| w.id == "photo" && !w.on));
        assert!(resolved.iter().any(|w| w.id == "todos" && !w.on));
    }

    #[test]
    fn validate_rejects_bad_variants_and_duplicates() {
        let bad_variant = TodayBoard {
            preset: None,
            widgets: vec![wp("schedule", true, "bogus", WidgetSize::LeftHalf)],
        };
        assert!(validate_board(&bad_variant).is_err());

        let dup = TodayBoard {
            preset: None,
            widgets: vec![
                wp("schedule", true, "timeline", WidgetSize::LeftHalf),
                wp("schedule", true, "person", WidgetSize::TopWide),
            ],
        };
        assert!(validate_board(&dup).is_err());

        // Forward-compatible unknown widget id (e.g. future "meals" app) passes validation.
        let future = TodayBoard {
            preset: None,
            widgets: vec![
                wp("schedule", true, "timeline", WidgetSize::LeftHalf),
                wp("meals", true, "cozy", WidgetSize::Quarter),
            ],
        };
        assert!(validate_board(&future).is_ok());
    }
}
