//! UVO benchmark harness — a `std`-only binary (no external crates) that
//! measures the engine and the canonical codec on the machine that runs it.
//!
//! Every number this program prints is **MEASURED on this machine**: a single
//! process, in memory, with no network, no storage and no signatures. It is a
//! local microbenchmark, not a protocol guarantee and not a network benchmark.
//! See `benchmarks/README.md` for how to run it and what each column means.
//!
//! What it measures:
//!   1. `apply` throughput for `Issue` and `Transfer` on a state of N objects
//!      (N = 100, 1_000, 10_000).
//!   2. Latency (median of K runs) of `Transaction::id()` and of
//!      `to_canonical` / `from_canonical` for a transfer.
//!   3. State growth: bytes of `State::to_bytes()` after N transfers.
//!   4. The canonical encode/decode cost of a large quantity (`u128::MAX`).

use std::hint::black_box;
use std::time::{Duration, Instant};

use uvo_execution::{apply, AuthReport};
use uvo_format::{from_canonical, to_canonical};
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_types::{ChainId, DeviceId, DomainId, EntityId, Hash32, ObjectId, Quantity, TxId};
use uvo_value::{derive_object_id, AssetClass, ObjectState, ValueObject};

/// The fixed amount every benchmark object carries. Conservation needs
/// `inputs == outputs`, so keeping it constant keeps the transfer valid.
const AMOUNT: Quantity = Quantity(1_000_000);

/// How many single-call timings the latency benchmarks take a median over.
const LATENCY_RUNS: usize = 1_000;

// ---------------------------------------------------------------------------
// Fixture: identifiers, identities and the asset class every run uses.
// ---------------------------------------------------------------------------

fn domain() -> DomainId {
    DomainId::from_bytes([1u8; 32])
}

fn chain() -> ChainId {
    ChainId::from_bytes([2u8; 32])
}

fn issuer_id() -> EntityId {
    EntityId::from_bytes([10u8; 32])
}

fn issuer_dev() -> DeviceId {
    DeviceId::from_bytes([11u8; 32])
}

fn holder_id() -> EntityId {
    EntityId::from_bytes([20u8; 32])
}

fn holder_dev() -> DeviceId {
    DeviceId::from_bytes([21u8; 32])
}

fn recipient_id() -> EntityId {
    EntityId::from_bytes([30u8; 32])
}

/// An identity snapshot that trusts exactly one device. The root is derived
/// from the device so the three fixtures have distinct, stable roots.
fn snapshot(device: DeviceId) -> IdentitySnapshot {
    IdentitySnapshot {
        root: Hash32::from_bytes(*device.as_bytes()),
        devices: vec![device],
        epoch: 0,
    }
}

/// The asset class, issued by `issuer_id`.
fn asset() -> AssetClass {
    AssetClass::new("TEST", 8, Some(issuer_id()), domain())
}

/// An `AuthReport` that verifies every signer the benchmarks declare.
fn auth() -> AuthReport {
    let mut report = AuthReport::new();
    report.mark_verified(issuer_id(), issuer_dev());
    report.mark_verified(holder_id(), holder_dev());
    report
}

/// A deterministic, distinct `TxId` for object `i` (used to seed objects).
fn seeded_tx_id(i: usize) -> TxId {
    let mut bytes = [0u8; 32];
    bytes[0..8].copy_from_slice(&(i as u64).to_be_bytes());
    TxId::from_bytes(bytes)
}

fn make_object(id: ObjectId, owner: EntityId, created_by: TxId) -> ValueObject {
    ValueObject {
        id,
        asset: asset().id,
        amount: AMOUNT,
        owner,
        domain: domain(),
        lock: None,
        state: ObjectState::Unspent,
        created_by,
        index: 0,
    }
}

/// Register the identities and the asset class on a fresh state.
fn base_state() -> State {
    let mut state = State::new(domain());
    state.register_asset(asset());
    state.identities.insert(issuer_id(), snapshot(issuer_dev()));
    state.identities.insert(holder_id(), snapshot(holder_dev()));
    state.identities.insert(recipient_id(), snapshot(DeviceId::from_bytes([31u8; 32])));
    state
}

