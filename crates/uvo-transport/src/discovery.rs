//! Discovery (UVO-0008 §10) — a **static peer list only**.
//!
//! Of the three discovery families UVO-0008 §10 names (a static peer list, a
//! distributed hash table, a permissioned directory), this crate builds the
//! first: a known, optionally signed set of peers ([`PeerDirectory`] /
//! [`SignedDirectory`]). That is the only family consistent with a permissioned
//! validator set, and it is the one with the smallest attack surface.
//!
//! ## What is NOT built (and why)
//!
//! A **DHT** and **open discovery** are not built. Both inherit the Sybil and
//! eclipse-attack surface of an open peer-to-peer network (UVO-0008 §10 cites
//! Heilman et al., *Eclipse Attacks on Bitcoin's P2P Network*, USENIX 2015): an
//! open discovery method without a Sybil-resistance mechanism is an invitation
//! to eclipse. Admission is therefore out of band, through the signed list.

use std::collections::BTreeMap;

use uvo_crypto::{Signature, SignatureVerifier, SUITE_HYBRID_ED25519_ML_DSA_65};
use uvo_format::{to_canonical, Decode, Encode, Encoder, MapReader};
use uvo_hide::{DeviceSigner, HybridVerifier};
use uvo_types::UvoError;

use crate::auth::NodeId;

/// Domain separation for a signed peer directory.
pub const DIRECTORY_CONTEXT: &[u8] = b"UVO/1.0 transport peer directory";

/// One known peer: its identity root and the device key it is expected to hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PeerRecord {
    /// The peer's identity root.
    pub root: NodeId,
    /// The verifying key the peer is expected to prove possession of.
    pub device_key: Vec<u8>,
}

impl Encode for PeerRecord {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(2);
        encoder.uint(1);
        self.root.encode(encoder);
        encoder.uint(2);
        encoder.bytes(&self.device_key);
    }
}

impl Decode for PeerRecord {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut root = None;
        let mut device_key = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => root = Some(NodeId::decode(decoder)?),
                2 => device_key = Some(decoder.bytes()?.to_vec()),
                _ => return Err(UvoError::Malformed("unknown PeerRecord field")),
            }
        }
        reader.finish()?;
        Ok(PeerRecord {
            root: root.ok_or(UvoError::MissingField("PeerRecord.root"))?,
            device_key: device_key.ok_or(UvoError::MissingField("PeerRecord.device_key"))?,
        })
    }
}

/// A static, known set of peers, keyed by identity root.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct PeerDirectory {
    peers: BTreeMap<NodeId, Vec<u8>>,
}

impl PeerDirectory {
    /// An empty directory.
    pub fn new() -> PeerDirectory {
        PeerDirectory::default()
    }

    /// Add or replace a peer.
    pub fn insert(&mut self, root: NodeId, device_key: Vec<u8>) {
        self.peers.insert(root, device_key);
    }

    /// The expected device key for a peer.
    pub fn get(&self, root: &NodeId) -> Option<&[u8]> {
        self.peers.get(root).map(Vec::as_slice)
    }

    /// True when the peer root is known.
    pub fn contains(&self, root: &NodeId) -> bool {
        self.peers.contains_key(root)
    }

    /// The number of known peers.
    pub fn len(&self) -> usize {
        self.peers.len()
    }

    /// True when the directory is empty.
    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }

    /// Iterate the known peers, in ascending root order.
    pub fn iter(&self) -> impl Iterator<Item = (&NodeId, &[u8])> {
        self.peers.iter().map(|(root, key)| (root, key.as_slice()))
    }

    /// The records, in ascending root order.
    pub fn records(&self) -> Vec<PeerRecord> {
        self.peers
            .iter()
            .map(|(root, device_key)| PeerRecord {
                root: *root,
                device_key: device_key.clone(),
            })
            .collect()
    }
}

impl Encode for PeerDirectory {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.array(self.peers.len() as u64);
        for (root, device_key) in &self.peers {
            encoder.map(2);
            encoder.uint(1);
            root.encode(encoder);
            encoder.uint(2);
            encoder.bytes(device_key);
        }
    }
}

impl Decode for PeerDirectory {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.array()?;
        let mut peers = BTreeMap::new();
        for _ in 0..len {
            let record = PeerRecord::decode(decoder)?;
            peers.insert(record.root, record.device_key);
        }
        Ok(PeerDirectory { peers })
    }
}

/// A [`PeerDirectory`] with a signature over its canonical bytes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SignedDirectory {
    /// The directory that was signed.
    pub directory: PeerDirectory,
    /// The signature over `to_canonical(&directory)` under [`DIRECTORY_CONTEXT`].
    pub signature: Signature,
}

impl SignedDirectory {
    /// Sign a directory with a signer (the operator's key).
    pub fn sign(directory: PeerDirectory, signer: &dyn DeviceSigner) -> SignedDirectory {
        let bytes = to_canonical(&directory);
        let signature = signer.sign(DIRECTORY_CONTEXT, &bytes);
        SignedDirectory {
            directory,
            signature,
        }
    }

    /// True when the signature verifies under `trusted_key` and is the hybrid
    /// suite. A false result means the directory must not be trusted.
    pub fn verify(&self, trusted_key: &[u8]) -> bool {
        if self.signature.algorithm != SUITE_HYBRID_ED25519_ML_DSA_65 {
            return false;
        }
        let bytes = to_canonical(&self.directory);
        HybridVerifier
            .verify(
                DIRECTORY_CONTEXT,
                &bytes,
                trusted_key,
                &self.signature.bytes,
            )
            .is_ok()
    }
}
