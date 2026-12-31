//! `net-refusals` — the differential-harness runner for the `net-refusals`
//! vector kind.
//!
//! Usage: `net-refusals <vector.json>` where the file is a JSON object with
//! `"kind": "net-refusals"` and a `cases` array. Each case is
//! `{ "id": "...", "row": "R-n", "trigger": { "kind": ..., "value": ... } }`:
//!
//! * `trigger.kind == "frame-hex"` — `value` is a hex string; the runner decodes
//!   it as a transaction frame and expects one of the framing refusals
//!   (R-4..R-7).
//! * `trigger.kind == "scenario"` — `value` names one of the scenarios below; the
//!   runner reconstructs it with the crate's public API and expects the refusal
//!   the scenario produces.
//!
//! The runner prints one JSON line — `{"ok":…,"passed":…,"checks":N,"results":[…],
//! "failures":[…]}` — so the differential harness (which parses the last line)
//! reads it, and it **fails** on an empty or missing case list: the population
//! floor.
//!
//! This is a test runner, not a peer: it builds its world and its keys
//! deterministically and binds no socket.

use std::process::ExitCode;

use serde_json::{json, Value};
use uvo_execution::AuthReport;
use uvo_hide::Device;
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{SignerRef, Transaction, TxBody};
use uvo_types::{ChainId, DeviceId, DomainId, EntityId, Hash32, LockId, Quantity};
use uvo_value::AssetClass;

use uvo_transport::auth::{NodeId, Proof};
use uvo_transport::{accept_snapshot, frame, replay_log, Peer, PeerDirectory, Refusal};

fn main() -> ExitCode {
    let mut args = std::env::args();
    let _program = args.next();
    let Some(path) = args.next() else {
        eprintln!("usage: net-refusals <vector.json>");
        return ExitCode::from(2);
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("read {path}: {error}");
            return ExitCode::from(2);
        }
    };
    let root: Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("parse {path}: {error}");
            return ExitCode::from(2);
        }
    };
    let kind = root.get("kind").and_then(Value::as_str).unwrap_or("");
    if kind != "net-refusals" {
        eprintln!("net-refusals: unexpected vector kind '{kind}'");
        return ExitCode::from(2);
    }
    let cases = match root.get("cases").and_then(Value::as_array) {
        Some(cases) if !cases.is_empty() => cases,
        _ => {
            // The population floor: no cases is a failure, not a pass.
            println!(
                "{}",
                json!({"ok": false, "passed": false, "checks": 0, "results": [], "failures": ["the net-refusals vector has no cases"]})
            );
            return ExitCode::from(1);
        }
    };

    let mut results = Vec::new();
    let mut failures = Vec::new();
    let mut checks = 0usize;
    for case in cases {
        checks += 1;
        let id = case
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("<unnamed>");
        let row = case.get("row").and_then(Value::as_str).unwrap_or("");
        let outcome: Result<(), String> = match case.get("trigger") {
            None => Err("the case has no trigger".to_owned()),
            Some(trigger) => match trigger_refusal(trigger) {
                Ok(refusal) if refusal.row() == row => {
                    results.push(json!({"id": id, "ok": true, "row": row}));
                    continue;
                }
                Ok(refusal) => Err(format!("expected {row}, got {}", refusal.row())),
                Err(detail) => Err(detail),
            },
        };
        let detail = outcome.err().unwrap_or_default();
        failures.push(format!("{id}: {detail}"));
        results.push(json!({"id": id, "ok": false, "row": row, "detail": detail}));
    }

    let ok = failures.is_empty() && checks > 0;
    println!(
        "{}",
        json!({"ok": ok, "passed": ok, "checks": checks, "results": results, "failures": failures})
    );
    ExitCode::from(if ok { 0 } else { 1 })
}

/// Run one case's trigger, returning the refusal it produced.
fn trigger_refusal(trigger: &Value) -> Result<Refusal, String> {
    let kind = trigger.get("kind").and_then(Value::as_str).unwrap_or("");
    let value = trigger.get("value").and_then(Value::as_str).unwrap_or("");
    match kind {
        "frame-hex" => {
            let bytes = hex::decode(value).map_err(|_| format!("invalid hex: {value}"))?;
            match frame::decode::<Transaction>(&bytes) {
                Ok(_) => Err("the frame was accepted".to_owned()),
                Err(refusal) => Ok(refusal),
            }
        }
        "scenario" => run_scenario(value),
        other => Err(format!("unknown trigger kind '{other}'")),
    }
}

