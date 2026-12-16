//! A device signer whose key is sealed by the operating system's own store.
//!
//! This is the first implementation of the [`DeviceSigner`] seam that is not
//! the software [`Device`]: the seam is the socket, and this module is a plug
//! that keeps the signing key in a store the operating system owns instead of
//! in the process that calls `sign`. What it buys and what it does **not** buy
//! are stated here explicitly, because the difference is exactly the distance
//! recorded in `docs/decisions/0017-hardware-key-platform.md` (GD-0017).
//!
//! ## What the store protects, platform by platform
//!
//! * **Windows.** The 32-byte HIDE seed is sealed with the operating system's
//!   Data Protection API — `CryptProtectData` / `CryptUnprotectData`
//!   (`crypt32.dll`) — before anything is written to disk. The blob is bound
//!   to the calling user's Windows profile: another user account, and another
//!   machine, cannot unseal it, and tampering is refused (the blob is
//!   integrity-protected). This is an operating-system facility, not
//!   cryptography invented here; UVO still adds no primitive of its own.
//! * **Elsewhere (Unix).** The file store holds the seed **as-is** with
//!   `0600` creation permissions, and a store whose permissions are wider than
//!   the owner's is refused on open. File permissions are access control, not
//!   encryption: **this half is not hardware protection and it is not even
//!   at-rest encryption.** Any process running as the owning user — and root
//!   unconditionally — can read the key.
//!
//! ## What the store does NOT protect — read this before relying on it
//!
//! * **It is not a secure element, a TPM, an HSM or a platform keystore with
//!   non-extractable keys.** The seed is unsealed into this process at
//!   [`KeystoreSigner::open`] and the signer then holds the derived HIDE
//!   signing identity in memory (HIDE zeroizes its secret material on drop).
//!   DPAPI protects the key **at rest**; a process running as the same user
//!   can ask DPAPI to unseal the same blob. GD-0017's hardware criterion —
//!   Design 1 of `docs/status/2026-12-13-hybrid-split-designs.md`, one element
//!   holding both halves with no export path — therefore **stays open**; this
//!   module is Design 3 ("both halves non-exportable, enforced by the
//!   platform") with the platform guarantee reduced to at-rest sealing.
//! * **The absence of an export path is real, and it is the part that is
//!   pinned by tests.** No public item here returns the seed, the HIDE
//!   signing identity, or any other form of the private key: the public
//!   surface is the two constructors, the [`DeviceSigner`] methods, and the
//!   file name. The `compile_fail` doctests on this module and on the trait
//!   itself fail if that ever stops being true.
//! * **A stolen machine with a live user session is a stolen key.** Sealing
//!   raises the cost of reading the key off the disk; it does not survive
//!   compromise of the user's profile.
//!
//! ## The store file
//!
//! One file, [`KEY_FILE_NAME`], inside the directory the caller names: an
//! 8-byte magic, a one-byte protection kind (DPAPI or plain-owner-only — a
//! store sealed on one platform is refused by the other), then the sealed
//! payload. The format is internal to this crate; it is not a wire format and
//! carries no floated or non-deterministic value.
//!
//! Creating a store where a key already exists is refused — a device key is
//! never silently overwritten — and a store that fails to unseal is refused
//! rather than re-created.
//!
//! ## Signing through the seam
//!
//! ```no_run
//! use std::path::Path;
//!
//! use uvo_hide::{keystore::KeystoreSigner, sign_tx, uvo_crypto, DeviceSigner};
//!
//! let signer = KeystoreSigner::create(Path::new("my-device-store")).expect("create");
//! let tx_id = uvo_crypto::sha256(b"a transaction");
//! let signature = sign_tx(&signer, tx_id);
//! assert_eq!(signature.algorithm, uvo_crypto::SUITE_HYBRID_ED25519_ML_DSA_65);
//! uvo_hide::verify_tx(&signer.verifying().to_bytes(), tx_id, &signature.bytes)
//!     .expect("the store-backed signature verifies through the normal verifier");
//! ```
//!
//! ## The export path does not compile
//!
//! ```compile_fail
//! use std::path::Path;
//!
//! use uvo_hide::keystore::KeystoreSigner;
//!
//! let signer = KeystoreSigner::open(Path::new("my-device-store")).unwrap();
//! let seed: [u8; 32] = signer.seed(); // no such method: the key never crosses the seam
//! ```

