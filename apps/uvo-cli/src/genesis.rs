//! The Genesis experiment: a local, deterministic economic run with real HIDE
//! identities, ending in the conservation proof `660 + 300 + 40 = 1000`.
//!
//! Everything here is real except the absence of a network: identities are HIDE
//! device logs, every transaction is signed with the hybrid Ed25519 + ML-DSA-65
//! scheme, and every signature is verified before the engine sees it.

use uvo_authority::{Mandate, Permission, Recipient};
use uvo_execution::{apply, AuthReport, Rejection, RejectionCode};
use uvo_hide::{Device, Identity};
use uvo_state::State;
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_types::{
    AssetClassId, ChainId, DomainId, EntityId, Hash32, ObjectId, Quantity, TxId, UvoError,
};
use uvo_value::{derive_object_id, AssetClass};

/// A small harness that keeps the state and signs transactions for us.
struct World {
    state: State,
    domain: DomainId,
    chain: ChainId,
    clock: u64,
}

impl World {
    fn new(domain: DomainId, chain: ChainId) -> World {
        World {
            state: State::new(domain),
            domain,
            chain,
            clock: 0,
        }
    }

    /// Build a transaction, sign it with each device, verify every signature,
    /// then apply it. Returns the transaction id on acceptance.
    fn submit(&mut self, body: TxBody, signers: &[(EntityId, &Device)]) -> Result<TxId, Rejection> {
        self.clock += 1;
        let tx = Transaction {
            domain: self.domain,
            chain: self.chain,
            timestamp: self.clock,
            nonce: self.clock,
            body,
            signers: signers
                .iter()
                .map(|(identity, device)| SignerRef {
                    identity: *identity,
                    device: device.id(),
                })
                .collect(),
        };
        let tx_id = tx.id();

        // Verify the real hybrid signatures, exactly as a peer would.
        let mut auth = AuthReport::new();
        for (identity, device) in signers {
            let signature = uvo_hide::sign_tx(*device, tx_id.to_hash());
            uvo_hide::verify_tx(&device.verifying().to_bytes(), tx_id.to_hash(), &signature.bytes).map_err(
                |error| Rejection {
                    code: RejectionCode::SignatureMissing,
                    detail: error.to_string(),
                },
            )?;
            auth.mark_verified(*identity, device.id());
        }

        let next = apply(&self.state, &tx, &auth)?;
        self.state = next;
        Ok(tx_id)
    }
}

fn identity_of(identity: &Identity) -> EntityId {
    EntityId::from_hash(identity.root())
}

fn bind_body(identity: EntityId, root: Hash32, devices: &[&Device], via_recovery: bool) -> TxBody {
    TxBody::BindIdentity {
        identity,
        root,
        devices: devices.iter().map(|device| device.id()).collect(),
        via_recovery,
    }
}

fn step(out: &mut String, index: u32, text: &str) {
    out.push_str(&format!("{index:>2}. {text}\n"));
}

fn verdict(out: &mut String, ok: bool, detail: &str) {
    if ok {
        out.push_str(&format!("    accepted - {detail}\n"));
    } else {
        out.push_str(&format!("    REJECTED - {detail}\n"));
    }
}

/// The conservation predicate: Alice, Bob and the provider hold exactly the
/// expected amounts, those amounts sum to the issued total, and the supply is
/// still that total.
///
/// Extracted from `run_genesis` so the conjunction itself is pinned by a unit
/// test: the scenario only ever reaches the all-true input, so an inline
/// `&&`/`==` chain there could be weakened without any test noticing. This
/// function fails for every single term made wrong.
fn conservation_holds(
    alice: Quantity,
    bob: Quantity,
    provider: Quantity,
    sum: Quantity,
    total: Quantity,
) -> bool {
    alice == Quantity::new(660)
        && bob == Quantity::new(300)
        && provider == Quantity::new(40)
        && sum == Quantity::new(1000)
        && total == Quantity::new(1000)
}

