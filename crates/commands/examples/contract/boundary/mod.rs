//! Presence describes the wire, independently of whether a current editor
//! offers a legacy form. Domain decoders apply additional cross-field checks.
use homefellow_commands::error::Code;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Contracts {
    pub types: BTreeMap<String, Value>,
    pub aliases: BTreeMap<String, Value>,
    pub alternatives: BTreeMap<String, Value>,
    pub choices: BTreeMap<String, Value>,
    pub bases: BTreeMap<String, Value>,
    pub variants: BTreeMap<String, Value>,
    pub browser: BTreeMap<&'static str, Value>,
    pub commands: BTreeMap<&'static str, Value>,
}

impl Contracts {
    fn record(&mut self, name: &str, base: Option<&str>, fields: Value) -> String {
        if let Some(parent) = base {
            self.bases.insert(name.to_string(), json!(parent));
        }
        let mut all = base.map_or_else(|| json!({}), |base| self.types[base].clone());
        for (key, value) in fields.as_object().unwrap() {
            assert!(all.get(key).is_none(), "duplicate {name}.{key}");
            all[key] = value.clone();
        }
        assert!(
            self.types.insert(name.to_owned(), all).is_none(),
            "duplicate {name}"
        );
        name.to_owned()
    }

    /// One non-null field, or none when clearing the selection is valid.
    fn alternatives(&mut self, record: &str, keys: &[&str], reset: bool) {
        let rule = json!({"keys":keys,"reset":reset});
        assert!(self.alternatives.insert(record.into(), rule).is_none());
    }

    /// Most operations share their full structure. Browser-only forms
    /// (e.g. selected files and the in-memory mailbox) are explicit here.
    fn browser(&mut self, name: &'static str, input: &str, output: &str) {
        let spec = json!({"request":input, "success":output});
        assert!(self.browser.insert(name, spec).is_none());
    }

    fn command(
        &mut self,
        name: &'static str,
        owner: &str,
        shapes: [String; 2],
        policy: [&str; 3],
        refresh: &[&str],
    ) {
        let [role, intent, retry] = policy;
        let [request, success] = shapes;
        let cancellation = match retry {
            "ReadAgain" => "Drop",
            "Transient" => "Close",
            "OneTime" => "WithholdSecret",
            "Resume" => "ResumeAtOffset",
            _ => "Reconcile",
        };
        let mut expected = vec![Code::BadArgument, Code::Storage, Code::RecordChanged];
        if retry == "ActorAndPayload" {
            expected.push(Code::IdReused);
        }
        if role == "Adult" {
            expected.extend([Code::ChildsDevice, Code::NotOnAScreen]);
        }
        if name == "merge_people" {
            expected.extend([Code::MergeWithItself, Code::ChoreOriginUnknown]);
        }
        if name == "mark_gone" {
            expected.push(Code::OutOfRange);
        }
        if name == "notifications_scheduled" {
            expected.push(Code::PlanChanged);
        }
        let reasons = expected.into_iter().map(Code::as_str).collect::<Vec<_>>();
        let condition = match role {
            "Setup" => "Admission",
            "Device" => "CurrentDevice",
            _ => "DeviceAccess",
        };
        let mut model = json!({
            "owner":owner, "request":request, "success":success, "role":role, "intent":intent,
            "condition":condition, "retry":retry, "cancellation":cancellation, "invalidate":refresh,
            "refusal":"Failure", "expected":reasons,
        });
        match name {
            "invite" => model["secret"] = json!("invite"),
            "set_recovery" => model["secret"] = json!("words"),
            _ => {}
        }
        assert!(
            self.commands.insert(name, model).is_none(),
            "duplicate {name}"
        );
    }
}

fn model(command: &str, suffix: &str) -> String {
    let mut name = String::new();
    for word in command.split('_') {
        name.push_str(&word[..1].to_ascii_uppercase());
        name.push_str(&word[1..]);
    }
    name.push_str(suffix);
    name
}

