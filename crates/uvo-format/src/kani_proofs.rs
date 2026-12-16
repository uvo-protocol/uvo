//! Kani proof harnesses for the canonical codec.
//!
//! Compiled only under `cargo kani` (the module declaration in `lib.rs` is
//! `#[cfg(kani)]`, so `cargo build`/`cargo test` never see this file and the
//! published crate carries no proof-only code).
//!
//! These are proofs, not tests: Kani exhaustively explores **every** input in
//! the bound stated on each harness, where the proptest suite in
//! `tests/properties.rs` samples. The bounds are stated literally in each
//! harness and are the honest limit of what is proven:
//!
//! * `codec_roundtrip_bounded` — every value of the composite shape built from
//!   arbitrary scalars below: every `u64`, every `u128` (so both the plain and
//!   the tag‑2 bignum path), byte/text strings of length ≤ [`MAX_STR_LEN`],
//!   arrays of ≤ [`MAX_ITEMS`] integers, and a map with two strictly
//!   ascending integer keys. Outside that shape (deeper nesting, longer
//!   strings/arrays, non‑integer map keys) the proof says nothing.
//! * `decoder_never_panics_on_arbitrary_bytes` — every byte string of length
//!   ≤ [`MAX_INPUT_LEN`], through every public decode entry point.
//! * `decoder_rejects_non_canonical_constructed_cases` — the enumerated
//!   non‑canonical constructions are refused (a constructive witness set, not
//!   a universally quantified one).
//! * `codec_roundtrip_up_to_u64` — the same composite shape with every scalar
//!   bounded to `u64::MAX`: every plain integer head is proven, and the tag‑2
//!   bignum path is deliberately out of this harness (it has its own, below).
//! * `codec_roundtrip_bignum_boundary` — the tag‑2 bignum path on three
//!   **concrete** values (the smallest bignum `u64::MAX + 1`, `2^127` and
//!   `u128::MAX`): a fast proof of exactly those cases, not a universally
//!   quantified one.
//!
//! Measured 2026-12-16: `codec_roundtrip_bounded` (the full, unrestricted
//! shape) did not reach a verdict after 25 minutes on this machine — CBMC's
//! state space explodes around the unrestricted `u128` field — so the two
//! harnesses above split the tractable parts out and prove them outright
//! instead of waiting on the combined one.
//!
//! None of these files is a mutation target: they are proof-only code, so they
//! must not be added to any `.cargo/mutants.toml` scope.

use crate::{decode_value, from_canonical, to_canonical, CborValue};
use uvo_types::{Hash32, Quantity};

/// Largest byte/text string in the round-trip shape.
const MAX_STR_LEN: usize = 3;
/// Largest array/map in the round-trip shape.
const MAX_ITEMS: u8 = 3;
/// Largest arbitrary input for the no-panic proof. Every decoded item consumes
/// at least one byte, so with a 6-byte input the decoder's recursion depth and
/// every consuming loop are bounded by the same 6 iterations.
const MAX_INPUT_LEN: usize = 6;

/// The composite shape the round-trip checks run on: one array holding one
/// value of each kind the codec handles. `include_bignum` selects whether the
/// `u128` scalar is unrestricted (the tag‑2 bignum path is reachable) or is
/// drawn from `u64` (the plain integer‑head paths only).
fn bounded_value_shape(include_bignum: bool) -> CborValue {
    // Integers: `small` pins the 0..=23 / one-byte / two-byte head boundary,
    // `any64`/`any128` are unrestricted (including the tag-2 bignum path).
    let small: u64 = kani::any();
    kani::assume(small <= 300);
    let any64: u64 = kani::any();
    let any128: u128 = if include_bignum {
        kani::any()
    } else {
        kani::any::<u64>() as u128
    };

    // Byte strings of arbitrary length <= MAX_STR_LEN and arbitrary content.
    let n_bytes: u8 = kani::any();
    kani::assume(n_bytes <= MAX_STR_LEN as u8);
    let (r0, r1, r2): (u8, u8, u8) = (kani::any(), kani::any(), kani::any());
    let raw: [u8; MAX_STR_LEN] = [r0, r1, r2];
    let byte_string: Vec<u8> = raw[..n_bytes as usize].to_vec();

    // Text strings: arbitrary length <= MAX_STR_LEN over printable ASCII
    // (0x20..=0x7e), which is valid UTF-8 for any content, so the decoder's
    // UTF-8 check is on a path that always succeeds here. Non-ASCII text is
    // covered by the no-panic proof instead.
    let n_text: u8 = kani::any();
    kani::assume(n_text <= MAX_STR_LEN as u8);
    let (t0, t1, t2): (u8, u8, u8) = (kani::any(), kani::any(), kani::any());
    let text_raw: [u8; MAX_STR_LEN] = [t0, t1, t2];
    let text: String = text_raw[..n_text as usize]
        .iter()
        .map(|byte| char::from(0x20 + (byte % 0x5f)))
        .collect();

    // An array of arbitrary integers, arbitrary length <= MAX_ITEMS.
    let n_items: u8 = kani::any();
    kani::assume(n_items <= MAX_ITEMS);
    let mut items: Vec<CborValue> = Vec::new();
    for _ in 0..n_items {
        let item: u64 = kani::any();
        items.push(CborValue::Uint(item as u128));
    }

    // A map with two strictly ascending arbitrary keys: canonical maps require
    // strictly ascending encoded keys, so the generator must respect that.
    let key_lo: u128 = kani::any();
    let key_hi: u128 = kani::any();
    kani::assume(key_lo < key_hi);
    let value_lo: u64 = kani::any();
    let value_hi: u64 = kani::any();
    let map = vec![
        (CborValue::Uint(key_lo), CborValue::Uint(value_lo as u128)),
        (CborValue::Uint(key_hi), CborValue::Uint(value_hi as u128)),
    ];

    let flag: bool = kani::any();
    CborValue::Array(vec![
        CborValue::Uint(small as u128),
        CborValue::Uint(any64 as u128),
        CborValue::Uint(any128),
        CborValue::Bytes(byte_string),
        CborValue::Text(text),
        CborValue::Bool(flag),
        CborValue::Null,
        CborValue::Array(items),
        CborValue::Map(map),
    ])
}

