//! Field names from structured edits and saved detail headings. Never inspect a
//! chat message or the value of a note to decide which field someone meant.
use crate::schema;

fn compact(key: &str) -> String {
    key.trim()
        .trim_start_matches("free:")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// These identifiers must never take the unprotected custom-detail path,
/// even on a different type of record or in an old synced detail.
pub(crate) fn protected(key: &str) -> Option<&'static str> {
    Some(match compact(key).as_str() {
        "vin" | "vinnumber" | "vehicleidentificationnumber" => "vin",
        "member" if key.trim_end().ends_with('#') => "account",
        "account"
        | "accountnumber"
        | "accountno"
        | "accountid"
        | "accountpolicyormembernumber"
        | "policy"
        | "policynumber"
        | "policyno"
        | "policyid"
        | "membernumber"
        | "memberno"
        | "memberid"
        | "subscriberid"
        | "membershipnumber"
        | "insurancepolicynumber"
        | "insurancememberid"
        | "policyormembernumber"
        | "memberorpolicynumber" => "account",
        _ => return None,
    })
}

pub(crate) fn column(table: &str, key: &str) -> Option<&'static str> {
    let table = schema::table(table)?;
    let name = compact(key);
    let alias = match name.as_str() {
        "brand" | "manufacturer" => "make",
        "modelnumber" | "modelno" => "model",
        "serialnumber" | "serialno" => "serial",
        "room" => "location",
        "modelyear" => "year",
        "licenseplate" | "licenceplate" | "platenumber" => "plate",
        "phonenumber" | "mainphone" | "mainnumber" | "supportphone" | "supportnumber" => "phone",
        "emailaddress" => "email",
        "streetaddress" => "address",
        "warrantyend" | "warrantyexpires" => "warranty_until",
        _ => {
            if let Some(key) = protected(key) {
                key
            } else {
                return table
                    .columns
                    .iter()
                    .find(|c| compact(c.name) == name)
                    .map(|c| c.name);
            }
        }
    };
    table.column(alias).map(|c| c.name)
}

pub(crate) fn detail(table: &str, key: &str) -> Option<&'static str> {
    let name = compact(key);
    let alias = match name.as_str() {
        "clinic" | "clinicname" | "practice" => "practice_name",
        "practitioner" | "preferredvet" | "preferreddoctor" | "preferreddentist" => {
            "practitioner_name"
        }
        "waterfiltercode" | "waterfiltermodelnumber" => "water_filter_model",
        "oilchangeinterval" | "oilchangefrequency" => "oil_change_every",
        "fueltype" if table == "vehicle" => "powertrain",
        "fueltype" if table == "appliance" => "fuel",
        "venting" => "dryer_venting",
        _ => "",
    };
    schema::DETAILS
        .iter()
        .find(|d| {
            d.table == table
                && d.id != "installed_between"
                && (d.id == alias || compact(d.id) == name || compact(d.label) == name)
        })
        .map(|d| d.id)
}

pub(crate) fn reserved(table: &str, key: &str) -> bool {
    protected(key).is_some()
        || (table == "appliance" && super::installation::installation_key(key))
        || column(table, key).is_some()
        || detail(table, key).is_some()
}