/// Reconstruct a named scenario and return the refusal it produces.
fn run_scenario(name: &str) -> Result<Refusal, String> {
    match name {
        "unauthenticated-application" => {
            let mut peer = peer(1);
            let message = peer.send_application(&unlock_tx());
            expect_refusal(peer.receive_application(message.as_bytes()))
        }
        "half-suite" => {
            let mut verifier = peer(1);
            let responder = peer(2);
            let challenge = verifier.issue_challenge([1u8; 32]);
            let mut response = responder.respond(&challenge);
            response.proof = Proof::Ed25519Only(vec![0u8; 64]);
            expect_refusal(verifier.verify_response(&response))
        }
        "replayed-challenge" => {
            let mut verifier = peer(1);
            let responder = peer(2);
            let challenge = verifier.issue_challenge([1u8; 32]);
            let response = responder.respond(&challenge);
            verifier
                .verify_response(&response)
                .map_err(|refusal| format!("the first verification was refused: {refusal}"))?;
            expect_refusal(verifier.verify_response(&response))
        }
        "identity-root-mismatch" => {
            let mut verifier = peer(1);
            let responder = peer(2);
            let challenge = verifier.issue_challenge([1u8; 32]);
            let mut response = responder.respond(&challenge);
            response.identity.root = NodeId::from_bytes([0u8; 32]);
            expect_refusal(verifier.verify_response(&response))
        }
        "replayed-transaction" => {
            let state = world();
            let transaction = issue_tx();
            let applied = replay_log(&state, std::slice::from_ref(&transaction), |tx| {
                Ok(auth_for(tx))
            })
            .map_err(|refusal| format!("the first replay was refused: {refusal}"))?;
            expect_refusal(replay_log(
                &applied,
                std::slice::from_ref(&transaction),
                |tx| Ok(auth_for(tx)),
            ))
        }
        "snapshot-mismatch" => {
            let state = world();
            expect_refusal(accept_snapshot(&state.to_bytes(), Hash32::ZERO))
        }
        "foreign-domain" => {
            let state = world();
            let mut transaction = issue_tx();
            transaction.domain = DomainId::from_bytes([2u8; 32]);
            expect_refusal(replay_log(
                &state,
                std::slice::from_ref(&transaction),
                |tx| Ok(auth_for(tx)),
            ))
        }
        other => Err(format!("unknown scenario '{other}'")),
    }
}

/// `Ok` when a refusal came back; `Err` when the operation was accepted.
fn expect_refusal<T>(result: Result<T, Refusal>) -> Result<Refusal, String> {
    match result {
        Ok(_) => Err("the operation was accepted".to_owned()),
        Err(refusal) => Ok(refusal),
    }
}

fn device(seed: u8) -> Device {
    // A reproducible prototype device from a fixed seed, a fixture for the
    // refusal runner; no key is held, exported or deployed.
    // key-material-ok: a deterministic refusal-runner fixture, not a held key
    Device::from_seed(&[seed; 32]).expect("a deterministic device seed")
}

fn peer(seed: u8) -> Peer {
    Peer::new(device(seed), PeerDirectory::new())
}

fn world() -> State {
    let domain = DomainId::from_bytes([1u8; 32]);
    let mut state = State::new(domain);
    for index in 1..=3u8 {
        state.identities.insert(
            EntityId::from_bytes([index; 32]),
            IdentitySnapshot {
                root: uvo_crypto::tagged_hash(b"UVO/1.0 test identity root", &[&[index; 32]]),
                devices: vec![DeviceId::from_bytes([index.wrapping_add(200); 32])],
                epoch: 0,
            },
        );
    }
    state.register_asset(AssetClass::new(
        "NET",
        0,
        Some(EntityId::from_bytes([1u8; 32])),
        domain,
    ));
    state
}

fn issue_tx() -> Transaction {
    Transaction {
        domain: DomainId::from_bytes([1u8; 32]),
        chain: ChainId::from_bytes([1u8; 32]),
        timestamp: 0,
        nonce: 0,
        body: TxBody::Issue {
            asset: uvo_transport_asset_id(),
            to: EntityId::from_bytes([2u8; 32]),
            amount: Quantity::new(100),
        },
        signers: vec![SignerRef {
            identity: EntityId::from_bytes([1u8; 32]),
            device: DeviceId::from_bytes([201u8; 32]),
        }],
    }
}

fn uvo_transport_asset_id() -> uvo_types::AssetClassId {
    AssetClass::new(
        "NET",
        0,
        Some(EntityId::from_bytes([1u8; 32])),
        DomainId::from_bytes([1u8; 32]),
    )
    .id
}

fn auth_for(tx: &Transaction) -> AuthReport {
    let mut report = AuthReport::new();
    for signer in &tx.signers {
        report.mark_verified(signer.identity, signer.device);
    }
    report
}

fn unlock_tx() -> Transaction {
    Transaction {
        domain: DomainId::from_bytes([1u8; 32]),
        chain: ChainId::from_bytes([1u8; 32]),
        timestamp: 0,
        nonce: 0,
        body: TxBody::Unlock {
            lock: LockId::from_bytes([1u8; 32]),
        },
        signers: Vec::new(),
    }
}
