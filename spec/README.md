# UVO specifications

The normative documents. A specification that contradicts
`docs/invariants-status.md` is wrong; the invariants decide.

| Doc | File | Subject | State |
|---|---|---|---|
| UVO-0000 | `foundations/00-vision.md` | Vision, scope, what UVO is and is not | draft |
| UVO-0001 | `foundations/01-value-model.md` | The value model `E = (e,v,r,a,t,p,c)` and the value object | draft |
| UVO-0001b | `foundations/02-state-and-invariants.md` | The state `S`, the transition `T`, `Valid(S,T)`, the 20 invariants | draft |
| UVO-0002 | `value/binary.md` | Canonical binary: deterministic CBOR profile, forbidden encodings, sizes | implemented |
| UVO-0006 | `value/objects.md` | Object identity, the owned-vs-shared decision, rights and encumbrance | implemented |
| UVO-0003 | `identity/identity-and-ownership.md` | Identity and ownership: identity, not device, owns value | implemented |
| UVO-0004 | `identity/hide-profile.md` | The HIDE integration profile: crate list, pin 0.10.0, the boundary | implemented |
| UVO-0009 | `identity/mandates.md` | AI mandates: fields, scoping, expiry, revocation, comparison to AP2/4337 | implemented |
| UVO-0005 | `execution/instructions.md` | The economic instruction set (one registry) | implemented |
| UVO-0005b | `execution/determinism.md` | `F(S,T)=S'`, no float, no external reads, time as a field | implemented |
| UVO-0007 | `consensus/finality.md` | Finality and conflict resolution (not built in Genesis) | specified |
| UVO-0010 | `consensus/domains.md` | Economic domains and separation | implemented |
| UVO-0008 | `consensus/network.md` | Network foundation (research note; not built) | not built |
| UVO-0012 | `interoperability/settlement.md` | Atomic exchange, settlement, replay binding | partial |
| UVO-0015 | `interoperability/cross-domain-finality.md` | Per-domain finality proofs, cross-domain duplication prevention | not built |
| UVO-0011 | `economy/monetary-models.md` | Monetary models (no policy chosen) | draft |
| UVO-0018 | `economy/simulation.md` | Economic simulation | not built |
| UVO-0018b | `economy/accounting.md` | Accounting profile `Assets = Liabilities + Equity` | draft |
| UVO-0019 | `registry.json` | The specification registry (id, title, status) | implemented |

"implemented" means code exists and a test covers it. "specified" means the
document is written and the behaviour is not built. "draft" means the document
is written but not yet ratified. "not built" means the document describes a
future component and no code exists.

## Reading order for an implementer

1. `foundations/01-value-model.md` and `foundations/02-state-and-invariants.md`.
2. `value/binary.md` — you cannot interoperate without byte-exact agreement.
3. `value/objects.md`, `identity/identity-and-ownership.md`, `identity/hide-profile.md`.
4. `execution/instructions.md` and `execution/determinism.md`.
5. `identity/mandates.md`.
6. `../conformance/README.md` — the exact id derivations and vector formats.
