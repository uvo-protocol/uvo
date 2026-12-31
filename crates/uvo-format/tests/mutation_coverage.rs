//! Mutation-coverage tests for the canonical codec.
//!
//! `cargo mutants` found the codec's boundary and rejection logic only partly
//! pinned. This file asserts the EXACT bytes at every header boundary and every
//! documented rejection, so a weakened comparison is caught. Each test names the
//! mutant or rule it pins.

use std::collections::{BTreeMap, BTreeSet};

use uvo_format::{
    decode_value, from_canonical, hex_encode, to_canonical, CborValue, Decoder, Encoder, MapReader,
    MAX_BYTES, MAX_ITEMS,
};
use uvo_types::{Hash32, Quantity, UvoError};

fn enc_uint(value: u64) -> Vec<u8> {
    let mut e = Encoder::new();
    e.uint(value);
    e.into_bytes()
}

fn dec_uint(bytes: &[u8]) -> Result<u64, UvoError> {
    Decoder::new(bytes).uint()
}

/// Kills the `write_head` boundary mutants (`< 24`, `<= u8::MAX`, `<= u16::MAX`,
/// `<= u32::MAX`): the shortest form changes at exactly 24, 256, 65536 and
/// 2^32.
#[test]
fn the_uint_header_boundaries_are_exact() {
    assert_eq!(enc_uint(0), vec![0x00]);
    assert_eq!(enc_uint(23), vec![0x17]);
    assert_eq!(enc_uint(24), vec![0x18, 0x18]);
    assert_eq!(enc_uint(255), vec![0x18, 0xff]);
    assert_eq!(enc_uint(256), vec![0x19, 0x01, 0x00]);
    assert_eq!(enc_uint(65535), vec![0x19, 0xff, 0xff]);
    assert_eq!(enc_uint(65536), vec![0x1a, 0x00, 0x01, 0x00, 0x00]);
    assert_eq!(enc_uint(4294967295), vec![0x1a, 0xff, 0xff, 0xff, 0xff]);
    assert_eq!(
        enc_uint(4294967296),
        vec![0x1b, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        enc_uint(u64::MAX),
        vec![0x1b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]
    );
}

/// Every uint header round-trips, so the reader and writer agree at the
/// boundaries.
#[test]
fn every_uint_header_round_trips() {
    for value in [
        0u64,
        1,
        23,
        24,
        255,
        256,
        65535,
        65536,
        4294967295,
        4294967296,
        u64::MAX,
    ] {
        assert_eq!(dec_uint(&enc_uint(value)).unwrap(), value);
    }
}

/// Kills the `u128` encode mutants: a value in `u64` uses a plain integer, a
/// larger value uses tag-2 with no leading zeros.
#[test]
fn u128_uses_a_bignum_only_above_u64() {
    let mut e = Encoder::new();
    e.u128(u64::MAX as u128);
    assert_eq!(
        e.into_bytes(),
        enc_uint(u64::MAX),
        "u64::MAX is a plain integer"
    );

    let mut e = Encoder::new();
    e.u128(u64::MAX as u128 + 1);
    // tag 2, byte string of NINE bytes: 2^64 is `0x01` then eight zero bytes,
    // and the leading zero bytes of the 16-byte form are stripped.
    assert_eq!(
        e.into_bytes(),
        vec![0xc2, 0x49, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
    );

    let mut e = Encoder::new();
    e.u128(u128::MAX);
    assert_eq!(
        e.into_bytes(),
        vec![
            0xc2, 0x50, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xff, 0xff
        ]
    );

    // Round-trips at the edge.
    for value in [0u128, 1, u64::MAX as u128, u64::MAX as u128 + 1, u128::MAX] {
        let mut e = Encoder::new();
        e.u128(value);
        assert_eq!(Decoder::new(&e.into_bytes()).u128().unwrap(), value);
    }
}

/// Kills the non-shortest-form mutants in `read_head`: a value encoded with a
/// wider header than necessary is refused, at every width.
#[test]
fn non_shortest_integers_are_refused() {
    assert_eq!(
        dec_uint(&[0x18, 0x00]),
        Err(UvoError::NonCanonical("non-shortest integer encoding"))
    );
    assert_eq!(
        dec_uint(&[0x18, 0x17]),
        Err(UvoError::NonCanonical("non-shortest integer encoding"))
    );
    assert_eq!(
        dec_uint(&[0x19, 0x00, 0xff]),
        Err(UvoError::NonCanonical("non-shortest integer encoding"))
    );
    assert_eq!(
        dec_uint(&[0x1a, 0x00, 0x00, 0xff, 0xff]),
        Err(UvoError::NonCanonical("non-shortest integer encoding"))
    );
    assert_eq!(
        dec_uint(&[0x1b, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff]),
        Err(UvoError::NonCanonical("non-shortest integer encoding"))
    );
}

/// Kills the indefinite-length and reserved-additional-information mutants.
#[test]
fn indefinite_items_and_reserved_headers_are_refused() {
    assert_eq!(
        dec_uint(&[0x1f]),
        Err(UvoError::NonCanonical("indefinite-length item"))
    );
    assert_eq!(
        dec_uint(&[0x1c]),
        Err(UvoError::Malformed("reserved additional information"))
    );
    assert_eq!(
        dec_uint(&[0x1d]),
        Err(UvoError::Malformed("reserved additional information"))
    );
    assert_eq!(
        dec_uint(&[0x1e]),
        Err(UvoError::Malformed("reserved additional information"))
    );
}

/// Kills the `u128` decode mutants: each bignum rule is enforced.
#[test]
fn the_bignum_rules_are_enforced() {
    let u128 = |bytes: &[u8]| Decoder::new(bytes).u128();
    // A plain integer is accepted.
    assert_eq!(u128(&[0x00]).unwrap(), 0);
    // Tag 2 with an empty byte string: the zero bignum must be a plain integer.
    assert_eq!(
        u128(&[0xc2, 0x40]),
        Err(UvoError::NonCanonical(
            "zero bignum must be a plain integer"
        ))
    );
    // A leading zero byte is refused.
    assert_eq!(
        u128(&[0xc2, 0x49, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]),
        Err(UvoError::NonCanonical("bignum with a leading zero byte"))
    );
    // More than 16 bytes exceeds 128 bits.
    let mut seventeen = vec![0xc2, 0x51, 0x01];
    seventeen.extend_from_slice(&[0u8; 16]); // 1 + 16 = the 17 bytes the header claims
    assert_eq!(
        u128(&seventeen),
        Err(UvoError::Malformed("quantity exceeds 128 bits"))
    );
    // A leading zero byte is refused before the length/value checks.
    assert_eq!(
        u128(&[0xc2, 0x48, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff]),
        Err(UvoError::NonCanonical("bignum with a leading zero byte"))
    );
    // A bignum whose value fits in u64 is non-canonical (8 bytes, no leading zero).
    assert_eq!(
        u128(&[0xc2, 0x48, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]),
        Err(UvoError::NonCanonical(
            "bignum used for a value that fits in u64"
        ))
    );
    // A tag that is not 2 is refused.
    assert_eq!(
        u128(&[0xc3, 0x40]),
        Err(UvoError::Malformed(
            "only tag 2 (positive bignum) is allowed"
        ))
    );
}

/// Kills the size-limit mutants: a header that claims more than the limit is
/// refused before any body is read.
#[test]
fn the_size_limits_are_enforced() {
    // Byte string claiming MAX_BYTES + 1.
    let len = (MAX_BYTES + 1) as u32;
    let mut bytes = vec![0x5a];
    bytes.extend_from_slice(&len.to_be_bytes());
    assert_eq!(
        Decoder::new(&bytes).bytes(),
        Err(UvoError::Malformed("byte string exceeds the size limit"))
    );
    // Text string claiming MAX_BYTES + 1.
    let mut bytes = vec![0x7a];
    bytes.extend_from_slice(&len.to_be_bytes());
    assert_eq!(
        Decoder::new(&bytes).text(),
        Err(UvoError::Malformed("text string exceeds the size limit"))
    );
    // Array claiming MAX_ITEMS + 1.
    let items = (MAX_ITEMS + 1) as u32;
    let mut bytes = vec![0x9a];
    bytes.extend_from_slice(&items.to_be_bytes());
    assert_eq!(
        Decoder::new(&bytes).array(),
        Err(UvoError::Malformed("array exceeds the item limit"))
    );
    // Map claiming MAX_ITEMS + 1.
    let mut bytes = vec![0xba];
    bytes.extend_from_slice(&items.to_be_bytes());
    assert_eq!(
        Decoder::new(&bytes).map(),
        Err(UvoError::Malformed("map exceeds the pair limit"))
    );
    // Exactly at the limit the header is accepted (the body is then wanted).
    let at_limit = MAX_ITEMS as u32;
    let mut bytes = vec![0x9a];
    bytes.extend_from_slice(&at_limit.to_be_bytes());
    assert_eq!(Decoder::new(&bytes).array().unwrap(), MAX_ITEMS);
}

/// Kills the `bool`/`null`/`peek_null` mutants.
#[test]
fn bool_and_null_are_exact() {
    assert!(!Decoder::new(&[0xf4]).bool().unwrap());
    assert!(Decoder::new(&[0xf5]).bool().unwrap());
    assert_eq!(
        Decoder::new(&[0xf6]).bool(),
        Err(UvoError::Malformed("expected a boolean"))
    );
    assert!(Decoder::new(&[0xf6]).null().is_ok());
    assert_eq!(
        Decoder::new(&[0xf5]).null(),
        Err(UvoError::Malformed("expected null"))
    );
    assert!(Decoder::new(&[0xf6]).peek_null());
    assert!(!Decoder::new(&[0xf5]).peek_null());
    // Booleans round-trip both ways.
    assert_eq!(to_canonical(&true), vec![0xf5]);
    assert_eq!(to_canonical(&false), vec![0xf4]);
    assert!(from_canonical::<bool>(&[0xf5]).unwrap());
}

/// Kills the `MapReader::key` mutants: keys must be strictly ascending.
#[test]
fn map_keys_must_be_strictly_ascending() {
    // keys 1, 2 -> fine.
    let mut d = Decoder::new(&[0x01, 0x02]);
    let mut r = MapReader::begin(&mut d, 2).unwrap();
    assert_eq!(r.key(&mut d).unwrap(), Some(1));
    assert_eq!(r.key(&mut d).unwrap(), Some(2));
    assert_eq!(r.key(&mut d).unwrap(), None);
    assert!(r.done());
    r.finish().unwrap();

    // keys 1, 1 -> repeated.
    let mut d = Decoder::new(&[0x01, 0x01]);
    let mut r = MapReader::begin(&mut d, 2).unwrap();
    assert_eq!(r.key(&mut d).unwrap(), Some(1));
    assert_eq!(
        r.key(&mut d),
        Err(UvoError::NonCanonical(
            "map keys are not strictly ascending"
        ))
    );

    // keys 2, 1 -> descending.
    let mut d = Decoder::new(&[0x02, 0x01]);
    let mut r = MapReader::begin(&mut d, 2).unwrap();
    assert_eq!(r.key(&mut d).unwrap(), Some(2));
    assert_eq!(
        r.key(&mut d),
        Err(UvoError::NonCanonical(
            "map keys are not strictly ascending"
        ))
    );

    // finish() refuses an early end.
    let mut d = Decoder::new(&[0x01]);
    let r = MapReader::begin(&mut d, 2).unwrap();
    assert_eq!(
        r.finish(),
        Err(UvoError::Malformed("map ended before its declared length"))
    );
}

/// Kills the `finish` mutant: trailing bytes after the top-level value are
/// non-canonical.
#[test]
fn trailing_bytes_are_refused() {
    assert_eq!(
        from_canonical::<u64>(&[0x01, 0x02]),
        Err(UvoError::NonCanonical(
            "trailing bytes after the top-level value"
        ))
    );
    assert_eq!(from_canonical::<u64>(&[0x01]).unwrap(), 1);
}

/// Kills the `Hash32` decode length mutant: a byte string that is not exactly
/// 32 bytes is refused.
#[test]
fn hash32_decode_requires_exactly_32_bytes() {
    let good = to_canonical(&Hash32::from_bytes([7u8; 32]));
    assert_eq!(
        from_canonical::<Hash32>(&good).unwrap(),
        Hash32::from_bytes([7u8; 32])
    );
    // 31 bytes.
    let mut short = vec![0x58, 31];
    short.extend_from_slice(&[7u8; 31]);
    assert_eq!(
        from_canonical::<Hash32>(&short),
        Err(UvoError::InvalidLength {
            expected: 32,
            actual: 31
        })
    );
}

/// Kills the collection-size and ordering mutants for the derived impls: empty
/// and multi-entry vectors, sets and maps round-trip.
#[test]
fn collections_round_trip() {
    let empty: Vec<u64> = Vec::new();
    assert_eq!(to_canonical(&empty), vec![0x80]);
    assert_eq!(
        from_canonical::<Vec<u64>>(&to_canonical(&empty)).unwrap(),
        empty
    );

    let values = vec![1u64, 24, 256];
    assert_eq!(
        from_canonical::<Vec<u64>>(&to_canonical(&values)).unwrap(),
        values
    );

    let options: Vec<Option<u64>> = vec![Some(1), None, Some(u64::MAX)];
    assert_eq!(
        from_canonical::<Vec<Option<u64>>>(&to_canonical(&options)).unwrap(),
        options
    );

    let quantity = Quantity::new(u128::MAX);
    assert_eq!(
        from_canonical::<Quantity>(&to_canonical(&quantity)).unwrap(),
        quantity
    );
}

/// Kills the `Decoder::is_empty` mutants (`-> true`, `-> false`, `>= -> <`) and
/// pins `position`: emptiness flips exactly when the last byte is consumed.
#[test]
fn decoder_emptiness_and_position_are_exact() {
    let mut d = Decoder::new(&[0x01]);
    assert_eq!(d.position(), 0);
    assert!(!d.is_empty());
    assert_eq!(d.uint().unwrap(), 1);
    assert_eq!(d.position(), 1);
    assert!(d.is_empty());
    assert!(Decoder::new(&[]).is_empty());
    assert!(!Decoder::new(&[0x00]).is_empty());
    // `raw_slice` borrows the consumed range; out-of-range asks give an empty
    // slice rather than a panic.
    let d = Decoder::new(&[0x0a, 0x0b]);
    assert_eq!(d.raw_slice(0, 2), &[0x0a, 0x0b]);
    assert_eq!(d.raw_slice(0, 5), &[]);
}

/// Kills the `>` -> `>=` size-limit mutants: a length of exactly `MAX_BYTES`
/// (byte and text string) or exactly `MAX_ITEMS` (a map header) is accepted.
#[test]
fn the_size_limits_accept_the_limit_exactly() {
    // A byte string of exactly MAX_BYTES is accepted and returned whole.
    let mut bytes = vec![0x5a];
    bytes.extend_from_slice(&(MAX_BYTES as u32).to_be_bytes());
    bytes.resize(bytes.len() + MAX_BYTES as usize, 0x00);
    assert_eq!(
        Decoder::new(&bytes).bytes().unwrap().len() as u64,
        MAX_BYTES
    );

    // A text string of exactly MAX_BYTES ASCII bytes is accepted.
    let mut text = vec![0x7a];
    text.extend_from_slice(&(MAX_BYTES as u32).to_be_bytes());
    text.resize(text.len() + MAX_BYTES as usize, b'a');
    assert_eq!(Decoder::new(&text).text().unwrap().len() as u64, MAX_BYTES);

    // A map declaring exactly MAX_ITEMS pairs is accepted.
    let mut map = vec![0xba];
    map.extend_from_slice(&(MAX_ITEMS as u32).to_be_bytes());
    assert_eq!(Decoder::new(&map).map().unwrap(), MAX_ITEMS);
}

/// Kills `MapReader::done -> true`: `done` is false until every declared pair
/// has been read.
#[test]
fn map_reader_reports_remaining_pairs() {
    let mut d = Decoder::new(&[0x01, 0x02]);
    let mut r = MapReader::begin(&mut d, 2).unwrap();
    assert!(!r.done());
    assert_eq!(r.key(&mut d).unwrap(), Some(1));
    assert!(!r.done());
    assert_eq!(r.key(&mut d).unwrap(), Some(2));
    assert!(r.done());
    assert_eq!(r.key(&mut d).unwrap(), None);
    // A zero-length map is done immediately.
    let mut d = Decoder::new(&[]);
    assert!(MapReader::begin(&mut d, 0).unwrap().done());
}

/// Kills the `String`/slice/set/map codec mutants: each encodes its real
/// contents and decodes them back.
#[test]
fn string_slice_set_and_map_codecs_round_trip() {
    let text = String::from("uvo");
    assert_eq!(to_canonical(&text), vec![0x63, b'u', b'v', b'o']);
    assert_eq!(
        from_canonical::<String>(&to_canonical(&text)).unwrap(),
        text
    );
    assert_eq!(from_canonical::<String>(&[0x60]).unwrap(), "");
    assert_eq!(to_canonical(&String::new()), vec![0x60]);

    // The unsized slice impl encodes the array header and every item.
    assert_eq!(
        to_canonical::<[u64]>(&[1u64, 2, 3]),
        vec![0x83, 0x01, 0x02, 0x03]
    );

    let set: BTreeSet<u64> = [3u64, 1, 2].into_iter().collect();
    assert_eq!(to_canonical(&set), vec![0x83, 0x01, 0x02, 0x03]);
    assert_eq!(
        from_canonical::<BTreeSet<u64>>(&to_canonical(&set)).unwrap(),
        set
    );
    let empty_set: BTreeSet<u64> = BTreeSet::new();
    assert_eq!(to_canonical(&empty_set), vec![0x80]);
    assert_eq!(from_canonical::<BTreeSet<u64>>(&[0x80]).unwrap(), empty_set);

    let mut map: BTreeMap<u64, u64> = BTreeMap::new();
    map.insert(1, 10);
    map.insert(2, 20);
    let encoded = to_canonical(&map);
    assert_eq!(encoded, vec![0xa2, 0x01, 0x0a, 0x02, 0x14]);
    assert_eq!(from_canonical::<BTreeMap<u64, u64>>(&encoded).unwrap(), map);
    let empty_map: BTreeMap<u64, u64> = BTreeMap::new();
    assert_eq!(to_canonical(&empty_map), vec![0xa0]);
    assert_eq!(
        from_canonical::<BTreeMap<u64, u64>>(&[0xa0]).unwrap(),
        empty_map
    );
}

/// Kills the key-ordering mutants in the generic `BTreeMap` decoder (and the
/// `decoder_input` mutants it depends on): a descending or repeated key is
/// non-canonical.
#[test]
fn non_ascending_map_keys_are_refused() {
    // keys 2, 1 -> descending.
    assert_eq!(
        from_canonical::<BTreeMap<u64, u64>>(&[0xa2, 0x02, 0x00, 0x01, 0x00]),
        Err(UvoError::NonCanonical(
            "map keys are not strictly ascending"
        ))
    );
    // keys 1, 1 -> repeated.
    assert_eq!(
        from_canonical::<BTreeMap<u64, u64>>(&[0xa2, 0x01, 0x00, 0x01, 0x00]),
        Err(UvoError::NonCanonical(
            "map keys are not strictly ascending"
        ))
    );
    // keys 1, 2 -> ascending, accepted.
    assert_eq!(
        from_canonical::<BTreeMap<u64, u64>>(&[0xa2, 0x01, 0x00, 0x02, 0x00]).unwrap(),
        BTreeMap::from([(1, 0), (2, 0)])
    );
}

/// Kills the `hex_encode -> String::new()` / `-> "xyzzy"` mutants.
#[test]
fn hex_encode_is_exact() {
    assert_eq!(hex_encode(&[]), "");
    assert_eq!(hex_encode(&[0x00]), "00");
    assert_eq!(hex_encode(&[0x0f, 0xa0, 0xff]), "0fa0ff");
    assert_eq!(hex_encode(&[0xde, 0xad, 0xbe, 0xef]), "deadbeef");
}

/// Kills the `delete match arm 0xf6` mutant in `decode_value_inner`: null and
/// every other simple value are parsed, and each value re-encodes to its bytes.
#[test]
fn cbor_values_are_decoded() {
    assert_eq!(decode_value(&[0x00]).unwrap(), CborValue::Uint(0));
    assert_eq!(
        decode_value(&[0x41, 0x01]).unwrap(),
        CborValue::Bytes(vec![0x01])
    );
    assert_eq!(
        decode_value(&[0x61, b'z']).unwrap(),
        CborValue::Text("z".into())
    );
    assert_eq!(decode_value(&[0xf4]).unwrap(), CborValue::Bool(false));
    assert_eq!(decode_value(&[0xf5]).unwrap(), CborValue::Bool(true));
    assert_eq!(decode_value(&[0xf6]).unwrap(), CborValue::Null);
    assert_eq!(decode_value(&[0x80]).unwrap(), CborValue::Array(vec![]));
    assert_eq!(
        decode_value(&[0xa1, 0x01, 0x02]).unwrap(),
        CborValue::Map(vec![(CborValue::Uint(1), CborValue::Uint(2))])
    );
    for bytes in [
        vec![0x00],
        vec![0x41, 0x01],
        vec![0x61, b'z'],
        vec![0xf4],
        vec![0xf5],
        vec![0xf6],
        vec![0x80],
        vec![0xa1, 0x01, 0x02],
    ] {
        assert_eq!(to_canonical(&decode_value(&bytes).unwrap()), bytes);
    }
}