use std::fs;
use std::io::Write;
use std::path::Path;

use hide_sign::VerifyingIdentity;
use uvo_crypto::Signature;
use uvo_types::UvoError;

use crate::{Device, DeviceSigner};

/// The file, inside the store directory, that holds the sealed device key.
pub const KEY_FILE_NAME: &str = "device-key.bin";

/// The 8-byte magic every store file starts with.
const MAGIC: &[u8; 8] = b"UVOKEYS1";

/// Protection kind: the payload is a Windows DPAPI blob.
#[cfg(windows)]
const KIND_DPAPI: u8 = 1;
/// Protection kind: the payload is the seed itself, owner-only permissions.
#[cfg(unix)]
const KIND_OWNER_ONLY: u8 = 2;

/// A [`DeviceSigner`] whose key is sealed in an operating-system store.
///
/// See the module documentation for what the store protects on each platform,
/// and for the properties it deliberately does not claim (no secure element,
/// no non-extractability — GD-0017 stays open).
///
/// The type exposes the seam and nothing else: there is no accessor for the
/// seed or for the HIDE signing identity behind it, on purpose. The signing
/// key is unsealed inside [`KeystoreSigner::open`] / [`KeystoreSigner::create`]
/// and never leaves the type again.
pub struct KeystoreSigner {
    /// The unsealed signing device. Private: nothing hands it out.
    device: Device,
}

impl KeystoreSigner {
    /// Create a brand-new device and seal it into `store_dir`.
    ///
    /// The store directory is created if it does not exist. Refuses when a key
    /// store is already present — a device key is never overwritten.
    pub fn create(store_dir: &Path) -> Result<KeystoreSigner, UvoError> {
        let path = store_dir.join(KEY_FILE_NAME);
        if path.exists() {
            return Err(UvoError::InvalidValue {
                field: "keystore",
                reason: "a device key already exists here; refusing to overwrite one",
            });
        }
        fs::create_dir_all(store_dir).map_err(|_| UvoError::InvalidValue {
            field: "keystore",
            reason: "the store directory could not be created",
        })?;

        // The store's own key generation: the seed is created here and sealed
        // immediately; it is never returned to the caller.
        // key-material-ok: store key generation, sealed at once, never handed out.
        let device = Device::generate()?;
        let sealed = seal(&device.seed())?;
        write_store(&path, &sealed)?;
        Ok(KeystoreSigner { device })
    }

    /// Open the device sealed in `store_dir`.
    ///
    /// The sealed material is unsealed inside this constructor; the seed is
    /// never returned. A store with an unknown header, a protection kind from
    /// another platform, a tampered payload, or (on Unix) permissions wider
    /// than the owner's is refused.
    pub fn open(store_dir: &Path) -> Result<KeystoreSigner, UvoError> {
        let path = store_dir.join(KEY_FILE_NAME);
        let bytes = fs::read(&path).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => UvoError::NotFound("device key store"),
            _ => UvoError::Malformed("device key store could not be read"),
        })?;
        check_store_permissions(&path)?;
        let payload = split_header(&bytes)?;
        let seed = unseal(payload)?;

        // Rebuilding the device from its unsealed seed: the seed comes from the
        // sealed store inside this constructor, never from a caller and never
        // back out of the signer.
        // key-material-ok: unseal path of this store, consumed inside the signer.
        let device = Device::from_seed(&seed)?;
        Ok(KeystoreSigner { device })
    }
}

impl DeviceSigner for KeystoreSigner {
    fn verifying(&self) -> VerifyingIdentity {
        self.device.verifying()
    }

    fn sign(&self, context: &[u8], message: &[u8]) -> Signature {
        self.device.sign(context, message)
    }
}

/// The protection kind this build writes.
#[cfg(windows)]
const fn protection_kind() -> u8 {
    KIND_DPAPI
}

/// The protection kind this build writes.
#[cfg(unix)]
const fn protection_kind() -> u8 {
    KIND_OWNER_ONLY
}

/// Seal a seed for this platform.
#[cfg(windows)]
fn seal(seed: &[u8; 32]) -> Result<Vec<u8>, UvoError> {
    dpapi::protect(seed)
}

