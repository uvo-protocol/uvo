//! Mutation-coverage tests for transactions.
//!
//! `cargo mutants` showed that the `Instruction`, `Output` and `TxBody` codecs
//! and the transaction identifier's field coverage could be weakened without a
//! test failing. Each test names the mutant it kills.

use uvo_authority::{Mandate, Permission, Recipient};
use uvo_crypto::{Signature, SUITE_HYBRID_ED25519_ML_DSA_65};
use uvo_format::{from_canonical, to_canonical};
use uvo_transaction::{
    Instruction, Leg, Output, SignedTransaction, Transaction, TxBody, TxSignature,
};
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, LockId, MandateId, ObjectId,
    Quantity, TxId, UvoError,
};

fn eid(n: u8) -> EntityId {
    EntityId::from_bytes([n; 32])
}
fn domain() -> DomainId {
    DomainId::from_bytes([9u8; 32])
}
fn asset(n: u8) -> AssetClassId {
    AssetClassId::from_bytes([n; 32])
}

fn mandate() -> Mandate {
    Mandate {
        id: MandateId::ZERO,
        principal: eid(1),
        delegate: eid(2),
        permissions: vec![Permission::Transfer],
        limit: None,
        asset: None,
        domain: domain(),
        recipients: Recipient::Any,
        valid_from: 0,
        expires_at: None,
        nonce: 1,
        delegatable: false,
        parent: None,
    }
    .with_id()
}

fn base_tx() -> Transaction {
    Transaction {
        domain: domain(),
        chain: ChainId::from_bytes([1u8; 32]),
        timestamp: 7,
        nonce: 1,
        body: TxBody::Issue {
            asset: asset(2),
            to: eid(3),
            amount: Quantity::new(1000),
        },
        signers: vec![],
    }
}

/// Kills the `Instruction` codec mutants: each instruction encodes to its own
/// discriminant and decodes back.
#[test]
fn every_instruction_round_trips() {
    let cases = [
        (Instruction::Issue, 0u8),
        (Instruction::Transfer, 1),
        (Instruction::Delegate, 2),
        (Instruction::RevokeMandate, 3),
        (Instruction::BindIdentity, 4),
        (Instruction::Lock, 5),
        (Instruction::Unlock, 6),
        (Instruction::Burn, 7),
        (Instruction::Consume, 8),
        (Instruction::Redeem, 9),
        (Instruction::Exchange, 10),
        (Instruction::Lease, 11),
        (Instruction::Pledge, 12),
        (Instruction::Lend, 13),
        (Instruction::Attest, 14),
        (Instruction::Prove, 15),
    ];
    for (instruction, discriminant) in cases {
        let bytes = to_canonical(&instruction);
        assert_eq!(bytes, vec![discriminant]);
        assert_eq!(from_canonical::<Instruction>(&bytes).unwrap(), instruction);
    }
    assert_eq!(
        from_canonical::<Instruction>(&[16]),
        Err(UvoError::Malformed("unknown Instruction"))
    );
}

/// Kills the `Output` codec mutants.
#[test]
fn an_output_round_trips() {
    let output = Output {
        to: eid(3),
        amount: Quantity::new(42),
    };
    let bytes = to_canonical(&output);
    let back: Output = from_canonical(&bytes).unwrap();
    assert_eq!(back, output);
    assert_eq!(back.amount, Quantity::new(42));
}

