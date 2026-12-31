//! Mutation-coverage tests for rights and ownership.
//!
//! `cargo mutants` showed that `Right`'s codec could be emptied and four of its
//! five decode arms deleted, and that `identity_owns` could be replaced by a
//! constant, all without a test failing. Each test names the mutant it kills.

use uvo_format::{from_canonical, to_canonical};
use uvo_ownership::{identity_owns, Right};
use uvo_types::EntityId;

/// Kills `replace <impl Encode for Right>::encode with ()` and the five
/// `delete match arm N in <impl Decode for Right>::decode` mutants: every right
/// encodes to its own discriminant and decodes back to itself.
///
/// The small integers 0..=4 have a single-byte CBOR encoding, so the exact
/// bytes are asserted as well: an emptied `encode` produces no bytes at all.
#[test]
fn every_right_round_trips_to_its_own_discriminant() {
    let cases = [
        (Right::Transfer, 0u8),
        (Right::Consume, 1),
        (Right::Encumber, 2),
        (Right::Redeem, 3),
        (Right::Issue, 4),
    ];
    for (right, discriminant) in cases {
        let bytes = to_canonical(&right);
        assert_eq!(
            bytes,
            vec![discriminant],
            "{right:?} must encode as its discriminant"
        );
        let back: Right = from_canonical(&bytes).expect("decodes");
        assert_eq!(back, right);
    }
}

/// Kills `replace identity_owns -> bool with true|false` and
/// `replace == with != in identity_owns`: ownership is exactly equality of the
/// owner identity.
#[test]
fn identity_owns_is_identity_equality() {
    let owner = EntityId::from_bytes([2u8; 32]);
    let other = EntityId::from_bytes([3u8; 32]);
    assert!(identity_owns(owner, owner));
    assert!(!identity_owns(owner, other));
    assert!(!identity_owns(other, owner));
}
