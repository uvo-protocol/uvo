//! UVO's adapter over **HIDE** — the identity and signature layer UVO consumes
//! and never reimplements.
//!
//! Pinned to HIDE `0.10.0`. The hybrid signature is Ed25519 **and** ML-DSA-65,
//! and both halves must verify; UVO adds no primitive on top. What UVO brings
//! is the *economic* meaning of an identity: an [`Identity`] here is only the
//! device log and the keys — the ownership, mandate and spending rules live in
//! the economic crates, because HIDE deliberately has no authorization model.
//!
//! ## What HIDE already guarantees (reused verbatim)
//!
//! * An identity is a hash-linked log of device events, not a key
//!   ([`Identity::root`] is the stable 32-byte identity name).
//! * Authority is evaluated *at the log position of an entry*, so a revoked
//!   device cannot act afterwards, and revocation is not retroactive.
//! * Only the offline recovery key can replace every device
//!   ([`Identity::recover`]).
//!
//! ## What HIDE does NOT provide (built in the economic crates)
//!
//! There is no capability, mandate, spending limit or grant in HIDE — only
//! "which device of this identity is trusted right now". Authority over value
//! is entirely UVO's (`uvo-authority`).

// `unsafe` is denied crate-wide. Exactly one module relaxes it, named here so
// the exception is greppable: `keystore::dpapi` calls the Windows Data
// Protection API through its documented C entry points (`src/keystore.rs`).
// No other module may, and no cryptographic primitive is implemented anywhere
// in this crate.
#![deny(unsafe_code)]

pub use hide_identity;
pub use hide_sign;
// Re-exported because [`DeviceSigner::sign`] returns `uvo_crypto::Signature`: an
// implementor outside this crate must be able to name that type, and pinning it
// to the same version this crate compiles against is the only way to promise
// that.
pub use uvo_crypto;

#[cfg(any(unix, windows))]
pub mod keystore;

use hide_identity::IdentityLog;
use hide_sign::{SigningIdentity, VerifyingIdentity};
use uvo_crypto::{Signature, SignatureVerifier, SUITE_HYBRID_ED25519_ML_DSA_65};
use uvo_types::{DeviceId, Hash32, UvoError};

/// The HIDE version UVO is built against.
pub const HIDE_VERSION: &str = "0.10.0";

/// Domain separation for a UVO transaction signature.
pub const TX_CONTEXT: &[u8] = b"UVO/1.0 transaction";
/// Domain separation for a UVO mandate signature.
pub const MANDATE_CONTEXT: &[u8] = b"UVO/1.0 mandate";

fn hide_err(error: impl core::fmt::Display) -> UvoError {
    UvoError::HideIdentity(error.to_string())
}

/// One device of an identity: a secret this crate never prints or clones into
/// an economic structure.
pub struct Device {
    secret: SigningIdentity,
}

impl Device {
    /// Generate a fresh device (32 bytes of operating-system randomness).
    pub fn generate() -> Result<Device, UvoError> {
        // key-material-ok: the adapter's only software key generator.
        SigningIdentity::generate()
            .map(|secret| Device { secret })
            .map_err(hide_err)
    }

    /// Rebuild a device from its 32-byte seed.
    pub fn from_seed(seed: &[u8; 32]) -> Result<Device, UvoError> {
        // key-material-ok: seed restore - the exportable path the criteria name.
        SigningIdentity::from_bytes(seed)
            .map(|secret| Device { secret })
            .map_err(hide_err)
    }

    /// The device's seed, for backup. Handle as a secret.
    pub fn seed(&self) -> [u8; 32] {
        *self.secret.to_bytes()
    }

    /// The device's stable identifier (the hash of its verifying key).
    pub fn id(&self) -> DeviceId {
        DeviceId::from_bytes(hide_identity::device_id(&self.secret.verifying_key()))
    }

    /// The public half.
    pub fn verifying(&self) -> VerifyingIdentity {
        self.secret.verifying_key()
    }

    /// Sign `message` under `context` with the hybrid scheme.
    pub fn sign(&self, context: &[u8], message: &[u8]) -> Signature {
        Signature {
            algorithm: SUITE_HYBRID_ED25519_ML_DSA_65,
            bytes: self.secret.sign(context, message).to_vec(),
        }
    }
}

