//! Every public constructor and sealing function, fed extreme values: each returns a value or an error, and
//! none panics, in debug or release.

use std::panic::catch_unwind;

use homefellow_protocol::membership::*;
use homefellow_protocol::*;

fn no_panic<T>(what: &str, f: impl FnOnce() -> T + std::panic::UnwindSafe) -> T {
    catch_unwind(f).unwrap_or_else(|_| panic!("{what} panicked"))
}

#[test]
fn constructors_never_panic() {
    for ms in [
        i64::MIN,
        -1,
        0,
        253_402_300_799_999,
        253_402_300_800_000,
        i64::MAX,
    ] {
        let m = no_panic("Moment::from_millis", || Moment::from_millis(ms));
        if let Ok(m) = m {
            for d in [i64::MIN, -1, 1, i64::MAX] {
                let _ = no_panic("Moment::plus_millis", || m.plus_millis(d));
            }
            assert_eq!(Moment::parse(&m.to_text()).unwrap(), m);
        }
    }
    for (y, mo, d) in [
        (0, 1, 1),
        (9999, 12, 31),
        (10_000, 1, 1),
        (u32::MAX, u32::MAX, u32::MAX),
        (2023, 2, 29),
        (0, 0, 0),
    ] {
        if let Ok(fd) = no_panic("FullDate::new", || FullDate::new(y, mo, d)) {
            assert_eq!(FullDate::parse(&fd.to_text()).unwrap(), fd);
            for (h, mi) in [(0, 0), (23, 59), (24, 0), (u32::MAX, u32::MAX)] {
                if let Ok(w) = no_panic("WallDateTime::new", || WallDateTime::new(fd, h, mi)) {
                    assert_eq!(WallDateTime::parse(&w.to_text()).unwrap(), w);
                }
            }
        }
        let dates = [
            no_panic("Date::no_year", || Date::no_year(mo, d)),
            no_panic("Date::year_month", || Date::year_month(y, mo)),
            no_panic("Date::year", || Date::year(y)),
        ];
        for date in dates.into_iter().flatten() {
            assert_eq!(Date::parse(&date.to_text()).unwrap(), date);
        }
    }
    for n in [0, 1, 9_999, 10_000, u32::MAX] {
        if let Ok(l) = no_panic("Length::new", || Length::new(n, LengthUnit::Weeks)) {
            assert_eq!(Length::parse(&l.to_text()).unwrap(), l);
        }
    }
    for n in [
        i64::MIN,
        -9_007_199_254_740_992,
        9_007_199_254_740_992,
        i64::MAX,
    ] {
        assert!(no_panic("Value::number", || Value::number(n)).is_err());
        assert!(no_panic("to_json_text", || Value::Number(n).to_json_text()).is_err());
    }
    for (t, c) in [
        (0, 0),
        ((1 << 48) - 1, u16::MAX),
        (1 << 48, 0),
        (u64::MAX, u16::MAX),
    ] {
        if let Ok(clock) = no_panic("Clock::new", || Clock::new(t, c, DeviceId::random())) {
            assert_eq!(Clock::parse(&clock.to_text()).unwrap(), clock);
            let _ = no_panic("effective", || {
                clock.effective(Moment::from_millis(253_402_300_799_999).ok())
            });
        }
        if let Ok(mut h) = no_panic("Hlc::from_parts", || Hlc::from_parts(t, c)) {
            let max = Moment::from_millis(253_402_300_799_999).unwrap();
            let _ = no_panic("make", move || h.make(max, DeviceId::random()));
            let remote = Clock::new((1 << 48) - 1, u16::MAX, DeviceId::random()).unwrap();
            let _ = no_panic("receive", move || h.receive(&remote, Some(max), max));
        }
    }
}

#[test]
fn sealing_and_membership_never_panic() {
    let key = DeviceSigningKey::generate();
    let device = DeviceId::random();
    let household = HouseholdId::random();
    let mut hlc = Hlc::default();
    let now = Moment::from_millis(1_000_000).unwrap();
    let title = Line::plain("todo", RowId::random(), "title").unwrap();
    let e = NewEntry::edit(RowId::random(), vec![Change::new(title, "x")])
        .finish(device, 1, &mut hlc, now)
        .unwrap();
    for number in [0, 1, 9_007_199_254_740_991, 9_007_199_254_740_992, u64::MAX] {
        for rank in [i64::MIN, 0, i64::MAX] {
            let mut x = e.clone();
            x.number = number;
            x.rank = rank;
            for hk in [HouseholdKey::generate(0), HouseholdKey::generate(u32::MAX)] {
                let one = vec![x.clone()];
                let two = vec![x.clone(), x.clone()];
                let (h1, h2) = (hk.clone(), hk.clone());
                let _ = no_panic("Bundle::seal", || {
                    Bundle::seal(household, &one, &h1, device, &key)
                });
                let _ = no_panic("Bundle::seal_all", || {
                    Bundle::seal_all(household, &two, &h2, device, &key)
                });
            }
            let _ = no_panic("to_canonical_json", || x.to_canonical_json());
        }
    }
    let _ = no_panic("NewEntry::finish", || {
        NewEntry::edit(RowId::random(), vec![]).finish(device, u64::MAX, &mut Hlc::default(), now)
    });

    let member = Member {
        device,
        signing_key: key.verifying_key(),
        sealing_key: SealingSecretKey::generate().public_key(),
        adult: true,
        joined_at: u64::MAX,
        removed_at: Some(u64::MAX),
    };
    let mut list = MemberList::start(household, member);
    for (version, key_number, as_of) in [(u64::MAX, u32::MAX, u64::MAX), (0, 0, 0)] {
        list.version = version;
        list.key_number = key_number;
        list.as_of = as_of;
        list.key_changed_at = u64::MAX;
        let (l1, l2, l3, l4) = (list.clone(), list.clone(), list.clone(), list.clone());
        let _ = no_panic("Remove::build", move || {
            Remove::build(&l1, device, &HouseholdKey::generate(u32::MAX))
        });
        let code = RecoveryCode::generate();
        let _ = no_panic("SetRecovery::build", move || {
            SetRecovery::build(
                &l2,
                &code,
                &[HouseholdKey::generate(1)].into_iter().collect(),
            )
        });
        let invite = InviteCode::generate();
        let _ = no_panic("Authorisation::new", move || {
            Authorisation::new(
                &l3,
                &invite,
                true,
                Moment::from_millis(253_402_300_799_999).unwrap(),
            )
        });
        let _ = no_panic("catch_up", move || l4.catch_up(&[]));
        let _ = no_panic("sender_at", || {
            list.sender_at(&device, Some(u64::MAX)).is_ok()
        });
        let _ = no_panic("welcome", || {
            WelcomePackage {
                household,
                keys: KeyRing::new(),
                members: list.clone(),
            }
            .seal(&InviteCode::generate().wrap_key())
        });
    }
    let mut offset = mailbox::ClockOffset::default();
    offset.learn(
        Moment::from_millis(253_402_300_799_999).unwrap(),
        Moment::from_millis(i64::MIN / 4).unwrap_or(now),
    );
    let _ = no_panic("ClockOffset::now", || {
        offset.now(Moment::from_millis(0).unwrap())
    });
}
