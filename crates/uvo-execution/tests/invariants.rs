//! INV-01 … INV-20, each with a positive test (the rule holds) and a negative
//! test (breaking the rule is refused). Together these are the acceptance
//! criteria in `docs/invariants-status.md`; a change that weakens one of them
//! must change that file in the same commit.

use uvo_authority::{Mandate, Permission, Recipient};
use uvo_execution::{apply, delta, total_supply_all, validate, AuthReport, RejectionCode};
use uvo_state::{Attestation, IdentitySnapshot, State};
use uvo_transaction::{Leg, Output, SignerRef, Transaction, TxBody};
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, MandateId, ObjectId, Quantity,
    TxId,
};
use uvo_value::{derive_object_id, AssetClass, ObjectState, ValueObject};

const DOMAIN_BYTE: u8 = 9;

fn eid(n: u8) -> EntityId {
    EntityId::from_bytes([n; 32])
}
fn did(n: u8) -> DeviceId {
    DeviceId::from_bytes([100 + n; 32])
}
fn domain() -> DomainId {
    DomainId::from_bytes([DOMAIN_BYTE; 32])
}
fn chain() -> ChainId {
    ChainId::from_bytes([1u8; 32])
}
fn asset() -> AssetClassId {
    AssetClass::new("TEST", 0, Some(eid(1)), domain()).id
}

/// A test world: a state with a few identities and one asset class, plus a
/// nonce so every transaction id is unique within a test.
struct Ctx {
    state: State,
    nonce: u64,
}

impl Ctx {
    fn new() -> Ctx {
        let mut state = State::new(domain());
        for n in 1..=6u8 {
            state.identities.insert(
                eid(n),
                IdentitySnapshot {
                    root: Hash32::from_bytes([n; 32]),
                    devices: vec![did(n)],
                    epoch: 0,
                },
            );
        }
        state.register_asset(AssetClass::new("TEST", 0, Some(eid(1)), domain()));
        Ctx { state, nonce: 100 }
    }

    fn signers(pairs: &[(u8, u8)]) -> Vec<SignerRef> {
        pairs
            .iter()
            .map(|(identity, device)| SignerRef {
                identity: eid(*identity),
                device: did(*device),
            })
            .collect()
    }

    fn at(
        &mut self,
        body: TxBody,
        pairs: &[(u8, u8)],
        timestamp: u64,
    ) -> Result<TxId, RejectionCode> {
        self.nonce += 1;
        let signers = Self::signers(pairs);
        let tx = Transaction {
            domain: domain(),
            chain: chain(),
            timestamp,
            nonce: self.nonce,
            body,
            signers: signers.clone(),
        };
        let mut auth = AuthReport::new();
        for signer in &signers {
            auth.mark_verified(signer.identity, signer.device);
        }
        match apply(&self.state, &tx, &auth) {
            Ok(next) => {
                self.state = next;
                Ok(tx.id())
            }
            Err(rejection) => Err(rejection.code),
        }
    }

    fn submit(&mut self, body: TxBody, pairs: &[(u8, u8)]) -> Result<TxId, RejectionCode> {
        let at = self.nonce + 1;
        self.at(body, pairs, at)
    }

    /// Submit without marking any signature verified (to exercise INV-03).
    fn submit_unverified(
        &mut self,
        body: TxBody,
        pairs: &[(u8, u8)],
    ) -> Result<TxId, RejectionCode> {
        self.nonce += 1;
        let tx = Transaction {
            domain: domain(),
            chain: chain(),
            timestamp: self.nonce,
            nonce: self.nonce,
            body,
            signers: Self::signers(pairs),
        };
        match apply(&self.state, &tx, &AuthReport::new()) {
            Ok(next) => {
                self.state = next;
                Ok(tx.id())
            }
            Err(rejection) => Err(rejection.code),
        }
    }

    fn issue(&mut self, to: u8, amount: u128) -> ObjectId {
        let id = self
            .submit(
                TxBody::Issue {
                    asset: asset(),
                    to: eid(to),
                    amount: Quantity::new(amount),
                },
                &[(1, 1)],
            )
            .expect("issuer may issue");
        derive_object_id(asset(), Quantity::new(amount), eid(to), id, 0)
    }

    fn transfer(
        &mut self,
        inputs: Vec<ObjectId>,
        outputs: Vec<(u8, u128)>,
        by: (u8, u8),
    ) -> Result<TxId, RejectionCode> {
        self.submit(
            TxBody::Transfer {
                inputs,
                outputs: outputs
                    .into_iter()
                    .map(|(to, amount)| Output {
                        to: eid(to),
                        amount: Quantity::new(amount),
                    })
                    .collect(),
                memo: None,
            },
            &[by],
        )
    }
}

fn mandate(limit: u128, expires_at: Option<u64>, parent: Option<MandateId>) -> Mandate {
    Mandate {
        id: MandateId::ZERO,
        principal: eid(2),
        delegate: eid(3),
        permissions: vec![Permission::Transfer],
        limit: Some(Quantity::new(limit)),
        asset: Some(asset()),
        domain: domain(),
        recipients: Recipient::Any,
        valid_from: 0,
        expires_at,
        nonce: 1,
        delegatable: true,
        parent,
    }
    .with_id()
}

// INV-01 — quantity conservation per asset class.
#[test]
fn inv01_conservation_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.transfer(vec![o], vec![(3, 300), (2, 700)], (2, 2))
        .unwrap();
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(1000));
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::new(700));
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(300));
}

#[test]
fn inv01_conservation_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    // Outputs sum to 300, inputs to 1000: value would be destroyed.
    assert_eq!(
        ctx.transfer(vec![o], vec![(3, 300)], (2, 2)),
        Err(RejectionCode::ConservationViolation)
    );
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(1000));
}

// INV-02 — no double-spend of finalized objects.
#[test]
fn inv02_double_spend_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    assert_eq!(ctx.state.objects.get(&o).unwrap().state, ObjectState::Spent);
}

#[test]
fn inv02_double_spend_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    assert_eq!(
        ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)),
        Err(RejectionCode::DoubleSpend)
    );
}

// INV-03 — every operation is authorized.
#[test]
fn inv03_authorization_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert!(ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).is_ok());
}

#[test]
fn inv03_authorization_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    // Identity 4 signs a transfer of identity 2's object without a mandate.
    assert_eq!(
        ctx.transfer(vec![o], vec![(3, 1000)], (4, 4)),
        Err(RejectionCode::NoAuthority)
    );
    assert_eq!(
        ctx.submit_unverified(
            TxBody::Transfer {
                inputs: vec![o],
                outputs: vec![Output {
                    to: eid(3),
                    amount: Quantity::new(1000)
                }],
                memo: None,
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::SignatureMissing)
    );
}

// INV-04 — no unauthorized issuance.
#[test]
fn inv04_issuance_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert!(ctx.state.objects.contains_key(&o));
}

#[test]
fn inv04_issuance_negative() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.submit(
            TxBody::Issue {
                asset: asset(),
                to: eid(2),
                amount: Quantity::new(1000)
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::UnauthorizedIssuance)
    );
}

// INV-05 — deterministic execution F(S,T)=S'.
#[test]
fn inv05_determinism_positive() {
    let build = || {
        let mut ctx = Ctx::new();
        let o = ctx.issue(2, 1000);
        ctx.transfer(vec![o], vec![(3, 300), (2, 700)], (2, 2))
            .unwrap();
        ctx
    };
    let a = build();
    let b = build();
    assert_eq!(a.state.commitment(), b.state.commitment());
}

#[test]
fn inv05_determinism_negative() {
    let tx = Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: 5,
        nonce: 5,
        body: TxBody::Issue {
            asset: asset(),
            to: eid(2),
            amount: Quantity::new(1000),
        },
        signers: Ctx::signers(&[(1, 1)]),
    };
    let mut other = tx.clone();
    other.timestamp = 6;
    assert_ne!(
        tx.id(),
        other.id(),
        "a different transaction must have a different id"
    );
}

// INV-06 — atomicity of local transactions.
#[test]
fn inv06_atomicity_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.transfer(vec![o], vec![(3, 400), (2, 600)], (2, 2))
        .unwrap();
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::new(600));
}

#[test]
fn inv06_atomicity_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let tx = ctx
        .transfer(vec![o], vec![(3, 400), (2, 600)], (2, 2))
        .unwrap();
    let alice_obj = derive_object_id(asset(), Quantity::new(600), eid(2), tx, 1);
    // One input is already spent: the whole transaction must be refused, and
    // the still-unspent input must NOT have been marked spent.
    assert_eq!(
        ctx.transfer(vec![o, alice_obj], vec![(3, 600)], (2, 2)),
        Err(RejectionCode::DoubleSpend)
    );
    assert_eq!(
        ctx.state.objects.get(&alice_obj).unwrap().state,
        ObjectState::Unspent
    );
}

// INV-07 — history integrity (hash-linked).
#[test]
fn inv07_history_positive() {
    let tx = Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: 1,
        nonce: 1,
        body: TxBody::Issue {
            asset: asset(),
            to: eid(2),
            amount: Quantity::new(10),
        },
        signers: Ctx::signers(&[(1, 1)]),
    };
    assert_eq!(
        tx.id(),
        tx.clone().id(),
        "the id is a pure function of the body"
    );
}

#[test]
fn inv07_history_negative() {
    let base = Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: 1,
        nonce: 1,
        body: TxBody::Issue {
            asset: asset(),
            to: eid(2),
            amount: Quantity::new(10),
        },
        signers: Ctx::signers(&[(1, 1)]),
    };
    let mut changed = base.clone();
    changed.body = TxBody::Issue {
        asset: asset(),
        to: eid(2),
        amount: Quantity::new(11),
    };
    assert_ne!(base.id(), changed.id());
    let mut moved = base.clone();
    moved.chain = ChainId::from_bytes([2u8; 32]);
    assert_ne!(
        base.id(),
        moved.id(),
        "the chain is inside the hashed bytes"
    );
}

// INV-08 — revocations are respected.
#[test]
fn inv08_revocation_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert!(ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).is_ok());
}

#[test]
fn inv08_revocation_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    // Identity 2 keeps only device 2; device 7 is not trusted (a revocation).
    ctx.submit_unverified(
        TxBody::BindIdentity {
            identity: eid(2),
            root: Hash32::from_bytes([2u8; 32]),
            devices: vec![did(2)],
            via_recovery: false,
        },
        &[(2, 2)],
    )
    .err();
    // Re-run with a verified signature so the bind succeeds.
    ctx.submit(
        TxBody::BindIdentity {
            identity: eid(2),
            root: Hash32::from_bytes([2u8; 32]),
            devices: vec![did(2)],
            via_recovery: false,
        },
        &[(2, 2)],
    )
    .unwrap();
    // Now a signature from an unknown/revoked device is refused.
    ctx.state.identities.get_mut(&eid(2)).unwrap().devices = vec![did(2)];
    assert_eq!(
        ctx.submit_unverified(
            TxBody::Transfer {
                inputs: vec![o],
                outputs: vec![Output {
                    to: eid(3),
                    amount: Quantity::new(1000)
                }],
                memo: None,
            },
            &[(2, 7)],
        ),
        Err(RejectionCode::SignatureMissing),
    );
    assert_eq!(
        ctx.submit(
            TxBody::Transfer {
                inputs: vec![o],
                outputs: vec![Output {
                    to: eid(3),
                    amount: Quantity::new(1000)
                }],
                memo: None,
            },
            &[(2, 7)],
        ),
        Err(RejectionCode::UntrustedDevice),
    );
}

// INV-09 — delegation limits are respected.
#[test]
fn inv09_delegation_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Delegate {
            mandate: mandate(50, None, None),
        },
        &[(2, 2)],
    )
    .unwrap();
    let tx = ctx
        .transfer(vec![o], vec![(4, 40), (2, 960)], (3, 3))
        .unwrap();
    assert!(ctx.state.applied.contains(&tx));
}

#[test]
fn inv09_delegation_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Delegate {
            mandate: mandate(50, None, None),
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.transfer(vec![o], vec![(4, 60), (2, 940)], (3, 3)),
        Err(RejectionCode::MandateDenied)
    );
}

// INV-10 — economic domains are separated.
#[test]
fn inv10_domain_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 100);
    assert!(ctx.transfer(vec![o], vec![(3, 100)], (2, 2)).is_ok());
}

#[test]
fn inv10_domain_negative() {
    let ctx = Ctx::new();
    let tx = Transaction {
        domain: DomainId::from_bytes([8u8; 32]),
        chain: chain(),
        timestamp: 1,
        nonce: 1,
        body: TxBody::Unlock {
            lock: uvo_types::LockId::from_bytes([1u8; 32]),
        },
        signers: Ctx::signers(&[(1, 1)]),
    };
    let mut auth = AuthReport::new();
    for signer in &tx.signers {
        auth.mark_verified(signer.identity, signer.device);
    }
    assert_eq!(
        apply(&ctx.state, &tx, &auth).unwrap_err().code,
        RejectionCode::DomainMismatch
    );
}

