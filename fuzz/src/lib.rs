//! Shared, testable helpers for the UVO fuzz harnesses.
//!
//! A `[[bin]]` with `test = false` whose code sits behind a `#![no_main]`
//! `fuzz_target!` macro is invisible to `cargo test`, so before this crate had a
//! library its `cargo test` ran zero tests and every mutant in the harness
//! survived with no oracle. The three helpers that two of the targets used to
//! copy-paste now live here once, and the binary targets import them, so
//! `cargo test` (and therefore `cargo mutants`) exercises exactly the code the
//! fuzzers run.
//!
//! The target *bodies* deliberately stay inline inside their `fuzz_target!`
//! closures: a body is a sequence of assertions over the already-gated library
//! crates, and as a plain `fn ...()` returning `()` it would become a "replace
//! with `()`" mutation target -- a no-op no test can distinguish, because the
//! body's only effect is to panic and it does not panic for any input. Left
//! inside the closure, no such mutant is generated, so the gate stays honest.
//!
//! This library imports none of `libfuzzer-sys`, so it builds on stable. The
//! invariants hold: no floating point, no wall clock, and no external read
//! beyond the scratch directory, which is a pure function of the input bytes and
//! the process id.

use std::path::PathBuf;

use uvo_types::Quantity;

/// Build a 32-byte identifier whose first byte is `tag` and whose remaining 31
/// bytes come from the fuzzer. Distinct tags keep the roles separable (so an
/// issuer can never coincide with a holder), and drawing from the bytes keeps
/// the scenario input-dependent without ever failing to construct a valid id.
pub fn id_bytes(tag: u8, data: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out[0] = tag;
    for (slot, byte) in out[1..].iter_mut().zip(data.iter()) {
        *slot = *byte;
    }
    out
}

/// A strictly positive amount drawn from the fuzzer. Non-zero so `Issue` and
/// `Transfer` are actually exercised, and bounded to fit in `u64` so the sums
/// the engine performs can never overflow `u128`.
pub fn amount_from(data: &[u8]) -> Quantity {
    let mut raw = 0u64;
    for byte in data.iter().take(8) {
        raw = (raw << 8) | u64::from(*byte);
    }
    Quantity::new(u128::from(raw) + 1)
}

/// A per-input, per-process scratch directory under the system temp directory.
/// Deterministic in the input (no clock, no randomness) and unique per process.
pub fn scratch_dir(data: &[u8]) -> PathBuf {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    std::env::temp_dir().join(format!("uvo-fuzz-storage-{}-{hash:016x}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_bytes_carries_the_tag_and_the_data_and_nothing_else() {
        let id = id_bytes(7, &[0xAA, 0xBB]);
        assert_eq!(id[0], 7);
        assert_eq!(id[1], 0xAA);
        assert_eq!(id[2], 0xBB);
        assert_eq!(&id[3..], &[0u8; 29], "the tail past the data must be zero");
        // Distinct tags, and a copy of neither constant fill.
        assert_ne!(id_bytes(1, &[]), id_bytes(2, &[]));
        assert_ne!(id_bytes(7, &[0xAA, 0xBB]), [0u8; 32]);
        assert_ne!(id_bytes(7, &[0xAA, 0xBB]), [1u8; 32]);
    }

    #[test]
    fn amount_from_is_positive_and_big_endian() {
        assert_eq!(amount_from(&[]), Quantity::new(1));
        assert_eq!(amount_from(&[0x00]), Quantity::new(1), "zero input is still 1");
        assert_eq!(amount_from(&[0xFF]), Quantity::new(256));
        // Two bytes: `(1 << 8) | 0` then `+ 1`.
        assert_eq!(amount_from(&[0x01, 0x00]), Quantity::new(257));
        // Exactly eight bytes fill the u64.
        let eight = [0xFFu8; 8];
        assert_eq!(amount_from(&eight), Quantity::new(u128::from(u64::MAX) + 1));
        // A ninth byte is ignored.
        assert_eq!(amount_from(&[0xFF; 9]), amount_from(&eight));
    }

    /// The scratch path is `temp_dir()/uvo-fuzz-storage-<pid>-<fnv1a-hex>`. The
    /// hash is FNV-1a 64, recomputed here independently so a mutated hash chain
    /// (a flipped `^=`, `|=` or `&=`) produces a different path and fails.
    #[test]
    fn scratch_dir_is_deterministic_and_encodes_the_fnv_hash() {
        fn fnv1a(data: &[u8]) -> u64 {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for byte in data {
                h ^= u64::from(*byte);
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
            h
        }

        let dir = scratch_dir(&[0x01, 0x02]);
        assert_eq!(dir, scratch_dir(&[0x01, 0x02]), "must be deterministic");
        assert_ne!(dir, PathBuf::new(), "must not be the default path");
        let text = dir.to_string_lossy().into_owned();
        assert!(text.contains("uvo-fuzz-storage-"), "prefix missing: {text}");
        assert!(
            text.contains(&std::process::id().to_string()),
            "process id missing: {text}"
        );
        // Two inputs differ (kills `^=` -> `|=`, which folds {0x00, 0x01}).
        assert_ne!(scratch_dir(&[0x00]), scratch_dir(&[0x01]));
        // The exact path pins the whole hash chain.
        assert_eq!(
            dir,
            std::env::temp_dir().join(format!(
                "uvo-fuzz-storage-{}-{:016x}",
                std::process::id(),
                fnv1a(&[0x01, 0x02])
            ))
        );
    }
}
