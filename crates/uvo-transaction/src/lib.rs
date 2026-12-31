//! Transactions: the deterministic unit of economic change.
//!
//! A transaction is a canonical body whose SHA-256 is its identifier. The
//! identifier binds **everything** that matters — the domain, the chain, the
//! logical time, the nonce and the body — so a signature over the identifier
//! is a signature over all of it. That is the mechanism behind the replay
//! binding to `(domain, chain, entrypoint)` required by the interoperability
//! specification: a transaction signed for one domain cannot be replayed in
//! another, because the domain is inside the hashed bytes (INV-10, INV-12).
//!
//! Signatures are carried in [`SignedTransaction`], outside the hashed body, so
//! the identifier never depends on the crypto layer.
//!
//! ## Who supplies time
//!
//! `timestamp` is a **field of the transaction**, not a reading: it is inside
//! the hashed body, so the engine's only "now" is a value a caller chose and
//! the submitter signed. [`TimeSource`] is the seam for the caller — an
//! **adapter** (a CLI, a node, a test harness) stamps a transaction through
//! [`Transaction::stamped_with`] with a [`FixedClock`] (deterministic, for
//! tests and scenarios) or a [`SystemClock`] (the machine's wall clock).
//! Neither this crate nor `uvo-execution::apply` reads a clock except when an
//! adapter calls [`SystemClock::now`]: the engine's only "now" is the stamp,
//! already inside the bytes it is given (UVO-0005b §3).

#![forbid(unsafe_code)]

use uvo_authority::Mandate;
use uvo_crypto::Signature;
use uvo_format::{Decode, Encode, MapReader};
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, LockId, MandateId, ObjectId,
    Quantity, TxId, UvoError,
};

/// The economic instruction set. One registry, reconciled from the two seed
/// lists in the concept (`spec/execution/instructions.md`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Instruction {
    /// Create new value of an asset class (issuer only).
    Issue,
    /// Move existing value objects.
    Transfer,
    /// Grant a scoped authority.
    Delegate,
    /// Withdraw a granted authority.
    RevokeMandate,
    /// Register or update an identity's trusted device set.
    BindIdentity,
    /// Suspend the transfer right over objects.
    Lock,
    /// Remove a lock.
    Unlock,
    /// Destroy value objects, reducing the total supply of their asset class.
    Burn,
    /// Extinguish owned value objects by exercising their consume right.
    Consume,
    /// Redeem a claim back to its issuer, jointly surrendered by the holder and
    /// honoured by the issuer.
    Redeem,
    /// Atomically swap value between two parties; conservation per leg, joint
    /// two-sided authority.
    Exchange,
    /// Grant a time-bounded right of use over one object to a lessee, who may
    /// release it; the lessor (owner) may not while the term runs.
    Lease,
    /// Encumber one object as collateral in favour of a pledgee, who alone may
    /// release it; a pledge has no term and does not lapse.
    Pledge,
    /// Lend one object to a borrower: possession moves for the term, so the
    /// borrower may spend it, and the engine records the debt (lender, borrower,
    /// due). The object coming home to its lender discharges it.
    Lend,
    /// Record a signed statement one identity publishes about another: a triple
    /// (attester, subject, digest) the engine keeps but never interprets.
    Attest,
    /// Present a recorded attestation: authorised by its attester and, on its
    /// own, effectless -- the presentation is the transaction itself.
    Prove,
}

impl Encode for Instruction {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.uint(*self as u64);
    }
}

impl Decode for Instruction {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        match decoder.uint()? {
            0 => Ok(Instruction::Issue),
            1 => Ok(Instruction::Transfer),
            2 => Ok(Instruction::Delegate),
            3 => Ok(Instruction::RevokeMandate),
            4 => Ok(Instruction::BindIdentity),
            5 => Ok(Instruction::Lock),
            6 => Ok(Instruction::Unlock),
            7 => Ok(Instruction::Burn),
            8 => Ok(Instruction::Consume),
            9 => Ok(Instruction::Redeem),
            10 => Ok(Instruction::Exchange),
            11 => Ok(Instruction::Lease),
            12 => Ok(Instruction::Pledge),
            13 => Ok(Instruction::Lend),
            14 => Ok(Instruction::Attest),
            15 => Ok(Instruction::Prove),
            _ => Err(UvoError::Malformed("unknown Instruction")),
        }
    }
}

/// One output of a transfer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Output {
    /// The new owner.
    pub to: EntityId,
    /// The amount.
    pub amount: Quantity,
}

