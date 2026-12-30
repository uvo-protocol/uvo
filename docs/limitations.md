# Limitations — what is asserted but not demonstrated

This file is part of the specification surface. A limitation that is written
down here is understood and accepted; one that is missing is a defect. Nothing
below is a "TODO" — these are facts about the current state.

## Cryptography

- **No third-party audit.** Neither this code nor HIDE (which provides identity
  and the hybrid Ed25519 + ML-DSA-65 signature) has been audited. The upstream
  Rust crates (`ml-dsa`, `hpke`, `ed25519-dalek`, RustCrypto) are themselves
  unaudited at the time of writing. The scope a third-party audit is asked to
  cover — and the property asked of each component — is `docs/audit-scope.md`;
  it is a package, not an engagement.
- **Pre-1.0 wire formats.** HIDE is pinned to `0.10.0` and its container format
  is a release candidate. A change there is a change UVO must follow.
- **One suite, and its combiner is not standardised.** Only signature suite 1
  (hybrid Ed25519 + ML-DSA-65) exists. The registry supports adding a suite id,
  but there is no second suite to migrate to, so agility is a design property, not
  a demonstrated migration. **The Ed25519 + ML-DSA *signature* combiner is
  HIDE/UVO's own construction, not a standardised scheme** — no IETF/NIST standard
  defines one (the standardised hybrids, RFC 10024/9954 and SP 800-227, cover key
  agreement and KEM), and FIPS 204 carries a pending errata record (UVO-0004
  §3.3, §3.5).
- **No hardware key protection.** Keys are software; there is no TPM, Keystore,
  Secure Enclave or FIDO2 integration. A stolen seed is a stolen identity, and the
  seed is not merely held in process memory — it is **exportable through the
  adapter**: `Device::seed` (`crates/uvo-hide/src/lib.rs`), and the CLI rebuilds a
  device from one with `Device::from_seed`. A signing **seam** now exists — the
  `DeviceSigner` trait, taken by `sign_tx`, `sign_mandate` and `Envelope::sign` in
  place of a concrete `Device` — so a device-backed signer can be substituted
  without touching a caller. No device-backed implementation exists, and the seam
  does **not** by itself meet the criterion that the key be non-extractable: it
  changes where a signer is plugged in, not where a key lives. **The platform is
  decided but not built** (GD-0017, 2026-12-13): one secure element per key,
  holding both halves of the hybrid signature, because the two halves cannot be
  joined through the pinned HIDE interface
  (`docs/decisions/0017-hardware-key-platform.md`). No vendor is chosen, no key
  has been generated in such an element, and nothing here changes what a reader
  must assume about a key held today. The acceptance
  criteria that would close this are in `docs/audit-scope.md`; what each way of
  splitting the hybrid signature holds, and what it leaves unprotected, is
  `docs/status/2026-12-13-hybrid-split-designs.md`. A device-backed **plug** now
  exists (`KeystoreSigner`, `crates/uvo-hide/src/keystore.rs`): the seed is
  sealed **at rest** by the operating system's own store (DPAPI on Windows,
  bound to the calling user; an owner-only file elsewhere - access control, not
  encryption), and no public item returns the key (pinned by `compile_fail`
  doctests). That is **at-rest sealing, not non-extractability**: the seed is
  unsealed into the signing process, so a process running as the same user can
  obtain it. GD-0017 and the acceptance criteria stay open, exactly as they were
  (GD-0022).
