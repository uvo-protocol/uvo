//! The wire envelope: a canonical-CBOR message signed through HIDE.
//!
//! A [`Payload`] is either a **proposal** (a batch of UVO transactions) or a
//! **vote** (a state commitment). The [`EnvelopeBody`] — sender, round, view
//! and payload — is encoded canonically (`uvo_format::to_canonical`); those
//! exact bytes are what [`Envelope::sign`] signs and [`Envelope::verify`]
//! verifies, so the bytes a peer checks are the bytes that were signed
//! (UVO-0008 NR-9). The signature is the HIDE hybrid suite (Ed25519 + ML-DSA-65);
//! no cryptographic primitive is added by this crate (`AGENTS.md`).

use uvo_crypto::{Signature, SignatureVerifier, SUITE_HYBRID_ED25519_ML_DSA_65};
use uvo_format::{Decode, Encode, Encoder, MapReader};
use uvo_hide::{DeviceSigner, HybridVerifier};
use uvo_transaction::Transaction;
use uvo_types::{Hash32, UvoError};

use crate::NetError;

/// Domain-separation context for a `uvo-net` envelope signature. Distinct from
/// the transaction and mandate contexts in `uvo-hide`, so an envelope signature
/// can never be mistaken for a transaction signature.
pub const ENVELOPE_CONTEXT: &[u8] = b"UVO/1.0 net envelope";

/// A node identity: a stable 32-byte value derived from the node's HIDE device
/// key.
///
/// UVO-0008 §8 specifies a node identity as a HIDE identity **log root**; this
/// prototype derives a stable 32-byte name from the device key instead and does
/// not build the log. The value is stable across runs of the same seed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId([u8; 32]);

impl NodeId {
    /// Construct from raw bytes.
    pub fn from_bytes(bytes: [u8; 32]) -> NodeId {
        NodeId(bytes)
    }

    /// Construct from a full hash.
    pub fn from_hash(hash: Hash32) -> NodeId {
        NodeId(*hash.as_bytes())
    }

    /// Borrow the raw bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Lower-case hexadecimal.
    pub fn to_hex(&self) -> String {
        Hash32::from_bytes(self.0).to_hex()
    }
}

impl Encode for NodeId {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.bytes(&self.0);
    }
}

impl Decode for NodeId {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let bytes = decoder.bytes()?;
        if bytes.len() != 32 {
            return Err(UvoError::InvalidLength {
                expected: 32,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; 32];
        out.copy_from_slice(bytes);
        Ok(NodeId(out))
    }
}

impl core::fmt::Display for NodeId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl core::fmt::Debug for NodeId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "NodeId({})", &self.to_hex()[..16])
    }
}

/// One message a node can send inside an envelope.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Payload {
    /// A leader's proposal: a batch of transactions for a round, applied in
    /// order by every node.
    Propose {
        /// The proposed transactions.
        batch: Vec<Transaction>,
    },
    /// A node's vote for the state commitment it computed.
    Vote {
        /// The `State::commitment` the voting node reached.
        commitment: Hash32,
    },
    /// A leader's proposal of a **chained block**: the direct-3-chain rule's
    /// unit, linking a parent block to the batch that extends it.
    Block {
        /// The digest of the parent block ([`Hash32::ZERO`] for the genesis
        /// block's children).
        parent: Hash32,
        /// The block's height (the genesis block is 0).
        height: u64,
        /// The transactions the block orders.
        batch: Vec<Transaction>,
    },
    /// A node's signed vote for one block digest: the vote a quorum certificate
    /// is assembled from.
    BlockVote {
        /// The digest of the block voted for.
        block: Hash32,
        /// The block's height.
        height: u64,
    },
    /// A leader's broadcast quorum certificate: the **signed votes themselves**
    /// (not a claim), so every receiver re-verifies each signature, counts
    /// distinct voters and refuses a certificate that does not reach the
    /// quorum. This is where the wire binds what the `uvo-hotstuff` model
    /// deliberately leaves opaque (voter digests).
    Certificate {
        /// The digest of the certified block.
        block: Hash32,
        /// The certified block's height.
        height: u64,
        /// The signed `BlockVote` envelopes that form the certificate.
        votes: Vec<Envelope>,
    },
}

