# UVO — Trust model

This document states the trust assumptions **per profile**. A profile is a
deployment configuration with its own guarantees (the glossary defines it):
each one answers a different question about *who must be honest* for the system
to hold. The same value-object format and the same engine are shared across
profiles; what changes is the trust base.

Exactly **one** profile is built today — the **local single-writer registry**
(the "Genesis profile"). The other three are **specified targets**: they are
described here so that their assumptions are explicit, and marked plainly as
not built. Where a profile is not built, this document says so rather than
describing behaviour the code does not have.

Two columns recur and are worth naming up front:

- **Cryptographically enforced** — the engine or HIDE *refuses* the operation if
  the property is violated. These hold whatever the peers do, because they are
  checked on the local state transition `F(S,T)=S'`.
- **Assumed** — no code checks it; the profile is only as strong as the trusted
  party named. An assumption is not a mitigation (see `docs/threat-model.md`).

---

## The Genesis profile — local single-writer registry (the only one built)

A single process owns one domain's authoritative state and applies transactions
one at a time. There is no network, no consensus and no peer. This is the profile
the reference implementation *is*.

> **Since GD-0023 (2026-12-16, addendum 2026-12-17)** the repository also carries
> a **non-deployed** network prototype: a TCP socket over loopback with the named
> protocol's driver over it, plus one hop of signed discovery and a from-genesis
> log catch-up, run by tests only. It does not change this profile — nothing is
> operated, no peer exists in a deployment, and a message on that wire is a test
> fixture, not a trust relationship. See
> `docs/status/2026-12-16-wire-transport-and-driver.md` for what it measures and
> what it deliberately does not.

### What you must trust

- **The operator (you, on this machine).** The single writer decides the ordering
  of transactions, holds the authoritative `State`, and is the only party that can
  advance it. In this profile the operator is not "trusted not to lie" versus a
  peer — there is no peer to lie to. The assumption is narrower and absolute:
  **the one who runs the engine is the one who owns the truth.**
- **The caller, for two inputs the engine cannot verify:** the **timestamp** (the
  engine has no clock; `Transaction.timestamp` is a field the caller supplies, and
  `valid_from`/`expires_at` are evaluated against it) and the **set of asset
  classes** (`State::register_asset` is a governance act, not a transaction).
- **The operating system and the machine**, for key custody: device and recovery
  seeds are software. There is no TPM, Keystore, Secure Enclave or FIDO2.

### What is cryptographically enforced (holds regardless of who is trusted)

- Every declared signer must carry a **verified hybrid Ed25519 + ML-DSA-65
  signature**; an unverified signer is refused (`RejectionCode::SignatureMissing`).
- The transaction id is the SHA-256 of the canonical body, which **includes
  `domain`, `chain`, the instruction and the nonce** — so a signature covers all
  of it and a transaction for one domain cannot be replayed in another.
- The **domain gate** (`tx.domain == state.domain`), the **spent tombstone** and
  the **applied set** (no double-spend, no transaction replay), the **object-domain
  gate**, and **conservation per asset class** (`total_in == total_out`).
- **Authorization** per input: the owner, or a mandate that `uvo-authority::evaluate`
  allows (deny-by-default; permission, asset, recipient, time window, spending
  limit, and no-amplification for sub-mandates).
- **Issuance** only by the asset's declared issuer; object ids **derived**, never
  chosen.
- **Revoked devices are refused** by the untrusted-device gate (not retroactive).

### What is NOT enforced (assumed or absent)

- **No consensus and no transparency service.** There is no second party, no
  witness and no log; a split view cannot be detected because there is no view to
  split. A "log without a witness is a promise, not a proof."
- **No key↔person binding.** A valid signature proves *a key* signed; there is no
  attestation that an identity belongs to a human. Identity creation is
  **self-authorised** — a first `BindIdentity` is accepted when one of the declared
  devices signed it.
- **No machine-checked proof.** The TLA+ model describes the transition and the
  conflict rule; no invariant is marked *proven*, and the Rust is not proven to
  refine the model.