impl Encode for Output {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(2);
        encoder.uint(1);
        self.to.encode(encoder);
        encoder.uint(2);
        self.amount.encode(encoder);
    }
}

impl Decode for Output {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut to = None;
        let mut amount = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => to = Some(EntityId::decode(decoder)?),
                2 => amount = Some(Quantity::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown Output field")),
            }
        }
        reader.finish()?;
        Ok(Output {
            to: to.ok_or(UvoError::MissingField("Output.to"))?,
            amount: amount.ok_or(UvoError::MissingField("Output.amount"))?,
        })
    }
}

/// One leg of an [`TxBody::Exchange`]: a self-contained transfer half whose
/// inputs and outputs conserve per asset class. Both legs of an exchange commit
/// or fail together (INV-06).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Leg {
    /// The objects this leg consumes.
    pub inputs: Vec<ObjectId>,
    /// The objects this leg creates.
    pub outputs: Vec<Output>,
}

/// The body of a transaction. One variant per instruction.
// `Delegate` carries a whole `Mandate` (at least 320 bytes) and the next
// largest variant 96, which clippy 1.99 reports as `large_enum_variant`. The
// lint's remedy is `Box<Mandate>`, which changes the type of a public field
// that the CLI, the SDK bindings and the conformance harness all build and
// match on, to save bytes in a value that lives for one transaction. Allowed
// here on purpose; boxing it is an interface decision, not a lint fix.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TxBody {
    /// Issue new value of an asset class to an owner.
    Issue {
        /// The asset class to issue.
        asset: AssetClassId,
        /// The recipient.
        to: EntityId,
        /// The amount.
        amount: Quantity,
    },
    /// Transfer value objects.
    Transfer {
        /// The objects consumed.
        inputs: Vec<ObjectId>,
        /// The objects created.
        outputs: Vec<Output>,
        /// A free memo.
        memo: Option<String>,
    },
    /// Grant a mandate.
    Delegate {
        /// The mandate to create.
        mandate: Mandate,
    },
    /// Revoke a mandate.
    RevokeMandate {
        /// The mandate to revoke.
        mandate: MandateId,
        /// A free reason.
        reason: Option<String>,
    },
    /// Register or update an identity's device set.
    BindIdentity {
        /// The identity.
        identity: EntityId,
        /// The HIDE log root (stable across recovery).
        root: Hash32,
        /// The devices trusted now.
        devices: Vec<DeviceId>,
        /// Whether this update is issued through the recovery path.
        via_recovery: bool,
    },
    /// Lock value objects.
    Lock {
        /// The objects to lock.
        objects: Vec<ObjectId>,
        /// Why.
        reason: String,
        /// Optional expiry.
        expires_at: Option<u64>,
    },
    /// Remove a lock.
    Unlock {
        /// The lock to remove.
        lock: LockId,
    },
    /// Destroy owned value objects, reducing the total supply of their asset
    /// class. Authorised by the asset class's issuer -- the mirror of `Issue`.
    Burn {
        /// The objects destroyed.
        objects: Vec<ObjectId>,
    },
    /// Extinguish owned value objects, exercising the consume right over each.
    /// Authorised by the common owner of the objects.
    Consume {
        /// The objects extinguished.
        objects: Vec<ObjectId>,
    },
    /// Redeem a claim: return the covered objects to the asset class's issuer.
    /// Authorised jointly by the common owner (the `Redeem` right) and the
    /// class's issuer (who honours the claim).
    Redeem {
        /// The objects redeemed.
        objects: Vec<ObjectId>,
    },
    /// Atomically swap value between two parties. Each leg conserves per asset
    /// class; every input of both legs must be authorised (by its owner or a
    /// `Transfer` mandate). Both legs commit or fail together (INV-06).
    Exchange {
        /// The first party's leg.
        leg_a: Leg,
        /// The second party's leg.
        leg_b: Leg,
    },
    /// Lease one object to a lessee for a bounded term: the object is
    /// encumbered for the term, the lessee (not the owner) may release it, and
    /// the term is mandatory.
    Lease {
        /// The object leased.
        object: ObjectId,
        /// The counterparty granted the right of use.
        lessee: EntityId,
        /// The term's end (a transaction timestamp); MUST be in the future.
        expires_at: u64,
    },
    /// Pledge one object as collateral in favour of a pledgee. The object is
    /// encumbered with no term; the pledgee -- and no one else -- releases it.
    Pledge {
        /// The object pledged.
        object: ObjectId,
        /// The counterparty in whose favour the object is encumbered.
        pledgee: EntityId,
    },
    /// Lend one object to a borrower. Unlike a lease or a pledge the object is
    /// not encumbered: **possession moves**, so the borrower owns it for the
    /// term and may spend it. The engine records the obligation instead.
    Lend {
        /// The object lent.
        object: ObjectId,
        /// The identity that takes possession and owes the object back.
        borrower: EntityId,
        /// The term's end (a transaction timestamp); MUST be in the future.
        due: u64,
    },
    /// Attest: record a signed statement the **attester** publishes about a
    /// **subject**. The `digest` is opaque -- the engine keeps the statement, it
    /// does not interpret it -- and the same triple is recorded only once.
    Attest {
        /// The identity making the statement; MUST be a signer.
        attester: EntityId,
        /// The identity the statement is about.
        subject: EntityId,
        /// The statement, opaque to the engine.
        digest: Hash32,
    },
    /// Prove: present an attestation that is already recorded. The presenter
    /// MUST be the attestation's attester. Nothing changes: PROVE is the
    /// instruction whose whole content is the signed presentation itself, which
    /// is why it may be repeated as often as its attester likes.
    Prove {
        /// The recorded attestation being presented.
        attestation: Hash32,
    },
}

