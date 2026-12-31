//! The UVO-0018 §8 assertions: determinism, seed sensitivity, conservation,
//! adversary refusal, mutation, the pinned golden trace, and the no-float guard.
//!
//! Each test is falsifiable: it fails when the property it names is broken.

use std::path::Path;

use uvo_execution::RejectionCode;
use uvo_sim::{
    adversary_suite, check_conservation, concentration, run, ArrivalProcess, ClassSpec, Config,
    IssuanceRule, MandateSpec, Metrics, Ratio, RejectionKey, ScriptedBody, ScriptedStep, SimError,
    SplitMix64, StepRecord,
};
use uvo_state::State;
use uvo_types::{AssetClassId, DomainId, EntityId, Hash32, ObjectId, Quantity, TxId};
use uvo_value::{AssetClass, ObjectState, ValueObject};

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

/// Issuance every second step, so a mutant that drops the `every` modulus (an
/// `&&`→`||`) issues on every step and the supply diverges.
fn every_two_config() -> Config {
    Config {
        seed: 3,
        domain: domain(),
        classes: vec![ClassSpec {
            symbol: "TEST".to_owned(),
            decimals: 0,
            issuer: Some(eid(1)),
        }],
        actors: vec![eid(1), eid(2), eid(3)],
        issuance: IssuanceRule::Fixed {
            every: 2,
            amount: 500,
        },
        mandates: vec![],
        arrivals: ArrivalProcess::Motion { lo: 10, hi: 100 },
        steps: 4,
    }
}