/// Anything that can hold a signing key and produce a UVO hybrid signature.
///
/// The implementations are the software [`Device`] and the store-backed
/// [`keystore::KeystoreSigner`], whose key is sealed by the operating system
/// rather than handed to a constructor as a seed. A key held by a device that
/// cannot export it — a secure element, a platform keystore or an HSM —
/// implements this same trait, and every signature-producing entry point takes
/// this abstraction rather than the concrete type, so a device-backed signer is
/// a substitution rather than a rewrite.
///
/// The surface is deliberately narrow: the public half, the device identifier
/// and a signing operation, and **nothing that returns key material**. That
/// narrowness is the property a device-backed implementation needs, and it is
/// why [`Device::seed`] is not part of this trait.
///
/// ## No method here returns key material
///
/// The absence is load-bearing — a caller cannot export a key through a surface
/// that has no export method, which is what makes a non-exportable
/// implementation possible at all — so it is pinned executably. This does not
/// compile, by design:
///
/// ```compile_fail
/// use uvo_hide::DeviceSigner;
///
/// fn leak(signer: &dyn DeviceSigner) -> [u8; 32] {
///     signer.seed() // no such method: the seam carries no key material
/// }
/// ```
pub trait DeviceSigner {
    /// The public half.
    fn verifying(&self) -> VerifyingIdentity;

    /// Sign `message` under `context` with the hybrid scheme.
    fn sign(&self, context: &[u8], message: &[u8]) -> Signature;

    /// The device's stable identifier (the hash of its verifying key).
    fn id(&self) -> DeviceId {
        DeviceId::from_bytes(hide_identity::device_id(&self.verifying()))
    }
}

impl DeviceSigner for Device {
    fn verifying(&self) -> VerifyingIdentity {
        Device::verifying(self)
    }

    fn sign(&self, context: &[u8], message: &[u8]) -> Signature {
        Device::sign(self, context, message)
    }
}

/// The HIDE hybrid verifier, registered under suite 1.
pub struct HybridVerifier;

impl SignatureVerifier for HybridVerifier {
    fn algorithm(&self) -> u16 {
        SUITE_HYBRID_ED25519_ML_DSA_65
    }

    fn verify(
        &self,
        context: &[u8],
        message: &[u8],
        public_key: &[u8],
        signature: &[u8],
    ) -> Result<(), UvoError> {
        let key = VerifyingIdentity::from_bytes(public_key)
            .map_err(|_| UvoError::Malformed("malformed HIDE verifying key"))?;
        key.verify(context, message, signature)
            .map_err(|_| UvoError::Malformed("HIDE hybrid signature verification failed"))
    }
}

/// An identity: the HIDE device log plus the secret material the holder needs.
///
/// The recovery key is the one key allowed to replace every device; it is kept
/// here only so the Genesis CLI can demonstrate recovery end to end. A real
/// deployment keeps it offline.
pub struct Identity {
    /// The append-only, hash-linked device log.
    pub log: IdentityLog,
    /// The founding device.
    pub founder: Device,
    /// The offline recovery key (a device-shaped secret).
    pub recovery: Device,
}

impl Identity {
    /// Create a fresh identity with one founder device and an offline recovery
    /// key.
    pub fn create(label: &str) -> Result<Identity, UvoError> {
        // key-material-ok: identity bootstrap, the founding device.
        let founder = Device::generate()?;
        // key-material-ok: identity bootstrap, the offline recovery key.
        let recovery = Device::generate()?;
        let log =
            IdentityLog::create(&founder.secret, label, &recovery.verifying()).map_err(hide_err)?;
        Ok(Identity {
            log,
            founder,
            recovery,
        })
    }

    /// The stable 32-byte identity name (HIDE log root).
    pub fn root(&self) -> Hash32 {
        Hash32(self.log.root())
    }

    /// The devices trusted right now, in a stable order.
    pub fn devices(&self) -> Vec<DeviceId> {
        self.log
            .membership()
            .devices()
            .map(|device| DeviceId::from_bytes(device.id))
            .collect()
    }

    /// True when `device` is trusted now.
    pub fn trusts(&self, device: &DeviceId) -> bool {
        self.log
            .membership()
            .contains(&device.as_bytes().to_owned())
    }

    /// Enrol a new device. `author` must itself be trusted now.
    pub fn enrol(
        &mut self,
        author: &Device,
        new_device: &Device,
        label: &str,
    ) -> Result<(), UvoError> {
        self.log
            .enrol(&author.secret, &new_device.verifying(), label)
            .map_err(hide_err)?;
        Ok(())
    }

    /// Revoke a device. The last device cannot be revoked (HIDE refuses).
    pub fn revoke(&mut self, author: &Device, device: DeviceId) -> Result<(), UvoError> {
        self.log
            .revoke(&author.secret, *device.as_bytes())
            .map_err(hide_err)?;
        Ok(())
    }

    /// Replace every device with a new one, signed by the offline recovery key.
    pub fn recover(&mut self, new_device: &Device, label: &str) -> Result<(), UvoError> {
        self.log
            .recover(&self.recovery.secret, &new_device.verifying(), label)
            .map_err(hide_err)?;
        Ok(())
    }
}