impl TxBody {
    /// The instruction this body performs.
    pub fn instruction(&self) -> Instruction {
        match self {
            TxBody::Issue { .. } => Instruction::Issue,
            TxBody::Transfer { .. } => Instruction::Transfer,
            TxBody::Delegate { .. } => Instruction::Delegate,
            TxBody::RevokeMandate { .. } => Instruction::RevokeMandate,
            TxBody::BindIdentity { .. } => Instruction::BindIdentity,
            TxBody::Lock { .. } => Instruction::Lock,
            TxBody::Unlock { .. } => Instruction::Unlock,
            TxBody::Burn { .. } => Instruction::Burn,
            TxBody::Consume { .. } => Instruction::Consume,
            TxBody::Redeem { .. } => Instruction::Redeem,
            TxBody::Exchange { .. } => Instruction::Exchange,
            TxBody::Lease { .. } => Instruction::Lease,
            TxBody::Pledge { .. } => Instruction::Pledge,
            TxBody::Lend { .. } => Instruction::Lend,
            TxBody::Attest { .. } => Instruction::Attest,
            TxBody::Prove { .. } => Instruction::Prove,
        }
    }

    fn kind(&self) -> u64 {
        self.instruction() as u64
    }

    fn encode_fields(&self, encoder: &mut uvo_format::Encoder) {
        match self {
            TxBody::Issue { asset, to, amount } => {
                encoder.uint(2);
                asset.encode(encoder);
                encoder.uint(3);
                to.encode(encoder);
                encoder.uint(4);
                amount.encode(encoder);
            }
            TxBody::Transfer {
                inputs,
                outputs,
                memo,
            } => {
                encoder.uint(2);
                inputs.encode(encoder);
                encoder.uint(3);
                outputs.encode(encoder);
                encoder.uint(4);
                memo.encode(encoder);
            }
            TxBody::Delegate { mandate } => {
                encoder.uint(2);
                mandate.encode(encoder);
            }
            TxBody::RevokeMandate { mandate, reason } => {
                encoder.uint(2);
                mandate.encode(encoder);
                encoder.uint(3);
                reason.encode(encoder);
            }
            TxBody::BindIdentity {
                identity,
                root,
                devices,
                via_recovery,
            } => {
                encoder.uint(2);
                identity.encode(encoder);
                encoder.uint(3);
                root.encode(encoder);
                encoder.uint(4);
                devices.encode(encoder);
                encoder.uint(5);
                encoder.bool(*via_recovery);
            }
            TxBody::Lock {
                objects,
                reason,
                expires_at,
            } => {
                encoder.uint(2);
                objects.encode(encoder);
                encoder.uint(3);
                encoder.text(reason);
                encoder.uint(4);
                expires_at.encode(encoder);
            }
            TxBody::Unlock { lock } => {
                encoder.uint(2);
                lock.encode(encoder);
            }
            TxBody::Burn { objects } | TxBody::Consume { objects } => {
                encoder.uint(2);
                objects.encode(encoder);
            }
            TxBody::Redeem { objects } => {
                encoder.uint(2);
                objects.encode(encoder);
            }
            TxBody::Exchange { leg_a, leg_b } => {
                encoder.uint(2);
                leg_a.inputs.encode(encoder);
                encoder.uint(3);
                leg_a.outputs.encode(encoder);
                encoder.uint(4);
                leg_b.inputs.encode(encoder);
                encoder.uint(5);
                leg_b.outputs.encode(encoder);
            }
            TxBody::Lease {
                object,
                lessee,
                expires_at,
            } => {
                encoder.uint(2);
                object.encode(encoder);
                encoder.uint(3);
                lessee.encode(encoder);
                encoder.uint(4);
                encoder.uint(*expires_at);
            }
            TxBody::Pledge { object, pledgee } => {
                encoder.uint(2);
                object.encode(encoder);
                encoder.uint(3);
                pledgee.encode(encoder);
            }
            TxBody::Lend {
                object,
                borrower,
                due,
            } => {
                encoder.uint(2);
                object.encode(encoder);
                encoder.uint(3);
                borrower.encode(encoder);
                encoder.uint(4);
                encoder.uint(*due);
            }
            TxBody::Attest {
                attester,
                subject,
                digest,
            } => {
                encoder.uint(2);
                attester.encode(encoder);
                encoder.uint(3);
                subject.encode(encoder);
                encoder.uint(4);
                digest.encode(encoder);
            }
            TxBody::Prove { attestation } => {
                encoder.uint(2);
                attestation.encode(encoder);
            }
        }
    }

