use super::*;
use serde_json::{json, Value};

fn read(input: Value) -> Value {
    let mut facts = json!({"people":[], "animals":[], "vehicles":[], "appliances":[], "providers":[], "vehicles_list":"unknown"});
    facts
        .as_object_mut()
        .unwrap()
        .extend(input.as_object().unwrap().clone());
    let inventory: AreaInventory = serde_json::from_value(facts).unwrap();
    serde_json::to_value(inventory.guide()).unwrap()
}

fn kinds(guide: &Value, area: &str) -> Vec<(String, Option<String>)> {
    guide["areas"][area]["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["kind"].as_str().unwrap().to_owned(),
                p["subject"].as_str().map(str::to_string),
            )
        })
        .collect()
}

#[test]
fn catalog_covers_the_schema_and_does_not_offer_other_or_unknown_as_a_prompt() {
    let ids = |table, column| {
        crate::labels::choices(table, column)
            .unwrap()
            .into_iter()
            .map(|c| c.id)
            .filter(|k| k != "other")
            .collect::<BTreeSet<_>>()
    };
    let equipment = RULES
        .equipment
        .values()
        .flatten()
        .cloned()
        .collect::<Vec<_>>();
    let jobs = RULES
        .providers
        .iter()
        .map(|p| p.id.clone())
        .collect::<Vec<_>>();
    for (kinds, schema) in [
        (equipment, ids("appliance", "kind")),
        (jobs, ids("provider", "does")),
    ] {
        assert_eq!(kinds.len(), schema.len());
        assert_eq!(kinds.into_iter().collect::<BTreeSet<_>>(), schema);
    }
    for vehicle in RULES.motor.iter().chain(&RULES.vehicles) {
        assert!(ids("vehicle", "kind").contains(vehicle));
    }
    let coverage = crate::labels::detail_choices("coverage_type").unwrap();
    assert!(RULES
        .coverage
        .keys()
        .all(|k| coverage.iter().any(|c| &c.id == k)));
    let guide =
        read(json!({"providers":[{"id":"service","kind":"other"}],"appliances":[{"id":"unit"}]}));
    assert_eq!(guide["areas"]["services"]["rows"], json!(["service"]));
    assert_eq!(guide["areas"]["systems"]["rows"], json!(["unit"]));
    assert!(guide["areas"]
        .as_object()
        .unwrap()
        .keys()
        .flat_map(|area| kinds(&guide, area))
        .all(|(kind, _)| !kind.is_empty() && kind != "other"));
}

#[test]
fn moving_one_of_two_custom_appliances_changes_only_its_kitchen_appearance() {
    for room in [
        Some("Kitchen"),
        Some(" KITCHEN "),
        Some("Garage"),
        Some("Kitchenette"),
        None,
    ] {
        let guide = read(json!({"appliances":[
            {"id":"a","kind":"other","location":room},{"id":"b","kind":"other","location":"Kitchen"},
            {"id":"a","kind":"other","location":room}
        ]}));
        let expected = if matches!(room, Some("Kitchen" | " KITCHEN ")) {
            json!(["a", "b"])
        } else {
            json!(["b"])
        };
        assert_eq!(guide["areas"]["kitchen"]["rows"], expected);
        assert_eq!(guide["areas"]["systems"]["rows"], json!(["a", "b"]));
        assert_eq!(
            guide["bookmark_areas"],
            json!({"a":"systems","b":"systems"})
        );
        assert_eq!(guide["filter_units"], json!([]));
    }
}

#[test]
fn exact_links_remove_only_their_subject_even_for_a_practice_with_multiple_jobs() {
    let guide = read(json!({
        "people":[{"id":"jo"},{"id":"eli","kind":"child"}],
        "animals":[{"id":"dog","kind":"dog"},{"id":"bird","kind":"bird"},{"id":"pet"}],
        "providers":[{"id":"practice","kind":"vet","jobs":[
            {"other":"pet"}, {"job":"groomer","other":"dog"},
            {"job":"doctor","other":"jo"}, {"job":"school","other":"eli"}]}]
    }));
    assert_eq!(
        guide["areas"]["pets"]["rows"],
        json!(["dog", "bird", "pet", "practice"])
    );
    assert_eq!(guide["areas"]["care"]["rows"], json!(["practice"]));
    assert_eq!(
        kinds(&guide, "pets"),
        [
            ("vet".into(), Some("dog".into())),
            ("vet".into(), Some("bird".into()))
        ]
    );
    assert_eq!(
        kinds(&guide, "care"),
        [
            ("doctor".into(), Some("eli".into())),
            ("dentist".into(), Some("jo".into())),
            ("dentist".into(), Some("eli".into())),
            ("childcare".into(), Some("eli".into())),
        ]
    );
}

#[test]
fn no_motor_or_pet_assumptions_and_only_an_explicit_policy_suppresses_a_suggestion() {
    let guide = |kind: &str, focus: Option<&str>| {
        read(json!({
            "vehicles":[{"id":"wheels","kind":kind}],"vehicles_list":"complete",
            "providers":[{"id":"agency","kind":"insurer","provider_focus":focus.map(|id|json!({"id":id}))}]
        }))
    };
    let bike = guide("bicycle", None);
    assert!(kinds(&bike, "vehicles").is_empty());
    let policies = |g: &Value| {
        kinds(g, "insurance")
            .into_iter()
            .map(|p| p.0)
            .collect::<Vec<_>>()
    };
    assert!(!policies(&bike).contains(&"pet_insurance".to_string()));
    assert!(!policies(&bike).contains(&"car_insurance".to_string()));
    let unknown = guide("motorcycle", None);
    assert!(policies(&unknown).contains(&"car_insurance".to_string()));
    assert_eq!(
        kinds(&unknown, "vehicles"),
        [("mechanic".into(), Some("wheels".into()))]
    );
    assert!(!policies(&guide("car", Some("car_insurance"))).contains(&"car_insurance".to_string()));
}