/// A state holding `n` unspent objects, each owned by the holder, plus the ids
/// in creation order. The objects are inserted directly (no `apply`) so the
/// harness cost of building the fixture does not pollute the measurement.
fn state_with_objects(n: usize) -> (State, Vec<ObjectId>) {
    let mut state = base_state();
    let mut ids = Vec::with_capacity(n);
    for i in 0..n {
        let created_by = seeded_tx_id(i);
        let id = derive_object_id(asset().id, AMOUNT, holder_id(), created_by, 0);
        state.objects.insert(id, make_object(id, holder_id(), created_by));
        ids.push(id);
    }
    (state, ids)
}

// ---------------------------------------------------------------------------
// Transaction builders.
// ---------------------------------------------------------------------------

// The nonce policy: every benchmark transaction must be distinct (a repeated id
// is refused as a replay) and must never collide with a nonce a real scenario
// uses. One fixed base per section plus the iteration index. It is a named
// function so the offset arithmetic is pinned by a test instead of being buried
// inside a timing loop that no assertion could reach.

/// Nonce for iteration `i` of the `Issue` throughput run.
fn issue_nonce(i: usize) -> u64 {
    1_000_000 + i as u64
}

/// Nonce for iteration `i` of the `Transfer` throughput run.
fn transfer_nonce(i: usize) -> u64 {
    2_000_000 + i as u64
}

/// Nonce for `step` of the state-growth chain.
fn growth_nonce(step: usize) -> u64 {
    3_000_000 + step as u64
}

/// An `Issue` transaction: the issuer mints `AMOUNT` of the asset to the
/// recipient. `nonce` keeps successive transactions distinct (no replay).
fn issue_tx(nonce: u64) -> Transaction {
    Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: nonce,
        nonce,
        body: TxBody::Issue {
            asset: asset().id,
            to: recipient_id(),
            amount: AMOUNT,
        },
        signers: vec![SignerRef {
            identity: issuer_id(),
            device: issuer_dev(),
        }],
    }
}

/// A `Transfer` transaction: the holder consumes `input` and re-creates the
/// same amount back to itself, signed by the holder (a valid, conservative
/// move). `nonce` keeps successive transactions distinct.
fn transfer_tx(nonce: u64, input: ObjectId) -> Transaction {
    Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: nonce,
        nonce,
        body: TxBody::Transfer {
            inputs: vec![input],
            outputs: vec![Output {
                to: holder_id(),
                amount: AMOUNT,
            }],
            memo: None,
        },
        signers: vec![SignerRef {
            identity: holder_id(),
            device: holder_dev(),
        }],
    }
}

// ---------------------------------------------------------------------------
// Timing helpers.
// ---------------------------------------------------------------------------

/// The median of a set of durations (the sample count is small and fixed, so a
/// sort is cheaper and simpler than a selection algorithm).
fn median(mut samples: Vec<Duration>) -> Duration {
    if samples.is_empty() {
        return Duration::ZERO;
    }
    samples.sort_unstable();
    let n = samples.len();
    if n % 2 == 1 {
        samples[n / 2]
    } else {
        (samples[n / 2 - 1] + samples[n / 2]) / 2
    }
}

fn microseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000_000.0
}

/// Fewer iterations as N grows, so total runtime stays bounded while the
/// per-call cost (which includes cloning the whole state) grows with N.
fn throughput_iters(n: usize) -> usize {
    match n {
        0..=100 => 5_000,
        101..=1_000 => 2_000,
        _ => 500,
    }
}

// ---------------------------------------------------------------------------
// Benchmarks.
// ---------------------------------------------------------------------------

/// `apply` throughput for `Issue` on a fixed state of `n` objects.
fn bench_apply_issue(n: usize, iters: usize) -> f64 {
    let (state, _ids) = state_with_objects(n);
    let report = auth();
    let txs: Vec<Transaction> = (0..iters)
        .map(|i| issue_tx(issue_nonce(i)))
        .collect();

    let start = Instant::now();
    for tx in &txs {
        let next = apply(&state, tx, &report).expect("issue must apply");
        black_box(next);
    }
    let elapsed = start.elapsed();
    iters as f64 / elapsed.as_secs_f64()
}

