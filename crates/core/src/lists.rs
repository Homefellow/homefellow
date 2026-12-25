//! The bundled pick lists the adding screens offer (`assets/lists/`): car makes and models
//! with their body styles and years, the makes of motorcycles and bicycles, the makers a VIN names, and the brands
//! of each kind of thing at home. The app reads the same files. The core holds them so their shape is checked here,
//! with every other test, and so anything in the core that needs them (search, Ask) reads the one copy.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

/// assets/lists/vehicles.json, as shipped.
pub const VEHICLES: &str = include_str!("../../../assets/lists/vehicles.json");

/// assets/lists/brands.json, as shipped.
pub const BRANDS: &str = include_str!("../../../assets/lists/brands.json");

/// assets/lists/brands.json: a short list of brands for each kind of thing at home.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brands {
    /// The file's version.
    pub version: u32,
    /// By `appliance.kind`.
    pub brands: BTreeMap<String, Vec<String>>,
}

/// The brand lists, read.
pub fn brands() -> Result<Brands, serde_json::Error> {
    serde_json::from_str(BRANDS)
}

/// Everything wrong with the brand lists, in words; empty when they're sound.
pub fn brand_problems(b: &Brands) -> Vec<String> {
    let mut out = Vec::new();
    let kinds = match crate::schema::table("appliance")
        .and_then(|t| t.column("kind"))
        .map(|c| c.ty)
    {
        Some(crate::schema::ColumnType::OneOf(k)) => k,
        _ => &[],
    };
    for (kind, list) in &b.brands {
        if !kinds.contains(&kind.as_str()) || kind == "other" {
            out.push(format!(
                "brands for {kind:?}, which isn't a kind of appliance"
            ));
        }
        if list.is_empty() {
            out.push(format!("no brands for {kind}"));
        }
        let mut seen = BTreeSet::new();
        for n in list {
            if n.trim().is_empty() || n.trim() != n || !seen.insert(n.to_lowercase()) {
                out.push(format!("{kind}: {n:?} blank, untrimmed or twice"));
            }
        }
    }
    out
}

/// The body styles a model may have; each has a drawing in the app.
pub const BODIES: &[&str] = &[
    "sedan",
    "suv",
    "minivan",
    "pickup",
    "hatchback",
    "wagon",
    "coupe",
    "convertible",
    "van",
];

/// One model of a car make.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    /// Pilot.
    pub name: String,
    /// One of `BODIES`.
    pub body: String,
    /// The model years it was sold in the US, as runs, oldest first: `[[2001, 2002], [2019, 2027]]`.
    pub years: Vec<[i64; 2]>,
}

impl Model {
    /// Whether it was sold in the US in a model year.
    pub fn sold_in(&self, year: i64) -> bool {
        self.years.iter().any(|[a, b]| (*a..=*b).contains(&year))
    }
}

/// A car make and its models.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Make {
    /// Honda.
    pub name: String,
    /// Its models, by name.
    pub models: Vec<Model>,
}

/// Cars: the common makes for the first grid, then every make.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cars {
    /// The makes the grid shows first.
    pub common: Vec<String>,
    /// Every make.
    pub makes: Vec<Make>,
}

/// Motorcycles: their makes, and the kinds asked in place of a model.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motorcycles {
    /// Harley-Davidson.
    pub makes: Vec<String>,
    /// Street, Touring.
    pub styles: Vec<String>,
}

/// Bicycles: their makes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bicycles {
    /// Trek.
    pub makes: Vec<String>,
}

/// lists/vehicles.json.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vehicles {
    /// The file's version; it goes up when its shape changes.
    pub version: u32,
    /// Cars.
    pub car: Cars,
    /// Motorcycles.
    pub motorcycle: Motorcycles,
    /// Bicycles.
    pub bicycle: Bicycles,
    /// A VIN's first three characters, to its make.
    pub vin_makes: BTreeMap<String, String>,
}

/// The vehicle lists, read.
pub fn vehicles() -> Result<Vehicles, serde_json::Error> {
    serde_json::from_str(VEHICLES)
}

