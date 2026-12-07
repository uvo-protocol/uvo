# UVO — Master Plan (consolidated)

Sources: the concept conversation (`../research/provenance/chatgpt-transcript-predictia-criptomonedelor-2026-12-07.md`)
+ the five research reports in `../research/`. Where the concept and the research disagree,
**the research wins** (it is VERIFIED against the real trees).

---

## 0. Goal & Done-means

**Goal.** Stand up UVO as an independent, open-source, implementation-neutral protocol,
starting with the **UVO Genesis experiment**: a local, deterministic economic engine where
HIDE identities own and transfer value objects, with double-spend prevention, scoped AI
mandates, revocation, recovery and quantity conservation — all proven by tests + conformance
vectors, with at least one **independent** implementation agreeing on the same vectors.

**Done means (each provable by a command):**
1. `E:\gh\uvo` is a conformant `@codwen/standard` project: `codwen check --root .` exits 0
   (only consciously-deferred facets warn) and passes `validate` + `init` + `track init`.
2. `cargo test --workspace` is green; property tests fail on **any** single-byte mutation of
   the canonical encoding.
3. The **20 UVO invariants** (INV-01…INV-20) are each backed by a positive test, a negative
   test, and a written status (proven / tested / TODO).
4. Frozen **acceptance AND rejection conformance vectors** exist under `conformance/`, and a
   **second, independent** (non-`uvo-*`) implementation reproduces them
   (`node conformance/harness/run.mjs --require-complete`).
5. The Genesis scenario runs end-to-end from the CLI: emit → transfer → double-spend
   rejected → revoke device → revoked device cannot spend → recover identity → ownership
   preserved → delegate ≤N to an agent → conservation holds (sum == 1000).
6. A public `docs/limitations.md` states, out loud, everything that is *not* proven
   (unaudited crypto, no operated transparency log, no consensus, no key↔person binding).
7. The cross-repo documentation/decisions in `../cross-repo-docs/` are landed and committed
   in HIDE, axiom, standard and codai (see the landing manifest).

---

## 1. What UVO is (and is not)

UVO = **Universal Value Object**: a standard for a value *object* and its authorized,
verifiable **state transitions**, plus an economic instruction set, domains, settlement and
agent mandates. It is **not** "a faster blockchain" and **not** a currency.

The concept's equation `E = (e, v, r, a, t, p, c)` (event, value, rights, authority, time,
policy, context) is the seed of the economic instruction model; keep it as a slogan, not a
formal definition until the math is written.

---

## 2. The architecture decision (locked)

**Separate the STANDARD from the INFRASTRUCTURE.** UVO is layered so each layer evolves
independently and a local ledger needs only a few layers:

| Layer | Responsibility | Genesis needs it? |
|---|---|---|
| UVO Object | the value object + ontology | YES |
| UVO State | the authoritative state of objects | YES |
| UVO Transition | authorized state changes | YES |
| UVO Ledger | recording states | YES (local) |
| UVO Consensus | conflict resolution | NO (local only) |
| UVO Network | node communication | NO |
| UVO Settlement | economic finality | partial (local) |
| UVO Markets | negotiation/exchange | NO |

**Owned vs shared objects (from the research, MUST be decided, not implied).** Sui's defining
result: *owned* objects need no global consensus and execute in parallel; *shared* objects do.
UVO must state per object class which transitions require ordering. This single choice
determines the whole performance and threat profile. Write it in `spec/…/objects.md`.

**No mandatory blockchain:** UVO runs on a local registry, inside a bank, in a federated
network, or in a public decentralised network — same object format, different guarantees.

---

## 3. Identity = HIDE (locked), with an explicit boundary

UVO **must not** reimplement crypto. It consumes HIDE. The exact reusable surface and the
exact gaps are in `../research/hide-inventory.md`. Summary:

**Reuse verbatim (Rust crates, public API):**
- `hide-identity` — hash-linked signed identity log with `create/enrol/revoke/recover/verify`,
  `root()` (stable 32-byte identity id), `Membership`, `RecoveryBinding`/`EpochBinding`.