// INV-11 — no unauthorized negative balances.
#[test]
fn inv11_overdraw_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 300);
    assert!(ctx.transfer(vec![o], vec![(3, 300)], (2, 2)).is_ok());
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::ZERO);
}

#[test]
fn inv11_overdraw_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 300);
    // Spending 700 from a 300 object cannot preserve conservation.
    assert_eq!(
        ctx.transfer(vec![o], vec![(3, 700)], (2, 2)),
        Err(RejectionCode::ConservationViolation)
    );
}

// INV-12 — no reuse of finalized transactions.
#[test]
fn inv12_replay_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let tx = ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    assert!(ctx.state.applied.contains(&tx));
    assert_eq!(ctx.state.applied.iter().filter(|id| **id == tx).count(), 1);
}

#[test]
fn inv12_replay_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let tx = Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: 55,
        nonce: 55,
        body: TxBody::Transfer {
            inputs: vec![o],
            outputs: vec![Output {
                to: eid(3),
                amount: Quantity::new(1000),
            }],
            memo: None,
        },
        signers: Ctx::signers(&[(2, 2)]),
    };
    let mut auth = AuthReport::new();
    auth.mark_verified(eid(2), did(2));
    let first = apply(&ctx.state, &tx, &auth).unwrap();
    assert_eq!(
        apply(&first, &tx, &auth).unwrap_err().code,
        RejectionCode::Replay
    );
}

// INV-13 — locks and encumbrances are respected.
#[test]
fn inv13_locks_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert!(ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).is_ok());
}

#[test]
fn inv13_locks_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Lock {
            objects: vec![o],
            reason: "escrow".to_owned(),
            expires_at: None,
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)),
        Err(RejectionCode::ObjectLocked)
    );
}

// INV-14 — assets of different issuers are distinct.
#[test]
fn inv14_asset_distinct_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert!(ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).is_ok());
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1000));
}

#[test]
fn inv14_asset_distinct_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    // Fabricate a second object of a different asset class in the same state.
    let other_asset = AssetClass::new("OTHER", 0, Some(eid(1)), domain()).id;
    ctx.state
        .register_asset(AssetClass::new("OTHER", 0, Some(eid(1)), domain()));
    let foreign = derive_object_id(
        other_asset,
        Quantity::new(100),
        eid(2),
        TxId::from_bytes([1u8; 32]),
        9,
    );
    ctx.state.objects.insert(
        foreign,
        ValueObject {
            id: foreign,
            asset: other_asset,
            amount: Quantity::new(100),
            owner: eid(2),
            domain: domain(),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([1u8; 32]),
            index: 9,
        },
    );
    assert_eq!(
        ctx.transfer(vec![o, foreign], vec![(3, 1100)], (2, 2)),
        Err(RejectionCode::AssetClassMismatch)
    );
}

// INV-15 — binary representation compatibility.
#[test]
fn inv15_binary_positive() {
    let value = ValueObject {
        id: ObjectId::from_bytes([5u8; 32]),
        asset: asset(),
        amount: Quantity::new(1000),
        owner: eid(2),
        domain: domain(),
        lock: None,
        state: ObjectState::Unspent,
        created_by: TxId::from_bytes([7u8; 32]),
        index: 0,
    };
    let bytes = uvo_format::to_canonical(&value);
    let back: ValueObject = uvo_format::from_canonical(&bytes).unwrap();
    assert_eq!(value, back);
}

#[test]
fn inv15_binary_negative() {
    // A single-byte mutation is either refused or decodes to something else.
    let value = ValueObject {
        id: ObjectId::from_bytes([5u8; 32]),
        asset: asset(),
        amount: Quantity::new(1000),
        owner: eid(2),
        domain: domain(),
        lock: None,
        state: ObjectState::Unspent,
        created_by: TxId::from_bytes([7u8; 32]),
        index: 0,
    };
    let bytes = uvo_format::to_canonical(&value);
    let mut mutated = bytes.clone();
    mutated[0] ^= 0x01; // corrupt the map header
    assert!(uvo_format::from_canonical::<ValueObject>(&mutated).is_err());
}

// INV-16 — expiry conditions are respected.
#[test]
fn inv16_expiry_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Delegate {
            mandate: mandate(50, Some(1000), None),
        },
        &[(2, 2)],
    )
    .unwrap();
    let at = 10;
    assert!(ctx
        .at(
            TxBody::Transfer {
                inputs: vec![o],
                outputs: vec![
                    Output {
                        to: eid(4),
                        amount: Quantity::new(40)
                    },
                    Output {
                        to: eid(2),
                        amount: Quantity::new(960)
                    }
                ],
                memo: None,
            },
            &[(3, 3)],
            at
        )
        .is_ok());
}

#[test]
fn inv16_expiry_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Delegate {
            mandate: mandate(50, Some(100), None),
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.at(
            TxBody::Transfer {
                inputs: vec![o],
                outputs: vec![
                    Output {
                        to: eid(4),
                        amount: Quantity::new(40)
                    },
                    Output {
                        to: eid(2),
                        amount: Quantity::new(960)
                    }
                ],
                memo: None,
            },
            &[(3, 3)],
            100
        )
        .err(),
        Some(RejectionCode::MandateDenied)
    );
}

// INV-17 — no privilege amplification via delegation.
#[test]
fn inv17_amplification_positive() {
    let mut ctx = Ctx::new();
    let parent = mandate(50, None, None);
    ctx.submit(
        TxBody::Delegate {
            mandate: parent.clone(),
        },
        &[(2, 2)],
    )
    .unwrap();
    let mut child = parent.clone();
    child.principal = eid(3);
    child.delegate = eid(4);
    child.limit = Some(Quantity::new(20));
    child.parent = Some(parent.id);
    child.nonce = 2;
    child.id = Mandate::derive_id(&child);
    assert!(
        ctx.submit(TxBody::Delegate { mandate: child }, &[(3, 3)])
            .is_ok(),
        "a sub-mandate within the parent's limits is allowed"
    );
}

#[test]
fn inv17_amplification_negative() {
    let mut ctx = Ctx::new();
    let parent = mandate(50, None, None);
    ctx.submit(
        TxBody::Delegate {
            mandate: parent.clone(),
        },
        &[(2, 2)],
    )
    .unwrap();
    let mut child = parent.clone();
    child.principal = eid(3);
    child.delegate = eid(4);
    child.limit = Some(Quantity::new(500));
    child.parent = Some(parent.id);
    child.nonce = 2;
    child.id = Mandate::derive_id(&child);
    assert_eq!(
        ctx.submit(TxBody::Delegate { mandate: child }, &[(3, 3)]),
        Err(RejectionCode::SubMandateAmplification)
    );
}

// INV-18 — identity continuity across authorized recovery.
#[test]
fn inv18_recovery_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    // Recover onto a brand-new device under the same root.
    ctx.submit(
        TxBody::BindIdentity {
            identity: eid(2),
            root: Hash32::from_bytes([2u8; 32]),
            devices: vec![did(20)],
            via_recovery: true,
        },
        &[(2, 20)],
    )
    .unwrap();
    assert_eq!(
        ctx.state.identities.get(&eid(2)).unwrap().devices,
        vec![did(20)]
    );
    // Ownership is preserved because the object never named a device.
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::new(1000));
    assert!(ctx.state.objects.contains_key(&o));
}

#[test]
fn inv18_recovery_negative() {
    let mut ctx = Ctx::new();
    ctx.issue(2, 1000);
    // An update that claims a different root must be refused.
    assert_eq!(
        ctx.submit(
            TxBody::BindIdentity {
                identity: eid(2),
                root: Hash32::from_bytes([99u8; 32]),
                devices: vec![did(20)],
                via_recovery: true,
            },
            &[(2, 20)],
        ),
        Err(RejectionCode::InvalidIdentityUpdate)
    );
}

// INV-19 — accounting obligations conserved (Assets = Liabilities + Equity).
#[test]
fn inv19_accounting_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let before: Vec<u128> = (1..=6)
        .map(|n| ctx.state.balance_of(eid(n), asset()).value())
        .collect();
    ctx.transfer(vec![o], vec![(3, 300), (2, 700)], (2, 2))
        .unwrap();
    let after: Vec<u128> = (1..=6)
        .map(|n| ctx.state.balance_of(eid(n), asset()).value())
        .collect();
    let delta: i128 = after
        .iter()
        .zip(before.iter())
        .map(|(a, b)| *a as i128 - *b as i128)
        .sum();
    assert_eq!(
        delta, 0,
        "a transfer moves value, it never creates or destroys it"
    );
}

#[test]
fn inv19_accounting_negative() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let before = ctx.state.total_supply(asset());
    // The only way to break the identity is a transaction that does not balance;
    // the engine refuses it, so supply is unchanged.
    assert_eq!(
        ctx.transfer(vec![o], vec![(3, 900)], (2, 2)),
        Err(RejectionCode::ConservationViolation)
    );
    assert_eq!(ctx.state.total_supply(asset()), before);
}

// INV-20 — cross-domain asset migration consistency.
#[test]
fn inv20_cross_domain_positive() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 100);
    assert_eq!(ctx.state.objects.get(&o).unwrap().domain, domain());
    assert!(ctx.transfer(vec![o], vec![(3, 100)], (2, 2)).is_ok());
}

#[test]
fn inv20_cross_domain_negative() {
    let mut ctx = Ctx::new();
    let foreign_domain = DomainId::from_bytes([7u8; 32]);
    let foreign = derive_object_id(
        asset(),
        Quantity::new(100),
        eid(2),
        TxId::from_bytes([3u8; 32]),
        0,
    );
    ctx.state.objects.insert(
        foreign,
        ValueObject {
            id: foreign,
            asset: asset(),
            amount: Quantity::new(100),
            owner: eid(2),
            domain: foreign_domain,
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([3u8; 32]),
            index: 0,
        },
    );
    assert_eq!(
        ctx.transfer(vec![foreign], vec![(3, 100)], (2, 2)),
        Err(RejectionCode::DomainMismatch)
    );
}

// ---------------------------------------------------------------------------
// Mutation-coverage tests.
//
// Each test below pins a behaviour that `cargo-mutants` proved was NOT pinned:
// before it existed, a mutant of `crates/uvo-execution/src/lib.rs` survived and
// the whole suite still passed (the survivor list is in
// `docs/mutation-testing.md`). The comment on each test names the mutant it
// kills, and every one was verified with
// `node scripts/check-mutants.mjs -F "<mutant>"` - a test that passes on the
// mutant would pin nothing, which is the entire point of this work.
// ---------------------------------------------------------------------------

/// Build a transaction without touching the world (so a test can call `apply`
/// and `validate` on the same bytes).
fn tx_at(body: TxBody, pairs: &[(u8, u8)], nonce: u64) -> Transaction {
    Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: nonce,
        nonce,
        body,
        signers: Ctx::signers(pairs),
    }
}

/// The signature report that says every declared signer is verified.
fn auth_for(pairs: &[(u8, u8)]) -> AuthReport {
    let mut auth = AuthReport::new();
    for signer in Ctx::signers(pairs) {
        auth.mark_verified(signer.identity, signer.device);
    }
    auth
}

/// Kills `replace <impl Display for RejectionCode>::fmt with Ok(Default::default())`
/// and the same for `Rejection`: the rendered text is a contract (CLI output and
/// log parsing), so it is asserted rather than left to chance.
#[test]
fn a_rejection_renders_as_code_and_detail() {
    assert_eq!(RejectionCode::DoubleSpend.to_string(), "DoubleSpend");
    assert_eq!(RejectionCode::NoAuthority.to_string(), "NoAuthority");
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    let tx = tx_at(
        TxBody::Transfer {
            inputs: vec![o],
            outputs: vec![Output {
                to: eid(3),
                amount: Quantity::new(1000),
            }],
            memo: None,
        },
        &[(2, 2)],
        600_001,
    );
    let rejection = apply(&ctx.state, &tx, &auth_for(&[(2, 2)])).unwrap_err();
    let text = rejection.to_string();
    assert!(
        text.starts_with("DoubleSpend: "),
        "log parsers depend on this: {text:?}"
    );
    assert!(
        text.len() > "DoubleSpend: ".len(),
        "the detail must not be empty: {text:?}"
    );
}

/// Kills `replace validate -> Result<(), Rejection> with Ok(())`: `validate`
/// must refuse exactly what `apply` refuses, or a caller that only validates
/// would accept a double spend.
#[test]
fn validate_rejects_exactly_what_apply_rejects() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    let tx = tx_at(
        TxBody::Transfer {
            inputs: vec![o],
            outputs: vec![Output {
                to: eid(3),
                amount: Quantity::new(1000),
            }],
            memo: None,
        },
        &[(2, 2)],
        500_001,
    );
    let auth = auth_for(&[(2, 2)]);
    assert_eq!(
        apply(&ctx.state, &tx, &auth).unwrap_err().code,
        RejectionCode::DoubleSpend
    );
    assert_eq!(
        validate(&ctx.state, &tx, &auth).unwrap_err().code,
        RejectionCode::DoubleSpend
    );
}