/// Everything wrong with the vehicle lists, in words; empty when they're sound.
pub fn vehicle_problems(v: &Vehicles) -> Vec<String> {
    let mut out = Vec::new();
    let mut dupes = |what: &str, names: &mut dyn Iterator<Item = &String>| {
        let mut seen = BTreeSet::new();
        for n in names {
            if n.trim().is_empty() || n.trim() != n {
                out.push(format!("{what}: a blank or untrimmed name {n:?}"));
            }
            if !seen.insert(n.to_lowercase()) {
                out.push(format!("{what}: {n} twice"));
            }
        }
    };
    dupes("car makes", &mut v.car.makes.iter().map(|m| &m.name));
    dupes("common makes", &mut v.car.common.iter());
    dupes("motorcycle makes", &mut v.motorcycle.makes.iter());
    dupes("motorcycle styles", &mut v.motorcycle.styles.iter());
    dupes("bicycle makes", &mut v.bicycle.makes.iter());
    for m in &v.car.makes {
        dupes(&m.name, &mut m.models.iter().map(|x| &x.name));
    }
    let makes: BTreeSet<&str> = v.car.makes.iter().map(|m| m.name.as_str()).collect();
    for c in &v.car.common {
        if !makes.contains(c.as_str()) {
            out.push(format!("common make {c} isn't a make"));
        }
    }
    for m in &v.car.makes {
        for x in &m.models {
            if !BODIES.contains(&x.body.as_str()) {
                out.push(format!("{} {}: body {:?}", m.name, x.name, x.body));
            }
            // Runs in order, each from a year to a later one, with a year or more between runs.
            let ok = !x.years.is_empty()
                && x.years
                    .iter()
                    .all(|[a, b]| (1980..=2030).contains(a) && (1980..=2030).contains(b) && a <= b)
                && x.years.windows(2).all(|w| w[1][0] > w[0][1] + 1);
            if !ok {
                out.push(format!("{} {}: years {:?}", m.name, x.name, x.years));
            }
        }
    }
    for (wmi, make) in &v.vin_makes {
        let ok = wmi.len() == 3
            && wmi
                .chars()
                .all(|c| c.is_ascii_digit() || (c.is_ascii_uppercase() && !"IOQ".contains(c)));
        if !ok {
            out.push(format!("VIN maker code {wmi:?}"));
        }
        if !makes.contains(make.as_str()) {
            out.push(format!(
                "VIN maker code {wmi} names {make}, which isn't a car make"
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_pickers_match_the_typed_choices() {
        let catalog: serde_json::Value =
            serde_json::from_str(include_str!("../../../assets/lists/providers.json")).unwrap();
        for (kind, detail) in [
            ("doctor", "medical_specialty"),
            ("dentist", "dental_specialty"),
            ("insurer", "coverage_type"),
        ] {
            let ids = crate::labels::detail_choices(detail)
                .unwrap()
                .into_iter()
                .map(|c| c.id)
                .collect::<Vec<_>>();
            assert_eq!(catalog["profiles"][kind], serde_json::json!(ids));
        }
        for (coverage, companies) in catalog["companies"].as_object().unwrap() {
            assert!(catalog["profiles"]["insurer"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(coverage)));
            let names = companies
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().trim().to_lowercase())
                .collect::<Vec<_>>();
            assert!(!names.is_empty() && !names[0].is_empty());
            assert!(names.windows(2).all(|w| w[0] < w[1]), "{coverage}");
        }
    }

    #[test]
    fn the_vehicle_lists_read_and_are_sound() {
        let v = vehicles().expect("lists/vehicles.json reads");
        assert_eq!(vehicle_problems(&v), Vec::<String>::new());
        assert_eq!(v.car.common.len(), 20);
        assert!(
            v.car.makes.iter().all(|m| !m.models.is_empty()),
            "every make has its models"
        );
        assert_eq!(v.version, 2);
        // The gaps vPIC shows are kept: no Ranger was sold in the US from 2012 to 2018, nor a Passport from 2003 to 2018.
        let model = |make: &str, name: &str| {
            v.car
                .makes
                .iter()
                .find(|m| m.name == make)
                .unwrap()
                .models
                .iter()
                .find(|m| m.name == name)
                .unwrap()
                .clone()
        };
        let ranger = model("Ford", "Ranger");
        assert!(ranger.sold_in(2011) && !ranger.sold_in(2015) && ranger.sold_in(2019));
        assert!(!model("Honda", "Passport").sold_in(2010));
        // Years sold elsewhere are taken out: the Tracker of 2016 to 2020 was Canada's and Mexico's.
        assert!(!model("Chevrolet", "Tracker").sold_in(2018));
        assert!(!model("BMW", "i3").sold_in(2022));
    }

    #[test]
    fn the_brand_lists_read_and_are_sound() {
        let b = brands().expect("lists/brands.json reads");
        assert_eq!(brand_problems(&b), Vec::<String>::new());
        assert!(b.brands.contains_key("furnace") && b.brands.contains_key("smoke_alarm"));
        for kind in ["solar_panels", "inverter", "home_battery"] {
            assert!(b.brands[kind].len() >= 10);
        }
        let mut broken = b.clone();
        broken
            .brands
            .insert("hovercraft".into(), vec!["Acme".into(), "acme".into()]);
        assert_eq!(brand_problems(&broken).len(), 2);
    }

    #[test]
    fn a_broken_list_is_caught() {
        let mut v = vehicles().unwrap();
        let honda = v.car.makes.iter_mut().find(|m| m.name == "Honda").unwrap();
        let pilot = honda.models[0].clone();
        honda.models.push(Model {
            name: pilot.name.to_uppercase(),
            ..pilot.clone()
        });
        honda.models.push(Model {
            name: "Zephyr".into(),
            body: "spaceship".into(),
            years: vec![[2010, 2012], [2013, 2015]],
        });
        v.car.common.push("Studebaker".into());
        v.vin_makes.insert("IOQ".into(), "Nobody".into());
        let p = vehicle_problems(&v);
        assert_eq!(p.len(), 6, "{p:?}");
    }
}