- **No forward secrecy by ratchet.** HIDE's forward secrecy is by *erasure* only.
- **Group messaging is not post-quantum** (HIDE's `hide-mls` uses X25519) and is
  Rust-only. UVO does not use it in the Genesis phase.

## Identity

- **A signature proves a key signed, not that a person did.** There is no
  key-to-person binding and no attestation that an identity belongs to a human.
- **No key-transparency *service*.** The Merkle/checkpoint/witness-cosignature
  *verifiers* exist in HIDE, but **nobody operates a log or a witness**. A log
  without a witness is a promise, not a proof, and cannot detect a split view.
  UVO consumes the verifiers; it does not run the service. What an operated log
  with a co-signing witness must satisfy is stated as acceptance criteria in
  `docs/audit-scope.md`.
- **Recovery authority is delegated to HIDE.** The economic engine records that
  an identity update arrived through the recovery path, but it does not itself
  verify the offline recovery key — that verification is HIDE's. A profile that
  requires the engine to check recovery cryptographically is not implemented.

## Consensus, network, settlement

- **A named consensus protocol now runs over real sockets, and still nothing is
  deployed.** The reference implementation is a single-writer local engine, and no
  validator set is operated - but the named protocol's driver is no longer only a
  model. `crates/uvo-net/src/wire.rs` (GD-0023) runs chained **HotStuff** over
  loopback TCP: the round's leader applies the round's batch and broadcasts a
  **block** (parent, payload = the applied state's commitment, height); every
  follower checks parent and height against **its own** head, applies the batch
  and returns a **signed block vote**; the leader collects signed votes to the
  quorum (`2f + 1` of `3f + 1`), appends **its own signed vote**, and broadcasts
  the certificate as the **signed votes themselves**, which every receiver
  re-verifies (signature and sender binding), counts for distinctness and refuses
  below the quorum; `uvo-hotstuff`'s **direct 3-chain** rule then commits. A
  silent leader costs a **view**, and a round that exhausts one full leader
  rotation **refuses** instead of stalling; with two members of four silent no
  certificate can form and nothing commits (measured: `tests/wire.rs`). The same
  plan runs as four **processes** (`src/bin/wire-node.rs`) and lands on the same
  state as the in-process run (`tests/wire_process.rs`), and the agreed outcome is
  pinned by a report digest identical across repeated runs - the wall clock is a
  liveness bound only (NR-19), never an input to a transition. The earlier
  loopback prototype of one ordering round (`Sim`, GD-0012) and the commit-rule
  models (`formal/tla/UvoHotstuff.tla`) remain. What is still absent: a
  **deployment**, an operated validator set, **discovery beyond one hop** (a
  joiner pins one bootstrap and learns the world from it; there is no second hop,
  no DHT and no membership change), **incremental synchronisation** (the joiner's
  catch-up is a **from-genesis replay** of the bootstrap's log, not a snapshot),
  speculative pipelining (the leader's QC-gated pipeline is what runs: it
  proposes round `r + 1` on the quorum for round `r` without waiting for any
  acknowledgement — but one block per height, and no reordering experiment), and
  a Byzantine campaign over the wire (equivocation, reordering
  and long-run liveness stay the model's territory). **What 2026-12-17 added**:
  `crates/uvo-net/src/join.rs` serves the signed world
  (identity -> key -> address, under its own domain-separated context) from a
  bootstrap and refuses a wrong pin, a missing identity and a substituted key;
  the same connection carries the committed log, which the joiner re-executes
  with the execution engine and must land on the head the bootstrap declared -
  a mismatch is a typed `Refusal` (`tests/join.rs`).
- **A socket now exists, and still no network is deployed.** No host outside
  `127.0.0.1` is ever dialled, no node runs as a service, and discovery reaches
  exactly one hop - the pinned bootstrap. What exists:
  `crates/uvo-transport` is a **conforming-peer foundation** - peer
  authentication (NR-1..NR-8), canonical framing (NR-9..NR-12), synchronisation
  (NR-13..NR-16), a **static** peer list and the typed refusals R-1..R-11 - and
  `crates/uvo-transport/src/stream.rs` (GD-0023) now **binds a real TCP socket
  over loopback**: `Listener::bind` / `Connection::connect` carry the canonical
  frame behind a four-byte length that is bounded **before** any buffer is
  allocated, and the NR-5 mutual challenge-response runs over that byte stream in
  the fixed order `challenge(dialer)`, `response(acceptor)`,
  `challenge(acceptor)`, `response(dialer)`, so no application byte is read
  before both directions are authenticated. A link failure is a `LinkError`,
  never a `Refusal`: a peer that sends a malformed, non-canonical, oversized or
  unauthenticated frame is refused by the **same typed rows** as an in-memory
  peer. The commit rule's driver runs over those sockets (GD-0023, the bullet
  above). What is **not** there: a deployment, TLS, the NR-8 transport key
  exchange (the stream is authenticated, **not encrypted**), discovery beyond one
  hop, a membership change, and partition protection beyond the model
  (`formal/tla/UvoPartition.tla`). `apps/uvo-node` is a local, unauthenticated
  wrapper over the CLI — a service that binds loopback HTTP, **not** a network
  node (see `apps/uvo-node/README.md`).
- **The finality proof crosses a socket; what still does not exist is the move.**
  The interoperability specification describes per-domain finality and
  cross-domain duplication prevention, and the replay binding to
  `(domain, chain, entrypoint)` **is** implemented (the domain and chain are
  fields 1 and 2 of the hashed transaction body, the instruction is the body in
  field 5; `Transaction::id`, `crates/uvo-transaction/src/lib.rs`). A
  **prototype** of the finality *proof* exists (`crates/uvo-net/src/cross_domain.rs`,
  GD-0022): the proof shape, every refusal row of UVO-0015 section 3 reachable
  without a network, a duplication guard keyed by the source object id, and the
  specification's worked example reproduced byte-for-byte — and since GD-0023 it
  crosses a **real connection**: the relayer sends the proof **and the source's
  applied log**, the destination **re-executes the log** to rebuild the committed
  head itself (it never trusts the relayer's state bytes), imports **once**,
  refuses the second claim as a `Duplicate`, and refuses a log with the consuming
  transaction stripped (`tests/wire_cross_domain.rs`). The registry token is
  **`partial`**, not `implemented`, because of what is still absent: a
  **signature** (the shape carries none and the spec forbids accepting a
  relayer's), verification **without reading the source's committed state** (the
  destination replays the log; there is no inclusion proof against a published
  head, no light client), and the cross-domain **move instruction** that would
  settle value in another domain - that is WP-7, and level 6's "atomic exchange
  is complete" stays unmet.
- **Atomic local exchange is built, and so is escrow with a conditional release;
  cross-domain escrow is not.** Two independent principals can swap value
  atomically **inside one domain** (`EXCHANGE`/`SWAP`, `TxBody::Exchange`, kind
  10, GD-0006; `crates/uvo-execution/src/lib.rs` `apply_exchange`): both legs
  commit together or the whole transition is refused (INV-06). Escrow with a
  conditional release is built as a **protocol layer over the instruction set**
  (`crates/uvo-escrow`, SR-14..SR-20, GD-0013): a deterministically derived escrow
  identity, a bounded `Delegate` transfer mandate and a **`PLEDGE`** as the hold,
  with the arbiter releasing or refunding before the deadline and only the payee
  able to claim after it. It adds no `TxBody` variant, no wire discriminant and no
  state field. **Absent:** cross-domain escrow (it needs the per-domain finality
  proof of SR-11, UVO-0015), a dispute flow, external rails, a compute market and
  an order book. The escrow protocol's own named trust assumption is that the
  engine enforces the escrow identity **signed**, never *who may wield that key*
  (SR-20).
  The escrow crate is now reached both ways: `uvo escrow` demonstrates it from
  the CLI (four resolutions and five refusal cases, each driven through the real
  protocol, with byte-exact frozen digests; GD-0022) and
  `cargo test -p uvo-escrow` keeps exercising it through its seven behaviour
  tests.
- **No settlement into external rails.** There is no bridge to a banking rail or
  another chain and no ISO 20022 mapping in code (UVO-0012 SR-12); ISO 20022 is
  noted only as the settlement-domain vocabulary a future profile could map to.
- **No compute market, no order book, no dispute flow.**
- **The local store's durability changed; what it still does not hold.**
  `uvo-storage` now replaces the state **atomically** — a temporary file,
  `sync_all`, a single `rename` — with the commitment **derived from the bytes**
  that survive the rename and re-verified on a **checked open**
  (`Store::open_checked`), and it takes an **exclusive single-writer claim**
  (`Store::open`) released on drop; `Store::break_lock` reclaims a genuinely stale
  lock while **refusing** a live holder. What still does **not** hold: the claim is
  **local and unauthenticated** (a process that copies the directory, runs
  elsewhere or deletes `store.lock` is not detected), `transactions.log` appends
  are **not individually crash-atomic** (a crash between the length prefix and the
  frame leaves a partial frame the reader refuses), and there is **no operator
  non-repudiation** (UVO-0007 §2). Cross-store conflicting-branch detection now
  exists for what a local check can see: every `save_state` appends one entry to
  `state.lineage` - the tip that save replaced and the tip it wrote - and
  `Store::open_checked` refuses a store whose line is not one chain, or whose
  state does not continue the line's last recorded tip
  (`StorageError::LineageBreak`; `crates/uvo-storage/tests/lineage.rs`). A
  directory whose artefacts were half-replaced from another copy is refused
  instead of opened clean. What stays outside the check, and the test suite
  states it as a measured control: a directory whose files were ALL replaced is
  another line entirely, and two copies that diverge without exchanging files
  cannot observe each other.
- **Spent tombstones and the applied set still grow; compaction answers half of
  it.** A `CompactedState` (`crates/uvo-state/src/compaction.rs`, opt-in,
  GD-0021) reduces one spent tombstone from 222 B to 72 B and keeps the applied
  ids a fail-closed plan can prove droppable, preserving INV-02 and INV-12 with
  one named difference: on a compacted state a replay of a **dropped** spend-like
  id is refused as `DoubleSpend` instead of `Replay`. What still grows: one
  applied id per creation-like transaction, forever - bounding it needs a new
  `SnapshotReplay` rule with a Merkle membership proof, recorded as a
  **proposal** (`docs/status/2026-12-16-state-growth-control.md` section 8), not
  implemented here. The persisted artefact is the verified `Snapshot` pair;
  `materialise()` output is decision-equivalent and must not be committed as the
  state.
- **The audit log is verifiable but neither anchored nor authenticated.** The
  `audit_log` module of `uvo-storage`, written by `uvo genesis --audit-log` and
  checked by `uvo audit verify`, is an append-only hash chain over applied
  transactions: a flipped byte, a removed entry, a swap, a wrong `prev` or a
  backwards sequence is refused, naming the first break and its position. What
  does **not** hold: the chain is unkeyed, so a rewriter who recomputes every
  hash from a tampered entry onward yields a log that still verifies unless the
  head hash is pinned outside the log (an operated log and a witness are OWN-6,
  not built); entries carry no signature and no clock; and the CLI's safe-mode
  gate (`--unsafe-admin`) is a guardrail against accidental administrative
  action, not a boundary against anyone with shell access.

## Economic engine

- **The engine implements sixteen instructions** — `Issue`, `Transfer`, `Delegate`,
  `RevokeMandate`, `BindIdentity`, `Lock`, `Unlock`, `Burn`, `Consume` (GD-0004),
  `Redeem` (GD-0005), `Exchange` (GD-0006), `Lease` (GD-0007), `Pledge`
  (GD-0008), `Lend` (GD-0009), `Attest` (GD-0010) and `Prove` (GD-0011).
  `SETTLE` remains specified, not built.
- **Split and merge are expressed as multi-input/multi-output transfers**, not as
  separate instructions.
- **Mandate evaluation in the engine now walks the whole delegation chain.** `apply`
  resolves the chain from each signer's mandate up to the root principal and refuses
  at every hop: a missing ancestor, a validity-window fault, a no-amplification
  violation, a wrong principal, a cycle, or a chain deeper than the bound
  (`uvo-authority::verify_delegation_chain_unsigned`, the state-level twin of
  `verify_delegation_chain`, plus the shared `authorise_input_by_mandate` helper in
  `uvo-execution`). Each hop's `mandate_spent` is drawn down, so a cumulative limit
  cannot be evaded behind a deeper grant. What the chain still does not reach is the
  per-domain finality of a cross-domain settlement, which needs the network (WP-2
  depends on WP-7); the engine walks the chain it is given, not a chain from a peer.
- **No clock in the engine - and, since 2026-12-16, an explicit seam on the
  supply side.** `timestamp` is a field of the transaction, supplied by the
  caller; the engine still has no clock and never sees one (`apply` takes
  `(state, tx, auth)`). What is new (GD-0020, `spec/execution/determinism.md`
  section 3.1): `uvo_transaction::{TimeSource, FixedClock, SystemClock}` and
  `Transaction::stamped_with` make the supply decision one explicit call, taken
  once before hashing and signing. What stays unsolved: choosing a
  **trustworthy** time remains the caller's problem per profile (the policy
  table is in `trust-model.md`), and the choice of clock authority is OWNER.
- **The identity "creation" bind is self-authorised** (as HIDE's `Create` is).
  A first `BindIdentity` for an unknown identity is accepted when one of the
  declared devices signed it; there is no external attestation of that first
  claim.

## Verification

- **No machine-checked proof.** `formal/tla/` holds **five** bounded models - the
  transition function (`UvoTransition`), the conflict rule and one ordering round
  (`UvoOrdering`), the HotStuff **3-chain commit rule** (`UvoHotstuff`) and
  partition behaviour (`UvoPartition`, NR-17..NR-19), and a depth-N **fork**
  (`UvoFork`, which states a committed transaction is never reversed) - and none
  of them proves the
  Rust refines any model. The **transition model** checks **twelve** of the twenty
  invariants (INV-01/02/03/04/08/09/10/12/13/14/18/20,
  `formal/invariants/invariants.md`) over a **bounded abstraction**, and its guard
  removals were swept probe by probe
  (`formal/invariants/sweep-2026-12-16.txt`: 23 of 24 probes trip exactly their own
  invariant and no other; the 24th, the replay guard, does not terminate and is
  recorded as not established); the **ordering
  model** (`formal/tla/UvoOrdering.tla`) states **quorum-intersection safety** -- no
  two distinct commitments both reach a quorum of `2f + 1` of `3f + 1` -- plus the
  equivocation refusal, for one round over four nodes; and the **HotStuff model**
  (`formal/tla/UvoHotstuff.tla`) checks that the direct 3-chain rule does not commit
  two conflicting blocks over a bounded validator set. All are **regression guards
  on the models, not refinement proofs of the Rust**, and no model states a
  confirmation depth beyond the fork model's own bound. No invariant is marked
  *proven*. The
  prototype's own equivocation guard is proved load-bearing by
  `node scripts/check-net-guard.mjs` (its test fails when the guard is removed).
- **Property and fuzz testing are shallow relative to a production system.** The
  property suite covers the codec (round-trip, single-byte mutation, agreement of
  the two decoders); the fuzz targets cover the parser and the scenario engine at
  a bounded run count. Neither replaces an audit.
- **Mutation testing covers the workspace and the three out-of-workspace
  surfaces, at 100 %.** A `cargo mutants` run over `.cargo/mutants.toml` reports
  **no survivors out of 2041 mutants generated across the 35 workspace files**
  (1723 caught, 315 unviable -- the tool's "replace the body with `Default`"
  mutator applied where the return type has no `Default` -- and 3 that hit the
  300 s bound under machine load and so returned no verdict), measured **2026-12-30**,
  and the three surfaces
  that are their own cargo workspaces likewise report none:
  `benchmarks` (82), `sdk/wasm` (57) and `fuzz` (10)
  (`node scripts/check-mutants-surfaces.mjs`). The gates are blocking in CI
  (`docs/mutation-testing.md`). Excluded mutants are of two kinds, each carrying
  its reason in the owning config. The first is **provably equivalent**: OR/XOR
  over disjoint bit fields (the two encoders and `read_be`), a function returning
  the constant `1`, a `Frame::is_empty` whose constant agrees because a frame is
  never empty, a match arm the fallback arm of its own match duplicates, and
  three comparisons whose only difference is a case the surrounding clause
  already decides (the two `>=` in the commit rule's `better`, whose `||`
  tie-break and ascending map order settle equality, and the payload arithmetic
  of a bignum length that can never be present). The
  second kind is weaker and is stated as such: a
  mutant **unreachable on the host that runs the gate** -- the three platform
  variants of the liveness probe, the two of the directory flush, and the
  keystore's platform split (its protection kind, seal, unseal, permission check
  and the DPAPI block, each excluded for the platform whose build does not
  compile that half). The gate runs
  on Windows on a developer machine and on Linux in CI, so for each of those
  functions one platform does not compile the code at all and cannot kill a mutant
  in it. What those variants feed (the probe result's classification, both text
  formats, the error taxonomy, the lock claim) is compiled everywhere and pinned by
  tests; the exclusion covers platform plumbing, and it is a coverage gap on the
  other platform, not a proof. This is a statement about
  the **tests**, not about correctness: it says no simple edit of this code goes
  unnoticed, not that the code has no bugs. Every `tests/` file sits outside the
  scope by design: those are the oracles, and mutating them would prove nothing
  about the code they check.
- **The independent implementations cover the deterministic core and the codec**,
  not cryptography. Three independent implementations (JavaScript, Go, Python)
  reproduce every frozen vector, while the three SDK harnesses reproduce the
  `encoding` and `rejections` vectors only, not the economic scenarios
  (`conformance/harness/implementations.json` registers them
  `kinds: ["encoding", "rejections"]`); signature
  validity is modelled (a signer is "verified" unless marked otherwise), because
  re-implementing ML-DSA-65 is out of scope for a conformance reference.
  The corpus still models it, but the reference is no longer only modelled: the
  frozen KAT in `crates/uvo-crypto/tests/signature_kat.rs` verifies a real hybrid
  signature through the path `uvo-hide` registers, and its placement there rather
  than in the corpus is itself deliberate - a corpus file is fed to every
  implementation, and three of the four could not replay it.

## Legal and naming

- **The name "UVO" is provisional, and the collision premise is unverified.** A
  reading of the public registers on 2026-12-11 found **no Kia "UVO" mark in Nice
  classes 9/36/42** — the only exact `UVO` mark EUIPO holds is class 34 and removed
  from the register, classes 9 and 42 are crowded with `…UVO…` marks, and USPTO and
  WIPO were unreachable to a non-browser client — so the premise that the name
  "collides with an automotive mark" is recorded **UNVERIFIED**, neither confirmed
  nor refuted (`docs/legal/trademark-search-OWN-1.md`). Legal clearance in Nice
  classes 9/36/42 is the owner's decision and is not obtained; **the name stays
  provisional**. The brief to hand counsel is
  `docs/legal/counsel-brief-OWN-1.md`.
- **No token, no mainnet, no custody.** The Genesis phase deliberately launches
  none of these. Any monetary asset and its EU regulatory perimeter (**MiCA**,
  Regulation (EU) 2023/1114) is an owner decision, not an engineering default;
  **the classification is per-unit**, and being a specification does not place
  units built on it outside ART/EMT/other (UVO-0011 §2.7). The MiCA article numbers
  are now quoted from the regulation's own text: `docs/legal/mica-classification-brief.md`
  holds Article 3(1)(6)/3(1)(7), Title II Art 4, Art 16/36/39 and Art 48, retrieved
  from the EU Publications Office Cellar (CELEX 32023R1114). The brief makes **no**
  classification and grants **no** permission to mint. The per-unit description a
  classification attaches to is `docs/legal/mica-unit-description.md`.
- **A programme that would issue a coin exists, and it is not here.** The
  deployment that would issue one was decided to live in a **separate repository
  that consumes this specification** (**GD-0018**,
  `docs/decisions/0018-private-cash-programme.md`): nothing in this repository is
  evidence about its code, its cryptographic choices, its audit, its regulatory
  position or its clients, and `spec/registry.json` is unchanged by that decision
  because it adds no document to the standard.
- **The documentation site address is live; no clearance is.** The address
  `uvo.apps.codwen.com` is set in the site build and, since 2026-12-11, the host
  both resolves and serves the site: the `codwen.com` zone (Cloudflare
  nameservers, GD-0015) carries a proxied `CNAME uvo.apps → uvo-8v0.pages.dev`
  whose origin is a Cloudflare Pages project holding the static build, and the
  address answers `200` over HTTPS with a `301` from `http://` (all measured on
  2026-12-11). No credential on this machine can write that zone — the Brivio
  OAuth session in `~/.brivio/config.json` carries no `dns:read`/`dns:write`
  scope, and the `wrangler` Cloudflare session carries only `zone:read` and
  expired on 2026-11-11 — so the record was created in the owner's own Cloudflare
  dashboard session rather than by the agent's own credentials. **No trademark
  clearance is held**: publishing the address does not clear the name (OWN-1).

## What is demonstrated

For balance, the things that **are** demonstrated by a command:

- the codec produces one canonical byte string per value (RFC 8949 §4.2.1 plus
  UVO's own §4.2.2 choices, UVO-0002 §4.7) and refuses non-canonical input;
- the engine is deterministic and conserves quantity;
- the Genesis scenario runs end to end with real hybrid signatures and prints
  `660 + 300 + 40 = 1000`;
- the hybrid signature path is pinned by a frozen KAT: a fixed test seed, the
  verifying key it derives, a message, the transaction context and the signature
  bytes, verified through the verifier `uvo-hide` registers and re-signed by the
  deterministic signer (`cargo test -p uvo-crypto --test signature_kat`), with
  four negative cases proving the message, the context, either half of the
  signature and the public key are each load-bearing;
- three independent implementations (JavaScript, Go, Python) agree on every frozen
  vector, and the three SDK harnesses on the `encoding` and `rejections` vectors
  (`node conformance/harness/run.mjs --require-complete`);
- the economic simulator runs deterministically
  (`cargo run -p uvo-cli -- simulate --scenario genesis`, `crates/uvo-sim`), and
  the accounting projection balances (`cargo test -p uvo-accounting`,
  `crates/uvo-accounting`);
