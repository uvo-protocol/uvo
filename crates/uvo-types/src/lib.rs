//! UVO core types: identifiers, exact quantities and the shared error taxonomy.
//!
//! Every economic quantity in UVO is an exact unsigned integer. There is no
//! floating point anywhere in this crate, on purpose: a value protocol that
//! cannot reproduce the same number on two machines is not deterministic
//! (INV-05, INV-15).

#![forbid(unsafe_code)]

use core::fmt;

/// Length of every hash and identifier in UVO (SHA-256 output).
pub const HASH_LEN: usize = 32;

/// A 32-byte hash: a state commitment, transaction id, log root or object id.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hash32(pub [u8; HASH_LEN]);

impl Hash32 {
    /// The all-zero hash, used as "no value" and as the predecessor of a root.
    pub const ZERO: Hash32 = Hash32([0u8; HASH_LEN]);

    /// Borrow the raw bytes.
    #[inline]
    pub fn as_bytes(&self) -> &[u8; HASH_LEN] {
        &self.0
    }

    /// Construct from raw bytes.
    #[inline]
    pub fn from_bytes(bytes: [u8; HASH_LEN]) -> Self {
        Hash32(bytes)
    }

    /// Lower-case hexadecimal.
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    /// Parse lower- or upper-case hexadecimal.
    pub fn from_hex(text: &str) -> Result<Self, UvoError> {
        let bytes = hex::decode(text).map_err(|_| UvoError::InvalidHex)?;
        if bytes.len() != HASH_LEN {
            return Err(UvoError::InvalidLength {
                expected: HASH_LEN,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; HASH_LEN];
        out.copy_from_slice(&bytes);
        Ok(Hash32(out))
    }

    /// True when every byte is zero.
    pub fn is_zero(&self) -> bool {
        self.0 == [0u8; HASH_LEN]
    }
}

impl fmt::Display for Hash32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Hash32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Hash32({})", &self.to_hex()[..16])
    }
}

macro_rules! id_newtype {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name([u8; HASH_LEN]);

        impl $name {
            /// The all-zero value.
            pub const ZERO: Self = Self([0u8; HASH_LEN]);

            /// Borrow the raw bytes.
            #[inline]
            pub fn as_bytes(&self) -> &[u8; HASH_LEN] {
                &self.0
            }

            /// Construct from raw bytes.
            #[inline]
            pub fn from_bytes(bytes: [u8; HASH_LEN]) -> Self {
                Self(bytes)
            }

            /// Construct from a full hash.
            #[inline]
            pub fn from_hash(hash: Hash32) -> Self {
                Self(hash.0)
            }

            /// Raw hash view.
            #[inline]
            pub fn to_hash(self) -> Hash32 {
                Hash32(self.0)
            }

            /// Lower-case hexadecimal.
            pub fn to_hex(&self) -> String {
                hex::encode(self.0)
            }

            /// Parse hexadecimal.
            pub fn from_hex(text: &str) -> Result<Self, UvoError> {
                let bytes = hex::decode(text).map_err(|_| UvoError::InvalidHex)?;
                if bytes.len() != HASH_LEN {
                    return Err(UvoError::InvalidLength {
                        expected: HASH_LEN,
                        actual: bytes.len(),
                    });
                }
                let mut out = [0u8; HASH_LEN];
                out.copy_from_slice(&bytes);
                Ok(Self(out))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.to_hex())
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), &self.to_hex()[..16])
            }
        }
    };
}

id_newtype!(
    /// A stable identity (the HIDE log root). Never a key, never a device.
    EntityId
);
id_newtype!(
    /// One device of an identity (the SHA-256 of a device verifying key).
    DeviceId
);
id_newtype!(
    /// An asset class — the unit-of-value namespace (e.g. "TEST", "USD-EUR").
    AssetClassId
);
id_newtype!(
    /// A value object: the thing that is owned, transferred and settled.
    ObjectId
);
id_newtype!(
    /// An economic domain: a separately-finalised economic space (INV-10).
    DomainId
);
id_newtype!(
    /// A chain (ledger instance) inside a domain.
    ChainId
);
id_newtype!(
    /// A signed, scoped, revocable authority granted by a principal (INV-09).
    MandateId
);
id_newtype!(
    /// The identifier of a transaction: the hash of its canonical body.
    TxId
);
id_newtype!(
    /// A lock / encumbrance over one or more value objects (INV-13).
    LockId
);

