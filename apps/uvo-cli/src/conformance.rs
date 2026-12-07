//! The conformance runner.
//!
//! Three vector kinds, all frozen JSON:
//!
//! * `encoding` — a typed value and its canonical bytes; the implementation must
//!   produce those exact bytes and read them back identically.
//! * `rejections` — bytes a canonical decoder **must refuse**.
//! * `scenario` — a declarative economic run with per-operation expectations and
//!   a final balance check.
//!
//! The runner prints a JSON verdict so the differential harness can drive it and
//! an independent implementation can be compared against the same files.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use uvo_authority::{Mandate, Permission, Recipient};
use uvo_execution::{apply, AuthReport, Rejection};
use uvo_format::{decode_value, hex_encode, to_canonical, CborValue};
use uvo_state::State;
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, MandateId, Quantity, TxId,
};
use uvo_value::{derive_object_id, AssetClass};

fn sha(text: &str) -> Hash32 {
    uvo_crypto::sha256(text.as_bytes())
}

fn entity_of(name: &str) -> EntityId {
    EntityId::from_hash(sha(&format!("UVO/scenario/entity/{name}")))
}

fn device_of(name: &str) -> DeviceId {
    DeviceId::from_hash(sha(&format!("UVO/scenario/device/{name}")))
}

fn root_of(name: &str) -> Hash32 {
    sha(&format!("UVO/scenario/root/{name}"))
}

fn hex_bytes(text: &str) -> Result<Vec<u8>, String> {
    hex::decode(text).map_err(|_| format!("invalid hex: {text}"))
}

/// Read a path and run the vector file it names.
pub fn run_file(path: &str) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("read {path}: {error}"))?;
    let root: Value =
        serde_json::from_str(&text).map_err(|error| format!("parse {path}: {error}"))?;
    let kind = root.get("kind").and_then(Value::as_str).unwrap_or("");
    let (passed, results) = match kind {
        "encoding" => run_encoding(&root),
        "rejections" => run_rejections(&root),
        "scenario" => run_scenario(&root),
        other => return Err(format!("unknown vector kind '{other}'")),
    };
    Ok(json!({
        "impl": "rust-reference",
        "file": path,
        "kind": kind,
        "passed": passed,
        "results": results,
    })
    .to_string())
}

/// Run every `.json` vector file under `dir`.
pub fn verify_dir(dir: &str) -> Result<String, String> {
    let root = Path::new(dir);
    let mut files = Vec::new();
    collect_json(root, &mut files)?;
    files.sort();
    let mut all_passed = true;
    let mut entries = Vec::new();
    for file in &files {
        let report = run_file(&file.to_string_lossy())?;
        let parsed: Value = serde_json::from_str(&report).map_err(|error| error.to_string())?;
        let passed = parsed["passed"].as_bool().unwrap_or(false);
        if !passed {
            all_passed = false;
        }
        entries.push(json!({
            "file": file.to_string_lossy(),
            "passed": passed,
        }));
    }
    Ok(json!({
        "impl": "rust-reference",
        "dir": dir,
        "files": entries,
        "passed": all_passed,
    })
    .to_string())
}

fn collect_json(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|error| format!("read {}: {error}", dir.display()))? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_json(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
            out.push(path);
        }
    }
    Ok(())
}

// --- encoding -----------------------------------------------------------

