//! The signing seam, and the hybrid requirement it exists to carry.
//!
//! These tests sit beside `uvo_signature_vector.rs` on purpose: that file pins
//! the frozen cross-repo vector, and this one pins the two properties a
//! device-backed signer depends on.
//!
//! * **The seam.** Every signature-producing entry point accepts any
//!   [`DeviceSigner`], not the concrete [`Device`]. The signer used here is
//!   deliberately **not** a `Device`, and it exposes no seed, so a regression
//!   that narrowed the parameter back to `&Device` would fail to compile this
//!   file rather than pass silently.
//! * **The hybrid requirement.** A signature carries **both** halves and the
//!   verifier is sensitive to the whole blob, which is what makes the platform
//!   question (a keystore that holds only the classical half) a real constraint
//!   rather than a preference.
//!
//! What these tests do **not** pin: that a key is held in hardware. Nothing in
//! this workspace does that yet, and a test cannot pin what does not exist.

use uvo_hide::{
    hide_sign::{SigningIdentity, VerifyingIdentity},
    sign_mandate, sign_tx, uvo_crypto,
    uvo_crypto::{Signature, SUITE_HYBRID_ED25519_ML_DSA_65},
    verify_mandate, verify_tx, Device, DeviceSigner,
};

/// A signer that is **not** a `Device` and holds no exportable seed.
///
/// Its only route to the secret is the HIDE signing identity itself; there is no
/// `seed()`-shaped method and no way to read the key bytes out. A hardware-backed
/// signer has the same shape — its `sign` would run inside the device instead of
/// in this process — which is exactly why the entry points take the abstraction.
struct WrappedSigner {
    inner: SigningIdentity,
}

impl WrappedSigner {
    fn from_seed(seed: &[u8; 32]) -> WrappedSigner {
        WrappedSigner {
            inner: SigningIdentity::from_bytes(seed).expect("valid seed"),
        }
    }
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

/// A signer that is not a `Device` produces signatures every entry point
/// accepts, and the trait's identity helper agrees with the concrete device.
#[test]
fn a_signer_that_is_not_a_device_can_sign_every_entry_point() {
    let seed = [7u8; 32];
    let wrapped = WrappedSigner::from_seed(&seed);
    let device = Device::from_seed(&seed).expect("valid seed");

    // Same secret, two different signer types: same public half, same identity.
    assert_eq!(
        wrapped.verifying().to_bytes(),
        device.verifying().to_bytes()
    );
    assert_eq!(DeviceSigner::id(&wrapped), device.id());

    // The two crate-level entry points take the abstraction, and what they
    // produce verifies against the signer's own public half.
    let tx_id = uvo_crypto::sha256(b"wrapped-signer-tx");
    let tx_signature = sign_tx(&wrapped, tx_id);
    assert_eq!(tx_signature.algorithm, SUITE_HYBRID_ED25519_ML_DSA_65);
    verify_tx(&wrapped.verifying().to_bytes(), tx_id, &tx_signature.bytes)
        .expect("a wrapped signer's transaction signature verifies");

    let mandate_id = uvo_crypto::sha256(b"wrapped-signer-mandate");
    let mandate_signature = sign_mandate(&wrapped, mandate_id);
    verify_mandate(
        &wrapped.verifying().to_bytes(),
        mandate_id,
        &mandate_signature.bytes,
    )
    .expect("a wrapped signer's mandate signature verifies");

    // A concrete `Device` reaches the same two entry points unchanged.
    verify_tx(
        &device.verifying().to_bytes(),
        tx_id,
        &sign_tx(&device, tx_id).bytes,
    )
    .expect("a concrete device still signs through the same entry points");
}

/// The signature carries both halves, and the verifier is sensitive to the whole
/// blob — not only to its classical head.
///
/// The size bound is the load-bearing part: an implementation that carried only
/// the Ed25519 half would produce a signature a few dozen bytes long, so a blob
/// at least as large as the two halves together is evidence the post-quantum
/// half is present at all. The three flips show the verifier reads throughout
/// it rather than trusting a prefix.
#[test]
fn the_hybrid_blob_carries_both_halves() {
    // Ed25519 signatures are 64 bytes; ML-DSA-65 signatures are 3309.
    const ED25519_HALF: usize = 64;
    const ML_DSA_65_HALF: usize = 3309;

    let device = Device::from_seed(&[9u8; 32]).expect("valid seed");
    let tx_id = uvo_crypto::sha256(b"hybrid-shape");
    let signature = sign_tx(&device, tx_id);
    let key = device.verifying().to_bytes();

    assert!(
        signature.bytes.len() >= ED25519_HALF + ML_DSA_65_HALF,
        "a hybrid signature must carry both halves; got {} bytes",
        signature.bytes.len()
    );

    for position in [0, signature.bytes.len() / 2, signature.bytes.len() - 1] {
        let mut tampered = signature.bytes.clone();
        tampered[position] ^= 0x01;
        assert!(
            verify_tx(&key, tx_id, &tampered).is_err(),
            "flipping byte {position} of {} must be refused",
            signature.bytes.len()
        );
    }
}