/// `apply` throughput for `Transfer` on a fixed state of `n` objects.
fn bench_apply_transfer(n: usize, iters: usize) -> f64 {
    let (state, ids) = state_with_objects(n);
    let report = auth();
    let txs: Vec<Transaction> = (0..iters)
        .map(|i| transfer_tx(transfer_nonce(i), ids[i % n]))
        .collect();

    let start = Instant::now();
    for tx in &txs {
        let next = apply(&state, tx, &report).expect("transfer must apply");
        black_box(next);
    }
    let elapsed = start.elapsed();
    iters as f64 / elapsed.as_secs_f64()
}

/// Median single-call latency of `Transaction::id()`.
fn bench_tx_id(tx: &Transaction, runs: usize) -> Duration {
    let mut samples = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = Instant::now();
        let id = tx.id();
        samples.push(start.elapsed());
        black_box(id);
    }
    median(samples)
}

/// Median single-call latency of canonical encode and decode of one transfer.
fn bench_canonical(tx: &Transaction, runs: usize) -> (Duration, Duration) {
    let encoded = to_canonical(tx);

    let mut encode_samples = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = Instant::now();
        let bytes = to_canonical(tx);
        encode_samples.push(start.elapsed());
        black_box(bytes);
    }

    let mut decode_samples = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = Instant::now();
        let value: Transaction = from_canonical(&encoded).expect("transfer must decode");
        decode_samples.push(start.elapsed());
        black_box(value);
    }

    (median(encode_samples), median(decode_samples))
}

/// Apply `max(targets)` transfers in a chain (each transfer consumes the object
/// the previous one produced) and report `State::to_bytes().len()` at each
/// target. The chain is required: `apply` needs a valid state per step, and each
/// step clones the growing state — that clone cost is part of what is measured.
fn run_state_growth(targets: &[usize]) -> Vec<(usize, usize)> {
    let seed_created_by = seeded_tx_id(0);
    let mut state = base_state();
    let mut current = derive_object_id(asset().id, AMOUNT, holder_id(), seed_created_by, 0);
    state
        .objects
        .insert(current, make_object(current, holder_id(), seed_created_by));

    let report = auth();
    let max = targets.iter().copied().max().unwrap_or(0);
    let mut out = Vec::with_capacity(targets.len());
    let mut next_target = 0usize;

    for step in 1..=max {
        let tx = transfer_tx(growth_nonce(step), current);
        let next = apply(&state, &tx, &report).expect("growth transfer must apply");
        state = next;
        current = derive_object_id(asset().id, AMOUNT, holder_id(), tx.id(), 0);

        if next_target < targets.len() && step == targets[next_target] {
            out.push((step, state.to_bytes().len()));
            next_target += 1;
        }
    }
    out
}

/// Canonical size and median encode/decode latency of a large quantity.
fn bench_large_quantity(runs: usize) -> (usize, Duration, Duration) {
    let quantity = Quantity::new(u128::MAX);
    let encoded = to_canonical(&quantity);
    let size = encoded.len();

    let mut encode_samples = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = Instant::now();
        let bytes = to_canonical(&quantity);
        encode_samples.push(start.elapsed());
        black_box(bytes);
    }

    let mut decode_samples = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = Instant::now();
        let value: Quantity = from_canonical(&encoded).expect("quantity must decode");
        decode_samples.push(start.elapsed());
        black_box(value);
    }

    (size, median(encode_samples), median(decode_samples))
}

