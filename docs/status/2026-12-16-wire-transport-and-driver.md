# The wire transport and the driver over it (2026-12-16)

This note records what the wire round built, the commands that verify it, and the frozen values
that pin it. It is the evidence behind GD-0023 (`docs/decisions/0023-wire-transport-and-driver.md`)
and the status note the audit's section 10 fourth pass points at.

## What was built

| Piece | File | What it is |
|---|---|---|
| The socket | `crates/uvo-transport/src/stream.rs` | TCP over loopback: `Listener::bind` / `Connection::connect` / `Connection::accept`, a four-byte big-endian length bounded before allocation, the NR-5 mutual challenge–response run over the byte stream, `LinkError` for the link and the existing typed `Refusal` rows for a misbehaving peer |
| The driver | `crates/uvo-net/src/wire.rs` | Chained HotStuff over the socket: one block per round (parent, payload = the applied state's commitment, height), signed `BlockVote`s, a certificate that carries the signed votes themselves, view change past a silent leader, refusal when no quorum forms, and the 3-chain commit rule via `uvo-hotstuff` |
| The member binary | `crates/uvo-net/src/bin/wire-node.rs` | One member per process: binds its listener, prints its address, takes the member list on stdin, prints the final state / tip / commit log |
| The chain payloads | `crates/uvo-net/src/envelope.rs` | `Payload::{Block, BlockVote, Certificate}` (kinds 2, 3, 4) — the block carries the batch, the certificate carries the signed votes |
| The CLI mode | `apps/uvo-cli/src/main.rs` | `uvo net --tcp` (and the pre-existing `--simulate`), both behind `--unsafe-admin` |

## What is verified, and by which command

| Claim | Command | Result |
|---|---|---|
| Four nodes over real sockets reach one state, one tip, one commit log | `cargo test -p uvo-net --test wire` | 4 passed |
| The outcome is a function of the plan, not the clock | the same test, three consecutive runs | report digest `ef7706e13a932db740df241d6e186b8af999c69c4204493d9e841c0ff4d21ac7` every time |
| A silent leader costs a view and nothing else | `cargo test -p uvo-net --test wire a_silent_leader` | passed (honest members agree, the silent member commits nothing) |
| Without a quorum nothing commits | `cargo test -p uvo-net --test wire without_a_quorum` | passed (the run refuses, naming the exhausted views) |
| Four **processes** agree, and equal the in-process run | `cargo test -p uvo-net --test wire_process` | passed |
| The proof and its log cross a socket; import once, duplicate refused | `cargo test -p uvo-net --test wire_cross_domain` | 2 passed |
| A missing consuming transaction is refused | the second test in that file | passed (the rebuilt head cannot support the proof) |
| The CLI carries both modes with frozen stdout | `cargo test -p uvo-cli --test cli` | 13 passed |
| The socket's own behaviour (handshake order, deadline, bound, refusal) | `cargo test -p uvo-transport --test stream` | 5 passed |

Frozen values (n=4, seed 7, two transfers, 4 s deadline):

    state = 1e87443c23ecd6b7e23465ec54af458b39ca47b0534bbb6e3fcd578c076b7643
    tip   = 9ebe82874114542b6c304380f54d77f5ff7896ebc49dcabb9e0b856ecd60dd55
    committed = 2 blocks (the 3-chain rule commits genesis and the first block)

## The clock, precisely

The per-view deadline is the **only** clock in the round, and it is a liveness bound (NR-19): a
deadline that expires means "this view produced nothing", exactly like the simulator's silent
view. Nothing agreed depends on it — a block is a pure function of its height and the seeded
world — and that is measured rather than asserted: the report digest above is identical across
repeated runs and across the two carriers (threads and processes).

## Kani: the codec harnesses

`cargo kani` (0.68.0 / CBMC 6.11.0, WSL Ubuntu) over `crates/uvo-format/src/kani_proofs.rs`:

| Harness | Verdict | Time (run 5/6) |
|---|---|---|
| `codec_roundtrip_bignum_boundary` | **VERIFICATION SUCCESSFUL** | 14 s |
| `probe_tiny_concrete_codec_cases` | **VERIFICATION SUCCESSFUL** | 35 s (run 6, after the unwind fix) |
| `probe_roundtrip_small_u64_bounded_heads` | **VERIFICATION SUCCESSFUL** | 1 m 22 s |
| `probe_no_panic_two_byte_inputs` | **VERIFICATION SUCCESSFUL** | 3 m 41 s |
| `decoder_rejects_non_canonical_constructed_cases` | **VERIFICATION SUCCESSFUL** | 4 m 28 s (run 8, after its map witnesses moved off `decode_value::<CborValue>`) |

Two measured bound lessons from run 5, both recorded in the module header: (1) the tight harnesses
verify, and the reason the earlier runs never reached a verdict was CBMC **unwinding** the
recursive `CborValue` drop glue, not solving — which is why every `probe_*` harness keeps the
recursive type out of its call graph; (2) a harness that compares 32-byte arrays needs its unwind
bound to cover the built-in `memcmp` byte loop (the measured failure was an unwinding assertion,
with **no** property assertion failing), which is why `probe_tiny_concrete_codec_cases` carries
`#[kani::unwind(48)]`.

## What the round deliberately did not build

Deployment, discovery beyond the fixed member list, a membership change, TLS / the NR-8 transport
key exchange (the stream is authenticated, not encrypted), synchronisation over the wire
(NR-13..NR-16 stay in-process), and a Byzantine campaign over the wire (equivocation, message
reordering and long-run liveness remain the model's territory: `uvo-hotstuff` and the TLA+
models).

## Follow-up, 2026-12-17: discovery and synchronisation over the same sockets

Two items of the paragraph above were the largest honest gaps left in the round - "discovery
beyond the fixed member list" and "synchronisation over the wire" - and both are now built as
**one-hop** mechanisms in `crates/uvo-net/src/join.rs` (GD-0023 addendum):

- **One hop of discovery.** A **bootstrap** serves its **signed world** (ordered
    `auth_root` -> `device_key` -> address) under a domain-separated `JOIN_CONTEXT`, so a signature
    made for a vote or a block cannot be replayed as a world. The joiner holds **one pinned
    identity** and checks, in order: the world's signature verifies under the key the world itself
    names for that identity; the identity is **present**; and that key **derives** the pinned
    identity (`derive_identity_root`) - the binding, not the signature, closes the key-substitution
    gap. An eclipse of that single hop remains possible by construction and is stated, not solved.
- **Synchronisation over the wire.** The joiner requests the committed log, receives it as the
    plan's rounds, replays it with `uvo_transport::sync::replay_log` (each transaction
    re-authorised by the execution engine) and requires the replayed state's commitment to equal
    the **head the bootstrap declared**. A log that does not reproduce that head is a typed
    `Refusal`. Catch-up is **from genesis**: snapshots and compaction are not served.
