//! End-to-end test for the `main` entry point of `uvo-benchmarks`.
//!
//! cargo-mutants cannot be killed by an in-file unit test for the `main`
//! function (`replace main with ()` just makes it do nothing), and it rebuilds
//! this binary for every mutant. So this integration test spawns the freshly
//! built binary and asserts the shape of its stdout: if `main` is gutted, the
//! process prints nothing and every assertion here fails.

use std::process::Command;

#[test]
fn binary_prints_every_benchmark_section() {
    let exe = env!("CARGO_BIN_EXE_uvo-benchmarks");
    let output = Command::new(exe)
        .output()
        .expect("the benchmark binary must be spawnable");

    assert!(
        output.status.success(),
        "benchmark binary exited with {:?}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);

    // Each of the four measurement stages prints a titled section, and the
    // header carries the "MEASURED on this machine" disclaimer. A gutted
    // `main` produces none of these.
    for marker in [
        "UVO benchmark harness",
        "== apply throughput (transactions per second) ==",
        "Issue tx/s",
        "Transfer tx/s",
        "Transaction::id()",
        "to_canonical(transfer)",
        "from_canonical(transfer)",
        "== state growth: State::to_bytes() after N transfers ==",
        "bytes/transfer",
        "== canonical codec of a large quantity (u128::MAX) ==",
        "canonical size",
    ] {
        assert!(
            stdout.contains(marker),
            "stdout is missing expected marker {marker:?}\nstdout was:\n{stdout}"
        );
    }
}
