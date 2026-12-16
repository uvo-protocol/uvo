//! The `TimeSource` seam: the stamp is supplied by an adapter and lands inside
//! the transaction's hashed bytes.
//!
//! These tests pin the **supply** side of the timestamp trust boundary — that
//! `Transaction::stamped_with` decides nothing but the stamp, that a
//! `FixedClock` cannot move, and that the value a source reports is the value
//! that ends up in the bytes. The **engine** side (the verdict is a function of
//! the bytes alone, whichever clock supplied them) is pinned in
//! `crates/uvo-execution/tests/time_source.rs`.
//!
//! The constructor path is the property: the seam is the ONLY place a clock
//! supplies a timestamp, so pinning that
//! `stamped_with(source, ...) == Transaction { .., timestamp: source.now(), .. }`
//! pins that the engine cannot depend on anything but the resulting bytes —
//! `apply` has no way to reach a source it is never given.

use uvo_format::{from_canonical, to_canonical};
use uvo_transaction::{FixedClock, SignerRef, SystemClock, TimeSource, Transaction, TxBody};
use uvo_types::{AssetClassId, ChainId, DeviceId, DomainId, EntityId, Quantity};

/// 2023-11-14T22:13:20Z: a stamp no test can be run before, used as the
/// sanity floor for the real clock.
const AFTER_2023: u64 = 1_700_000_000;

fn domain() -> DomainId {
    DomainId::from_bytes([9u8; 32])
}

fn chain() -> ChainId {
    ChainId::from_bytes([1u8; 32])
}

fn body() -> TxBody {
    TxBody::Issue {
        asset: AssetClassId::from_bytes([2u8; 32]),
        to: EntityId::from_bytes([3u8; 32]),
        amount: Quantity::new(1_000),
    }
}

fn signers() -> Vec<SignerRef> {
    vec![SignerRef {
        identity: EntityId::from_bytes([3u8; 32]),
        device: DeviceId::from_bytes([4u8; 32]),
    }]
}

/// The direct construction the seam must reproduce, field for field.
fn direct(stamp: u64) -> Transaction {
    Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: stamp,
        nonce: 1,
        body: body(),
        signers: signers(),
    }
}

/// Kills every constant-substitution mutant of `FixedClock::now`: the value
/// reported is the one construction fixed, asserted at values that are not
/// 0 or 1, and it cannot change between two reads.
#[test]
fn the_fixed_clock_is_deterministic_and_reports_the_instant_it_was_fixed_at() {
    for instant in [0u64, 42, AFTER_2023, u64::MAX] {
        let clock = FixedClock::new(instant);
        assert_eq!(clock.now(), instant);
        assert_eq!(clock.now(), clock.now(), "a fixed clock cannot move");
    }
    assert_ne!(FixedClock::new(42).now(), FixedClock::new(43).now());
}

/// Kills the mutants that would make the stamped timestamp a constant or drop
/// a field: the seam hands the source's value through and equals the direct
/// construction exactly, for stamps that are not 0 or 1.
#[test]
fn the_seam_stamps_exactly_the_source_value_and_changes_nothing_else() {
    for instant in [0u64, 42, u64::MAX] {
        let stamped = Transaction::stamped_with(
            &FixedClock::new(instant),
            domain(),
            chain(),
            1,
            body(),
            signers(),
        );
        assert_eq!(stamped.timestamp, instant);
        assert_eq!(
            stamped,
            direct(instant),
            "the seam decides nothing but the stamp"
        );
        assert_eq!(to_canonical(&stamped), to_canonical(&direct(instant)));
        assert_eq!(stamped.id(), direct(instant).id());
        let back: Transaction = from_canonical(&to_canonical(&stamped)).unwrap();
        assert_eq!(back, stamped, "the canonical bytes carry the whole value");
    }
}

/// The same transaction bytes give the same verdict whatever the wall clock
/// says: two fake times produce two different stamps — two different
/// transactions, each with an id bound to its own stamp — and one fake time
/// produces byte-identical transactions whenever it is stamped.
#[test]
fn two_fake_times_give_two_different_transactions_and_one_fake_time_is_byte_stable() {
    let a1 = Transaction::stamped_with(
        &FixedClock::new(1_000),
        domain(),
        chain(),
        1,
        body(),
        signers(),
    );
    let a2 = Transaction::stamped_with(
        &FixedClock::new(1_000),
        domain(),
        chain(),
        1,
        body(),
        signers(),
    );
    let b = Transaction::stamped_with(
        &FixedClock::new(2_000),
        domain(),
        chain(),
        1,
        body(),
        signers(),
    );
    assert_eq!(a1.timestamp, 1_000);
    assert_eq!(b.timestamp, 2_000);
    assert_eq!(
        to_canonical(&a1),
        to_canonical(&a2),
        "same stamp: same bytes"
    );
    assert_eq!(a1.id(), a2.id());
    assert_ne!(
        to_canonical(&a1),
        to_canonical(&b),
        "the stamp is inside the bytes"
    );
    assert_ne!(a1.id(), b.id(), "and inside the hashed identifier");
}

/// The system clock is a real clock — the adapter's source for a deployment.
/// A lower bound after 2023 kills every constant-substitution mutant of
/// `SystemClock::now` while staying machine-deterministic.
#[test]
fn the_system_clock_reports_a_time_after_2023_and_stamps_through_the_same_seam() {
    let fixed = FixedClock::new(42);
    let system = SystemClock;
    let sources: [&dyn TimeSource; 2] = [&fixed, &system];
    assert_eq!(sources[0].now(), 42);
    assert!(
        sources[1].now() >= AFTER_2023,
        "the system clock must report a real wall-clock time, not a constant"
    );

    let stamped = Transaction::stamped_with(&system, domain(), chain(), 1, body(), signers());
    assert!(
        stamped.timestamp >= AFTER_2023,
        "a transaction stamped through the system clock carries the wall-clock time"
    );
}
