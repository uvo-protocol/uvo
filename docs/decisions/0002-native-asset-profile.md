# GD-0002 — Monetary scope: a native-asset profile is permitted, and nothing is issued

- **ID:** GD-0002 (normative; see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-07
- **Status:** accepted
- **Decided by:** the project owner
- **Answers:** `../01-research-synthesis.md` section 7, "Token: any native asset at all, and under
  which EU regulatory perimeter?" (recorded as `OWN-3` until this record closed it)

## Decision

The **standard may define a native-asset profile**, so that a deployment built on UVO may issue and
transfer its own coin and run a permissionless network. The specification must therefore not contain
a rule that forbids it.

The **reference implementation** in this repository is unchanged by that: it issues no asset, mints
nothing, runs no validator set, holds nothing for anyone and deploys no network. `D9` still stands
and `D9` and this record are read together - `D9` governs the artifact, this governs the standard.

## Why this is recorded as a decision and not as a code change

Choosing a monetary scope of this kind is the owner's call, not an engineering default, and it is the
one question in the plan that can change a project's legal identity. `docs/legal/monetary-scope-options.md`
sets out the three options that were on the table and what each costs; the owner chose the third. This
record exists so that a reader of the specification can see *who* decided it, *when*, and *what it
does not yet authorise*.

## What this decision does NOT authorise

Nothing in this tree may mint, deploy, custody, presale or otherwise move value on the strength of
this record. Before any coin exists, three things must happen, and none of them is engineering:

1. A **MiCA classification** of the intended asset (Regulation (EU) 2023/1114) by counsel: is it an
   "other crypto-asset", an asset-referenced token or an e-money token? The answer changes the
   whitepaper, notification, market-abuse and authorisation duties.
2. A **legal opinion** on the perimeter, including the Transfer of Funds Regulation
   (Regulation (EU) 2023/1113) for any transfer service, and on who the obliged entities are.
3. A **decision recorded in `governance/DECISIONS.md`** naming the perimeter and the issuer.

This workspace's `legal-ai-tech-regulation` review skill does not cover MiCA. That is the reason the
classification above is stated as a human lawyer's task rather than something this repository
concludes for itself.

## Consequences for the specification

- `spec/economy/monetary-models.md` already treats "is there a native token?" as a deployment
  question that UVO neither answers nor forbids. That document needs no rule change; the note it
  carries now points here as the recorded governance input.
- The Genesis compliance surface (conservation, authorization, no double spend) is what makes a
  native asset *possible* later without a redesign - it is not evidence that one is intended.
- Any future asset profile must keep the invariants: exact integer quantities, no float, no external
  read inside a transition, and authorization by a signed mandate (INV-01, INV-04, INV-15).

## Related records

- `../../governance/DECISIONS.md` - GD-0001 (this log exists), D9 (no value launch in Genesis).
- `../legal/monetary-scope-options.md` - the three options with their legal consequences.
- `../limitations.md` - the properties that are not proven, in the implementation as it stands.