/// Kills `replace require_known -> Result<(), Rejection> with Ok(())`: an output
/// to an identity the domain does not know must be refused.
#[test]
fn an_output_to_an_unknown_identity_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    // Identity 9 exists in no state; only 1..=6 are registered in `Ctx::new`.
    assert_eq!(
        ctx.transfer(vec![o], vec![(9, 1000)], (2, 2)),
        Err(RejectionCode::UnknownIdentity)
    );
}

/// Kills `replace += with *= in apply`: the sequence number must advance on
/// every applied transaction, not stay at zero.
#[test]
fn the_sequence_number_advances_on_every_applied_transaction() {
    let mut ctx = Ctx::new();
    assert_eq!(ctx.state.seq, 0);
    let o = ctx.issue(2, 1000);
    assert_eq!(ctx.state.seq, 1);
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    assert_eq!(ctx.state.seq, 2);
}

/// Kills `replace match guard a != object.asset with true in apply_transfer`:
/// two inputs of the SAME asset class are a legitimate transfer. (The check is
/// about a mismatch, not about "more than one input".)
#[test]
fn two_inputs_of_the_same_asset_may_be_transferred_together() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = ctx.issue(2, 500);
    ctx.transfer(vec![a, b], vec![(3, 1500)], (2, 2)).unwrap();
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1500));
}

/// Kills `replace && with || in identity_authorised`: a signer is authorised by
/// being the identity AND holding a trusted device - never by a device alone.
/// Here a signer who is NOT identity 2 presents identity 2's device.
#[test]
fn a_device_alone_does_not_authorise_a_signer() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.transfer(vec![o], vec![(3, 1000)], (9, 2)),
        Err(RejectionCode::NoAuthority)
    );
}

/// Kills the three `replace && with || in apply_transfer` mutants on the mandate
/// `find`: a mandate authorises only movement out of its OWN principal's
/// objects. Identity 4 delegates to identity 3, then identity 3 signs a
/// transfer of identity 2's object.
#[test]
fn a_mandate_authorises_only_its_principals_objects() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let foreign = Mandate {
        id: MandateId::ZERO,
        principal: eid(4),
        delegate: eid(3),
        permissions: vec![Permission::Transfer],
        limit: Some(Quantity::new(500)),
        asset: Some(asset()),
        domain: domain(),
        recipients: Recipient::Any,
        valid_from: 0,
        expires_at: None,
        nonce: 7,
        delegatable: true,
        parent: None,
    }
    .with_id();
    ctx.submit(TxBody::Delegate { mandate: foreign }, &[(4, 4)])
        .unwrap();
    assert_eq!(
        ctx.transfer(vec![o], vec![(4, 1000)], (3, 3)),
        Err(RejectionCode::NoAuthority)
    );
}

/// Kills `replace match guard existing != object.owner with true` and
/// `replace != with == in apply_lock`: a lock over two objects of the SAME owner
/// is legitimate.
#[test]
fn a_lock_may_cover_two_objects_of_one_owner() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = ctx.issue(2, 500);
    ctx.submit(
        TxBody::Lock {
            objects: vec![a, b],
            reason: "escrow".to_owned(),
            expires_at: None,
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(ctx.state.locks.len(), 1);
    assert!(ctx.state.objects[&a].lock.is_some());
    assert!(ctx.state.objects[&b].lock.is_some());
}

/// Kills `replace match guard existing != object.owner with false`: a lock that
/// spans two different owners must be refused, because that would make one
/// holder's lock bind another identity's object.
#[test]
fn a_lock_may_not_cover_objects_of_different_owners() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let c = ctx.issue(3, 300);
    assert_eq!(
        ctx.submit(
            TxBody::Lock {
                objects: vec![a, c],
                reason: "mixed".to_owned(),
                expires_at: None
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::NoAuthority),
    );
    assert!(ctx.state.locks.is_empty());
}

/// Kills `replace apply_unlock -> Result<(), Rejection> with Ok(())`,
/// `delete ! in apply_unlock` and `replace == with != in apply_unlock`: the
/// holder can unlock, the lock is really removed, and the object moves again.
#[test]
fn unlock_by_the_holder_frees_the_object() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Lock {
            objects: vec![o],
            reason: "escrow".to_owned(),
            expires_at: None,
        },
        &[(2, 2)],
    )
    .unwrap();
    let lock_id = *ctx.state.locks.keys().next().unwrap();
    // A stranger may not unlock.
    assert_eq!(
        ctx.submit(TxBody::Unlock { lock: lock_id }, &[(5, 5)]),
        Err(RejectionCode::NotLockOwner),
    );
    // The holder may, and then the object is free again.
    ctx.submit(TxBody::Unlock { lock: lock_id }, &[(2, 2)])
        .unwrap();
    assert!(ctx.state.locks.is_empty());
    assert!(ctx.state.objects[&o].lock.is_none());
    assert!(ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).is_ok());
}

/// Kills `delete ! in apply_revoke_mandate` and
/// `replace apply_revoke_mandate -> Ok(())`: only the principal may revoke, the
/// revocation is recorded, and afterwards the delegate has no authority.
#[test]
fn revoking_a_mandate_stops_the_delegate() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Delegate {
            mandate: mandate(500, None, None),
        },
        &[(2, 2)],
    )
    .unwrap();
    let id = *ctx.state.mandates.keys().next().unwrap();
    // A non-principal may not revoke.
    assert_eq!(
        ctx.submit(
            TxBody::RevokeMandate {
                mandate: id,
                reason: None
            },
            &[(5, 5)]
        ),
        Err(RejectionCode::NoAuthority),
    );
    // The principal revokes, and the authority is gone.
    ctx.submit(
        TxBody::RevokeMandate {
            mandate: id,
            reason: Some("no longer needed".to_owned()),
        },
        &[(2, 2)],
    )
    .unwrap();
    assert!(ctx.state.revoked_mandates.contains(&id));
    assert_eq!(
        ctx.transfer(vec![o], vec![(4, 100), (2, 900)], (3, 3)),
        Err(RejectionCode::NoAuthority),
    );
}

/// Kills `delete ! in apply_bind_identity`, `replace == with != in
/// apply_bind_identity` and `replace && with || in apply_bind_identity` (the
/// founding branch): a founding bind is signed by one of the identity's OWN
/// devices, and a foreign identity cannot found someone else's identity by
/// declaring that identity's device.
#[test]
fn a_founding_bind_must_be_signed_by_its_own_device() {
    let mut ctx = Ctx::new();
    ctx.submit(
        TxBody::BindIdentity {
            identity: eid(7),
            root: Hash32::from_bytes([7u8; 32]),
            devices: vec![did(7)],
            via_recovery: false,
        },
        &[(7, 7)],
    )
    .unwrap();
    assert!(ctx.state.identities.contains_key(&eid(7)));
    // Identity 2 signs, declaring identity 8 and a device of identity 2.
    assert_eq!(
        ctx.submit(
            TxBody::BindIdentity {
                identity: eid(8),
                root: Hash32::from_bytes([8u8; 32]),
                devices: vec![did(2)],
                via_recovery: false,
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::InvalidIdentityUpdate),
    );
}

/// Kills the `replace && with || in apply_bind_identity` mutants on the two
/// update branches: an update is authorised by the identity's own trusted
/// device, not by a foreign signer that merely presents one of its devices.
#[test]
fn an_identity_update_needs_a_device_of_that_identity() {
    let mut ctx = Ctx::new();
    // Ordinary update: identity 3 signs with identity 2's (trusted) device.
    assert_eq!(
        ctx.submit(
            TxBody::BindIdentity {
                identity: eid(2),
                root: Hash32::from_bytes([2u8; 32]),
                devices: vec![did(2), did(21)],
                via_recovery: false,
            },
            &[(3, 2)],
        ),
        Err(RejectionCode::InvalidIdentityUpdate),
    );
    // Recovery update: the same shape, through the recovery branch.
    assert_eq!(
        ctx.submit(
            TxBody::BindIdentity {
                identity: eid(2),
                root: Hash32::from_bytes([2u8; 32]),
                devices: vec![did(2), did(22)],
                via_recovery: true,
            },
            &[(3, 2)],
        ),
        Err(RejectionCode::InvalidIdentityUpdate),
    );
}

/// Kills `replace + with * in apply_bind_identity`: an accepted update advances
/// the identity's epoch, which is the monotone counter the rest of the protocol
/// uses to order snapshots.
#[test]
fn an_accepted_identity_update_advances_the_epoch() {
    let mut ctx = Ctx::new();
    assert_eq!(ctx.state.identities[&eid(2)].epoch, 0);
    ctx.submit(
        TxBody::BindIdentity {
            identity: eid(2),
            root: Hash32::from_bytes([2u8; 32]),
            devices: vec![did(2), did(20)],
            via_recovery: false,
        },
        &[(2, 2)],
    )
    .unwrap();
    let snapshot = &ctx.state.identities[&eid(2)];
    assert_eq!(snapshot.epoch, 1);
    assert_eq!(snapshot.devices, vec![did(2), did(20)]);
}

/// Kills the three `replace delta -> i128 with <constant>` mutants and both
/// `replace - with +|/ in delta`, plus
/// `replace total_supply_all -> Quantity with Default::default()`: the audit
/// helpers must report the real movement and the real total.
#[test]
fn delta_and_total_supply_all_report_the_movement() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let before = ctx.state.clone();
    ctx.transfer(vec![o], vec![(3, 300), (2, 700)], (2, 2))
        .unwrap();
    let after = ctx.state.clone();
    assert_eq!(delta(&before, &after, eid(2), asset()), -300);
    assert_eq!(delta(&before, &after, eid(3), asset()), 300);
    assert_eq!(total_supply_all(&after), Quantity::new(1000));
}

// ---------------------------------------------------------------------------
// BURN (kind 7) and CONSUME (kind 8) -- the two instructions added in this
// wave. Each has a positive test (the transition is applied, supply falls) and
// a negative test (a broken rule is refused), named after the mutant it kills.
// ---------------------------------------------------------------------------

/// Positive: the asset class's issuer burns its objects, the supply falls, and
/// the burned objects are spent. Kills `replace apply_burn -> Result<(),
/// Rejection> with Ok(())` and any mutant that leaves an object unspent.
#[test]
fn burn_by_the_issuer_reduces_the_supply() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = ctx.issue(3, 400);
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(1400));
    ctx.submit(
        TxBody::Burn {
            objects: vec![a, b],
        },
        &[(1, 1)],
    )
    .unwrap();
    assert_eq!(ctx.state.objects[&a].state, ObjectState::Spent);
    assert_eq!(ctx.state.objects[&b].state, ObjectState::Spent);
    assert_eq!(ctx.state.total_supply(asset()), Quantity::ZERO);
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::ZERO);
}

/// Negative: only the issuer may burn. Kills `delete ! in apply_burn` and any
/// mutant of the issuer gate.
#[test]
fn a_burn_not_signed_by_the_issuer_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.submit(TxBody::Burn { objects: vec![o] }, &[(2, 2)]),
        Err(RejectionCode::UnauthorizedBurn),
    );
    // Atomicity: the object is untouched and the supply is unchanged.
    assert_eq!(ctx.state.objects[&o].state, ObjectState::Unspent);
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(1000));
}

/// Negative: a burn covers one asset class. Kills `replace != with ==` and the
/// match guards in `apply_burn`'s asset loop.
#[test]
fn a_burn_may_not_mix_asset_classes() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let other = AssetClass::new("OTHER", 0, Some(eid(1)), domain()).id;
    ctx.state
        .register_asset(AssetClass::new("OTHER", 0, Some(eid(1)), domain()));
    let b = derive_object_id(
        other,
        Quantity::new(7),
        eid(2),
        TxId::from_bytes([1u8; 32]),
        3,
    );
    ctx.state.objects.insert(
        b,
        ValueObject {
            id: b,
            asset: other,
            amount: Quantity::new(7),
            owner: eid(2),
            domain: domain(),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([1u8; 32]),
            index: 3,
        },
    );
    assert_eq!(
        ctx.submit(
            TxBody::Burn {
                objects: vec![a, b]
            },
            &[(1, 1)]
        ),
        Err(RejectionCode::AssetClassMismatch),
    );
}

/// Negative: an empty set is refused. Kills `if objects.is_empty()` -> false.
#[test]
fn a_burn_of_nothing_is_refused() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.submit(TxBody::Burn { objects: vec![] }, &[(1, 1)]),
        Err(RejectionCode::ObjectNotFound),
    );
}