fn node_to_cbor(value: &Value) -> Result<CborValue, String> {
    let kind = value.get("t").and_then(Value::as_str).unwrap_or("");
    match kind {
        "uint" => {
            let raw = value
                .get("v")
                .and_then(Value::as_u64)
                .ok_or("uint.v must be an integer")?;
            Ok(CborValue::Uint(raw as u128))
        }
        "quantity" => {
            let raw = value
                .get("v")
                .and_then(Value::as_str)
                .ok_or("quantity.v must be a string")?;
            let parsed: u128 = raw.parse().map_err(|_| format!("bad quantity {raw}"))?;
            Ok(CborValue::Uint(parsed))
        }
        "hash32" | "bytes" => {
            let raw = value
                .get("v")
                .and_then(Value::as_str)
                .ok_or("bytes.v must be hex")?;
            Ok(CborValue::Bytes(hex_bytes(raw)?))
        }
        "text" => Ok(CborValue::Text(
            value
                .get("v")
                .and_then(Value::as_str)
                .ok_or("text.v must be a string")?
                .to_owned(),
        )),
        "bool" => Ok(CborValue::Bool(
            value
                .get("v")
                .and_then(Value::as_bool)
                .ok_or("bool.v must be a boolean")?,
        )),
        "null" => Ok(CborValue::Null),
        "array" => {
            let items = value
                .get("v")
                .and_then(Value::as_array)
                .ok_or("array.v must be a list")?;
            let mut out = Vec::new();
            for item in items {
                out.push(node_to_cbor(item)?);
            }
            Ok(CborValue::Array(out))
        }
        "map" => {
            let pairs = value
                .get("v")
                .and_then(Value::as_array)
                .ok_or("map.v must be a list of pairs")?;
            let mut out = Vec::new();
            for pair in pairs {
                let pair = pair
                    .as_array()
                    .ok_or("each map entry must be [key, value]")?;
                if pair.len() != 2 {
                    return Err("each map entry must be [key, value]".to_owned());
                }
                out.push((node_to_cbor(&pair[0])?, node_to_cbor(&pair[1])?));
            }
            Ok(CborValue::Map(out))
        }
        other => Err(format!("unknown node type '{other}'")),
    }
}

fn run_encoding(root: &Value) -> (bool, Vec<Value>) {
    let mut all_ok = true;
    let mut results = Vec::new();
    for case in root
        .get("cases")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let id = case
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_owned();
        let expected = case
            .get("canonical_hex")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let outcome: Result<(), String> = (|| {
            let cbor = node_to_cbor(case.get("value").ok_or("missing value")?)?;
            let bytes = to_canonical(&cbor);
            let hex = hex_encode(&bytes);
            if hex != expected {
                return Err(format!("encoded {hex}, expected {expected}"));
            }
            let decoded = decode_value(&bytes).map_err(|error| error.to_string())?;
            if decoded != cbor {
                return Err("decoded value differs from the input node".to_owned());
            }
            let re = hex_encode(&to_canonical(&decoded));
            if re != expected {
                return Err(format!("round-trip produced {re}, expected {expected}"));
            }
            Ok(())
        })();
        let ok = outcome.is_ok();
        if !ok {
            all_ok = false;
        }
        results.push(json!({"id": id, "ok": ok, "detail": outcome.err()}));
    }
    (all_ok, results)
}

fn run_rejections(root: &Value) -> (bool, Vec<Value>) {
    let mut all_ok = true;
    let mut results = Vec::new();
    for case in root
        .get("cases")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let id = case
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_owned();
        let hex = case
            .get("canonical_hex")
            .and_then(Value::as_str)
            .unwrap_or("");
        let outcome = match hex_bytes(hex) {
            Ok(bytes) => match decode_value(&bytes) {
                Ok(_) => Err("decoded, but the bytes must be refused".to_owned()),
                Err(_) => Ok(()),
            },
            Err(error) => Err(error),
        };
        let ok = outcome.is_ok();
        if !ok {
            all_ok = false;
        }
        results.push(json!({"id": id, "ok": ok, "detail": outcome.err()}));
    }
    (all_ok, results)
}

// --- scenario -----------------------------------------------------------

struct Ctx {
    domain: DomainId,
    chain: ChainId,
    entities: BTreeMap<String, EntityId>,
    assets: BTreeMap<String, AssetClassId>,
    clock: u64,
}

fn name_of(value: &Value, field: &str) -> Result<String, String> {
    value
        .get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("missing string field '{field}'"))
}

fn quantity_of(value: &Value, field: &str) -> Result<Quantity, String> {
    let raw = value
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing amount '{field}'"))?;
    let parsed: u128 = raw.parse().map_err(|_| format!("bad amount '{raw}'"))?;
    Ok(Quantity::new(parsed))
}

fn permission_of(name: &str) -> Option<Permission> {
    Some(match name {
        "Transfer" => Permission::Transfer,
        "Issue" => Permission::Issue,
        "Delegate" => Permission::Delegate,
        "RevokeMandate" => Permission::RevokeMandate,
        "BindIdentity" => Permission::BindIdentity,
        "Lock" => Permission::Lock,
        "Unlock" => Permission::Unlock,
        _ => return None,
    })
}

