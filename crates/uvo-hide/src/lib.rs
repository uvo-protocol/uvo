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

#![forbid(unsafe_code)]

pub use hide_identity;
pub use hide_sign;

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
        SigningIdentity::generate()
            .map(|secret| Device { secret })
            .map_err(hide_err)
    }

    /// Rebuild a device from its 32-byte seed.
    pub fn from_seed(seed: &[u8; 32]) -> Result<Device, UvoError> {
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
        let founder = Device::generate()?;
        let recovery = Device::generate()?;
        let log = IdentityLog::create(&founder.secret, label, &recovery.verifying())
            .map_err(hide_err)?;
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
        self.log.membership().contains(&device.as_bytes().to_owned())
    }

    /// Enrol a new device. `author` must itself be trusted now.
    pub fn enrol(&mut self, author: &Device, new_device: &Device, label: &str) -> Result<(), UvoError> {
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

/// Sign a 32-byte transaction identifier with a device.
pub fn sign_tx(device: &Device, tx_id: Hash32) -> Signature {
    device.sign(TX_CONTEXT, tx_id.as_bytes())
}

/// Verify a transaction signature against a device's public key.
pub fn verify_tx(public_key: &[u8], tx_id: Hash32, signature: &[u8]) -> Result<(), UvoError> {
    HybridVerifier.verify(TX_CONTEXT, tx_id.as_bytes(), public_key, signature)
}

/// Sign a mandate identifier with a device.
pub fn sign_mandate(device: &Device, mandate_id: Hash32) -> Signature {
    device.sign(MANDATE_CONTEXT, mandate_id.as_bytes())
}

/// Verify a mandate signature against a principal device's public key.
pub fn verify_mandate(public_key: &[u8], mandate_id: Hash32, signature: &[u8]) -> Result<(), UvoError> {
    HybridVerifier.verify(MANDATE_CONTEXT, mandate_id.as_bytes(), public_key, signature)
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
        assert!(verify_tx(&device.verifying().to_bytes(), uvo_crypto::sha256(b"b"), &sig.bytes).is_err());
    }
}
