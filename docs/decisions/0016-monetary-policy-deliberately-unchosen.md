# GD-0016 — No monetary policy is chosen, deliberately

- **ID:** GD-0016 (see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-11
- **Status:** accepted
- **Decided by:** owner (2026-12-11), recorded by the agent
- **Affects:** `../../spec/economy/monetary-models.md` (UVO-0011),
  `../../spec/registry.json` (UVO-0011), `../../governance/DECISIONS.md`
  (GD-0002), `../../docs/decisions/0002-native-asset-profile.md`,
  `../../docs/legal/mica-classification-brief.md`,
  `../../docs/legal/monetary-scope-options.md`, `../../governance/LEVELS.md`
  (§8) and `../../docs/limitations.md`

## Decision

UVO-0011's **policy axis stays UNCHOSEN — by decision, not by omission.** The
standard fixes:

- **no supply**,
- **no issuance schedule**,
- **no burn rate**, and
- **no peg**;

a deployment chooses its own, and the standard neither privileges nor forbids it
(UVO-0011). The reference implementation still issues nothing.

**GD-0002 already fixed the perimeter and the precondition.** The applicable
regulatory perimeter is **MiCA** (Regulation (EU) 2023/1114), and before any coin
exists there must be a **classification by counsel** — a per-unit legal
determination, not a property of the specification (UVO-0011 §2.7). The MiCA
classification brief (`docs/legal/mica-classification-brief.md`, 2026-12-11)
prepares that classification; it makes none.

**`spec/registry.json` keeps UVO-0011 at `status: specified` with
`build: not built`** — the complete and honest state of a document whose subject
is deliberately absent.

## Why this shape

**The alternative considered and rejected was choosing a policy to make level 8
of `governance/LEVELS.md` reachable.** That inverts the requirement: level 8
(Economic Ready) requires a monetary policy **chosen with counsel**, and choosing
one to reach the level would put an **economics decision inside an engineering
change** — precisely the inversion to avoid. The level stays **not met** as an
honest consequence, not a defect, and the choice is left where it belongs: with
counsel and the owner, after a MiCA classification exists.

## What this decision does NOT change

- It does **not** forbid a future native-asset profile; the standard may define
  one (GD-0002). It fixes that **none is chosen now**.
- It does **not** close level 8; the level stays not met until a policy is chosen
  with counsel.
- It does **not** make the MiCA classification; the brief prepares it and states
  what is missing to classify.

## Evidence

- `spec/registry.json` — UVO-0011 `status: specified`, `build: not built`.
- `spec/economy/monetary-models.md` (UVO-0011) — the monetary-neutral policy text.
- `governance/DECISIONS.md` — GD-0002 (the standard may define a native asset; the
  reference implementation issues nothing) and
  `docs/decisions/0002-native-asset-profile.md`.
- `docs/legal/mica-classification-brief.md` and
  `docs/legal/monetary-scope-options.md`.