/// Negative: an object that does not exist is refused.
#[test]
fn a_burn_of_an_unknown_object_is_refused() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.submit(
            TxBody::Burn {
                objects: vec![ObjectId::from_bytes([42u8; 32])]
            },
            &[(1, 1)]
        ),
        Err(RejectionCode::ObjectNotFound),
    );
}

/// Negative: an already-spent object is refused. Kills `replace != with ==` on
/// the unspent gate.
#[test]
fn a_burn_of_a_spent_object_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    assert_eq!(
        ctx.submit(TxBody::Burn { objects: vec![o] }, &[(1, 1)]),
        Err(RejectionCode::DoubleSpend),
    );
}

/// Negative: a locked object is refused.
#[test]
fn a_burn_of_a_locked_object_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Lock {
            objects: vec![o],
            reason: "escrow".to_owned(),
            expires_at: None,
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.submit(TxBody::Burn { objects: vec![o] }, &[(1, 1)]),
        Err(RejectionCode::ObjectLocked),
    );
}

/// Negative: an object of another domain is refused. Kills `replace != with ==`
/// on the domain gate.
#[test]
fn a_burn_of_a_foreign_domain_object_is_refused() {
    let mut ctx = Ctx::new();
    let foreign = ObjectId::from_bytes([77u8; 32]);
    ctx.state.objects.insert(
        foreign,
        ValueObject {
            id: foreign,
            asset: asset(),
            amount: Quantity::new(5),
            owner: eid(2),
            domain: DomainId::from_bytes([8u8; 32]),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([1u8; 32]),
            index: 0,
        },
    );
    assert_eq!(
        ctx.submit(
            TxBody::Burn {
                objects: vec![foreign]
            },
            &[(1, 1)]
        ),
        Err(RejectionCode::DomainMismatch),
    );
}

/// Negative: a class with no issuer can never be burned (its supply is fixed at
/// zero). Kills the `class.issuer.ok_or_else` arm of `apply_burn`.
#[test]
fn a_burn_on_a_class_without_an_issuer_is_refused() {
    let mut ctx = Ctx::new();
    let klass = AssetClass::new("NONE", 0, None, domain());
    let none = klass.id;
    ctx.state.register_asset(klass);
    let o = derive_object_id(
        none,
        Quantity::new(9),
        eid(2),
        TxId::from_bytes([1u8; 32]),
        1,
    );
    ctx.state.objects.insert(
        o,
        ValueObject {
            id: o,
            asset: none,
            amount: Quantity::new(9),
            owner: eid(2),
            domain: domain(),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([1u8; 32]),
            index: 1,
        },
    );
    assert_eq!(
        ctx.submit(TxBody::Burn { objects: vec![o] }, &[(1, 1)]),
        Err(RejectionCode::UnauthorizedBurn),
    );
}

/// Negative (fail-closed): an object whose `lock` names a lock absent from the
/// state is treated as locked. Kills `replace map_or(true, ...) with
/// map_or(false, ...)`.
#[test]
fn a_burn_of_an_object_with_a_dangling_lock_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.state.objects.get_mut(&o).unwrap().lock = Some(uvo_types::LockId::from_bytes([9u8; 32]));
    assert_eq!(
        ctx.submit(TxBody::Burn { objects: vec![o] }, &[(1, 1)]),
        Err(RejectionCode::ObjectLocked),
    );
}

/// Positive: the owner consumes its objects (exercising `Right::Consume`), the
/// supply falls, and the objects are spent. Kills `apply_consume -> Ok(())`.
#[test]
fn consume_by_the_owner_reduces_the_supply() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(TxBody::Consume { objects: vec![o] }, &[(2, 2)])
        .unwrap();
    assert_eq!(ctx.state.objects[&o].state, ObjectState::Spent);
    assert_eq!(ctx.state.total_supply(asset()), Quantity::ZERO);
}

/// Positive: a consume may span asset classes (unlike a burn), because the owner
/// extinguishes its own value whatever its class. Also kills the `with true`
/// mutant of `apply_consume`'s owner guard (two objects, one owner).
#[test]
fn a_consume_may_span_asset_classes() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let other = AssetClass::new("OTHER", 0, Some(eid(1)), domain()).id;
    ctx.state
        .register_asset(AssetClass::new("OTHER", 0, Some(eid(1)), domain()));
    let b = derive_object_id(
        other,
        Quantity::new(7),
        eid(2),
        TxId::from_bytes([1u8; 32]),
        3,
    );
    ctx.state.objects.insert(
        b,
        ValueObject {
            id: b,
            asset: other,
            amount: Quantity::new(7),
            owner: eid(2),
            domain: domain(),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([1u8; 32]),
            index: 3,
        },
    );
    ctx.submit(
        TxBody::Consume {
            objects: vec![a, b],
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(ctx.state.objects[&a].state, ObjectState::Spent);
    assert_eq!(ctx.state.objects[&b].state, ObjectState::Spent);
}

/// Negative: only the owner may consume. Kills `delete ! in apply_consume`.
/// The issuer may not consume either -- BURN is that authority, not this one.
#[test]
fn a_consume_by_a_non_owner_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.submit(TxBody::Consume { objects: vec![o] }, &[(3, 3)]),
        Err(RejectionCode::NoAuthority),
    );
    assert_eq!(
        ctx.submit(TxBody::Consume { objects: vec![o] }, &[(1, 1)]),
        Err(RejectionCode::NoAuthority),
    );
    assert_eq!(ctx.state.objects[&o].state, ObjectState::Unspent);
}

/// Negative: a consume covers objects of one owner. Kills the match guards in
/// `apply_consume`'s owner loop.
#[test]
fn a_consume_may_not_mix_owners() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = ctx.issue(3, 500);
    assert_eq!(
        ctx.submit(
            TxBody::Consume {
                objects: vec![a, b]
            },
            &[(2, 2)]
        ),
        Err(RejectionCode::NoAuthority),
    );
}

// ---------------------------------------------------------------------------
// REDEEM (kind 9) -- the claim-discharge instruction added in this wave. It is
// authorised jointly by the common owner (the `Redeem` right) AND the class's
// issuer; each has a positive test (the transition is applied, supply falls)
// and a negative test, named after the mutant it kills.
// ---------------------------------------------------------------------------

/// Positive: the owner surrenders the claim and the issuer honours it, so the
/// objects are spent and the supply falls. Kills `replace apply_redeem ->
/// Result<(), Rejection> with Ok(())` and the two-authority mutant (deleting the
/// issuer gate makes a single-signer redeem pass; deleting the owner gate does
/// the same for the issuer).
#[test]
fn redeem_by_the_owner_and_the_issuer_reduces_the_supply() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = ctx.issue(2, 400);
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(1400));
    ctx.submit(
        TxBody::Redeem {
            objects: vec![a, b],
        },
        &[(1, 1), (2, 2)],
    )
    .unwrap();
    assert_eq!(ctx.state.objects[&a].state, ObjectState::Spent);
    assert_eq!(ctx.state.objects[&b].state, ObjectState::Spent);
    assert_eq!(ctx.state.total_supply(asset()), Quantity::ZERO);
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::ZERO);
}

/// Negative: a redemption signed only by the issuer (the holder did not
/// surrender the claim) is refused. Kills `delete ! in apply_redeem`'s owner
/// gate.
#[test]
fn a_redeem_without_the_owner_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.submit(TxBody::Redeem { objects: vec![o] }, &[(1, 1)]),
        Err(RejectionCode::UnauthorizedRedemption),
    );
    assert_eq!(ctx.state.objects[&o].state, ObjectState::Unspent);
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(1000));
}

/// Negative: a redemption signed only by the owner (the issuer did not honour
/// the claim) is refused. Kills `delete ! in apply_redeem`'s issuer gate.
#[test]
fn a_redeem_without_the_issuer_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.submit(TxBody::Redeem { objects: vec![o] }, &[(2, 2)]),
        Err(RejectionCode::UnauthorizedRedemption),
    );
}

/// Negative: a class with no issuer can never be redeemed (a claim needs a
/// counterparty). Kills the `class.issuer.ok_or_else` arm of `apply_redeem`.
#[test]
fn a_redeem_on_a_class_without_an_issuer_is_refused() {
    let mut ctx = Ctx::new();
    let klass = AssetClass::new("NONE", 0, None, domain());
    let none = klass.id;
    ctx.state.register_asset(klass);
    let o = derive_object_id(
        none,
        Quantity::new(9),
        eid(2),
        TxId::from_bytes([1u8; 32]),
        1,
    );
    ctx.state.objects.insert(
        o,
        ValueObject {
            id: o,
            asset: none,
            amount: Quantity::new(9),
            owner: eid(2),
            domain: domain(),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([1u8; 32]),
            index: 1,
        },
    );
    assert_eq!(
        ctx.submit(TxBody::Redeem { objects: vec![o] }, &[(1, 1), (2, 2)]),
        Err(RejectionCode::UnauthorizedRedemption),
    );
}

/// Negative: a redemption covers one asset class. Kills `replace != with ==`
/// and the match guards in `apply_redeem`'s asset loop.
#[test]
fn a_redeem_may_not_mix_asset_classes() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let other = AssetClass::new("OTHER", 0, Some(eid(1)), domain()).id;
    ctx.state
        .register_asset(AssetClass::new("OTHER", 0, Some(eid(1)), domain()));
    let b = derive_object_id(
        other,
        Quantity::new(7),
        eid(2),
        TxId::from_bytes([1u8; 32]),
        3,
    );
    ctx.state.objects.insert(
        b,
        ValueObject {
            id: b,
            asset: other,
            amount: Quantity::new(7),
            owner: eid(2),
            domain: domain(),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([1u8; 32]),
            index: 3,
        },
    );
    assert_eq!(
        ctx.submit(
            TxBody::Redeem {
                objects: vec![a, b]
            },
            &[(1, 1), (2, 2)]
        ),
        Err(RejectionCode::AssetClassMismatch),
    );
}

/// Negative: a redemption covers objects of one owner. Kills the match guards
/// in `apply_redeem`'s owner loop.
#[test]
fn a_redeem_may_not_mix_owners() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = ctx.issue(3, 400);
    assert_eq!(
        ctx.submit(
            TxBody::Redeem {
                objects: vec![a, b]
            },
            &[(1, 1), (2, 2), (3, 3)]
        ),
        Err(RejectionCode::UnauthorizedRedemption),
    );
}

/// Negative: an empty set is refused. Kills `if objects.is_empty()` -> false.
#[test]
fn a_redeem_of_nothing_is_refused() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.submit(TxBody::Redeem { objects: vec![] }, &[(1, 1), (2, 2)]),
        Err(RejectionCode::ObjectNotFound),
    );
}

/// Negative: an already-spent object is refused.
#[test]
fn a_redeem_of_a_spent_object_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    assert_eq!(
        ctx.submit(TxBody::Redeem { objects: vec![o] }, &[(1, 1), (2, 2)]),
        Err(RejectionCode::DoubleSpend),
    );
}

/// Negative: a locked object is refused.
#[test]
fn a_redeem_of_a_locked_object_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Lock {
            objects: vec![o],
            reason: "escrow".to_owned(),
            expires_at: None,
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.submit(TxBody::Redeem { objects: vec![o] }, &[(1, 1), (2, 2)]),
        Err(RejectionCode::ObjectLocked),
    );
}

/// Negative: an object of another domain is refused. Kills `replace != with ==`
/// on the domain gate reached through the redeem path.
#[test]
fn a_redeem_of_a_foreign_domain_object_is_refused() {
    let mut ctx = Ctx::new();
    let foreign = ObjectId::from_bytes([77u8; 32]);
    ctx.state.objects.insert(
        foreign,
        ValueObject {
            id: foreign,
            asset: asset(),
            amount: Quantity::new(5),
            owner: eid(2),
            domain: DomainId::from_bytes([8u8; 32]),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([1u8; 32]),
            index: 0,
        },
    );
    assert_eq!(
        ctx.submit(
            TxBody::Redeem {
                objects: vec![foreign]
            },
            &[(1, 1), (2, 2)]
        ),
        Err(RejectionCode::DomainMismatch),
    );
}

// ---------------------------------------------------------------------------
// EXCHANGE (kind 10) -- the atomic two-sided swap added in this wave. Each leg
// conserves per asset class (INV-01, INV-14); every input of BOTH legs must be
// authorised (INV-03) -- the joint rule that distinguishes it from a TRANSFER.
// ---------------------------------------------------------------------------

fn other_class() -> AssetClassId {
    AssetClass::new("OTHER", 0, Some(eid(1)), domain()).id
}

fn leg(inputs: Vec<ObjectId>, outputs: Vec<(u8, u128)>) -> Leg {
    Leg {
        inputs,
        outputs: outputs
            .into_iter()
            .map(|(to, amount)| Output {
                to: eid(to),
                amount: Quantity::new(amount),
            })
            .collect(),
    }
}

