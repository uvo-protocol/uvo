//! The store-backed signer, behaviourally: what it signs, what the disk holds,
//! and what the seam refuses to expose.
//!
//! These tests are the public-API half of `src/keystore.rs`; the module's own
//! unit tests pin the store format and the seal/unseal edge cases. What the
//! pair claims, and what this repository can honestly claim today:
//!
//! * A key created **in the store** signs, and the signature verifies through
//!   the normal verifier (`HybridVerifier` via `verify_tx` / `verify_mandate`)
//!   under the store's own public half; a **different** store's verifier
//!   refuses it.
//! * Signing is **deterministic** — HIDE 0.10.0 signs with the deterministic
//!   ML-DSA-65 variant and a deterministic Ed25519 half (the pinned contract is
//!   `crates/uvo-crypto/tests/signature_kat.rs`), so the same store signs the
//!   same bytes, across calls and across a reopen.
//! * On **Windows** the bytes **on disk** are a DPAPI blob: no 32-byte window
//!   of the file rebuilds the signer's key, so the raw seed is not stored.
//! * The **seam exposes no key material**: the public surface is pinned by the
//!   `compile_fail` doctests in `src/keystore.rs` and on `DeviceSigner` itself;
//!   these tests pin the shape that does exist (the trait object, the two
//!   constructors, the signing entry points).
//!
//! What no test here can claim, and does not: that the key is non-extractable
//! from hardware. There is no hardware in this path — DPAPI is at-rest sealing
//! by the operating system, and GD-0017 stays open (`docs/decisions/0017-hardware-key-platform.md`).
//! On Unix the store is the seed with `0600` permissions, which is access
//! control rather than encryption; the Windows-specific disk assertion below
//! says so by being Windows-specific.

use std::fs;

use uvo_crypto::SUITE_HYBRID_ED25519_ML_DSA_65;
use uvo_hide::keystore::{KeystoreSigner, KEY_FILE_NAME};
use uvo_hide::{
    sign_mandate, sign_tx, uvo_crypto, verify_mandate, verify_tx, DeviceSigner, TX_CONTEXT,
};

/// `KeystoreSigner` is a `DeviceSigner`, is usable as a trait object, and
/// composes like the software device (it can be moved between threads).
fn assert_signer_shape<T: DeviceSigner + Send + Sync + 'static>() {}

/// A store-backed key signs through every entry point, verifies through the
/// normal verifier, and is refused by a different device's key.
#[test]
fn a_stored_key_signs_and_a_stranger_store_refuses_its_signatures() {
    assert_signer_shape::<KeystoreSigner>();

    let alice_dir = tempfile::tempdir().expect("tempdir");
    let bob_dir = tempfile::tempdir().expect("tempdir");
    let alice = KeystoreSigner::create(alice_dir.path()).expect("create alice");
    let bob = KeystoreSigner::create(bob_dir.path()).expect("create bob");

    // The abstraction is what the entry points take; the concrete type coerces
    // to it, and so does a trait object.
    let signer: &dyn DeviceSigner = &alice;

    let tx_id = uvo_crypto::sha256(b"store-backed transaction");
    let tx_signature = sign_tx(signer, tx_id);
    assert_eq!(tx_signature.algorithm, SUITE_HYBRID_ED25519_ML_DSA_65);
    verify_tx(&alice.verifying().to_bytes(), tx_id, &tx_signature.bytes)
        .expect("the store-backed transaction signature verifies");
    assert!(
        verify_tx(&bob.verifying().to_bytes(), tx_id, &tx_signature.bytes).is_err(),
        "a different device's verifier must refuse the signature"
    );

    let mandate_id = uvo_crypto::sha256(b"store-backed mandate");
    let mandate_signature = sign_mandate(&alice, mandate_id);
    verify_mandate(
        &alice.verifying().to_bytes(),
        mandate_id,
        &mandate_signature.bytes,
    )
    .expect("the store-backed mandate signature verifies");
    assert!(
        verify_mandate(
            &bob.verifying().to_bytes(),
            mandate_id,
            &mandate_signature.bytes
        )
        .is_err(),
        "a different device's verifier must refuse the mandate signature"
    );

    // Two stores are two devices: distinct public halves, distinct identities.
    assert_ne!(alice.verifying().to_bytes(), bob.verifying().to_bytes());
    assert_ne!(DeviceSigner::id(&alice), DeviceSigner::id(&bob));
}

/// Signing is deterministic: the same store signs the same bytes twice, and a
/// reopened store is the same device signing the same bytes again.
#[test]
fn signing_is_deterministic_across_calls_and_across_reopens() {
    let dir = tempfile::tempdir().expect("tempdir");
    let first = KeystoreSigner::create(dir.path()).expect("create");

    let message = uvo_crypto::sha256(b"a deterministic message");
    let once = first.sign(TX_CONTEXT, message.as_bytes());
    let twice = first.sign(TX_CONTEXT, message.as_bytes());
    assert_eq!(
        once.bytes, twice.bytes,
        "two signings must be byte-identical"
    );

    // Reopening unseals the same seed: same device, same identifier, same bytes.
    let reopened = KeystoreSigner::open(dir.path()).expect("reopen");
    assert_eq!(
        reopened.verifying().to_bytes(),
        first.verifying().to_bytes(),
        "a reopened store is the same device"
    );
    assert_eq!(DeviceSigner::id(&reopened), DeviceSigner::id(&first));
    let again = reopened.sign(TX_CONTEXT, message.as_bytes());
    assert_eq!(
        again.bytes, once.bytes,
        "a reopen must not change the signature"
    );
    verify_tx(&reopened.verifying().to_bytes(), message, &again.bytes)
        .expect("the reproduced signature verifies");
}