macro_rules! fields {
    ($($key:ident: $kind:tt $($mode:ident)?),* $(,)?) => {{
        let pairs: &[(&str, Value)] = &[$(
            (stringify!($key).trim_start_matches("r#"), fields!(@one $kind $($mode)?)),
        )*];
        let data: Value = pairs.iter().cloned().collect();
        assert_eq!(pairs.len(), data.as_object().unwrap().len(), "duplicate field");
        data
    }};
    (@one [$ty:ident] $($mode:ident)?) => {
        json!({"type":stringify!($ty), "list":true, "presence":fields!(@mode $($mode)?)})
    };
    (@one $ty:ident $($mode:ident)?) => {
        json!({"type":stringify!($ty), "list":false, "presence":fields!(@mode $($mode)?)})
    };
    (@mode) => { "Required" };
    (@mode $mode:ident) => { stringify!($mode) };
}

macro_rules! define {
    ($c:ident; $($name:ident $(: $parent:ident)? { $($fields:tt)* })*) => {
        $($c.record(stringify!($name), define!(@base $($parent)?), fields!($($fields)*));)*
    };
    (@base) => { None };
    (@base $name:ident) => { Some(stringify!($name)) };
}

// Operations whose legacy fields are alternatives or dictionaries.
macro_rules! aliases {
    ($c:ident; $($name:ident $form:ident [$($part:ident),+ $(,)?])*) => {
        $({
            let spec = json!({"form":stringify!($form), "members":[$(stringify!($part)),+]});
            assert!($c.aliases.insert(stringify!($name).into(), spec).is_none());
        })*
    };
}

macro_rules! variants {
    ($c:ident; $($name:ident [$($word:literal),+ $(,)?])*) => {
        $(assert!($c.variants.insert(stringify!($name).into(), json!([$($word),*])).is_none());)*
    };
}

// Each arm names the rest of the object. The tag itself stays on the wire.
macro_rules! tagged {
    ($c:ident; $($name:ident [$tag:ident] { $($word:literal => $arm:ident),+ $(,)? })*) => {
        $({
            let pairs = [$(($word, stringify!($arm))),*];
            let cases: Value = pairs.iter().copied().collect();
            assert_eq!(pairs.len(), cases.as_object().unwrap().len());
            let spec = json!({"tag":stringify!($tag).trim_start_matches("r#"), "cases":cases});
            assert!($c.choices.insert(stringify!($name).into(), spec).is_none());
        })*
    };
}

macro_rules! operations {
    ($c:ident, $owner:literal; $(
        $name:ident [$role:ident $intent:ident $retry:ident] $request:tt => $reply:tt [$($read:ident),*];
    )*) => {$({
        let request = operations!(@type $c $name "Input" $request);
        let reply = operations!(@type $c $name "Output" $reply);
        $c.command(stringify!($name), $owner, [request, reply],
            [stringify!($role), stringify!($intent), stringify!($retry)], &[$(stringify!($read)),*]);
    })*};
    (@type $c:ident $name:ident $suffix:literal {}) => { "NoFields".to_string() };
    (@type $c:ident $name:ident $suffix:literal { $($fields:tt)* }) => {
        $c.record(&super::model(stringify!($name), $suffix), None, fields!($($fields)*))
    };
    (@type $c:ident $name:ident $suffix:literal $kind:ident) => { stringify!($kind).to_string() };
}

mod ask;
mod edits;
mod identity;

mod family;

mod collections;

mod calendar;

mod views;

mod auxiliary;

mod browser;

mod web_actions;

pub(super) fn contracts() -> Contracts {
    let mut contracts = Contracts::default();
    identity::declare(&mut contracts);
    ask::declare(&mut contracts);
    edits::declare(&mut contracts);
    family::declare(&mut contracts);
    collections::declare(&mut contracts);
    calendar::declare(&mut contracts);
    views::declare(&mut contracts);
    auxiliary::declare(&mut contracts);
    browser::declare(&mut contracts);
    web_actions::declare(&mut contracts);
    contracts
}