fn main() {
    let sizes = [100usize, 1_000, 10_000];

    println!(
        "UVO benchmark harness — MEASURED on this machine (single process, in-memory, no network)"
    );
    println!("These numbers are local microbenchmarks, not a protocol guarantee. See benchmarks/README.md.\n");

    // 1. apply throughput.
    println!("== apply throughput (transactions per second) ==");
    println!("{:<12} {:>16} {:>16}", "N objects", "Issue tx/s", "Transfer tx/s");
    for &n in &sizes {
        let iters = throughput_iters(n);
        let issue = bench_apply_issue(n, iters);
        let transfer = bench_apply_transfer(n, iters);
        println!("{:<12} {:>16.0} {:>16.0}", n, issue, transfer);
    }
    println!();

    // 2. latency of id() and the canonical codec for a transfer.
    // Any object id is fine here: this section times id() and the codec on a
    // transaction; it does not apply one.
    let transfer = transfer_tx(999, ObjectId::from_bytes([9u8; 32]));
    let id_median = bench_tx_id(&transfer, LATENCY_RUNS);
    let (encode_median, decode_median) = bench_canonical(&transfer, LATENCY_RUNS);
    println!("== latency, median of {} runs (µs) ==", LATENCY_RUNS);
    println!("{:<32} {:>12.3}", "Transaction::id()", microseconds(id_median));
    println!("{:<32} {:>12.3}", "to_canonical(transfer)", microseconds(encode_median));
    println!("{:<32} {:>12.3}", "from_canonical(transfer)", microseconds(decode_median));
    println!();

    // 3. state growth.
    println!("== state growth: State::to_bytes() after N transfers ==");
    println!("{:<14} {:>16} {:>18}", "N transfers", "state bytes", "bytes/transfer");
    for (n, bytes) in run_state_growth(&sizes) {
        println!("{:<14} {:>16} {:>18.1}", n, bytes, bytes as f64 / n as f64);
    }
    println!();

    // 4. large quantity codec.
    let (quantity_size, quantity_encode, quantity_decode) = bench_large_quantity(LATENCY_RUNS);
    println!("== canonical codec of a large quantity (u128::MAX) ==");
    println!("{:<32} {:>12} bytes", "canonical size", quantity_size);
    println!("{:<32} {:>12.3} µs", "to_canonical(quantity)", microseconds(quantity_encode));
    println!("{:<32} {:>12.3} µs", "from_canonical(quantity)", microseconds(quantity_decode));
}

