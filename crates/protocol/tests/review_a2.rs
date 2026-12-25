//! The second independent review's probes (review-A2), kept as regression tests. The `old_*` tests retest the
//! first review's findings; each `finding_*` test now asserts the correct behaviour. Kept close to the
//! reviewer's own text so the two can be compared, so clippy's style lints are off here.
#![allow(clippy::all)]

mod review {
    use base64::Engine;
    use homefellow_protocol::keys::SealedHouseholdKey;
    use homefellow_protocol::mailbox::*;
    use homefellow_protocol::membership::*;
    use homefellow_protocol::*;
    use serde_json::json;
    use std::panic::catch_unwind;
    struct Phone {
        id: DeviceId,
        sign: DeviceSigningKey,
        seal: SealingSecretKey,
    }
    impl Phone {
        fn new() -> Self {
            Self {
                id: DeviceId::random(),
                sign: DeviceSigningKey::generate(),
                seal: SealingSecretKey::generate(),
            }
        }
        fn keys(&self) -> DeviceKeys {
            DeviceKeys {
                device: self.id,
                signing_key: self.sign.verifying_key(),
                sealing_key: self.seal.public_key(),
            }
        }
        fn member(&self, adult: bool, n: u64) -> Member {
            Member {
                device: self.id,
                signing_key: self.sign.verifying_key(),
                sealing_key: self.seal.public_key(),
                adult,
                joined_at: n,
                removed_at: None,
            }
        }
        fn list(&self) -> MemberList {
            MemberList::start(HouseholdId::random(), self.member(true, 1))
        }
    }
    fn now() -> Moment {
        Moment::from_millis(1_000_000).unwrap()
    }
    fn entry(p: &Phone, n: u64) -> Entry {
        NewEntry::edit(
            RowId::from_bytes([3; 16]),
            vec![Change::new(
                Line::plain("todo", RowId::from_bytes([4; 16]), "title").unwrap(),
                "text",
            )],
        )
        .finish(p.id, n, &mut Hlc::default(), now())
        .unwrap()
    }
    fn delivery(n: u64, item: DeliveryItem) -> Delivery {
        Delivery {
            number: n,
            received: now(),
            item,
        }
    }
    fn joined(
        list: &MemberList,
        inviter: &Phone,
        code: &InviteCode,
        p: &Phone,
        n: u64,
        adult: bool,
    ) -> Delivery {
        let authorisation = Signed::sign(
            Authorisation::new(list, code, adult, now()).unwrap(),
            inviter.id,
            &inviter.sign,
        )
        .unwrap();
        delivery(
            n,
            DeliveryItem::Joined {
                member: p.member(adult, n),
                admission: Admission::Invite {
                    authorisation,
                    keys_signature: code.sign_keys(list.household, &p.keys()).unwrap(),
                },
            },
        )
    }
    fn join_parts(d: &Delivery) -> (&Member, &Admission) {
        if let DeliveryItem::Joined { member, admission } = &d.item {
            (member, admission)
        } else {
            panic!()
        }
    }
    fn sign_remove(p: &Phone, r: Remove) -> Signed<Remove> {
        Signed::sign(r, p.id, &p.sign).unwrap()
    }
    fn sign_set(p: &Phone, s: SetRecovery) -> Signed<SetRecovery> {
        Signed::sign(s, p.id, &p.sign).unwrap()
    }
    fn ring(n: u32) -> KeyRing {
        (1..=n).map(HouseholdKey::generate).collect()
    }
    // Deliberately bypass seal's local checks, as a faulty signed sender can, to exercise receiving checks.
    fn raw_bundle(
        p: &Phone,
        h: HouseholdId,
        key: &HouseholdKey,
        entries: Vec<serde_json::Value>,
    ) -> Bundle {
        use chacha20poly1305::{
            aead::{Aead, Payload},
            KeyInit, XChaCha20Poly1305, XNonce,
        };
        use ed25519_dalek::Signer;
        let first = entries.first().unwrap()["number"].as_u64().unwrap();
        let last = entries.last().unwrap()["number"].as_u64().unwrap();
        let mut plain = json!({"version":1,"household":h,"key_number":key.number(),"device":p.id,"first":first,"last":last});
        let mut aad = b"homefellow/v1/bundle\n".to_vec();
        aad.extend(canonical::to_vec(&plain).unwrap());
        let cipher = XChaCha20Poly1305::new(key.secret_bytes().into());
        let nonce = [42; 24];
        let mut sealed = nonce.to_vec();
        sealed.extend(
            cipher
                .encrypt(
                    XNonce::from_slice(&nonce),
                    Payload {
                        msg: &serde_json::to_vec(&entries).unwrap(),
                        aad: &aad,
                    },
                )
                .unwrap(),
        );
        plain["sealed"] = json!(base64::engine::general_purpose::STANDARD.encode(&sealed));
        let mut signed = b"homefellow/v1/bundle\n".to_vec();
        signed.extend(canonical::to_vec(&plain).unwrap());
        let sk = ed25519_dalek::SigningKey::from_bytes(&p.sign.to_secret_bytes());
        Bundle {
            version: 1,
            household: h,
            key_number: key.number(),
            device: p.id,
            first,
            last,
            sealed,
            signature: Signature(sk.sign(&signed).to_bytes()),
        }
    }
    #[test]
    fn old_01_all_low_order_encodings_and_sealed_box_interop() {
        let points = [
            "0000000000000000000000000000000000000000000000000000000000000000",
            "0100000000000000000000000000000000000000000000000000000000000000",
            "e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b800",
            "5f9c95bca3508c24b1d0b1559c83ef5b04445cc4581c8e86d8224eddd09f1157",
            "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
            "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
            "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        ];
        for s in points {
            let p: [u8; 32] = hex::decode(s).unwrap().try_into().unwrap();
            for high in [false, true] {
                let mut q = p;
                if high {
                    q[31] |= 128;
                }
                assert_eq!(SealingPublicKey::from_bytes(q).unwrap_err(), Error::WeakKey);
                assert!(serde_json::from_value::<SealingPublicKey>(json!(
                    base64::engine::general_purpose::STANDARD.encode(q)
                ))
                .is_err());
            }
        }
        let secret = SealingSecretKey::from_secret_bytes(&[0x12; 32]);
        let k = HouseholdKey::from_bytes(3, &[0x34; 32]);
        let sealed = k.seal_to(&secret.public_key()).unwrap();
        let external = crypto_box::SecretKey::from([0x12; 32]);
        let plain = external.unseal(&sealed.sealed).unwrap();
        assert_eq!(&plain[..4], &3u32.to_be_bytes());
        assert_eq!(&plain[4..], k.secret_bytes());
        assert_eq!(
            sealed.open(&secret).unwrap().secret_bytes(),
            k.secret_bytes()
        );
        assert!(sealed.open(&SealingSecretKey::generate()).is_err());
        let mut identity = [0; 32];
        identity[0] = 1;
        assert!(VerifyingKey::from_bytes(&identity).is_err());
    }
    #[test]
    fn old_02_extreme_numbers_fail_without_panics() {
        for n in [i64::MIN, i64::MAX] {
            assert!(catch_unwind(|| Value::parse(&n.to_string()))
                .unwrap()
                .is_err());
            assert!(canonical::to_vec(&n).is_err());
        }
        for n in [canonical::MIN_SAFE_INTEGER, canonical::MAX_SAFE_INTEGER] {
            assert!(Value::number(n).is_ok());
            assert!(canonical::to_vec(&n).is_ok());
        }
        let p = Phone::new();
        let h = HouseholdId::random();
        assert!(
            serde_json::from_value::<CollectAfter>(json!({"household":h,"after":u64::MAX}))
                .is_err()
        );
        let req = Authed::new(
            CollectAfter {
                household: h,
                after: u64::MAX,
                ack_through: None,
            },
            RequestAuth {
                device: p.id,
                at: now(),
                nonce: [0; 16],
                signature: Signature([0; 64]),
            },
        );
        assert!(catch_unwind(|| req.verify(&p.sign.verifying_key(), now()))
            .unwrap()
            .is_err());
        let mut e = entry(&p, 1);
        e.rank = i64::MIN;
        assert!(Entry::from_json(&serde_json::to_vec(&e).unwrap()).is_err());
    }
    #[test]
    fn old_03_duplicate_clocks_are_reported_and_winner_is_stable() {
        let p = Phone::new();
        let list = p.list();
        let k = HouseholdKey::generate(1);
        let es = vec![entry(&p, 1), entry(&p, 2)];
        assert_eq!(es[0].clock, es[1].clock);
        assert!(Bundle::seal(list.household, &es, &k, p.id, &p.sign).is_err());
        let b = raw_bundle(
            &p,
            list.household,
            &k,
            es.iter()
                .map(|e| serde_json::to_value(e).unwrap())
                .collect(),
        );
        b.verify(&list, Some(2)).unwrap();
        let opened = b.open(&[k].into_iter().collect()).unwrap();
        assert_eq!(opened.entries.len(), 2);
        assert_eq!(opened.not_rising(), vec![1]);
        assert_eq!(opened.not_rising_after(Some(es[0].clock)), vec![0, 1]);
        let mut cs: Vec<_> = es
            .iter()
            .map(|e| Candidate {
                key: e.id,
                entry: e.id,
                rank: e.rank,
                clock: e.clock.effective(Some(now())),
                applied: true,
                taken_back: false,
            })
            .collect();
        let w = winner(&cs).unwrap().key;
        cs.reverse();
        assert_eq!(winner(&cs).unwrap().key, w);
    }
    #[test]
    fn old_04_reused_invite_is_rejected_and_persisted() {
        let (adult, a, b) = (Phone::new(), Phone::new(), Phone::new());
        let base = adult.list();
        let code = InviteCode::generate();
        let first = joined(&base, &adult, &code, &a, 2, false);
        let second = joined(&base, &adult, &code, &b, 3, false);
        let next = base.apply(&first).unwrap();
        assert!(next.used_invites.contains(&code.ticket().hash()));
        assert_eq!(next.apply(&second), Err(MembershipError::InviteUsed));
        assert_eq!(
            base.catch_up(&[first, second]),
            Err(MembershipError::InviteUsed)
        );
        let package = WelcomePackage {
            household: base.household,
            keys: ring(1),
            members: next.clone(),
        }
        .seal(&code.wrap_key())
        .unwrap()
        .open(&code.wrap_key())
        .unwrap();
        assert_eq!(package.members.used_invites, next.used_invites);
        let mut changed = next.clone();
        changed.used_invites.clear();
        assert_eq!(
            next.check_same(&changed),
            Err(MembershipError::ListMismatch)
        );
    }
    #[test]
    fn old_05_nfc_values_and_nested_values_are_rejected() {
        let p = Phone::new();
        let mut e = entry(&p, 1);
        let k = HouseholdKey::generate(1);
        e.changes[0].value = Value::Text("e\u{301}".into());
        assert!(e.check().is_err());
        assert!(Bundle::seal(p.list().household, &[e.clone()], &k, p.id, &p.sign).is_err());
        e.changes[0].value = EventTime {
            time_zone: Some("e\u{301}".into()),
            ..Default::default()
        }
        .to_value();
        assert!(e.check().is_err());
        e.changes[0].value = Value::text("e\u{301}");
        let b = Bundle::seal(p.list().household, &[e.clone()], &k, p.id, &p.sign).unwrap();
        assert_eq!(
            b.open(&[k].into_iter().collect()).unwrap().entries,
            vec![Received::Known(e)]
        );
    }
    #[test]
    fn old_06_v1_rank_is_rejected_but_future_rank_is_held() {
        let p = Phone::new();
        let mut e = entry(&p, 1);
        for rank in [-1, 1] {
            e.rank = rank;
            assert!(e.check().is_err());
            assert!(Entry::from_json(&serde_json::to_vec(&e).unwrap()).is_err());
        }
        e.needs = 2;
        e.rank = 1;
        e.check().unwrap();
        let k = HouseholdKey::generate(1);
        let b = Bundle::seal(p.list().household, &[e], &k, p.id, &p.sign).unwrap();
        assert!(matches!(
            b.open(&[k].into_iter().collect()).unwrap().entries[0],
            Received::Held(_)
        ));
    }
    #[test]
    fn old_07_recovery_requires_all_key_numbers() {
        let p = Phone::new();
        let mut list = p.list();
        let code = RecoveryCode::generate();
        assert!(SetRecovery::build(&list, &code, &KeyRing::new()).is_err());
        list.key_number = 3;
        let good = SetRecovery::build(&list, &code, &ring(3)).unwrap();
        for nums in [vec![], vec![1, 3], vec![1, 2, 2, 3], vec![1, 2, 3, 4]] {
            let mut bad = good.clone();
            bad.sealed_keys = nums
                .into_iter()
                .map(|n| {
                    HouseholdKey::generate(n)
                        .seal_to(&code.public().sealing_key)
                        .unwrap()
                })
                .collect();
            let set = sign_set(&p, bad);
            assert_eq!(
                verify_set_recovery(&list, &set),
                Err(MembershipError::BadKeySet)
            );
            assert!(list
                .apply(&delivery(
                    2,
                    DeliveryItem::RecoverySet {
                        set,
                        words_for: vec![]
                    }
                ))
                .is_err());
        }
    }
    #[test]
    fn old_08_join_and_removal_boundaries() {
        let (a, b) = (Phone::new(), Phone::new());
        let base = a.list();
        let list = base
            .apply(&joined(&base, &a, &InviteCode::generate(), &b, 10, true))
            .unwrap();
        let bundle = Bundle::seal(
            list.household,
            &[entry(&b, 1)],
            &HouseholdKey::generate(1),
            b.id,
            &b.sign,
        )
        .unwrap();
        for n in [2, 10] {
            assert!(bundle.verify(&list, Some(n)).is_err());
        }
        assert!(bundle.verify(&list, Some(11)).is_ok());
        let r = sign_remove(
            &a,
            Remove::build(&list, b.id, &HouseholdKey::generate(2)).unwrap(),
        );
        let next = list
            .apply(&delivery(
                20,
                DeliveryItem::Removed {
                    remove: r,
                    cancelled_invites: vec![],
                },
            ))
            .unwrap();
        assert!(bundle.verify(&next, Some(19)).is_ok());
        for n in [20, 21] {
            assert!(bundle.verify(&next, Some(n)).is_err());
        }
    }
    #[test]
    fn old_09_original_far_ahead_and_maximum_overflow_probes() {
        let mut h = Hlc::default();
        h.receive(
            &Clock::new(9_000_000, u16::MAX, DeviceId::random()).unwrap(),
            Some(now()),
            now(),
        )
        .unwrap();
        assert_eq!(h.time(), 1_300_000);
        let mut h = Hlc::from_parts((1u64 << 48) - 1, u16::MAX).unwrap();
        assert_eq!(
            h.make(now(), DeviceId::random()),
            Err(Error::ClockExhausted)
        );
    }
    #[test]
    fn old_10_ahead_and_behind_clock_offsets_retry() {
        let p = Phone::new();
        for delta in [-86_400_000, 86_400_000] {
            let local = now().plus_millis(delta).unwrap();
            let request = ReadMembers {
                household: p.list().household,
            };
            let first = Authed::sign(request.clone(), p.id, &p.sign, local).unwrap();
            assert_eq!(
                first.verify(&p.sign.verifying_key(), now()),
                Err(Error::StaleRequest {
                    mailbox_time: now()
                })
            );
            let mut off = ClockOffset::default();
            off.learn(now(), local);
            let retry = off
                .sign(request, p.id, &p.sign, local.plus_millis(1000).unwrap())
                .unwrap();
            assert!(retry
                .verify(&p.sign.verifying_key(), now().plus_millis(1000).unwrap())
                .is_ok());
            assert_ne!(retry.auth.nonce, first.auth.nonce);
        }
    }
    #[test]
    fn finding_clock_at_cap_and_repeated_receives_never_cross_cap() {
        let d = DeviceId::random();
        let cap = 1_300_000;
        let mut h = Hlc::default();
        h.receive(&Clock::new(cap, u16::MAX, d).unwrap(), Some(now()), now())
            .unwrap();
        assert_eq!((h.time(), h.counter()), (cap, u16::MAX));
        let mut h = Hlc::from_parts(cap, u16::MAX).unwrap();
        h.receive(&Clock::new(cap + 100, 0, d).unwrap(), Some(now()), now())
            .unwrap();
        assert_eq!(h, Hlc::from_parts(cap, u16::MAX).unwrap());
        let mut h = Hlc::default();
        for c in [0, 7, u16::MAX, 3, u16::MAX] {
            for t in [cap - 1, cap, cap + 1, 9_000_000] {
                h.receive(&Clock::new(t, c, d).unwrap(), Some(now()), now())
                    .unwrap();
                assert!(h.time() <= cap);
            }
        }
    }
    #[test]
    fn finding_seal_refuses_unchecked_entry_number_without_panicking() {
        let p = Phone::new();
        let mut a = entry(&p, 1);
        a.number = u64::MAX;
        let b = entry(&p, 2);
        let outcome = catch_unwind(|| {
            Bundle::seal(
                p.list().household,
                &[a.clone(), b.clone()],
                &HouseholdKey::generate(1),
                p.id,
                &p.sign,
            )
        });
        assert!(outcome.unwrap().is_err());
        let mut c = b.clone();
        c.number = u64::MAX;
        let mut a2 = entry(&p, 1);
        a2.number = 9_007_199_254_740_991;
        assert!(catch_unwind(|| Bundle::seal_all(
            p.list().household,
            &[a2, c],
            &HouseholdKey::generate(1),
            p.id,
            &p.sign
        ))
        .unwrap()
        .is_err());
    }
    #[test]
    fn finding_reserved_free_addon_is_refused() {
        let r = RowId::random();
        let col = Column::Details(DetailsKey::AddOn {
            addon: ListWord::parse("free").unwrap(),
            entry: ListWord::parse("diet").unwrap(),
        });
        assert!(col.check().is_err());
        assert!(Line::new("entity", r, col).is_err());
    }
    #[test]
    fn finding_entry_check_refuses_incomplete_groups() {
        let p = Phone::new();
        let mut e = entry(&p, 1);
        e.changes[0].line = Line::plain("event", RowId::random(), "time").unwrap();
        e.changes[0].value = Value::parse(r#"{"starts":null}"#).unwrap();
        assert!(EventTime::from_value(&e.changes[0].value).is_err());
        assert!(e.check().is_err());
        let mut json = serde_json::to_value(&e).unwrap();
        assert!(Entry::from_json(&serde_json::to_vec(&json).unwrap()).is_err());
        json["changes"][0]["value"] = json!({"starts":"2027-01-14T09:00","ends":null,"all_day":"no","time_zone":null,"repeats":null});
        assert!(Entry::from_json(&serde_json::to_vec(&json).unwrap()).is_err());
        json["changes"][0]["value"] = json!({"starts":"2027-01-14T09:00","ends":null,"all_day":false,"time_zone":null,"repeats":null,"extra":1});
        assert!(Entry::from_json(&serde_json::to_vec(&json).unwrap()).is_err());
        json["changes"][0]["value"] = json!({"starts":"2027-01-14T09:00","ends":null,"all_day":false,"time_zone":null,"repeats":null});
        assert!(Entry::from_json(&serde_json::to_vec(&json).unwrap()).is_ok());
        assert!(serde_json::from_value::<Entry>({
            let mut j = json.clone();
            j["changes"][0]["value"] = json!({"starts":null});
            j
        })
        .is_err());
    }
    #[test]
    fn finding_recovery_accepts_unordered_complete_keys() {
        let p = Phone::new();
        let mut list = p.list();
        list.key_number = 3;
        let mut set = SetRecovery::build(&list, &RecoveryCode::generate(), &ring(3)).unwrap();
        set.sealed_keys.swap(0, 2);
        let signed = sign_set(&p, set);
        assert_eq!(verify_set_recovery(&list, &signed), Ok(()));
        assert!(list
            .apply(&delivery(
                2,
                DeliveryItem::RecoverySet {
                    set: signed,
                    words_for: vec![]
                }
            ))
            .is_ok());
    }
    #[test]
    fn finding_member_lists_with_same_members_in_different_order_match() {
        let (a, b) = (Phone::new(), Phone::new());
        let base = a.list();
        let next = base
            .apply(&joined(&base, &a, &InviteCode::generate(), &b, 2, true))
            .unwrap();
        let mut permuted = next.clone();
        permuted.members.reverse();
        assert_eq!(next.check_same(&permuted), Ok(()));
        assert_eq!(
            canonical::to_vec(&next).unwrap(),
            canonical::to_vec(&permuted).unwrap()
        );
        let mut dup = serde_json::to_value(&next).unwrap();
        let m = dup["members"][0].clone();
        dup["members"].as_array_mut().unwrap().push(m);
        assert!(serde_json::from_value::<MemberList>(dup).is_err());
    }
    #[test]
    fn finding_membership_refuses_empty_or_malformed_sealed_keys() {
        let (a, b) = (Phone::new(), Phone::new());
        let base = a.list();
        let code = RecoveryCode::generate();
        let good = SetRecovery::build(&base, &code, &ring(1)).unwrap();
        let mut weak_ephemeral = good.sealed_keys[0].sealed.clone();
        weak_ephemeral[..32].copy_from_slice(&[0; 32]);
        for bytes in [vec![], vec![0; 83], vec![0; 85], weak_ephemeral] {
            let mut set = good.clone();
            set.sealed_keys[0].sealed = bytes;
            let set = sign_set(&a, set);
            assert_eq!(
                verify_set_recovery(&base, &set),
                Err(MembershipError::MalformedSealedKey)
            );
            assert_eq!(
                base.apply(&delivery(
                    2,
                    DeliveryItem::RecoverySet {
                        set,
                        words_for: vec![]
                    }
                )),
                Err(MembershipError::MalformedSealedKey)
            );
        }
        let next = base
            .apply(&delivery(
                2,
                DeliveryItem::RecoverySet {
                    set: sign_set(&a, good),
                    words_for: vec![],
                },
            ))
            .unwrap();
        let next = next
            .apply(&joined(&next, &a, &InviteCode::generate(), &b, 3, true))
            .unwrap();
        let good = Remove::build(&next, b.id, &HouseholdKey::generate(2)).unwrap();
        let mut r = good.clone();
        r.sealed_keys[0].key.sealed.clear();
        let r = sign_remove(&a, r);
        assert_eq!(
            verify_removal(&next, &r),
            Err(MembershipError::MalformedSealedKey)
        );
        assert!(next
            .apply(&delivery(
                4,
                DeliveryItem::Removed {
                    remove: r,
                    cancelled_invites: vec![]
                }
            ))
            .is_err());
        let mut r = good;
        r.recovery_key.as_mut().unwrap().sealed.truncate(10);
        let r = sign_remove(&a, r);
        assert_eq!(
            verify_removal(&next, &r),
            Err(MembershipError::MalformedSealedKey)
        );
        // Read from JSON, an empty box is refused outright.
        assert!(
            serde_json::from_value::<SealedHouseholdKey>(json!({"key_number":1,"sealed":""}))
                .is_err()
        );
    }
    #[test]
    fn recovery_signatures_bind_household_list_and_keys() {
        let (a, b) = (Phone::new(), Phone::new());
        let mut list = a.list();
        let code = RecoveryCode::generate();
        list.recovery = Some(code.public());
        let req = Signed::sign_self(
            UseRecovery::new(&code, list.household, list.version, b.keys()).unwrap(),
            &b.sign,
        )
        .unwrap();
        req.verify_self().unwrap();
        let admission = Admission::Recovery {
            list_version: req.body.list_version,
            keys_signature: req.body.keys_signature,
        };
        let m = b.member(true, 2);
        assert!(verify_join(&list, &m, &admission, now()).is_ok());
        let mut other = list.clone();
        other.household = HouseholdId::random();
        assert!(verify_join(&other, &m, &admission, now()).is_err());
        other = list.clone();
        other.version += 1;
        assert_eq!(
            verify_join(&other, &m, &admission, now()),
            Err(MembershipError::StaleList)
        );
        let mut swapped = m.clone();
        swapped.sealing_key = SealingSecretKey::generate().public_key();
        assert_eq!(
            verify_join(&list, &swapped, &admission, now()),
            Err(MembershipError::BadKeysSignature)
        );
        let mut child = m.clone();
        child.adult = false;
        assert_eq!(
            verify_join(&list, &child, &admission, now()),
            Err(MembershipError::WrongAdult)
        );
    }
    #[test]
    fn nonce_headers_and_timestamp_boundaries() {
        let p = Phone::new();
        let request = ReadMembers {
            household: p.list().household,
        };
        let a = Authed::sign(request.clone(), p.id, &p.sign, now()).unwrap();
        let b = Authed::sign(request, p.id, &p.sign, now()).unwrap();
        assert_ne!(a.auth.nonce, b.auth.nonce);
        let mut forged = a.clone();
        forged.auth.nonce[0] ^= 1;
        assert_eq!(
            forged.verify(&p.sign.verifying_key(), now()),
            Err(Error::BadSignature)
        );
        let [(_, d), (_, t), (_, n), (_, s)] = a.auth.to_headers();
        assert_eq!(RequestAuth::from_headers(&d, &t, &n, &s).unwrap(), a.auth);
        for delta in [-300_000, 300_000] {
            assert!(a
                .verify(&p.sign.verifying_key(), now().plus_millis(delta).unwrap())
                .is_ok());
        }
        for delta in [-300_001, 300_001] {
            assert!(matches!(
                a.verify(&p.sign.verifying_key(), now().plus_millis(delta).unwrap()),
                Err(Error::StaleRequest { .. })
            ));
        }
    }
    #[test]
    fn malformed_sealed_bytes_return_errors_without_panics() {
        let p = Phone::new();
        for len in 0..100 {
            let s = SealedHouseholdKey {
                key_number: 1,
                sealed: vec![0; len],
            };
            assert!(catch_unwind(|| s.open(&p.seal)).unwrap().is_err());
        }
        for ms in [i64::MIN, i64::MAX] {
            assert!(catch_unwind(|| Moment::from_millis(ms)).unwrap().is_err());
        }
        let mut off = ClockOffset::default();
        off.learn(
            Moment::parse("9999-12-31T23:59:59.999Z").unwrap(),
            Moment::parse("0000-01-01T00:00:00.000Z").unwrap(),
        );
        assert!(off.now(now()).is_err());
    }
    #[test]
    fn stricter_entry_validation_and_failed_finish_are_atomic() {
        let p = Phone::new();
        let base = entry(&p, 1);
        let mut cases = vec![];
        let mut e = base.clone();
        e.changes.push(e.changes[0].clone());
        cases.push(e);
        let mut e = base.clone();
        e.undoes = Some(EntryId::random());
        cases.push(e);
        let mut e = base.clone();
        e.kind = Kind::Undo;
        cases.push(e);
        let mut e = base.clone();
        e.kind = Kind::Other("edit".into());
        cases.push(e);
        let mut e = base.clone();
        e.changes[0].value = Value::Group(
            [("nested".into(), Value::Group(Default::default()))]
                .into_iter()
                .collect(),
        );
        cases.push(e);
        for e in cases {
            assert!(e.check().is_err());
        }
        let mut h = Hlc::default();
        let before = h;
        assert!(NewEntry::edit(RowId::random(), vec![])
            .finish(p.id, 0, &mut h, now())
            .is_err());
        assert_eq!(h, before);
        let mut unknown = base;
        unknown.kind = Kind::Other("future_word".into());
        assert!(unknown.check().is_ok());
    }
    #[test]
    fn membership_join_validation_matrix() {
        let (adult, child, new) = (Phone::new(), Phone::new(), Phone::new());
        let base = adult.list();
        let list = base
            .apply(&joined(
                &base,
                &adult,
                &InviteCode::generate(),
                &child,
                2,
                false,
            ))
            .unwrap();
        let good = joined(&list, &adult, &InviteCode::generate(), &new, 3, false);
        let (member, admission) = join_parts(&good);
        assert!(verify_join(&list, member, admission, now()).is_ok());
        let by_child = joined(&list, &child, &InviteCode::generate(), &new, 3, true);
        let (m, a) = join_parts(&by_child);
        assert_eq!(
            verify_join(&list, m, a, now()),
            Err(MembershipError::SignerNotAdult)
        );
        let Admission::Invite {
            authorisation,
            keys_signature,
        } = admission
        else {
            panic!()
        };
        for (field, expected) in [
            (0, MembershipError::OtherHousehold),
            (1, MembershipError::FromALaterList),
            (2, MembershipError::InviteCancelled),
            (3, MembershipError::Expired),
            (4, MembershipError::WrongAdult),
        ] {
            let mut auth = authorisation.body.clone();
            match field {
                0 => auth.household = HouseholdId::random(),
                1 => auth.list_version = list.version + 1,
                2 => auth.list_version = 0,
                3 => auth.expires = now(),
                4 => auth.adult = true,
                _ => unreachable!(),
            };
            let adm = Admission::Invite {
                authorisation: Signed::sign(auth, adult.id, &adult.sign).unwrap(),
                keys_signature: *keys_signature,
            };
            assert_eq!(verify_join(&list, member, &adm, now()), Err(expected));
        }
        let mut bad = good.clone();
        if let DeliveryItem::Joined { member, .. } = &mut bad.item {
            member.joined_at = 4;
        }
        assert_eq!(list.apply(&bad), Err(MembershipError::WrongNumber));
        let next = list.apply(&good).unwrap();
        assert_eq!(
            verify_join(&next, member, admission, now()),
            Err(MembershipError::AlreadyMember)
        );
        let mut bad = good.clone();
        if let DeliveryItem::Joined {
            admission: Admission::Invite { keys_signature, .. },
            ..
        } = &mut bad.item
        {
            keys_signature.0[0] ^= 1;
        }
        assert!(list.apply(&bad).is_err());
        assert!(list.catch_up(&[bad]).is_err());
        // Separate unused authorisation from an older list stays valid until expiry or a key change.
        let old_unused = joined(&base, &adult, &InviteCode::generate(), &new, 3, false);
        assert!(list.apply(&old_unused).is_ok());
    }
    #[test]
    fn removal_and_recovery_validation_matrix() {
        let (a, b, c, child) = (Phone::new(), Phone::new(), Phone::new(), Phone::new());
        let base = a.list();
        let mut list = base
            .apply(&joined(&base, &a, &InviteCode::generate(), &b, 2, true))
            .unwrap();
        list = list
            .apply(&joined(&list, &a, &InviteCode::generate(), &c, 3, true))
            .unwrap();
        list = list
            .apply(&joined(
                &list,
                &a,
                &InviteCode::generate(),
                &child,
                4,
                false,
            ))
            .unwrap();
        list.recovery = Some(RecoveryCode::generate().public());
        let good = Remove::build(&list, b.id, &HouseholdKey::generate(2)).unwrap();
        let mut reversed = good.clone();
        reversed.sealed_keys.reverse();
        assert!(verify_removal(&list, &sign_remove(&a, reversed)).is_ok());
        for field in 0..9 {
            let mut bad = good.clone();
            match field {
                0 => bad.list_version -= 1,
                1 => bad.household = HouseholdId::random(),
                2 => bad.device = DeviceId::random(),
                3 => bad.key_number += 1,
                4 => {
                    bad.sealed_keys.pop();
                }
                5 => bad.sealed_keys.push(bad.sealed_keys[0].clone()),
                6 => bad.sealed_keys[0].key.key_number += 1,
                7 => bad.recovery_key = None,
                8 => bad.recovery_key.as_mut().unwrap().key_number += 1,
                _ => unreachable!(),
            };
            let r = sign_remove(&a, bad);
            assert!(verify_removal(&list, &r).is_err());
            assert!(list
                .apply(&delivery(
                    5,
                    DeliveryItem::Removed {
                        remove: r,
                        cancelled_invites: vec![]
                    }
                ))
                .is_err());
        }
        assert_eq!(
            verify_removal(&list, &sign_remove(&child, good.clone())),
            Err(MembershipError::SignerNotAdult)
        );
        let removed = list
            .apply(&delivery(
                5,
                DeliveryItem::Removed {
                    remove: sign_remove(&a, good.clone()),
                    cancelled_invites: vec![],
                },
            ))
            .unwrap();
        let remove_a = Remove::build(&removed, a.id, &HouseholdKey::generate(3)).unwrap();
        assert_eq!(
            verify_removal(&removed, &sign_remove(&b, remove_a)),
            Err(MembershipError::SignerRemoved)
        );
        let set = SetRecovery::build(&list, &RecoveryCode::generate(), &ring(1)).unwrap();
        assert!(verify_set_recovery(&list, &sign_set(&a, set.clone())).is_ok());
        assert_eq!(
            verify_set_recovery(&list, &sign_set(&child, set.clone())),
            Err(MembershipError::SignerNotAdult)
        );
        let mut stale = set.clone();
        stale.list_version -= 1;
        assert_eq!(
            verify_set_recovery(&list, &sign_set(&a, stale)),
            Err(MembershipError::StaleList)
        );
        let mut other = set;
        other.household = HouseholdId::random();
        assert_eq!(
            verify_set_recovery(&list, &sign_set(&a, other)),
            Err(MembershipError::OtherHousehold)
        );
    }
    #[test]
    fn catch_up_gaps_order_tampering_and_consistent_history() {
        let (a, b) = (Phone::new(), Phone::new());
        let base = a.list();
        let k = HouseholdKey::generate(1);
        let bundle = Bundle::seal(base.household, &[entry(&a, 1)], &k, a.id, &a.sign).unwrap();
        let d2 = delivery(2, DeliveryItem::Bundle { bundle });
        let d3 = joined(&base, &a, &InviteCode::generate(), &b, 3, true);
        let next = base.catch_up(&[d2.clone(), d3.clone()]).unwrap();
        assert_eq!(next, base.apply(&d3).unwrap());
        next.check_same(&next.clone()).unwrap();
        assert_eq!(base.catch_up(&[d3.clone()]), Err(MembershipError::Gap));
        assert_eq!(
            base.catch_up(&[d3.clone(), d2.clone()]),
            Err(MembershipError::Gap)
        );
        assert_eq!(base.catch_up(&[d2.clone(), d2]), Err(MembershipError::Gap));
        assert_eq!(next.apply(&d3), Err(MembershipError::OutOfOrder));
        assert_eq!(
            base.apply(&delivery(
                2,
                DeliveryItem::Started {
                    member: a.member(true, 2)
                }
            )),
            Err(MembershipError::UnexpectedStart)
        );
        for field in 0..5 {
            let mut altered = next.clone();
            match field {
                0 => altered.members[0].adult = false,
                1 => altered.version += 1,
                2 => altered.key_number += 1,
                3 => altered.key_changed_at += 1,
                4 => altered.as_of += 1,
                _ => unreachable!(),
            };
            assert_eq!(
                next.check_same(&altered),
                Err(MembershipError::ListMismatch)
            );
        }
    }
    #[test]
    fn opened_bundle_keeps_held_entries_in_clock_validation() {
        let p = Phone::new();
        let list = p.list();
        let key = HouseholdKey::generate(1);
        let mut es: Vec<_> = (1..=4)
            .map(|n| serde_json::to_value(entry(&p, n)).unwrap())
            .collect();
        for (i, t) in [10, 5, 9, 11].iter().enumerate() {
            es[i]["clock"] = json!(Clock::new(*t, 0, p.id).unwrap());
        }
        es[0]["needs"] = json!(2);
        es[0]["future_fraction"] = json!(0.5);
        let b = raw_bundle(&p, list.household, &key, es);
        b.verify(&list, Some(2)).unwrap();
        let opened = b.open(&[key].into_iter().collect()).unwrap();
        assert_eq!(opened.not_rising(), vec![1, 2]);
        assert_eq!(
            opened.not_rising_after(Some(Clock::new(10, 0, p.id).unwrap())),
            vec![0, 1, 2]
        );
        assert!(matches!(opened.entries[0], Received::Held(_)));
    }
    #[test]
    fn finding_every_constructible_length_roundtrips() {
        for n in [0, 10_000, 1_000_000_000, u32::MAX] {
            assert!(Length::new(n, LengthUnit::Days).is_err());
        }
        assert!(Length::parse("P10000D").is_err());
        for unit in [
            LengthUnit::Days,
            LengthUnit::Weeks,
            LengthUnit::Months,
            LengthUnit::Years,
        ] {
            for n in 1..=9_999 {
                let length = Length::new(n, unit).unwrap();
                assert_eq!(Length::parse(&length.to_text()).unwrap(), length);
            }
        }
        let timing = TodoTiming {
            repeats_every: Some(Length::new(9_999, LengthUnit::Days).unwrap()),
            ..Default::default()
        };
        assert_eq!(TodoTiming::from_value(&timing.to_value()).unwrap(), timing);
    }
    #[test]
    fn optional_fields_in_signed_messages_are_safe_but_group_fields_are_required() {
        let a = Phone::new();
        let base = a.list();
        let r = sign_remove(
            &a,
            Remove::build(&base, a.id, &HouseholdKey::generate(2)).unwrap(),
        );
        let mut json = serde_json::to_value(&r).unwrap();
        json["body"].as_object_mut().unwrap().remove("recovery_key");
        let parsed: Signed<Remove> = serde_json::from_value(json).unwrap();
        assert_eq!(parsed, r);
        assert!(verify_removal(&base, &parsed).is_ok());
        let group: EventTime = serde_json::from_str("{}").unwrap();
        assert_eq!(group, EventTime::default());
        assert!(EventTime::from_value(&Value::parse("{}").unwrap()).is_err());
    }
    #[test]
    fn finding_recovery_key_count_never_sizes_an_allocation() {
        if std::env::var_os("REVIEW_A2_ALLOCATION_CHILD").is_some() {
            let p = Phone::new();
            let mut list = p.list();
            list.key_number = u32::MAX;
            // All inputs fit the wire types; only the untrusted key number is enormous.
            let code = RecoveryCode::generate();
            let set = SetRecovery {
                household: list.household,
                list_version: list.version,
                recovery_key: code.public(),
                ticket_hash: code.ticket().hash(),
                sealed_keys: vec![],
                list: list.clone(),
                anchor: Signature([0; 64]),
            };
            assert_eq!(set.check_keys(&list), Err(MembershipError::BadKeySet));
            return;
        }
        let exe = std::env::current_exe().unwrap();
        let result=std::process::Command::new("bash")
  .arg("-c").arg("ulimit -c 0; ulimit -v 262144; exec \"$1\" --exact review::finding_recovery_key_count_never_sizes_an_allocation --nocapture")
  .arg("review-allocation").arg(exe).env("REVIEW_A2_ALLOCATION_CHILD","1").output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
