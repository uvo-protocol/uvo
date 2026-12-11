# Limitations — what is asserted but not demonstrated

This file is part of the specification surface. A limitation that is written
down here is understood and accepted; one that is missing is a defect. Nothing
below is a "TODO" — these are facts about the current state.

## Cryptography

- **No third-party audit.** Neither this code nor HIDE (which provides identity
  and the hybrid Ed25519 + ML-DSA-65 signature) has been audited. The upstream
  Rust crates (`ml-dsa`, `hpke`, `ed25519-dalek`, RustCrypto) are themselves
  unaudited at the time of writing.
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
  Secure Enclave or FIDO2 integration. A stolen seed is a stolen identity.
- **No forward secrecy by ratchet.** HIDE's forward secrecy is by *erasure* only.
- **Group messaging is not post-quantum** (HIDE's `hide-mls` uses X25519) and is
  Rust-only. UVO does not use it in the Genesis phase.

## Identity

- **A signature proves a key signed, not that a person did.** There is no
  key-to-person binding and no attestation that an identity belongs to a human.
- **No key-transparency *service*.** The Merkle/checkpoint/witness-cosignature
  *verifiers* exist in HIDE, but **nobody operates a log or a witness**. A log
  without a witness is a promise, not a proof, and cannot detect a split view.
  UVO consumes the verifiers; it does not run the service.
- **Recovery authority is delegated to HIDE.** The economic engine records that
  an identity update arrived through the recovery path, but it does not itself
  verify the offline recovery key — that verification is HIDE's. A profile that
  requires the engine to check recovery cryptographically is not implemented.

## Consensus, network, settlement

- **No consensus.** There is no conflict resolution between peers; the reference
  implementation is a single-writer local engine.
- **No network.** No P2P transport, no discovery, no synchronisation, no
  partition protection. `apps/uvo-node` is a local, unauthenticated wrapper over
  the CLI — a service that binds loopback HTTP, **not** a network node (see
  `apps/uvo-node/README.md`).
- **No cross-domain finality proofs.** The interoperability specification
  describes per-domain finality and cross-domain duplication prevention, and the
  replay binding to `(domain, chain, entrypoint)` **is** implemented (the domain
  and chain are fields 1 and 2 of the hashed transaction body, the instruction is
  the body in field 5; `Transaction::id`, `crates/uvo-transaction/src/lib.rs`).
  The finality *proof* between two independent domains is **not** implemented:
  there is no per-domain finality proof, no duplication guard keyed by source
  object id and no cross-domain move instruction (UVO-0015).
- **Atomic local exchange is built; escrow and conditional transfer are not.**
  Two independent principals can swap value atomically **inside one domain**
  (`EXCHANGE`/`SWAP`, `TxBody::Exchange`, kind 10, GD-0006;
  `crates/uvo-execution/src/lib.rs` `apply_exchange`): both legs commit together
  or the whole transition is refused (INV-06). There is still **no escrow** as a
  first-class flow, **no conditional transfer** and no dispute flow. Pure custody
  is expressible with `Lock`/`Unlock`, but a **conditional** settlement a
  counterparty can rely on is not: it needs a machine-checkable finality rule the
  counterparty verifies without trusting the operator (UVO-0012 SR-11), which
  does not exist (UVO-0015).
- **No settlement into external rails.** There is no bridge to a banking rail or
  another chain and no ISO 20022 mapping in code (UVO-0012 SR-12); ISO 20022 is
  noted only as the settlement-domain vocabulary a future profile could map to.
- **No compute market, no order book, no dispute flow.**

## Economic engine

- **The engine implements sixteen instructions** — `Issue`, `Transfer`, `Delegate`,
  `RevokeMandate`, `BindIdentity`, `Lock`, `Unlock`, `Burn`, `Consume` (GD-0004),
  `Redeem` (GD-0005), `Exchange` (GD-0006), `Lease` (GD-0007), `Pledge`
  (GD-0008), `Lend` (GD-0009), `Attest` (GD-0010) and `Prove` (GD-0011).
  `SETTLE` remains specified, not built.
- **Split and merge are expressed as multi-input/multi-output transfers**, not as
  separate instructions.
- **Mandate evaluation in the engine is single-hop; a full-chain verifier is
  available separately.** `apply` checks a sub-mandate against its **direct**
  parent for no-amplification. A caller that holds the whole chain can verify it
  to the root principal with `uvo-authority::verify_delegation_chain` (no
  amplification at any hop, expiry checked at every hop, a bounded depth); the
  engine itself does not walk the chain in the Genesis phase.
- **No time source.** `timestamp` is a field of the transaction, supplied by the
  caller. The engine has no clock; choosing a trustworthy time is the caller's
  problem and is not solved here.
- **The identity "creation" bind is self-authorised** (as HIDE's `Create` is).
  A first `BindIdentity` for an unknown identity is accepted when one of the
  declared devices signed it; there is no external attestation of that first
  claim.

## Verification

- **No machine-checked proof.** `formal/tla/` models the transition function and
  the conflict rule; it does not prove the Rust refines the model. No invariant
  is marked *proven*.
- **Property and fuzz testing are shallow relative to a production system.** The
  property suite covers the codec (round-trip, single-byte mutation, agreement of
  the two decoders); the fuzz targets cover the parser and the scenario engine at
  a bounded run count. Neither replaces an audit.
- **Mutation testing covers the workspace and the three out-of-workspace
  surfaces, at 100 %.** A `cargo mutants` run over `.cargo/mutants.toml` reports
  **no survivors out of 1029 mutants generated across the 16 workspace files**
  (924 caught, 105 unviable -- the tool's "replace the body with `Default`"
  mutator applied where the return type has no `Default`), and the three surfaces
  that are their own cargo workspaces likewise report none:
  `benchmarks` (82), `sdk/wasm` (57) and `fuzz` (10)
  (`node scripts/check-mutants-surfaces.mjs`). The gates are blocking in CI
  (`docs/mutation-testing.md`). Every excluded mutant is *provably equivalent* --
  OR/XOR over disjoint bit fields (six mutants across two encoders) and a function
  returning the constant `1` -- and each carries its proof in the owning config. This is a statement about
  the **tests**, not about correctness: it says no simple edit of this code goes
  unnoticed, not that the code has no bugs. Every `tests/` file sits outside the
  scope by design: those are the oracles, and mutating them would prove nothing
  about the code they check.
- **The independent implementations cover the deterministic core and the codec**,
  not cryptography. Three independent implementations (JavaScript, Go, Python)
  plus three SDK harnesses reproduce every economic and encoding vector; signature
  validity is modelled (a signer is "verified" unless marked otherwise), because
  re-implementing ML-DSA-65 is out of scope for a conformance reference.

## Legal and naming

- **The name "UVO" is provisional.** It collides with an automotive mark. Legal
  clearance in Nice classes 9/36/42 is the owner's decision and is not obtained.
- **No token, no mainnet, no custody.** The Genesis phase deliberately launches
  none of these. Any monetary asset and its EU regulatory perimeter (**MiCA**,
  Regulation (EU) 2023/1114) is an owner decision, not an engineering default;
  **the classification is per-unit**, and being a specification does not place
  units built on it outside ART/EMT/other (UVO-0011 §2.7; the MiCA EUR-Lex text was
  not fetched, so no article number is quoted).

## What is demonstrated

For balance, the things that **are** demonstrated by a command:

- the codec produces one canonical byte string per value (RFC 8949 §4.2.1 plus
  UVO's own §4.2.2 choices, UVO-0002 §4.7) and refuses non-canonical input;
- the engine is deterministic and conserves quantity;
- the Genesis scenario runs end to end with real hybrid signatures and prints
  `660 + 300 + 40 = 1000`;
- three independent implementations (JavaScript, Go, Python) plus three SDK
  harnesses agree on every frozen vector
  (`node conformance/harness/run.mjs --require-complete`);
- the economic simulator runs deterministically
  (`cargo run -p uvo-cli -- simulate --scenario genesis`, `crates/uvo-sim`), and
  the accounting projection balances (`cargo test -p uvo-accounting`,
  `crates/uvo-accounting`);
