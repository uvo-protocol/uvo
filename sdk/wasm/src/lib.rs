//! WebAssembly bindings for the UVO protocol's deterministic core.
//!
//! Three functions are exported to a browser or Node host:
//!
//! * [`canonical_encode`] — proves that a byte string is the canonical encoding
//!   of a UVO value and returns those exact bytes.
//! * [`decode_transaction`] — decodes a signed transaction and returns a JSON
//!   summary of it.
//! * [`apply_transactions`] — runs the deterministic state-transition function
//!   `F(S, T) = S'` over a length-prefixed sequence of transactions.
//!
//! # The crypto boundary is the caller's
//!
//! This module runs the **economic, deterministic** part of the protocol only:
//! canonical encoding ([`uvo_format`]), transaction bodies
//! ([`uvo_transaction`]), the engine ([`uvo_execution`]) and the domain state
//! ([`uvo_state`]). It performs **no cryptography**: it never verifies and
//! never produces a signature. Signature validity is the caller's
//! responsibility — verify every declared signer's hybrid signature with the
//! HIDE identity layer *before* handing transaction bytes to
//! [`apply_transactions`]. That function trusts the declared signers and then
//! decides only the economic question (is this signer allowed to do this, here,
//! now, for this amount), which is deterministic and needs no cryptography.

use wasm_bindgen::prelude::*;

use uvo_execution::{apply, AuthReport};
use uvo_format::{from_canonical, to_canonical, Decode, Encode};
use uvo_state::State;
use uvo_transaction::{Leg, SignedTransaction, SignerRef, Transaction, TxBody};
use uvo_types::UvoError;

/// Validate that `bytes` is the canonical encoding of a UVO value and return
/// those exact bytes.
///
/// The strict decoder ([`from_canonical`]) refuses anything that is not already
/// in the single canonical form, and re-encoding the decoded value must
/// reproduce the input byte-for-byte; the identity between the two is the proof
/// of canonicality. The recognised top-level values are a signed transaction, a
/// transaction, a transaction body and a domain state.
///
/// Returns an error when the input is not the canonical encoding of one of
/// those values.
#[wasm_bindgen]
pub fn canonical_encode(bytes: &[u8]) -> Result<Vec<u8>, JsValue> {
    let canonical = prove_canonical::<SignedTransaction>(bytes)
        .or_else(|| prove_canonical::<Transaction>(bytes))
        .or_else(|| prove_canonical::<TxBody>(bytes))
        .or_else(|| prove_canonical::<State>(bytes));
    canonical.ok_or_else(|| {
        JsValue::from_str(
            "input is not a canonical UVO value (expected a signed transaction, a transaction, \
             a transaction body or a domain state)",
        )
    })
}

/// Decode a canonical signed transaction and return a JSON summary.
///
/// The summary reports the transaction id, its `(domain, chain, timestamp,
/// nonce)` binding, the instruction and a per-instruction body, the declared
/// signers and the number of carried signatures. It describes the bytes; it
/// does **not** check that any signature is valid.
///
/// Returns an error when the input is not a canonical signed transaction.
#[wasm_bindgen]
pub fn decode_transaction(bytes: &[u8]) -> Result<String, JsValue> {
    let signed = from_canonical::<SignedTransaction>(bytes)
        .map_err(|error| js_error("not a canonical signed transaction", error))?;
    Ok(summary_json(&signed))
}

