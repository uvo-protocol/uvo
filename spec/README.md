# UVO specifications

The normative documents. A specification that contradicts
`docs/invariants-status.md` is wrong; the invariants decide.

| Doc | File | Subject | Status | Build |
|---|---|---|---|---|
| UVO-0000 | `foundations/00-vision.md` | Vision, scope, what UVO is and is not | specified | n/a |
| UVO-0001 | `foundations/01-value-model.md` | The value model `E = (e,v,r,a,t,p,c)` and the value object | specified | implemented |
| UVO-0001b | `foundations/02-state-and-invariants.md` | The state `S`, the transition `T`, `Valid(S,T)`, the 20 invariants | specified | implemented |
| UVO-0002 | `value/binary.md` | Canonical binary: deterministic CBOR profile, forbidden encodings, sizes | implemented | implemented |
| UVO-0006 | `value/objects.md` | Object identity, the owned-vs-shared decision, rights and encumbrance | implemented | implemented |
| UVO-0003 | `identity/identity-and-ownership.md` | Identity and ownership: identity, not device, owns value | implemented | implemented |
| UVO-0004 | `identity/hide-profile.md` | The HIDE integration profile: crate list, pin 0.10.0, the boundary | implemented | implemented |
| UVO-0009 | `identity/mandates.md` | AI mandates: fields, scoping, expiry, revocation, comparison to AP2/4337 | implemented | implemented |
| UVO-0005 | `execution/instructions.md` | The economic instruction set (one registry) | implemented | implemented |
| UVO-0005b | `execution/determinism.md` | `F(S,T)=S'`, no float, no external reads, time as a field | implemented | implemented |
| UVO-0007 | `consensus/finality.md` | Finality and conflict resolution (local finality built; a bounded consensus driver now runs over loopback) | specified | partial |
| UVO-0010 | `consensus/domains.md` | Economic domains and separation | implemented | implemented |
| UVO-0008 | `consensus/network.md` | Network foundation (specified; a loopback carrier and the protocol driver are built; no discovery, no deployment) | specified | partial |
| UVO-0012 | `interoperability/settlement.md` | Atomic exchange, settlement, replay binding | specified | partial |
| UVO-0015 | `interoperability/cross-domain-finality.md` | Per-domain finality proofs, cross-domain duplication prevention | specified | partial |
| UVO-0011 | `economy/monetary-models.md` | Monetary models (no policy chosen) | specified | not built |
| UVO-0018 | `economy/simulation.md` | Economic simulation | specified | implemented |
| UVO-0018b | `economy/accounting.md` | Accounting profile `Assets = Liabilities + Equity` | specified | implemented |
| UVO-0019 | `registry.json` | The specification registry (id, title, status) | implemented | implemented |

There are **two independent axes** (`docs/decisions/0003-registry-status-axes.md`):

- **Status** — *document maturity*: `draft` (written, not yet ratified),
	`specified` (normative text complete), `implemented` (normative text complete
	**and** code exists with a covering test).
- **Build** — *implementation state*: `implemented`, `partial`, `not built`, or
	`n/a` for a document with no code subject.

A document can be `specified` while its build is `partial` or `not built`: the
network layer (UVO-0008) and cross-domain finality (UVO-0015) are `partial` — a
loopback carrier, the named protocol's driver and one hop of discovery are built,
with no deployment — and the monetary model (UVO-0011) is `not built` (no policy
chosen). The **Specification-Ready** level
(`../governance/LEVELS.md`) requires every **Status** to be at least `specified`;
it is checked by `node scripts/check-spec-status.mjs`.

## Reading order for an implementer

1. `foundations/01-value-model.md` and `foundations/02-state-and-invariants.md`.
2. `value/binary.md` — you cannot interoperate without byte-exact agreement.
3. `value/objects.md`, `identity/identity-and-ownership.md`, `identity/hide-profile.md`.
4. `execution/instructions.md` and `execution/determinism.md`.
5. `identity/mandates.md`.
6. `../conformance/README.md` — the exact id derivations and vector formats.