// ---------------------------------------------------------------------------
// Unit tests — the mutation-testing oracle for this binary crate.
//
// `#[cfg(test)]` code is never mutated, so these tests exist purely to pin the
// helpers above. They assert exact values (and rely on the panics that a wrong
// index, a wrong arithmetic operator or an unsigned underflow produce), so a
// mutant that changes a helper's behaviour fails here. The `main` entry point
// is covered end to end by `tests/cli.rs`, which spawns the built binary.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    // -- nonce policy ------------------------------------------------------

    #[test]
    fn benchmark_nonces_are_distinct_and_offset() {
        // Each section has its own base, and consecutive iterations differ by one.
        assert_eq!(issue_nonce(0), 1_000_000);
        assert_eq!(issue_nonce(1), 1_000_001);
        assert_eq!(issue_nonce(1_000), 1_001_000);
        assert_eq!(transfer_nonce(0), 2_000_000);
        assert_eq!(transfer_nonce(1), 2_000_001);
        assert_eq!(growth_nonce(1), 3_000_001);
        assert_eq!(growth_nonce(2), 3_000_002);
        // Successive nonces never repeat within a run.
        assert_ne!(issue_nonce(1), issue_nonce(2));
        assert_ne!(transfer_nonce(1), transfer_nonce(2));
        assert_ne!(growth_nonce(1), growth_nonce(2));
    }

    // -- median ------------------------------------------------------------

    #[test]
    fn median_empty_is_zero() {
        assert_eq!(median(Vec::new()), Duration::ZERO);
    }

    #[test]
    fn median_of_single_sample() {
        assert_eq!(
            median(vec![Duration::from_micros(7)]),
            Duration::from_micros(7)
        );
    }

    #[test]
    fn median_odd_count_unsorted() {
        // n = 3 -> the middle element of the sorted samples (20), not an average.
        let m = median(vec![
            Duration::from_micros(30),
            Duration::from_micros(10),
            Duration::from_micros(20),
        ]);
        assert_eq!(m, Duration::from_micros(20));
    }

    #[test]
    fn median_odd_count_five() {
        // n = 5, so `n % 2 == 1` must pick the middle sample; a mutant that
        // sends n = 5 down the even branch would average 10 and 20 into 15.
        let m = median(vec![
            Duration::from_micros(0),
            Duration::from_micros(10),
            Duration::from_micros(20),
            Duration::from_micros(30),
            Duration::from_micros(40),
        ]);
        assert_eq!(m, Duration::from_micros(20));
    }

    #[test]
    fn median_even_count_four() {
        // n = 4 -> the mean of the two middle samples: (10 + 20) / 2 = 15.
        // The values are chosen so any wrong index or operator changes 15.
        let m = median(vec![
            Duration::from_micros(0),
            Duration::from_micros(10),
            Duration::from_micros(20),
            Duration::from_micros(30),
        ]);
        assert_eq!(m, Duration::from_micros(15));
    }

    #[test]
    fn median_even_count_two() {
        let m = median(vec![Duration::from_micros(10), Duration::from_micros(30)]);
        assert_eq!(m, Duration::from_micros(20));
    }

    // -- microseconds ------------------------------------------------------

    #[test]
    fn microseconds_scales_seconds_to_micros() {
        assert_eq!(microseconds(Duration::from_secs(1)), 1_000_000.0);
        assert_eq!(microseconds(Duration::from_micros(5)), 5.0);
        assert_eq!(microseconds(Duration::ZERO), 0.0);
    }

    // -- throughput_iters --------------------------------------------------

    #[test]
    fn throughput_iters_steps_down_at_the_boundaries() {
        assert_eq!(throughput_iters(0), 5_000);
        assert_eq!(throughput_iters(100), 5_000);
        assert_eq!(throughput_iters(101), 2_000);
        assert_eq!(throughput_iters(1_000), 2_000);
        assert_eq!(throughput_iters(1_001), 500);
        assert_eq!(throughput_iters(10_000), 500);
    }

    // -- fixtures ----------------------------------------------------------

    #[test]
    fn auth_verifies_exactly_the_declared_signers() {
        let report = auth();
        assert!(report.is_verified(issuer_id(), issuer_dev()));
        assert!(report.is_verified(holder_id(), holder_dev()));
        // The recipient never signs, so its device must not be trusted.
        assert!(!report.is_verified(recipient_id(), DeviceId::from_bytes([31u8; 32])));
    }

    // -- apply throughput --------------------------------------------------

    #[test]
    fn issue_throughput_is_positive() {
        // A single apply is far faster than one per second, so the real
        // throughput is well above 1.0. A mutant returning a constant (0/1/-1)
        // or a bogus ratio (`%` / `*` instead of `/`) lands at or below 1.0.
        assert!(bench_apply_issue(0, 1) > 1.0);
    }

    #[test]
    fn transfer_throughput_is_positive() {
        assert!(bench_apply_transfer(2, 1) > 1.0);
    }

    #[test]
    fn transfer_index_stays_within_bounds() {
        // `ids[i % n]` must wrap; `% -> /` and `% -> +` index past the end of
        // the id vector and panic.
        assert!(bench_apply_transfer(2, 5_000) > 1.0);
    }

    // -- latency helpers ---------------------------------------------------

    #[test]
    fn tx_id_latency_is_positive() {
        let tx = transfer_tx(1, ObjectId::from_bytes([9u8; 32]));
        assert!(bench_tx_id(&tx, 5) > Duration::ZERO);
    }

    #[test]
    fn canonical_latency_is_positive() {
        let tx = transfer_tx(1, ObjectId::from_bytes([9u8; 32]));
        let (encode, decode) = bench_canonical(&tx, 5);
        assert!(encode > Duration::ZERO);
        assert!(decode > Duration::ZERO);
    }

    // -- state growth ------------------------------------------------------

    #[test]
    fn state_growth_reports_each_target() {
        let out = run_state_growth(&[1, 3]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].0, 1);
        assert_eq!(out[1].0, 3);
        assert!(out[0].1 > 0);
        // The state grows with every transfer in the chain.
        assert!(out[1].1 > out[0].1);
    }

    // -- large quantity codec ----------------------------------------------

    #[test]
    fn large_quantity_canonical_size() {
        // u128::MAX needs a CBOR bignum: tag(2) + 1-byte length(16) + 16 bytes
        // = 18 bytes. A mutant that returns a constant 0 or 1 is caught here.
        let (size, encode, decode) = bench_large_quantity(1);
        assert_eq!(size, 18);
        assert!(encode > Duration::ZERO);
        assert!(decode > Duration::ZERO);
    }
}
