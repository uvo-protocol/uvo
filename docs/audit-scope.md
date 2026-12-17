# Cryptographic audit — scope and engagement package

- **Prepared:** 2026-12-13, for the security programme recorded in GD-0014.
- **Decision:** `docs/decisions/0014-security-programme.md` (GD-0014, accepted 2026-12-11); row `GD-0014`
  in `governance/DECISIONS.md`.
- **Status:** an engagement package for a third-party cryptographic audit, plus the acceptance criteria for
  the two other security conditions. It is a scope an auditor can price and execute; it is not a report.
- **Standing:** `governance/LEVELS.md` §7 (Security Ready) is **Not met**; `docs/limitations.md`
  ("Cryptography", "Identity", "Verification") is the authority on what is asserted but not demonstrated.

**No audit has been commissioned, and none is claimed.** Nothing in this repository has been examined by
an independent cryptographic auditor. No invariant is marked *proven*. The material below describes work
to be done by parties outside this repository, and the criteria by which each condition is judged closed.

## The security programme in one paragraph

GD-0014 records three security conditions, each of them **outside this repository**, and none of them met.
**(1)** A third-party cryptographic audit, owner-commissioned: the scope is named here, the auditor is not
engaged. **(2)** Hardware key protection — an engineering slice that must build a mechanism for holding a
signing key in a device rather than a software seed. **(3)** An operated key-transparency log with a
co-signing witness — an operator, running a service this repository does not run. What did close **in this
repository** on 2026-12-11 is the durability half of the local store (`crates/uvo-storage`): the state pair
is replaced atomically, a store whose commitment does not match is refused, an exclusive single-writer claim
is taken and released on drop, and `break_lock` reclaims a genuinely stale lock while refusing a live
holder. That is a code property, not a security guarantee, and it is not a substitute for any of the three
conditions.

## Scope of the audit

### In scope

One row per component: the auditor tests the property in the third column, and the fourth column states why
the component is in scope, not that it currently holds the property. The property detail follows the table.

| Component | Path | The property to be tested | Why it is in scope |
|---|---|---|---|
| Hybrid Ed25519 + ML-DSA-65 combiner | `crates/uvo-hide/src/lib.rs` | Both halves verify; the suite id binds the signature; no input leaves one half sufficient | HIDE/UVO's own construction, not a standardised scheme; where a forgery would enter |
| Algorithm registry (no downgrade) | `crates/uvo-crypto/src/lib.rs` | An unknown identifier is a hard failure, never a fallback; resolution is exact over a closed set | A silent fallback is the shape of an algorithm-downgrade attack |
| Canonical CBOR codec | `crates/uvo-format/src/lib.rs` | Encoder/decoder agreement; every non-canonical form rejected; length rules enforced | A signature is over bytes; two encodings for one value is a malleability bug |
| Mandate evaluator | `crates/uvo-authority/src/lib.rs` | Deny-by-default and pure; scoping; no-amplification (INV-17); chain validity at every hop; revocation | It gives an AI delegate no implicit authority; a defect is an authorisation bypass |
| Store | `crates/uvo-storage/src/lib.rs` | Atomic replace; commitment-verified open; exclusive claim; `break_lock` refuses a live holder | The one security-relevant slice built in-repo; its claim is deliberately local |
| Transaction and state encoding | `crates/uvo-transaction/src/lib.rs` | Deterministic id over the canonical body; replay binding to `(domain, chain, entrypoint)` | The built cross-domain safety mechanism, and it is inside the signed bytes |

**Property detail.**

- **Hybrid combiner** (`crates/uvo-hide/src/lib.rs`): that `HybridVerifier::verify` accepts only when both
  halves verify, that a signature is bound to an explicit suite identifier, and that no input makes one half
  sufficient. The combiner is HIDE/UVO's **own construction and is not standardised** (UVO-0004 §3.3, §3.5;
  `docs/limitations.md` "Cryptography").
- **Algorithm registry** (`crates/uvo-crypto/src/lib.rs`): that `is_known_algorithm` and `VerifierRegistry::get`
  agree over the closed set, that an unknown algorithm is `UvoError::Unsupported` rather than a default, and
  that suite 1 is the only registered suite.
