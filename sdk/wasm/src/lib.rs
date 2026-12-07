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
use uvo_transaction::{SignedTransaction, SignerRef, Transaction, TxBody};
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