- `hide-sign` — hybrid **Ed25519 + ML-DSA-65** signatures (both halves required);
  challenge–response; `sign_application` refuses `HIDE/`-prefixed contexts.
- `hide-crypto` + `hide-object` — X-Wing (X25519+ML-KEM-768) KEK wrap, ChaCha20-Poly1305,
  HKDF-SHA256, chunked container.
- `hide-transparency` — RFC 6962 proofs + C2SP signed-note checkpoints + witness cosignature
  **verification** (verifiers only).
- `hide-format` — deterministic CBOR (RFC 8949 §4.2), canonicality-checked.
- `hide-ffi` + `sdk/*` — 36-function C ABI + 9 language SDKs (TS via koffi, Python ctypes,
  WASM, Go, Java, Ruby, PHP, .NET).

**Boundaries UVO MUST NOT assume are solved (build them yourself):**
1. **No authorization / capability / mandate / spending model exists at all.** HIDE answers
   only "which device of this identity is trusted *now*". Every grant, scope, limit and
   mandate is new.
2. **No transparency SERVICE / operator / witness / gossip.** The Merkle/proof code exists;
   the running service does not. A "log without a witness is a promise, not a proof."
3. **No key↔person binding.** A valid signature proves a *key* signed.
4. **Group messaging is not post-quantum and is Rust-only** (no FFI/WASM).
5. **No hardware key protection, no ratchet, no anti-rollback.** Forward secrecy is by
   *erasure only*.
6. **Unaudited, pre-1.0, RC wire format.** Pin `0.10.0` exactly; APIs marked "evolving".
7. Version lives in **23 files / 7 ecosystems** — a vendoring/upgrade cost.

---

## 4. The 20 invariants (the real spec)

Each is a property to *prove or test*, not a feature:

| ID | Property |
|---|---|
| INV-01 | Quantity conservation per asset class |
| INV-02 | No double-spend of finalized objects |
| INV-03 | Every operation is authorized |
| INV-04 | No unauthorized issuance |
| INV-05 | Deterministic execution (`F(S,T)=S'`) |
| INV-06 | Atomicity of local transactions |
| INV-07 | History integrity (hash-linked) |
| INV-08 | Revocations are respected |
| INV-09 | Delegation limits are respected |
| INV-10 | Economic domains are separated |
| INV-11 | No unauthorized negative balances |
| INV-12 | No reuse of finalized transactions |
| INV-13 | Locks/encumbrances respected |
| INV-14 | Assets of different issuers are distinct |
| INV-15 | Binary representation compatibility |
| INV-16 | Expiry conditions respected |
| INV-17 | No privilege amplification via delegation |
| INV-18 | Identity continuity across authorized recovery |
| INV-19 | Accounting obligations conserved (`Assets = Liabilities + Equity`) |
| INV-20 | Cross-domain asset migration consistency |

The math seed: state `S=(E,O,A,R,L,P,H)`; transaction `T:S→S'`; accepted only if
`Valid(S,T)=true`. Quantity law: `Q_out = Q_in + I − B`.

---

## 5. What to build, in order (dependency order, not calendar)

The concept lists 21 stages. Mapped to *verifiable exit criteria*:

- **G0 Project genesis** → public repo, licences, governance docs, Codwen Standard conformant.
- **G1 Scientific foundation** → formal state model + invariants + threat model + trust model.
- **G2 Protocol core** → Rust types, exact identifiers/quantities, canonical CBOR, asset
  classes, input validation + binary vectors.
- **G3 Identity (HIDE integration)** → HIDE adapter, hybrid signatures, authority policies,
  revocation + recovery wired into the economic state.
- **G4 Economic engine (local)** → issue, transfer, split, merge, atomic ops, ownership
  policies, **mandates + budgets**.
- **G5 State infrastructure** → persistent local registry, provenance graph, state
  commitments, snapshots, restore, audit of history.
- **G6 Formal validation** → formal verification of transitions, property tests, fuzz,
  **an independent minimal implementation**, adversarial tests.
- **G7 Network foundation** → node identities, authenticated P2P, discovery, sync, partition
  protection. *(Bring in consensus only AFTER G1–G6 are solid.)*