    fn field_count(&self) -> u64 {
        match self {
            TxBody::Issue { .. } => 3,
            TxBody::Transfer { .. } => 3,
            TxBody::Delegate { .. } => 1,
            TxBody::RevokeMandate { .. } => 2,
            TxBody::BindIdentity { .. } => 4,
            TxBody::Lock { .. } => 3,
            TxBody::Unlock { .. } => 1,
            TxBody::Burn { .. } => 1,
            TxBody::Consume { .. } => 1,
            TxBody::Redeem { .. } => 1,
            TxBody::Exchange { .. } => 4,
            TxBody::Lease { .. } => 3,
            TxBody::Pledge { .. } => 2,
            TxBody::Lend { .. } => 3,
            TxBody::Attest { .. } => 3,
            TxBody::Prove { .. } => 1,
        }
    }
}

impl Encode for TxBody {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(1 + self.field_count());
        encoder.uint(1);
        self.kind().encode(encoder);
        self.encode_fields(encoder);
    }
}

impl Decode for TxBody {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut kind = None;
        // We cannot know the variant until key 1 is read; keys are ascending so
        // key 1 comes first. Collect the rest by key.
        let mut asset = None;
        let mut to = None;
        let mut amount = None;
        let mut inputs = None;
        let mut outputs = None;
        let mut memo: Option<Option<String>> = None;
        let mut mandate = None;
        let mut mandate_id = None;
        let mut reason: Option<String> = None;
        let mut identity = None;
        let mut root = None;
        let mut devices = None;
        let mut via_recovery = None;
        let mut objects = None;
        let mut lock = None;
        let mut expires_at: Option<Option<u64>> = None;
        let mut inputs_a = None;
        let mut outputs_a = None;
        let mut inputs_b = None;
        let mut outputs_b = None;
        let mut lease_object = None;
        let mut lessee = None;
        let mut lease_expires = None;
        let mut pledgee = None;
        let mut subject_entity = None;
        let mut digest = None;
        let mut attestation_ref = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => kind = Some(decoder.uint()?),
                2 => {
                    // Field 2 is polymorphic: its type follows from the kind.
                    let instruction = kind.ok_or(UvoError::MissingField("TxBody.kind"))?;
                    match instruction {
                        0 => asset = Some(AssetClassId::decode(decoder)?),
                        1 => inputs = Some(Vec::<ObjectId>::decode(decoder)?),
                        2 => mandate = Some(Mandate::decode(decoder)?),
                        3 => mandate_id = Some(MandateId::decode(decoder)?),
                        4 => identity = Some(EntityId::decode(decoder)?),
                        5 => objects = Some(Vec::<ObjectId>::decode(decoder)?),
                        6 => lock = Some(LockId::decode(decoder)?),
                        7..=9 => objects = Some(Vec::<ObjectId>::decode(decoder)?),
                        10 => inputs_a = Some(Vec::<ObjectId>::decode(decoder)?),
                        11 => lease_object = Some(ObjectId::decode(decoder)?),
                        12 => lease_object = Some(ObjectId::decode(decoder)?),
                        13 => lease_object = Some(ObjectId::decode(decoder)?),
                        // ATTEST's key 2 is an identity, not an object.
                        14 => identity = Some(EntityId::decode(decoder)?),
                        15 => attestation_ref = Some(Hash32::decode(decoder)?),
                        _ => return Err(UvoError::Malformed("unknown TxBody kind")),
                    }
                }
                3 => {
                    let instruction = kind.ok_or(UvoError::MissingField("TxBody.kind"))?;
                    match instruction {
                        0 => to = Some(EntityId::decode(decoder)?),
                        1 => outputs = Some(Vec::<Output>::decode(decoder)?),
                        3 => reason = Some(decoder.text()?.to_owned()),
                        4 => root = Some(Hash32::decode(decoder)?),
                        5 => reason = Some(decoder.text()?.to_owned()),
                        10 => outputs_a = Some(Vec::<Output>::decode(decoder)?),
                        11 => lessee = Some(EntityId::decode(decoder)?),
                        12 => pledgee = Some(EntityId::decode(decoder)?),
                        13 => pledgee = Some(EntityId::decode(decoder)?),
                        14 => subject_entity = Some(EntityId::decode(decoder)?),
                        _ => return Err(UvoError::Malformed("unexpected TxBody field 3")),
                    }
                }
                4 => {
                    let instruction = kind.ok_or(UvoError::MissingField("TxBody.kind"))?;
                    match instruction {
                        0 => amount = Some(Quantity::decode(decoder)?),
                        1 => memo = Some(Option::<String>::decode(decoder)?),
                        4 => devices = Some(Vec::<DeviceId>::decode(decoder)?),
                        5 => expires_at = Some(Option::<u64>::decode(decoder)?),
                        10 => inputs_b = Some(Vec::<ObjectId>::decode(decoder)?),
                        11 => lease_expires = Some(decoder.uint()?),
                        13 => lease_expires = Some(decoder.uint()?),
                        14 => digest = Some(Hash32::decode(decoder)?),
                        _ => return Err(UvoError::Malformed("unexpected TxBody field 4")),
                    }
                }
                5 => {
                    let instruction = kind.ok_or(UvoError::MissingField("TxBody.kind"))?;
                    if instruction == 10 {
                        outputs_b = Some(Vec::<Output>::decode(decoder)?);
                    } else {
                        via_recovery = Some(decoder.bool()?);
                    }
                }
                _ => return Err(UvoError::Malformed("unknown TxBody field")),
            }
        }
        reader.finish()?;
        let kind = kind.ok_or(UvoError::MissingField("TxBody.kind"))?;
        match kind {
            0 => Ok(TxBody::Issue {
                asset: asset.ok_or(UvoError::MissingField("Issue.asset"))?,
                to: to.ok_or(UvoError::MissingField("Issue.to"))?,
                amount: amount.ok_or(UvoError::MissingField("Issue.amount"))?,
            }),
            1 => Ok(TxBody::Transfer {
                inputs: inputs.ok_or(UvoError::MissingField("Transfer.inputs"))?,
                outputs: outputs.ok_or(UvoError::MissingField("Transfer.outputs"))?,
                memo: memo.unwrap_or(None),
            }),
            2 => Ok(TxBody::Delegate {
                mandate: mandate.ok_or(UvoError::MissingField("Delegate.mandate"))?,
            }),
            3 => Ok(TxBody::RevokeMandate {
                mandate: mandate_id.ok_or(UvoError::MissingField("RevokeMandate.mandate"))?,
                reason,
            }),
            4 => Ok(TxBody::BindIdentity {
                identity: identity.ok_or(UvoError::MissingField("BindIdentity.identity"))?,
                root: root.ok_or(UvoError::MissingField("BindIdentity.root"))?,
                devices: devices.ok_or(UvoError::MissingField("BindIdentity.devices"))?,
                via_recovery: via_recovery
                    .ok_or(UvoError::MissingField("BindIdentity.via_recovery"))?,
            }),
            5 => Ok(TxBody::Lock {
                objects: objects.ok_or(UvoError::MissingField("Lock.objects"))?,
                reason: reason.ok_or(UvoError::MissingField("Lock.reason"))?,
                expires_at: expires_at.unwrap_or(None),
            }),
            6 => Ok(TxBody::Unlock {
                lock: lock.ok_or(UvoError::MissingField("Unlock.lock"))?,
            }),
            7 => Ok(TxBody::Burn {
                objects: objects.ok_or(UvoError::MissingField("Burn.objects"))?,
            }),
            8 => Ok(TxBody::Consume {
                objects: objects.ok_or(UvoError::MissingField("Consume.objects"))?,
            }),
            9 => Ok(TxBody::Redeem {
                objects: objects.ok_or(UvoError::MissingField("Redeem.objects"))?,
            }),
            10 => Ok(TxBody::Exchange {
                leg_a: Leg {
                    inputs: inputs_a.ok_or(UvoError::MissingField("Exchange.leg_a.inputs"))?,
                    outputs: outputs_a.ok_or(UvoError::MissingField("Exchange.leg_a.outputs"))?,
                },
                leg_b: Leg {
                    inputs: inputs_b.ok_or(UvoError::MissingField("Exchange.leg_b.inputs"))?,
                    outputs: outputs_b.ok_or(UvoError::MissingField("Exchange.leg_b.outputs"))?,
                },
            }),
            11 => Ok(TxBody::Lease {
                object: lease_object.ok_or(UvoError::MissingField("Lease.object"))?,
                lessee: lessee.ok_or(UvoError::MissingField("Lease.lessee"))?,
                expires_at: lease_expires.ok_or(UvoError::MissingField("Lease.expires_at"))?,
            }),
            12 => Ok(TxBody::Pledge {
                object: lease_object.ok_or(UvoError::MissingField("Pledge.object"))?,
                pledgee: pledgee.ok_or(UvoError::MissingField("Pledge.pledgee"))?,
            }),
            13 => Ok(TxBody::Lend {
                object: lease_object.ok_or(UvoError::MissingField("Lend.object"))?,
                borrower: pledgee.ok_or(UvoError::MissingField("Lend.borrower"))?,
                due: lease_expires.ok_or(UvoError::MissingField("Lend.due"))?,
            }),
            14 => Ok(TxBody::Attest {
                attester: identity.ok_or(UvoError::MissingField("Attest.attester"))?,
                subject: subject_entity.ok_or(UvoError::MissingField("Attest.subject"))?,
                digest: digest.ok_or(UvoError::MissingField("Attest.digest"))?,
            }),
            15 => Ok(TxBody::Prove {
                attestation: attestation_ref.ok_or(UvoError::MissingField("Prove.attestation"))?,
            }),
            _ => Err(UvoError::Malformed("unknown TxBody kind")),
        }
    }
}