- **Recovery is delegated to HIDE.** The engine records that an identity update
  arrived through the recovery path; it does not itself verify the offline recovery
  key. The engine checks the device-set update (root preserved, INV-18), not the
  recovery cryptography.
- **No cross-domain finality proof.** Value does not move between domains; the
  mechanism that would authorise it is not built.

### Genesis assumptions, stated plainly

1. **There is exactly one writer.** Its state *is* the truth; there is no
   independent party that can contradict it.
2. **Time is whatever the caller says.** The engine cannot tell a good timestamp
   from a bad one; expiry rules are only as trustworthy as the supplied value.
3. **Keys are software.** A stolen seed — device or recovery — is a stolen
   identity, and the recovery seed is absolute.
4. **The asset-class set is governance.** Who may register a class, and who a
   class declares as its issuer, is decided outside the engine.
5. **The value is `TEST`.** No token, no mainnet, no custody; the profile is a
   laboratory for the state model, not a place to hold value that matters.

---

## The bank / closed deployment (specified, not built)

A permissioned deployment inside one institution: the bank runs the authoritative
state, registers identities and asset classes, and acts as the clock and the
arbiter of recovery. Peers are branches or clients of the same institution.

- **What you must trust:** the institution — as the writer of state, the registrar
  of identities and classes, the source of time, and the holder of the keys that
  operate the log and the witness. If the bank operates its own transparency
  service, you must trust **that operator** and any **witness** it relies on.
- **Cryptographically enforced:** everything the engine enforces in the Genesis
  profile (the same code), plus — *if built* — a state **commitment**
  (`State::commitment`) anchored to a transparency service the bank runs, which is
  what would make the bank's own history auditable rather than merely asserted.
- **Not enforced / not built:** the transparency **service**, the **witness** and
  the **operator** do not exist in this repository — only HIDE's *verifiers* do.
  The clock and recovery trus are the institution's. No HSM integration is built.
- **Residual trust:** the deployment is a **trusted-operator** profile. It is
  stronger than the Genesis profile only if the institution actually runs a
  witnessed log; without a witness it inherits the Genesis "promise, not a proof".

---

## The federated network (not built)

A known, permissioned **validator set** that agrees by consensus, with cross-domain
finality proofs between federation members.

- **What you must trust:** a **BFT assumption** over the validator set (the usual
  `f < n/3`), plus the correctness of the finality rule that authorises value to
  move between domains. Nothing here is Sybil-resistant by cryptography alone; the
  federation is safe because its members are *known and accountable*, not because
  joining is costly.
- **Cryptographically enforced (today):** the same engine invariants and the
  replay binding to `(domain, chain, entrypoint)` inside the transaction id — the
  part of a bridge that stops a valid message being re-used in the wrong domain.
- **Not built:** a **deployed** consensus and network. `spec/registry.json` now
  records UVO-0007, UVO-0008 and UVO-0015 as **`partial`**: a loopback carrier,
  the named protocol's driver over it, one hop of discovery and an in-process
  cross-domain prototype are built — but there is no deployment, no
  inclusion-proof verification and no cross-domain move. Settlement (UVO-0012)
  is only **`partial`**. The replay binding alone does **not**
  defeat the bridge failure class — a forged source-finality message is not a
  replay, and no mechanism here verifies it.
- **Residual trust:** the whole profile rests on the validator set and on a
  finality-proof mechanism that exists only as a prototype (no inclusion-proof
  verification, no cross-domain move). Do not treat a federated
  deployment as available.

---

## The public decentralised network (not built)

An open network: anyone may run a node, anyone may create identities, and the
assumption must hold even against a well-resourced adversary.

- **What you must trust:** **as little as possible is the goal, and today the
  goal is unmet.** Such a profile needs a **Sybil-resistance mechanism** (cost,
  stake or equivalent) and a **consensus rule** safe under open participation;
  neither exists. A public profile therefore currently has no trust base to name —
  which is itself the finding.
- **Cryptographically enforced (today):** only the engine-level guarantees —
  derived object ids, the replay/domain binding, signatures, conservation,
  authorization. These are the *invariant* layer and hold regardless of the
  adversary; they are not a consensus.