/// Register OTHER (issuer eid(1)) and issue `amount` of it to `to`.
fn issue_other(ctx: &mut Ctx, to: u8, amount: u128) -> ObjectId {
    let class = other_class();
    ctx.state
        .register_asset(AssetClass::new("OTHER", 0, Some(eid(1)), domain()));
    let id = ctx
        .submit(
            TxBody::Issue {
                asset: class,
                to: eid(to),
                amount: Quantity::new(amount),
            },
            &[(1, 1)],
        )
        .expect("issuer may issue");
    derive_object_id(class, Quantity::new(amount), eid(to), id, 0)
}

/// Positive: alice gives TEST, bob gives OTHER, atomically and all-or-nothing.
/// Kills `replace apply_exchange -> Result<(), Rejection> with Ok(())` and any
/// mutant that leaves an input unspent or skips creating an output.
#[test]
fn an_exchange_swaps_two_classes_atomically() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    ctx.submit(
        TxBody::Exchange {
            leg_a: leg(vec![a], vec![(3, 1000)]),
            leg_b: leg(vec![b], vec![(2, 500)]),
        },
        &[(2, 2), (3, 3)],
    )
    .unwrap();
    assert_eq!(ctx.state.objects[&a].state, ObjectState::Spent);
    assert_eq!(ctx.state.objects[&b].state, ObjectState::Spent);
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::ZERO);
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1000));
    assert_eq!(
        ctx.state.balance_of(eid(2), other_class()),
        Quantity::new(500)
    );
    assert_eq!(ctx.state.balance_of(eid(3), other_class()), Quantity::ZERO);
}

/// Negative: an exchange needs two non-empty legs. Kills the `is_empty` guard.
#[test]
fn an_exchange_with_an_empty_leg_is_refused() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let _b = issue_other(&mut ctx, 3, 500);
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(3, 1000)]),
                leg_b: Leg {
                    inputs: vec![],
                    outputs: vec![]
                },
            },
            &[(2, 2), (3, 3)],
        ),
        Err(RejectionCode::EmptyTransfer),
    );
}

/// Negative: a leg must conserve (INV-01). Kills `total_in != total_out`.
#[test]
fn an_exchange_leg_must_conserve() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(3, 900)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(2, 2), (3, 3)],
        ),
        Err(RejectionCode::ConservationViolation),
    );
}

/// Negative: one leg may not mix asset classes (INV-14). Kills the class guard
/// in `resolve_leg`.
#[test]
fn an_exchange_leg_may_not_mix_classes() {
    let mut ctx = Ctx::new();
    let t = ctx.issue(2, 1000);
    let o = issue_other(&mut ctx, 2, 400);
    let b = issue_other(&mut ctx, 3, 500);
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![t, o], vec![(2, 1400)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(2, 2), (3, 3)],
        ),
        Err(RejectionCode::AssetClassMismatch),
    );
}

/// Negative: both parties must authorise (joint rule). With only alice signing,
/// bob's leg is unauthorised. Kills the per-input authority check in
/// `authorise_leg`.
#[test]
fn an_exchange_needs_both_parties() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(3, 1000)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::NoAuthority),
    );
}

/// Negative: a locked input is refused. Kills the lock gate in `resolve_leg`.
#[test]
fn an_exchange_locked_input_is_refused() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    ctx.submit(
        TxBody::Lock {
            objects: vec![a],
            reason: "escrow".to_owned(),
            expires_at: None,
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(3, 1000)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(2, 2), (3, 3)],
        ),
        Err(RejectionCode::ObjectLocked),
    );
}

/// Negative: an output to an unknown identity is refused. Kills `require_known`.
#[test]
fn an_exchange_output_to_an_unknown_identity_is_refused() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(99, 1000)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(2, 2), (3, 3)],
        ),
        Err(RejectionCode::UnknownIdentity),
    );
}

/// Negative: a zero output is refused. Kills the `is_zero` gate.
#[test]
fn an_exchange_zero_output_is_refused() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(3, 0)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(2, 2), (3, 3)],
        ),
        Err(RejectionCode::ZeroAmount),
    );
}

/// Negative: a spent input is refused (INV-02). Kills the unspent gate.
#[test]
fn an_exchange_spent_input_is_refused() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    // Spend `a` (transfer it to bob), leaving the tombstone.
    ctx.transfer(vec![a], vec![(3, 1000)], (2, 2)).unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(3, 1000)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(2, 2), (3, 3)],
        ),
        Err(RejectionCode::DoubleSpend),
    );
}

/// Positive: one leg may merge several inputs of ONE class (a merge inside a
/// leg). Kills `replace match guard class != object.asset with true in
/// resolve_leg`, which would refuse any leg that carries more than one input.
#[test]
fn an_exchange_leg_may_merge_two_inputs_of_one_class() {
    let mut ctx = Ctx::new();
    let a1 = ctx.issue(2, 400);
    let a2 = ctx.issue(2, 600);
    let b = issue_other(&mut ctx, 3, 500);
    ctx.submit(
        TxBody::Exchange {
            leg_a: leg(vec![a1, a2], vec![(3, 1000)]),
            leg_b: leg(vec![b], vec![(2, 500)]),
        },
        &[(2, 2), (3, 3)],
    )
    .unwrap();
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1000));
    assert_eq!(
        ctx.state.balance_of(eid(2), other_class()),
        Quantity::new(500)
    );
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(1000));
    assert_eq!(ctx.state.total_supply(other_class()), Quantity::new(500));
}

/// Positive: an exchange may be authorised by a `Transfer` mandate. alice does
/// not sign; her delegate bob signs, holding a mandate from her, and the value
/// that leaves alice is charged against the mandate. Kills
/// `replace == with != in authorise_leg` (the mandate's principal clause) and
/// `delete ! in authorise_leg` (the delegate-device check).
#[test]
fn an_exchange_may_be_authorised_by_a_transfer_mandate() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    ctx.submit(
        TxBody::Delegate {
            mandate: mandate(5000, None, None),
        },
        &[(2, 2)],
    )
    .unwrap();
    let mandate_id = *ctx.state.mandates.keys().next().unwrap();
    ctx.submit(
        TxBody::Exchange {
            leg_a: leg(vec![a], vec![(3, 1000)]),
            leg_b: leg(vec![b], vec![(2, 500)]),
        },
        &[(3, 3)],
    )
    .unwrap();
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1000));
    assert_eq!(
        ctx.state.balance_of(eid(2), other_class()),
        Quantity::new(500)
    );
    // The 1000 leaving alice is charged against her mandate's limit.
    assert_eq!(
        ctx.state
            .mandate_spent
            .get(&mandate_id)
            .copied()
            .unwrap_or(Quantity::ZERO),
        Quantity::new(1000)
    );
}

/// Negative: a mandate whose principal is someone else does not authorise the
/// owner's objects. Kills `replace && with || in authorise_leg` (the principal
/// clause): identity 4 delegates to bob, and bob tries to spend alice's object.
#[test]
fn an_exchange_ignores_a_mandate_from_another_principal() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    let foreign = Mandate {
        id: MandateId::ZERO,
        principal: eid(4),
        delegate: eid(3),
        permissions: vec![Permission::Transfer],
        limit: Some(Quantity::new(5000)),
        asset: Some(asset()),
        domain: domain(),
        recipients: Recipient::Any,
        valid_from: 0,
        expires_at: None,
        nonce: 11,
        delegatable: true,
        parent: None,
    }
    .with_id();
    ctx.submit(TxBody::Delegate { mandate: foreign }, &[(4, 4)])
        .unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(3, 1000)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(3, 3)],
        ),
        Err(RejectionCode::NoAuthority),
    );
}

/// Negative: a revoked mandate authorises nothing. Kills `replace && with || in
/// authorise_leg` and `delete ! in authorise_leg` on the revocation clause.
#[test]
fn an_exchange_ignores_a_revoked_mandate() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    ctx.submit(
        TxBody::Delegate {
            mandate: mandate(5000, None, None),
        },
        &[(2, 2)],
    )
    .unwrap();
    let id = *ctx.state.mandates.keys().next().unwrap();
    ctx.submit(
        TxBody::RevokeMandate {
            mandate: id,
            reason: None,
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(3, 1000)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(3, 3)],
        ),
        Err(RejectionCode::NoAuthority),
    );
}

/// Negative: a mandate that does not carry `Transfer` cannot move value out of
/// the principal's objects. Kills `replace && with || in authorise_leg` on the
/// permission clause.
#[test]
fn an_exchange_ignores_a_mandate_without_transfer_permission() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    let lock_only = Mandate {
        id: MandateId::ZERO,
        principal: eid(2),
        delegate: eid(3),
        permissions: vec![Permission::Lock],
        limit: Some(Quantity::new(5000)),
        asset: Some(asset()),
        domain: domain(),
        recipients: Recipient::Any,
        valid_from: 0,
        expires_at: None,
        nonce: 13,
        delegatable: true,
        parent: None,
    }
    .with_id();
    ctx.submit(TxBody::Delegate { mandate: lock_only }, &[(2, 2)])
        .unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(3, 1000)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(3, 3)],
        ),
        Err(RejectionCode::NoAuthority),
    );
}

/// Negative: an output that leaves the owner is charged against the mandate's
/// limit. Kills `replace != with == in authorise_leg`, which would charge only
/// outputs that return to the owner (so nothing here, and the limit 400 would
/// be ignored for the 1000 that leaves alice).
#[test]
fn an_exchange_charges_the_mandate_for_value_leaving_the_owner() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 1000);
    let b = issue_other(&mut ctx, 3, 500);
    ctx.submit(
        TxBody::Delegate {
            mandate: mandate(400, None, None),
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Exchange {
                leg_a: leg(vec![a], vec![(3, 1000)]),
                leg_b: leg(vec![b], vec![(2, 500)]),
            },
            &[(3, 3)],
        ),
        Err(RejectionCode::MandateDenied),
    );
}

/// Positive: two equal outputs in one leg are distinct objects, because the
/// output index advances across the leg and across both legs. Kills
/// `replace += with *= in apply_exchange` and `replace += with -= in
/// apply_exchange` (the index): a frozen index would collide the two equal
/// outputs into one object, and a decrement would underflow.
#[test]
fn an_exchange_numbers_equal_outputs_apart() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 100);
    let b = issue_other(&mut ctx, 3, 100);
    ctx.submit(
        TxBody::Exchange {
            leg_a: leg(vec![a], vec![(3, 50), (3, 50)]),
            leg_b: leg(vec![b], vec![(2, 50), (2, 50)]),
        },
        &[(2, 2), (3, 3)],
    )
    .unwrap();
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(100));
    assert_eq!(
        ctx.state.balance_of(eid(2), other_class()),
        Quantity::new(100)
    );
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(100));
    assert_eq!(ctx.state.total_supply(other_class()), Quantity::new(100));
}

/// Positive: with ONE first-leg output the second leg starts at index 1, so its
/// two outputs are numbered 1 and 2 -- and a decrement of the index would
/// underflow. Kills `replace += with -= in apply_exchange` (the second-leg
/// index), which the two-equal-outputs case above cannot reach.
#[test]
fn an_exchange_numbers_the_second_leg_after_the_first() {
    let mut ctx = Ctx::new();
    let a = ctx.issue(2, 100);
    let b = issue_other(&mut ctx, 3, 100);
    ctx.submit(
        TxBody::Exchange {
            leg_a: leg(vec![a], vec![(3, 100)]),
            leg_b: leg(vec![b], vec![(2, 50), (2, 50)]),
        },
        &[(2, 2), (3, 3)],
    )
    .unwrap();
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(100));
    assert_eq!(
        ctx.state.balance_of(eid(2), other_class()),
        Quantity::new(100)
    );
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(100));
    assert_eq!(ctx.state.total_supply(other_class()), Quantity::new(100));
}

// ---------------------------------------------------------------------------
// LEASE (INV-13) -- the owner grants a time-bounded right of use over ONE
// object to a lessee. The engine records it as a lock whose holder is the
// LESSEE, so the object is encumbered for the term and the lessee -- not the
// owner -- is the one who may release it. Supply is unchanged.
// ---------------------------------------------------------------------------

/// Positive: the owner leases one object; the object is encumbered (a transfer
/// is refused), supply is unchanged, the OWNER may not release it, and the
/// LESSEE may -- after which the object moves again. Kills
/// `replace apply_lease -> Result<(), Rejection> with Ok(())`, the lock
/// insertion and the object's `lock` assignment.
#[test]
fn a_lease_encumbers_the_object_and_the_lessee_releases_it() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Lease {
            object: o,
            lessee: eid(3),
            expires_at: 10_000,
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(1000));
    assert!(ctx.state.objects[&o].lock.is_some());
    assert_eq!(
        ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)),
        Err(RejectionCode::ObjectLocked)
    );
    let lease_id = ctx.state.objects[&o].lock.unwrap();
    // Only the holder may unlock, and the holder is the LESSEE.
    assert_eq!(
        ctx.submit(TxBody::Unlock { lock: lease_id }, &[(2, 2)]),
        Err(RejectionCode::NotLockOwner)
    );
    ctx.submit(TxBody::Unlock { lock: lease_id }, &[(3, 3)])
        .unwrap();
    assert!(ctx.state.objects[&o].lock.is_none());
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1000));
}