/// Creating a second key where one exists is refused, and the refusal leaves
/// the existing key untouched.
#[test]
fn creating_over_an_existing_key_is_refused_and_changes_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let original = KeystoreSigner::create(dir.path()).expect("create");
    let before = fs::read(dir.path().join(KEY_FILE_NAME)).expect("read store");

    assert!(
        KeystoreSigner::create(dir.path()).is_err(),
        "a create over an existing key store must be refused"
    );

    assert_eq!(
        fs::read(dir.path().join(KEY_FILE_NAME)).expect("read store"),
        before,
        "the refused create must not touch the existing store"
    );
    let reopened = KeystoreSigner::open(dir.path()).expect("reopen");
    assert_eq!(
        reopened.verifying().to_bytes(),
        original.verifying().to_bytes()
    );
}

/// A store that is not there, or is not a store, cannot be opened.
#[test]
fn an_absent_or_alien_store_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    // An empty directory: the store file is absent, which is the SPECIFIC
    // refusal `NotFound`, not the generic "could not be read" (the two name
    // different operator actions, and only this assertion separates them).
    match KeystoreSigner::open(dir.path()) {
        Err(uvo_types::UvoError::NotFound(_)) => {}
        Err(other) => panic!("an absent store must be NotFound, got {other:?}"),
        Ok(_) => panic!("an empty directory must not open a device key"),
    }

    let store = dir.path().join(KEY_FILE_NAME);
    fs::write(&store, b"this is not a UVO key store").expect("write alien store");
    assert!(
        KeystoreSigner::open(dir.path()).is_err(),
        "a file that is not a store must be refused"
    );
}

/// On Windows the file is a DPAPI blob: it carries the DPAPI provider GUID,
/// and **no** 32-byte window of it rebuilds the signer's key — the raw seed is
/// not on the disk, in any position.
#[cfg(windows)]
#[test]
fn the_sealed_store_on_disk_does_not_contain_the_key() {
    use uvo_hide::Device;

    /// The store file's magic, frozen here so a format change is a visible break.
    const MAGIC: &[u8; 8] = b"UVOKEYS1";

    /// The DPAPI provider GUID `{df9d8cd0-1501-11d1-8c7a-00c04fc297eb}`, in the
    /// little-endian layout a DPAPI blob header uses.
    const DPAPI_PROVIDER_GUID: [u8; 16] = [
        0xd0, 0x8c, 0x9d, 0xdf, 0x01, 0x15, 0xd1, 0x11, 0x8c, 0x7a, 0x00, 0xc0, 0x4f, 0xc2, 0x97,
        0xeb,
    ];

    let dir = tempfile::tempdir().expect("tempdir");
    let signer = KeystoreSigner::create(dir.path()).expect("create");
    let bytes = fs::read(dir.path().join(KEY_FILE_NAME)).expect("read store");

    assert!(bytes.starts_with(MAGIC), "the store opens with its magic");
    assert_eq!(bytes[MAGIC.len()], 1, "protection kind 1 is a DPAPI blob");
    assert!(
        bytes
            .windows(16)
            .any(|window| window == &DPAPI_PROVIDER_GUID[..]),
        "the sealed payload must be a DPAPI blob (its provider GUID is absent)"
    );

    let public = signer.verifying().to_bytes();
    let mut windows = 0usize;
    for (offset, window) in bytes.windows(32).enumerate() {
        windows += 1;
        let mut candidate = [0u8; 32];
        candidate.copy_from_slice(window);
        if let Ok(device) = Device::from_seed(&candidate) {
            assert_ne!(
                device.verifying().to_bytes(),
                public,
                "the seed is recoverable from the on-disk store at offset {offset}"
            );
        }
    }
    assert!(
        windows > 0,
        "the scan must have inspected at least one window"
    );
}

/// On Unix the protection is the file mode: a created store is owner-only.
#[cfg(unix)]
#[test]
fn the_store_file_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    KeystoreSigner::create(dir.path()).expect("create");
    let mode = fs::metadata(dir.path().join(KEY_FILE_NAME))
        .expect("metadata")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "the key file must be owner-only");
}

/// On Unix a store whose permissions are wider than the owner's is refused.
#[cfg(unix)]
#[test]
fn a_widened_store_is_refused() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    KeystoreSigner::create(dir.path()).expect("create");
    let store = dir.path().join(KEY_FILE_NAME);
    fs::set_permissions(&store, fs::Permissions::from_mode(0o644)).expect("widen");
    assert!(
        KeystoreSigner::open(dir.path()).is_err(),
        "a key file readable by others must not be opened"
    );
}

/// The store path the caller passes is a directory that `create` brings into
/// existence; the key lands in the documented file inside it.
#[test]
fn create_makes_the_store_directory_and_lands_the_documented_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let nested = dir.path().join("sub").join("store");
    KeystoreSigner::create(&nested).expect("create in a fresh nested directory");
    assert!(nested.join(KEY_FILE_NAME).is_file());
    KeystoreSigner::open(&nested).expect("open the nested store");
}