/// Seal a seed for this platform.
///
/// On Unix the payload is the seed itself; the protection is the file
/// permissions set by [`write_store`], and the module documentation states
/// plainly that this is not encryption and not hardware.
#[cfg(unix)]
fn seal(seed: &[u8; 32]) -> Result<Vec<u8>, UvoError> {
    Ok(seed.to_vec())
}

/// Unseal a payload produced by [`seal`] on this platform.
#[cfg(windows)]
fn unseal(payload: &[u8]) -> Result<[u8; 32], UvoError> {
    let plaintext = dpapi::unprotect(payload)?;
    plaintext.try_into().map_err(|_| {
        UvoError::Malformed("device key store unsealed to something that is not a 32-byte seed")
    })
}

/// Unseal a payload produced by [`seal`] on this platform.
#[cfg(unix)]
fn unseal(payload: &[u8]) -> Result<[u8; 32], UvoError> {
    payload.try_into().map_err(|_| {
        UvoError::Malformed("device key store unsealed to something that is not a 32-byte seed")
    })
}

/// Check the store header and return the sealed payload.
fn split_header(bytes: &[u8]) -> Result<&[u8], UvoError> {
    if !bytes.starts_with(MAGIC) {
        return Err(UvoError::Malformed(
            "device key store has an unrecognised header",
        ));
    }
    match bytes.get(MAGIC.len()) {
        Some(&kind) if kind == protection_kind() => Ok(&bytes[MAGIC.len() + 1..]),
        Some(_) => Err(UvoError::Malformed(
            "device key store was sealed on a different platform and cannot be unsealed here",
        )),
        None => Err(UvoError::Malformed(
            "device key store has an unrecognised header",
        )),
    }
}

/// Write `sealed` behind the magic and the kind byte, owner-only.
fn write_store(path: &Path, sealed: &[u8]) -> Result<(), UvoError> {
    let mut bytes = Vec::with_capacity(MAGIC.len() + 1 + sealed.len());
    bytes.extend_from_slice(MAGIC);
    bytes.push(protection_kind());
    bytes.extend_from_slice(sealed);
    write_owner_only(path, &bytes)
}

/// Create `path` with owner-only permissions and write `bytes` completely.
///
/// The file is created with `create_new`, so an existing key file is never
/// overwritten even under a race; on a write failure the half-written file is
/// removed rather than left behind as a store that can never be opened.
fn write_owner_only(path: &Path, bytes: &[u8]) -> Result<(), UvoError> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|_| UvoError::InvalidValue {
        field: "keystore",
        reason: "the key file could not be created",
    })?;
    if file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .is_err()
    {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(UvoError::Malformed(
            "the key file could not be written completely",
        ));
    }
    Ok(())
}

/// On Unix, refuse a key file that is readable by anyone but its owner.
#[cfg(unix)]
fn check_store_permissions(path: &Path) -> Result<(), UvoError> {
    use std::os::unix::fs::PermissionsExt;

    let metadata = fs::metadata(path)
        .map_err(|_| UvoError::Malformed("device key store metadata could not be read"))?;
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(UvoError::InvalidValue {
            field: "keystore",
            reason: "the key file is readable beyond its owner; refusing to open it",
        });
    }
    Ok(())
}

/// On Windows the seal binds the file to the user profile; the mode bits carry
/// no protection, so there is nothing to check here.
#[cfg(windows)]
fn check_store_permissions(_path: &Path) -> Result<(), UvoError> {
    Ok(())
}

/// The Windows Data Protection API, called through its documented C entry
/// points. No cryptography is implemented here: `crypt32.dll` does the work.
#[cfg(windows)]
#[allow(unsafe_code)]
mod dpapi {
    use uvo_types::UvoError;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    /// The description DPAPI stores beside the blob (a label, not key material).
    const DESCRIPTION: &str = "UVO device signing seed";

    /// `CRYPTPROTECT_UI_FORBIDDEN` is 1 in the Windows headers; the flags word
    /// is a plain `u32` in the FFI signature.
    const NO_UI: u32 = CRYPTPROTECT_UI_FORBIDDEN;

    fn wide_nul(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(core::iter::once(0)).collect()
    }