/// Negative: an object that does not exist cannot be leased.
#[test]
fn a_lease_of_an_unknown_object_is_refused() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.submit(
            TxBody::Lease {
                object: ObjectId::from_bytes([9u8; 32]),
                lessee: eid(3),
                expires_at: 100,
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::ObjectNotFound)
    );
}

/// Negative: a spent object cannot be leased (INV-02).
#[test]
fn a_lease_of_a_spent_object_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Lease {
                object: o,
                lessee: eid(3),
                expires_at: 100,
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::DoubleSpend)
    );
}

/// Negative: an object already encumbered by an active lock cannot be leased
/// (INV-13).
#[test]
fn a_lease_of_a_locked_object_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Lock {
            objects: vec![o],
            reason: "escrow".to_owned(),
            expires_at: None,
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Lease {
                object: o,
                lessee: eid(3),
                expires_at: 100,
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::ObjectLocked)
    );
}

/// Positive: a lock whose term has passed no longer encumbers the object, so it
/// may be leased. Kills a `lock.is_active` predicate that ignores the expiry.
#[test]
fn a_lease_may_follow_an_expired_lock() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Lock {
            objects: vec![o],
            reason: "escrow".to_owned(),
            expires_at: Some(50),
        },
        &[(2, 2)],
    )
    .unwrap();
    ctx.at(
        TxBody::Lease {
            object: o,
            lessee: eid(3),
            expires_at: 200,
        },
        &[(2, 2)],
        100,
    )
    .unwrap();
    assert!(ctx.state.objects[&o].lock.is_some());
}

/// Negative: only the owner may lease (INV-03, INV-13).
#[test]
fn a_lease_by_a_non_owner_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.submit(
            TxBody::Lease {
                object: o,
                lessee: eid(3),
                expires_at: 100,
            },
            &[(3, 3)],
        ),
        Err(RejectionCode::NoAuthority)
    );
}

/// Negative: the lessee must be a known identity.
#[test]
fn a_lease_to_an_unknown_lessee_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.submit(
            TxBody::Lease {
                object: o,
                lessee: eid(99),
                expires_at: 100,
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::UnknownIdentity)
    );
}

/// Negative: a lease must name a counterparty other than the owner.
#[test]
fn a_lease_to_its_own_owner_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.submit(
            TxBody::Lease {
                object: o,
                lessee: eid(2),
                expires_at: 100,
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::LeaseToOwner)
    );
}

/// Negative: a lease is time-bounded; a term that is not strictly in the future
/// is refused. Kills the `expires_at <= tx.timestamp` guard.
#[test]
fn a_lease_whose_term_is_not_in_the_future_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let now = ctx.nonce + 1;
    assert_eq!(
        ctx.at(
            TxBody::Lease {
                object: o,
                lessee: eid(3),
                expires_at: now,
            },
            &[(2, 2)],
            now,
        ),
        Err(RejectionCode::LeaseExpired)
    );
}

/// Positive: once the term passes the encumbrance lapses and the object moves
/// again, without anyone unlocking it.
#[test]
fn a_lease_lapses_when_its_term_passes() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Lease {
            object: o,
            lessee: eid(3),
            expires_at: 10_050,
        },
        &[(2, 2)],
    )
    .unwrap();
    ctx.at(
        TxBody::Transfer {
            inputs: vec![o],
            outputs: vec![Output {
                to: eid(3),
                amount: Quantity::new(1000),
            }],
            memo: None,
        },
        &[(2, 2)],
        10_100,
    )
    .unwrap();
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1000));
}

// ---------------------------------------------------------------------------
// PLEDGE (INV-13) -- the owner encumbers ONE object as collateral in favour of
// a pledgee. It shares LEASE's machinery (a lock whose holder is a
// counterparty) but has NO term: a pledge does not lapse with time, and the
// pledgee -- not the owner -- releases it.
// ---------------------------------------------------------------------------

/// Positive: a pledge encumbers the object; the owner cannot move it and cannot
/// release it, the PLEDGEE can, and then the object moves again. Kills
/// `replace apply_pledge -> Result<(), Rejection> with Ok(())`, the lock
/// insertion and the object's `lock` assignment.
#[test]
fn a_pledge_encumbers_the_object_and_the_pledgee_releases_it() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Pledge {
            object: o,
            pledgee: eid(3),
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(1000));
    assert!(ctx.state.objects[&o].lock.is_some());
    assert_eq!(
        ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)),
        Err(RejectionCode::ObjectLocked)
    );
    let pledge_id = ctx.state.objects[&o].lock.unwrap();
    assert_eq!(
        ctx.submit(TxBody::Unlock { lock: pledge_id }, &[(2, 2)]),
        Err(RejectionCode::NotLockOwner)
    );
    ctx.submit(TxBody::Unlock { lock: pledge_id }, &[(3, 3)])
        .unwrap();
    assert!(ctx.state.objects[&o].lock.is_none());
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1000));
}

/// Positive: a pledge has no term, so it does NOT lapse with time -- unlike a
/// lease, which does. This is the rule that keeps the two instructions distinct.
#[test]
fn a_pledge_does_not_lapse_with_time() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Pledge {
            object: o,
            pledgee: eid(3),
        },
        &[(2, 2)],
    )
    .unwrap();
    // A very long time later the object is still encumbered.
    assert_eq!(
        ctx.at(
            TxBody::Transfer {
                inputs: vec![o],
                outputs: vec![Output {
                    to: eid(3),
                    amount: Quantity::new(1000),
                }],
                memo: None,
            },
            &[(2, 2)],
            9_999_999,
        ),
        Err(RejectionCode::ObjectLocked)
    );
}

/// Negative: an object that does not exist cannot be pledged.
#[test]
fn a_pledge_of_an_unknown_object_is_refused() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.submit(
            TxBody::Pledge {
                object: ObjectId::from_bytes([9u8; 32]),
                pledgee: eid(3),
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::ObjectNotFound)
    );
}

/// Negative: a spent object cannot be pledged (INV-02).
#[test]
fn a_pledge_of_a_spent_object_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.transfer(vec![o], vec![(3, 1000)], (2, 2)).unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Pledge {
                object: o,
                pledgee: eid(3),
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::DoubleSpend)
    );
}

/// Negative: an object already encumbered by an active lock cannot be pledged
/// (INV-13).
#[test]
fn a_pledge_of_a_locked_object_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Lock {
            objects: vec![o],
            reason: "escrow".to_owned(),
            expires_at: None,
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Pledge {
                object: o,
                pledgee: eid(3),
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::ObjectLocked)
    );
}

/// Negative: only the owner may pledge (INV-03, INV-13).
#[test]
fn a_pledge_by_a_non_owner_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.submit(
            TxBody::Pledge {
                object: o,
                pledgee: eid(3),
            },
            &[(3, 3)],
        ),
        Err(RejectionCode::NoAuthority)
    );
}

/// Negative: the pledgee must be a known identity.
#[test]
fn a_pledge_to_an_unknown_pledgee_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.submit(
            TxBody::Pledge {
                object: o,
                pledgee: eid(99),
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::UnknownIdentity)
    );
}

/// Negative: a pledge must name a counterparty other than the owner.
#[test]
fn a_pledge_to_its_own_owner_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.submit(
            TxBody::Pledge {
                object: o,
                pledgee: eid(2),
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::PledgeToOwner)
    );
}

// ---------------------------------------------------------------------------
// LEND (INV-13) -- the instruction that moves POSSESSION and records the debt.
// LEASE and PLEDGE encumber an object and keep it in its owner's hands; a LEND
// hands the object over, so the borrower owns it for the term and MAY SPEND IT,
// while the engine keeps the obligation (lender, borrower, due) keyed by the
// object lent. The loan is discharged by the object coming home to its lender.
// Each test below names the mutant it kills.
// ---------------------------------------------------------------------------

/// Positive: the owner lends one object; the BORROWER becomes its owner, may
/// spend it (which is what makes this not a lease), the debt is recorded, and
/// the supply is unchanged. Kills `replace apply_lend -> Result<(), Rejection>
/// with Ok(())`, the `object.owner = borrower` assignment and the
/// `next.loans.insert`.
#[test]
fn a_lend_moves_possession_and_the_borrower_may_spend() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.at(
        TxBody::Lend {
            object: o,
            borrower: eid(3),
            due: 10_000,
        },
        &[(2, 2)],
        500,
    )
    .unwrap();
    // Possession moved: the object is not locked, it belongs to the borrower,
    // and the debt is recorded against the object lent.
    assert_eq!(ctx.state.objects[&o].owner, eid(3));
    assert!(ctx.state.objects[&o].lock.is_none());
    assert_eq!(ctx.state.loans[&o].lender, eid(2));
    assert_eq!(ctx.state.loans[&o].borrower, eid(3));
    assert_eq!(ctx.state.loans[&o].due, 10_000);
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::ZERO);
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1000));
    assert_eq!(ctx.state.total_supply(asset()), Quantity::new(1000));
    // The borrower spends what it holds -- a lessee could not do this.
    ctx.at(
        TxBody::Transfer {
            inputs: vec![o],
            outputs: vec![Output {
                to: eid(4),
                amount: Quantity::new(1000),
            }],
            memo: None,
        },
        &[(3, 3)],
        501,
    )
    .unwrap();
    assert_eq!(ctx.state.balance_of(eid(4), asset()), Quantity::new(1000));
}

/// Negative: an object already under an outstanding loan cannot be lent again
/// (INV-13). Kills the `state.loans.contains_key(&object_id)` guard and a
/// registry keyed by anything but the object lent.
#[test]
fn a_second_loan_of_the_same_object_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.at(
        TxBody::Lend {
            object: o,
            borrower: eid(3),
            due: 10_000,
        },
        &[(2, 2)],
        500,
    )
    .unwrap();
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: o,
                borrower: eid(4),
                due: 10_000
            },
            &[(3, 3)],
            501,
        ),
        Err(RejectionCode::ObjectOnLoan)
    );
}

/// Negative: the lender may not lend to itself. Kills the `borrower == lender`
/// gate (and a mutant that drops it).
#[test]
fn a_loan_to_its_own_owner_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: o,
                borrower: eid(2),
                due: 10_000
            },
            &[(2, 2)],
            500,
        ),
        Err(RejectionCode::LendToOwner)
    );
}

/// Negative: a borrower the domain does not know is refused. Kills
/// `replace require_known -> Result<(), Rejection> with Ok(())` on the lend
/// path.
#[test]
fn a_loan_to_an_unknown_borrower_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: o,
                borrower: eid(99),
                due: 10_000
            },
            &[(2, 2)],
            500,
        ),
        Err(RejectionCode::UnknownIdentity)
    );
}

/// Negative: only the object's owner may lend it. Kills the
/// `identity_authorised(state, lender, &tx.signers)` gate.
#[test]
fn only_the_owner_may_lend_its_object() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: o,
                borrower: eid(4),
                due: 10_000
            },
            &[(3, 3)],
            500,
        ),
        Err(RejectionCode::NoAuthority)
    );
}

/// Negative: the due date must be in the future, and the boundary is
/// INCLUSIVE -- a loan due exactly now is already late. Kills `due <=
/// tx.timestamp` -> `due < tx.timestamp` and the removal of the gate.
#[test]
fn a_loan_due_now_or_in_the_past_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: o,
                borrower: eid(3),
                due: 500
            },
            &[(2, 2)],
            500
        ),
        Err(RejectionCode::LoanDue)
    );
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: o,
                borrower: eid(3),
                due: 1
            },
            &[(2, 2)],
            500
        ),
        Err(RejectionCode::LoanDue)
    );
    // One unit of slack is enough: the same loan one second earlier is accepted.
    ctx.at(
        TxBody::Lend {
            object: o,
            borrower: eid(3),
            due: 501,
        },
        &[(2, 2)],
        500,
    )
    .unwrap();
}