/// A motion world with NO actors: the seeded-arrival branch must be skipped
/// (a `count >= 0` mutant would enter it and draw `below(0)`).
fn empty_actors_motion_config() -> Config {
    Config {
        seed: 5,
        domain: domain(),
        classes: vec![ClassSpec {
            symbol: "TEST".to_owned(),
            decimals: 0,
            issuer: Some(eid(1)),
        }],
        actors: vec![],
        issuance: IssuanceRule::None,
        mandates: vec![],
        arrivals: ArrivalProcess::Motion { lo: 10, hi: 100 },
        steps: 1,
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

// ---------------------------------------------------------------------------
// The PRNG, the trace metrics and the concentration ratio, pinned exactly.
//
// These are the invariants an operator/shift change silently breaks: the seed
// vector of the single PRNG, the accumulator arithmetic of `Metrics::from_trace`
// (issued/burned/velocity over a known supply series) and the closed-form Gini
// ratio. Each assertion is an exact frozen value, obtained once from a real run
// (2026-12-11) and then fixed — a regression pin, not a self-comparison.
// ---------------------------------------------------------------------------

/// `SplitMix64` is the harness's only entropy source; if its output drifts,
/// every trace and every commitment drifts with it. Freeze the first six draws
/// of seed 42.
#[test]
fn splitmix64_matches_the_frozen_vector() {
    let mut rng = SplitMix64::new(42);
    let draws: Vec<u64> = (0..6).map(|_| rng.next_u64()).collect();
    assert_eq!(
        draws,
        vec![
            13_679_457_532_755_275_413,
            2_949_826_092_126_892_291,
            5_139_283_748_462_763_858,
            6_349_198_060_258_255_764,
            701_532_786_141_963_250,
            16_015_981_125_662_989_062,
        ],
        "SplitMix64(seed=42) sequence changed"
    );
    // The generator is a pure function of its seed: same seed ⇒ same sequence.
    let mut repeat = SplitMix64::new(42);
    let again: Vec<u64> = (0..6).map(|_| repeat.next_u64()).collect();
    assert_eq!(draws, again);
    // A different seed diverges on the very first draw.
    let mut other = SplitMix64::new(0);
    assert_ne!(other.next_u64(), draws[0]);
}

/// `below(n)` is exactly `next_u64() % n` over the same drawn sequence.
#[test]
fn splitmix64_below_is_a_reduced_draw() {
    let mut rng = SplitMix64::new(42);
    let mod6: Vec<u64> = (0..4).map(|_| rng.below(6)).collect();
    assert_eq!(mod6, vec![1, 1, 0, 0]);
    let mut rng = SplitMix64::new(42);
    let mod99: Vec<u64> = (0..4).map(|_| rng.below(99)).collect();
    assert_eq!(mod99, vec![64, 82, 90, 45]);
    // A modulus of 1 leaves nothing: every draw is 0.
    let mut rng = SplitMix64::new(7);
    for _ in 0..4 {
        assert_eq!(rng.below(1), 0);
    }
}

/// `below(0)` is refused, not silently accepted (a `>= 0` guard would allow it).
#[test]
#[should_panic]
fn splitmix64_below_zero_is_refused() {
    let mut rng = SplitMix64::new(1);
    let _ = rng.below(0);
}

/// `RejectionKey` must impose a real total order by discriminant — `partial_cmp`
/// returning `None`, or a flipped `cmp`, would sort the rejection `BTreeMap`
/// wrongly.
#[test]
fn rejection_key_is_totally_ordered() {
    use std::cmp::Ordering;
    let low = RejectionKey::new(RejectionCode::DomainMismatch);
    let high = RejectionKey::new(RejectionCode::DoubleSpend);
    // The wrapped code survives the round trip.
    assert_eq!(low.code(), RejectionCode::DomainMismatch);
    assert_eq!(high.code(), RejectionCode::DoubleSpend);
    // Ordering follows the discriminant, and it is a total order (Some, not None).
    assert!(low < high);
    assert!(high > low);
    assert_eq!(low.partial_cmp(&high), Some(Ordering::Less));
    assert_eq!(high.partial_cmp(&low), Some(Ordering::Greater));
    assert_eq!(low.partial_cmp(&low), Some(Ordering::Equal));
    assert!(low.partial_cmp(&high).is_some());
}

/// One trace record over the single class `TEST`, with a chosen supply.
fn trace_record(
    step: u64,
    accepted: bool,
    rejection: Option<RejectionCode>,
    supply: u128,
) -> StepRecord {
    StepRecord {
        step,
        tx_id: TxId::from_bytes([step as u8 + 1; 32]),
        accepted,
        rejection,
        commitment: Hash32::from_bytes([0u8; 32]),
        supply_by_class: vec![(class_id("TEST", Some(eid(1))), supply)],
    }
}

/// `Metrics::from_trace` over a known supply series: the issues, burns,
/// transfer count, velocity ratio and per-code counts are all exact.
#[test]
fn from_trace_pins_the_exact_metrics() {
    let class = class_id("TEST", Some(eid(1)));
    let trace = vec![
        trace_record(0, true, None, 100),
        trace_record(1, true, None, 130),
        trace_record(2, true, None, 130),
        trace_record(3, false, Some(RejectionCode::DoubleSpend), 110),
        trace_record(4, false, Some(RejectionCode::DoubleSpend), 90),
        trace_record(5, true, None, 90),
        trace_record(6, true, None, 90),
    ];
    let metrics = Metrics::from_trace(&trace);
    // Issued = (100 - 0) + (130 - 100) = 130; burned = (130 - 110) + (110 - 90) = 40.
    assert_eq!(metrics.issued.get(&class), Some(&130));
    assert_eq!(metrics.burned.get(&class), Some(&40));
    assert_eq!(metrics.final_supply.get(&class), Some(&90));
    // Transfers = the accepted candidates that moved no supply: steps 2, 5, 6.
    assert_eq!(metrics.transfers, 3);
    // velocity = transfers / mean(supply) = 3 / ((100+130+130+110+90+90+90) / 7)
    //          = 3 / 105.
    let total: u128 = 100 + 130 + 130 + 110 + 90 + 90 + 90;
    assert_eq!(total / 7, 105);
    assert_eq!(metrics.velocity_proxy, Ratio::new(3, 105));
    // Per-code counts are exact, and an absent code is 0 (never the default 1).
    assert_eq!(metrics.rejected_by(RejectionCode::DoubleSpend), 2);
    assert_eq!(metrics.rejected_by(RejectionCode::Replay), 0);
    assert_eq!(metrics.rejection_profile.len(), 1);
}

/// An empty trace has a neutral velocity, never a division by zero.
#[test]
fn from_trace_of_an_empty_trace_is_neutral() {
    let metrics = Metrics::from_trace(&[]);
    assert_eq!(metrics.transfers, 0);
    assert_eq!(metrics.velocity_proxy, Ratio::new(0, 1));
    assert!(metrics.issued.is_empty());
    assert!(metrics.burned.is_empty());
    assert_eq!(metrics.rejected_by(RejectionCode::Replay), 0);
}

/// A transfer at zero mean supply: the guard keeps the denominator at 1 (`>=`
/// would build `Ratio(1, 0)`).
#[test]
fn zero_mean_supply_yields_the_neutral_velocity() {
    let trace = vec![trace_record(0, true, None, 0)];
    let metrics = Metrics::from_trace(&trace);
    assert_eq!(metrics.transfers, 1);
    assert_eq!(metrics.velocity_proxy, Ratio::new(0, 1));
}

/// A state with one unspent object per `(owner, amount)` pair, in the class
/// `TEST`.
fn state_with_balances(entries: &[(u8, u128)]) -> State {
    let mut state = State::new(domain());
    let class = AssetClass::new("TEST", 0, Some(eid(1)), domain());
    let asset = class.id;
    state.register_asset(class);
    for (index, (owner, amount)) in entries.iter().enumerate() {
        let id = ObjectId::from_bytes([index as u8 + 1; 32]);
        state.objects.insert(
            id,
            ValueObject {
                id,
                asset,
                amount: Quantity::new(*amount),
                owner: eid(*owner),
                domain: domain(),
                lock: None,
                state: ObjectState::Unspent,
                created_by: TxId::from_bytes([0u8; 32]),
                index: 0,
            },
        );
    }
    state
}

/// The closed-form Gini ratio, pinned exactly for a concentrated and a spread
/// distribution, plus the two degenerate guards.
#[test]
fn concentration_matches_the_frozen_ratio() {
    let class = class_id("TEST", Some(eid(1)));
    let actors = [eid(2), eid(3), eid(4)];

    // Concentrated: balances 100, 50, 0.
    //   ΣΣ|x_i − x_j| = 400, denominator 2·3·150 = 900.
    let skewed = state_with_balances(&[(2, 100), (3, 50)]);
    assert_eq!(concentration(&skewed, class, &actors), Ratio::new(400, 900));

    // Spread evenly: 50, 50, 50 — every pair differs by 0.
    let flat = state_with_balances(&[(2, 50), (3, 50), (4, 50)]);
    assert_eq!(concentration(&flat, class, &actors), Ratio::new(0, 900));

    // No actor holds anything: the guard returns the neutral ratio, not 0/0.
    let empty_holders = state_with_balances(&[]);
    assert_eq!(
        concentration(&empty_holders, class, &actors),
        Ratio::new(0, 1)
    );
}

/// An empty actor set is the neutral ratio.
#[test]
fn concentration_of_no_actors_is_neutral() {
    let class = class_id("TEST", Some(eid(1)));
    let state = state_with_balances(&[(2, 100)]);
    assert_eq!(concentration(&state, class, &[]), Ratio::new(0, 1));
}

// ---------------------------------------------------------------------------
// Canonical encoding round trips for the config algebra.
//
// `IssuanceRule`, `ScriptedBody` and `ArrivalProcess` are tag-dispatched in
// `Decode`; a round trip of EVERY kind makes a deleted `match arm` fail or
// return the wrong variant, because the decoded value no longer equals the
// original.
// ---------------------------------------------------------------------------

fn roundtrip<T>(value: &T) -> T
where
    T: uvo_format::Encode + uvo_format::Decode,
{
    let bytes = uvo_format::to_canonical(value);
    uvo_format::from_canonical(&bytes).expect("canonical round trip")
}

#[test]
fn issuance_rule_roundtrips_both_kinds() {
    assert_eq!(roundtrip(&IssuanceRule::None), IssuanceRule::None);
    let fixed = IssuanceRule::Fixed {
        every: 7,
        amount: 123_456_789_012_345_678_901,
    };
    assert_eq!(roundtrip(&fixed), fixed);
    assert_ne!(IssuanceRule::None, fixed);
}

#[test]
fn scripted_body_roundtrips_both_kinds() {
    let class = class_id("TEST", Some(eid(1)));
    let issue = ScriptedBody::Issue {
        class,
        to: eid(2),
        amount: 1000,
    };
    let transfer = ScriptedBody::Transfer {
        class,
        from: eid(2),
        to: eid(3),
        amount: 250,
    };
    assert_eq!(roundtrip(&issue), issue);
    assert_eq!(roundtrip(&transfer), transfer);
    assert_ne!(issue, transfer);
}

#[test]
fn arrival_process_roundtrips_both_kinds() {
    let class = class_id("TEST", Some(eid(1)));
    let motion = ArrivalProcess::Motion { lo: 10, hi: 100 };
    let scripted = ArrivalProcess::Scripted(vec![ScriptedStep {
        timestamp: 3,
        bodies: vec![
            ScriptedBody::Issue {
                class,
                to: eid(2),
                amount: 5,
            },
            ScriptedBody::Transfer {
                class,
                from: eid(2),
                to: eid(3),
                amount: 7,
            },
        ],
    }]);
    assert_eq!(roundtrip(&motion), motion);
    assert_eq!(roundtrip(&scripted), scripted);
    assert_ne!(motion, scripted);
}

// ---------------------------------------------------------------------------
// The `run` driver, pinned record for record.
//
// Every comparison and arithmetic operator in `run` (issuance frequency, the
// seeded-arrival span and amount, the issuance recipient, the mandate/tx nonce)
// changes one of these frozen values, so each is a regression pin rather than a
// self-comparison. The values were recorded once from a real run (2026-12-11)
// and then fixed.
// ---------------------------------------------------------------------------

/// The per-record outcome vector `(step, accepted, rejection discriminant)`.
fn outcomes(report: &uvo_sim::RunReport) -> Vec<(u64, bool, Option<u8>)> {
    report
        .trace
        .iter()
        .map(|r| (r.step, r.accepted, r.rejection.map(|c| c as u8)))
        .collect()
}

/// The per-record transaction ids, in hex.
fn trace_tx_ids(report: &uvo_sim::RunReport) -> Vec<String> {
    report.trace.iter().map(|r| r.tx_id.to_hex()).collect()
}

#[test]
fn genesis_trace_is_pinned_record_for_record() {
    let report = run(&genesis_config()).expect("run");
    let class = class_id("TEST", Some(eid(1)));

    assert_eq!(report.trace.len(), 7);
    assert_eq!(
        outcomes(&report),
        vec![
            (0, true, None),
            (0, false, Some(5)),
            (0, false, Some(3)),
            (1, true, None),
            (1, false, Some(5)),
            (1, false, Some(7)),
            (1, false, Some(3)),
        ]
    );
    assert_eq!(
        trace_tx_ids(&report),
        vec![
            "c98e35b6665a296427e5a8ea726f2a97a36373c91f9ae04242c25f17ee303524",
            "c98e35b6665a296427e5a8ea726f2a97a36373c91f9ae04242c25f17ee303524",
            "6c5f7552a8d2e44bb8827908c1a4a3c1b55158e57b98fc489379ed88fba9f3e1",
            "57d2c1dacca8d01e1b48ff4649f74316ffefe3b11791d715301de14346fd8b45",
            "57d2c1dacca8d01e1b48ff4649f74316ffefe3b11791d715301de14346fd8b45",
            "2a933f6343b724a4c7d196b2a6d2afc5268cd6f5f395f5fa9295659f7178346b",
            "da36bb5986607a4e4cfbee182f2d7f21233c301b1a56ddb5ba61fc1884664015",
        ]
    );
    assert_eq!(
        report.final_commitment.to_hex(),
        "bd3d1e891704a3549e67ccc845112b7b707416c4e2c112ae2e385e2a1d8eb519"
    );
    assert_eq!(report.metrics.final_supply.get(&class), Some(&1000));
    assert_eq!(report.metrics.issued.get(&class), Some(&1000));
    assert_eq!(report.metrics.burned.get(&class), None);
    assert_eq!(report.metrics.transfers, 1);
    assert_eq!(report.metrics.velocity_proxy, Ratio::new(1, 1000));
    assert_eq!(
        report.metrics.concentration.get(&class),
        Some(&Ratio::new(2800, 6000))
    );
}

#[test]
fn motion_trace_is_pinned_record_for_record() {
    let report = run(&motion_config(42)).expect("run");
    let class = class_id("TEST", Some(eid(1)));

    assert_eq!(report.trace.len(), 18);
    let mut expected_outcomes = Vec::new();
    for step in 0..6 {
        expected_outcomes.push((step, true, None));
        expected_outcomes.push((step, false, Some(5)));
        expected_outcomes.push((step, false, Some(3)));
    }
    assert_eq!(outcomes(&report), expected_outcomes);
    assert_eq!(
        trace_tx_ids(&report),
        vec![
            "7b74c98096ded2905dd926999900f20fb343f3be2b418f29ca90fb29eb716a66",
            "7b74c98096ded2905dd926999900f20fb343f3be2b418f29ca90fb29eb716a66",
            "6c5f7552a8d2e44bb8827908c1a4a3c1b55158e57b98fc489379ed88fba9f3e1",
            "819f1f78634eae60bf3476ae19b2196d694e4d60ab6667686fe1da5cfeb3cbf0",
            "819f1f78634eae60bf3476ae19b2196d694e4d60ab6667686fe1da5cfeb3cbf0",
            "d0d41fdf0407f80e3cd3a2b26dc761db6ace88926776fc4a544b01aba39d2372",
            "ca0632ec7c14e95c26b4dbb8e12e5d20454c909ae04d8d7e3260920334e2d72d",
            "ca0632ec7c14e95c26b4dbb8e12e5d20454c909ae04d8d7e3260920334e2d72d",
            "56954ca5c81160cdd2cb7c1c1ed8107e4e0a6c224827e8b82595ebdd96933d05",
            "055d1181de9787538d18841d754f9ff2b7115861ad126839b33ff418b3d7232e",
            "055d1181de9787538d18841d754f9ff2b7115861ad126839b33ff418b3d7232e",
            "06434d97831cb8052bd359143e7a94f44db23fc186253ddc18d2d3ff2351499a",
            "81b7679468e6791502cfb84490ea37227227f8ae7a6d34a367fe56db77d43bf7",
            "81b7679468e6791502cfb84490ea37227227f8ae7a6d34a367fe56db77d43bf7",
            "aa7069ea3b3db21ca4acf7d2510b8399ec0b59ef824cc052769f5b87d486bae0",
            "0eb2285f1dc781708196a0256afedefad075b0e1e28e782b03091d9c3371cdcb",
            "0eb2285f1dc781708196a0256afedefad075b0e1e28e782b03091d9c3371cdcb",
            "3e999599a19dfe4578241a5d67c0050ae6e048a79989eb5989a2c19d641db408",
        ]
    );
    assert_eq!(
        report.final_commitment.to_hex(),
        "505b38a2a444536c806765820b211738b74146dd6e10490275960a2119fc2459"
    );
    assert_eq!(report.metrics.final_supply.get(&class), Some(&3000));
    assert_eq!(report.metrics.issued.get(&class), Some(&3000));
    assert_eq!(report.metrics.burned.get(&class), None);
    assert_eq!(report.metrics.transfers, 0);
    assert_eq!(report.metrics.velocity_proxy, Ratio::new(0, 1750));
    assert_eq!(
        report.metrics.concentration.get(&class),
        Some(&Ratio::new(24000, 30000))
    );
}

#[test]
fn adversary_trace_is_pinned_record_for_record() {
    let report = run(&adversary_config()).expect("every adversary must be refused exactly");
    let class = class_id("TEST", Some(eid(1)));

    assert_eq!(report.trace.len(), 13);
    assert_eq!(
        outcomes(&report),
        vec![
            (0, true, None),
            (0, false, Some(5)),
            (0, false, Some(16)),
            (0, false, Some(3)),
            (1, true, None),
            (1, false, Some(5)),
            (1, false, Some(7)),
            (1, false, Some(16)),
            (1, false, Some(3)),
            (2, false, Some(5)),
            (2, false, Some(7)),
            (2, false, Some(16)),
            (2, false, Some(3)),
        ]
    );
    assert_eq!(
        trace_tx_ids(&report),
        vec![
            "c98e35b6665a296427e5a8ea726f2a97a36373c91f9ae04242c25f17ee303524",
            "c98e35b6665a296427e5a8ea726f2a97a36373c91f9ae04242c25f17ee303524",
            "5343d053420deafb724826c3ab819678d91a2b5396bf5ffdc47b0d42611b0e93",
            "a6a0c4ee3fe3fcc804001813f28d6c26ddac8e1b01cd14251ea2a97ef148666a",
            "7bce0f16685741154f2feeddc196cc261e68741f87475f8ddedf0ff780860144",
            "7bce0f16685741154f2feeddc196cc261e68741f87475f8ddedf0ff780860144",
            "bcfb88ec2b7f5da2385bd01f8371a814232a1888a0c781c3233aedf4c4995f9b",
            "eac6bc94bab26fde5a4c73013fe8d7bb768dfec244b3102fa4e67f99b4ae5a34",
            "7e50fc79b9d4d7441e300150efc7c7f94be27c81fb35e3e1e797b79332c15352",
            "7bce0f16685741154f2feeddc196cc261e68741f87475f8ddedf0ff780860144",
            "1ec1a7d171ac07db179b41607a14f3baa3c8793e50bdc7f55e1b90cb3d532826",
            "3bb313b00e2bd42f42d3c32956d7dcc6292aed46068cff90f69ed034ed3c600e",
            "c833163c44ede88a68746cc856dcaecfb42d753b48bcf2711cff37518ea317cd",
        ]
    );
    assert_eq!(
        report.final_commitment.to_hex(),
        "ec9d4810028ceca8b30bd7e8679ee466ab8e845a31b89b2392359daeec036263"
    );
    assert_eq!(report.metrics.final_supply.get(&class), Some(&1000));
    assert_eq!(report.metrics.issued.get(&class), Some(&1000));
    assert_eq!(report.metrics.transfers, 1);
    assert_eq!(report.metrics.velocity_proxy, Ratio::new(1, 1000));
    assert_eq!(
        report.metrics.concentration.get(&class),
        Some(&Ratio::new(5600, 8000))
    );
}

#[test]
fn issuance_frequency_is_pinned() {
    // `every: 2`, so exactly the steps 0 and 2 issue: dropping the `every`
    // modulus (an `&&`→`||`) issues on every step and doubles the supply.
    let report = run(&every_two_config()).expect("run");
    let class = class_id("TEST", Some(eid(1)));
    assert_eq!(
        report
            .trace
            .iter()
            .filter(|r| r.accepted)
            .map(|r| r.step)
            .collect::<Vec<_>>(),
        vec![0, 2]
    );
    assert_eq!(report.metrics.final_supply.get(&class), Some(&1000));
    assert_eq!(
        report.final_commitment.to_hex(),
        "c04f7cc8ba6e7c1f5bb2c4b972416ce14daace0ae563b3f19120878a4db25007"
    );
}

#[test]
fn motion_with_no_actors_produces_an_empty_trace() {
    // The seeded-arrival branch must be skipped when there is no actor (a
    // `count >= 0` guard enters it and draws `below(0)`).
    let report = run(&empty_actors_motion_config()).expect("run");
    assert!(report.trace.is_empty());
    assert_eq!(
        report.final_commitment.to_hex(),
        "f904c41c61ce284a1947f21d8b15f60c6564326c5a17cf380163088023bcb92b"
    );
}

#[test]
fn a_long_motion_run_pins_the_arrival_amount_arithmetic() {
    // A motion run long enough that transfers are actually ACCEPTED: only then
    // does the arrival arithmetic (`span`, the amount modulo) change an observable
    // value. Freezing the transfer count and the final commitment makes any
    // comparison/arithmetic edit in that branch fail here.
    let mut config = motion_config(1);
    config.steps = 40;
    let report = run(&config).expect("run");
    assert_eq!(
        report.metrics.transfers, 13,
        "the arrival arithmetic changed"
    );
    assert_eq!(
        report.final_commitment.to_hex(),
        "033b8908bce11e6a70bf22bb02690167c14d6349de6037fc4f6970d9fcc17785"
    );
}