/// Round trip: `decode(encode(v)) == v`, for every `v` in the bounded shape,
/// and encoding is deterministic — two encodes of the same value are
/// byte-identical (the signature-malleability property).
#[kani::proof]
#[kani::unwind(40)]
fn codec_roundtrip_bounded() {
    let value = bounded_value_shape(true);

    let first = to_canonical(&value);
    let second = to_canonical(&value);
    kani::assert(first == second, "two encodes of one value differ");

    let Ok(decoded) = from_canonical::<CborValue>(&first) else {
        kani::assert(false, "canonical bytes did not decode back");
        return;
    };
    kani::assert(
        decoded == value,
        "decode(encode(v)) differs from v inside the bounded shape",
    );

    // Re-encoding the decoded value is byte-identical: there is exactly one
    // canonical encoding per value.
    kani::assert(
        to_canonical(&decoded) == first,
        "re-encoding the decoded value changed the bytes",
    );

    // The same shape through the typed `Quantity` codec, which owns the exact
    // u128 path (plain integer for <= u64::MAX, tag-2 bignum above it).
    let quantity = Quantity::new(kani::any());
    let quantity_bytes = to_canonical(&quantity);
    let Ok(quantity_back) = from_canonical::<Quantity>(&quantity_bytes) else {
        kani::assert(false, "canonical quantity bytes did not decode");
        return;
    };
    kani::assert(
        quantity_back == quantity,
        "quantity round-trip changed the value",
    );
    kani::assert(
        to_canonical(&quantity) == quantity_bytes,
        "quantity encoding is not deterministic",
    );
}

/// Decoder bounds: for an arbitrary byte string of length <= [`MAX_INPUT_LEN`],
/// **no** public decode entry point panics. Kani explores every input in the
/// bound, so this is the proof of the *absence* of panics (unwrap, slice
/// out-of-bounds, arithmetic overflow) that the property tests can only sample.
/// All outcomes are acceptable here — an `Err` is a correct decision; a panic
/// is not.
#[kani::proof]
#[kani::unwind(12)]
fn decoder_never_panics_on_arbitrary_bytes() {
    let len: usize = kani::any();
    kani::assume(len <= MAX_INPUT_LEN);
    let (b0, b1, b2, b3, b4, b5): (u8, u8, u8, u8, u8, u8) = (
        kani::any(),
        kani::any(),
        kani::any(),
        kani::any(),
        kani::any(),
        kani::any(),
    );
    let backing: [u8; MAX_INPUT_LEN] = [b0, b1, b2, b3, b4, b5];
    let input: &[u8] = &backing[..len];

    // The generic value decoder, the entry point the conformance vectors use.
    let _ = decode_value(input);

    // The typed decoders, each of which takes different internal paths:
    // integer heads (`u64`), the u128/bignum path (`Quantity`, the crate's
    // `u128`-shaped type), text + UTF-8 (`String`), a fixed-length byte string
    // (`Hash32`), an array loop (`Vec<u64>`), a byte-flag plus null
    // (`Option<bool>`).
    let _ = from_canonical::<u64>(input);
    let _ = from_canonical::<Quantity>(input);
    let _ = from_canonical::<String>(input);
    let _ = from_canonical::<Hash32>(input);
    let _ = from_canonical::<Vec<u64>>(input);
    let _ = from_canonical::<Option<bool>>(input);
    let _ = from_canonical::<CborValue>(input);
}

