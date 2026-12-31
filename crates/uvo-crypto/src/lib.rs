//! Cryptographic agility for UVO.
//!
//! UVO implements **no** cryptographic primitive of its own. It consumes HIDE
//! for identity and hybrid signatures, and it defines here the *registry* that
//! lets the algorithm change without a wire-format break (UVO-A09).
//!
//! Every signature carries an explicit algorithm identifier. A verifier looks
//! the identifier up in a closed registry, and an unknown identifier is a hard
//! failure — never a silent fallback to "the default", which is how algorithm
//! downgrade attacks start.

use sha2::{Digest, Sha256};
use uvo_format::{Decode, Encode, Encoder};
use uvo_types::{Hash32, UvoError};

/// Signature suite 1: hybrid Ed25519 + ML-DSA-65, both halves required.
///
/// This is the suite HIDE implements. UVO pins it for the Genesis phase; a
/// future suite gets a **new** identifier, and suite 1 is never mutated.
pub const SUITE_HYBRID_ED25519_ML_DSA_65: u16 = 1;

/// The registry version this build understands. Bumped only when the *set* of
/// identifiers changes, not when a new one is added.
pub const ALGORITHM_REGISTRY_VERSION: u16 = 1;

/// True when `algorithm` is an identifier this build can verify.
pub fn is_known_algorithm(algorithm: u16) -> bool {
    algorithm == SUITE_HYBRID_ED25519_ML_DSA_65
}

/// SHA-256 of a byte string, as a UVO hash.
pub fn sha256(data: &[u8]) -> Hash32 {
    let mut hasher = Sha256::new();
    hasher.update(data);
    Hash32(hasher.finalize().into())
}

/// A domain-separated, unambiguous hash over several parts.
///
/// Each part is length-prefixed with a big-endian `u64` before hashing, so
/// `("ab", "c")` and `("a", "bc")` cannot collide, and the domain tag keeps
/// hashes computed for one purpose from being replayed as another.
pub fn tagged_hash(domain: &[u8], parts: &[&[u8]]) -> Hash32 {
    let mut hasher = Sha256::new();
    hasher.update((domain.len() as u64).to_be_bytes());
    hasher.update(domain);
    for part in parts {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part);
    }
    Hash32(hasher.finalize().into())
}

/// A signature value bound to an explicit algorithm identifier.
#[derive(Clone, PartialEq, Eq)]
pub struct Signature {
    /// Which suite produced this signature.
    pub algorithm: u16,
    /// The opaque signature bytes for that suite.
    pub bytes: Vec<u8>,
}

impl core::fmt::Debug for Signature {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "Signature(alg={}, {} bytes)",
            self.algorithm,
            self.bytes.len()
        )
    }
}

impl Encode for Signature {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(2);
        encoder.uint(1);
        encoder.uint(self.algorithm as u64);
        encoder.uint(2);
        encoder.bytes(&self.bytes);
    }
}

impl Decode for Signature {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = uvo_format::MapReader::begin(decoder, len)?;
        let mut algorithm = None;
        let mut bytes = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => algorithm = Some(decoder.uint()? as u16),
                2 => bytes = Some(decoder.bytes()?.to_vec()),
                _ => return Err(UvoError::Malformed("unknown Signature field")),
            }
        }
        reader.finish()?;
        Ok(Signature {
            algorithm: algorithm.ok_or(UvoError::MissingField("Signature.algorithm"))?,
            bytes: bytes.ok_or(UvoError::MissingField("Signature.bytes"))?,
        })
    }
}

/// A verifier for one signature suite. Implemented outside this crate (the
/// hybrid suite lives in `uvo-hide`, over HIDE).
pub trait SignatureVerifier {
    /// The suite identifier this verifier answers for.
    fn algorithm(&self) -> u16;

    /// Verify `signature` over `context ‖ message` under `public_key`.
    fn verify(
        &self,
        context: &[u8],
        message: &[u8],
        public_key: &[u8],
        signature: &[u8],
    ) -> Result<(), UvoError>;
}

/// A registry of verifiers keyed by algorithm identifier.
///
/// Resolution is exact: an unknown identifier is [`UvoError::Unsupported`],
/// never a fallback. That is deliberate — a fallback is a downgrade.
#[derive(Default)]
pub struct VerifierRegistry {
    verifiers: Vec<Box<dyn SignatureVerifier>>,
}

impl VerifierRegistry {
    /// An empty registry.
    pub fn new() -> Self {
        VerifierRegistry {
            verifiers: Vec::new(),
        }
    }

    /// Register a verifier.
    pub fn register(&mut self, verifier: Box<dyn SignatureVerifier>) {
        self.verifiers.push(verifier);
    }

    /// Look a suite up, or refuse.
    pub fn get(&self, algorithm: u16) -> Result<&dyn SignatureVerifier, UvoError> {
        self.verifiers
            .iter()
            .find(|v| v.algorithm() == algorithm)
            .map(|v| v.as_ref())
            .ok_or(UvoError::Unsupported("unknown signature algorithm"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tagged_hash_is_unambiguous() {
        let a = tagged_hash(b"ctx", &[b"ab", b"c"]);
        let b = tagged_hash(b"ctx", &[b"a", b"bc"]);
        assert_ne!(a, b);
    }

    #[test]
    fn tagged_hash_is_domain_separated() {
        assert_ne!(tagged_hash(b"a", &[b"x"]), tagged_hash(b"b", &[b"x"]));
    }

    #[test]
    fn unknown_algorithm_is_not_resolvable() {
        let registry = VerifierRegistry::new();
        assert!(registry.get(999).is_err());
    }

    #[test]
    fn signature_roundtrips_canonically() {
        let sig = Signature {
            algorithm: SUITE_HYBRID_ED25519_ML_DSA_65,
            bytes: vec![1, 2, 3, 4],
        };
        let bytes = uvo_format::to_canonical(&sig);
        let back: Signature = uvo_format::from_canonical(&bytes).unwrap();
        assert_eq!(sig, back);
    }
}
