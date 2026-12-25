use serde_json::Value;

/// These expected panels are also inputs to Android's local state tests. The
/// family and appliance IDs here are opaque, unsaved ones, as in a preview.
#[test]
fn mobile_review_panels_match_the_shared_projection() {
    let cases: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/household-areas.json")).unwrap();
    for (name, case) in cases.as_object().unwrap() {
        let result = crate::household_guide(case["input"].to_string()).unwrap();
        let guide: Value = serde_json::from_str(&result).unwrap();
        let expected = &case["guide"];
        for key in ["filter_units", "bookmark_areas"] {
            assert_eq!(guide[key], expected[key], "{name}: {key}");
        }
        for (area, panel) in expected["areas"].as_object().unwrap() {
            assert_eq!(guide["areas"][area], *panel, "{name}: {area}");
        }
    }
}