- **CBOR codec** (`crates/uvo-format/src/lib.rs`): round-trip yields identical bytes, and every non-canonical
  form the module documents is rejected — non-shortest integer and length headers, indefinite-length items,
  map keys not strictly ascending or repeated, a tag-2 bignum used where a plain integer fits, a bignum with
  a leading zero byte, and any byte after the top-level value — plus the `MAX_BYTES` and `MAX_ITEMS` limits.
- **Mandate evaluator** (`crates/uvo-authority/src/lib.rs`): that `evaluate` is deny-by-default and pure
  (no clock, no I/O), that each scope clause can refuse on its own, that `check_no_amplification` refuses a
  sub-mandate exceeding its direct parent, that `verify_delegation_chain` checks validity and no-amplification
  at every hop and refuses a cycle or a chain past `MAX_MANDATE_CHAIN_DEPTH`, and that a revoked device is
  denied.
- **Store** (`crates/uvo-storage/src/lib.rs`): that `save_state` replaces the state atomically (temp file,
  `sync_all`, single `rename`) with the commitment derived from the surviving bytes; that `open_checked`
  refuses a mismatch (`StorageError::CommitmentMismatch`); that `Store::open` takes an exclusive claim and
  refuses a second opener (`StorageError::SecondWriter`); that `break_lock` reclaims only a holder that is
  provably gone and refuses a live one.
- **Transaction and state encoding** (`crates/uvo-transaction/src/lib.rs`): that `Transaction::id` is SHA-256
  over the canonical body and therefore binds `(domain, chain, entrypoint)` and the nonce, that two logically
  equal transactions share an id on every machine, and that the transaction map's field 1 is the domain,
  field 2 is the chain and field 5 is the body — whose own key 1 is the instruction kind.

### Out of scope

- **The upstream cryptographic crates themselves** — `ml-dsa`, `hpke`, `ed25519-dalek` and the RustCrypto
  crates. They are unaudited by their own authors at the time of writing (`docs/limitations.md`
  "Cryptography"); this engagement reviews how UVO consumes them, not the primitives they implement.
- **HIDE's internals beyond the pinned interface.** UVO consumes HIDE version `0.10.0` through
  `crates/uvo-hide` and adds no primitive; the identity-log, key-agreement and container internals are
  HIDE's surface and are named as unaudited in `docs/limitations.md`.
- **The ordering prototype `crates/uvo-net`, its loopback carrier and its driver.** Since GD-0023 a real
  TCP socket over **loopback** exists (`crates/uvo-transport/src/stream.rs`) and the named protocol's
  driver runs over it (`crates/uvo-net/src/wire.rs`), and since the GD-0023 addendum one hop of signed
  discovery and a from-genesis log catch-up cross the same sockets (`crates/uvo-net/src/join.rs`);
  all of it is non-deployed, binds no host outside `127.0.0.1`, carries no operated validator set, and
  is not part of any deployed surface. The stream is
  authenticated (NR-5) and **not encrypted**, and the transport key exchange (NR-8) is not built - so
  this code is **outside this engagement's scope**, and its inclusion would need its own scope: the
  socket's length bound, the handshake's message ordering, the driver's vote/certificate parsing and
  the joiner's three anchor checks.
- **Anything requiring a deployed network.** There is no deployment, no **discovery** beyond one hop
  from a pinned bootstrap, no snapshot-based synchronisation over a wire, no **cross-domain move** and
  no operator service; discovery and log-replay synchronisation exist as the one-hop, from-genesis
  forms above and the rest of
  these layers is specified and not built (`docs/limitations.md` "Consensus, network, settlement";
  `docs/trust-model.md`). The finality **proof** exists and crosses a socket, but verification reads the
  source's committed state (a replayed log) rather than checking an inclusion proof, so it too is
  outside a scope that names a deployed, discovering peer.

## Threat claims the audit is asked to test

Each line names a claim the audit should attempt to **falsify**, and where it is recorded.

- A stolen device can spend until a revocation lands, and a stolen **recovery** seed cannot be revoked by
  anyone — `docs/threat-model.md` "Key theft"; `docs/trust-model.md` Genesis assumption 3.
