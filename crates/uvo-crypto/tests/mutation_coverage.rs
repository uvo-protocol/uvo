//! Mutation-coverage tests for cryptographic agility.
//!
//! `cargo mutants` showed that the algorithm registry's resolution, the suite
//! predicate and `Signature`'s debug form could all be replaced and the suite
//! still passed. Each test names the mutant it kills.

use uvo_crypto::{
    is_known_algorithm, Signature, SignatureVerifier, VerifierRegistry,
    SUITE_HYBRID_ED25519_ML_DSA_65,
};
use uvo_types::UvoError;

/// Kills `replace is_known_algorithm -> bool with true|false` and
/// `replace == with != in is_known_algorithm`: exactly one suite is known.
#[test]
fn only_the_pinned_suite_is_known() {
    assert!(is_known_algorithm(SUITE_HYBRID_ED25519_ML_DSA_65));
    assert!(!is_known_algorithm(0));
    assert!(!is_known_algorithm(2));
    assert!(!is_known_algorithm(999));
}

/// Kills `replace <impl Debug for Signature>::fmt with Ok(Default::default())`:
/// the debug form names the algorithm and the byte count.
#[test]
fn signature_debug_names_the_algorithm_and_length() {
    let sig = Signature {
        algorithm: SUITE_HYBRID_ED25519_ML_DSA_65,
        bytes: vec![1, 2, 3, 4],
    };
    assert_eq!(format!("{sig:?}"), "Signature(alg=1, 4 bytes)");
}

/// A minimal verifier so the registry can be exercised without HIDE.
struct FakeVerifier {
    suite: u16,
}

impl SignatureVerifier for FakeVerifier {
    fn algorithm(&self) -> u16 {
        self.suite
    }
    fn verify(
        &self,
        _context: &[u8],
        _message: &[u8],
        _public_key: &[u8],
        _signature: &[u8],
    ) -> Result<(), UvoError> {
        Ok(())
    }
}

/// Kills `replace VerifierRegistry::register with ()` (an empty body would drop
/// the verifier) and `replace == with != in VerifierRegistry::get` (resolution
/// must match the requested identifier, not everything else).
#[test]
fn a_registered_verifier_is_resolved_by_its_own_identifier() {
    let mut registry = VerifierRegistry::new();
    registry.register(Box::new(FakeVerifier {
        suite: SUITE_HYBRID_ED25519_ML_DSA_65,
    }));
    let resolved = registry
        .get(SUITE_HYBRID_ED25519_ML_DSA_65)
        .expect("registered");
    assert_eq!(resolved.algorithm(), SUITE_HYBRID_ED25519_ML_DSA_65);
    // An identifier that was never registered is still refused.
    assert!(registry.get(2).is_err());
}