/// Kills a `TxBody` codec mutant that drops a field or a variant: all sixteen
/// bodies round-trip.
#[test]
fn every_tx_body_variant_round_trips() {
    let bodies = vec![
        TxBody::Issue {
            asset: asset(2),
            to: eid(3),
            amount: Quantity::new(5),
        },
        TxBody::Transfer {
            inputs: vec![ObjectId::from_bytes([1u8; 32])],
            outputs: vec![Output {
                to: eid(4),
                amount: Quantity::new(5),
            }],
            memo: Some("memo".to_owned()),
        },
        TxBody::Delegate { mandate: mandate() },
        TxBody::RevokeMandate {
            mandate: MandateId::from_bytes([6u8; 32]),
            reason: Some("why".to_owned()),
        },
        TxBody::BindIdentity {
            identity: eid(1),
            root: Hash32::from_bytes([2u8; 32]),
            devices: vec![DeviceId::from_bytes([3u8; 32])],
            via_recovery: true,
        },
        TxBody::Lock {
            objects: vec![ObjectId::from_bytes([4u8; 32])],
            reason: "escrow".to_owned(),
            expires_at: Some(999),
        },
        TxBody::Unlock {
            lock: LockId::from_bytes([5u8; 32]),
        },
        TxBody::Burn {
            objects: vec![
                ObjectId::from_bytes([7u8; 32]),
                ObjectId::from_bytes([8u8; 32]),
            ],
        },
        TxBody::Consume {
            objects: vec![ObjectId::from_bytes([9u8; 32])],
        },
        TxBody::Redeem {
            objects: vec![ObjectId::from_bytes([10u8; 32])],
        },
        TxBody::Exchange {
            leg_a: Leg {
                inputs: vec![ObjectId::from_bytes([11u8; 32])],
                outputs: vec![Output {
                    to: eid(5),
                    amount: Quantity::new(5),
                }],
            },
            leg_b: Leg {
                inputs: vec![ObjectId::from_bytes([12u8; 32])],
                outputs: vec![Output {
                    to: eid(6),
                    amount: Quantity::new(5),
                }],
            },
        },
        TxBody::Lease {
            object: ObjectId::from_bytes([13u8; 32]),
            lessee: eid(7),
            expires_at: 4242,
        },
        TxBody::Pledge {
            object: ObjectId::from_bytes([14u8; 32]),
            pledgee: eid(8),
        },
        TxBody::Lend {
            object: ObjectId::from_bytes([15u8; 32]),
            borrower: eid(9),
            due: 9001,
        },
        TxBody::Attest {
            attester: eid(10),
            subject: eid(11),
            digest: Hash32::from_bytes([16u8; 32]),
        },
        TxBody::Prove {
            attestation: Hash32::from_bytes([17u8; 32]),
        },
    ];
    for body in bodies {
        let bytes = to_canonical(&body);
        let back: TxBody = from_canonical(&bytes).expect("decodes");
        assert_eq!(back, body);
        assert_eq!(back.instruction(), body.instruction());
    }
}

/// Kills a `Transaction::id` mutant that drops a field from the hashed bytes:
/// changing any of domain, chain, timestamp, nonce, body or signers changes the
/// identifier. This is the replay binding to `(domain, chain, entrypoint)`.
#[test]
fn the_transaction_id_binds_every_field() {
    let base = base_tx();
    let mut changed = base.clone();
    changed.domain = DomainId::from_bytes([8u8; 32]);
    assert_ne!(base.id(), changed.id(), "domain");
    let mut changed = base.clone();
    changed.chain = ChainId::from_bytes([2u8; 32]);
    assert_ne!(base.id(), changed.id(), "chain");
    let mut changed = base.clone();
    changed.timestamp = 8;
    assert_ne!(base.id(), changed.id(), "timestamp");
    let mut changed = base.clone();
    changed.nonce = 2;
    assert_ne!(base.id(), changed.id(), "nonce");
    let mut changed = base.clone();
    changed.body = TxBody::Issue {
        asset: asset(2),
        to: eid(3),
        amount: Quantity::new(1001),
    };
    assert_ne!(base.id(), changed.id(), "body");
    let mut changed = base.clone();
    changed.signers = vec![uvo_transaction::SignerRef {
        identity: eid(1),
        device: DeviceId::from_bytes([1u8; 32]),
    }];
    assert_ne!(base.id(), changed.id(), "signers");
    // Deterministic.
    assert_eq!(base.id(), base.clone().id());
    // A known anchor: the id is the SHA-256 of the canonical body.
    assert_eq!(
        base.id(),
        TxId::from_hash(uvo_crypto::sha256(&to_canonical(&base)))
    );
}

/// Kills a `Transaction` codec mutant that drops a field.
#[test]
fn a_transaction_round_trips() {
    let mut tx = base_tx();
    tx.signers = vec![uvo_transaction::SignerRef {
        identity: eid(1),
        device: DeviceId::from_bytes([1u8; 32]),
    }];
    let back = from_canonical::<Transaction>(&to_canonical(&tx)).unwrap();
    assert_eq!(back, tx);
    assert_eq!(back.signers, tx.signers);
}

/// Kills the `TxSignature` and `SignedTransaction` codec mutants.
#[test]
fn a_signed_transaction_round_trips() {
    let signature = TxSignature {
        identity: eid(1),
        device: DeviceId::from_bytes([2u8; 32]),
        signature: Signature {
            algorithm: SUITE_HYBRID_ED25519_ML_DSA_65,
            bytes: vec![9, 9, 9],
        },
    };
    let signed = SignedTransaction {
        tx: base_tx(),
        signatures: vec![signature.clone()],
    };
    let back: SignedTransaction = from_canonical(&to_canonical(&signed)).unwrap();
    assert_eq!(back, signed);
    assert_eq!(
        back.signatures[0].signature.algorithm,
        SUITE_HYBRID_ED25519_ML_DSA_65
    );
}