/// Run the scenario and return a human-readable report.
pub fn run_genesis() -> Result<String, String> {
    let mut out = String::new();
    let domain = DomainId::from_hash(uvo_crypto::sha256(b"UVO/genesis/domain"));
    let chain = ChainId::from_hash(uvo_crypto::sha256(b"UVO/genesis/chain"));
    let mut world = World::new(domain, chain);

    out.push_str("UVO Genesis - local deterministic economic run\n");
    out.push_str("=============================================\n");
    out.push_str(&format!(
        "domain {}\nchain  {}\n\n",
        world.domain, world.chain
    ));

    // --- identities (real HIDE device logs) -------------------------------
    let emitter = Identity::create("emitter").map_err(|e| e.to_string())?;
    let mut alice = Identity::create("alice").map_err(|e| e.to_string())?;
    // The Genesis scenario rebuilds a device from its stored seed to show that
    // recovery reproduces the same device.
    // key-material-ok: seed restore in the Genesis scenario.
    let alice_p = Device::from_seed(&alice.founder.seed()).map_err(|e| e.to_string())?;
    // key-material-ok: the Genesis scenario generates a second, enrolled device.
    let alice_s = Device::generate().map_err(|e| e.to_string())?;
    alice
        .enrol(&alice_p, &alice_s, "alice-tablet")
        .map_err(|e| e.to_string())?;
    // key-material-ok: the Genesis scenario generates the recovery replacement.
    let alice_new = Device::generate().map_err(|e| e.to_string())?;
    let bob = Identity::create("bob").map_err(|e| e.to_string())?;
    let agent = Identity::create("agent").map_err(|e| e.to_string())?;
    let provider = Identity::create("provider").map_err(|e| e.to_string())?;

    let emitter_id = identity_of(&emitter);
    let alice_id = identity_of(&alice);
    let bob_id = identity_of(&bob);
    let agent_id = identity_of(&agent);
    let provider_id = identity_of(&provider);

    let mut step_index = 0;
    let record =
        |out: &mut String, label: &str, result: &Result<TxId, Rejection>, index: &mut u32| {
            *index += 1;
            step(out, *index, label);
            match result {
                Ok(id) => verdict(out, true, &format!("tx {}", &id.to_hex()[..16])),
                Err(rejection) => verdict(
                    out,
                    false,
                    &format!("{}: {}", rejection.code, rejection.detail),
                ),
            }
        };

    // Register the identities in the economic state (HIDE log -> snapshot).
    let r = world.submit(
        bind_body(emitter_id, emitter.root(), &[&emitter.founder], false),
        &[(emitter_id, &emitter.founder)],
    );
    record(&mut out, "bind identity 'emitter'", &r, &mut step_index);

    let r = world.submit(
        bind_body(alice_id, alice.root(), &[&alice_p, &alice_s], false),
        &[(alice_id, &alice_p)],
    );
    record(
        &mut out,
        "bind identity 'alice' (two devices)",
        &r,
        &mut step_index,
    );

    let r = world.submit(
        bind_body(bob_id, bob.root(), &[&bob.founder], false),
        &[(bob_id, &bob.founder)],
    );
    record(&mut out, "bind identity 'bob'", &r, &mut step_index);

    let r = world.submit(
        bind_body(agent_id, agent.root(), &[&agent.founder], false),
        &[(agent_id, &agent.founder)],
    );
    record(&mut out, "bind identity 'agent'", &r, &mut step_index);

    let r = world.submit(
        bind_body(provider_id, provider.root(), &[&provider.founder], false),
        &[(provider_id, &provider.founder)],
    );
    record(&mut out, "bind identity 'provider'", &r, &mut step_index);

    // --- asset class (a governance action, not a transaction) -------------
    let asset = AssetClass::new("TEST", 0, Some(emitter_id), domain);
    let asset_id: AssetClassId = asset.id;
    world.state.register_asset(asset);
    out.push('\n');
    step(
        &mut out,
        {
            step_index += 1;
            step_index
        },
        "register asset class 'TEST' (issuer = emitter)",
    );
    out.push_str(&format!("    asset {}\n\n", asset_id.to_hex()));

    // --- issue 1000 to Alice ----------------------------------------------
    let r = world.submit(
        TxBody::Issue {
            asset: asset_id,
            to: alice_id,
            amount: Quantity::new(1000),
        },
        &[(emitter_id, &emitter.founder)],
    );
    let issue_id = *r.as_ref().unwrap_or(&TxId::ZERO);
    record(
        &mut out,
        "emit: issuer creates 1000 TEST for alice",
        &r,
        &mut step_index,
    );
    let o1: ObjectId = derive_object_id(asset_id, Quantity::new(1000), alice_id, issue_id, 0);

    // --- transfer 300 to Bob ----------------------------------------------
    let r = world.submit(
        TxBody::Transfer {
            inputs: vec![o1],
            outputs: vec![
                Output {
                    to: bob_id,
                    amount: Quantity::new(300),
                },
                Output {
                    to: alice_id,
                    amount: Quantity::new(700),
                },
            ],
            memo: Some("genesis transfer".to_owned()),
        },
        &[(alice_id, &alice_p)],
    );
    let transfer_id = *r.as_ref().unwrap_or(&TxId::ZERO);
    record(
        &mut out,
        "transfer: alice sends 300 to bob (change 700)",
        &r,
        &mut step_index,
    );
    let _o_bob: ObjectId = derive_object_id(asset_id, Quantity::new(300), bob_id, transfer_id, 0);
    let o_alice: ObjectId =
        derive_object_id(asset_id, Quantity::new(700), alice_id, transfer_id, 1);

    // --- revoke Alice's second device -------------------------------------
    let r = world.submit(
        bind_body(alice_id, alice.root(), &[&alice_p], false),
        &[(alice_id, &alice_p)],
    );
    record(
        &mut out,
        "revoke device 'alice-tablet'",
        &r,
        &mut step_index,
    );

    // --- the revoked device tries to spend --------------------------------
    let r = world.submit(
        TxBody::Transfer {
            inputs: vec![o_alice],
            outputs: vec![Output {
                to: bob_id,
                amount: Quantity::new(700),
            }],
            memo: None,
        },
        &[(alice_id, &alice_s)],
    );
    record(
        &mut out,
        "revoked device tries to spend (must be refused)",
        &r,
        &mut step_index,
    );

    // --- delegate "max 50" to the agent -----------------------------------
    let mandate = Mandate {
        id: uvo_types::MandateId::ZERO,
        principal: alice_id,
        delegate: agent_id,
        permissions: vec![Permission::Transfer],
        limit: Some(Quantity::new(50)),
        asset: Some(asset_id),
        domain,
        recipients: Recipient::Any,
        valid_from: 0,
        expires_at: Some(1_000_000),
        nonce: 1,
        delegatable: false,
        parent: None,
    }
    .with_id();
    let r = world.submit(
        TxBody::Delegate {
            mandate: mandate.clone(),
        },
        &[(alice_id, &alice_p)],
    );
    record(
        &mut out,
        "alice delegates 'max 50 TEST' to the agent",
        &r,
        &mut step_index,
    );

    // --- the agent pays the compute provider 40 ---------------------------
    let r = world.submit(
        TxBody::Transfer {
            inputs: vec![o_alice],
            outputs: vec![
                Output {
                    to: provider_id,
                    amount: Quantity::new(40),
                },
                Output {
                    to: alice_id,
                    amount: Quantity::new(660),
                },
            ],
            memo: Some("compute payment".to_owned()),
        },
        &[(agent_id, &agent.founder)],
    );
    record(
        &mut out,
        "agent pays provider 40 within the mandate",
        &r,
        &mut step_index,
    );

    // --- double-spend attempt ---------------------------------------------
    let r = world.submit(
        TxBody::Transfer {
            inputs: vec![o1],
            outputs: vec![Output {
                to: alice_id,
                amount: Quantity::new(1000),
            }],
            memo: None,
        },
        &[(alice_id, &alice_p)],
    );
    record(
        &mut out,
        "replay the spent 1000 object (double-spend, must be refused)",
        &r,
        &mut step_index,
    );

    // --- recover Alice's identity onto a new device -----------------------
    let r = world.submit(
        bind_body(alice_id, alice.root(), &[&alice_new], true),
        &[(alice_id, &alice_new)],
    );
    record(
        &mut out,
        "recover alice's identity onto a new device",
        &r,
        &mut step_index,
    );

    // --- conservation -----------------------------------------------------
    let alice_balance = world.state.balance_of(alice_id, asset_id);
    let bob_balance = world.state.balance_of(bob_id, asset_id);
    let provider_balance = world.state.balance_of(provider_id, asset_id);
    let total = world.state.total_supply(asset_id);
    let sum = alice_balance
        .checked_add(bob_balance)
        .and_then(|value| value.checked_add(provider_balance))
        .map_err(|error: UvoError| error.to_string())?;

    out.push('\n');
    out.push_str("Final balances (TEST)\n");
    out.push_str(&format!("  alice    {alice_balance}\n"));
    out.push_str(&format!("  bob      {bob_balance}\n"));
    out.push_str(&format!("  provider {provider_balance}\n"));
    out.push_str(&format!("  -----------------------\n  sum      {sum}\n"));
    out.push_str(&format!("  supply   {total}\n"));
    out.push_str(&format!(
        "  alice's ownership survived recovery onto a new device: {}\n",
        world.state.balance_of(alice_id, asset_id) == Quantity::new(660)
    ));

    let ok = conservation_holds(alice_balance, bob_balance, provider_balance, sum, total);

    out.push_str(&format!("\nCONSERVATION: {alice_balance} + {bob_balance} + {provider_balance} = {sum}  (supply {total})\n"));
    out.push_str(if ok {
        "GENESIS OK\n"
    } else {
        "GENESIS FAILED\n"
    });
    if !ok {
        return Err("conservation or expected balances did not hold".to_owned());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genesis_holds() {
        let report = run_genesis().expect("genesis runs");
        assert!(report.contains("660 + 300 + 40 = 1000"));
        assert!(report.contains("GENESIS OK"));
        // The steps are numbered from 1, in order, and the asset registration is
        // the sixth: a weakened step counter shows here.
        assert!(report.contains(" 1. bind identity 'emitter'\n"));
        assert!(report.contains(" 6. register asset class 'TEST' (issuer = emitter)\n"));
        assert!(report.contains(" 8. transfer: alice sends 300 to bob (change 700)\n"));
        // The two refusals the scenario depends on really are refusals.
        assert!(report.contains("REJECTED - UntrustedDevice"));
        assert!(report.contains("REJECTED - DoubleSpend"));
    }

    /// The conservation predicate is a conjunction: every single term made wrong
    /// makes it false.
    #[test]
    fn conservation_predicate_pins_every_term() {
        let holds = |alice, bob, provider, sum, total| {
            conservation_holds(
                Quantity::new(alice),
                Quantity::new(bob),
                Quantity::new(provider),
                Quantity::new(sum),
                Quantity::new(total),
            )
        };
        assert!(holds(660, 300, 40, 1000, 1000));
        assert!(!holds(661, 300, 40, 1000, 1000));
        assert!(!holds(660, 301, 40, 1000, 1000));
        assert!(!holds(660, 300, 41, 1000, 1000));
        assert!(!holds(660, 300, 40, 1001, 1000));
        assert!(!holds(660, 300, 40, 1000, 1001));
    }

    /// The report helpers write exactly the documented shapes.
    #[test]
    fn report_helpers_format_exactly() {
        let mut out = String::new();
        step(&mut out, 1, "bind identity 'emitter'");
        step(&mut out, 12, "twelve");
        assert_eq!(out, " 1. bind identity 'emitter'\n12. twelve\n");

        let mut out = String::new();
        verdict(&mut out, true, "tx deadbeef");
        verdict(&mut out, false, "DoubleSpend: already spent");
        assert_eq!(
            out,
            "    accepted - tx deadbeef\n    REJECTED - DoubleSpend: already spent\n"
        );
    }

    /// `identity_of` derives the id from the identity root, and `bind_body`
    /// carries the identity, root, device list and recovery flag it was given.
    #[test]
    fn identity_of_and_bind_body_use_their_inputs() {
        let identity = Identity::create("binder").expect("identity");
        let id = identity_of(&identity);
        assert_eq!(id, EntityId::from_hash(identity.root()));
        // Two identities have two ids, so the derivation is not a constant.
        let other = Identity::create("binder-2").expect("identity");
        assert_ne!(id, identity_of(&other));

        let body = bind_body(id, identity.root(), &[&identity.founder], true);
        match body {
            TxBody::BindIdentity {
                identity: got,
                root,
                devices,
                via_recovery,
            } => {
                assert_eq!(got, id);
                assert_eq!(root, identity.root());
                assert_eq!(devices, vec![identity.founder.id()]);
                assert!(via_recovery);
            }
            other => panic!("expected a BindIdentity, got {other:?}"),
        }

        // The recovery flag is carried through, not defaulted.
        let direct = bind_body(id, identity.root(), &[&identity.founder], false);
        assert!(matches!(
            direct,
            TxBody::BindIdentity {
                via_recovery: false,
                ..
            }
        ));
    }

    /// `World::submit` numbers each transaction from one, signs it with the real
    /// device, verifies that signature, applies it and returns its real id.
    #[test]
    fn world_submit_numbers_signs_and_applies_each_transaction() {
        let domain = DomainId::from_hash(uvo_crypto::sha256(b"test/genesis/domain"));
        let chain = ChainId::from_hash(uvo_crypto::sha256(b"test/genesis/chain"));
        let mut world = World::new(domain, chain);
        let alice = Identity::create("submit-alice").expect("identity");
        let alice_id = identity_of(&alice);
        let body = bind_body(alice_id, alice.root(), &[&alice.founder], false);

        let expected = Transaction {
            domain,
            chain,
            timestamp: 1,
            nonce: 1,
            body: body.clone(),
            signers: vec![SignerRef {
                identity: alice_id,
                device: alice.founder.id(),
            }],
        }
        .id();

        let returned = world
            .submit(body, &[(alice_id, &alice.founder)])
            .expect("the first bind is accepted");
        assert_eq!(returned, expected, "the returned id is the real transaction id");
        assert_ne!(returned, TxId::ZERO);
        // The counter advanced, so the transaction really was number one.
        assert_eq!(world.clock, 1);
    }
}