/// A declared signer: the identity and the device whose key must have signed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct SignerRef {
    /// The identity.
    pub identity: EntityId,
    /// The device.
    pub device: DeviceId,
}

impl Encode for SignerRef {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.array(2);
        self.identity.encode(encoder);
        self.device.encode(encoder);
    }
}

impl Decode for SignerRef {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        if decoder.array()? != 2 {
            return Err(UvoError::Malformed("SignerRef must be a 2-element array"));
        }
        Ok(SignerRef {
            identity: EntityId::decode(decoder)?,
            device: DeviceId::decode(decoder)?,
        })
    }
}

/// A transaction: the canonical body that is hashed and signed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Transaction {
    /// The economic domain.
    pub domain: DomainId,
    /// The chain (ledger instance) inside the domain.
    pub chain: ChainId,
    /// The logical time the transaction is valid at.
    pub timestamp: u64,
    /// A nonce, made unique by the submitter.
    pub nonce: u64,
    /// The body.
    pub body: TxBody,
    /// The signers whose signatures the transaction must carry.
    pub signers: Vec<SignerRef>,
}

impl Transaction {
    /// The transaction identifier: SHA-256 over the canonical body.
    pub fn id(&self) -> TxId {
        TxId::from_hash(uvo_crypto::sha256(&uvo_format::to_canonical(self)))
    }

