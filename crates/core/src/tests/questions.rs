//! The guided questions: what each answer sets, what opens and closes later questions, when a question is
//! settled already (and only by the fact it asks about), and "we don't have one".

use homefellow_protocol::RowId;

use super::harness::{sam, World};
use super::home::{add, dog, none, person, provider as add_provider};
use crate::edits::{Field, Refusal};
use crate::home::{AnimalFields, HouseholdChange, KindFields, PersonFields, VehicleFields};
use crate::questions::{answer_id, GuidedAnswer};
use crate::{CoreError, SaveOptions};

fn ids(w: &World) -> Vec<&'static str> {
    w.devices[0]
        .store
        .guided_questions(20)
        .unwrap()
        .into_iter()
        .map(|q| q.id)
        .collect()
}

fn provider(name: &str) -> GuidedAnswer {
    GuidedAnswer::Provider {
        existing: None,
        name: Some(name.into()),
        for_whom: vec![],
    }
}

fn refused(r: crate::Result<crate::Done>) -> Refusal {
    match r {
        Err(CoreError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn household(w: &mut World) {
    w.store(0)
        .set_household(
            &sam(),
            &HouseholdChange {
                name: Field::Set("The Riveras".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
}

#[test]
fn answers_fill_the_home_and_open_or_close_questions() {
    let mut w = World::new(&[sam()]);
    household(&mut w);
    // No pets, vehicles or children yet: the vet, groomer, kids' and car questions aren't open.
    assert_eq!(
        ids(&w),
        vec![
            "pets",
            "vehicles",
            "internet",
            "landscaping",
            "electricity",
            "cleaning"
        ]
    );
    let q = &w.devices[0].store.guided_questions(1).unwrap()[0];
    assert_eq!(
        (q.ask.as_str(), q.no.as_deref(), q.answer),
        ("Any pets?", Some("No pets"), "none_or_names")
    );
    // Every question has a "no".
    assert!(w.devices[0]
        .store
        .guided_questions(20)
        .unwrap()
        .iter()
        .all(|q| q.no.is_some()));

    // Pets: Biscuit (and Biscuit again, and a blank): one animal, the list complete, the vet and groomer open.
    let d = w
        .store(0)
        .answer_question(
            &sam(),
            "pets",
            &GuidedAnswer::Names {
                names: vec!["Biscuit".into(), " biscuit ".into(), "".into()],
            },
            &none(),
        )
        .unwrap();
    assert_eq!(w.store(0).home_lists().unwrap().animals.len(), 1);
    assert_eq!(
        w.store(0).household().unwrap().unwrap().animals_list,
        "complete"
    );
    assert_eq!(
        ids(&w),
        vec![
            "vehicles",
            "vet",
            "groomer",
            "internet",
            "landscaping",
            "electricity",
            "cleaning"
        ]
    );
    // One undo takes the whole answer back.
    w.store(0).undo(d.entry.unwrap(), sam()).unwrap();
    assert!(w.store(0).home_lists().unwrap().animals.is_empty());
    assert_eq!(ids(&w)[0], "pets");
    w.store(0)
        .answer_question(
            &sam(),
            "pets",
            &GuidedAnswer::Names {
                names: vec!["Biscuit".into()],
            },
            &none(),
        )
        .unwrap();
    // "No pets" while Biscuit is in the home is refused, and changes nothing.
    assert_eq!(
        refused(
            w.store(0)
                .answer_question(&sam(), "pets", &GuidedAnswer::None, &none())
        ),
        Refusal::ListNotEmpty {
            list: "animals_list"
        }
    );

    // No vehicles: settled, and the car questions never open.
    w.store(0)
        .answer_question(&sam(), "vehicles", &GuidedAnswer::None, &none())
        .unwrap();
    assert_eq!(
        w.store(0).household().unwrap().unwrap().vehicles_list,
        "none"
    );

    // The vet, with one animal in the home: a new provider, the vet for Biscuit.
    w.store(0)
        .answer_question(&sam(), "vet", &provider("Paws & Claws"), &none())
        .unwrap();
    let paws = w.store(0).find("Paws & Claws", 1).unwrap()[0].clone();
    assert_eq!(paws.kind.as_deref(), Some("vet"));
    let biscuit = w.store(0).find("Biscuit", 1).unwrap()[0].id.clone();
    assert!(w
        .store(0)
        .find_use(Some(&biscuit), &paws.id, "vet")
        .unwrap()
        .is_some());
    // The groomer is the same place, typed a little differently: found, not added again.
    w.store(0)
        .answer_question(&sam(), "groomer", &provider("paws and claws"), &none())
        .unwrap();
    assert_eq!(w.store(0).home_lists().unwrap().providers.len(), 1);
    assert!(w
        .store(0)
        .find_use(Some(&biscuit), &paws.id, "groomer")
        .unwrap()
        .is_some());
    // Internet, by an existing provider's id, for the household.
    let net = add_provider(&mut w, 0, "Fibre Co", "internet");
    w.store(0)
        .answer_question(
            &sam(),
            "internet",
            &GuidedAnswer::Provider {
                existing: Some(net.clone()),
                name: None,
                for_whom: vec![],
            },
            &none(),
        )
        .unwrap();
    assert!(w
        .store(0)
        .find_use(None, &net, "internet")
        .unwrap()
        .is_some());
    assert_eq!(ids(&w), vec!["landscaping", "electricity", "cleaning"]);

    // A child opens the kids' questions; the dentist is for each child.
    let eli = add(
        &mut w,
        0,
        "Eli",
        KindFields::Person(PersonFields {
            role: Field::Set("child".into()),
            ..Default::default()
        }),
    );
    let nora = add(
        &mut w,
        0,
        "Nora",
        KindFields::Person(PersonFields {
            role: Field::Set("child".into()),
            ..Default::default()
        }),
    );
    assert_eq!(&ids(&w)[..3], &["kids_dentist", "pediatrician", "school"]);
    // The kids' questions name them.
    let asks: Vec<String> = w.devices[0]
        .store
        .guided_questions(3)
        .unwrap()
        .into_iter()
        .map(|q| q.ask)
        .collect();
    assert_eq!(
        asks,
        vec![
            "Who's Eli and Nora's dentist?",
            "Who's Eli and Nora's doctor?",
            "Where do Eli and Nora go to school?"
        ]
    );
    w.store(0)
        .answer_question(&sam(), "kids_dentist", &provider("Dr. Lee"), &none())
        .unwrap();
    let lee = w.store(0).find("Dr Lee", 1).unwrap()[0].id.clone();
    assert!(w
        .store(0)
        .find_use(Some(&eli), &lee, "dentist")
        .unwrap()
        .is_some());
    assert!(w
        .store(0)
        .find_use(Some(&nora), &lee, "dentist")
        .unwrap()
        .is_some());
    // Answered again, nothing more is saved.
    assert_eq!(
        w.store(0)
            .answer_question(&sam(), "kids_dentist", &provider("Dr Lee"), &none())
            .unwrap()
            .entry,
        None
    );
}

#[test]
fn a_question_is_settled_only_by_the_fact_it_asks_about() {
    let mut w = World::new(&[sam()]);
    household(&mut w);
    let sam_e = person(&mut w, 0, "Sam");
    add(
        &mut w,
        0,
        "Eli",
        KindFields::Person(PersonFields {
            role: Field::Set("child".into()),
            ..Default::default()
        }),
    );
    // Sam's own dentist doesn't answer "Who's Eli's dentist?".
    let lee = add_provider(&mut w, 0, "Dr. Lee", "dentist");
    w.store(0)
        .add_use(&sam(), Some(&sam_e), &lee, "dentist", &none())
        .unwrap();
    assert!(ids(&w).contains(&"kids_dentist"));
    // A household insurer doesn't answer "Who insures the Honda?".
    add(
        &mut w,
        0,
        "the Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            ..Default::default()
        }),
    );
    let ins = add_provider(&mut w, 0, "Allstate", "insurer");
    w.store(0)
        .add_use(&sam(), None, &ins, "insurer", &none())
        .unwrap();
    assert!(ids(&w).contains(&"car_insurer"));
    // The insurer for the Honda does.
    let honda = w.store(0).find("Honda", 1).unwrap()[0].id.clone();
    w.store(0)
        .add_use(&sam(), Some(&honda), &ins, "insurer", &none())
        .unwrap();
    assert!(!ids(&w).contains(&"car_insurer"));
}

#[test]
fn we_dont_have_one_is_said_once_for_the_household() {
    let mut w = World::new(&[sam()]);
    household(&mut w);
    dog(&mut w, 0, "Biscuit");
    let d = w
        .store(0)
        .answer_question(&sam(), "vet", &GuidedAnswer::None, &none())
        .unwrap();
    assert_eq!(d.id, answer_id("vet"));
    assert_eq!(
        w.store(0).guided_answer("vet").unwrap().as_deref(),
        Some("none")
    );
    assert!(!ids(&w).contains(&"vet"));
    // Said again: nothing more.
    assert_eq!(
        w.store(0)
            .answer_question(&sam(), "vet", &GuidedAnswer::None, &none())
            .unwrap()
            .entry,
        None
    );
    // "Don't ask again" for the yard.
    w.store(0)
        .answer_question(&sam(), "landscaping", &GuidedAnswer::Skip, &none())
        .unwrap();
    assert_eq!(
        w.store(0).guided_answer("landscaping").unwrap().as_deref(),
        Some("skipped")
    );
    assert!(!ids(&w).contains(&"landscaping"));
    // Then a vet after all: the "none" is taken back in the same entry.
    w.store(0)
        .answer_question(&sam(), "vet", &provider("Paws & Claws"), &none())
        .unwrap();
    assert_eq!(w.store(0).guided_answer("vet").unwrap(), None);
    // Undoing the "none" (by its entry) brings the question back.
    w.store(0).undo(d.entry.unwrap(), sam()).unwrap();
    assert_eq!(w.store(0).guided_answer("vet").unwrap(), None);
}

#[test]
fn with_several_pets_the_answer_says_which() {
    let mut w = World::new(&[sam()]);
    household(&mut w);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let fish = add(
        &mut w,
        0,
        "Bubbles",
        KindFields::Animal(AnimalFields {
            kind: Field::Set("fish".into()),
            ..Default::default()
        }),
    );
    let q = w.devices[0]
        .store
        .guided_questions(20)
        .unwrap()
        .into_iter()
        .find(|q| q.id == "groomer")
        .unwrap();
    let mut choices: Vec<String> = q.choices.iter().map(|c| c.name.clone()).collect();
    choices.sort();
    assert_eq!(choices, vec!["Biscuit"]);
    assert_eq!(q.ask, "Who's Biscuit's groomer?");
    // Named but not for whom: the groomer is added, linked to no one, and the question stays to ask which.
    w.store(0)
        .answer_question(&sam(), "groomer", &provider("Suds"), &none())
        .unwrap();
    let suds = w.store(0).find("Suds", 1).unwrap()[0].id.clone();
    assert!(w
        .store(0)
        .find_use(Some(&fish), &suds, "groomer")
        .unwrap()
        .is_none());
    assert!(ids(&w).contains(&"groomer"));
    // For Biscuit only: the fish gets no groomer.
    let only_biscuit = GuidedAnswer::Provider {
        existing: Some(suds.clone()),
        name: None,
        for_whom: vec![biscuit.clone()],
    };
    w.store(0)
        .answer_question(&sam(), "groomer", &only_biscuit, &none())
        .unwrap();
    assert!(w
        .store(0)
        .find_use(Some(&biscuit), &suds, "groomer")
        .unwrap()
        .is_some());
    assert!(w
        .store(0)
        .find_use(Some(&fish), &suds, "groomer")
        .unwrap()
        .is_none());
    assert!(!ids(&w).contains(&"groomer"));
    // Someone the question isn't about is refused.
    let sam_e = person(&mut w, 0, "Sam");
    let wrong = GuidedAnswer::Provider {
        existing: Some(suds),
        name: None,
        for_whom: vec![sam_e],
    };
    assert_eq!(
        refused(w.store(0).answer_question(&sam(), "vet", &wrong, &none())),
        Refusal::NotForThisQuestion
    );
}

#[test]
fn refusals_and_a_repeated_token() {
    let mut w = World::new(&[sam()]);
    household(&mut w);
    assert_eq!(
        refused(w.store(0).answer_question(
            &sam(),
            "favourite_colour",
            &GuidedAnswer::None,
            &none()
        )),
        Refusal::UnknownQuestion("favourite_colour".into())
    );
    assert!(matches!(
        refused(w.store(0).answer_question(
            &sam(),
            "vet",
            &GuidedAnswer::Names {
                names: vec!["x".into()]
            },
            &none()
        )),
        Refusal::AnswerDoesntFit { .. }
    ));
    assert!(matches!(
        refused(
            w.store(0)
                .answer_question(&sam(), "pets", &provider("x"), &none())
        ),
        Refusal::AnswerDoesntFit { .. }
    ));
    assert!(matches!(
        refused(w.store(0).answer_question(
            &sam(),
            "pets",
            &GuidedAnswer::Names {
                names: vec![" ".into()]
            },
            &none()
        )),
        Refusal::AnswerDoesntFit { .. }
    ));
    assert!(matches!(
        refused(w.store(0).answer_question(
            &sam(),
            "vet",
            &GuidedAnswer::Provider {
                existing: None,
                name: None,
                for_whom: vec![]
            },
            &none()
        )),
        Refusal::AnswerDoesntFit { .. }
    ));
    let many = GuidedAnswer::Names {
        names: (0..51).map(|i| format!("Pet {i}")).collect(),
    };
    assert!(matches!(
        refused(w.store(0).answer_question(&sam(), "pets", &many, &none())),
        Refusal::TooMany { .. }
    ));
    let not_provider = add(
        &mut w,
        0,
        "Eli",
        KindFields::empty(crate::EntityType::Person),
    );
    assert!(matches!(
        refused(w.store(0).answer_question(
            &sam(),
            "internet",
            &GuidedAnswer::Provider {
                existing: Some(not_provider),
                name: None,
                for_whom: vec![]
            },
            &none()
        )),
        Refusal::NotA { .. }
    ));
    assert!(matches!(
        refused(w.store(0).answer_question(
            &sam(),
            "internet",
            &GuidedAnswer::Provider {
                existing: Some(RowId::random()),
                name: None,
                for_whom: vec![]
            },
            &none()
        )),
        Refusal::NotThere { .. }
    ));
    let a = w
        .store(0)
        .answer_question(
            &sam(),
            "internet",
            &provider("Fibre Co"),
            &SaveOptions::token("q1"),
        )
        .unwrap();
    let b = w
        .store(0)
        .answer_question(
            &sam(),
            "internet",
            &provider("Fibre Co"),
            &SaveOptions::token("q1"),
        )
        .unwrap();
    assert_eq!((a.entry, a.id), (b.entry, b.id));
    assert_eq!(w.store(0).home_lists().unwrap().providers.len(), 1);
    let n1 = w
        .store(0)
        .answer_question(
            &sam(),
            "cleaning",
            &GuidedAnswer::None,
            &SaveOptions::token("q2"),
        )
        .unwrap();
    let n2 = w
        .store(0)
        .answer_question(
            &sam(),
            "cleaning",
            &GuidedAnswer::None,
            &SaveOptions::token("q2"),
        )
        .unwrap();
    assert_eq!((n1.entry, n1.id), (n2.entry, n2.id));
}

#[test]
fn a_question_names_the_one_it_is_about() {
    let mut w = World::new(&[sam()]);
    household(&mut w);
    dog(&mut w, 0, "Biscuit");
    add(
        &mut w,
        0,
        "Nora",
        KindFields::Person(PersonFields {
            role: Field::Set("child".into()),
            ..Default::default()
        }),
    );
    add(
        &mut w,
        0,
        "The Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            ..Default::default()
        }),
    );
    let asks: Vec<(&str, String, Option<String>)> = w.devices[0]
        .store
        .guided_questions(20)
        .unwrap()
        .into_iter()
        .map(|q| (q.id, q.ask, q.no))
        .collect();
    let ask = |id: &str| asks.iter().find(|a| a.0 == id).unwrap().1.as_str();
    assert_eq!(ask("vet"), "Who's Biscuit's vet?");
    assert_eq!(ask("school"), "Where does Nora go to school?");
    assert_eq!(ask("car_insurer"), "Who insures the Honda?");
    assert_eq!(ask("mechanic"), "Who services the Honda?");
    assert_eq!(ask("internet"), "Who's your internet with?");
    assert!(asks.iter().all(|a| !a.1.contains('{')));
}

#[test]
fn guided_providers_follow_each_remaining_subject_and_preserve_skips() {
    let mut w = World::new(&[sam()]);
    household(&mut w);
    let child = || {
        KindFields::Person(PersonFields {
            role: Field::Set("child".into()),
            ..Default::default()
        })
    };
    let eli = add(&mut w, 0, "Eli", child());
    let nora = add(&mut w, 0, "Nora", child());
    let lee = add_provider(&mut w, 0, "Dr. Lee", "dentist");
    let question = |w: &World, id: &str| {
        w.devices[0]
            .store
            .guided_questions(50)
            .unwrap()
            .into_iter()
            .find(|q| q.id == id)
    };
    assert_eq!(question(&w, "kids_dentist").unwrap().choices.len(), 2);
    w.store(0)
        .add_use(&sam(), Some(&eli), &lee, "dentist", &none())
        .unwrap();
    let remaining = question(&w, "kids_dentist").unwrap();
    assert_eq!(remaining.ask, "Who's Nora's dentist?");
    assert_eq!(remaining.choices.len(), 1);
    assert_eq!(remaining.choices[0].id, nora);
    let new = w
        .store(0)
        .answer_question(&sam(), "kids_dentist", &provider("Dr. Patel"), &none())
        .unwrap();
    assert!(w
        .store(0)
        .find_use(Some(&eli), &new.id, "dentist")
        .unwrap()
        .is_none());
    assert!(w
        .store(0)
        .find_use(Some(&nora), &new.id, "dentist")
        .unwrap()
        .is_some());
    assert!(question(&w, "kids_dentist").is_none());
    w.store(0).undo(new.entry.unwrap(), sam()).unwrap();
    assert_eq!(question(&w, "kids_dentist").unwrap(), remaining);
    let skipped = w
        .store(0)
        .answer_question(&sam(), "kids_dentist", &GuidedAnswer::Skip, &none())
        .unwrap();
    assert!(question(&w, "kids_dentist").is_none());
    w.store(0).undo(skipped.entry.unwrap(), sam()).unwrap();
    assert_eq!(question(&w, "kids_dentist").unwrap(), remaining);

    let biscuit = dog(&mut w, 0, "Biscuit");
    let pepper = dog(&mut w, 0, "Pepper");
    let vet = add_provider(&mut w, 0, "Paws & Claws", "vet");
    w.store(0)
        .add_use(&sam(), Some(&pepper), &vet, "vet", &none())
        .unwrap();
    assert_eq!(question(&w, "vet").unwrap().choices[0].id, biscuit);
    let vehicle = |kind: &str| {
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set(kind.into()),
            ..Default::default()
        })
    };
    add(&mut w, 0, "Bike", vehicle("bicycle"));
    assert!(question(&w, "mechanic").is_none());
    assert!(question(&w, "car_insurer").is_none());
    let honda = add(&mut w, 0, "The Honda", vehicle("car"));
    assert_eq!(question(&w, "mechanic").unwrap().choices[0].id, honda);
}