- **Pipelining, stated precisely rather than claimed.** The driver is pipelined in the sense
    chained HotStuff defines it: a leader proposes round `r + 1` as soon as it holds the quorum of
    votes for round `r`, with **no** acknowledgement wait that anyone applied round `r`; the only
    waits are the quorum itself and the per-view deadline. Because commit lags certification by the
    3-chain, two certified blocks sit ahead of the newest commit while the next round is already in
    flight. What is absent: speculative or multi-proposal pipelining (one block per height), and
    any reordering experiment — a round-`r + 1` proposal that arrives before round `r`'s
    certificate is dropped, costing a view change at most, because the re-proposal at that height
    is byte-identical (`crates/uvo-net/src/wire.rs`, module header).

Verified by `cargo test -p uvo-net` (17 lib tests including the anchor and frame round-trips, and
six integration cases in `tests/join.rs`: the happy path with explicit identities, a wrong pin, a
stranger refused by the bootstrap, a head that does not recompute, a log refused by replay, and
`world_of`'s member order), `cargo check -p uvo-net`
(0 warnings) and `cargo fmt -p uvo-net -- --check` (clean). What the follow-up still does not
build: a second hop, a DHT, a membership change, an incremental (snapshot-based) catch-up, and
the deployment the paragraph above already excludes.