- **G8+** → domains, interop/settlement, autonomous-AI economy, monetary lab, public testnet,
  UVO 1.0.

**The single decisive first experiment = Genesis.** Scenario (exact numbers):
emitter issues 1 000 TEST units → Alice holds them → Alice sends 300 to Bob → a revoked
device tries to spend and is rejected → Alice delegates "max 50" to an AI agent → the agent
pays a compute provider 40 → Bob tries to spend the same object twice → rejected →
Alice recovers identity on a new device → ownership preserved → final conservation
`Alice 660 + Bob 300 + Provider 40 = 1000`.

---

## 6. The economic instruction set (seed)

Declarative, restricted — **not** arbitrary code. `CREATE, ISSUE, MOVE, SPLIT, MERGE, SWAP,
RESERVE, LEASE, LEND, PLEDGE, DELEGATE, REVOKE, PROVE, CONSUME, SETTLE, BURN`.
A first cut of non-normative op names from the concept: `ISSUE, TRANSFER, SPLIT, MERGE, LOCK,
UNLOCK, EXCHANGE, DELEGATE, REVOKE, CONSUME, REDEEM, BURN, ATTEST, ENCUMBER, SETTLE`.
Reconcile the two lists into one registry (`spec/…/instructions.md`) before coding.

---

## 7. Mandates for AI agents (locked requirement)

Every AI action is an **Economic Mandate**: `{principal, delegate, permissions,
spendingLimits, allowedAssets, allowedRecipients, validFrom, expiresAt, nonce, domainId,
delegatable, signature}`. The protocol — **never the model** — enforces the limits. This
is UVO-A08 ("AI is not an implicit authority") made mechanical. Prior art to profile:
Google AP2, Coinbase x402, ERC-4337 session keys / `validAfter`/`validUntil`.

---

## 8. Security & threats (must be written down + tested)

Threat register: key theft, double-spend, **replay across domains** (bind signatures to
`(domain, chain, entrypoint)`), malicious validators, Sybil, fraudulent issuance, external
false evidence, compromised agent, quantum attack, supply-chain, governance capture.
**Cross-domain exchange is where every bridge dies** (Ronin $625M, Poly $611M, BNB $586M,
Wormhole $326M…). UVO-0012/UVO-0015 must specify per-domain finality proofs + cross-domain
duplication prevention.

---

## 9. Verification discipline (match or exceed HIDE)

- **proptest** property tests; a test named for a property must **fail when the property
  breaks** (mutation-check it).
- **cargo-fuzz** targets; a mutation of the canonical parser must break decryption/verification.
- **Differential testing** Rust ↔ independent implementation on every vector.
- **TLA+/TLC** (or Apalache) model of the transition + conflict resolution.
- **Kani** for the byte-level parser and canonical encoding.
- `unsafe_code = "forbid"` in every crate except the FFI crate.
- **Frozen acceptance AND rejection vectors.**
- **State out loud what is NOT proven.** "Unaudited" must be said.

---

## 10. Standards & prior art to cite (from web research)

NIST **FIPS 203 / 204 / 205** (all final, 13 Aug 2024); hybrid PQC (X-Wing, X25519MLKEM768);
**RFC 8949** §4.2 deterministic CBOR + **RFC 8610** CDDL; **W3C DID Core** (REC 19 Jul 2022),
**VC 2.0** (REC 15 May 2025); **Interledger/ILPv4** (does NOT enforce per-packet finality);
**Sui** object model; **Corda**; **AP2** (16 Sep 2025), **x402**, **ERC-4337**; **MiCA
Reg (EU) 2023/1114** + **TFR Reg (EU) 2023/1113** (EU regulatory perimeter — a governance
input, decide with counsel before designing any token).

---

## 11. Definition of Done (levels)

Concept Ready → Specification Ready → Prototype Ready → Research Ready → Distributed Ready →
Interoperability Ready → Security Ready → Economic Ready → Legal Ready → Production Ready →
**Standard Ready (UVO exists without DEZUX)**. Levels are granted **per profile**; a local
registry can be stable before a public network.

**Launch gate:** ≥ **two independent implementations** that accept the same valid vectors,
reject the same invalid vectors, and produce identical results for the same transitions.