    /// The instruction this transaction performs.
    pub fn instruction(&self) -> Instruction {
        self.body.instruction()
    }

    /// Build a transaction stamped with `source.now()`.
    ///
    /// This is the timestamp **supply seam**: an adapter passes the clock it
    /// has decided to trust — a [`FixedClock`] in tests and scenarios, a
    /// [`SystemClock`] in a deployment — and the stamp it produces is an
    /// ordinary field of an ordinary transaction, hashed into
    /// [`Transaction::id`] like every other field. The engine never sees the
    /// source; it sees only the resulting bytes. Every other field is taken
    /// exactly as given, so the result equals a direct `Transaction { .. }`
    /// construction with `timestamp` set to the same value.
    pub fn stamped_with(
        source: &dyn TimeSource,
        domain: DomainId,
        chain: ChainId,
        nonce: u64,
        body: TxBody,
        signers: Vec<SignerRef>,
    ) -> Transaction {
        Transaction {
            domain,
            chain,
            timestamp: source.now(),
            nonce,
            body,
            signers,
        }
    }
}

impl Encode for Transaction {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(6);
        encoder.uint(1);
        self.domain.encode(encoder);
        encoder.uint(2);
        self.chain.encode(encoder);
        encoder.uint(3);
        encoder.uint(self.timestamp);
        encoder.uint(4);
        encoder.uint(self.nonce);
        encoder.uint(5);
        self.body.encode(encoder);
        encoder.uint(6);
        self.signers.encode(encoder);
    }
}

