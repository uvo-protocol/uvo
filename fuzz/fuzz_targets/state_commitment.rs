#![no_main]
//! The state commitment is the 32-byte object every node agrees on: it is the
//! SHA-256 of the canonical state encoding, so two nodes holding the same state
//! hold the same value, and a signature or an audit can pin it. A state blob
//! therefore reaches the implementation from an untrusted peer before anything
//! has vouched for it, and parsing it must not panic; decoding hostile bytes is
//! the decoder's job, not the caller's.
//!
//! This target drives `State::from_bytes` on arbitrary bytes and pins the
//! properties the commitment depends on:
//!
//! 1. **Stability.** A state that the decoder accepts must survive
//!    decode -> encode -> decode: re-encoding writes every field explicitly, so
//!    the normalised bytes must themselves decode, must be a fixed point of a
//!    second encode, and must yield the same value.
//! 2. **Commitment determinism.** `commitment()` is a pure function of the
//!    canonical bytes: computed twice on the same state it is equal, and it is
//!    unchanged by the encode/decode round trip.
//! 3. **Query safety.** `balance_of` and `total_supply` never panic on an
//!    accepted state, whatever it contains.
//!
//! Any panic is a defect. A rejection is the expected outcome for hostile input.

use libfuzzer_sys::fuzz_target;
use uvo_state::State;

fuzz_target!(|data: &[u8]| {
    // A rejection is legitimate; only a panic would be a defect.
    let Ok(state) = State::from_bytes(data) else {
        return;
    };

    // (1) decode -> encode -> decode is stable. The encoder writes every field
    // explicitly, so `normalized` is the second canonical form; it must decode
    // back to the same value and re-encode identically (a fixed point).
    let normalized = state.to_bytes();
    let again =
        State::from_bytes(&normalized).expect("a state serialised by to_bytes must decode again");
    assert_eq!(
        again, state,
        "decode -> encode -> decode changed the state value"
    );
    assert_eq!(
        again.to_bytes(),
        normalized,
        "re-encoding a decoded state was not a fixed point"
    );

    // (2) The commitment is a pure function of the canonical bytes: computed
    // twice it is equal, and it does not change across the round trip.
    let first = std::hint::black_box(state.commitment());
    let second = state.commitment();
    assert_eq!(
        first, second,
        "commitment computed twice on the same state differed"
    );
    assert_eq!(
        state.commitment(),
        again.commitment(),
        "the commitment changed across a decode/encode round trip"
    );

    // (3) The economic queries must not panic on any accepted state.
    for object in state.objects.values() {
        let _ = state.balance_of(object.owner, object.asset);
        let _ = state.total_supply(object.asset);
    }
});