/// Negative: a borrower whose loan has run past its due date may not take on
/// another. The boundary is inclusive, matching `Loan::is_defaulted`. Kills the
/// default scan and `now >= due` -> `now > due`.
#[test]
fn a_borrower_in_default_may_not_borrow_again() {
    let mut ctx = Ctx::new();
    let first = ctx.issue(2, 1000);
    let second = ctx.issue(2, 500);
    let third = ctx.issue(2, 250);
    // Bob borrows `first`, due at 800, and does NOT return it.
    ctx.at(
        TxBody::Lend {
            object: first,
            borrower: eid(3),
            due: 800,
        },
        &[(2, 2)],
        500,
    )
    .unwrap();
    // One tick before the term end he may still borrow.
    ctx.at(
        TxBody::Lend {
            object: second,
            borrower: eid(3),
            due: 10_000,
        },
        &[(2, 2)],
        799,
    )
    .unwrap();
    // At the due date itself the term has arrived, so Bob is already in
    // default: the boundary is inclusive, matching `Loan::is_defaulted`.
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: third,
                borrower: eid(3),
                due: 10_000
            },
            &[(2, 2)],
            800
        ),
        Err(RejectionCode::BorrowerInDefault)
    );
    // A different borrower is unaffected: the refusal is about the identity,
    // not about the object.
    ctx.at(
        TxBody::Lend {
            object: third,
            borrower: eid(4),
            due: 10_000,
        },
        &[(2, 2)],
        800,
    )
    .unwrap();
    // Returning the late object clears the default ...
    let returned = ctx
        .at(
            TxBody::Transfer {
                inputs: vec![first],
                outputs: vec![Output {
                    to: eid(2),
                    amount: Quantity::new(1000),
                }],
                memo: None,
            },
            &[(3, 3)],
            801,
        )
        .unwrap();
    assert!(
        !ctx.state.loans.contains_key(&first),
        "the returned loan is discharged"
    );
    let _ = derive_object_id(asset(), Quantity::new(1000), eid(2), returned, 0);
    // ... and then Bob may borrow again.
    let fourth = ctx.issue(2, 125);
    ctx.at(
        TxBody::Lend {
            object: fourth,
            borrower: eid(3),
            due: 10_000,
        },
        &[(2, 2)],
        802,
    )
    .unwrap();
}

/// Positive: a transfer that brings the lent object home to its lender
/// discharges the loan, after which the object may be lent again. Kills the
/// removal of `discharge_repaid_loans` from `apply_transfer` and a match that
/// keys the wrong field.
#[test]
fn returning_the_object_to_its_lender_discharges_the_loan() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.at(
        TxBody::Lend {
            object: o,
            borrower: eid(3),
            due: 10_000,
        },
        &[(2, 2)],
        500,
    )
    .unwrap();
    assert!(ctx.state.loans.contains_key(&o));
    let back = ctx
        .at(
            TxBody::Transfer {
                inputs: vec![o],
                outputs: vec![Output {
                    to: eid(2),
                    amount: Quantity::new(1000),
                }],
                memo: None,
            },
            &[(3, 3)],
            501,
        )
        .unwrap();
    assert!(!ctx.state.loans.contains_key(&o), "the loan is discharged");
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::new(1000));
    // The returned object is a fresh one, and it may be lent again.
    let returned = derive_object_id(asset(), Quantity::new(1000), eid(2), back, 0);
    ctx.at(
        TxBody::Lend {
            object: returned,
            borrower: eid(3),
            due: 10_000,
        },
        &[(2, 2)],
        502,
    )
    .unwrap();
    assert!(ctx.state.loans.contains_key(&returned));
}

/// Negative: spending the lent object to a THIRD PARTY is allowed and
/// discharges nothing -- the debt survives the object, which is what a loan
/// means. Kills `output.to == loan.lender` -> `!=`.
#[test]
fn spending_a_lent_object_to_a_third_party_does_not_discharge_it() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.at(
        TxBody::Lend {
            object: o,
            borrower: eid(3),
            due: 10_000,
        },
        &[(2, 2)],
        500,
    )
    .unwrap();
    ctx.at(
        TxBody::Transfer {
            inputs: vec![o],
            outputs: vec![Output {
                to: eid(4),
                amount: Quantity::new(1000),
            }],
            memo: None,
        },
        &[(3, 3)],
        501,
    )
    .unwrap();
    assert!(
        ctx.state.loans.contains_key(&o),
        "the borrower still owes the object after spending it"
    );
}

/// Negative: a repayment must return the WHOLE lent amount. A transfer that
/// sends part to the lender and part elsewhere does not discharge the loan.
/// Kills `output.amount == lent.amount` -> `!=` and the removal of the amount
/// comparison.
#[test]
fn a_partial_repayment_does_not_discharge_the_loan() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.at(
        TxBody::Lend {
            object: o,
            borrower: eid(3),
            due: 10_000,
        },
        &[(2, 2)],
        500,
    )
    .unwrap();
    ctx.at(
        TxBody::Transfer {
            inputs: vec![o],
            outputs: vec![
                Output {
                    to: eid(2),
                    amount: Quantity::new(600),
                },
                Output {
                    to: eid(4),
                    amount: Quantity::new(400),
                },
            ],
            memo: None,
        },
        &[(3, 3)],
        501,
    )
    .unwrap();
    assert!(
        ctx.state.loans.contains_key(&o),
        "600 of 1000 is not the object coming home"
    );
}

/// Negative: a loan of an object that does not exist, or that is spent, or that
/// is encumbered, is refused -- the same prelude LEASE and PLEDGE share. Kills
/// the unspent, lock and existence gates of `apply_lend`.
#[test]
fn a_loan_of_a_missing_spent_or_encumbered_object_is_refused() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: ObjectId::from_bytes([9u8; 32]),
                borrower: eid(3),
                due: 10_000
            },
            &[(2, 2)],
            500,
        ),
        Err(RejectionCode::ObjectNotFound)
    );
    let spent = ctx.issue(2, 1000);
    ctx.at(
        TxBody::Transfer {
            inputs: vec![spent],
            outputs: vec![Output {
                to: eid(3),
                amount: Quantity::new(1000),
            }],
            memo: None,
        },
        &[(2, 2)],
        501,
    )
    .unwrap();
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: spent,
                borrower: eid(4),
                due: 10_000
            },
            &[(2, 2)],
            502
        ),
        Err(RejectionCode::DoubleSpend)
    );
    let encumbered = ctx.issue(2, 700);
    ctx.at(
        TxBody::Lock {
            objects: vec![encumbered],
            reason: "escrow".to_owned(),
            expires_at: None,
        },
        &[(2, 2)],
        503,
    )
    .unwrap();
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: encumbered,
                borrower: eid(4),
                due: 10_000
            },
            &[(2, 2)],
            504,
        ),
        Err(RejectionCode::ObjectLocked)
    );
}

/// Negative: an object of another domain cannot be lent (INV-10). Kills the
/// domain gate of `apply_lend`.
#[test]
fn a_loan_of_a_foreign_domain_object_is_refused() {
    let mut ctx = Ctx::new();
    let foreign = ObjectId::from_bytes([77u8; 32]);
    ctx.state.objects.insert(
        foreign,
        ValueObject {
            id: foreign,
            asset: asset(),
            amount: Quantity::new(5),
            owner: eid(2),
            domain: DomainId::from_bytes([8u8; 32]),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([1u8; 32]),
            index: 0,
        },
    );
    assert_eq!(
        ctx.at(
            TxBody::Lend {
                object: foreign,
                borrower: eid(3),
                due: 10_000
            },
            &[(2, 2)],
            500
        ),
        Err(RejectionCode::DomainMismatch)
    );
}

/// The loans registry is part of the state commitment: it round-trips through
/// the canonical encoding, and it changes the commitment. Kills the `State`
/// codec mutants that drop the field (the decode would report a missing field)
/// or forget it in `encode`.
#[test]
fn the_loans_registry_round_trips_and_changes_the_commitment() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let before = ctx.state.commitment();
    ctx.at(
        TxBody::Lend {
            object: o,
            borrower: eid(3),
            due: 10_000,
        },
        &[(2, 2)],
        500,
    )
    .unwrap();
    assert_ne!(
        before,
        ctx.state.commitment(),
        "the debt is part of the state"
    );
    let bytes = ctx.state.to_bytes();
    let back = State::from_bytes(&bytes).expect("the state decodes");
    assert_eq!(back, ctx.state);
    assert_eq!(back.loans[&o].due, 10_000);
}

// ---------------------------------------------------------------------------
// ATTEST (INV-03) -- recording a signed statement one identity publishes about
// another. It is the first instruction whose subject is an IDENTITY rather than
// an object, and the first that records a statement instead of moving or
// encumbering value: it creates nothing, spends nothing and leaves ownership,
// balances and supply untouched. The digest is opaque to the engine. Each test
// below names the mutant it kills.
// ---------------------------------------------------------------------------

fn digest(byte: u8) -> Hash32 {
    Hash32::from_bytes([byte; 32])
}

/// Positive: the attester's signed statement is recorded under the derived id,
/// and NOTHING else moves. Kills `replace apply_attest -> Result<(), Rejection>
/// with Ok(())`, the `next.attestations.insert` and a derive that ignores a field
/// (the id is asserted against `Attestation::derive_id`).
#[test]
fn an_attestation_is_recorded_and_moves_nothing() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let before_supply = ctx.state.total_supply(asset());
    let before_balance = ctx.state.balance_of(eid(2), asset());
    let before_applied = ctx.state.applied.len();
    ctx.submit(
        TxBody::Attest {
            attester: eid(2),
            subject: eid(3),
            digest: digest(0x11),
        },
        &[(2, 2)],
    )
    .unwrap();
    let id = Attestation::derive_id(eid(2), eid(3), digest(0x11));
    assert_eq!(ctx.state.attestations.len(), 1);
    let recorded = ctx.state.attestations[&id];
    assert_eq!(recorded.attester, eid(2));
    assert_eq!(recorded.subject, eid(3));
    assert_eq!(recorded.digest, digest(0x11));
    // A statement is not value: nothing moved.
    assert_eq!(ctx.state.total_supply(asset()), before_supply);
    assert_eq!(ctx.state.balance_of(eid(2), asset()), before_balance);
    assert_eq!(ctx.state.objects[&o].state, ObjectState::Unspent);
    // It IS a transaction: it entered the applied set.
    assert_eq!(ctx.state.applied.len(), before_applied + 1);
}

/// Negative: the same triple may be recorded only once. Kills a guard that
/// checks the wrong key (or `contains_key` inverted), which would let the
/// registry hold the same statement twice.
#[test]
fn an_identical_attestation_may_not_be_recorded_twice() {
    let mut ctx = Ctx::new();
    ctx.submit(
        TxBody::Attest {
            attester: eid(2),
            subject: eid(3),
            digest: digest(0x22),
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_eq!(
        ctx.submit(
            TxBody::Attest {
                attester: eid(2),
                subject: eid(3),
                digest: digest(0x22),
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::AttestationExists)
    );
    assert_eq!(ctx.state.attestations.len(), 1);
}

/// Positive: a different digest is a different statement, so both are recorded.
/// Kills a derive that drops the digest from the id.
#[test]
fn a_different_digest_is_a_different_statement() {
    let mut ctx = Ctx::new();
    for byte in [0x31u8, 0x32, 0x33] {
        ctx.submit(
            TxBody::Attest {
                attester: eid(2),
                subject: eid(3),
                digest: digest(byte),
            },
            &[(2, 2)],
        )
        .unwrap();
    }
    assert_eq!(ctx.state.attestations.len(), 3);
}

/// Positive: an identity may attest about ITSELF -- an identity document is the
/// obvious use, and nothing in the rule forbids it. Kills a guard that requires
/// the subject to differ from the attester.
#[test]
fn an_identity_may_attest_about_itself() {
    let mut ctx = Ctx::new();
    ctx.submit(
        TxBody::Attest {
            attester: eid(4),
            subject: eid(4),
            digest: digest(0x44),
        },
        &[(4, 4)],
    )
    .unwrap();
    assert_eq!(ctx.state.attestations.len(), 1);
}

/// Negative: the attester must be an identity the domain knows. Kills
/// `replace require_known -> Result<(), Rejection> with Ok(())` on the attester.
#[test]
fn an_attestation_by_an_unknown_attester_is_refused() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.submit(
            TxBody::Attest {
                attester: eid(99),
                subject: eid(3),
                digest: digest(0x55),
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::UnknownIdentity)
    );
    assert!(ctx.state.attestations.is_empty());
}

/// Negative: the subject must be known too, because a statement about nobody
/// cannot be checked against anything. Kills the same mutant on the subject.
#[test]
fn an_attestation_about_an_unknown_subject_is_refused() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.submit(
            TxBody::Attest {
                attester: eid(2),
                subject: eid(99),
                digest: digest(0x66),
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::UnknownIdentity)
    );
    assert!(ctx.state.attestations.is_empty());
}

/// Negative: only the attester may attest. Identity 4 signs a statement that
/// names identity 2 as the attester. Kills `delete ! in apply_attest` (the
/// `identity_authorised` gate) -- without it, anyone could publish anything in
/// anyone's name.
#[test]
fn only_the_attester_may_attest() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.submit(
            TxBody::Attest {
                attester: eid(2),
                subject: eid(3),
                digest: digest(0x77),
            },
            &[(4, 4)],
        ),
        Err(RejectionCode::NoAuthority)
    );
    assert!(ctx.state.attestations.is_empty());
}

