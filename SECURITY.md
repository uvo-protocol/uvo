# Security policy

## Reporting a vulnerability

Email **uvo-security@codai.ro** with a description, the affected component and a
reproduction if you have one. Please do not open a public issue for a security
report. We aim to acknowledge within 72 hours.

## Status of this software — read this first

UVO is **experimental and unaudited**. It is a research-phase standard with a
reference implementation, not a production system. Specifically:

- **No third-party audit has been performed** on this code or on HIDE, the
  identity/crypto layer it consumes.
- The cryptographic primitives are implemented by upstream crates
  (`ml-dsa`, `hpke`, `ed25519-dalek`, RustCrypto) which are themselves
  **unaudited** at the time of writing.
- **No transparency service is operated.** The Merkle/checkpoint *verifier*
  exists in HIDE; no log, witness or gossip network is run, so a log without a
  witness is a promise, not a proof.
- **No consensus or network is implemented.** The Genesis reference is a local,
  deterministic engine.
- **A valid signature proves a key signed, not that a person did.** There is no
  key-to-person binding.

See `docs/limitations.md` for the complete list. Do not use UVO for value that
matters until the items there are resolved.

## What this version does protect against

Within the Genesis scope, the engine refuses: double-spends, transfers that do
not conserve quantity per asset class, operations without an authenticated
authority, spends by revoked devices, mandate limits exceeded, unauthorised
issuance, replay of an applied transaction, and use of a locked object. Each is
enforced by a named test.
