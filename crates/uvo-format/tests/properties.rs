//! Property tests for the canonical codec.
//!
//! These are the tests the "a single-byte mutation of the canonical encoding
//! breaks a property test" requirement rests on. They are written so that a
//! codec that silently accepted a second encoding of one value would fail:
//!
//! * `roundtrip_is_exact` — encode then decode returns the same value, and
//!   re-encoding the decoded value reproduces the identical bytes.
//! * `single_byte_mutation_is_never_the_same_value` — flip any one byte of the
//!   canonical encoding; a strict decoder must either refuse it or produce a
//!   *different* value. A lax decoder that normalised input would fail this.
//! * `non_canonical_ints_are_refused` — the classic malleability vectors.

use proptest::prelude::*;
use uvo_format::{decode_value, from_canonical, to_canonical, CborValue};

fn node_strategy() -> impl Strategy<Value = CborValue> {
    let leaf = prop_oneof![
        (0u128..1u128 << 70).prop_map(CborValue::Uint),
        any::<bool>().prop_map(CborValue::Bool),
        ".{0,16}".prop_map(CborValue::Text),
        prop::collection::vec(any::<u8>(), 0..16).prop_map(CborValue::Bytes),
    ];
    leaf.prop_recursive(4, 32, 8, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..6).prop_map(CborValue::Array),
            prop::collection::vec((inner.clone(), inner), 0..6).prop_map(|pairs| {
                // Canonical maps need ascending, unique encoded keys; sort by a
                // stable encoding of the key so the value itself is canonical.
                let mut pairs: Vec<(CborValue, CborValue)> = pairs;
                for (key, _) in pairs.iter_mut() {
                    // Keep only small integer keys so ordering is trivial and
                    // unique; a map of other key types is exercised elsewhere.
                    if !matches!(key, CborValue::Uint(_)) {
                        *key = CborValue::Uint(0);
                    }
                }
                pairs.sort_by_key(|(key, _)| match key {
                    CborValue::Uint(v) => *v,
                    _ => 0,
                });
                pairs.dedup_by_key(|(key, _)| match key {
                    CborValue::Uint(v) => *v,
                    _ => 0,
                });
                CborValue::Map(pairs)
            }),
        ]
    })
}

proptest! {
    #[test]
    fn roundtrip_is_exact(value in node_strategy()) {
        let bytes = to_canonical(&value);
        let decoded: CborValue = from_canonical(&bytes).expect("canonical bytes must decode");
        prop_assert_eq!(&decoded, &value);
        prop_assert_eq!(to_canonical(&decoded), bytes);
    }

    #[test]
    fn single_byte_mutation_is_never_the_same_value(value in node_strategy()) {
        let bytes = to_canonical(&value);
        for index in 0..bytes.len() {
            let mut mutated = bytes.clone();
            mutated[index] ^= 0x01;
            // A strict decoder refuses the mutation, or it decodes to something
            // different. Either way it can never silently equal the original.
            if let Ok(decoded) = from_canonical::<CborValue>(&mutated) {
                prop_assert_ne!(&decoded, &value, "mutation at byte {} was silently accepted", index);
            }
        }
    }

    #[test]
    fn value_decoder_agrees_with_typed_decoder(value in node_strategy()) {
        let bytes = to_canonical(&value);
        let generic = decode_value(&bytes).expect("generic decoder must accept canonical bytes");
        prop_assert_eq!(generic, value);
    }
}

#[test]
fn non_canonical_integers_are_refused() {
    // 24 written with a one-byte argument, then 255 with two bytes.
    assert!(from_canonical::<u64>(&[0x18, 0x00]).is_err());
    assert!(from_canonical::<u64>(&[0x19, 0x00, 0xff]).is_err());
}

#[test]
fn a_bignum_for_a_small_value_is_refused() {
    assert!(decode_value(&[0xc2, 0x41, 0x01]).is_err());
}

#[test]
fn trailing_bytes_are_refused() {
    let bytes = to_canonical(&42u64);
    let mut with_trailer = bytes.clone();
    with_trailer.push(0x00);
    assert!(from_canonical::<u64>(&with_trailer).is_err());
}