- A spent value object cannot be consumed twice (the spent tombstone, `RejectionCode::DoubleSpend`,
  INV-02) — `docs/threat-model.md` "Double-spend"; `docs/invariants-status.md` INV-02.
- A transaction signed for one domain cannot be replayed in another, because `(domain, chain, entrypoint)`
  are inside the hashed, signed bytes (INV-10) — `docs/threat-model.md` "Replay across domains";
  `docs/trust-model.md` "cryptographically enforced".
- A compromised delegate can spend **at most** its limit, to the allowed recipients, until the next applied
  revocation — `docs/threat-model.md` "Compromised agent"; `docs/invariants-status.md` INV-09, INV-17.
- A future quantum computer cannot forge a transaction signature from recorded public data, because both
  halves of the hybrid suite must verify — `docs/threat-model.md` "Quantum attack".
- Pinning narrows, but does not remove, supply-chain trust: HIDE is pinned to `0.10.0`, the codec is fuzzed
  and the conformance vectors are frozen — `docs/threat-model.md` "Supply chain".
- A written state snapshot cannot be observed disagreeing with its commitment across a crash, and a second
  writer is refused — `docs/trust-model.md` "cryptographically enforced"; `docs/limitations.md`
  "Consensus, network, settlement".
- A valid signature proves **a key** signed, never that a person did — `docs/limitations.md` "Identity";
  `docs/trust-model.md` "What is NOT enforced".

## What we hand the auditor

Each readiness input, as an exact path.

- **Pinned dependency set** — `Cargo.toml` (the `[workspace.dependencies]` block), `crates/uvo-hide/Cargo.toml`.
- **The HIDE pin** — `hide-identity = "=0.10.0"`, `hide-sign = "=0.10.0"`, `hide-format = "=0.10.0"` in
  `Cargo.toml`; the adapter at `crates/uvo-hide/src/lib.rs` records `HIDE_VERSION = "0.10.0"`.
- **Build and test commands** — `cargo test --workspace`; `cargo run -p uvo-cli -- genesis`;
  `cargo run -p uvo-cli -- conformance run`; `node conformance/harness/run.mjs --require-complete`.
- **Our own mutation result** — `docs/mutation-testing.md`. It records a coverage metric over the **tests**,
  not a correctness claim: 1150 mutants generated over 18 files, 0 survivors, with **two documented
  exclusion categories** (provably equivalent mutants, and mutants unreachable on the platform that runs the
  gate). The scope is pinned by `.cargo/mutants.toml`.
- **Invariant status** — `docs/invariants-status.md` (every invariant is `tested`, **none** `proven`).
- **Frozen conformance vectors** — `conformance/vectors/encoding.json`, `conformance/vectors/rejections.json`,
  `conformance/vectors/encoding-bodies.json`; the registry of implementations is
  `conformance/harness/implementations.json`.
- **The TLA+ model, explicitly a bounded model and not a refinement proof** — `formal/tla/UvoTransition.tla`
  and `formal/tla/UvoTransition.cfg`. It checks **twelve of twenty** invariants over a bounded abstraction;
  it does **not** prove the Rust refines the model, and it says nothing about the combiner, the codec as
  deployed, or the store under a hostile operator.
- **Threat and trust registers** — `docs/threat-model.md`, `docs/trust-model.md`.

## What the report must contain

- **Findings, one per item**, each with: a stable finding id; the component and the exact path; the property
  under test; a minimal reproduction or the inference that rules it out; the impact in terms of the
  invariant or claim it defeats; and a recommended disposition.
- **A severity per finding** on a stated scale (for example informational / low / medium / high / critical),
  with the reasoning that places it, not only the label.
- **The exact commit audited** — the full commit sha (and any tag), so the finding is bound to a byte-exact
  tree.
- **The environment** — toolchain version, the HIDE version resolved, the target platform, and the command
  used to build.
- **A statement of coverage** — what the auditor **did not** cover, naming the out-of-scope items above
  explicitly, so that absence of a finding is never read as evidence about a surface that was not examined.

## Condition (2): hardware key protection — the acceptance criteria

This condition counts as **met** when **all** of the following hold:

- A signing key is held by a **device** (a secure element, platform keystore or equivalent) rather than a
  software seed read into process memory.
