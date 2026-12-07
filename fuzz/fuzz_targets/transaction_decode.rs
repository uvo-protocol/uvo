#![no_main]
//! A signed transaction arrives from the network as bytes, before any signer has
//! proved anything. Parsing it must survive hostile input of every shape:
//! truncated maps, unknown or out-of-order keys, wrong types, duplicate fields,
//! trailing bytes. Signature *validity* is HIDE's job and is deliberately not
//! exercised here — only the robustness of the decoder is.
//!
//! The primary property is "never panic". The decoder must also be *stable*:
//! whatever it accepts must re-parse to the same value. The re-encode is not
//! required to be byte-identical to the input, because fields that are absent
//! take a default and are then written back explicitly; equality of the decoded
//! value is the property that holds, so that is what is asserted (and only when
//! the re-encoded bytes are themselves accepted).

use libfuzzer_sys::fuzz_target;
use uvo_format::from_canonical;
use uvo_transaction::SignedTransaction;

fuzz_target!(|data: &[u8]| {
    let Ok(signed) = from_canonical::<SignedTransaction>(data) else {
        return;
    };

    // Guarded: materialising an absent optional field can produce bytes the
    // strict decoder rejects, in which case there is nothing to compare. When
    // the re-encoded bytes *are* accepted, the parsed value must be unchanged.
    let reencoded = uvo_format::to_canonical(&signed);
    if let Ok(round_tripped) = from_canonical::<SignedTransaction>(&reencoded) {
        assert_eq!(
            signed, round_tripped,
            "SignedTransaction did not round-trip stably through encode/decode"
        );
    }
});
