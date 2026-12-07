#![no_main]
//! The canonical CBOR codec is the wire format every UVO value travels in, and
//! it is strict on both ends: it writes exactly one byte string per value and
//! refuses to read anything that is not already in that exact form. Two
//! independent implementations must therefore agree byte for byte, or a
//! signature made over one encoding is checked against another — the canonical
//! form is a signature-malleability defence (RFC 8949 §4.2.1).
//!
//! The invariant exercised here: `decode_value` never panics, and any value it
//! accepts must re-encode to the *identical* bytes it came from. A failure means
//! the decoder accepted a non-canonical encoding, which is the malleability bug
//! the codec exists to prevent.

use libfuzzer_sys::fuzz_target;
use uvo_format::decode_value;

fuzz_target!(|data: &[u8]| {
    let Ok(value) = decode_value(data) else {
        // A rejection is the expected outcome for hostile input; only a panic
        // would be a defect.
        return;
    };
    // The decoder is canonical, so re-encoding the parsed value must reproduce
    // the input byte for byte. Any mismatch is a decoder that accepted a
    // non-canonical form.
    assert_eq!(
        uvo_format::to_canonical(&value),
        data,
        "a decoded value did not re-encode to its input: the decoder accepted a non-canonical form"
    );
});
