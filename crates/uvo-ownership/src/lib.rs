//! Ownership: the rights an owner holds over a value object, and the locks and
//! encumbrances that can suspend those rights (INV-13).
//!
//! Ownership in UVO belongs to an **identity**, never to a device. That is what
//! makes recovery work: replacing every device leaves ownership untouched
//! (INV-18), because the owner field never named a device in the first place.

#![forbid(unsafe_code)]

use uvo_format::{Decode, Encode, MapReader};
use uvo_types::{EntityId, LockId, ObjectId, UvoError};

/// A right over a value object.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Right {
    /// Move the object to another owner.
    Transfer,
    /// Consume (burn) the object.
    Consume,
    /// Place a lock on the object.
    Encumber,
    /// Redeem a claim the object represents.
    Redeem,
    /// Issue more of the asset class.
    Issue,
}

impl Encode for Right {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.uint(match self {
            Right::Transfer => 0,
            Right::Consume => 1,
            Right::Encumber => 2,
            Right::Redeem => 3,
            Right::Issue => 4,
        });
    }
}

impl Decode for Right {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        match decoder.uint()? {
            0 => Ok(Right::Transfer),
            1 => Ok(Right::Consume),
            2 => Ok(Right::Encumber),
            3 => Ok(Right::Redeem),
            4 => Ok(Right::Issue),
            _ => Err(UvoError::Malformed("unknown Right")),
        }
    }
}

/// A lock: an encumbrance that suspends transfer rights over a set of objects.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Lock {
    /// Derived identifier.
    pub id: LockId,
    /// The objects the lock covers.
    pub objects: Vec<ObjectId>,
    /// Who placed the lock (an identity).
    pub holder: EntityId,
    /// Why (free text, never interpreted by the engine).
    pub reason: String,
    /// Optional expiry; `None` means "until explicitly unlocked".
    pub expires_at: Option<u64>,
}

impl Lock {
    /// Derive a lock identifier.
    pub fn derive_id(objects: &[ObjectId], holder: EntityId, reason: &str, nonce: u64) -> LockId {
        let mut parts: Vec<&[u8]> = Vec::with_capacity(objects.len() + 3);
        for object in objects {
            parts.push(object.as_bytes());
        }
        parts.push(holder.as_bytes());
        parts.push(reason.as_bytes());
        let nonce_bytes = nonce.to_be_bytes();
        parts.push(&nonce_bytes);
        LockId::from_hash(uvo_crypto::tagged_hash(b"UVO/1.0 lock", &parts))
    }

    /// True while the lock still suspends the covered objects.
    pub fn is_active(&self, now: u64) -> bool {
        match self.expires_at {
            Some(expiry) => now < expiry,
            None => true,
        }
    }
}

impl Encode for Lock {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(5);
        encoder.uint(1);
        self.id.encode(encoder);
        encoder.uint(2);
        self.objects.encode(encoder);
        encoder.uint(3);
        self.holder.encode(encoder);
        encoder.uint(4);
        encoder.text(&self.reason);
        encoder.uint(5);
        self.expires_at.encode(encoder);
    }
}

impl Decode for Lock {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut id = None;
        let mut objects = None;
        let mut holder = None;
        let mut reason = None;
        let mut expires_at: Option<Option<u64>> = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => id = Some(LockId::decode(decoder)?),
                2 => objects = Some(Vec::<ObjectId>::decode(decoder)?),
                3 => holder = Some(EntityId::decode(decoder)?),
                4 => reason = Some(decoder.text()?.to_owned()),
                5 => expires_at = Some(Option::<u64>::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown Lock field")),
            }
        }
        reader.finish()?;
        Ok(Lock {
            id: id.ok_or(UvoError::MissingField("Lock.id"))?,
            objects: objects.ok_or(UvoError::MissingField("Lock.objects"))?,
            holder: holder.ok_or(UvoError::MissingField("Lock.holder"))?,
            reason: reason.ok_or(UvoError::MissingField("Lock.reason"))?,
            expires_at: expires_at.unwrap_or(None),
        })
    }
}

