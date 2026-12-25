use crate::common::*;
use homefellow_core::{KindFields, NewEntity, NewTodo, SaveOptions};
use homefellow_sim::Sim;

#[test]
fn late_tasks_stay_recoverable_after_a_delete_on_another_phone() {
    let mut sim = Sim::new(77, 5);
    let (mut devices, _) = family(&mut sim, &[("jo", true)]);
    let mut jo = devices.pop().unwrap();
    let mut sam = devices.pop().unwrap();
    let opts = SaveOptions::default();
    let dog = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "Biscuit".into(),
                picture: None,
                fields: KindFields::Animal(Default::default()),
            },
            &opts,
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    jo.wire.set_offline(true);
    let deletion = sam
        .dev()
        .store_mut()
        .delete_entity(&sam_p(), &dog, &opts)
        .unwrap();
    let task = jo
        .dev()
        .store_mut()
        .add_todo(
            &jo_p(),
            &NewTodo {
                title: "Walk Biscuit".into(),
                about: vec![dog.clone()],
                ..Default::default()
            },
            &opts,
        )
        .unwrap()
        .id;
    jo.wire.set_offline(false);
    for deleted in [true, false] {
        settle(&mut [&mut sam, &mut jo]);
        agree(&mut [&mut sam, &mut jo]);
        for d in [&mut sam, &mut jo] {
            let facts = d.dev().store().todo_facts().unwrap();
            assert_eq!(facts[&task].about_gone, deleted);
            assert_eq!(facts[&task].about.contains(&dog), !deleted);
        }
        if deleted {
            sam.dev()
                .store_mut()
                .undo(deletion.entry.unwrap(), sam_p())
                .unwrap();
        }
    }
}