fn auth_for(
    signers: &Value,
    invalid: &Value,
    ctx: &Ctx,
) -> Result<(Vec<SignerRef>, AuthReport), String> {
    let mut refs = Vec::new();
    let mut auth = AuthReport::new();
    let invalid: Vec<String> = invalid
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    for signer in signers.as_array().ok_or("signers must be a list")? {
        let identity_name = name_of(signer, "identity")?;
        let device_name = name_of(signer, "device")?;
        let identity = *ctx
            .entities
            .get(&identity_name)
            .ok_or_else(|| format!("unknown entity {identity_name}"))?;
        let device = device_of(&device_name);
        refs.push(SignerRef { identity, device });
        if !invalid.contains(&device_name) {
            auth.mark_verified(identity, device);
        }
    }
    Ok((refs, auth))
}

type OpResult = Result<(TxId, Option<(AssetClassId, Vec<(Quantity, EntityId)>)>), Rejection>;

fn run_scenario(root: &Value) -> (bool, Vec<Value>) {
    let mut results = Vec::new();
    let mut all_ok = true;
    let fail = |results: &mut Vec<Value>, all_ok: &mut bool, id: &str, detail: String| {
        *all_ok = false;
        results.push(json!({"id": id, "ok": false, "detail": detail}));
    };

    let id = root.get("id").and_then(Value::as_str).unwrap_or("scenario");
    let domain = DomainId::from_hash(sha(&format!("UVO/scenario/domain/{id}")));
    let chain = ChainId::from_hash(sha(&format!("UVO/scenario/chain/{id}")));
    let mut ctx = Ctx {
        domain,
        chain,
        entities: BTreeMap::new(),
        assets: BTreeMap::new(),
        clock: 0,
    };
    let mut state = State::new(domain);

    // Assets are governance facts, registered up front.
    for asset in root
        .get("assets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let name = match name_of(&asset, "name") {
            Ok(name) => name,
            Err(error) => {
                fail(&mut results, &mut all_ok, id, error);
                return (all_ok, results);
            }
        };
        let symbol = asset
            .get("symbol")
            .and_then(Value::as_str)
            .unwrap_or(&name)
            .to_owned();
        let decimals = asset.get("decimals").and_then(Value::as_u64).unwrap_or(0) as u8;
        let issuer = match asset.get("issuer").and_then(Value::as_str) {
            Some(entity_name) => Some(entity_of(entity_name)),
            None => None,
        };
        let class = AssetClass::new(&symbol, decimals, issuer, domain);
        ctx.assets.insert(name, class.id);
        state.register_asset(class);
    }

    // Track created outputs so later operations can reference them.
    let mut refs: BTreeMap<String, (AssetClassId, Vec<(Quantity, EntityId)>, TxId)> =
        BTreeMap::new();

    for op in root
        .get("ops")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let op_id = op
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let kind = op.get("op").and_then(Value::as_str).unwrap_or("");
        let expect_ok = op
            .pointer("/expect/ok")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let expect_code = op
            .pointer("/expect/code")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let invalid = op.get("signature_invalid").cloned().unwrap_or(Value::Null);
        ctx.clock += 1;

        // Ensure referenced entities exist as names.
        let ensure = |ctx: &Ctx, name: &str| -> EntityId {
            ctx.entities
                .get(name)
                .copied()
                .unwrap_or_else(|| entity_of(name))
        };

            // The outputs this operation creates, so later operations can reference
            // them by (op id, index).
            let mut created: Option<(AssetClassId, Vec<(Quantity, EntityId)>)> = None;
        let body: TxBody = match kind {
            "identity" | "identity_update" => {
                let name = match name_of(&op, "name") {
                    Ok(name) => name,
                    Err(error) => {
                        fail(&mut results, &mut all_ok, &op_id, error);
                        continue;
                    }
                };
                let devices = op
                    .get("devices")
                    .and_then(Value::as_array)
                    .map(|list| {
                        list.iter()
                            .filter_map(|v| v.as_str())
                            .map(device_of)
                            .collect()
                    })
                    .unwrap_or_else(Vec::new);
                let via_recovery = op
                    .get("via_recovery")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let identity = ensure(&ctx, &name);
                ctx.entities.insert(name.clone(), identity);
                TxBody::BindIdentity {
                    identity,
                    root: root_of(&name),
                    devices,
                    via_recovery,
                }
            }
            "issue" => {
                let asset_name = name_of(&op, "asset").unwrap_or_default();
                let asset = match ctx.assets.get(&asset_name) {
                    Some(asset) => *asset,
                    None => {
                        fail(
                            &mut results,
                            &mut all_ok,
                            &op_id,
                            format!("unknown asset {asset_name}"),
                        );
                        continue;
                    }
                };
                let to_name = name_of(&op, "to").unwrap_or_default();
                let to = ensure(&ctx, &to_name);
                ctx.entities.insert(to_name, to);
                let amount = match quantity_of(&op, "amount") {
                    Ok(amount) => amount,
                    Err(error) => {
                        fail(&mut results, &mut all_ok, &op_id, error);
                        continue;
                    }
                };
                    created = Some((asset, vec![(amount, to)]));
                TxBody::Issue { asset, to, amount }
            }
            "transfer" => {
                let mut inputs = Vec::new();
                let mut asset = None;
                for reference in op
                    .get("inputs")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                {
                    let from = reference.get("op").and_then(Value::as_str).unwrap_or("");
                    let index =
                        reference.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                    match refs.get(from) {
                        Some((ref_asset, outs, tx_id)) => match outs.get(index) {
                            Some((amount, to)) => {
                                asset = Some(*ref_asset);
                                inputs.push(derive_object_id(
                                    *ref_asset,
                                    *amount,
                                    *to,
                                    *tx_id,
                                    index as u32,
                                ));
                            }
                            None => {
                                fail(
                                    &mut results,
                                    &mut all_ok,
                                    &op_id,
                                    format!("no output {index} on op {from}"),
                                );
                                continue;
                            }
                        },
                        None => {
                            fail(
                                &mut results,
                                &mut all_ok,
                                &op_id,
                                format!("unknown op reference {from}"),
                            );
                            continue;
                        }
                    }
                }
                let mut outputs = Vec::new();
                for output in op
                    .get("outputs")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                {
                    let to_name = name_of(&output, "to").unwrap_or_default();
                    let to = ensure(&ctx, &to_name);
                    ctx.entities.insert(to_name, to);
                    let amount = quantity_of(&output, "amount").unwrap_or(Quantity::ZERO);
                    outputs.push(Output { to, amount });
                }
                    created = asset.map(|a| (a, outputs.iter().map(|o| (o.amount, o.to)).collect()));
                TxBody::Transfer {
                    inputs,
                    outputs,
                    memo: None,
                }
            }
            "delegate" => {
                let principal_name = name_of(&op, "principal").unwrap_or_default();
                let delegate_name = name_of(&op, "delegate").unwrap_or_default();
                let principal = ensure(&ctx, &principal_name);
                let delegate = ensure(&ctx, &delegate_name);
                ctx.entities.insert(principal_name, principal);
                ctx.entities.insert(delegate_name, delegate);
                let permissions = op
                    .get("permissions")
                    .and_then(Value::as_array)
                    .map(|list| {
                        list.iter()
                            .filter_map(|v| v.as_str())
                            .filter_map(permission_of)
                            .collect()
                    })
                    .unwrap_or_else(|| vec![Permission::Transfer]);
                let limit = op
                    .get("limit")
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse::<u128>().ok())
                    .map(Quantity::new);
                let asset = op
                    .get("asset")
                    .and_then(Value::as_str)
                    .and_then(|name| ctx.assets.get(name).copied());
                let expires_at = op.get("expires_at").and_then(Value::as_u64);
                let mandate = Mandate {
                    id: MandateId::ZERO,
                    principal,
                    delegate,
                    permissions,
                    limit,
                    asset,
                    domain,
                    recipients: Recipient::Any,
                    valid_from: 0,
                    expires_at,
                    nonce: ctx.clock,
                    delegatable: op
                        .get("delegatable")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                    parent: None,
                }
                .with_id();
                TxBody::Delegate { mandate }
            }
            "lock" => {
                let mut objects = Vec::new();
                for reference in op.get("objects").and_then(Value::as_array).cloned().unwrap_or_default() {
                    let from = reference.get("op").and_then(Value::as_str).unwrap_or("");
                    let index = reference.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                    match refs.get(from) {
                        Some((ref_asset, outs, tx_id)) => match outs.get(index) {
                            Some((amount, to)) => {
                                objects.push(derive_object_id(*ref_asset, *amount, *to, *tx_id, index as u32));
                            }
                            None => {
                                fail(&mut results, &mut all_ok, &op_id, format!("no output {index} on op {from}"));
                                continue;
                            }
                        },
                        None => {
                            fail(&mut results, &mut all_ok, &op_id, format!("unknown op reference {from}"));
                            continue;
                        }
                    }
                }
                let reason = name_of(&op, "reason").unwrap_or_else(|_| "lock".to_owned());
                TxBody::Lock {
                    objects,
                    reason,
                    expires_at: None,
                }
            }
            other => {
                fail(
                    &mut results,
                    &mut all_ok,
                    &op_id,
                    format!("unknown op '{other}'"),
                );
                continue;
            }
        };

        let signers = op.get("signers").cloned().unwrap_or(Value::Array(vec![]));
        // The scenario declares every entity up front via identity ops, so a
        // transfer's owners are known even when the op names only a signer.
        let (signer_refs, auth) = match auth_for(&signers, &invalid, &ctx) {
            Ok(pair) => pair,
            Err(error) => {
                fail(&mut results, &mut all_ok, &op_id, error);
                continue;
            }
        };
        for signer in &signer_refs {
            if !ctx.entities.values().any(|value| *value == signer.identity) {
                let name = format!("anon-{}", &signer.identity.to_hex()[..8]);
                ctx.entities.insert(name, signer.identity);
            }
        }

        let tx = Transaction {
            domain: ctx.domain,
            chain: ctx.chain,
            timestamp: ctx.clock,
            nonce: ctx.clock,
            body,
            signers: signer_refs.clone(),
        };
        let tx_id = tx.id();
        let outcome: OpResult = match apply(&state, &tx, &auth) {
            Ok(next) => {
                state = next;
                    Ok((tx_id, created.clone()))
            }
            Err(rejection) => Err(rejection),
        };

        // Record references for later ops.
        if let Ok((id, created)) = &outcome {
            if let Some((asset, outs)) = created {
                refs.insert(op_id.clone(), (*asset, outs.clone(), *id));
            }
        }

        // Compare with the expectation.
        let (ok, detail) = match (&outcome, expect_ok) {
            (Ok(_), true) => (true, None),
            (Err(rejection), false) => {
                let got = format!("{:?}", rejection.code);
                match &expect_code {
                    Some(expected) if *expected == got => (true, None),
                    Some(expected) => (
                        false,
                        Some(format!(
                            "expected rejection {expected}, got {got}: {}",
                            rejection.detail
                        )),
                    ),
                    None => (
                        false,
                        Some(format!("expected a rejection, accept path taken ({got})")),
                    ),
                }
            }
            (Ok(_), false) => (
                false,
                Some("expected a rejection but the transaction was accepted".to_owned()),
            ),
            (Err(rejection), true) => {
                (false, Some(format!("expected acceptance, got {rejection}")))
            }
        };
        if !ok {
            all_ok = false;
        }
        results.push(json!({"id": op_id, "ok": ok, "detail": detail}));
    }

    // Final balance expectations.
    if let Some(final_expect) = root.pointer("/expect/final").and_then(Value::as_object) {
        for (name, expected) in final_expect {
            let identity = entity_of(name);
            let expected: u128 = expected.as_str().and_then(|s| s.parse().ok()).unwrap_or(0);
            // Sum everything this identity holds across the scenario's assets.
            let mut total = Quantity::ZERO;
            for asset in ctx.assets.values() {
                total = total
                    .checked_add(state.balance_of(identity, *asset))
                    .unwrap_or(total);
            }
            let ok = total.value() == expected;
            if !ok {
                all_ok = false;
            }
            results.push(json!({
                "id": format!("balance:{name}"),
                "ok": ok,
                "detail": if ok { Value::Null } else { json!(format!("expected {expected}, got {total}")) },
            }));
        }
    }
    if let Some(total_expect) = root.pointer("/expect/total").and_then(Value::as_str) {
        let expected: u128 = total_expect.parse().unwrap_or(0);
        let mut total = Quantity::ZERO;
        for asset in ctx.assets.values() {
            total = total
                .checked_add(state.total_supply(*asset))
                .unwrap_or(total);
        }
        let ok = total.value() == expected;
        if !ok {
            all_ok = false;
        }
        results.push(json!({
            "id": "supply:total",
            "ok": ok,
            "detail": if ok { Value::Null } else { json!(format!("expected {expected}, got {total}")) },
        }));
    }

    (all_ok, results)
}

