//! End-to-end tests of the `uvo escrow` process contract.
//!
//! The unit tests inside `src/escrow.rs` pin the command bodies; these pin what
//! the process *actually does*: the bytes on stdout and the exit status. They
//! live in the CLI package on purpose: cargo-mutants runs the tests of the
//! package a mutant belongs to, so a test in `uvo-escrow` cannot pin `main.rs`'s
//! branch selection — this file is what kills a mutant in the
//! `Command::Escrow` arm.

use std::process::{Command, Output};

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

/// The frozen report of the default (`release`) scenario, produced by a real
/// run and pinned byte for byte.
const FROZEN_RELEASE_REPORT: &str = concat!(
    "escrow-prototype: resolve=release\n",
    "escrow_id = 79eb08da9f9e305d74f1b3b84c35347736444bdbbc0d9a66ee94e9eab66fe39b\n",
    "identity = 11de2acff0f67ec9b2bc402e0decedefaf7dd722614debe873199ece35329549\n",
    "lock = 196a591e69a8c33f7ec0ff457b7f91df11c05f10797c47e85b042f5e20749f1b\n",
    "mandate = cda9151314eee7953625c08da2d9220beaa890ddaca1e9267fa4b609b9be0c28\n",
    "object = 5a465dd65862bc796a6617bc77cf3a18dfe6afe92541e6f96b0b8a0a83e10294\n",
    "final_commitment = 937ee6ffb612422a5ec013ec27cf2e4cb3acd3be73d83ea179bbaa9b636f0f03\n",
    "escrow_digest = b4db2a488d14706e3368fb54c4caab9ed49295b85d60acdf1731bcfd2cde859e\n",
);

/// The frozen report of the default refusal (`not-arbiter`), produced by a real
/// run and pinned byte for byte.
const FROZEN_NOT_ARBITER_REPORT: &str = concat!(
    "escrow-prototype: refuse=not-arbiter\n",
    "escrow_id = 79eb08da9f9e305d74f1b3b84c35347736444bdbbc0d9a66ee94e9eab66fe39b\n",
    "refused = NotArbiter: 0202020202020202020202020202020202020202020202020202020202020202 is not the arbiter of this escrow\n",
    "escrow_digest = df88a6c4129a1b49dc7f427bc90fd2d87208374afd348fb4320e1643075cad7b\n",
);

/// Every resolution and its frozen digest.
const FROZEN_RESOLUTION_DIGESTS: [(&str, &str); 4] = [
    (
        "release",
        "b4db2a488d14706e3368fb54c4caab9ed49295b85d60acdf1731bcfd2cde859e",
    ),
    (
        "refund",
        "aa4e9843ccbbc4e1117c7d9deafec81032b8308146cf7ddbb71b04ab33bdafe8",
    ),
    (
        "claim",
        "d2b0c7795c684dfdb9336492e715fb3fb823fe748dee16eb776875d78b68c2ad",
    ),
    (
        "expire",
        "049c67f893ffe20b64e378498b43cdb5f8718c4840c50fa495dcc41ae6a18fea",
    ),
];

/// `uvo escrow` prints the frozen digest, exits zero, and two runs are
/// byte-identical.
#[test]
fn the_escrow_command_prints_the_frozen_demo_digest() {
    let output = run(&["escrow"]);
    assert!(
        output.status.success(),
        "escrow exited {:?}: {}",
        output.status.code(),
        stderr(&output)
    );
    assert_eq!(stdout(&output), FROZEN_RELEASE_REPORT);
    let again = run(&["escrow"]);
    assert_eq!(
        stdout(&output),
        stdout(&again),
        "the escrow demo is not deterministic"
    );
}

/// `uvo escrow refuse` demonstrates a refusal and exits zero — the demonstration
/// succeeded — and every case is selectable from the process.
#[test]
fn the_escrow_command_refuses_a_forbidden_transition() {
    let output = run(&["escrow", "refuse"]);
    assert!(
        output.status.success(),
        "refuse exited {:?}: {}",
        output.status.code(),
        stderr(&output)
    );
    assert_eq!(stdout(&output), FROZEN_NOT_ARBITER_REPORT);

    for case in [
        "not-arbiter",
        "early-claim",
        "after-deadline",
        "closed",
        "unknown-object",
    ] {
        let output = run(&["escrow", "refuse", "--case", case]);
        assert!(
            output.status.success(),
            "refuse --case {case} exited {:?}: {}",
            output.status.code(),
            stderr(&output)
        );
        assert!(
            stdout(&output).contains("refused = "),
            "case {case}: {}",
            stdout(&output)
        );
    }
}

/// Every resolution is selectable from the process and pinned to its digest.
#[test]
fn escrow_resolution_modes_are_selectable() {
    for (name, digest) in FROZEN_RESOLUTION_DIGESTS {
        let output = run(&["escrow", "simulate", "--resolve", name]);
        assert!(
            output.status.success(),
            "resolve {name} exited {:?}: {}",
            output.status.code(),
            stderr(&output)
        );
        assert!(
            stdout(&output).contains(&format!("escrow_digest = {digest}\n")),
            "resolve {name}: {}",
            stdout(&output)
        );
    }
}

/// Unknown arguments are refused with a non-zero status.
#[test]
fn escrow_refuses_unknown_resolutions_and_cases() {
    let unknown = run(&["escrow", "simulate", "--resolve", "nope"]);
    assert!(
        !unknown.status.success(),
        "an unknown resolution exited zero"
    );
    assert!(
        stderr(&unknown).contains("unknown resolution"),
        "{}",
        stderr(&unknown)
    );

    let unknown = run(&["escrow", "refuse", "--case", "nope"]);
    assert!(
        !unknown.status.success(),
        "an unknown refusal case exited zero"
    );
    assert!(
        stderr(&unknown).contains("unknown refusal case"),
        "{}",
        stderr(&unknown)
    );
}