/// Apply a length-prefixed sequence of transactions to a canonical domain state
/// and return the resulting state bytes.
///
/// # Input framing
///
/// `txs` is a flat sequence of records. Each record is a 4-byte big-endian
/// `u32` length followed by exactly that many bytes holding one canonical
/// transaction — either a bare [`Transaction`] or a [`SignedTransaction`] (whose
/// carried signatures are ignored, see below). The sequence ends at the end of
/// the buffer; a truncated prefix or a length past the end is an error.
///
/// # The auth report
///
/// The engine asks for an [`AuthReport`] naming the signers whose signatures
/// were cryptographically verified. This binding cannot verify signatures, so
/// it marks **every declared signer as verified** and documents that plainly:
/// only pass transactions whose signatures you have already checked with HIDE.
/// The engine then enforces the economic rules (authority, conservation,
/// double-spend, replay, locks, …) exactly as it does anywhere else.
///
/// `state_bytes` must be a canonical domain [`State`]; the first rejected
/// transaction, or a non-canonical input, is returned as an error and no
/// partial state is produced.
#[wasm_bindgen]
pub fn apply_transactions(state_bytes: &[u8], txs: &[u8]) -> Result<Vec<u8>, JsValue> {
    let mut state = State::from_bytes(state_bytes)
        .map_err(|error| js_error("not a canonical domain state", error))?;
    for (index, frame) in split_frames(txs)?.iter().enumerate() {
        let tx = decode_tx_item(frame)
            .map_err(|error| js_error(&format!("transaction {index} is not canonical"), error))?;
        let auth = assume_signers_verified(&tx);
        state = apply(&state, &tx, &auth).map_err(|rejection| {
            JsValue::from_str(&format!("transaction {index} rejected: {rejection}"))
        })?;
    }
    Ok(state.to_bytes())
}

/// Decode-and-re-encode a value, returning the canonical bytes only when the
/// re-encoding is byte-identical to the input.
fn prove_canonical<T: Decode + Encode>(bytes: &[u8]) -> Option<Vec<u8>> {
    let value = from_canonical::<T>(bytes).ok()?;
    let re_encoded = to_canonical(&value);
    if re_encoded == bytes {
        Some(re_encoded)
    } else {
        None
    }
}

/// Split a length-prefixed transaction sequence into its frames.
fn split_frames(input: &[u8]) -> Result<Vec<&[u8]>, JsValue> {
    let mut frames = Vec::new();
    let mut cursor = 0usize;
    while cursor < input.len() {
        if input.len() - cursor < 4 {
            return Err(JsValue::from_str(
                "truncated length prefix in the transaction sequence",
            ));
        }
        let length =
            u32::from_be_bytes(input[cursor..cursor + 4].try_into().expect("4 bytes")) as usize;
        cursor += 4;
        let end = cursor
            .checked_add(length)
            .ok_or_else(|| JsValue::from_str("transaction length overflows the address space"))?;
        if end > input.len() {
            return Err(JsValue::from_str(
                "transaction length exceeds the remaining buffer",
            ));
        }
        frames.push(&input[cursor..end]);
        cursor = end;
    }
    Ok(frames)
}

/// Decode one framed item as a bare transaction, falling back to the inner
/// transaction of a signed transaction.
fn decode_tx_item(bytes: &[u8]) -> Result<Transaction, UvoError> {
    if let Ok(tx) = from_canonical::<Transaction>(bytes) {
        return Ok(tx);
    }
    from_canonical::<SignedTransaction>(bytes).map(|signed| signed.tx)
}

/// Mark every declared signer as verified, since signature checking is the
/// caller's responsibility. The engine still enforces every economic rule.
fn assume_signers_verified(tx: &Transaction) -> AuthReport {
    let mut auth = AuthReport::new();
    for signer in &tx.signers {
        auth.mark_verified(signer.identity, signer.device);
    }
    auth
}

/// Build the JSON summary of a signed transaction.
fn summary_json(signed: &SignedTransaction) -> String {
    let tx = &signed.tx;
    format!(
        "{{\"id\":\"{}\",\"domain\":\"{}\",\"chain\":\"{}\",\"timestamp\":{},\"nonce\":{},\
         \"instruction\":\"{}\",\"body\":{},\"signers\":{},\"signatures\":{}}}",
        tx.id(),
        tx.domain,
        tx.chain,
        tx.timestamp,
        tx.nonce,
        instruction_name(&tx.body),
        body_json(&tx.body),
        signers_json(&tx.signers),
        signed.signatures.len(),
    )
}

/// The lowercase instruction name for a transaction body.
fn instruction_name(body: &TxBody) -> &'static str {
    match body {
        TxBody::Issue { .. } => "issue",
        TxBody::Transfer { .. } => "transfer",
        TxBody::Delegate { .. } => "delegate",
        TxBody::RevokeMandate { .. } => "revoke_mandate",
        TxBody::BindIdentity { .. } => "bind_identity",
        TxBody::Lock { .. } => "lock",
        TxBody::Unlock { .. } => "unlock",
        TxBody::Burn { .. } => "burn",
        TxBody::Consume { .. } => "consume",
        TxBody::Redeem { .. } => "redeem",
        TxBody::Exchange { .. } => "exchange",
        TxBody::Lease { .. } => "lease",
        TxBody::Pledge { .. } => "pledge",
        TxBody::Lend { .. } => "lend",
        TxBody::Attest { .. } => "attest",
        TxBody::Prove { .. } => "prove",
    }
}