impl Encode for Payload {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(2);
        encoder.uint(1);
        match self {
            Payload::Propose { .. } => encoder.uint(0),
            Payload::Vote { .. } => encoder.uint(1),
            Payload::Block { .. } => encoder.uint(2),
            Payload::BlockVote { .. } => encoder.uint(3),
            Payload::Certificate { .. } => encoder.uint(4),
        }
        encoder.uint(2);
        match self {
            Payload::Propose { batch } => batch.encode(encoder),
            Payload::Vote { commitment } => commitment.encode(encoder),
            Payload::Block {
                parent,
                height,
                batch,
            } => {
                encoder.map(3);
                encoder.uint(1);
                parent.encode(encoder);
                encoder.uint(2);
                encoder.uint(*height);
                encoder.uint(3);
                batch.encode(encoder);
            }
            Payload::BlockVote { block, height } => {
                encoder.map(2);
                encoder.uint(1);
                block.encode(encoder);
                encoder.uint(2);
                encoder.uint(*height);
            }
            Payload::Certificate {
                block,
                height,
                votes,
            } => {
                encoder.map(3);
                encoder.uint(1);
                block.encode(encoder);
                encoder.uint(2);
                encoder.uint(*height);
                encoder.uint(3);
                votes.encode(encoder);
            }
        }
    }
}

impl Decode for Payload {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut kind: Option<u64> = None;
        let mut payload: Option<Payload> = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => kind = Some(decoder.uint()?),
                2 => {
                    let kind = kind.ok_or(UvoError::MissingField("Payload.kind"))?;
                    payload = Some(match kind {
                        0 => Payload::Propose {
                            batch: Vec::<Transaction>::decode(decoder)?,
                        },
                        1 => Payload::Vote {
                            commitment: Hash32::decode(decoder)?,
                        },
                        2 => {
                            let len = decoder.map()?;
                            let mut inner = MapReader::begin(decoder, len)?;
                            let mut parent = None;
                            let mut height = None;
                            let mut batch = None;
                            while let Some(key) = inner.key(decoder)? {
                                match key {
                                    1 => parent = Some(Hash32::decode(decoder)?),
                                    2 => height = Some(decoder.uint()?),
                                    3 => batch = Some(Vec::<Transaction>::decode(decoder)?),
                                    _ => return Err(UvoError::Malformed("unknown Block field")),
                                }
                            }
                            inner.finish()?;
                            Payload::Block {
                                parent: parent.ok_or(UvoError::MissingField("Block.parent"))?,
                                height: height.ok_or(UvoError::MissingField("Block.height"))?,
                                batch: batch.ok_or(UvoError::MissingField("Block.batch"))?,
                            }
                        }
                        3 => {
                            let len = decoder.map()?;
                            let mut inner = MapReader::begin(decoder, len)?;
                            let mut block = None;
                            let mut height = None;
                            while let Some(key) = inner.key(decoder)? {
                                match key {
                                    1 => block = Some(Hash32::decode(decoder)?),
                                    2 => height = Some(decoder.uint()?),
                                    _ => {
                                        return Err(UvoError::Malformed("unknown BlockVote field"))
                                    }
                                }
                            }
                            inner.finish()?;
                            Payload::BlockVote {
                                block: block.ok_or(UvoError::MissingField("BlockVote.block"))?,
                                height: height.ok_or(UvoError::MissingField("BlockVote.height"))?,
                            }
                        }
                        4 => {
                            let len = decoder.map()?;
                            let mut inner = MapReader::begin(decoder, len)?;
                            let mut block = None;
                            let mut height = None;
                            let mut votes = None;
                            while let Some(key) = inner.key(decoder)? {
                                match key {
                                    1 => block = Some(Hash32::decode(decoder)?),
                                    2 => height = Some(decoder.uint()?),
                                    3 => votes = Some(Vec::<Envelope>::decode(decoder)?),
                                    _ => {
                                        return Err(UvoError::Malformed(
                                            "unknown Certificate field",
                                        ))
                                    }
                                }
                            }
                            inner.finish()?;
                            Payload::Certificate {
                                block: block.ok_or(UvoError::MissingField("Certificate.block"))?,
                                height: height
                                    .ok_or(UvoError::MissingField("Certificate.height"))?,
                                votes: votes.ok_or(UvoError::MissingField("Certificate.votes"))?,
                            }
                        }
                        _ => return Err(UvoError::Malformed("unknown Payload kind")),
                    });
                }
                _ => return Err(UvoError::Malformed("unknown Payload field")),
            }
        }
        reader.finish()?;
        payload.ok_or(UvoError::MissingField("Payload"))
    }
}