impl Decode for Transaction {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut domain = None;
        let mut chain = None;
        let mut timestamp = None;
        let mut nonce = None;
        let mut body = None;
        let mut signers = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => domain = Some(DomainId::decode(decoder)?),
                2 => chain = Some(ChainId::decode(decoder)?),
                3 => timestamp = Some(decoder.uint()?),
                4 => nonce = Some(decoder.uint()?),
                5 => body = Some(TxBody::decode(decoder)?),
                6 => signers = Some(Vec::<SignerRef>::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown Transaction field")),
            }
        }
        reader.finish()?;
        Ok(Transaction {
            domain: domain.ok_or(UvoError::MissingField("Transaction.domain"))?,
            chain: chain.ok_or(UvoError::MissingField("Transaction.chain"))?,
            timestamp: timestamp.ok_or(UvoError::MissingField("Transaction.timestamp"))?,
            nonce: nonce.ok_or(UvoError::MissingField("Transaction.nonce"))?,
            body: body.ok_or(UvoError::MissingField("Transaction.body"))?,
            signers: signers.unwrap_or_default(),
        })
    }
}

/// The time **supply seam**: a source of the logical time a transaction is
/// stamped with.
///
/// Implementations belong to **adapters** — the CLI, a node, a test harness,
/// the operator of a deployment — never to the engine. `uvo-execution::apply`
/// is a pure function of `(state, tx, auth)` and MUST NOT call a `TimeSource`
/// (UVO-0005b §1.1 and §3): the only "now" it sees is `Transaction.timestamp`,
/// chosen here, signed by the submitter and hashed into the transaction id.
/// That is what makes the same bytes replayed at a different wall-clock time
/// produce the same verdict.
///
/// Which clock a profile trusts is a deployment decision recorded per profile
/// in `docs/trust-model.md` ("Who supplies time, per profile"); the choice of
/// clock authority is the owner's.
pub trait TimeSource {
    /// The logical time to stamp, in the unit and epoch the deployment's
    /// `valid_from` / `expires_at` / `due` comparisons use.
    fn now(&self) -> u64;
}

/// A deterministic clock frozen at one instant: the source for tests and
/// scenarios.
///
/// It reads nothing and cannot move, so a transaction stamped through it is
/// byte-deterministic — the property the frozen vectors and the scenario
/// runners need.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FixedClock {
    instant: u64,
}

impl FixedClock {
    /// A clock that always reports `instant`.
    pub fn new(instant: u64) -> Self {
        FixedClock { instant }
    }
}

impl TimeSource for FixedClock {
    fn now(&self) -> u64 {
        self.instant
    }
}

/// The machine's wall clock: seconds since the UNIX epoch, read from the
/// operating system.
///
/// For **adapters** only — a CLI stamping a transaction, a tool, a test — and
/// never for the engine. Reading the wall clock is the largest permanent trust
/// assumption at the timestamp boundary: a stamp is exactly as trustworthy as
/// the machine's clock, and no code here can tell a good stamp from a bad one.
/// A caller that needs reproducibility uses [`FixedClock`]; a deployment that
/// trusts another clock authority implements [`TimeSource`] over it.
#[derive(Clone, Copy, Debug)]
pub struct SystemClock;

impl TimeSource for SystemClock {
    fn now(&self) -> u64 {
        epoch_seconds(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
    }
}

/// Seconds in a `SystemTime` reading relative to the epoch, and `0` for a clock
/// that reads earlier than the epoch — a stamp at the epoch denies every window
/// that has not opened yet (`valid_from` in the future) rather than opening
/// one.
fn epoch_seconds(now: Result<std::time::Duration, std::time::SystemTimeError>) -> u64 {
    match now {
        Ok(duration) => duration.as_secs(),
        Err(_) => 0,
    }
}

/// One signature over a transaction identifier, attributed to a device.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TxSignature {
    /// The identity.
    pub identity: EntityId,
    /// The device.
    pub device: DeviceId,
    /// The signature value.
    pub signature: Signature,
}

impl Encode for TxSignature {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(3);
        encoder.uint(1);
        self.identity.encode(encoder);
        encoder.uint(2);
        self.device.encode(encoder);
        encoder.uint(3);
        self.signature.encode(encoder);
    }
}