/// The JSON object for a transaction body, with the fields of its variant.
fn body_json(body: &TxBody) -> String {
    match body {
        TxBody::Issue { asset, to, amount } => format!(
            "{{\"kind\":\"issue\",\"asset\":\"{asset}\",\"to\":\"{to}\",\"amount\":\"{amount}\"}}"
        ),
        TxBody::Transfer {
            inputs,
            outputs,
            memo,
        } => {
            let inputs_json = inputs
                .iter()
                .map(|input| format!("\"{input}\""))
                .collect::<Vec<_>>()
                .join(",");
            let outputs_json = outputs
                .iter()
                .map(|output| {
                    format!(
                        "{{\"to\":\"{}\",\"amount\":\"{}\"}}",
                        output.to, output.amount
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            let memo_json = optional_text(memo.as_deref());
            format!(
                "{{\"kind\":\"transfer\",\"inputs\":[{inputs_json}],\"outputs\":[{outputs_json}],\
                 \"memo\":{memo_json}}}"
            )
        }
        TxBody::Delegate { mandate } => format!(
            "{{\"kind\":\"delegate\",\"mandate\":\"{}\"}}",
            to_hex(&to_canonical(mandate))
        ),
        TxBody::RevokeMandate { mandate, reason } => {
            let reason_json = optional_text(reason.as_deref());
            format!(
                "{{\"kind\":\"revoke_mandate\",\"mandate\":\"{mandate}\",\"reason\":{reason_json}}}"
            )
        }
        TxBody::BindIdentity {
            identity,
            root,
            devices,
            via_recovery,
        } => {
            let devices_json = devices
                .iter()
                .map(|device| format!("\"{device}\""))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{{\"kind\":\"bind_identity\",\"identity\":\"{identity}\",\"root\":\"{root}\",\
                 \"devices\":[{devices_json}],\"via_recovery\":{via_recovery}}}"
            )
        }
        TxBody::Lock {
            objects,
            reason,
            expires_at,
        } => {
            let objects_json = objects
                .iter()
                .map(|object| format!("\"{object}\""))
                .collect::<Vec<_>>()
                .join(",");
            let expires_json = match expires_at {
                Some(value) => value.to_string(),
                None => "null".to_owned(),
            };
            format!(
                "{{\"kind\":\"lock\",\"objects\":[{objects_json}],\"reason\":\"{}\",\
                 \"expires_at\":{expires_json}}}",
                json_escape(reason)
            )
        }
        TxBody::Unlock { lock } => format!("{{\"kind\":\"unlock\",\"lock\":\"{lock}\"}}"),
        TxBody::Burn { objects } => {
            let objects_json = objects
                .iter()
                .map(|object| format!("\"{object}\""))
                .collect::<Vec<_>>()
                .join(",");
            format!("{{\"kind\":\"burn\",\"objects\":[{objects_json}]}}")
        }
        TxBody::Consume { objects } => {
            let objects_json = objects
                .iter()
                .map(|object| format!("\"{object}\""))
                .collect::<Vec<_>>()
                .join(",");
            format!("{{\"kind\":\"consume\",\"objects\":[{objects_json}]}}")
        }
        TxBody::Redeem { objects } => {
            let objects_json = objects
                .iter()
                .map(|object| format!("\"{object}\""))
                .collect::<Vec<_>>()
                .join(",");
            format!("{{\"kind\":\"redeem\",\"objects\":[{objects_json}]}}")
        }
        TxBody::Exchange { leg_a, leg_b } => {
            let leg_json = |leg: &Leg| {
                let inputs_json = leg
                    .inputs
                    .iter()
                    .map(|input| format!("\"{input}\""))
                    .collect::<Vec<_>>()
                    .join(",");
                let outputs_json = leg
                    .outputs
                    .iter()
                    .map(|output| {
                        format!("{{\"to\":\"{}\",\"amount\":\"{}\"}}", output.to, output.amount)
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                format!("{{\"inputs\":[{inputs_json}],\"outputs\":[{outputs_json}]}}")
            };
            format!(
                "{{\"kind\":\"exchange\",\"leg_a\":{},\"leg_b\":{}}}",
                leg_json(leg_a),
                leg_json(leg_b)
            )
        }
        TxBody::Lease {
            object,
            lessee,
            expires_at,
        } => format!(
            "{{\"kind\":\"lease\",\"object\":\"{object}\",\"lessee\":\"{lessee}\",\"expires_at\":{expires_at}}}"
        ),
        TxBody::Pledge { object, pledgee } => {
            format!("{{\"kind\":\"pledge\",\"object\":\"{object}\",\"pledgee\":\"{pledgee}\"}}")
        }
        TxBody::Lend {
            object,
            borrower,
            due,
        } => format!(
            "{{\"kind\":\"lend\",\"object\":\"{object}\",\"borrower\":\"{borrower}\",\"due\":{due}}}"
        ),
        TxBody::Attest {
            attester,
            subject,
            digest,
        } => format!(
            "{{\"kind\":\"attest\",\"attester\":\"{attester}\",\"subject\":\"{subject}\",\"digest\":\"{digest}\"}}"
        ),
        TxBody::Prove { attestation } => {
            format!("{{\"kind\":\"prove\",\"attestation\":\"{attestation}\"}}")
        }
    }
}

/// The JSON array of declared signers.
fn signers_json(signers: &[SignerRef]) -> String {
    let items = signers
        .iter()
        .map(|signer| {
            format!(
                "{{\"identity\":\"{}\",\"device\":\"{}\"}}",
                signer.identity, signer.device
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("[{items}]")
}

/// A JSON string or `null` for an absent optional text field.
fn optional_text(value: Option<&str>) -> String {
    match value {
        Some(text) => format!("\"{}\"", json_escape(text)),
        None => "null".to_owned(),
    }
}

/// Escape a string for embedding in a JSON string literal.
fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Lowercase hexadecimal of a byte slice, without pulling a `hex` dependency.
fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Format an error with a context prefix as a JavaScript string error.
fn js_error(context: &str, error: impl core::fmt::Display) -> JsValue {
    JsValue::from_str(&format!("{context}: {error}"))
}

#[cfg(test)]
mod tests {
    //! Mutation-coverage tests for `sdk/wasm` (crate `uvo-wasm`).
    //!
    //! # Why the tests are shaped this way
    //!
    //! `wasm-bindgen` compiles on a non-wasm host, and the *success* paths of
    //! the exported functions work there (`canonical_encode` returns the exact
    //! input bytes). But every **error** path builds a `JsValue` through
    //! `JsValue::from_str`, which on a non-wasm host is an `extern "C"` stub
    //! that panics — and a panic across `extern "C"` **aborts** the whole test
    //! process (measured: `error: test failed … STATUS_STACK_BUFFER_OVERRUN`).
    //!
    //! So an error path cannot simply be called and asserted on. The tests
    //! below therefore:
    //!
    //! * pin the success paths (the returned data), and
    //! * reach the private helpers that do not touch `JsValue` directly, and
    //! * pin the *existence* of the error path for `js_error` by running it in
    //!   a child process and requiring that child to abort (a mutant that drops
    //!   the `JsValue::from_str` call lets the child exit cleanly).

    use super::*;
    use uvo_transaction::Output;
    use uvo_types::{
        AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, LockId, ObjectId, Quantity,
    };

    fn domain() -> DomainId {
        DomainId::from_bytes([9u8; 32])
    }

    fn entity(byte: u8) -> EntityId {
        EntityId::from_bytes([byte; 32])
    }

    fn device(byte: u8) -> DeviceId {
        DeviceId::from_bytes([byte; 32])
    }

    fn issue_body() -> TxBody {
        TxBody::Issue {
            asset: AssetClassId::from_bytes([2u8; 32]),
            to: entity(3),
            amount: Quantity::new(1000),
        }
    }

    fn signed_issue() -> SignedTransaction {
        SignedTransaction {
            tx: Transaction {
                domain: domain(),
                chain: ChainId::from_bytes([1u8; 32]),
                timestamp: 7,
                nonce: 1,
                body: issue_body(),
                signers: vec![SignerRef {
                    identity: entity(3),
                    device: device(4),
                }],
            },
            signatures: vec![],
        }
    }

    // ------------------------------------------------------------------
    // Public API — success paths
    // ------------------------------------------------------------------

    #[test]
    fn canonical_encode_returns_the_input_bytes_for_each_recognised_value() {
        let signed = signed_issue();
        let signed_bytes = to_canonical(&signed);
        assert_eq!(canonical_encode(&signed_bytes).unwrap(), signed_bytes);

        let tx_bytes = to_canonical(&signed.tx);
        assert_eq!(canonical_encode(&tx_bytes).unwrap(), tx_bytes);

        let body_bytes = to_canonical(&issue_body());
        assert_eq!(canonical_encode(&body_bytes).unwrap(), body_bytes);

        let state_bytes = State::new(domain()).to_bytes();
        assert_eq!(canonical_encode(&state_bytes).unwrap(), state_bytes);
    }

    #[test]
    fn decode_transaction_serialises_the_full_summary_of_an_issue() {
        let signed = signed_issue();
        let json = decode_transaction(&to_canonical(&signed)).expect("a canonical signed transaction");
        let tx = &signed.tx;
        let expected = format!(
            "{{\"id\":\"{}\",\"domain\":\"{}\",\"chain\":\"{}\",\"timestamp\":{},\"nonce\":{},\
             \"instruction\":\"issue\",\"body\":{{\"kind\":\"issue\",\"asset\":\"{}\",\"to\":\"{}\",\
             \"amount\":\"{}\"}},\"signers\":[{{\"identity\":\"{}\",\"device\":\"{}\"}}],\
             \"signatures\":0}}",
            tx.id(),
            tx.domain,
            tx.chain,
            tx.timestamp,
            tx.nonce,
            AssetClassId::from_bytes([2u8; 32]),
            entity(3),
            Quantity::new(1000),
            entity(3),
            device(4),
        );
        assert_eq!(json, expected);
    }

    #[test]
    fn decode_transaction_serialises_a_transfer_body_with_a_memo() {
        let signed = SignedTransaction {
            tx: Transaction {
                domain: domain(),
                chain: ChainId::from_bytes([1u8; 32]),
                timestamp: 3,
                nonce: 2,
                body: TxBody::Transfer {
                    inputs: vec![ObjectId::from_bytes([5u8; 32])],
                    outputs: vec![Output {
                        to: entity(6),
                        amount: Quantity::new(300),
                    }],
                    memo: Some("hi".to_owned()),
                },
                signers: vec![],
            },
            signatures: vec![],
        };
        let json = decode_transaction(&to_canonical(&signed)).unwrap();
        assert!(json.contains("\"instruction\":\"transfer\""));
        assert!(json.contains(&format!("\"inputs\":[\"{}\"]", ObjectId::from_bytes([5u8; 32]))));
        assert!(json.contains(&format!(
            "\"outputs\":[{{\"to\":\"{}\",\"amount\":\"300\"}}]",
            entity(6)
        )));
        assert!(json.contains("\"memo\":\"hi\""));
    }

    #[test]
    fn apply_transactions_on_an_empty_sequence_is_a_state_roundtrip() {
        let state = State::new(domain());
        let state_bytes = state.to_bytes();
        let out = apply_transactions(&state_bytes, &[]).expect("an empty sequence applies nothing");
        assert_eq!(out, state_bytes);
    }

    #[test]
    fn apply_transactions_applies_a_framed_issue() {
        // A founding `BindIdentity` succeeds against an empty state: no asset
        // class, no prior identity, and it needs no cryptography (the binding
        // marks its own signer verified).
        let state = State::new(domain());
        let bound = entity(8);
        let tx = Transaction {
            domain: domain(),
            chain: ChainId::from_bytes([1u8; 32]),
            timestamp: 5,
            nonce: 1,
            body: TxBody::BindIdentity {
                identity: bound,
                root: Hash32::from_bytes([7u8; 32]),
                devices: vec![device(9)],
                via_recovery: false,
            },
            signers: vec![SignerRef {
                identity: bound,
                device: device(9),
            }],
        };
        let tx_bytes = to_canonical(&tx);
        let mut framed = Vec::new();
        framed.extend_from_slice(&(tx_bytes.len() as u32).to_be_bytes());
        framed.extend_from_slice(&tx_bytes);

        let state_bytes = state.to_bytes();
        let out = apply_transactions(&state_bytes, &framed).expect("the founding bind applies");
        let next = State::from_bytes(&out).unwrap();
        assert_eq!(next.seq, 1);
        assert_eq!(next.identities.len(), 1);
        assert_ne!(out, state_bytes);
    }

    // ------------------------------------------------------------------
    // Private helpers
    // ------------------------------------------------------------------

    #[test]
    fn prove_canonical_accepts_canonical_bytes_and_refuses_others() {
        let bytes = to_canonical(&signed_issue().tx);
        assert_eq!(prove_canonical::<Transaction>(&bytes), Some(bytes.clone()));
        assert_eq!(prove_canonical::<Transaction>(b"definitely not canonical"), None);
    }

    #[test]
    fn split_frames_reads_two_length_prefixed_items() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&2u32.to_be_bytes());
        buf.extend_from_slice(&[0xaa, 0xbb]);
        buf.extend_from_slice(&1u32.to_be_bytes());
        buf.extend_from_slice(&[0xcc]);
        let frames = split_frames(&buf).expect("well-formed sequence");
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0], &[0xaa, 0xbb]);
        assert_eq!(frames[1], &[0xcc]);
    }

    #[test]
    fn split_frames_of_an_empty_buffer_is_empty() {
        let empty: [u8; 0] = [];
        assert!(split_frames(&empty).unwrap().is_empty());
    }

    #[test]
    fn split_frames_accepts_a_zero_length_item() {
        let buf = 0u32.to_be_bytes();
        let frames = split_frames(&buf).expect("a zero-length frame is valid");
        assert_eq!(frames.len(), 1);
        assert!(frames[0].is_empty());
    }

    #[test]
    fn assume_signers_verified_marks_every_declared_signer() {
        let signed = signed_issue();
        let auth = assume_signers_verified(&signed.tx);
        assert!(!signed.tx.signers.is_empty());
        for signer in &signed.tx.signers {
            assert!(auth.is_verified(signer.identity, signer.device));
        }
    }

    #[test]
    fn instruction_name_is_the_lowercase_instruction() {
        assert_eq!(instruction_name(&issue_body()), "issue");
        assert_eq!(
            instruction_name(&TxBody::Transfer {
                inputs: vec![],
                outputs: vec![],
                memo: None
            }),
            "transfer"
        );
        assert_eq!(
            instruction_name(&TxBody::Unlock {
                lock: LockId::from_bytes([0u8; 32])
            }),
            "unlock"
        );
        assert_eq!(
            instruction_name(&TxBody::Burn {
                objects: vec![ObjectId::from_bytes([1u8; 32])]
            }),
            "burn"
        );
        assert_eq!(
            instruction_name(&TxBody::Consume {
                objects: vec![ObjectId::from_bytes([1u8; 32])]
            }),
            "consume"
        );
        assert_eq!(
            instruction_name(&TxBody::Redeem {
                objects: vec![ObjectId::from_bytes([1u8; 32])]
            }),
            "redeem"
        );
        assert_eq!(
            instruction_name(&TxBody::Exchange {
                leg_a: Leg { inputs: vec![], outputs: vec![] },
                leg_b: Leg { inputs: vec![], outputs: vec![] }
            }),
            "exchange"
        );
        assert_eq!(
            instruction_name(&TxBody::Lease {
                object: ObjectId::from_bytes([1u8; 32]),
                lessee: entity(3),
                expires_at: 1000
            }),
            "lease"
        );
        assert_eq!(
            instruction_name(&TxBody::Pledge {
                object: ObjectId::from_bytes([1u8; 32]),
                pledgee: entity(3)
            }),
            "pledge"
        );
        assert_eq!(
            instruction_name(&TxBody::Lend {
                object: ObjectId::from_bytes([1u8; 32]),
                borrower: entity(3),
                due: 1000
            }),
            "lend"
        );
        assert_eq!(
            instruction_name(&TxBody::Attest {
                attester: entity(1),
                subject: entity(2),
                digest: Hash32::from_bytes([3u8; 32])
            }),
            "attest"
        );
        assert_eq!(
            instruction_name(&TxBody::Prove {
                attestation: Hash32::from_bytes([5u8; 32])
            }),
            "prove"
        );
    }

    #[test]
    fn body_json_serialises_the_variant_fields() {
        assert_eq!(
            body_json(&issue_body()),
            format!(
                "{{\"kind\":\"issue\",\"asset\":\"{}\",\"to\":\"{}\",\"amount\":\"1000\"}}",
                AssetClassId::from_bytes([2u8; 32]),
                entity(3),
            )
        );
        assert_eq!(
            body_json(&TxBody::Redeem {
                objects: vec![ObjectId::from_bytes([7u8; 32])]
            }),
            format!("{{\"kind\":\"redeem\",\"objects\":[\"{}\"]}}", ObjectId::from_bytes([7u8; 32]))
        );
        assert_eq!(
            body_json(&TxBody::Exchange {
                leg_a: Leg {
                    inputs: vec![ObjectId::from_bytes([1u8; 32])],
                    outputs: vec![Output { to: entity(3), amount: Quantity::new(5) }]
                },
                leg_b: Leg { inputs: vec![], outputs: vec![] }
            }),
            format!(
                "{{\"kind\":\"exchange\",\"leg_a\":{{\"inputs\":[\"{}\"],\"outputs\":[{{\"to\":\"{}\",\"amount\":\"5\"}}]}},\"leg_b\":{{\"inputs\":[],\"outputs\":[]}}}}",
                ObjectId::from_bytes([1u8; 32]),
                entity(3),
            )
        );
        assert_eq!(
            body_json(&TxBody::Lease {
                object: ObjectId::from_bytes([7u8; 32]),
                lessee: entity(3),
                expires_at: 1000
            }),
            format!(
                "{{\"kind\":\"lease\",\"object\":\"{}\",\"lessee\":\"{}\",\"expires_at\":1000}}",
                ObjectId::from_bytes([7u8; 32]),
                entity(3),
            )
        );
        assert_eq!(
            body_json(&TxBody::Pledge {
                object: ObjectId::from_bytes([8u8; 32]),
                pledgee: entity(3)
            }),
            format!(
                "{{\"kind\":\"pledge\",\"object\":\"{}\",\"pledgee\":\"{}\"}}",
                ObjectId::from_bytes([8u8; 32]),
                entity(3),
            )
        );
        assert_eq!(
            body_json(&TxBody::Lend {
                object: ObjectId::from_bytes([9u8; 32]),
                borrower: entity(3),
                due: 4096
            }),
            format!(
                "{{\"kind\":\"lend\",\"object\":\"{}\",\"borrower\":\"{}\",\"due\":4096}}",
                ObjectId::from_bytes([9u8; 32]),
                entity(3),
            )
        );
        assert_eq!(
            body_json(&TxBody::Attest {
                attester: entity(1),
                subject: entity(2),
                digest: Hash32::from_bytes([4u8; 32])
            }),
            format!(
                "{{\"kind\":\"attest\",\"attester\":\"{}\",\"subject\":\"{}\",\"digest\":\"{}\"}}",
                entity(1),
                entity(2),
                Hash32::from_bytes([4u8; 32]),
            )
        );
        assert_eq!(
            body_json(&TxBody::Prove {
                attestation: Hash32::from_bytes([6u8; 32])
            }),
            format!(
                "{{\"kind\":\"prove\",\"attestation\":\"{}\"}}",
                Hash32::from_bytes([6u8; 32]),
            )
        );
    }

    #[test]
    fn signers_json_serialises_the_signer_array() {
        assert_eq!(
            signers_json(&[SignerRef {
                identity: entity(3),
                device: device(4)
            }]),
            format!(
                "[{{\"identity\":\"{}\",\"device\":\"{}\"}}]",
                entity(3),
                device(4)
            )
        );
    }

    #[test]
    fn optional_text_is_a_quoted_string_or_null() {
        assert_eq!(optional_text(None), "null");
        assert_eq!(optional_text(Some("hi")), "\"hi\"");
        assert_eq!(optional_text(Some("a\"b")), "\"a\\\"b\"");
    }

    #[test]
    fn json_escape_escapes_specials_and_control_characters() {
        assert_eq!(json_escape("plain"), "plain");
        assert_eq!(json_escape("\""), "\\\"");
        assert_eq!(json_escape("\\"), "\\\\");
        assert_eq!(json_escape("\n"), "\\n");
        assert_eq!(json_escape("\r"), "\\r");
        assert_eq!(json_escape("\t"), "\\t");
        assert_eq!(json_escape("\u{1}"), "\\u0001");
        // A space (U+0020) is NOT a control character and must be kept raw.
        assert_eq!(json_escape("Az \u{1}"), "Az \\u0001");
    }

    #[test]
    fn to_hex_is_lowercase_without_a_library() {
        assert_eq!(to_hex(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
        assert_eq!(to_hex(&[0xde, 0xad, 0xbe, 0xef]), "deadbeef");
    }

    // ------------------------------------------------------------------
    // The error path: `js_error` builds a `JsValue` from a string.
    // ------------------------------------------------------------------
    //
    // On a non-wasm host `JsValue::from_str` aborts the process, so the error
    // path itself cannot be called in-process. `error_path_builds_a_string_value`
    // instead spawns a child running `err_child_reaches_the_decode_error_path`
    // with a sentinel env var, and requires that child to FAIL — which only
    // happens while `js_error` still calls `JsValue::from_str`. The mutant
    // `js_error -> Default::default()` skips that call and lets the child exit 0.

    #[test]
    fn err_child_reaches_the_decode_error_path() {
        // Inert unless explicitly requested by the parent test below, so a plain
        // `cargo test` run never aborts.
        if std::env::var_os("UVO_WASM_ERRPATH_CHILD").is_none() {
            return;
        }
        let _ = decode_transaction(b"not a canonical transaction");
    }

    #[test]
    fn error_path_builds_a_string_value() {
        let exe = std::env::current_exe().expect("path to the test binary");
        let status = std::process::Command::new(exe)
            .args([
                "--exact",
                "tests::err_child_reaches_the_decode_error_path",
                "--nocapture",
            ])
            .env("UVO_WASM_ERRPATH_CHILD", "1")
            .status()
            .expect("spawn the child test process");
        assert!(
            !status.success(),
            "js_error must construct its value with JsValue::from_str; on a non-wasm \
             host that aborts the child process. A mutant that returns \
             Default::default() instead would let the child exit cleanly.",
        );
    }

    // ------------------------------------------------------------------
    // The framing guard `input.len() - cursor < 4`.
    // ------------------------------------------------------------------
    //
    // This guard is only ever *exercised* by a sequence that ends in a partial
    // length prefix, and the function then returns the structured `JsValue`
    // error — which on a non-wasm host aborts the process. The mutant
    // `len - cursor -> len + cursor` skips that guard on exactly those inputs,
    // indexes four bytes past the buffer, and dies as an ordinary Rust panic.
    // Both branches fail a test, so the two are told apart by *how* the child
    // fails: the original reaches the `JsValue::from_str` stub (stderr names the
    // non-wasm host), the mutant never does.

    #[test]
    fn trunc_child_frames_a_truncated_sequence() {
        if std::env::var_os("UVO_WASM_TRUNC_CHILD").is_none() {
            return;
        }
        // One valid frame whose body is *non-empty* (a zero-length body would let
        // the `cursor += 4 -> cursor *= 4` mutant spin without advancing cursor),
        // then two stray bytes with no prefix.
        let buf = [0u8, 0, 0, 2, 0xaa, 0xbb, 0xff, 0xff];
        let _ = split_frames(&buf);
    }

    #[test]
    fn truncated_sequence_reaches_the_structured_error() {
        let exe = std::env::current_exe().expect("path to the test binary");
        let output = std::process::Command::new(exe)
            .args([
                "--exact",
                "tests::trunc_child_frames_a_truncated_sequence",
                "--nocapture",
            ])
            .env("UVO_WASM_TRUNC_CHILD", "1")
            .output()
            .expect("spawn the child test process");
        assert!(!output.status.success(), "the child must not pass");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("non-wasm32"),
            "a truncated sequence must be rejected by the guard \
             `input.len() - cursor < 4`, returning the structured error via \
             JsValue::from_str (which aborts through the wasm-bindgen stub on a \
             non-wasm host). The mutant `len - cursor -> len + cursor` skips the \
             guard and panics on an out-of-bounds slice instead; child stderr was:\n{stderr}",
        );
    }
}