- A **named mechanism** is specified for **at least one supported platform**, identified precisely enough to
  be built against (for example a platform keystore, a TPM, a Secure Enclave or a FIDO2 authenticator).
- The private key is **never extractable** from that device through the interface UVO uses.
- A **documented signing path** exists: how a transaction or mandate is presented to the device, how the
  device produces the signature, and how the result is verified against the same hybrid suite.
- A **test that fails** when the software-seed path is used instead of the device path — the property is
  pinned by a test named for it, not asserted.

**No such mechanism exists today.** `docs/limitations.md` ("Cryptography") records that keys are software
and that there is no TPM, Keystore, Secure Enclave or FIDO2 integration; `docs/trust-model.md` places key
custody with the operating system and the machine, and states that a stolen seed is a stolen identity.

**The seam, measured 2026-12-13.** At the start of that day there was **no signing trait**: `Device` was a
concrete struct holding `secret: SigningIdentity` (`crates/uvo-hide/src/lib.rs`), and the signing entries
were `Device::sign` plus the wrappers `sign_tx` and `sign_mandate`, all taking `&Device`; `Envelope::sign`
in `crates/uvo-net` did the same. A device-backed signer therefore could not be substituted behind the
existing method, so the seam was **introduced** in the same round: `pub trait DeviceSigner` in
`crates/uvo-hide/src/lib.rs`, implemented by today's software `Device`, with the parameter of `sign_tx`,
`sign_mandate` and `Envelope::sign` widened from `&Device` to it. The trait is deliberately narrow — the
public half, a signing operation and a device id — and carries **no key-material accessor**: `Device::seed`
is not part of it, so a device-backed implementor can be non-exportable while the software path keeps
working unchanged. Verification, by contrast, was already behind a trait (`SignatureVerifier` in
`crates/uvo-crypto`, implemented by `HybridVerifier`).

**The seam satisfies no criterion.** It is the socket the chosen platform plugs into, nothing more: no
device-backed implementation exists, and the paragraph below still holds as written.

**A factual correction that matters to the criterion.** The private key material *does* enter this
repository's own code today: `Device` holds the secret in a field and **exports the raw seed**
(`Device::seed`), and the CLI builds a device with `Device::from_seed`. "The key never enters our code" is
false as of 2026-12-13, so the criterion is not satisfied by the existing architecture — it is satisfied
only when a signing path exists from which the key cannot be exported.

**The constraint that shapes the platform choice.** The signature is **hybrid** — Ed25519 *and* ML-DSA-65
under one context — and verification accepts neither half alone. A platform whose keystore can hold only
the classical half therefore cannot satisfy this criterion by itself; whether the hybrid is split across a
device key and a software key, or held whole by one device, is part of the platform decision recorded as
**OWN-5** (`governance/DECISIONS.md`). The decision input for that choice, with the candidates and the
questions each one has to answer, is `docs/status/2026-12-13-own-5-and-own-6-decision-input.md`; the three
possible splits, what each one holds and what it leaves unprotected — including why a split across two
separately-held halves cannot be assembled through the pinned HIDE interface — are worked out in
`docs/status/2026-12-13-hybrid-split-designs.md`.

**The test the criterion asks for sits here — and it is not the one that exists.** The seam's own negative
tests exist now, beside the frozen-vector test at `crates/uvo-hide/tests/uvo_signature_vector.rs`, which
remains the only test that exercises a real hybrid signature through the adapter:
`crates/uvo-hide/tests/signer_abstraction.rs` pins that a signer which is **not** a `Device` can sign every
entry point, and that the hybrid blob carries both halves (neither half alone verifies); and
`crates/uvo-net/tests/signer_seam.rs` pins the same substitution on the envelope path. What neither test
can do is fail on the software-seed path, because there is no device-backed path to prefer: they pin the
**substitution point and the hybrid requirement**, not the criterion. The test the criterion asks for
arrives with the mechanism, and it must assert which implementation produced the signature — and, per the
splits worked out in `docs/status/2026-12-13-hybrid-split-designs.md`, which half the device holds, since a
test that only asks "was the signer not a software seed holder?" would pass while half the criterion was
unmet. The conformance corpus is not a test target: it models a signer as verified and derives a stub id,
so no vector signs.