/// An exact, non-negative value quantity. Never a float (INV-15).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Quantity(pub u128);

impl Quantity {
    /// Zero.
    pub const ZERO: Quantity = Quantity(0);

    /// Wrap an integer.
    #[inline]
    pub fn new(value: u128) -> Self {
        Quantity(value)
    }

    /// The integer value.
    #[inline]
    pub fn value(self) -> u128 {
        self.0
    }

    /// True when the quantity is zero.
    #[inline]
    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// Checked addition (INV-01 arithmetic must never silently wrap).
    pub fn checked_add(self, other: Quantity) -> Result<Quantity, UvoError> {
        self.0
            .checked_add(other.0)
            .map(Quantity)
            .ok_or(UvoError::QuantityOverflow)
    }

    /// Checked subtraction.
    pub fn checked_sub(self, other: Quantity) -> Result<Quantity, UvoError> {
        self.0
            .checked_sub(other.0)
            .map(Quantity)
            .ok_or(UvoError::QuantityUnderflow)
    }
}

impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Debug for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Quantity({})", self.0)
    }
}

/// The UVO error taxonomy shared by every crate.
#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone)]
pub enum UvoError {
    /// A hexadecimal string was not valid hex.
    #[error("invalid hexadecimal input")]
    InvalidHex,
    /// A byte string had the wrong length for its type.
    #[error("invalid length: expected {expected}, got {actual}")]
    InvalidLength {
        /// Length demanded by the type.
        expected: usize,
        /// Length actually supplied.
        actual: usize,
    },
    /// A field was missing from an encoded value.
    #[error("missing required field: {0}")]
    MissingField(&'static str),
    /// A field appeared more than once where it must be unique.
    #[error("duplicate field: {0}")]
    DuplicateField(&'static str),
    /// A value was outside its allowed domain.
    #[error("invalid value for {field}: {reason}")]
    InvalidValue {
        /// The field name.
        field: &'static str,
        /// Why it was refused.
        reason: &'static str,
    },
    /// Quantity arithmetic overflowed.
    #[error("quantity overflow")]
    QuantityOverflow,
    /// Quantity arithmetic would go negative.
    #[error("quantity underflow")]
    QuantityUnderflow,
    /// The canonical encoding was not canonical.
    #[error("non-canonical encoding: {0}")]
    NonCanonical(&'static str),
    /// The encoded form was malformed.
    #[error("malformed encoding: {0}")]
    Malformed(&'static str),
    /// A referenced item did not exist.
    #[error("not found: {0}")]
    NotFound(&'static str),
    /// An error raised by the HIDE identity layer.
    #[error("HIDE identity error: {0}")]
    HideIdentity(String),
    /// The operation is not implemented for this input.
    #[error("unsupported: {0}")]
    Unsupported(&'static str),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_hex_roundtrip() {
        let h = Hash32::from_bytes([7u8; HASH_LEN]);
        let parsed = Hash32::from_hex(&h.to_hex()).expect("roundtrip");
        assert_eq!(h, parsed);
    }

    #[test]
    fn short_hex_is_refused() {
        assert!(Hash32::from_hex("00").is_err());
    }

    #[test]
    fn quantity_overflow_is_an_error_not_a_wrap() {
        let max = Quantity::new(u128::MAX);
        assert_eq!(
            max.checked_add(Quantity::new(1)),
            Err(UvoError::QuantityOverflow)
        );
    }

    #[test]
    fn quantity_never_goes_negative() {
        assert_eq!(
            Quantity::new(1).checked_sub(Quantity::new(2)),
            Err(UvoError::QuantityUnderflow)
        );
    }
}