#[test]
fn guided_receipt_still_identifies_the_saved_provider_after_undo_and_replacement() {
    let mut w = World::new(&[sam()]);
    household(&mut w);
    dog(&mut w, 0, "Biscuit");
    let opts = SaveOptions::token("vet-answer");
    let answer = provider("River Vet");
    let first = w
        .store(0)
        .answer_question(&sam(), "vet", &answer, &opts)
        .unwrap();
    w.store(0).undo(first.entry.unwrap(), sam()).unwrap();
    let later = add_provider(&mut w, 0, "River Vet", "vet");
    assert_ne!(first.id, later);
    let retry = w
        .store(0)
        .answer_question(&sam(), "vet", &answer, &opts)
        .unwrap();
    assert!(retry.repeated);
    assert_eq!(first.entry, retry.entry);
    assert_eq!(first.id, retry.id);
    assert!(ids(&w).contains(&"vet"));
}

#[test]
fn guided_list_completion_and_not_sure_do_not_claim_none() {
    use crate::questions::GuidedNo;
    let mut w = World::new(&[sam()]);
    household(&mut w);
    let card = |w: &World, id: &str| {
        w.devices[0]
            .store
            .guided_questions(20)
            .unwrap()
            .into_iter()
            .find(|q| q.id == id)
            .unwrap()
    };
    let empty = card(&w, "pets");
    assert_eq!(empty.no_action, GuidedNo::None);
    dog(&mut w, 0, "Biscuit");
    let more = card(&w, "pets");
    assert_eq!(more.no_action, GuidedNo::CompleteList);
    assert_eq!(more.ask, "Any more pets?");
    assert_ne!(more.revision, empty.revision);
    assert_eq!(
        refused(w.store(0).answer_reviewed_question(
            &sam(),
            "pets",
            &GuidedAnswer::None,
            None,
            Some(&empty.revision),
            &none()
        )),
        Refusal::RecordChanged,
    );
    let receipt = w
        .store(0)
        .answer_reviewed_question(
            &sam(),
            "pets",
            &GuidedAnswer::CompleteList,
            None,
            Some(&more.revision),
            &none(),
        )
        .unwrap();
    assert_eq!(
        w.store(0).household().unwrap().unwrap().animals_list,
        "complete"
    );
    assert_eq!(w.store(0).guided_answer("pets").unwrap(), None);
    w.store(0).undo(receipt.entry.unwrap(), sam()).unwrap();
    assert_eq!(card(&w, "pets"), more);
    let power = card(&w, "electricity");
    assert_eq!(power.no_action, GuidedNo::Dismiss);
    assert_eq!(
        refused(w.store(0).answer_reviewed_question(
            &sam(),
            power.id,
            &GuidedAnswer::None,
            None,
            Some(&power.revision),
            &none()
        )),
        Refusal::NotForThisQuestion,
    );
    assert_eq!(card(&w, "electricity"), power);
}