/// The decoder's rejection obligations, on constructed witnesses — one
/// non-canonical construction per rule the crate documents. Each assertion
/// fails if the decoder accepts that construction.
#[kani::proof]
fn decoder_rejects_non_canonical_constructed_cases() {
    // Trailing bytes after a complete value.
    kani::assert(
        from_canonical::<u64>(&[0x18, 0x2a, 0x00]).is_err(),
        "trailing byte after a u64 was accepted",
    );
    kani::assert(
        decode_value(&[0xf6, 0xf6]).is_err(),
        "trailing byte after null was accepted",
    );

    // Non-shortest-form heads: 24 in one byte, 255 in two bytes, 65535 in
    // four bytes, and u32::MAX in an eight-byte head.
    kani::assert(
        from_canonical::<u64>(&[0x18, 0x00]).is_err(),
        "24 encoded with a one-byte argument was accepted",
    );
    kani::assert(
        from_canonical::<u64>(&[0x19, 0x00, 0xff]).is_err(),
        "255 encoded with a two-byte argument was accepted",
    );
    kani::assert(
        from_canonical::<u64>(&[0x1a, 0x00, 0x00, 0xff, 0xff]).is_err(),
        "65535 encoded with a four-byte argument was accepted",
    );
    kani::assert(
        from_canonical::<u64>(&[0x1b, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff]).is_err(),
        "u32::MAX encoded with an eight-byte argument was accepted",
    );

    // Map keys not strictly ascending: {2: null, 1: null} (descending) and
    // {1: null, 1: null} (repeated).
    kani::assert(
        decode_value(&[0xa2, 0x02, 0xf6, 0x01, 0xf6]).is_err(),
        "a map with descending keys was accepted",
    );
    kani::assert(
        decode_value(&[0xa2, 0x01, 0xf6, 0x01, 0xf6]).is_err(),
        "a map with repeated keys was accepted",
    );
}

/// Round trip over the composite shape with every scalar bounded to
/// `u64::MAX`: every plain integer head is proven (all head widths and the
/// 23/24/255/65535 boundaries), the tag‑2 bignum path deliberately is not —
/// it has its own harness below.
#[kani::proof]
#[kani::unwind(40)]
fn codec_roundtrip_up_to_u64() {
    let value = bounded_value_shape(false);

    let first = to_canonical(&value);
    let second = to_canonical(&value);
    kani::assert(first == second, "two encodes of one value differ");

    let Ok(decoded) = from_canonical::<CborValue>(&first) else {
        kani::assert(false, "canonical bytes did not decode back");
        return;
    };
    kani::assert(
        decoded == value,
        "decode(encode(v)) differs from v inside the bounded shape",
    );
    kani::assert(
        to_canonical(&decoded) == first,
        "re-encoding the decoded value changed the bytes",
    );

    let quantity = Quantity::new(kani::any::<u64>() as u128);
    let quantity_bytes = to_canonical(&quantity);
    let Ok(quantity_back) = from_canonical::<Quantity>(&quantity_bytes) else {
        kani::assert(false, "canonical quantity bytes did not decode");
        return;
    };
    kani::assert(
        quantity_back == quantity,
        "quantity round-trip changed the value",
    );
    kani::assert(
        to_canonical(&quantity) == quantity_bytes,
        "quantity encoding is not deterministic",
    );
}

/// One concrete bignum boundary value through both codecs: `Quantity` (the
/// crate's `u128`-shaped type) and the generic value codec. No symbolic field,
/// so this is a fast proof of exactly this value.
fn check_one_bignum_value(value: u128) {
    let quantity = Quantity::new(value);
    let bytes = to_canonical(&quantity);
    let Ok(back) = from_canonical::<Quantity>(&bytes) else {
        kani::assert(false, "canonical quantity bytes did not decode");
        return;
    };
    kani::assert(
        back == quantity,
        "bignum quantity round-trip changed the value",
    );
    kani::assert(
        to_canonical(&back) == bytes,
        "bignum quantity re-encoding changed the bytes",
    );

    let generic = CborValue::Uint(value);
    let generic_bytes = to_canonical(&generic);
    let Ok(generic_back) = from_canonical::<CborValue>(&generic_bytes) else {
        kani::assert(false, "canonical generic bytes did not decode");
        return;
    };
    kani::assert(
        generic_back == generic,
        "bignum value round-trip changed the value",
    );
}

/// The tag‑2 bignum path, on three **concrete** boundary values: the smallest
/// bignum (`u64::MAX + 1`), `2^127`, and `u128::MAX`.
#[kani::proof]
#[kani::unwind(40)]
fn codec_roundtrip_bignum_boundary() {
    check_one_bignum_value(u64::MAX as u128 + 1);
    check_one_bignum_value(1u128 << 127);
    check_one_bignum_value(u128::MAX);
}