/// Sign a 32-byte transaction identifier with any signer.
///
/// The parameter is the abstraction, not the concrete software device. Note what
/// that does *not* mean: `&Device` still coerces to `&dyn DeviceSigner`, so this
/// signature cannot forbid a concrete device, and a `compile_fail` test asserting
/// that it does would be false. What the seam is *for* is the other direction -
/// a signer whose key lives where UVO cannot export it - and that direction is
/// pinned here, executably, so a regression that narrows the parameter back to
/// `&Device` stops this doctest from compiling.
///
/// ```no_run
/// use uvo_hide::{hide_sign::VerifyingIdentity, sign_tx, uvo_crypto, DeviceSigner};
///
/// // A signer that is not a `Device`: the key is held elsewhere, and this crate
/// // only ever sees its public half and a signing operation.
/// struct HeldElsewhere;
///
/// impl DeviceSigner for HeldElsewhere {
///     fn verifying(&self) -> VerifyingIdentity {
///         unimplemented!("the key holder's public half")
///     }
///     fn sign(&self, _context: &[u8], _message: &[u8]) -> uvo_crypto::Signature {
///         unimplemented!("the key holder signs")
///     }
/// }
///
/// let _ = sign_tx(&HeldElsewhere, uvo_crypto::sha256(b"a transaction"));
/// ```
pub fn sign_tx(signer: &dyn DeviceSigner, tx_id: Hash32) -> Signature {
    signer.sign(TX_CONTEXT, tx_id.as_bytes())
}

/// Verify a transaction signature against a device's public key.
pub fn verify_tx(public_key: &[u8], tx_id: Hash32, signature: &[u8]) -> Result<(), UvoError> {
    HybridVerifier.verify(TX_CONTEXT, tx_id.as_bytes(), public_key, signature)
}

/// Sign a mandate identifier with any signer.
///
/// The same seam as [`sign_tx`], pinned the same way: a type that is not a
/// `Device` implements [`DeviceSigner`] and signs a mandate identifier.
///
/// ```no_run
/// use uvo_hide::{hide_sign::VerifyingIdentity, sign_mandate, uvo_crypto, DeviceSigner};
///
/// struct HeldElsewhere;
///
/// impl DeviceSigner for HeldElsewhere {
///     fn verifying(&self) -> VerifyingIdentity {
///         unimplemented!("the key holder's public half")
///     }
///     fn sign(&self, _context: &[u8], _message: &[u8]) -> uvo_crypto::Signature {
///         unimplemented!("the key holder signs")
///     }
/// }
///
/// let _ = sign_mandate(&HeldElsewhere, uvo_crypto::sha256(b"a mandate"));
/// ```
pub fn sign_mandate(signer: &dyn DeviceSigner, mandate_id: Hash32) -> Signature {
    signer.sign(MANDATE_CONTEXT, mandate_id.as_bytes())
}