/// True when `identity` is the owner named by an object's owner field.
pub fn identity_owns(object_owner: EntityId, identity: EntityId) -> bool {
    object_owner == identity
}

/// A loan: the obligation a LEND records.
///
/// A loan is **not** an encumbrance. LEASE and PLEDGE both keep the object in
/// its owner's hands and suspend it with a `Lock`; a LEND *moves possession*, so
/// the borrower owns the object for the term and may spend it. What the engine
/// records is the debt: who lent it, who owes it back, and when it is due. The
/// record is keyed by the object that was lent, which is what makes "at most one
/// outstanding loan per object" (INV-13) checkable in constant time.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Loan {
    /// The identity the object must come home to.
    pub lender: EntityId,
    /// The identity holding the object and owing it back.
    pub borrower: EntityId,
    /// The term end: at or after this timestamp the borrower is in default
    /// until the object is returned.
    pub due: u64,
}

impl Loan {
    /// True while the borrower is in default: the term end has arrived and the
    /// object has not come home. Both ends are inclusive, so a loan due exactly
    /// at `now` is already late.
    pub fn is_defaulted(&self, now: u64) -> bool {
        now >= self.due
    }
}

impl Encode for Loan {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(3);
        encoder.uint(1);
        self.lender.encode(encoder);
        encoder.uint(2);
        self.borrower.encode(encoder);
        encoder.uint(3);
        encoder.uint(self.due);
    }
}

impl Decode for Loan {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut lender = None;
        let mut borrower = None;
        let mut due = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => lender = Some(EntityId::decode(decoder)?),
                2 => borrower = Some(EntityId::decode(decoder)?),
                3 => due = Some(decoder.uint()?),
                _ => return Err(UvoError::Malformed("unknown Loan field")),
            }
        }
        reader.finish()?;
        Ok(Loan {
            lender: lender.ok_or(UvoError::MissingField("Loan.lender"))?,
            borrower: borrower.ok_or(UvoError::MissingField("Loan.borrower"))?,
            due: due.ok_or(UvoError::MissingField("Loan.due"))?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_ids_are_derived_and_distinct() {
        let objects = vec![ObjectId::from_bytes([1u8; 32])];
        let a = Lock::derive_id(&objects, EntityId::from_bytes([2u8; 32]), "escrow", 0);
        let b = Lock::derive_id(&objects, EntityId::from_bytes([2u8; 32]), "escrow", 1);
        assert_ne!(a, b);
    }

    #[test]
    fn lock_roundtrips() {
        let lock = Lock {
            id: LockId::from_bytes([3u8; 32]),
            objects: vec![ObjectId::from_bytes([1u8; 32])],
            holder: EntityId::from_bytes([2u8; 32]),
            reason: "escrow".to_owned(),
            expires_at: Some(100),
        };
        let bytes = uvo_format::to_canonical(&lock);
        let back: Lock = uvo_format::from_canonical(&bytes).unwrap();
        assert_eq!(lock, back);
        assert!(lock.is_active(50));
        assert!(!lock.is_active(100));
    }

    #[test]
    fn loan_roundtrips_and_defaults_at_the_term_end() {
        let loan = Loan {
            lender: EntityId::from_bytes([1u8; 32]),
            borrower: EntityId::from_bytes([2u8; 32]),
            due: 100,
        };
        let bytes = uvo_format::to_canonical(&loan);
        let back: Loan = uvo_format::from_canonical(&bytes).unwrap();
        assert_eq!(loan, back);
        // The boundary is inclusive: due exactly at `now` is already defaulted,
        // and the class of the mutants this pins is `>=` -> `>`.
        assert!(!loan.is_defaulted(99));
        assert!(loan.is_defaulted(100));
        assert!(loan.is_defaulted(101));
    }
}
