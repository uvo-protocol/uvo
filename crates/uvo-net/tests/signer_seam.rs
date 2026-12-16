//! The envelope's signing seam.
//!
//! `Envelope::sign` takes a [`DeviceSigner`] rather than a concrete `Device`, so
//! a signer whose key lives in a device that cannot export it can produce an
//! ordering envelope without this crate knowing how the signature was made.
//!
//! The signer below is deliberately not a `Device`: a regression that narrowed
//! the parameter back to `&Device` would fail to compile this file.

use uvo_hide::hide_sign::{SigningIdentity, VerifyingIdentity};
use uvo_hide::uvo_crypto::{Signature, SUITE_HYBRID_ED25519_ML_DSA_65};
use uvo_hide::DeviceSigner;
use uvo_net::{Envelope, EnvelopeBody, NodeId, Payload};
use uvo_types::Hash32;

/// A signer that is not a `Device` and exposes no seed.
struct WrappedSigner {
    inner: SigningIdentity,
}

impl DeviceSigner for WrappedSigner {
    fn verifying(&self) -> VerifyingIdentity {
        self.inner.verifying_key()
    }

    fn sign(&self, context: &[u8], message: &[u8]) -> Signature {
        Signature {
            algorithm: SUITE_HYBRID_ED25519_ML_DSA_65,
            bytes: self.inner.sign(context, message).to_vec(),
        }
    }
}

/// An envelope signed by a signer that is not a `Device` verifies against that
/// signer's public half, round-trips canonically, and is refused under another
/// key.
#[test]
fn an_envelope_from_a_non_device_signer_verifies() {
    let signer = WrappedSigner {
        inner: SigningIdentity::from_bytes(&[11u8; 32]).expect("valid seed"),
    };
    let key = signer.verifying().to_bytes();

    let body = EnvelopeBody {
        sender: NodeId::from_bytes([2u8; 32]),
        round: 1,
        view: 0,
        payload: Payload::Vote {
            commitment: Hash32::from_bytes([5u8; 32]),
        },
    };

    let envelope = Envelope::sign(body.clone(), &signer);
    envelope
        .verify(&key)
        .expect("a wrapped signer's envelope verifies against its own key");

    let bytes = uvo_format::to_canonical(&envelope);
    let decoded: Envelope = uvo_format::from_canonical(&bytes).expect("canonical round-trip");
    assert_eq!(decoded, envelope);

    let other = SigningIdentity::from_bytes(&[12u8; 32]).expect("valid seed");
    let other_signer = WrappedSigner { inner: other };
    assert!(
        envelope
            .verify(&other_signer.verifying().to_bytes())
            .is_err(),
        "another signer's key must not verify this envelope"
    );
}