    /// Free an output buffer DPAPI allocated with its own allocator.
    ///
    /// Called only on a successful call, where DPAPI always returns an
    /// allocation for the output blob (it never leaves the out-parameter null
    /// and without an allocation when it succeeds).
    ///
    /// # Safety
    ///
    /// `pointer` must be an allocation returned by DPAPI in an output blob
    /// (a `LocalAlloc` allocation, freed with `LocalFree`), and it must not be
    /// freed twice.
    unsafe fn free_blob(pointer: *mut u8) {
        // SAFETY: the caller guarantees the pointer came from DPAPI's output
        // blob; LocalFree accepts a LocalAlloc handle and the result is
        // discarded (null on success, unchanged on failure, which is
        // unrecoverable here and reported by nothing).
        unsafe {
            LocalFree(pointer as *mut core::ffi::c_void);
        }
    }

    /// Seal `plaintext` into a DPAPI blob bound to this user profile.
    pub(super) fn protect(plaintext: &[u8]) -> Result<Vec<u8>, UvoError> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: plaintext.len() as u32,
            pbData: plaintext.as_ptr() as *mut u8,
        };
        let description = wide_nul(DESCRIPTION);
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: core::ptr::null_mut(),
        };
        // SAFETY: `input` and `description` outlive the call and DPAPI only
        // reads them (`pbData` is `*mut` in the C header but the API treats the
        // input as read-only), the reserved and prompt pointers are documented
        // to be nullable, and `output` is a valid out-parameter. On success
        // DPAPI allocates `output.pbData` with LocalAlloc; it is copied out and
        // freed below, on every path.
        let ok = unsafe {
            CryptProtectData(
                &input,
                description.as_ptr(),
                core::ptr::null(),
                core::ptr::null(),
                core::ptr::null(),
                NO_UI,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(UvoError::Malformed(
                "Windows DPAPI refused to seal the device seed",
            ));
        }
        // SAFETY: the call succeeded, so DPAPI filled `output` with a readable
        // allocation of `cbData` bytes; the slice borrows it only for the copy.
        let blob =
            unsafe { core::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
        // SAFETY: `output.pbData` is the LocalAlloc allocation from the call
        // above, and this is the only free of it.
        unsafe {
            free_blob(output.pbData);
        }
        Ok(blob)
    }

    /// Unseal a DPAPI blob produced by [`protect`] for this user profile.
    pub(super) fn unprotect(blob: &[u8]) -> Result<Vec<u8>, UvoError> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: blob.len() as u32,
            pbData: blob.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: core::ptr::null_mut(),
        };
        // SAFETY: as in `protect`; the description out-parameter is documented
        // as optional and is passed null so DPAPI allocates no string here.
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                core::ptr::null_mut(),
                core::ptr::null(),
                core::ptr::null(),
                core::ptr::null(),
                NO_UI,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(UvoError::Malformed(
                "Windows DPAPI refused to unseal the device key store",
            ));
        }
        // SAFETY: as in `protect`: success means a readable LocalAlloc buffer
        // of `cbData` bytes, borrowed only for the copy.
        let plaintext =
            unsafe { core::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
        // SAFETY: the only free of the allocation from the call above.
        unsafe {
            free_blob(output.pbData);
        }
        Ok(plaintext)
    }

    #[cfg(test)]
    mod tests {
        use super::wide_nul;

        /// The description is handed to DPAPI as a `*const u16` C string, so it
        /// MUST be NUL-terminated: an unterminated buffer is read past its end
        /// by the API. This pins the terminator; nothing else observes the
        /// description (DPAPI stores it as a label and never returns it).
        #[test]
        fn the_description_is_nul_terminated() {
            assert_eq!(wide_nul("ab"), vec![0x61, 0x62, 0x00]);
            assert_eq!(wide_nul(""), vec![0x00]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A distinctive, non-repeating 32-byte seed for the seal/unseal tests.
    fn test_seed() -> [u8; 32] {
        core::array::from_fn(|i| (i as u8) ^ 0xA5)
    }

    /// A directory with a raw store file of exactly the given bytes, owner-only
    /// on Unix so the header checks are not masked by the permission check.
    fn store_with(dir: &Path, bytes: &[u8]) {
        let path = dir.join(KEY_FILE_NAME);
        fs::write(&path, bytes).expect("write raw store");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("chmod");
        }
    }

    /// The seal/unseal round-trip returns the exact seed, on both platforms.
    #[test]
    fn sealing_round_trips_the_seed() {
        let seed = test_seed();
        let sealed = seal(&seed).expect("seal");
        assert_eq!(unseal(&sealed).expect("unseal"), seed);
    }

    /// On Windows the sealed bytes are a DPAPI blob, not the seed: no 32-byte
    /// window of the blob equals the seed, and the blob changes between two
    /// seals of the same seed (DPAPI mixes fresh randomness in), while still
    /// unsealing to the same value.
    #[cfg(windows)]
    #[test]
    fn the_dpapi_blob_is_not_the_seed() {
        let seed = test_seed();
        let first = seal(&seed).expect("seal");
        assert!(
            !first.windows(32).any(|window| window == &seed[..]),
            "the raw seed must not appear anywhere in the sealed blob"
        );
        let second = seal(&seed).expect("seal again");
        assert_ne!(
            first, second,
            "two seals of one seed differ (randomised blob)"
        );
        assert_eq!(unseal(&first).expect("unseal"), seed);
        assert_eq!(unseal(&second).expect("unseal"), seed);
    }

    /// A stable, empty store payload cannot unseal to a seed: an empty blob
    /// (tampered or foreign) is refused rather than read. This is the check
    /// that is platform-independent only for empty input; on Windows any
    /// tampering is caught by DPAPI's integrity check.
    #[test]
    fn an_empty_payload_is_refused() {
        assert!(unseal(&[]).is_err());
    }

    /// A payload that decrypts (or, on Unix, reads) to the wrong length is
    /// refused: a store must hold exactly one 32-byte seed.
    #[cfg(windows)]
    #[test]
    fn an_unsealed_payload_of_the_wrong_length_is_refused() {
        let sealed = dpapi::protect(b"not a 32-byte seed").expect("protect");
        assert!(unseal(&sealed).is_err());
    }

    /// The same wrong-length refusal on Unix, where no seal step exists.
    #[cfg(unix)]
    #[test]
    fn a_payload_of_the_wrong_length_is_refused() {
        assert!(unseal(b"too short").is_err());
        assert!(unseal(&[0u8; 33]).is_err());
    }

    /// The three header refusals, each with its own message: bad magic, a
    /// missing kind byte, and a kind byte from the other platform.
    #[test]
    fn the_store_header_is_checked() {
        let dir = tempfile::tempdir().expect("tempdir");

        store_with(dir.path(), b"NOT-A-KEY-STORE-AT-ALL");
        assert!(matches!(
            KeystoreSigner::open(dir.path()),
            Err(UvoError::Malformed(
                "device key store has an unrecognised header"
            ))
        ));

        store_with(dir.path(), MAGIC);
        assert!(matches!(
            KeystoreSigner::open(dir.path()),
            Err(UvoError::Malformed(
                "device key store has an unrecognised header"
            ))
        ));

        let mut wrong_kind = Vec::from(MAGIC.as_slice());
        wrong_kind.push(0x7f);
        wrong_kind.extend_from_slice(b"payload");
        store_with(dir.path(), &wrong_kind);
        assert!(matches!(
            KeystoreSigner::open(dir.path()),
            Err(UvoError::Malformed(
                "device key store was sealed on a different platform and cannot be unsealed here"
            ))
        ));
    }

    /// A created store records the platform's protection kind, with the kind
    /// literals pinned: 1 = DPAPI, 2 = owner-only.
    #[test]
    fn a_created_store_records_the_platform_kind() {
        let dir = tempfile::tempdir().expect("tempdir");
        KeystoreSigner::create(dir.path()).expect("create");
        let bytes = fs::read(dir.path().join(KEY_FILE_NAME)).expect("read store");
        assert!(bytes.starts_with(MAGIC));
        #[cfg(windows)]
        assert_eq!(bytes[MAGIC.len()], 1);
        #[cfg(unix)]
        assert_eq!(bytes[MAGIC.len()], 2);
    }

    /// On Unix, a store whose permissions are wider than the owner's is
    /// refused outright — before the header is even consulted.
    #[cfg(unix)]
    #[test]
    fn a_world_readable_store_is_refused() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("tempdir");
        store_with(dir.path(), &[]);
        let path = dir.path().join(KEY_FILE_NAME);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("widen");
        assert!(matches!(
            KeystoreSigner::open(dir.path()),
            Err(UvoError::InvalidValue {
                field: "keystore",
                reason: "the key file is readable beyond its owner; refusing to open it"
            })
        ));
    }
}
