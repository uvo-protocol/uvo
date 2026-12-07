#![no_main]
//! The `Store` is the on-disk boundary of the Genesis phase: it writes a
//! canonical state snapshot (`state.cbor`), its commitment (`state.commit`) and
//! an append-only transaction log, and it reads the snapshot back before any
//! replay. Both directions are reachable by an attacker who can place a file in
//! the store directory: a corrupt or adversarial `state.cbor` must be rejected,
//! never trusted and never a panic.
//!
//! This target drives two paths the codec-only targets do not:
//!
//! * **Adversarial read.** The raw fuzzer input is dropped straight in as a
//!   pre-existing `state.cbor`. `load_state` must either reject it (the expected
//!   outcome) or return a state that is value- and commitment-stable; it must
//!   never panic. (Byte identity to the input is *not* asserted here: an accepted
//!   blob may omit a defaulted field that re-encodes explicitly, exactly as the
//!   transaction decoder tolerates.)
//! * **Round trip.** A state the target builds itself is saved through the store
//!   and loaded back. The reloaded state must be byte-identical to the file, value
//!   equal to the original, and carry the same `commitment()`, `balance_of` and
//!   `total_supply`.
//!
//! The scratch directory is named deterministically from the input bytes (and the
//! process id) so concurrent libFuzzer workers never collide; there is no clock
//! and no floating point anywhere.

use libfuzzer_sys::fuzz_target;
use std::fs;
use std::path::PathBuf;
use uvo_state::State;
use uvo_storage::Store;
use uvo_types::{DomainId, EntityId, ObjectId, Quantity, TxId};
use uvo_value::{AssetClass, ObjectState, ValueObject};

/// A 32-byte identifier whose first byte is `tag` and whose remaining 31 bytes
/// come from the fuzzer, so distinct roles never coincide and construction never
/// fails.
fn id(tag: u8, data: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out[0] = tag;
    for (slot, byte) in out[1..].iter_mut().zip(data.iter()) {
        *slot = *byte;
    }
    out
}

/// A strictly positive amount drawn from the fuzzer, bounded to fit in `u64` so
/// the sums the store compares can never overflow `u128`.
fn amount_from(data: &[u8]) -> Quantity {
    let mut raw = 0u64;
    for byte in data.iter().take(8) {
        raw = (raw << 8) | u64::from(*byte);
    }
    Quantity::new(u128::from(raw) + 1)
}

/// A per-input, per-process scratch directory under the system temp directory.
/// Deterministic in the input (no clock, no randomness) and unique per process.
fn scratch_dir(data: &[u8]) -> PathBuf {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    std::env::temp_dir().join(format!("uvo-fuzz-storage-{}-{hash:016x}", std::process::id()))
}

fuzz_target!(|data: &[u8]| {
    let dir = scratch_dir(data);
    // Start clean: a crash in a previous iteration may have left the directory.
    let _ = fs::remove_dir_all(&dir);
    let store = Store::open(&dir).expect("the scratch store directory is creatable");

    // --- Adversarial read: the input is a pre-existing state file. ---
    fs::write(dir.join("state.cbor"), data).expect("the scratch state file is writable");
    match store.load_state() {
        Ok(Some(state)) => {
            // An accepted state must be value- and commitment-stable.
            let normalized = state.to_bytes();
            let again = State::from_bytes(&normalized)
                .expect("a state serialised by to_bytes must decode again");
            assert_eq!(
                again, state,
                "an accepted state file was not value-stable through encode/decode"
            );
            assert_eq!(
                state.commitment(),
                again.commitment(),
                "the commitment of an accepted state file changed across a round trip"
            );
            for object in state.objects.values() {
                let _ = state.balance_of(object.owner, object.asset);
                let _ = state.total_supply(object.asset);
            }
        }
        // The file was just written, so it cannot be reported as missing.
        Ok(None) => panic!("a state file that was just written was reported missing"),
        // A rejection is the expected outcome for hostile bytes.
        Err(_) => {}
    }

    // --- Round trip: build a non-trivial state, save and reload it. ---
    let domain = DomainId::from_bytes(id(1, data));
    let issuer = EntityId::from_bytes(id(2, data));
    let holder = EntityId::from_bytes(id(3, data));
    let asset = AssetClass::new("FUZZ", 0, Some(issuer), domain);
    let amount = amount_from(data);

    let object = ValueObject {
        id: ObjectId::from_bytes(id(4, data)),
        asset: asset.id,
        amount,
        owner: holder,
        domain,
        lock: None,
        state: ObjectState::Unspent,
        created_by: TxId::from_bytes(id(5, data)),
        index: 0,
    };
    let mut state = State::new(domain);
    state.register_asset(asset.clone());
    state.objects.insert(object.id, object);
    state.seq = 1;

    store
        .save_state(&state)
        .expect("the scratch state snapshot is writable");
    let loaded = store
        .load_state()
        .expect("reading a state the store just wrote must not fail")
        .expect("the state file exists after save_state");

    assert_eq!(loaded, state, "the reloaded state differed from the saved one");
    assert_eq!(
        loaded.to_bytes(),
        state.to_bytes(),
        "the reloaded state was not byte-identical"
    );
    assert_eq!(
        fs::read(store.root().join("state.cbor")).expect("the state file exists"),
        state.to_bytes(),
        "the state file was not the canonical encoding of the state"
    );

    // The commitment, balance and supply are all unchanged by the round trip.
    let expected = state.commitment();
    assert_eq!(
        loaded.commitment(),
        expected,
        "the commitment changed across the store round trip"
    );
    assert_eq!(
        store
            .load_commitment()
            .expect("reading a commitment the store just wrote must not fail"),
        Some(expected),
        "the stored commitment did not match the saved state"
    );
    assert_eq!(
        loaded.balance_of(holder, asset.id),
        state.balance_of(holder, asset.id),
        "balance_of changed across the store round trip"
    );
    assert_eq!(
        loaded.total_supply(asset.id),
        state.total_supply(asset.id),
        "total_supply changed across the store round trip"
    );

    let _ = fs::remove_dir_all(&dir);
});
