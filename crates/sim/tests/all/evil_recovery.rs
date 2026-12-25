//! A mailbox that makes up the household's history for a device recovering from the words alone, ported from
//! the review of package F. It uses only what a mailbox holds: public keys, sealed blobs, stored bundles. It never
//! has the recovery code, so it can't make the recovery anchor for its own history: the device refuses it with a
//! typed event and seals nothing.

use std::sync::{Arc, Mutex};

use homefellow_core::keys::device_signing_key;
use homefellow_core::{Device, Event, MemoryKeyStore, Status, Stop, StoreOptions, Who, Write};
use homefellow_protocol::mailbox::*;
use homefellow_protocol::membership::{
    Authorisation, DeviceKeys, InviteCode, RecoveryError, Remove, SetRecovery, Signed,
};
use homefellow_protocol::*;
use homefellow_sim::Sim;

use crate::common::*;

struct St {
    household: HouseholdId,
    now: Moment,
    sam: Member,
    sam_bundles: Vec<Bundle>,
    real_set: SetRecovery,
    f_id: DeviceId,
    f_sign: DeviceSigningKey,
    f_seal: SealingSecretKey,
    evil_key: HouseholdKey,
    list: Option<MemberList>,
    items: Vec<Delivery>,
    captured: Vec<Bundle>,
}
struct Evil(Mutex<St>);
fn off<T>() -> Result<T, MailboxError> {
    Err(MailboxError::Transport {
        message: "no".into(),
    })
}

impl St {
    fn push(&mut self, item: DeliveryItem) {
        let number = self.items.len() as u64 + 1;
        let d = Delivery {
            number,
            received: self.now,
            item,
        };
        // The mailbox hands the item over whether or not it checks out; it can't make the recovery anchor.
        if let Some(next) = self.list.as_ref().and_then(|l| l.apply(&d).ok()) {
            self.list = Some(next);
        }
        self.items.push(d);
    }
}
impl Mailbox for Evil {
    fn start(&self, _: &StartRequest) -> Result<MemberList, MailboxError> {
        off()
    }
    fn join(&self, _: &JoinRequest) -> Result<JoinResponse, MailboxError> {
        off()
    }
    fn leave_invite(&self, _: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
        off()
    }
    fn remove_device(&self, _: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
        off()
    }
    fn read_members(&self, _: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
        Ok(self.0.lock().unwrap().list.clone().unwrap())
    }
    fn collect_keys(&self, _: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
        off()
    }
    fn put_file(&self, _: &Authed<PutFile>) -> Result<Done, MailboxError> {
        off()
    }
    fn get_file(&self, _: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
        off()
    }
    fn set_wake(&self, _: &Authed<SetWake>) -> Result<Done, MailboxError> {
        off()
    }
    fn set_recovery(&self, _: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
        off()
    }
    fn lookup_recovery(&self, _: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
        // Started(F) v1, Joined(Sam) v2, RecoverySet v3.
        Ok(RecoveryLookup {
            household: self.0.lock().unwrap().household,
            list_version: 3,
        })
    }
    fn use_recovery(&self, r: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
        let mut s = self.0.lock().unwrap();
        let (h, now) = (s.household, s.now);
        // 1: the household "was started" by a device of the mailbox's own making.
        let f = Member {
            device: s.f_id,
            signing_key: s.f_sign.verifying_key(),
            sealing_key: s.f_seal.public_key(),
            adult: true,
            joined_at: 1,
            removed_at: None,
        };
        s.items.push(Delivery {
            number: 1,
            received: now,
            item: DeliveryItem::Started { member: f.clone() },
        });
        s.list = Some(MemberList::start(h, f));
        // 2: F "invites" the real Sam: the mailbox knows Sam's public keys and makes the invite code itself.
        let code = InviteCode::generate();
        let auth = Signed::sign(
            Authorisation::new(s.list.as_ref().unwrap(), &code, true, now).unwrap(),
            s.f_id,
            &s.f_sign,
        )
        .unwrap();
        let sam_keys = DeviceKeys {
            device: s.sam.device,
            signing_key: s.sam.signing_key,
            sealing_key: s.sam.sealing_key.clone(),
        };
        let sig = code.sign_keys(h, &sam_keys).unwrap();
        let mut sam = s.sam.clone();
        sam.joined_at = 2;
        s.push(DeliveryItem::Joined {
            member: sam,
            admission: Admission::Invite {
                authorisation: auth,
                keys_signature: sig,
            },
        });
        // 3: F "sets recovery": the real public halves and the real sealed keys, copied; signed by F.
        let mut set = s.real_set.clone();
        set.list_version = s.list.as_ref().unwrap().version;
        let set = Signed::sign(set, s.f_id, &s.f_sign).unwrap();
        s.push(DeliveryItem::RecoverySet {
            set,
            words_for: vec![],
        });
        // Sam's real bundles, renumbered.
        for b in s.sam_bundles.clone() {
            s.push(DeliveryItem::Bundle { bundle: b });
        }
        // The recovering device, admitted on its own recovery signature.
        let k = &r.body.keys;
        let n = s.items.len() as u64 + 1;
        let me = Member {
            device: k.device,
            signing_key: k.signing_key,
            sealing_key: k.sealing_key.clone(),
            adult: true,
            joined_at: n,
            removed_at: None,
        };
        s.push(DeliveryItem::Joined {
            member: me,
            admission: Admission::Recovery {
                list_version: r.body.list_version,
                keys_signature: r.body.keys_signature,
            },
        });
        // F "removes" itself: the new household key is the mailbox's own.
        let remove = Remove::build(s.list.as_ref().unwrap(), s.f_id, &s.evil_key).unwrap();
        let remove = Signed::sign(remove, s.f_id, &s.f_sign).unwrap();
        s.push(DeliveryItem::Removed {
            remove,
            cancelled_invites: vec![],
        });
        Ok(RecoveryResponse {
            household: h,
            members: s.list.clone().unwrap(),
            keys: s.real_set.sealed_keys.clone(),
        })
    }
    fn send_bundle(&self, r: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
        let mut s = self.0.lock().unwrap();
        s.captured.push(r.request.bundle.clone());
        s.push(DeliveryItem::Bundle {
            bundle: r.request.bundle.clone(),
        });
        Ok(Receipt {
            number: s.items.len() as u64,
            received: s.now,
        })
    }
    fn collect(&self, r: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
        let s = self.0.lock().unwrap();
        Ok(Collected {
            items: s
                .items
                .iter()
                .filter(|d| d.number > r.request.after)
                .cloned()
                .collect(),
            more: false,
            has_wanted: None,
            holding_back: None,
        })
    }
}