- **Not built:** **consensus**, **network**, **Sybil resistance**, **incentives**,
  **transparency gossip**, and **cross-domain finality**. All of these are
  prerequisites, not features.
- **Residual trust:** a public network is **not a supported profile**. State it in
  those words rather than implying the standard is ready for one; the absence of a
  Sybil-resistance and consensus layer is precisely what makes it unsafe, and
  `docs/limitations.md` records that all of it is absent.

---

## Who supplies time, per profile

`Transaction.timestamp` is a **signed field of the transaction**, not a reading:
the engine has no clock, and `tx.timestamp` is the only "now" `F(S,T)=S'` ever
uses (`spec/execution/determinism.md` §3). Who *produces* the stamp is an
adapter decision, and the code names the seam: `uvo_transaction::TimeSource`,
with a `FixedClock` (deterministic, for tests and scenarios) and a `SystemClock`
(the machine's wall clock, UNIX seconds) shipped, and
`Transaction::stamped_with` as the constructor an adapter stamps through. The
engine cannot call a `TimeSource` — it sees only the bytes, and the stamp is
inside them. What each profile then assumes:

| Profile | Who supplies the stamp | Residual risk | Remains OWNER |
|---|---|---|---|
| Local single-writer registry (**built**) | the **caller's adapter** on the operator's machine — a test scenario's `FixedClock`, the CLI's logical counter, a deployment's `SystemClock` | the one writer's clock *is* the domain's time: a wrong or hostile stamp is indistinguishable from a correct one; a *changed* stamp is refused (it is inside the id), a *chosen* one is not detectable | which clock the operator's adapter trusts (system clock, a logical counter, a signed time service) and the acceptable skew |
| Bank / closed (specified, **not built**) | the **institution's node**, as it supplies ordering and registration | clock manipulation by the institution is undetectable to its peers — consistent with a profile that already trusts the institution; branch "now" disagreement surfaces as validity windows, not consensus | whether the institution's clock is an audit obligation (a stamped, witnessed time service) and the skew acceptable between branches |
| Federated (not built) | each **operator's node** stamps its own submissions; nothing supplies a network-wide time | stamps are per-submitter and may lie in any direction, so correctness must not depend on them (ordering comes from the consensus rule, not the stamp) | whether consensus imposes a bounded validity window (a median-time rule or similar), and who is accountable for a wrong node clock |
| Public decentralised (not built) | **nobody can be named**: any submitter stamps its own transaction from any clock | any acceptance rule that reads the stamp as truth (expiry, deadlines) is gameable by whoever picks their own "now" | whether a public profile requires a time oracle or a median-time rule, and whether the stamp is advisory or authoritative |

Across all four, what is cryptographically enforced is that the stamp is
**immutable once signed** — it is hashed into the transaction id, so a
transaction cannot be re-timed without invalidating its signature (INV-10,
INV-12). What is never enforced, in any profile, is that the stamp is *true*.
The choice of clock authority per profile is the owner's; the code provides the
seam, not the policy.

---

## Summary

| Profile | Trust base | Enforced today by code | Status |
|---|---|---|---|
| Local single-writer registry | the one operator, the caller's clock, the asset-class registrar | the full engine + HIDE signatures, signatures-forgery post-quantum | **built** |
| Bank / closed | the institution (writer, registrar, clock, log operator, witness) | engine + (a commitment, if the institution runs a witnessed log) | specified, **not built** |
| Federated | a known validator set under `f < n/3`, plus a finality rule | engine + the replay binding | **not built** |
| Public decentralised | an open set with Sybil resistance — none exists to name | engine only (the invariant layer) | **not built** |

The one sentence that matters: **in every profile the cryptographic layer enforces
the same engine invariants, and every profile above the local one additionally
assumes a trusted party or an unbuilt mechanism.** The local single-writer registry
is honest about what it is — one writer, a caller-supplied clock, software keys,
and `TEST` value — and the profiles above it are specifications, not deployments.
