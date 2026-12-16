//! The `TimeSource` seam where it meets the engine: the stamp is the only
//! "now", and it lives inside the transaction's own bytes.
//!
//! `uvo-execution::apply` is a pure `(State, Transaction, AuthReport)`
//! function — it "reads no clock, performs no I/O" (`crates/uvo-execution/src/lib.rs`,
//! crate docs) — and the only time it ever sees is `tx.timestamp`, already
//! hashed into `tx.id()` (UVO-0005b §1.1 and §3). No test here can make it
//! consult a clock, because there is no clock for it to reach: the seam sits on
//! the supply side only (`Transaction::stamped_with`, itself pinned in
//! `crates/uvo-transaction/tests/time_source.rs`). These tests pin the two
//! consequences: the verdict is a function of the bytes, and the bytes a seam
//! stamp produces are exactly the bytes a direct construction produces — not
//! even the tests here read a wall clock.

use uvo_execution::{apply, AuthReport, RejectionCode};
use uvo_format::{from_canonical, to_canonical};
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{FixedClock, SignerRef, Transaction, TxBody};
use uvo_types::{AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, Quantity};
use uvo_value::AssetClass;

const DOMAIN_BYTE: u8 = 9;
/// 2023-11-14T22:13:20Z: the stamp used where a test needs one plausible
/// instant; the seam tests also use the epoch and `u64::MAX`.
const AFTER_2023: u64 = 1_700_000_000;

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

/// A fresh world with one identity (the asset's issuer) and one asset class,
/// identical on every call, so two applications differ only in their
/// transaction.
fn fresh_state() -> State {
    let mut state = State::new(domain());
    state.identities.insert(
        eid(1),
        IdentitySnapshot {
            root: Hash32::from_bytes([1u8; 32]),
            devices: vec![did(1)],
            epoch: 0,
        },
    );
    state.register_asset(AssetClass::new("TEST", 0, Some(eid(1)), domain()));
    state
}

fn signers() -> Vec<SignerRef> {
    vec![SignerRef {
        identity: eid(1),
        device: did(1),
    }]
}

fn issue_body() -> TxBody {
    TxBody::Issue {
        asset: asset(),
        to: eid(1),
        amount: Quantity::new(500),
    }
}

/// A transaction stamped through the seam at `instant`.
fn stamped(instant: u64) -> Transaction {
    Transaction::stamped_with(
        &FixedClock::new(instant),
        domain(),
        chain(),
        1,
        issue_body(),
        signers(),
    )
}

/// The direct construction of the same transaction — the "applied directly"
/// half of each test.
fn direct(instant: u64) -> Transaction {
    Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: instant,
        nonce: 1,
        body: issue_body(),
        signers: signers(),
    }
}

/// The report an adapter would build after verifying the declared signers.
fn verified(tx: &Transaction) -> AuthReport {
    let mut auth = AuthReport::new();
    for signer in &tx.signers {
        auth.mark_verified(signer.identity, signer.device);
    }
    auth
}

/// Same bytes, same verdict: the wall clock cannot enter, because the only
/// time the engine sees arrived inside the bytes. Two applications of the SAME
/// decoded bytes to two identical fresh states agree exactly, and a repeated
/// application against the state it already advanced is the same replay
/// refusal every time (INV-12), detail included.
#[test]
fn the_same_stamped_bytes_give_the_same_verdict_on_every_application() {
    let tx = stamped(AFTER_2023);
    let bytes = to_canonical(&tx);
    let decoded: Transaction = from_canonical(&bytes).expect("canonical round-trip");

    let first = apply(&fresh_state(), &decoded, &verified(&decoded)).expect("accepted");
    let second = apply(&fresh_state(), &decoded, &verified(&decoded)).expect("accepted");
    assert_eq!(
        first.commitment(),
        second.commitment(),
        "same bytes and state: same next state"
    );

    let replay_1 = apply(&first, &decoded, &verified(&decoded)).unwrap_err();
    let replay_2 = apply(&first, &decoded, &verified(&decoded)).unwrap_err();
    assert_eq!(replay_1.code, RejectionCode::Replay);
    assert_eq!(
        replay_1, replay_2,
        "the repeated verdict is identical, detail included"
    );

    // The rejection path is a function of the bytes too: an unverified report
    // refuses both applications the same way.
    let missing_1 = apply(&fresh_state(), &decoded, &AuthReport::new()).unwrap_err();
    let missing_2 = apply(&fresh_state(), &decoded, &AuthReport::new()).unwrap_err();
    assert_eq!(missing_1.code, RejectionCode::SignatureMissing);
    assert_eq!(missing_1, missing_2);
}

/// A stamp "in the past" or "in the future" is nothing more than a byte in the
/// transaction: a seam-stamped transaction applies exactly as the same bytes
/// applied directly — as a literal or decoded from canonical form — for every
/// stamp, including the epoch and `u64::MAX`, so nothing in `apply` reads a
/// clock the tests do not control.
#[test]
fn a_seam_stamped_transaction_applies_exactly_as_the_same_bytes_applied_directly() {
    for instant in [0u64, 1, AFTER_2023, u64::MAX] {
        let via_seam = stamped(instant);
        let by_literal = direct(instant);
        assert_eq!(via_seam.timestamp, instant);
        assert_eq!(
            via_seam, by_literal,
            "the seam decides nothing but the stamp"
        );
        assert_eq!(to_canonical(&via_seam), to_canonical(&by_literal));

        let from_seam = apply(&fresh_state(), &via_seam, &verified(&via_seam)).expect("accepted");
        let from_literal =
            apply(&fresh_state(), &by_literal, &verified(&by_literal)).expect("accepted");
        let decoded: Transaction =
            from_canonical(&to_canonical(&via_seam)).expect("canonical round-trip");
        let from_bytes = apply(&fresh_state(), &decoded, &verified(&decoded)).expect("accepted");
        assert_eq!(from_seam.commitment(), from_literal.commitment());
        assert_eq!(from_seam.commitment(), from_bytes.commitment());
    }
}

/// Two fake times produce two transactions, and each gets its own verdict from
/// its own bytes — the engine result tracks the stamp and nothing else. The
/// two results differ only because the two stamps are two different
/// transactions (the applied set records each id), and each result matches the
/// result of applying that stamp's bytes directly.
#[test]
fn two_fake_times_give_two_transactions_each_with_its_own_verdict() {
    let a = stamped(1_000);
    let b = stamped(2_000);
    assert_ne!(a.timestamp, b.timestamp);
    assert_ne!(
        to_canonical(&a),
        to_canonical(&b),
        "the stamp is inside the bytes"
    );
    assert_ne!(a.id(), b.id());

    let from_a = apply(&fresh_state(), &a, &verified(&a)).expect("the 1000-stamp is accepted");
    let from_b = apply(&fresh_state(), &b, &verified(&b)).expect("the 2000-stamp is accepted");
    assert_ne!(
        from_a.commitment(),
        from_b.commitment(),
        "the stamp moved the result"
    );

    let literal_a = direct(1_000);
    let literal_b = direct(2_000);
    let direct_a = apply(&fresh_state(), &literal_a, &verified(&literal_a)).expect("accepted");
    let direct_b = apply(&fresh_state(), &literal_b, &verified(&literal_b)).expect("accepted");
    assert_eq!(from_a.commitment(), direct_a.commitment());
    assert_eq!(from_b.commitment(), direct_b.commitment());
}
