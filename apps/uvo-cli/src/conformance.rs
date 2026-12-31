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
use uvo_ownership::Lock;
use uvo_state::State;
use uvo_transaction::{Leg, Output, SignerRef, Transaction, TxBody};
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, LockId, MandateId, Quantity, TxId,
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

/// Run the vector file, or the directory of them, that `path` names.
///
/// A file is run directly; a directory is walked and every vector file under it
/// is run (a well-formed JSON file that is not a vector is ignored). This is what
/// makes `uvo conformance run --file conformance/vectors` work as well as
/// `--file conformance/vectors/encoding.json`.
pub fn run_path(path: &str) -> Result<String, String> {
    if Path::new(path).is_dir() {
        verify_dir(path)
    } else {
        run_file(path)
    }
}

/// Run the whole frozen corpus, `conformance/`, relative to the current
/// directory (the repository root, as `AGENTS.md` states).
///
/// This is the no-argument form documented in `AGENTS.md`:
/// `cargo run -p uvo-cli -- conformance run`.
pub fn run_default() -> Result<String, String> {
    run_path("conformance")
}

/// Run every vector file under `dir`.
pub fn verify_dir(dir: &str) -> Result<String, String> {
    let root = Path::new(dir);
    let mut files = Vec::new();
    collect_vectors(root, &mut files)?;
    files.sort();
    // Report the walk on stderr: stdout carries the JSON verdict the differential
    // harness parses, so a human-readable list must not go there. A partial walk
    // (a vector file the collector missed) is then visible instead of merely
    // quiet.
    eprintln!(
        "conformance: walked {} vector file(s) under {dir}",
        files.len()
    );
    for file in &files {
        eprintln!("  {}", file.display());
    }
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

/// Collect the vector files under `dir`: every `.json` that parses to an object
/// carrying a string `kind`.
///
/// A well-formed JSON file with **no** `kind` is not a vector (the harness
/// manifest `conformance/harness/implementations.json`, for instance) and is
/// ignored, so the whole `conformance/` tree can be walked. A file that does not
/// parse, or that carries a `kind` the runner does not know, is still an error:
/// the rule ignores *non-vectors*, never broken vectors.
fn collect_vectors(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|error| format!("read {}: {error}", dir.display()))? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_vectors(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
            let text = fs::read_to_string(&path)
                .map_err(|error| format!("read {}: {error}", path.display()))?;
            let root: Value = serde_json::from_str(&text)
                .map_err(|error| format!("parse {}: {error}", path.display()))?;
            if root.get("kind").and_then(Value::as_str).is_some() {
                out.push(path);
            }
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
        let issuer = asset.get("issuer").and_then(Value::as_str).map(entity_of);
        let class = AssetClass::new(&symbol, decimals, issuer, domain);
        ctx.assets.insert(name, class.id);
        state.register_asset(class);
    }

    /// The outputs an earlier op created, by the op's id: the asset, each
    /// output's amount and owner, and the transaction that created them.
    type CreatedOutputs = BTreeMap<String, (AssetClassId, Vec<(Quantity, EntityId)>, TxId)>;

    // Track created outputs so later operations can reference them.
    let mut refs: CreatedOutputs = BTreeMap::new();
    // Track recorded attestations so a `prove` op can reference one by the op
    // that recorded it, instead of embedding a hash in the scenario.
    let mut attested: BTreeMap<String, Hash32> = BTreeMap::new();
    // Track the locks an `unlock` op may name (placed by `lock`, `lease` or
    // `pledge`) and the mandates a `revoke_mandate` op may name (granted by
    // `delegate`), the way `refs` tracks created outputs: by the op that made
    // them, or by the id the scenario embeds as hex.
    let mut locks: BTreeMap<String, LockId> = BTreeMap::new();
    let mut mandated: BTreeMap<String, MandateId> = BTreeMap::new();

    /// Build one leg of an exchange: resolve its inputs from earlier ops' outputs
    /// and its outputs to named entities. Mirrors the `burn`/`consume` input
    /// resolution and the `transfer` output resolution.
    fn build_exchange_leg(
        leg: &Value,
        refs: &CreatedOutputs,
        ctx: &mut Ctx,
    ) -> Result<Leg, String> {
        let mut inputs = Vec::new();
        for reference in leg
            .get("inputs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let from = reference.get("op").and_then(Value::as_str).unwrap_or("");
            let index = reference.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
            match refs.get(from) {
                Some((ref_asset, outs, tx_id)) => match outs.get(index) {
                    Some((amount, to)) => {
                        inputs.push(derive_object_id(
                            *ref_asset,
                            *amount,
                            *to,
                            *tx_id,
                            index as u32,
                        ));
                    }
                    None => return Err(format!("no output {index} on op {from}")),
                },
                None => return Err(format!("unknown op reference {from}")),
            }
        }
        let mut outputs = Vec::new();
        for output in leg
            .get("outputs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let to_name = name_of(&output, "to").unwrap_or_default();
            let to = ctx
                .entities
                .get(&to_name)
                .copied()
                .unwrap_or_else(|| entity_of(&to_name));
            ctx.entities.insert(to_name, to);
            let amount = quantity_of(&output, "amount").unwrap_or(Quantity::ZERO);
            outputs.push(Output { to, amount });
        }
        Ok(Leg { inputs, outputs })
    }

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
        // The attestation this operation records, if it is an `attest` that the
        // engine accepts.
        let mut attest_created: Option<Hash32> = None;
        // The lock this operation places (`lock`, `lease`, `pledge`), so a later
        // `unlock` can reference it.
        let mut lock_created: Option<LockId> = None;
        // The mandate this operation grants (`delegate`), so a later
        // `revoke_mandate` can reference it.
        let mut mandate_created: Option<MandateId> = None;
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
                mandate_created = Some(mandate.id);
                TxBody::Delegate { mandate }
            }
            "lock" => {
                let mut objects = Vec::new();
                let mut holder: Option<EntityId> = None;
                for reference in op
                    .get("objects")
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
                                if holder.is_none() {
                                    holder = Some(*to);
                                }
                                objects.push(derive_object_id(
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
                let reason = name_of(&op, "reason").unwrap_or_else(|_| "lock".to_owned());
                // The engine records the lock under the objects' owner as holder
                // and the transaction nonce, so the runner derives the same id.
                lock_created =
                    holder.map(|holder| Lock::derive_id(&objects, holder, &reason, ctx.clock));
                TxBody::Lock {
                    objects,
                    reason,
                    expires_at: None,
                }
            }
            "burn" | "consume" | "redeem" => {
                let mut objects = Vec::new();
                for reference in op
                    .get("objects")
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
                                objects.push(derive_object_id(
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
                if kind == "burn" {
                    TxBody::Burn { objects }
                } else if kind == "redeem" {
                    TxBody::Redeem { objects }
                } else {
                    TxBody::Consume { objects }
                }
            }
            "exchange" => {
                let leg_a = match op.get("leg_a") {
                    Some(value) => match build_exchange_leg(value, &refs, &mut ctx) {
                        Ok(leg) => leg,
                        Err(error) => {
                            fail(&mut results, &mut all_ok, &op_id, error);
                            continue;
                        }
                    },
                    None => {
                        fail(
                            &mut results,
                            &mut all_ok,
                            &op_id,
                            "exchange needs leg_a".to_owned(),
                        );
                        continue;
                    }
                };
                let leg_b = match op.get("leg_b") {
                    Some(value) => match build_exchange_leg(value, &refs, &mut ctx) {
                        Ok(leg) => leg,
                        Err(error) => {
                            fail(&mut results, &mut all_ok, &op_id, error);
                            continue;
                        }
                    },
                    None => {
                        fail(
                            &mut results,
                            &mut all_ok,
                            &op_id,
                            "exchange needs leg_b".to_owned(),
                        );
                        continue;
                    }
                };
                TxBody::Exchange { leg_a, leg_b }
            }
            "lease" => {
                let reference = op.get("object").cloned().unwrap_or(Value::Null);
                let from = reference.get("op").and_then(Value::as_str).unwrap_or("");
                let index = reference.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let object = match refs.get(from) {
                    Some((ref_asset, outs, tx_id)) => match outs.get(index) {
                        Some((amount, to)) => {
                            derive_object_id(*ref_asset, *amount, *to, *tx_id, index as u32)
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
                };
                let lessee_name = name_of(&op, "lessee").unwrap_or_default();
                let lessee = ensure(&ctx, &lessee_name);
                ctx.entities.insert(lessee_name, lessee);
                let expires_at = op.get("expires_at").and_then(Value::as_u64).unwrap_or(0);
                lock_created = Some(Lock::derive_id(&[object], lessee, "lease", ctx.clock));
                TxBody::Lease {
                    object,
                    lessee,
                    expires_at,
                }
            }
            "pledge" => {
                let reference = op.get("object").cloned().unwrap_or(Value::Null);
                let from = reference.get("op").and_then(Value::as_str).unwrap_or("");
                let index = reference.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let object = match refs.get(from) {
                    Some((ref_asset, outs, tx_id)) => match outs.get(index) {
                        Some((amount, to)) => {
                            derive_object_id(*ref_asset, *amount, *to, *tx_id, index as u32)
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
                };
                let pledgee_name = name_of(&op, "pledgee").unwrap_or_default();
                let pledgee = ensure(&ctx, &pledgee_name);
                ctx.entities.insert(pledgee_name, pledgee);
                lock_created = Some(Lock::derive_id(&[object], pledgee, "pledge", ctx.clock));
                TxBody::Pledge { object, pledgee }
            }
            "lend" => {
                let reference = op.get("object").cloned().unwrap_or(Value::Null);
                let from = reference.get("op").and_then(Value::as_str).unwrap_or("");
                let index = reference.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let object = match refs.get(from) {
                    Some((ref_asset, outs, tx_id)) => match outs.get(index) {
                        Some((amount, to)) => {
                            derive_object_id(*ref_asset, *amount, *to, *tx_id, index as u32)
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
                };
                let borrower_name = name_of(&op, "borrower").unwrap_or_default();
                let borrower = ensure(&ctx, &borrower_name);
                ctx.entities.insert(borrower_name, borrower);
                let due = op.get("due").and_then(Value::as_u64).unwrap_or(0);
                TxBody::Lend {
                    object,
                    borrower,
                    due,
                }
            }
            "attest" => {
                let attester_name = name_of(&op, "attester").unwrap_or_default();
                let attester = ensure(&ctx, &attester_name);
                ctx.entities.insert(attester_name, attester);
                let subject_name = name_of(&op, "subject").unwrap_or_default();
                let subject = ensure(&ctx, &subject_name);
                ctx.entities.insert(subject_name, subject);
                let raw = op.get("digest").and_then(Value::as_str).unwrap_or("");
                let bytes = match hex_bytes(raw) {
                    Ok(bytes) if bytes.len() == 32 => {
                        let mut digest = [0u8; 32];
                        digest.copy_from_slice(&bytes);
                        digest
                    }
                    Ok(bytes) => {
                        fail(
                            &mut results,
                            &mut all_ok,
                            &op_id,
                            format!("attest digest must be 32 bytes, got {}", bytes.len()),
                        );
                        continue;
                    }
                    Err(error) => {
                        fail(&mut results, &mut all_ok, &op_id, error);
                        continue;
                    }
                };
                let digest = Hash32::from_bytes(bytes);
                // The engine keys the registry by this derived id; recording it
                // here is what lets a later `prove` op name the attestation
                // without the scenario embedding a hash.
                attest_created = Some(uvo_state::Attestation::derive_id(attester, subject, digest));
                TxBody::Attest {
                    attester,
                    subject,
                    digest,
                }
            }
            "prove" => {
                let reference = op.get("attestation").cloned().unwrap_or(Value::Null);
                let attestation = if let Some(hex) = reference.get("id").and_then(Value::as_str) {
                    match hex_bytes(hex) {
                        Ok(bytes) if bytes.len() == 32 => {
                            let mut raw = [0u8; 32];
                            raw.copy_from_slice(&bytes);
                            Hash32::from_bytes(raw)
                        }
                        Ok(bytes) => {
                            fail(
                                &mut results,
                                &mut all_ok,
                                &op_id,
                                format!("prove attestation must be 32 bytes, got {}", bytes.len()),
                            );
                            continue;
                        }
                        Err(error) => {
                            fail(&mut results, &mut all_ok, &op_id, error);
                            continue;
                        }
                    }
                } else {
                    let from = reference.get("op").and_then(Value::as_str).unwrap_or("");
                    match attested.get(from) {
                        Some(id) => *id,
                        None => {
                            fail(
                                &mut results,
                                &mut all_ok,
                                &op_id,
                                format!("unknown attestation reference {from}"),
                            );
                            continue;
                        }
                    }
                };
                TxBody::Prove { attestation }
            }
            "unlock" => {
                let reference = op.get("lock").cloned().unwrap_or(Value::Null);
                let lock = if let Some(hex) = reference.get("id").and_then(Value::as_str) {
                    match hex_bytes(hex) {
                        Ok(bytes) if bytes.len() == 32 => {
                            let mut raw = [0u8; 32];
                            raw.copy_from_slice(&bytes);
                            LockId::from_bytes(raw)
                        }
                        Ok(bytes) => {
                            fail(
                                &mut results,
                                &mut all_ok,
                                &op_id,
                                format!("unlock lock must be 32 bytes, got {}", bytes.len()),
                            );
                            continue;
                        }
                        Err(error) => {
                            fail(&mut results, &mut all_ok, &op_id, error);
                            continue;
                        }
                    }
                } else {
                    let from = reference.get("op").and_then(Value::as_str).unwrap_or("");
                    match locks.get(from) {
                        Some(id) => *id,
                        None => {
                            fail(
                                &mut results,
                                &mut all_ok,
                                &op_id,
                                format!("unknown lock reference {from}"),
                            );
                            continue;
                        }
                    }
                };
                TxBody::Unlock { lock }
            }
            "revoke_mandate" => {
                let reference = op.get("mandate").cloned().unwrap_or(Value::Null);
                let mandate = if let Some(hex) = reference.get("id").and_then(Value::as_str) {
                    match hex_bytes(hex) {
                        Ok(bytes) if bytes.len() == 32 => {
                            let mut raw = [0u8; 32];
                            raw.copy_from_slice(&bytes);
                            MandateId::from_bytes(raw)
                        }
                        Ok(bytes) => {
                            fail(
                                &mut results,
                                &mut all_ok,
                                &op_id,
                                format!("revoke mandate id must be 32 bytes, got {}", bytes.len()),
                            );
                            continue;
                        }
                        Err(error) => {
                            fail(&mut results, &mut all_ok, &op_id, error);
                            continue;
                        }
                    }
                } else {
                    let from = reference.get("op").and_then(Value::as_str).unwrap_or("");
                    match mandated.get(from) {
                        Some(id) => *id,
                        None => {
                            fail(
                                &mut results,
                                &mut all_ok,
                                &op_id,
                                format!("unknown mandate reference {from}"),
                            );
                            continue;
                        }
                    }
                };
                TxBody::RevokeMandate {
                    mandate,
                    reason: None,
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
            if let Some(attestation) = attest_created {
                attested.insert(op_id.clone(), attestation);
            }
            if let Some(lock) = lock_created {
                locks.insert(op_id.clone(), lock);
            }
            if let Some(mandate) = mandate_created {
                mandated.insert(op_id.clone(), mandate);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn node(text: &str) -> Value {
        serde_json::from_str(text).expect("test JSON parses")
    }

    fn verdict_of(path: &Path) -> Value {
        let report = run_file(&path.to_string_lossy()).expect("run_file succeeds");
        serde_json::from_str(&report).expect("report is JSON")
    }

    /// The fifteen frozen vector files each pass, report their own kind, and every
    /// case inside them is ok.
    #[test]
    fn every_frozen_vector_passes() {
        let root = repo_root();
        for (rel, kind) in [
            ("conformance/vectors/encoding.json", "encoding"),
            ("conformance/vectors/encoding-bodies.json", "encoding"),
            ("conformance/vectors/rejections.json", "rejections"),
            ("conformance/scenarios/genesis.json", "scenario"),
            ("conformance/scenarios/invariants.json", "scenario"),
            ("conformance/scenarios/burn-consume.json", "scenario"),
            ("conformance/scenarios/redeem.json", "scenario"),
            ("conformance/scenarios/exchange.json", "scenario"),
            ("conformance/scenarios/lease.json", "scenario"),
            ("conformance/scenarios/pledge.json", "scenario"),
            ("conformance/scenarios/lend.json", "scenario"),
            ("conformance/scenarios/attest.json", "scenario"),
            ("conformance/scenarios/prove.json", "scenario"),
            ("conformance/scenarios/unlock.json", "scenario"),
            ("conformance/scenarios/revoke_mandate.json", "scenario"),
        ] {
            let verdict = verdict_of(&root.join(rel));
            assert_eq!(verdict["kind"].as_str(), Some(kind), "{rel}: kind");
            assert_eq!(
                verdict["impl"].as_str(),
                Some("rust-reference"),
                "{rel}: impl"
            );
            assert_eq!(verdict["passed"].as_bool(), Some(true), "{rel}: must pass");
            let results = verdict["results"].as_array().expect("results is an array");
            assert!(!results.is_empty(), "{rel}: has no cases");
            for case in results {
                assert_eq!(case["ok"].as_bool(), Some(true), "{rel}: case {case}");
            }
        }
    }

    /// `verify_dir` walks a directory tree, runs every `.json` it finds and
    /// reports the file count and the overall verdict.
    #[test]
    fn verify_dir_walks_a_tree() {
        let root = repo_root();
        for (rel, count) in [
            ("conformance/vectors", 3usize),
            ("conformance/scenarios", 12),
        ] {
            let report =
                verify_dir(&root.join(rel).to_string_lossy()).expect("verify_dir succeeds");
            let verdict: Value = serde_json::from_str(&report).expect("report is JSON");
            assert_eq!(verdict["impl"].as_str(), Some("rust-reference"), "{rel}");
            assert_eq!(verdict["passed"].as_bool(), Some(true), "{rel}: must pass");
            let files = verdict["files"].as_array().expect("files is an array");
            assert_eq!(files.len(), count, "{rel}: unexpected file count");
            for entry in files {
                assert_eq!(entry["passed"].as_bool(), Some(true), "{rel}: {entry}");
            }
        }
    }

    /// A file that is not a vector, a missing file and malformed JSON are each
    /// refused with a message that names the problem.
    #[test]
    fn run_file_refuses_non_vectors_and_unreadable_paths() {
        let scratch = repo_root().join("target/conformance-tests/refuse-non-vectors");
        fs::create_dir_all(&scratch).expect("scratch dir");

        let unknown = scratch.join("unknown.json");
        fs::write(&unknown, r#"{"kind":"bogus"}"#).expect("write");
        let error = run_file(&unknown.to_string_lossy()).unwrap_err();
        assert!(error.contains("unknown vector kind 'bogus'"), "got {error}");

        let bad = scratch.join("bad.json");
        fs::write(&bad, "{not json").expect("write");
        let error = run_file(&bad.to_string_lossy()).unwrap_err();
        assert!(error.starts_with("parse "), "got {error}");

        let error = run_file(&scratch.join("missing.json").to_string_lossy()).unwrap_err();
        assert!(error.starts_with("read "), "got {error}");

        let error = verify_dir(&scratch.join("no-such-dir").to_string_lossy()).unwrap_err();
        assert!(error.starts_with("read "), "got {error}");

        let _ = fs::remove_dir_all(&scratch);
    }

    /// The vector files under `dir`, discovered independently of the runner: any
    /// `.json` that parses to an object carrying a string `kind`.
    fn vector_files(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            for entry in fs::read_dir(&current).expect("walk the corpus") {
                let path = entry.expect("directory entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
                    let text = fs::read_to_string(&path).expect("read a corpus file");
                    let parsed: Value = serde_json::from_str(&text).expect("corpus JSON parses");
                    if parsed.get("kind").and_then(Value::as_str).is_some() {
                        out.push(path);
                    }
                }
            }
        }
        out.sort();
        out
    }

    /// Walking the whole corpus runs **every** vector file present, and ignores
    /// the non-vector JSON (the harness manifest).
    ///
    /// The expectation is computed here, by this test's own walk, rather than
    /// written down as a count: an absolute number would keep passing if the
    /// corpus grew a vector file the runner failed to pick up, which is the one
    /// thing this test exists to catch. (`run_default` itself is covered end to
    /// end by `tests/cli.rs`, which runs the binary with the repository root as
    /// cwd.)
    #[test]
    fn the_corpus_walk_runs_every_vector_file() {
        let corpus = repo_root().join("conformance");
        let expected = vector_files(&corpus);
        assert!(
            expected.len() >= 6,
            "the frozen corpus is smaller than this test was written for: {expected:?}"
        );
        assert!(
            expected
                .iter()
                .any(|p| p.ends_with("vectors/encoding.json")),
            "this test's own walk is wrong: {expected:?}"
        );

        let report = verify_dir(&corpus.to_string_lossy()).expect("verify_dir succeeds");
        let verdict: Value = serde_json::from_str(&report).expect("report is JSON");
        assert_eq!(verdict["passed"].as_bool(), Some(true), "{report}");

        let mut ran: Vec<PathBuf> = verdict["files"]
            .as_array()
            .expect("files is an array")
            .iter()
            .map(|entry| PathBuf::from(entry["file"].as_str().expect("file is a string")))
            .collect();
        ran.sort();
        assert_eq!(
            ran, expected,
            "the walk did not run exactly the vector files"
        );
        assert!(
            !report.contains("implementations.json"),
            "a non-vector file was run: {report}"
        );
    }

    /// `run_path` accepts a single vector file and a directory of them.
    #[test]
    fn run_path_accepts_a_file_and_a_directory() {
        let root = repo_root();
        let file = root.join("conformance/vectors/encoding.json");
        let by_file = run_path(&file.to_string_lossy()).expect("a vector file runs");
        assert!(by_file.contains("\"passed\":true"), "{by_file}");

        let dir = root.join("conformance/vectors");
        let by_dir = run_path(&dir.to_string_lossy()).expect("a directory runs");
        let verdict: Value = serde_json::from_str(&by_dir).expect("report is JSON");
        assert_eq!(verdict["passed"].as_bool(), Some(true), "{by_dir}");
        assert_eq!(
            verdict["files"].as_array().map(Vec::len),
            Some(3),
            "{by_dir}"
        );
    }

    /// A directory walk runs the vector files and ignores a well-formed JSON file
    /// that is not a vector.
    #[test]
    fn a_directory_walk_ignores_non_vector_json() {
        let scratch = repo_root().join("target/conformance-tests/walk");
        let _ = fs::remove_dir_all(&scratch);
        fs::create_dir_all(&scratch).expect("scratch dir");
        fs::write(
            scratch.join("manifest.json"),
            r#"{"apiVersion":"uvo.conformance/v1","note":"not a vector"}"#,
        )
        .expect("write the manifest");
        fs::write(
            scratch.join("vector.json"),
            r#"{"kind":"encoding","cases":[{"id":"u0","value":{"t":"uint","v":0},"canonical_hex":"00"}]}"#,
        )
        .expect("write the vector");
        let report = verify_dir(&scratch.to_string_lossy()).expect("verify_dir succeeds");
        let verdict: Value = serde_json::from_str(&report).expect("report is JSON");
        assert_eq!(verdict["passed"].as_bool(), Some(true), "{report}");
        assert_eq!(
            verdict["files"].as_array().map(Vec::len),
            Some(1),
            "{report}"
        );
        let _ = fs::remove_dir_all(&scratch);
    }

    /// Pointing `--file` at a well-formed JSON file that is not a vector is an
    /// error, not a silent skip: the skip rule belongs to the directory walk.
    #[test]
    fn run_file_on_a_non_vector_is_an_error() {
        let scratch = repo_root().join("target/conformance-tests/not-a-vector.json");
        fs::create_dir_all(scratch.parent().expect("a parent")).expect("scratch dir");
        fs::write(&scratch, r#"{"apiVersion":"uvo.conformance/v1"}"#).expect("write");
        let error = run_file(&scratch.to_string_lossy()).unwrap_err();
        assert!(error.contains("unknown vector kind"), "got {error}");
    }

    /// Every permission name maps to its own variant; an unknown name is refused
    /// rather than silently defaulted.
    #[test]
    fn permission_names_map_exactly() {
        assert!(matches!(
            permission_of("Transfer"),
            Some(Permission::Transfer)
        ));
        assert!(matches!(permission_of("Issue"), Some(Permission::Issue)));
        assert!(matches!(
            permission_of("Delegate"),
            Some(Permission::Delegate)
        ));
        assert!(matches!(
            permission_of("RevokeMandate"),
            Some(Permission::RevokeMandate)
        ));
        assert!(matches!(
            permission_of("BindIdentity"),
            Some(Permission::BindIdentity)
        ));
        assert!(matches!(permission_of("Lock"), Some(Permission::Lock)));
        assert!(matches!(permission_of("Unlock"), Some(Permission::Unlock)));
        assert!(permission_of("Nope").is_none());
    }

    /// `hex_bytes` decodes hex and names the offending text otherwise.
    #[test]
    fn hex_bytes_accepts_hex_only() {
        assert_eq!(hex_bytes("").unwrap(), Vec::<u8>::new());
        assert_eq!(hex_bytes("00ff").unwrap(), vec![0x00, 0xff]);
        assert_eq!(hex_bytes("0").unwrap_err(), "invalid hex: 0");
        assert_eq!(hex_bytes("zz").unwrap_err(), "invalid hex: zz");
    }

    /// `node_to_cbor` maps every node type and refuses each malformed shape.
    #[test]
    fn node_to_cbor_maps_every_type() {
        assert_eq!(
            node_to_cbor(&node(r#"{"t":"uint","v":7}"#)).unwrap(),
            CborValue::Uint(7)
        );
        assert_eq!(
            node_to_cbor(&node(r#"{"t":"quantity","v":"1000"}"#)).unwrap(),
            CborValue::Uint(1000)
        );
        assert_eq!(
            node_to_cbor(&node(r#"{"t":"hash32","v":"00ff"}"#)).unwrap(),
            CborValue::Bytes(vec![0x00, 0xff])
        );
        assert_eq!(
            node_to_cbor(&node(r#"{"t":"bytes","v":"ab"}"#)).unwrap(),
            CborValue::Bytes(vec![0xab])
        );
        assert_eq!(
            node_to_cbor(&node(r#"{"t":"text","v":"hi"}"#)).unwrap(),
            CborValue::Text("hi".to_owned())
        );
        assert_eq!(
            node_to_cbor(&node(r#"{"t":"bool","v":true}"#)).unwrap(),
            CborValue::Bool(true)
        );
        assert_eq!(
            node_to_cbor(&node(r#"{"t":"null"}"#)).unwrap(),
            CborValue::Null
        );
        assert_eq!(
            node_to_cbor(&node(r#"{"t":"array","v":[{"t":"uint","v":1}]}"#)).unwrap(),
            CborValue::Array(vec![CborValue::Uint(1)])
        );
        assert_eq!(
            node_to_cbor(&node(
                r#"{"t":"map","v":[[{"t":"uint","v":1},{"t":"uint","v":2}]]}"#
            ))
            .unwrap(),
            CborValue::Map(vec![(CborValue::Uint(1), CborValue::Uint(2))])
        );

        // Malformed shapes are refused, each naming its own field.
        assert!(node_to_cbor(&node(r#"{"t":"uint"}"#))
            .unwrap_err()
            .contains("uint.v must be an integer"));
        assert!(node_to_cbor(&node(r#"{"t":"quantity","v":5}"#))
            .unwrap_err()
            .contains("quantity.v must be a string"));
        assert!(node_to_cbor(&node(r#"{"t":"quantity","v":"x"}"#))
            .unwrap_err()
            .contains("bad quantity x"));
        assert!(node_to_cbor(&node(r#"{"t":"bytes"}"#))
            .unwrap_err()
            .contains("bytes.v must be hex"));
        assert!(node_to_cbor(&node(r#"{"t":"text","v":1}"#))
            .unwrap_err()
            .contains("text.v must be a string"));
        assert!(node_to_cbor(&node(r#"{"t":"bool"}"#))
            .unwrap_err()
            .contains("bool.v must be a boolean"));
        assert!(node_to_cbor(&node(r#"{"t":"array","v":1}"#))
            .unwrap_err()
            .contains("array.v must be a list"));
        assert!(
            node_to_cbor(&node(r#"{"t":"map","v":[[{"t":"uint","v":1}]]}"#))
                .unwrap_err()
                .contains("[key, value]")
        );
        assert!(node_to_cbor(&node(
            r#"{"t":"map","v":[[{"t":"uint","v":1},{"t":"uint","v":2},{"t":"uint","v":3}]]}"#
        ))
        .unwrap_err()
        .contains("[key, value]"));
        assert!(node_to_cbor(&node(r#"{"t":"weird"}"#))
            .unwrap_err()
            .contains("unknown node type 'weird'"));
    }

    /// The scenario field helpers read the value and name what is missing.
    #[test]
    fn scenario_field_helpers_report_missing_values() {
        assert_eq!(
            name_of(&node(r#"{"name":"alice"}"#), "name").unwrap(),
            "alice"
        );
        assert_eq!(
            name_of(&node(r#"{}"#), "name").unwrap_err(),
            "missing string field 'name'"
        );
        assert_eq!(
            quantity_of(&node(r#"{"amount":"42"}"#), "amount")
                .unwrap()
                .value(),
            42
        );
        assert_eq!(
            quantity_of(&node(r#"{}"#), "amount").unwrap_err(),
            "missing amount 'amount'"
        );
        assert_eq!(
            quantity_of(&node(r#"{"amount":"x"}"#), "amount").unwrap_err(),
            "bad amount 'x'"
        );
    }

    /// `auth_for` builds one signer reference per signer, marks only the valid
    /// devices verified, and refuses an unknown identity or a non-list.
    #[test]
    fn auth_for_marks_and_skips_signers() {
        let ctx = Ctx {
            domain: DomainId::from_hash(sha("domain")),
            chain: ChainId::from_hash(sha("chain")),
            entities: BTreeMap::from([("alice".to_owned(), entity_of("alice"))]),
            assets: BTreeMap::new(),
            clock: 0,
        };
        let signers = node(
            r#"[{"identity":"alice","device":"alice-p"},{"identity":"alice","device":"alice-s"}]"#,
        );
        let invalid = node(r#"["alice-s"]"#);
        let (refs, auth) = auth_for(&signers, &invalid, &ctx).expect("auth_for succeeds");
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].identity, entity_of("alice"));
        assert_eq!(refs[0].device, device_of("alice-p"));
        assert_eq!(refs[1].device, device_of("alice-s"));
        assert!(auth.is_verified(entity_of("alice"), device_of("alice-p")));
        assert!(!auth.is_verified(entity_of("alice"), device_of("alice-s")));

        assert!(auth_for(
            &node(r#"[{"identity":"bob","device":"bob"}]"#),
            &Value::Null,
            &ctx
        )
        .unwrap_err()
        .contains("unknown entity bob"));
        assert!(auth_for(&Value::from(1), &Value::Null, &ctx)
            .unwrap_err()
            .contains("signers must be a list"));
        assert!(
            auth_for(&node(r#"[{"device":"alice-p"}]"#), &Value::Null, &ctx)
                .unwrap_err()
                .contains("missing string field 'identity'")
        );
    }

    /// Run a scenario written as JSON text and return its verdict object.
    fn scenario(text: &str) -> Value {
        let (passed, results) = run_scenario(&node(text));
        json!({ "passed": passed, "results": results })
    }

    /// The case with this op id, from a verdict built by `scenario`.
    fn case_of<'v>(verdict: &'v Value, id: &str) -> &'v Value {
        verdict["results"]
            .as_array()
            .expect("results is an array")
            .iter()
            .find(|case| case["id"].as_str() == Some(id))
            .unwrap_or_else(|| panic!("no case {id} in {verdict}"))
    }

    /// The scenario clock advances on every operation, so two operations that
    /// are otherwise byte-identical are two DIFFERENT transactions: the repeated
    /// issue is accepted a second time, not refused as a replay of itself.
    #[test]
    fn the_scenario_clock_advances_on_every_op() {
        let verdict = scenario(
            r#"{
              "id": "clock",
              "assets": [{"name": "test", "symbol": "TST", "issuer": "issuer"}],
              "ops": [
                {"id": "bind-issuer", "op": "identity", "name": "issuer", "devices": ["issuer-1"],
                 "signers": [{"identity": "issuer", "device": "issuer-1"}]},
                {"id": "bind-alice", "op": "identity", "name": "alice", "devices": ["alice-1"],
                 "signers": [{"identity": "alice", "device": "alice-1"}]},
                {"id": "issue-1", "op": "issue", "asset": "test", "to": "alice", "amount": "100",
                 "signers": [{"identity": "issuer", "device": "issuer-1"}]},
                {"id": "issue-2", "op": "issue", "asset": "test", "to": "alice", "amount": "100",
                 "signers": [{"identity": "issuer", "device": "issuer-1"}]}
              ],
              "expect": {"final": {"alice": "200"}, "total": "200"}
            }"#,
        );
        for id in ["issue-1", "issue-2"] {
            assert_eq!(
                case_of(&verdict, id)["ok"].as_bool(),
                Some(true),
                "{verdict}"
            );
        }
        assert_eq!(verdict["passed"].as_bool(), Some(true), "{verdict}");
    }

    /// Every way an operation can disagree with its expectation is reported: a
    /// rejection whose declared code is wrong, a rejection with no code declared,
    /// and an acceptance where a rejection was expected.
    #[test]
    fn scenario_expectations_report_each_mismatch() {
        // The third operation is signed by the wrong identity, so the engine
        // refuses it with `UnauthorizedIssuance` -- independent of the clock.
        let base = |expect: &str| {
            format!(
                r#"{{
                  "id": "mismatch",
                  "assets": [{{"name": "test", "symbol": "TST", "issuer": "issuer"}}],
                  "ops": [
                    {{"id": "bind-issuer", "op": "identity", "name": "issuer", "devices": ["issuer-1"],
                     "signers": [{{"identity": "issuer", "device": "issuer-1"}}]}},
                    {{"id": "bind-alice", "op": "identity", "name": "alice", "devices": ["alice-1"],
                     "signers": [{{"identity": "alice", "device": "alice-1"}}]}},
                    {{"id": "issue-by-alice", "op": "issue", "asset": "test", "to": "alice", "amount": "100",
                     "signers": [{{"identity": "alice", "device": "alice-1"}}],
                     "expect": {expect}}}
                  ]
                }}"#
            )
        };

        // A declared code that is not the real one: the detail names BOTH.
        let verdict = scenario(&base(r#"{"ok": false, "code": "NotTheRealCode"}"#));
        let case = case_of(&verdict, "issue-by-alice");
        assert_eq!(case["ok"].as_bool(), Some(false), "{verdict}");
        let detail = case["detail"].as_str().unwrap_or_default();
        assert!(
            detail.contains("expected rejection NotTheRealCode"),
            "{detail}"
        );
        assert!(detail.contains("UnauthorizedIssuance"), "{detail}");

        // A rejection with no code declared is still a failure, and the code is
        // named in the detail.
        let verdict = scenario(&base(r#"{"ok": false}"#));
        let case = case_of(&verdict, "issue-by-alice");
        assert_eq!(case["ok"].as_bool(), Some(false), "{verdict}");
        assert!(
            case["detail"]
                .as_str()
                .unwrap_or_default()
                .contains("UnauthorizedIssuance"),
            "{verdict}"
        );

        // A rejection was expected but the operation was accepted.
        let verdict = scenario(
            r#"{
              "id": "accepted",
              "assets": [{"name": "test", "symbol": "TST", "issuer": "issuer"}],
              "ops": [
                {"id": "bind-issuer", "op": "identity", "name": "issuer", "devices": ["issuer-1"],
                 "signers": [{"identity": "issuer", "device": "issuer-1"}]},
                {"id": "bind-alice", "op": "identity", "name": "alice", "devices": ["alice-1"],
                 "signers": [{"identity": "alice", "device": "alice-1"}]},
                {"id": "issue", "op": "issue", "asset": "test", "to": "alice", "amount": "100",
                 "signers": [{"identity": "issuer", "device": "issuer-1"}],
                 "expect": {"ok": false}}
              ]
            }"#,
        );
        let case = case_of(&verdict, "issue");
        assert_eq!(case["ok"].as_bool(), Some(false), "{verdict}");
        assert!(
            case["detail"]
                .as_str()
                .unwrap_or_default()
                .contains("expected a rejection but the transaction was accepted"),
            "{verdict}"
        );
    }

    /// An identity with a name already in the map is NOT aliased under an
    /// `anon-<hex8>` name: the alias exists only for a signer the scenario never
    /// named, so a scenario cannot reach a named identity through it.
    #[test]
    fn a_named_identity_is_not_aliased_as_anon() {
        let alias = format!("anon-{}", &entity_of("alice").to_hex()[..8]);
        let verdict = scenario(&format!(
            r#"{{
              "id": "alias",
              "assets": [{{"name": "test", "symbol": "TST", "issuer": "issuer"}}],
              "ops": [
                {{"id": "bind-alice", "op": "identity", "name": "alice", "devices": ["alice-1"],
                 "signers": [{{"identity": "alice", "device": "alice-1"}}]}},
                {{"id": "bind-issuer", "op": "identity", "name": "issuer", "devices": ["issuer-1"],
                 "signers": [{{"identity": "issuer", "device": "issuer-1"}}]}},
                {{"id": "issue-to-alias", "op": "issue", "asset": "test", "to": "{alias}", "amount": "100",
                 "signers": [{{"identity": "issuer", "device": "issuer-1"}}],
                 "expect": {{"ok": false, "code": "UnknownIdentity"}}}}
              ],
              "expect": {{"final": {{"alice": "0"}}, "total": "0"}}
            }}"#
        ));
        // The alias resolves to a synthetic identity, which is not registered, so
        // the issue is refused with the declared code and Alice is credited
        // nothing.
        assert_eq!(
            case_of(&verdict, "issue-to-alias")["ok"].as_bool(),
            Some(true),
            "{verdict}"
        );
        assert_eq!(
            case_of(&verdict, "balance:alice")["ok"].as_bool(),
            Some(true),
            "{verdict}"
        );
        assert_eq!(verdict["passed"].as_bool(), Some(true), "{verdict}");
    }

    /// Kills `replace match guard bytes.len() == 32 with true in run_scenario` at
    /// the attest-digest arm: an `attest` op whose digest is not 32 bytes must be
    /// REPORTED as a failing
    /// case, not copied into a fixed-size buffer (which would panic and take the
    /// whole run down). The assertion is on the report, so the test fails either
    /// way the guard breaks -- a panic is a failure too.
    #[test]
    fn a_short_attest_digest_is_reported_not_panicked() {
        let scratch = repo_root().join("target/conformance-tests/short-attest-digest");
        fs::create_dir_all(&scratch).expect("scratch dir");
        let scenario = scratch.join("short-digest.json");
        fs::write(
            &scenario,
            r#"{"kind":"scenario","id":"short-digest","assets":[{"name":"test","symbol":"TEST","decimals":0,"issuer":"emitter"}],"ops":[{"id":"bind_alice","op":"identity","name":"alice","devices":["alice_p"],"signers":[{"identity":"alice","device":"alice_p"}]},{"id":"bad_attest","op":"attest","attester":"alice","subject":"alice","digest":"aabb","signers":[{"identity":"alice","device":"alice_p"}]}]}"#,
        )
        .expect("write");
        let report = run_file(&scenario.to_string_lossy()).expect("run_file succeeds");
        let verdict: Value = serde_json::from_str(&report).expect("report is JSON");
        assert_eq!(
            verdict["passed"].as_bool(),
            Some(false),
            "a 2-byte digest must fail the run: {report}"
        );
        let results = verdict["results"].as_array().expect("results is an array");
        let detail = results
            .iter()
            .filter_map(|case| case["detail"].as_str())
            .find(|detail| detail.contains("must be 32 bytes"))
            .unwrap_or_else(|| panic!("the failure must name the digest length: {report}"));
        assert!(
            detail.contains("got 2"),
            "the detail names the length: {detail}"
        );
        let _ = fs::remove_dir_all(&scratch);
    }

    /// Kills the same mutant class in the `prove` op's id path
    /// (`replace match guard bytes.len() == 32 with true in run_scenario`) and
    /// the one that swallows the hex error: a `prove` whose attestation id is
    /// short, or is not hex at all, must be REPORTED as a failing case rather
    /// than copied into a fixed-size buffer (which would panic).
    #[test]
    fn a_bad_prove_attestation_id_is_reported_not_panicked() {
        let scratch = repo_root().join("target/conformance-tests/bad-prove-id");
        fs::create_dir_all(&scratch).expect("scratch dir");
        let scenario = scratch.join("bad-prove-id.json");
        fs::write(
            &scenario,
            r#"{"kind":"scenario","id":"bad-prove-id","assets":[{"name":"test","symbol":"TEST","decimals":0,"issuer":"emitter"}],"ops":[{"id":"bind_alice","op":"identity","name":"alice","devices":["alice_p"],"signers":[{"identity":"alice","device":"alice_p"}]},{"id":"short_id","op":"prove","attestation":{"id":"aabb"},"signers":[{"identity":"alice","device":"alice_p"}]},{"id":"not_hex","op":"prove","attestation":{"id":"zz"},"signers":[{"identity":"alice","device":"alice_p"}]}]}"#,
        )
        .expect("write");
        let report = run_file(&scenario.to_string_lossy()).expect("run_file succeeds");
        let verdict: Value = serde_json::from_str(&report).expect("report is JSON");
        assert_eq!(
            verdict["passed"].as_bool(),
            Some(false),
            "a malformed id must fail the run: {report}"
        );
        let results = verdict["results"].as_array().expect("results is an array");
        let details: Vec<&str> = results
            .iter()
            .filter_map(|case| case["detail"].as_str())
            .collect();
        assert!(
            details
                .iter()
                .any(|detail| detail.contains("must be 32 bytes")),
            "the length problem must be named: {report}"
        );
        assert!(
            details.iter().any(|detail| detail.contains("invalid hex")),
            "the hex problem must be named: {report}"
        );
        let _ = fs::remove_dir_all(&scratch);
    }

    /// Kills `replace match guard bytes.len() == 32 with true in run_scenario` at
    /// the `unlock` arm. The mutant survived the full-scope run of 2026-12-16
    /// because nothing drove a short or non-hex id into this arm: the existing
    /// tests name the mutant class but exercise only `attest` and `prove`, and the
    /// mutant name is identical for all four sites, which read as covered. A lock
    /// id that is not 32 bytes, or is not hex, must be REPORTED as a failing case,
    /// not copied into a fixed-size buffer (which panics and takes the whole run
    /// down). The assertion is on the report, so the test fails either way the
    /// guard breaks.
    #[test]
    fn a_bad_unlock_lock_id_is_reported_not_panicked() {
        let verdict = scenario(
            r#"{
              "id": "bad-unlock-id",
              "assets": [{"name": "test", "symbol": "TST", "issuer": "issuer"}],
              "ops": [
                {"id": "bind-alice", "op": "identity", "name": "alice", "devices": ["alice-1"],
                 "signers": [{"identity": "alice", "device": "alice-1"}]},
                {"id": "short-lock", "op": "unlock", "lock": {"id": "aabb"},
                 "signers": [{"identity": "alice", "device": "alice-1"}]},
                {"id": "not-hex-lock", "op": "unlock", "lock": {"id": "zz"},
                 "signers": [{"identity": "alice", "device": "alice-1"}]}
              ]
            }"#,
        );
        assert_eq!(
            verdict["passed"].as_bool(),
            Some(false),
            "a bad id must fail the run: {verdict}"
        );
        let short = case_of(&verdict, "short-lock");
        assert_eq!(short["ok"].as_bool(), Some(false), "{verdict}");
        let detail = short["detail"].as_str().unwrap_or_default();
        assert!(detail.contains("unlock lock must be 32 bytes"), "{detail}");
        assert!(
            detail.contains("got 2"),
            "the detail names the length: {detail}"
        );
        let not_hex = case_of(&verdict, "not-hex-lock");
        assert_eq!(not_hex["ok"].as_bool(), Some(false), "{verdict}");
        assert!(
            not_hex["detail"]
                .as_str()
                .unwrap_or_default()
                .contains("invalid hex"),
            "the hex problem must be named: {verdict}"
        );
    }

    /// The same guard, at the `revoke_mandate` arm, for the same measured reason:
    /// the mutant survived because the class name was read as covered while this
    /// arm was never driven with a bad mandate id.
    #[test]
    fn a_bad_revoke_mandate_id_is_reported_not_panicked() {
        let verdict = scenario(
            r#"{
              "id": "bad-mandate-id",
              "assets": [{"name": "test", "symbol": "TST", "issuer": "issuer"}],
              "ops": [
                {"id": "bind-alice", "op": "identity", "name": "alice", "devices": ["alice-1"],
                 "signers": [{"identity": "alice", "device": "alice-1"}]},
                {"id": "short-mandate", "op": "revoke_mandate", "mandate": {"id": "aabb"},
                 "signers": [{"identity": "alice", "device": "alice-1"}]},
                {"id": "not-hex-mandate", "op": "revoke_mandate", "mandate": {"id": "zz"},
                 "signers": [{"identity": "alice", "device": "alice-1"}]}
              ]
            }"#,
        );
        assert_eq!(
            verdict["passed"].as_bool(),
            Some(false),
            "a bad id must fail the run: {verdict}"
        );
        let short = case_of(&verdict, "short-mandate");
        assert_eq!(short["ok"].as_bool(), Some(false), "{verdict}");
        let detail = short["detail"].as_str().unwrap_or_default();
        assert!(
            detail.contains("revoke mandate id must be 32 bytes"),
            "{detail}"
        );
        assert!(
            detail.contains("got 2"),
            "the detail names the length: {detail}"
        );
        let not_hex = case_of(&verdict, "not-hex-mandate");
        assert_eq!(not_hex["ok"].as_bool(), Some(false), "{verdict}");
        assert!(
            not_hex["detail"]
                .as_str()
                .unwrap_or_default()
                .contains("invalid hex"),
            "the hex problem must be named: {verdict}"
        );
    }
}