/// The signed content of a message: who sent it, for which round and view, and
/// what it carries.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EnvelopeBody {
    /// The sending node.
    pub sender: NodeId,
    /// The round the message belongs to.
    pub round: u64,
    /// The view the message belongs to.
    pub view: u64,
    /// The message itself.
    pub payload: Payload,
}

impl Encode for EnvelopeBody {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(4);
        encoder.uint(1);
        self.sender.encode(encoder);
        encoder.uint(2);
        encoder.uint(self.round);
        encoder.uint(3);
        encoder.uint(self.view);
        encoder.uint(4);
        self.payload.encode(encoder);
    }
}

impl Decode for EnvelopeBody {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut sender = None;
        let mut round = None;
        let mut view = None;
        let mut payload = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => sender = Some(NodeId::decode(decoder)?),
                2 => round = Some(decoder.uint()?),
                3 => view = Some(decoder.uint()?),
                4 => payload = Some(Payload::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown EnvelopeBody field")),
            }
        }
        reader.finish()?;
        Ok(EnvelopeBody {
            sender: sender.ok_or(UvoError::MissingField("EnvelopeBody.sender"))?,
            round: round.ok_or(UvoError::MissingField("EnvelopeBody.round"))?,
            view: view.ok_or(UvoError::MissingField("EnvelopeBody.view"))?,
            payload: payload.ok_or(UvoError::MissingField("EnvelopeBody.payload"))?,
        })
    }
}

/// A canonical-CBOR message envelope: an [`EnvelopeBody`] and the HIDE hybrid
/// signature over its canonical bytes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Envelope {
    /// The signed content.
    pub body: EnvelopeBody,
    /// The sender's hybrid signature over `to_canonical(&body)`.
    pub signature: Signature,
}

impl Envelope {
    /// Sign `body` with any signer, producing an envelope a peer can verify.
    ///
    /// The parameter is the abstraction, so a signer whose key lives where UVO
    /// cannot export it can produce an ordering envelope. This is pinned here,
    /// executably: a type that is not a [`uvo_hide::Device`] implements
    /// [`DeviceSigner`] and signs the same body, and a regression that narrowed
    /// the parameter back to `&uvo_hide::Device` would stop this compiling.
    ///
    /// ```no_run
    /// use uvo_hide::{hide_sign::VerifyingIdentity, uvo_crypto, DeviceSigner};
    /// use uvo_net::{Envelope, EnvelopeBody, NodeId, Payload};
    /// use uvo_types::Hash32;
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
    /// let body = EnvelopeBody {
    ///     sender: NodeId::from_bytes([2u8; 32]),
    ///     round: 1,
    ///     view: 0,
    ///     payload: Payload::Vote {
    ///         commitment: Hash32::from_bytes([5u8; 32]),
    ///     },
    /// };
    /// let _ = Envelope::sign(body, &HeldElsewhere);
    /// ```
    pub fn sign(body: EnvelopeBody, signer: &dyn DeviceSigner) -> Envelope {
        let bytes = uvo_format::to_canonical(&body);
        let signature = signer.sign(ENVELOPE_CONTEXT, &bytes);
        Envelope { body, signature }
    }

    /// Verify the envelope against the sender's verifying-key bytes.
    ///
    /// An unknown signature suite is refused as [`NetError::UnsupportedAlgorithm`]
    /// (never a fallback — a fallback is a downgrade); a signature that does not
    /// verify is refused as [`NetError::BadSignature`].
    pub fn verify(&self, sender_key: &[u8]) -> Result<(), NetError> {
        if self.signature.algorithm != SUITE_HYBRID_ED25519_ML_DSA_65 {
            return Err(NetError::UnsupportedAlgorithm {
                algorithm: self.signature.algorithm,
            });
        }
        let bytes = uvo_format::to_canonical(&self.body);
        HybridVerifier
            .verify(ENVELOPE_CONTEXT, &bytes, sender_key, &self.signature.bytes)
            .map_err(|_| NetError::BadSignature {
                sender: self.body.sender,
            })
    }
}

impl Encode for Envelope {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(2);
        encoder.uint(1);
        self.body.encode(encoder);
        encoder.uint(2);
        self.signature.encode(encoder);
    }
}

impl Decode for Envelope {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut body = None;
        let mut signature = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => body = Some(EnvelopeBody::decode(decoder)?),
                2 => signature = Some(Signature::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown Envelope field")),
            }
        }
        reader.finish()?;
        Ok(Envelope {
            body: body.ok_or(UvoError::MissingField("Envelope.body"))?,
            signature: signature.ok_or(UvoError::MissingField("Envelope.signature"))?,
        })
    }
}