#[test]
fn guided_review_accepts_only_the_offered_subjects_and_ignores_unrelated_changes() {
    let mut w = World::new(&[sam()]);
    household(&mut w);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let fish = add(
        &mut w,
        0,
        "Bubbles",
        KindFields::Animal(AnimalFields {
            kind: Field::Set("fish".into()),
            ..Default::default()
        }),
    );
    let card = w
        .store(0)
        .guided_questions(20)
        .unwrap()
        .into_iter()
        .find(|q| q.id == "groomer")
        .unwrap();
    assert_eq!(card.subjects, card.choices);
    assert_eq!(card.subjects.len(), 1);
    assert_eq!(card.subjects[0].id, biscuit);
    let answer = |w: &mut World, id| {
        w.store(0).answer_reviewed_question(
            &sam(),
            card.id,
            &GuidedAnswer::Provider {
                existing: None,
                name: Some("Suds".into()),
                for_whom: vec![id],
            },
            None,
            Some(&card.revision),
            &none(),
        )
    };
    assert_eq!(refused(answer(&mut w, fish)), Refusal::NotForThisQuestion);
    assert!(w.store(0).find("Suds", 1).unwrap().is_empty());
    person(&mut w, 0, "Jo");
    let saved = answer(&mut w, biscuit.clone()).unwrap();
    assert!(w
        .store(0)
        .find_use(Some(&biscuit), &saved.id, "groomer")
        .unwrap()
        .is_some());
    assert_eq!(refused(answer(&mut w, biscuit)), Refusal::RecordChanged);
}