## Condition (3): an operated key-transparency log — the acceptance criteria

This condition counts as **met** when a log and a witness are **operated** — run as services with an owner
and an availability claim — and **all** of the following hold:

- A **running log** exists with **append-only** semantics: entries can be added and cannot be silently
  removed or rewritten.
- A **co-signing witness** observes the log and **detects a split view** — two different views of the log's
  history cannot both be presented without the disagreement being detectable.
- **Checkpoints are published**, so a verifier can hold a signed head and detect an inconsistent append.
- A **verifier** consumes the log. The repository **already has** the Merkle/checkpoint/witness-cosignature
  *verifiers* in HIDE; it does **not** operate them and does not run the service (`docs/limitations.md`
  "Identity"; `docs/trust-model.md`).

**Nobody operates a log or a witness today.** A log without a witness is a promise, not a proof, and cannot
detect a split view. This repository consumes the verifiers; it runs no transparency service.

## Traceability: each condition, its measured evidence today, and the check that keeps it honest

An auditor's first question is "what is in front of me". This table answers it with a command per row
rather than a claim, and it is the table to re-measure at the start of an engagement. Prepared 2026-12-13;
every "check" column names something a reader can run on this tree.

| Condition | Measured evidence on 2026-12-13 | The check that keeps it honest |
|---|---|---|
| (1) third-party cryptographic audit | **Not commissioned.** The scope, the out-of-scope list, the readiness inputs and the report requirements are written and self-checked: every path and symbol this document names is verified to still exist, so the priced scope cannot quietly describe code that is gone. | `scripts/check-audit-scope-symbols.mjs` (CI job `guards`, the land gate, the pre-push hook and the verifier), with a `--self-test` and a population floor. |
| (2) hardware key protection | **Not met.** Where key material comes into being is enumerated and each site must say why: 8 marked sites in 22 production files. The platform class is decided (**GD-0017**, `docs/decisions/0017-hardware-key-platform.md`); the software seed stays exportable through `Device::seed`; the signer seam and its tests exist and are described under the condition above. | `scripts/check-key-material-sites.mjs` (same four places), whose negative arm was proved with a temporary unmarked call. |
| (3) an operated key-transparency log with a witness | **Not operated.** This repository consumes HIDE's verifiers and runs no transparency service; no witness exists. | no mechanical check exists yet: the condition is closed by an operator, not by a script, and this row is the honest statement of that gap. |

Two further checks keep the *record* of all three from drifting: `scripts/check-decision-records.mjs`
(every `GD-` row names a record file that exists, and every record file is named by a row) and
`scripts/check-owner-rows.mjs` (every open owner decision has a section saying what would close it, and
pointing at the artifact). Both run in the verifier; where each piece runs is written up in
`docs/status/2026-12-13-verification-tooling.md`.

## How the conditions close

- **Condition (1)** closes when **the owner commissions the audit** and **records the engagement** — the
  auditor, the commit audited and the report outcome. The audit is owner-gated; it is not an engineering
  change here.
- **Condition (2)** closes when an **engineering slice** delivers the hardware-key mechanism and the test
  that fails on the software-seed path.
- **Condition (3)** closes when an **operator** runs the log with a witness, publishes checkpoints, and a
  verifier consumes it.
- Each closure that **is** a decision adds a record under `docs/decisions/` and a row to
  `governance/DECISIONS.md` (the GD-00xx log), following the flow in `governance/README.md`.
- Each closure updates `docs/limitations.md` and its **site mirror** at `site/src/content/docs/limitations.mdx`
  with the new state, so the published limitations stay true.

## Ground rules

- **No audit exists.** This document is an engagement package; it is not a report and no auditor has been
  engaged. Nothing here implies that any property has been independently verified.
- **Our own tests imply no guarantee.** The mutation result in `docs/mutation-testing.md` is a statement about
  the **tests** — that no simple edit of this code goes unnoticed — not about correctness. The TLA+ model is
  a bounded model, not a refinement proof. Neither is an audit.
- **Nothing here claims Security Ready.** `governance/LEVELS.md` §7 needs a third-party audit, hardware-held
  keys and machine-checked proofs; the level is **Not met**, and it is not moved by this document. No
  invariant is marked *proven*.