/// Verify a mandate signature against a principal device's public key.
pub fn verify_mandate(
    public_key: &[u8],
    mandate_id: Hash32,
    signature: &[u8],
) -> Result<(), UvoError> {
    HybridVerifier.verify(
        MANDATE_CONTEXT,
        mandate_id.as_bytes(),
        public_key,
        signature,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_create_enrol_revoke_recover() {
        let mut alice = Identity::create("alice-phone").unwrap();
        let root = alice.root();
        assert_eq!(alice.devices().len(), 1);

        let laptop = Device::generate().unwrap();
        let founder = Device::from_seed(&alice.founder.seed()).unwrap();
        alice.enrol(&founder, &laptop, "alice-laptop").unwrap();
        assert_eq!(alice.devices().len(), 2);
        assert!(alice.trusts(&laptop.id()));

        alice.revoke(&founder, laptop.id()).unwrap();
        assert!(!alice.trusts(&laptop.id()));

        let new_phone = Device::generate().unwrap();
        alice.recover(&new_phone, "alice-new-phone").unwrap();
        assert_eq!(alice.devices().len(), 1);
        assert!(alice.trusts(&new_phone.id()));
        // The identity name never changes across recovery (INV-18).
        assert_eq!(alice.root(), root);
    }

    #[test]
    fn hybrid_signature_verifies_and_suite_is_registered() {
        let device = Device::generate().unwrap();
        let msg = uvo_crypto::sha256(b"hello");
        let sig = sign_tx(&device, msg);
        assert_eq!(sig.algorithm, SUITE_HYBRID_ED25519_ML_DSA_65);
        verify_tx(&device.verifying().to_bytes(), msg, &sig.bytes).unwrap();
    }

    #[test]
    fn wrong_message_fails_verification() {
        let device = Device::generate().unwrap();
        let sig = sign_tx(&device, uvo_crypto::sha256(b"a"));
        assert!(verify_tx(
            &device.verifying().to_bytes(),
            uvo_crypto::sha256(b"b"),
            &sig.bytes
        )
        .is_err());
    }

    /// A device rebuilt from its seed is the same device: same seed, same id,
    /// and a different seed is a different device.
    #[test]
    fn a_device_rebuilt_from_its_seed_is_the_same_device() {
        let device = Device::generate().unwrap();
        let seed = device.seed();
        assert_ne!(seed, [0u8; 32]);
        assert_ne!(seed, [1u8; 32]);

        let rebuilt = Device::from_seed(&seed).unwrap();
        assert_eq!(rebuilt.seed(), seed);
        assert_eq!(rebuilt.id(), device.id());
        assert_eq!(
            rebuilt.verifying().to_bytes(),
            device.verifying().to_bytes()
        );

        let mut other_seed = seed;
        other_seed[0] ^= 0xff;
        let other = Device::from_seed(&other_seed).unwrap();
        assert_ne!(other.seed(), seed);
        assert_ne!(other.id(), device.id());
    }

    /// The verifier reports the hybrid suite, and it is the suite the signing
    /// device stamps on its own signatures.
    #[test]
    fn the_verifier_reports_the_hybrid_suite() {
        assert_eq!(HybridVerifier.algorithm(), SUITE_HYBRID_ED25519_ML_DSA_65);
        assert_ne!(HybridVerifier.algorithm(), 0);
        let device = Device::generate().unwrap();
        let signature = device.sign(TX_CONTEXT, b"payload");
        assert_eq!(signature.algorithm, HybridVerifier.algorithm());
        assert!(!signature.bytes.is_empty());
    }

    /// A malformed key and a tampered or truncated signature are refused.
    #[test]
    fn verification_refuses_bad_keys_and_tampered_signatures() {
        let device = Device::generate().unwrap();
        let key = device.verifying().to_bytes();
        let message = uvo_crypto::sha256(b"tx");
        let signature = sign_tx(&device, message);

        assert!(verify_tx(&key, message, &signature.bytes).is_ok());
        assert!(matches!(
            verify_tx(&key[..key.len() - 1], message, &signature.bytes),
            Err(UvoError::Malformed(_))
        ));
        let mut tampered = signature.bytes.clone();
        tampered[0] ^= 0xff;
        assert!(matches!(
            verify_tx(&key, message, &tampered),
            Err(UvoError::Malformed(_))
        ));
        assert!(matches!(
            verify_tx(&key, message, &signature.bytes[..4]),
            Err(UvoError::Malformed(_))
        ));
    }

    /// The device list is the real membership and the root is a real hash.
    #[test]
    fn the_device_list_is_the_real_membership() {
        let alice = Identity::create("list-alice").unwrap();
        assert_eq!(alice.devices(), vec![alice.founder.id()]);
        // The root is a real, stable hash that identifies this identity alone.
        let root = alice.root();
        assert_eq!(alice.root(), root);
        assert_ne!(alice.root(), Identity::create("list-bob").unwrap().root());
        assert!(alice.trusts(&alice.founder.id()));
        let stranger = Device::generate().unwrap();
        assert!(!alice.trusts(&stranger.id()));
        // The offline recovery key is a distinct device, not the founder.
        assert_ne!(alice.recovery.id(), alice.founder.id());
    }

    /// Enrolling with an author that is not trusted now is refused with a HIDE
    /// identity error, and the membership does not move.
    #[test]
    fn enrolling_with_an_untrusted_author_is_refused() {
        let mut alice = Identity::create("enrol-alice").unwrap();
        let outsider = Device::generate().unwrap();
        let new_device = Device::generate().unwrap();
        let error = alice.enrol(&outsider, &new_device, "intruder").unwrap_err();
        assert!(matches!(error, UvoError::HideIdentity(_)), "got {error:?}");
        assert_eq!(alice.devices(), vec![alice.founder.id()]);
    }

    /// Mandate and transaction signatures are domain-separated: each verifies
    /// under its own context and is refused under the other.
    #[test]
    fn mandate_and_transaction_signatures_are_domain_separated() {
        let device = Device::generate().unwrap();
        let key = device.verifying().to_bytes();
        let id = uvo_crypto::sha256(b"document");

        let mandate_sig = sign_mandate(&device, id);
        assert_eq!(mandate_sig.algorithm, SUITE_HYBRID_ED25519_ML_DSA_65);
        verify_mandate(&key, id, &mandate_sig.bytes).unwrap();
        assert!(matches!(
            verify_mandate(&key, id, &sign_tx(&device, id).bytes),
            Err(UvoError::Malformed(_))
        ));

        let tx_sig = sign_tx(&device, id);
        verify_tx(&key, id, &tx_sig.bytes).unwrap();
        assert!(matches!(
            verify_tx(&key, id, &sign_mandate(&device, id).bytes),
            Err(UvoError::Malformed(_))
        ));
    }
}
