//! End-to-end tests of the CLI process contract.
//!
//! The unit tests inside `src/` check the command bodies. These check what the
//! process *actually does*: the text on stdout and the exit status. That
//! distinction matters for mutation testing, because `fn main` decides the exit
//! code and `std::process::ExitCode` exposes no value, so no in-process test can
//! observe it. Spawning the real binary -- which cargo-mutants rebuilds for each
//! mutant -- can.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uvo"))
        .args(args)
        .output()
        .expect("the CLI runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// A scratch directory under `target/`, which the repository already ignores.
///
/// Each test names its own subdirectory: these tests run in parallel, and several
/// of them delete their scratch directory, so a single shared one lets one test
/// remove another's files mid-run.
fn scratch_dir(label: &str) -> PathBuf {
    let dir = repo_root().join("target/cli-tests").join(label);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// `uvo genesis` prints the conservation proof and exits zero.
#[test]
fn genesis_exits_zero_with_the_conservation_proof() {
    let output = run(&["genesis"]);
    assert!(
        output.status.success(),
        "genesis exited {:?}",
        output.status.code()
    );
    let text = stdout(&output);
    assert!(text.contains("660 + 300 + 40 = 1000"), "{text}");
    assert!(text.contains("GENESIS OK"), "{text}");
}

/// A file of real vectors exits zero; a file whose expectation is wrong exits
/// non-zero. The status carries the verdict, so the exit code is not constant.
#[test]
fn conformance_run_status_follows_the_verdict() {
    let good = repo_root().join("conformance/vectors/encoding.json");
    let output = run(&["conformance", "run", "--file", &good.to_string_lossy()]);
    assert!(
        output.status.success(),
        "passing vectors exited {:?}",
        output.status.code()
    );
    assert!(
        stdout(&output).contains("\"passed\":true"),
        "{}",
        stdout(&output)
    );

    let scratch = scratch_dir("run");
    let failing = scratch.join("failing.json");
    std::fs::write(
        &failing,
        r#"{"kind":"encoding","cases":[{"id":"wrong","value":{"t":"uint","v":1},"canonical_hex":"ff"}]}"#,
    )
    .expect("write the failing vector");
    let output = run(&["conformance", "run", "--file", &failing.to_string_lossy()]);
    assert!(!output.status.success(), "a failing vector exited zero");
    assert!(
        stdout(&output).contains("\"passed\":false"),
        "{}",
        stdout(&output)
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Unknown kinds, unreadable paths and a missing directory each exit non-zero,
/// and a real directory of vectors verifies.
#[test]
fn conformance_refusals_exit_non_zero() {
    let scratch = scratch_dir("refusals");

    let unknown = scratch.join("unknown.json");
    std::fs::write(&unknown, r#"{"kind":"nope"}"#).expect("write");
    let output = run(&["conformance", "run", "--file", &unknown.to_string_lossy()]);
    assert!(!output.status.success(), "an unknown kind exited zero");
    assert!(
        stderr(&output).contains("unknown vector kind"),
        "{}",
        stderr(&output)
    );

    let output = run(&["conformance", "run", "--file", "does-not-exist.json"]);
    assert!(!output.status.success(), "a missing file exited zero");

    let missing_dir = scratch.join("no-such-dir");
    let output = run(&[
        "conformance",
        "verify",
        "--dir",
        &missing_dir.to_string_lossy(),
    ]);
    assert!(!output.status.success(), "a missing directory exited zero");

    let vectors = repo_root().join("conformance/vectors");
    let output = run(&["conformance", "verify", "--dir", &vectors.to_string_lossy()]);
    assert!(
        output.status.success(),
        "verifying real vectors exited {:?}",
        output.status.code()
    );
    assert!(
        stdout(&output).contains("\"passed\":true"),
        "{}",
        stdout(&output)
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// The bare `conformance run` documented in `AGENTS.md` runs the frozen corpus
/// from the repository root, and `--file` accepts a directory as well as a file.
#[test]
fn conformance_run_defaults_to_the_frozen_corpus() {
    let root = repo_root();
    let bare = Command::new(env!("CARGO_BIN_EXE_uvo"))
        .args(["conformance", "run"])
        .current_dir(&root)
        .output()
        .expect("the CLI runs");
    assert!(
        bare.status.success(),
        "a bare run exited {:?}: {}",
        bare.status.code(),
        stderr(&bare)
    );
    assert!(
        stdout(&bare).contains("\"passed\":true"),
        "{}",
        stdout(&bare)
    );
    // The walk is reported on stderr -- stdout stays pure JSON for the harness --
    // so a run that walked nothing, or walked the wrong files, is visible.
    assert!(
        stderr(&bare).contains("conformance: walked"),
        "the walk was not reported: {}",
        stderr(&bare)
    );
    assert!(
        stderr(&bare).contains("encoding.json"),
        "the walked files were not listed: {}",
        stderr(&bare)
    );

    let by_dir = Command::new(env!("CARGO_BIN_EXE_uvo"))
        .args(["conformance", "run", "--file", "conformance/vectors"])
        .current_dir(&root)
        .output()
        .expect("the CLI runs");
    assert!(
        by_dir.status.success(),
        "a directory run exited {:?}: {}",
        by_dir.status.code(),
        stderr(&by_dir)
    );
    assert!(
        stdout(&by_dir).contains("\"passed\":true"),
        "{}",
        stdout(&by_dir)
    );
}

/// `uvo state commitment` prints the commitment of a real snapshot and refuses
/// a file that is not one.
#[test]
fn state_commitment_prints_the_commitment_and_refuses_junk() {
    let scratch = scratch_dir("state");

    let state = uvo_state::State::new(uvo_types::DomainId::from_hash(uvo_crypto::sha256(
        b"UVO/cli-test/domain",
    )));
    let snapshot = scratch.join("state.cbor");
    std::fs::write(&snapshot, state.to_bytes()).expect("write the snapshot");
    let output = run(&["state", "commitment", "--file", &snapshot.to_string_lossy()]);
    assert!(
        output.status.success(),
        "a real snapshot exited {:?}: {}",
        output.status.code(),
        stderr(&output)
    );
    assert_eq!(stdout(&output).trim(), state.commitment().to_hex());

    let junk = scratch.join("junk.bin");
    std::fs::write(&junk, [0x00u8, 0x01, 0x02]).expect("write junk");
    let output = run(&["state", "commitment", "--file", &junk.to_string_lossy()]);
    assert!(!output.status.success(), "junk state exited zero");
    assert!(
        stderr(&output).contains("cannot read state"),
        "{}",
        stderr(&output)
    );

    let output = run(&["state", "commitment", "--file", "missing-state.cbor"]);
    assert!(!output.status.success(), "a missing state file exited zero");
    let _ = std::fs::remove_dir_all(&scratch);
}

/// `uvo simulate` runs the deterministic simulator and prints the frozen
/// commitment; an unknown scenario is refused, and a seeded run is reproducible.
#[test]
fn simulate_runs_the_frozen_scenario_and_refuses_an_unknown_one() {
    let output = run(&["simulate", "--scenario", "genesis"]);
    assert!(
        output.status.success(),
        "genesis simulation exited {:?}: {}",
        output.status.code(),
        stderr(&output)
    );
    let text = stdout(&output);
    assert!(
        text.contains(
            "final_commitment = bd3d1e891704a3549e67ccc845112b7b707416c4e2c112ae2e385e2a1d8eb519"
        ),
        "{text}"
    );

    let json = run(&["simulate", "--scenario", "genesis", "--json"]);
    assert!(
        json.status.success(),
        "json simulation exited {:?}",
        json.status.code()
    );
    let body = stdout(&json);
    assert!(body.contains("\"final_commitment\""), "{body}");
    assert!(body.contains("\"config_hash\""), "{body}");

    let motion = run(&["simulate", "--scenario", "motion", "--seed", "1"]);
    assert!(
        motion.status.success(),
        "motion simulation exited {:?}",
        motion.status.code()
    );
    let again = run(&["simulate", "--scenario", "motion", "--seed", "1"]);
    assert_eq!(
        stdout(&motion),
        stdout(&again),
        "the simulator is not deterministic"
    );

    let unknown = run(&["simulate", "--scenario", "nope"]);
    assert!(!unknown.status.success(), "an unknown scenario exited zero");
    assert!(
        stderr(&unknown).contains("unknown scenario"),
        "{}",
        stderr(&unknown)
    );
}

/// `uvo net --simulate` prints the agreed commitment, frozen byte for byte.
///
/// These two tests live in the CLI package on purpose: cargo-mutants runs the
/// tests of the package a mutant belongs to, so a test in `uvo-net` cannot pin
/// `fn main`'s branch selection. A surviving `delete ! in main` was exactly that
/// mistake (2026-12-11) — the mutated binary took the wrong branch and nothing in
/// this package noticed.
#[test]
fn net_simulate_prints_the_frozen_commitment() {
    let simulated = run(&[
        "net",
        "--simulate",
        "--nodes",
        "4",
        "--seed",
        "7",
        "--unsafe-admin",
    ]);
    assert!(simulated.status.success(), "{:?}", simulated.status.code());
    assert_eq!(
        stdout(&simulated),
        concat!(
            "net-prototype: nodes=4 seed=7\n",
            "committed = 88cd635a395a448719eb3740eda77cffdd40d33a6024545c3d7e2addfe155310\n",
            "trace_digest = 52b6e8ba6cd7b986ad195a14faa90ddb5ecf66fcd0bf64580a1178d2327a028c\n",
        )
    );
}

/// A bare `uvo net` refuses instead of pretending to be a network.
#[test]
fn a_bare_net_is_refused_without_simulate() {
    let bare = run(&["net", "--nodes", "4", "--unsafe-admin"]);
    assert!(!bare.status.success(), "a bare `uvo net` exited zero");
    assert!(
        stderr(&bare).contains("pass --simulate or --tcp"),
        "{}",
        stderr(&bare)
    );
}

/// `uvo net --tcp` runs the wire driver over real loopback sockets and prints
/// the agreed state, frozen byte for byte. This is the same plan the
/// `uvo-net` wire test runs; the digest is the one frozen there.
///
/// The deadline is generous on purpose: it is a **liveness bound** only
/// (NR-19) and cannot change what is agreed, so a saturated machine (the
/// mutation gate runs this suite under sixteen parallel cargo jobs) must not be
/// able to turn it into a different verdict. A small deadline here only buys a
/// flake: the assertion is the frozen state, tip, commit count and digest.
/// It costs no wall time either - a clean run does not wait it out
/// (`a_clean_run_does_not_wait_out_its_deadline` in `crates/uvo-net/tests/wire.rs`).
#[test]
fn net_tcp_runs_the_wire_driver_and_prints_the_frozen_state() {
    let wire = run(&[
        "net",
        "--tcp",
        "--nodes",
        "4",
        "--seed",
        "7",
        "--transfers",
        "2",
        "--deadline-ms",
        "10000",
        "--unsafe-admin",
    ]);
    assert!(wire.status.success(), "{:?}", wire.status.code());
    assert_eq!(
        stdout(&wire),
        concat!(
            "net-wire: nodes=4 seed=7 transfers=2\n",
            "state = 1e87443c23ecd6b7e23465ec54af458b39ca47b0534bbb6e3fcd578c076b7643\n",
            "tip = 9ebe82874114542b6c304380f54d77f5ff7896ebc49dcabb9e0b856ecd60dd55\n",
            "committed = 2\n",
            "report_digest = ef7706e13a932db740df241d6e186b8af999c69c4204493d9e841c0ff4d21ac7\n",
        ),
        "{}",
        stderr(&wire)
    );
}

/// Both modes at once is ambiguous and refused rather than silently preferred.
#[test]
fn net_refuses_both_modes_at_once() {
    let both = run(&["net", "--simulate", "--tcp", "--unsafe-admin"]);
    assert!(!both.status.success(), "`net --simulate --tcp` exited zero");
    assert!(
        stderr(&both).contains("exactly one of --simulate or --tcp"),
        "{}",
        stderr(&both)
    );
}

/// Safe mode is the default: the commands that write on-disk state or run the
/// network prototype refuse without `--unsafe-admin`, naming the flag, and
/// they leave no file behind; read-only commands are unaffected.
#[test]
fn safe_mode_refuses_gated_commands_and_names_the_flag() {
    let net = run(&["net", "--simulate"]);
    assert!(!net.status.success(), "a gated `net` exited zero");
    assert!(stderr(&net).contains("safe mode"), "{}", stderr(&net));
    assert!(stderr(&net).contains("--unsafe-admin"), "{}", stderr(&net));

    let scratch = scratch_dir("gate");
    let path = scratch.join("gated.audit");
    let _ = std::fs::remove_file(&path);
    let genesis = run(&["genesis", "--audit-log", &path.to_string_lossy()]);
    assert!(!genesis.status.success(), "a gated audit log exited zero");
    assert!(
        stderr(&genesis).contains("safe mode"),
        "{}",
        stderr(&genesis)
    );
    assert!(
        stderr(&genesis).contains("--unsafe-admin"),
        "{}",
        stderr(&genesis)
    );
    assert!(!path.exists(), "a gated run must not create the log");

    let plain = run(&["genesis"]);
    assert!(
        plain.status.success(),
        "the read-only genesis exited {:?}",
        plain.status.code()
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// `uvo genesis --audit-log` records every applied transaction — the two
/// refused ones leave no entry — and `uvo audit verify` accepts the log.
#[test]
fn genesis_writes_an_audit_log_that_verifies_through_the_cli() {
    let scratch = scratch_dir("audit-e2e");
    let path = scratch.join("genesis.audit");
    let _ = std::fs::remove_file(&path);
    let output = run(&[
        "genesis",
        "--audit-log",
        &path.to_string_lossy(),
        "--unsafe-admin",
    ]);
    assert!(
        output.status.success(),
        "genesis exited {:?}: {}",
        output.status.code(),
        stderr(&output)
    );
    assert!(
        stdout(&output).contains("audit log: 11 entries"),
        "{}",
        stdout(&output)
    );

    let verified = run(&["audit", "verify", &path.to_string_lossy()]);
    assert!(
        verified.status.success(),
        "verify exited {:?}: {}",
        verified.status.code(),
        stderr(&verified)
    );
    let text = stdout(&verified);
    assert!(text.contains("audit verify: ok"), "{text}");
    assert!(text.contains("entries = 11"), "{text}");
    let _ = std::fs::remove_dir_all(&scratch);
}

/// A tampered log is refused by `uvo audit verify` — non-zero, naming the
/// first broken entry and the reason — and an unreadable path is an error.
#[test]
fn audit_verify_reports_the_first_break_and_exits_non_zero() {
    let scratch = scratch_dir("audit-tamper");
    let path = scratch.join("tampered.audit");
    let _ = std::fs::remove_file(&path);
    let output = run(&[
        "genesis",
        "--audit-log",
        &path.to_string_lossy(),
        "--unsafe-admin",
    ]);
    assert!(
        output.status.success(),
        "genesis exited {:?}",
        output.status.code()
    );

    // Flip one byte of the first frame's stored hash (the entry's last field),
    // which the chain must report as a hash mismatch at entry 0.
    let mut bytes = std::fs::read(&path).expect("read the log");
    let first_len = u32::from_be_bytes(bytes[..4].try_into().expect("4 bytes")) as usize;
    bytes[4 + first_len - 1] ^= 0x01;
    std::fs::write(&path, &bytes).expect("write the tamper");

    let verdict = run(&["audit", "verify", &path.to_string_lossy()]);
    assert!(!verdict.status.success(), "a tampered log verified");
    let text = stdout(&verdict);
    assert!(text.contains("audit verify: broken"), "{text}");
    assert!(text.contains("entry = 0"), "{text}");
    assert!(text.contains("hash mismatch"), "{text}");

    let missing = run(&["audit", "verify", "no-such-audit-log"]);
    assert!(!missing.status.success(), "a missing file exited zero");
    assert!(stderr(&missing).contains("read"), "{}", stderr(&missing));
    let _ = std::fs::remove_dir_all(&scratch);
}