#[test]
fn a_made_up_history_is_refused_and_nothing_is_sealed_under_the_mailboxs_key() {
    let mut sim = Sim::new(7, 50);
    let (mut d, words) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let todo = add_todo(sam, "Renew the Honda's registration");
    settle(&mut [sam]);
    // What the real mailbox holds (read here with Sam's request key only to fetch the stored items).
    let household = sam.dev().household().unwrap().unwrap();
    let (sam_id, sam_key) = device_signing_key(&sam.keys).unwrap().unwrap();
    let got = sim
        .mailbox
        .collect(
            &Authed::sign(
                CollectAfter {
                    household,
                    after: 0,
                    ack_through: None,
                },
                sam_id,
                &sam_key,
                sim.now(),
            )
            .unwrap(),
        )
        .unwrap();
    let mut sam_member = None;
    let mut bundles = vec![];
    let mut real_set = None;
    for it in got.items {
        match it.item {
            DeliveryItem::Started { member } => sam_member = Some(member),
            DeliveryItem::Bundle { bundle } => bundles.push(bundle),
            DeliveryItem::RecoverySet { set, .. } => real_set = Some(set.body),
            _ => {}
        }
    }
    let evil = Arc::new(Evil(Mutex::new(St {
        household,
        now: sim.now(),
        sam: sam_member.unwrap(),
        sam_bundles: bundles,
        real_set: real_set.unwrap(),
        f_id: DeviceId::random(),
        f_sign: DeviceSigningKey::generate(),
        f_seal: SealingSecretKey::generate(),
        evil_key: HouseholdKey::generate(2),
        list: None,
        items: vec![],
        captured: vec![],
    })));
    // Every device is lost. A new one recovers from the words alone, through this mailbox.
    let dir = homefellow_sim::temp_dir();
    let now = sim.now();
    let mut found = Device::open(
        dir.path().join("found.sqlite"),
        StoreOptions {
            rules_version: homefellow_protocol::RULES_VERSION,
            now: Arc::new(move || now),
        },
        Box::new(MemoryKeyStore::new()),
        homefellow_core::fixed_mailbox(evil.clone()),
    )
    .unwrap();
    let report = found
        .recover(ADDRESS, &words, "Sam's replacement", Some(sam_p()).into())
        .unwrap();
    assert_eq!(report.stopped, Some(Stop::RecoveryRefused), "{report:?}");
    assert!(
        report.events.iter().any(|e| matches!(
            e,
            Event::RecoveryRefused {
                error: RecoveryError::ChangeRefused { .. } | RecoveryError::AnchorInvalid
            }
        )),
        "{report:?}"
    );
    // Nothing from the made-up history was taken: no list, no key, none of the family's data.
    assert!(found.members().unwrap().is_none());
    assert!(found.key_numbers().unwrap().is_empty());
    assert!(found.store().row("todo", &todo).unwrap().is_none());
    // The person adds something private anyway; nothing is sealed, so the mailbox reads nothing.
    found
        .store_mut()
        .save(
            Who::person(sam_p()),
            Kind::Add,
            vec![Write::add("todo", [("title", t("Call the lawyer"))])],
        )
        .unwrap();
    let r = found.sync().unwrap();
    assert_eq!(r.stopped, Some(Stop::RecoveryRefused));
    assert!(r.sent.is_empty());
    assert!(matches!(
        found.status().unwrap(),
        Status::Member { adult: None, .. }
    ));
    let s = evil.0.lock().unwrap();
    assert!(s.captured.is_empty(), "nothing went on the wire");
    let ring: KeyRing = [HouseholdKey::from_bytes(2, s.evil_key.secret_bytes())]
        .into_iter()
        .collect();
    assert!(s.captured.iter().all(|b| b.open(&ring).is_err()));
}
