//! Mutation-coverage tests for the core primitives.
//!
//! The unit tests in `src/lib.rs` cover the round-trips (hex, overflow) but
//! never assert the *values* the accessors return, so `cargo mutants` showed
//! that `as_bytes`, `is_zero`, `value`, `Display` and `Debug` could all be
//! replaced by a constant and the suite still passed. Each test below names the
//! mutant it kills. Verified with, for example:
//!
//!     node scripts/check-mutants.mjs -p uvo-types -F "replace Quantity::value -> u128 with 0"

use uvo_types::{Hash32, Quantity, HASH_LEN};

/// Kills `replace Hash32::as_bytes -> &[u8; HASH_LEN] with Box::leak(...)`
/// (two mutants: the all-zero and the all-one array). The bytes must be the
/// bytes the hash was built from, not a constant.
#[test]
fn hash32_as_bytes_returns_the_real_bytes() {
    let mut raw = [0u8; HASH_LEN];
    for (i, byte) in raw.iter_mut().enumerate() {
        *byte = i as u8;
    }
    let hash = Hash32::from_bytes(raw);
    assert_eq!(hash.as_bytes(), &raw);
}

/// Kills `replace Hash32::is_zero -> bool with true|false` and
/// `replace == with != in Hash32::is_zero`: the all-zero hash is zero, every
/// other hash is not.
#[test]
fn hash32_is_zero_only_for_the_all_zero_hash() {
    assert!(Hash32::ZERO.is_zero());
    assert!(Hash32::from_bytes([0u8; HASH_LEN]).is_zero());
    assert!(!Hash32::from_bytes([1u8; HASH_LEN]).is_zero());
}

/// Kills `replace <impl Display for Hash32>::fmt with Ok(Default::default())`:
/// the rendered hash is its lower-case hex, and the length is fixed.
#[test]
fn hash32_display_is_the_lower_case_hex() {
    let text = Hash32::from_bytes([0xab; HASH_LEN]).to_string();
    assert_eq!(text, "ab".repeat(HASH_LEN));
    assert_eq!(text.len(), 2 * HASH_LEN);
    assert!(text
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
}

/// Kills `replace <impl Debug for Hash32>::fmt with Ok(Default::default())`:
/// the debug form is `Hash32(<first 16 hex chars>)`.
#[test]
fn hash32_debug_names_the_type_and_truncates_the_hex() {
    let text = format!("{:?}", Hash32::from_bytes([0xab; HASH_LEN]));
    assert_eq!(text, format!("Hash32({})", "ab".repeat(8)));
}

/// Kills `replace Quantity::value -> u128 with 0|1`: `value` must return the
/// exact integer, including the extremes.
#[test]
fn quantity_value_returns_the_exact_integer() {
    assert_eq!(Quantity::new(5).value(), 5);
    assert_eq!(Quantity::ZERO.value(), 0);
    assert_eq!(Quantity::new(u128::MAX).value(), u128::MAX);
}

/// Kills `replace Quantity::is_zero -> bool with true|false` and
/// `replace == with != in Quantity::is_zero`.
#[test]
fn quantity_is_zero_only_for_zero() {
    assert!(Quantity::ZERO.is_zero());
    assert!(Quantity::new(0).is_zero());
    assert!(!Quantity::new(1).is_zero());
    assert!(!Quantity::new(u128::MAX).is_zero());
}

/// Kills `replace <impl Display for Quantity>::fmt with Ok(Default::default())`.
#[test]
fn quantity_display_is_the_decimal_integer() {
    assert_eq!(Quantity::new(0).to_string(), "0");
    assert_eq!(Quantity::new(42).to_string(), "42");
    assert_eq!(Quantity::new(u128::MAX).to_string(), u128::MAX.to_string());
}

/// Kills `replace <impl Debug for Quantity>::fmt with Ok(Default::default())`.
#[test]
fn quantity_debug_names_the_type() {
    assert_eq!(format!("{:?}", Quantity::new(7)), "Quantity(7)");
}
