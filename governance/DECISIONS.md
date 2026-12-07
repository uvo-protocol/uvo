# Decision log

The record of every decision taken for UVO, and the decisions that are still the
owner's to make. `../GOVERNANCE.md` states the rules; `README.md` in this
directory states how a normative change is made. A **normative** change adds a
full decision record under `docs/decisions/` (which does not exist yet) and a row
here; this file is the log of decisions already taken, not the record of any one
change.

Dates are the date of the research synthesis and the build, **2026-12-07**. D1–D10
are taken from `docs/01-research-synthesis.md` §6; the rationale is the one
recorded there.

## Decisions taken

| ID | Date | Title | Decision | Rationale | Status |
|---|---|---|---|---|---|
| D1 | 2026-12-07 | Build home and crypto boundary | Build at `E:\gh\uvo`; reuse HIDE; do not fork it | Crypto is not UVO's job. | accepted |
| D2 | 2026-12-07 | Genesis scope | Genesis = a local, deterministic engine only | Prove the state model before consensus. | accepted |
| D3 | 2026-12-07 | Canonical encoding | Deterministic CBOR (RFC 8949 §4.2.1), pinned and fuzzed | Signatures need byte-exact agreement. | accepted |
| D4 | 2026-12-07 | Authority model | Every authority (human or AI) is a signed, scoped, revocable mandate | Makes "AI is not an implicit authority" mechanical. | accepted |
| D5 | 2026-12-07 | Object classes | Owned-vs-shared object classes are written before coding | It sets the whole performance and threat profile. | accepted |
| D6 | 2026-12-07 | Cross-domain safety | Cross-domain finality proofs and replay binding to `(domain, chain, entrypoint)` are P0 | Bridges are where value dies. | accepted |
| D7 | 2026-12-07 | Independence gate | At least two independent implementations before 1.0 | A single-implementation standard is not a standard. | accepted |
| D8 | 2026-12-07 | Naming | "UVO" stays provisional until legal clearance | It collides with the Kia automotive mark in Nice classes 9/36/42. | accepted |
| D9 | 2026-12-07 | No value launch | No token, no mainnet, no custody in the Genesis phase | Legal and safety. | accepted |
| D10 | 2026-12-07 | Ownership | Codwen adopts UVO as its first ecosystem, never owns it | Independence is the point. | accepted |

## Open owner decisions

These are not an agent's call. They are recorded here so they stay visible; each
remains `open — owner` until the owner decides, at which point it moves into
"Decisions taken" (with a decision record under `docs/decisions/` when it is
normative).

| ID | Date | Title | Question | Why it is the owner's | Status |
|---|---|---|---|---|---|
| OWN-1 | 2026-12-07 | Trademark | Coexist with the Kia mark in Nice classes 9/36/42, or rename? | Legal clearance and the brand decision are the owner's. | open — owner |
| OWN-2 | 2026-12-07 | Domains | Which domains to register, and which defensive registrations? | A naming and spend decision the owner controls. | open — owner |
| OWN-3 | 2026-12-07 | Token / MiCA | Any native asset at all, and under which EU regulatory perimeter? | A monetary and regulatory decision, to be made with counsel. | open — owner |
| OWN-4 | 2026-12-07 | Governance composition | Who composes the initial technical council or foundation, and when? | A structural decision about who holds the standard, not a technical one. | open — owner |

## Adding an entry

- **Taken decision:** append a row to "Decisions taken"; if it is normative, also
  add `docs/decisions/NNNN-<slug>.md` and ship the vectors it requires (see
  `README.md`).
- **Superseding a decision:** do not edit the old row's meaning — set its `status`
  to `superseded by D<n>` and add the new row.
- **An open owner decision becomes taken:** move it into "Decisions taken" with a
  date and a status of `accepted`, and note where the owner recorded it.
