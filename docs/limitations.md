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
- **One suite.** Only signature suite 1 (hybrid Ed25519 + ML-DSA-65) exists. The
  registry supports adding a suite id, but there is no second suite to migrate
  to, so agility is a design property, not a demonstrated migration.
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
  partition protection. `apps/uvo-node` is not implemented in this phase.
- **No cross-domain finality proofs.** The interoperability specification
  describes per-domain finality and cross-domain duplication prevention, and the
  replay binding to `(domain, chain, entrypoint)` **is** implemented (the domain
  and chain are inside the hashed transaction body). The finality *proof* between
  two independent domains is **not** implemented.
- **No compute market, no order book, no escrow/dispute flow.**

## Economic engine

- **`BURN` and `CONSUME` are not implemented.** The instruction registry lists
  them; the engine implements `Issue`, `Transfer`, `Delegate`, `RevokeMandate`,
  `BindIdentity`, `Lock`, `Unlock`. The others are specified, not built.
- **Split and merge are expressed as multi-input/multi-output transfers**, not as
  separate instructions.
- **Mandate evaluation is single-hop.** A sub-mandate is checked against its
  direct parent for no-amplification; chains longer than two are not enumerated.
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
- **Mutation testing covers the library crates and the CLI, at 100 %.** A
  `cargo mutants` run over `.cargo/mutants.toml` reports **no survivors out of
  643 mutants generated across 14 files** (573 caught, 70 unviable -- the tool's
  "replace the body with `Default`" mutator applied where the return type has no
  `Default`), and the gate is blocking in CI (`docs/mutation-testing.md`). Three
  mutants are excluded as *provably equivalent* (OR vs XOR over disjoint bit
  fields, and a function that returns the constant `1`), each with its proof
  recorded in the config. This is a statement about the **tests**, not about
  correctness: it says no simple edit of this code goes unnoticed, not that the
  code has no bugs. Four surfaces sit outside the gate, all outside the cargo
  workspace by design, and each is **measured** rather than assumed:
  `benchmarks/src/main.rs` (**77** mutants; a standalone measurement harness whose
  own header says it is not a protocol guarantee), `sdk/wasm/src/lib.rs`
  (**57** mutants; the wasm32 target, excluded in the root `Cargo.toml`), and
  `fuzz/fuzz_targets/*.rs` (**19** mutants; its own nightly workspace) -- plus
  every `tests/` file, which are the oracles and must not be mutated for the
  score to mean anything. Gating the first three needs a per-crate config and a
  separate run each; that is a further programme, not a config edit.
- **The independent implementation covers the deterministic core and the codec**,
  not cryptography. It reproduces every economic and encoding vector; signature
  validity is modelled (a signer is "verified" unless marked otherwise), because
  re-implementing ML-DSA-65 is out of scope for a conformance reference.

## Legal and naming

- **The name "UVO" is provisional.** It collides with an automotive mark. Legal
  clearance in Nice classes 9/36/42 is the owner's decision and is not obtained.
- **No token, no mainnet, no custody.** The Genesis phase deliberately launches
  none of these. Any monetary asset and its EU regulatory perimeter (MiCA) is an
  owner decision, not an engineering default.

## What is demonstrated

For balance, the things that **are** demonstrated by a command:

- the codec produces one canonical encoding and refuses non-canonical input;
- the engine is deterministic and conserves quantity;
- the Genesis scenario runs end to end with real hybrid signatures and prints
  `660 + 300 + 40 = 1000`;
- two independent implementations agree on every frozen vector
  (`node conformance/harness/run.mjs --require-complete`).