impl Decode for TxSignature {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut identity = None;
        let mut device = None;
        let mut signature = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => identity = Some(EntityId::decode(decoder)?),
                2 => device = Some(DeviceId::decode(decoder)?),
                3 => signature = Some(Signature::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown TxSignature field")),
            }
        }
        reader.finish()?;
        Ok(TxSignature {
            identity: identity.ok_or(UvoError::MissingField("TxSignature.identity"))?,
            device: device.ok_or(UvoError::MissingField("TxSignature.device"))?,
            signature: signature.ok_or(UvoError::MissingField("TxSignature.signature"))?,
        })
    }
}

/// A transaction together with its signatures.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SignedTransaction {
    /// The transaction.
    pub tx: Transaction,
    /// The signatures.
    pub signatures: Vec<TxSignature>,
}

impl Encode for SignedTransaction {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(2);
        encoder.uint(1);
        self.tx.encode(encoder);
        encoder.uint(2);
        self.signatures.encode(encoder);
    }
}

impl Decode for SignedTransaction {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut tx = None;
        let mut signatures = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => tx = Some(Transaction::decode(decoder)?),
                2 => signatures = Some(Vec::<TxSignature>::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown SignedTransaction field")),
            }
        }
        reader.finish()?;
        Ok(SignedTransaction {
            tx: tx.ok_or(UvoError::MissingField("SignedTransaction.tx"))?,
            signatures: signatures.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn domain() -> DomainId {
        DomainId::from_bytes([9u8; 32])
    }

    #[test]
    fn tx_id_is_deterministic_and_changes_with_body() {
        let tx = Transaction {
            domain: domain(),
            chain: ChainId::from_bytes([1u8; 32]),
            timestamp: 7,
            nonce: 1,
            body: TxBody::Issue {
                asset: AssetClassId::from_bytes([2u8; 32]),
                to: EntityId::from_bytes([3u8; 32]),
                amount: Quantity::new(1000),
            },
            signers: vec![],
        };
        assert_eq!(tx.id(), tx.clone().id());
        let mut other = tx.clone();
        other.body = TxBody::Issue {
            asset: AssetClassId::from_bytes([2u8; 32]),
            to: EntityId::from_bytes([3u8; 32]),
            amount: Quantity::new(1001),
        };
        assert_ne!(tx.id(), other.id());
    }

    #[test]
    fn transaction_roundtrips() {
        let tx = Transaction {
            domain: domain(),
            chain: ChainId::from_bytes([1u8; 32]),
            timestamp: 7,
            nonce: 1,
            body: TxBody::Transfer {
                inputs: vec![ObjectId::from_bytes([5u8; 32])],
                outputs: vec![Output {
                    to: EntityId::from_bytes([6u8; 32]),
                    amount: Quantity::new(300),
                }],
                memo: Some("genesis".to_owned()),
            },
            signers: vec![SignerRef {
                identity: EntityId::from_bytes([3u8; 32]),
                device: DeviceId::from_bytes([4u8; 32]),
            }],
        };
        let bytes = uvo_format::to_canonical(&tx);
        let back: Transaction = uvo_format::from_canonical(&bytes).unwrap();
        assert_eq!(tx, back);
    }

    #[test]
    fn different_domains_change_the_id() {
        let mut a = Transaction {
            domain: DomainId::from_bytes([1u8; 32]),
            chain: ChainId::from_bytes([1u8; 32]),
            timestamp: 0,
            nonce: 0,
            body: TxBody::Unlock {
                lock: LockId::from_bytes([1u8; 32]),
            },
            signers: vec![],
        };
        let id_a = a.id();
        a.domain = DomainId::from_bytes([2u8; 32]);
        assert_ne!(
            id_a,
            a.id(),
            "the domain is inside the hashed bytes (replay binding)"
        );
    }

    /// Pins the pure half of [`SystemClock`]: seconds since the epoch, whole
    /// seconds only, and the epoch itself for a clock that reads before it.
    #[test]
    fn epoch_seconds_truncates_to_seconds_and_reports_a_pre_epoch_clock_as_zero() {
        use std::time::{Duration, UNIX_EPOCH};
        assert_eq!(epoch_seconds(Ok(Duration::from_secs(42))), 42);
        assert_eq!(epoch_seconds(Ok(Duration::from_millis(1_500))), 1);
        assert_eq!(epoch_seconds(Ok(Duration::ZERO)), 0);
        assert_eq!(epoch_seconds(Ok(Duration::from_secs(u64::MAX))), u64::MAX);
        let before_epoch = UNIX_EPOCH.duration_since(UNIX_EPOCH + Duration::from_secs(1));
        assert!(
            before_epoch.is_err(),
            "a clock before the epoch is an error to the OS"
        );
        assert_eq!(epoch_seconds(before_epoch), 0);
    }
}