/// The attestations registry is part of the state commitment: it round-trips
/// through the canonical encoding and changes the commitment. Kills the `State`
/// codec mutants that drop the twelfth field.
#[test]
fn the_attestations_registry_is_part_of_the_state() {
    let mut ctx = Ctx::new();
    let before = ctx.state.commitment();
    ctx.submit(
        TxBody::Attest {
            attester: eid(2),
            subject: eid(3),
            digest: digest(0x88),
        },
        &[(2, 2)],
    )
    .unwrap();
    assert_ne!(before, ctx.state.commitment(), "a statement is state");
    let bytes = ctx.state.to_bytes();
    let back = State::from_bytes(&bytes).expect("the state decodes");
    assert_eq!(back, ctx.state);
    assert_eq!(back.attestations.len(), 1);
}

// ---------------------------------------------------------------------------
// PROVE (INV-03) -- presenting a recorded attestation. It is the only
// instruction whose effect is ENTIRELY the transaction itself: it writes no
// registry, moves no value and returns no next state. Two gates -- the
// attestation must be recorded, and the presenter must be its attester -- and
// then nothing. Each test below names the mutant it kills.
// ---------------------------------------------------------------------------

/// Positive: the attester presents a recorded attestation, and NOTHING changes
/// -- not the registry, not a balance, not the commitment (beyond the applied
/// set and the sequence number, which every accepted transaction touches).
/// Kills a mutant that makes `apply_prove` write something.
#[test]
fn a_proof_presents_a_recorded_attestation_and_writes_nothing() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    ctx.submit(
        TxBody::Attest {
            attester: eid(2),
            subject: eid(3),
            digest: digest(0x11),
        },
        &[(2, 2)],
    )
    .unwrap();
    let id = Attestation::derive_id(eid(2), eid(3), digest(0x11));
    let registry_before = ctx.state.attestations.clone();
    let supply_before = ctx.state.total_supply(asset());
    let seq_before = ctx.state.seq;
    ctx.submit(TxBody::Prove { attestation: id }, &[(2, 2)])
        .unwrap();
    assert_eq!(
        ctx.state.attestations, registry_before,
        "the registry is untouched"
    );
    assert_eq!(ctx.state.attestations.len(), 1, "no second record");
    assert_eq!(ctx.state.total_supply(asset()), supply_before);
    assert_eq!(ctx.state.objects[&o].state, ObjectState::Unspent);
    assert_eq!(
        ctx.state.seq,
        seq_before + 1,
        "the presentation is a transaction"
    );
}

/// Positive: proving is REPEATABLE -- the same attestation may be presented as
/// often as its attester likes, because a proof records nothing. This is what
/// distinguishes PROVE from ATTEST, whose second identical act is
/// `AttestationExists`. Kills a mutant that guards the proof with an
/// already-proved check.
#[test]
fn a_proof_may_be_presented_again() {
    let mut ctx = Ctx::new();
    ctx.submit(
        TxBody::Attest {
            attester: eid(2),
            subject: eid(3),
            digest: digest(0x22),
        },
        &[(2, 2)],
    )
    .unwrap();
    let id = Attestation::derive_id(eid(2), eid(3), digest(0x22));
    for _ in 0..3 {
        ctx.submit(TxBody::Prove { attestation: id }, &[(2, 2)])
            .unwrap();
    }
    assert_eq!(ctx.state.attestations.len(), 1);
}

/// Negative: an attestation the state does not hold cannot be proved -- showing
/// something nobody recorded proves nothing. Kills the `attestations.get(...)`
/// lookup and its `ok_or_else` arm (a mutant that returns `Ok(())` for a missing
/// record would accept a proof of anything).
#[test]
fn a_proof_of_an_unrecorded_attestation_is_refused() {
    let mut ctx = Ctx::new();
    assert_eq!(
        ctx.submit(
            TxBody::Prove {
                attestation: Attestation::derive_id(eid(2), eid(3), digest(0x33)),
            },
            &[(2, 2)],
        ),
        Err(RejectionCode::AttestationNotFound)
    );
}

/// Negative: only the attestation's own attester may present it. Identity 4
/// signs a proof of identity 2's attestation. Kills `delete ! in apply_prove` --
/// without that gate anyone could present anyone's statement as their own.
#[test]
fn only_the_attester_may_prove() {
    let mut ctx = Ctx::new();
    ctx.submit(
        TxBody::Attest {
            attester: eid(2),
            subject: eid(3),
            digest: digest(0x44),
        },
        &[(2, 2)],
    )
    .unwrap();
    let id = Attestation::derive_id(eid(2), eid(3), digest(0x44));
    assert_eq!(
        ctx.submit(TxBody::Prove { attestation: id }, &[(4, 4)]),
        Err(RejectionCode::NoAuthority)
    );
    // The attester may, whoever the subject was.
    ctx.submit(TxBody::Prove { attestation: id }, &[(2, 2)])
        .unwrap();
}

/// Negative: the attester is read from the RECORD, not from the body. A proof
/// signed by an identity that is not the record's attester is refused even when
/// that identity is the statement's SUBJECT. Kills a mutant that authorises
/// against `record.subject` instead of `record.attester`.
#[test]
fn the_subject_of_an_attestation_may_not_prove_it() {
    let mut ctx = Ctx::new();
    ctx.submit(
        TxBody::Attest {
            attester: eid(2),
            subject: eid(3),
            digest: digest(0x55),
        },
        &[(2, 2)],
    )
    .unwrap();
    let id = Attestation::derive_id(eid(2), eid(3), digest(0x55));
    assert_eq!(
        ctx.submit(TxBody::Prove { attestation: id }, &[(3, 3)]),
        Err(RejectionCode::NoAuthority)
    );
}

// ---------------------------------------------------------------------------
// The engine walks the FULL delegation chain (INV-17 across a chain of any
// length). A `Transfer` presented with a sub-mandate is accepted only when the
// whole chain is valid and roots at the object's owner; it is refused when any
// hop amplifies, carries a foreign principal, or is revoked -- not merely one
// against the exercised mandate's direct parent.
// ---------------------------------------------------------------------------

/// A `Transfer` mandate over **any** asset class with an explicit
/// principal/delegate, limit, `delegatable` flag, `parent` link and nonce.
fn chain_mandate(
    principal: u8,
    delegate: u8,
    limit: u128,
    delegatable: bool,
    parent: Option<MandateId>,
    nonce: u64,
) -> Mandate {
    Mandate {
        id: MandateId::ZERO,
        principal: eid(principal),
        delegate: eid(delegate),
        permissions: vec![Permission::Transfer],
        limit: Some(Quantity::new(limit)),
        asset: None,
        domain: domain(),
        recipients: Recipient::Any,
        valid_from: 0,
        expires_at: None,
        nonce,
        delegatable,
        parent,
    }
    .with_id()
}

/// Insert a mandate straight into the state, as an externally supplied or
/// independently produced state could carry one. The on-chain `Delegate` path
/// refuses an amplifying hop, so a chain that MUST be refused can only be built
/// this way.
fn insert_mandate(ctx: &mut Ctx, mandate: &Mandate) {
    ctx.state.mandates.insert(mandate.id, mandate.clone());
    ctx.state
        .mandate_spent
        .entry(mandate.id)
        .or_insert(Quantity::ZERO);
}

/// Positive: a two-hop chain the delegate holds authorises a transfer of the
/// root principal's object, and the spend is drawn down on BOTH hops.
#[test]
fn a_valid_multi_hop_delegation_chain_authorises_a_transfer() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    // Alice (2) delegates to mid (3); mid (3) delegates a narrower scope to
    // leaf (4); the leaf delegate moves Alice's object.
    let m1 = chain_mandate(2, 3, 1000, true, None, 1);
    ctx.submit(
        TxBody::Delegate {
            mandate: m1.clone(),
        },
        &[(2, 2)],
    )
    .unwrap();
    let m2 = chain_mandate(3, 4, 500, false, Some(m1.id), 2);
    ctx.submit(
        TxBody::Delegate {
            mandate: m2.clone(),
        },
        &[(3, 3)],
    )
    .unwrap();
    ctx.transfer(vec![o], vec![(5, 400), (2, 600)], (4, 4))
        .unwrap();
    assert_eq!(ctx.state.balance_of(eid(5), asset()), Quantity::new(400));
    assert_eq!(
        ctx.state
            .mandate_spent
            .get(&m2.id)
            .copied()
            .unwrap_or(Quantity::ZERO),
        Quantity::new(400)
    );
    assert_eq!(
        ctx.state
            .mandate_spent
            .get(&m1.id)
            .copied()
            .unwrap_or(Quantity::ZERO),
        Quantity::new(400)
    );
}

/// Negative: an amplification on the DIRECT link (the exercised mandate grants
/// more than its parent) is refused.
#[test]
fn a_chain_that_amplifies_at_the_first_hop_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let m1 = chain_mandate(2, 3, 100, true, None, 1);
    let m2 = chain_mandate(3, 4, 1000, false, Some(m1.id), 2); // 1000 > 100
    insert_mandate(&mut ctx, &m1);
    insert_mandate(&mut ctx, &m2);
    assert_eq!(
        ctx.transfer(vec![o], vec![(5, 50), (2, 950)], (4, 4)),
        Err(RejectionCode::SubMandateAmplification),
    );
}

/// Negative: an amplification on a DEEPER link (the middle mandate grants more
/// than the root, while the exercised mandate is within the middle one) is
/// refused -- the check runs at EVERY hop, not only the direct parent.
#[test]
fn a_chain_that_amplifies_at_a_deeper_hop_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let m1 = chain_mandate(2, 3, 100, true, None, 1);
    let m2 = chain_mandate(3, 4, 1000, true, Some(m1.id), 2); // amplifies m1
    let m3 = chain_mandate(4, 5, 500, false, Some(m2.id), 3); // within m2
    insert_mandate(&mut ctx, &m1);
    insert_mandate(&mut ctx, &m2);
    insert_mandate(&mut ctx, &m3);
    assert_eq!(
        ctx.transfer(vec![o], vec![(5, 50), (2, 950)], (5, 5)),
        Err(RejectionCode::SubMandateAmplification),
    );
}

/// Negative: a revoked INTERMEDIATE mandate breaks the chain even though the
/// exercised mandate is itself live.
#[test]
fn a_chain_with_a_revoked_intermediate_mandate_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let m1 = chain_mandate(2, 3, 1000, true, None, 1);
    let m2 = chain_mandate(3, 4, 500, false, Some(m1.id), 2);
    insert_mandate(&mut ctx, &m1);
    insert_mandate(&mut ctx, &m2);
    ctx.state.revoked_mandates.insert(m1.id);
    assert_eq!(
        ctx.transfer(vec![o], vec![(5, 400), (2, 600)], (4, 4)),
        Err(RejectionCode::MandateRevoked),
    );
}

/// Negative: a hop whose principal is not its parent's delegate is refused.
#[test]
fn a_chain_with_a_foreign_principal_at_a_hop_is_refused() {
    let mut ctx = Ctx::new();
    let o = ctx.issue(2, 1000);
    let m1 = chain_mandate(2, 3, 1000, true, None, 1);
    let mut m2 = chain_mandate(3, 4, 500, false, Some(m1.id), 2);
    m2.principal = eid(6); // not the parent mandate's delegate (3)
    m2 = m2.with_id();
    insert_mandate(&mut ctx, &m1);
    insert_mandate(&mut ctx, &m2);
    assert_eq!(
        ctx.transfer(vec![o], vec![(5, 400), (2, 600)], (4, 4)),
        Err(RejectionCode::NoAuthority),
    );
}

/// Positive: the same full-chain rule authorises an EXCHANGE leg -- the shared
/// mandate path that `authorise_leg` uses.
#[test]
fn a_valid_multi_hop_chain_authorises_an_exchange_leg() {
    let mut ctx = Ctx::new();
    // Alice holds BOTH classes, and ONLY the leaf delegate (4) signs: neither
    // the owner (2) nor the intermediate delegate (3) can authorise the legs
    // without walking the chain, so the test isolates the two-hop path.
    let a = ctx.issue(2, 400);
    let b = issue_other(&mut ctx, 2, 300);
    let m1 = chain_mandate(2, 3, 1000, true, None, 1);
    ctx.submit(
        TxBody::Delegate {
            mandate: m1.clone(),
        },
        &[(2, 2)],
    )
    .unwrap();
    let m2 = chain_mandate(3, 4, 800, false, Some(m1.id), 2);
    ctx.submit(
        TxBody::Delegate {
            mandate: m2.clone(),
        },
        &[(3, 3)],
    )
    .unwrap();
    ctx.submit(
        TxBody::Exchange {
            leg_a: leg(vec![a], vec![(3, 400)]),
            leg_b: leg(vec![b], vec![(3, 300)]),
        },
        &[(4, 4)],
    )
    .unwrap();
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(400));
    assert_eq!(
        ctx.state.balance_of(eid(3), other_class()),
        Quantity::new(300)
    );
}
