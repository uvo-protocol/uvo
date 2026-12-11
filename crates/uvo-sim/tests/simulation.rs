//! The UVO-0018 §8 assertions: determinism, seed sensitivity, conservation,
//! adversary refusal, mutation, the pinned golden trace, and the no-float guard.
//!
//! Each test is falsifiable: it fails when the property it names is broken.

use std::path::Path;

use uvo_execution::RejectionCode;
use uvo_sim::{
    adversary_suite, check_conservation, run, ArrivalProcess, ClassSpec, Config, IssuanceRule,
    MandateSpec, ScriptedBody, ScriptedStep, SimError,
};
use uvo_types::{AssetClassId, DomainId, EntityId};
use uvo_value::AssetClass;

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

/// A world with a mandate so every adversary kind can be materialised.
fn adversary_config() -> Config {
    let e = eid(1);
    let alice = eid(2);
    let bob = eid(3);
    let carol = eid(4);
    let test = class_id("TEST", Some(e));
    Config {
        seed: 7,
        domain: domain(),
        classes: vec![ClassSpec {
            symbol: "TEST".to_owned(),
            decimals: 0,
            issuer: Some(e),
        }],
        actors: vec![e, alice, bob, carol],
        issuance: IssuanceRule::None,
        mandates: vec![MandateSpec {
            principal: alice,
            agent: carol,
            limit: 50,
            expires_at: None,
        }],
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
                    amount: 100,
                }],
            },
        ]),
        steps: 3,
    }
}

fn issuance_config(amount: u128) -> Config {
    Config {
        seed: 1,
        domain: domain(),
        classes: vec![ClassSpec {
            symbol: "TEST".to_owned(),
            decimals: 0,
            issuer: Some(eid(1)),
        }],
        actors: vec![eid(1), eid(2)],
        issuance: IssuanceRule::Fixed { every: 1, amount },
        mandates: vec![],
        arrivals: ArrivalProcess::Scripted(vec![]),
        steps: 3,
    }
}

#[test]
fn identical_runs_are_equal() {
    let config = genesis_config();
    let first = run(&config).expect("run");
    let second = run(&config).expect("run");
    assert_eq!(first.trace, second.trace);
    assert_eq!(first.final_commitment, second.final_commitment);
    // One commitment per record, identical record for record.
    let first_commitments: Vec<_> = first.trace.iter().map(|r| r.commitment).collect();
    let second_commitments: Vec<_> = second.trace.iter().map(|r| r.commitment).collect();
    assert_eq!(first_commitments, second_commitments);
}

#[test]
fn seed_sensitivity() {
    let lower = run(&motion_config(42)).expect("run");
    let upper = run(&motion_config(43)).expect("run");
    assert_ne!(lower.trace, upper.trace);
    assert_ne!(lower.final_commitment, upper.final_commitment);
}

#[test]
fn conservation_abort() {
    let class = class_id("TEST", Some(eid(1)));
    // Consistent: 1000 = 0 + 1000 - 0.
    assert_eq!(check_conservation(class, 0, 0, 1000, 0, 1000), Ok(()));
    // Inconsistent: 999 ≠ 1000; the checker is not tautological.
    assert_eq!(
        check_conservation(class, 5, 0, 1000, 0, 999),
        Err(SimError::ConservationViolation { class, step: 5 })
    );
    // An impossible subtraction is a violation, not a panic.
    assert_eq!(
        check_conservation(class, 6, 0, 0, 1, 0),
        Err(SimError::ConservationViolation { class, step: 6 })
    );
}

#[test]
fn adversaries_are_refused() {
    let report = run(&adversary_config()).expect("every adversary must be refused exactly");
    for attempt in adversary_suite() {
        assert!(
            report.metrics.rejected_by(attempt.expected) >= 1,
            "expected at least one {code:?}",
            code = attempt.expected
        );
    }
    // The four codes the suite names, verbatim.
    assert!(report.metrics.rejected_by(RejectionCode::Replay) >= 1);
    assert!(report.metrics.rejected_by(RejectionCode::DoubleSpend) >= 1);
    assert!(report.metrics.rejected_by(RejectionCode::MandateDenied) >= 1);
    assert!(report.metrics.rejected_by(RejectionCode::UntrustedDevice) >= 1);
}

#[test]
fn a_rule_change_moves_an_aggregate() {
    let small = run(&issuance_config(100)).expect("run");
    let large = run(&issuance_config(200)).expect("run");
    let class = class_id("TEST", Some(eid(1)));
    assert_eq!(small.metrics.final_supply.get(&class), Some(&300));
    assert_eq!(large.metrics.final_supply.get(&class), Some(&600));
    assert_ne!(
        small.metrics.final_supply.get(&class),
        large.metrics.final_supply.get(&class)
    );
}

#[test]
fn golden_genesis_trace() {
    let report = run(&genesis_config()).expect("run");
    let class = class_id("TEST", Some(eid(1)));
    // The §7 worked example: supply 1000, alice 700 + bob 300.
    assert_eq!(report.metrics.final_supply.get(&class), Some(&1000));
    let hex = report.final_commitment.to_hex();
    // Recorded once from a run (2026-12-11), then frozen: a regression pin,
    // not a self-comparison.
    assert_eq!(
        hex, "bd3d1e891704a3549e67ccc845112b7b707416c4e2c112ae2e385e2a1d8eb519",
        "golden final commitment changed"
    );
}

#[test]
fn no_float_in_source() {
    fn walk(dir: &Path) {
        for entry in std::fs::read_dir(dir).expect("read src dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                walk(&path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = std::fs::read_to_string(&path).expect("read file");
                assert!(
                    !text.contains("f64") && !text.contains("f32"),
                    "no float type may appear in {}",
                    path.display()
                );
            }
        }
    }
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    walk(&src);
}
