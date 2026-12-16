//! `uvo simulate` — the deterministic economic simulator (UVO-0018).
//!
//! Runs a frozen [`Config`] through the engine ([`uvo_sim::run`]) and prints the
//! step-by-step record, the final state commitment and the measured metrics.
//! The config's canonical hash names the experiment: the same hash yields the
//! same trace and the same final commitment on every machine (INV-05).

use clap::Args;
use uvo_sim::{run, ArrivalProcess, ClassSpec, Config, IssuanceRule, ScriptedBody, ScriptedStep};
use uvo_types::{AssetClassId, DomainId, EntityId};
use uvo_value::AssetClass;

/// Arguments of the `simulate` subcommand.
#[derive(Args)]
pub struct SimulateArgs {
    /// The frozen scenario to run: `genesis` or `motion`.
    #[arg(long, default_value = "genesis")]
    pub scenario: String,
    /// The PRNG seed (used by `motion`; `genesis` is fixed at 42).
    #[arg(long, default_value_t = 42)]
    pub seed: u64,
    /// Override the number of steps.
    #[arg(long)]
    pub steps: Option<u64>,
    /// Emit one JSON object instead of the human-readable report.
    #[arg(long)]
    pub json: bool,
}

fn domain() -> DomainId {
    DomainId::from_bytes([9u8; 32])
}

fn eid(n: u8) -> EntityId {
    EntityId::from_bytes([n; 32])
}

fn class_id(symbol: &str, issuer: Option<EntityId>) -> AssetClassId {
    AssetClass::derive_id(symbol, 0, issuer, domain())
}

/// The `simulation.md` §7 worked example: seed 42, two steps, `alice 700` /
/// `bob 300`, supply 1000.
fn genesis_config() -> Config {
    let e = eid(1);
    let alice = eid(2);
    let bob = eid(3);
    let test = class_id("TEST", Some(e));
    Config {
        seed: 42,
        domain: domain(),
        classes: vec![ClassSpec {
            symbol: "TEST".to_owned(),
            decimals: 0,
            issuer: Some(e),
        }],
        actors: vec![e, alice, bob],
        issuance: IssuanceRule::None,
        mandates: vec![],
        arrivals: ArrivalProcess::Scripted(vec![
            ScriptedStep {
                timestamp: 0,
                bodies: vec![ScriptedBody::Issue {
                    class: test,
                    to: alice,
                    amount: 1000,
                }],
            },
            ScriptedStep {
                timestamp: 1,
                bodies: vec![ScriptedBody::Transfer {
                    class: test,
                    from: alice,
                    to: bob,
                    amount: 300,
                }],
            },
        ]),
        steps: 2,
    }
}

/// A seeded-motion world: issuance every step, transfers drawn from the PRNG.
fn motion_config(seed: u64) -> Config {
    let e = eid(1);
    Config {
        seed,
        domain: domain(),
        classes: vec![ClassSpec {
            symbol: "TEST".to_owned(),
            decimals: 0,
            issuer: Some(e),
        }],
        actors: vec![e, eid(2), eid(3), eid(4), eid(5)],
        issuance: IssuanceRule::Fixed {
            every: 1,
            amount: 500,
        },
        mandates: vec![],
        arrivals: ArrivalProcess::Motion { lo: 10, hi: 100 },
        steps: 6,
    }
}

/// Build the requested scenario and run it, returning the report to print.
pub fn run_simulate(args: &SimulateArgs) -> Result<String, String> {
    let mut config = match args.scenario.as_str() {
        "genesis" => genesis_config(),
        "motion" | "random" => motion_config(args.seed),
        other => {
            return Err(format!(
                "unknown scenario `{other}` (use `genesis` or `motion`)"
            ))
        }
    };
    if let Some(steps) = args.steps {
        config.steps = steps;
    }
    let report = run(&config).map_err(|error| format!("{error:?}"))?;
    if args.json {
        Ok(render_json(&report))
    } else {
        Ok(render_text(&report))
    }
}

fn render_text(report: &uvo_sim::RunReport) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "config_hash = {}", report.config_hash.to_hex());
    let _ = writeln!(out, "steps = {}", report.trace.len());
    for record in &report.trace {
        let outcome = match (record.accepted, record.rejection) {
            (true, _) => "accepted".to_owned(),
            (false, Some(code)) => format!("rejected({code:?})"),
            (false, None) => "rejected".to_owned(),
        };
        let _ = writeln!(
            out,
            "  step {:>3}  tx {}  {}  commitment {}",
            record.step,
            &format!("{:?}", record.tx_id)[..16],
            outcome,
            &record.commitment.to_hex()[..16],
        );
    }
    let _ = writeln!(
        out,
        "final_commitment = {}",
        report.final_commitment.to_hex()
    );
    let metrics = &report.metrics;
    let _ = writeln!(out, "transfers = {}", metrics.transfers);
    let _ = writeln!(
        out,
        "velocity_proxy = {}/{}",
        metrics.velocity_proxy.num, metrics.velocity_proxy.den
    );
    for (class, supply) in &metrics.final_supply {
        let _ = writeln!(out, "supply[{class:?}] = {supply}");
    }
    for (key, count) in &metrics.rejection_profile {
        let _ = writeln!(out, "rejected[{:?}] = {count}", key.code());
    }
    out
}

fn render_json(report: &uvo_sim::RunReport) -> String {
    let trace: Vec<serde_json::Value> = report
        .trace
        .iter()
        .map(|record| {
            let supply: Vec<serde_json::Value> = record
                .supply_by_class
                .iter()
                .map(|(class, amount)| {
                    serde_json::json!({ "class": format!("{class:?}"), "supply": amount.to_string() })
                })
                .collect();
            serde_json::json!({
                "step": record.step,
                "tx_id": format!("{:?}", record.tx_id),
                "accepted": record.accepted,
                "rejection": record.rejection.map(|code| format!("{code:?}")),
                "commitment": record.commitment.to_hex(),
                "supply": supply,
            })
        })
        .collect();
    let rejected: Vec<serde_json::Value> = report
        .metrics
        .rejection_profile
        .iter()
        .map(|(key, count)| {
            serde_json::json!({ "code": format!("{:?}", key.code()), "count": count })
        })
        .collect();
    serde_json::json!({
        "config_hash": report.config_hash.to_hex(),
        "final_commitment": report.final_commitment.to_hex(),
        "transfers": report.metrics.transfers,
        "velocity_proxy": {
            "num": report.metrics.velocity_proxy.num,
            "den": report.metrics.velocity_proxy.den,
        },
        "rejection_profile": rejected,
        "trace": trace,
    })
    .to_string()
}
