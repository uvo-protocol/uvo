# UVO documentation

Start here, then follow the path that matches what you need.

## For a reader who wants to understand UVO

1. `../README.md` — what the project is, in one page.
2. `00-master-plan.md` — the consolidated plan: goal, phases, invariants, done-means.
3. `01-research-synthesis.md` — what the evidence-backed research concluded.
4. `related-work.md` — every system UVO positions itself against, and how.
5. `glossary.md` — the vocabulary, defined once.

## For an implementer

1. `../spec/README.md` — the specification index (UVO-0000 … UVO-00NN).
2. `../conformance/README.md` — the vector formats and the id derivations an
   independent implementation must reproduce.
3. `invariants-status.md` — the 20 invariants, where each is enforced, and
   whether it is proven, tested or not demonstrated.
4. `limitations.md` — what is explicitly **not** proven. Read this before
   trusting anything.

## For a reviewer or auditor

- `threat-model.md` — the threat register and the mitigations that exist.
- `trust-model.md` — what each deployment profile assumes about its peers.
- `invariants-status.md` — the honest status of every property.
- `mutation-testing.md` — what happens when the code is deliberately broken: the measured kill rate
  over the 18 workspace files (1139 mutants, 998 caught, 141 unviable, 0 surviving) and the three
  out-of-workspace surfaces (`benchmarks`, `sdk/wasm`, `fuzz`, 0 surviving each), how the scope was
  widened crate by crate, the history of the 30 engine mutants that once survived and the test now
  pinning each, and the blocking CI gates, so the tests are not taken on trust.
- `limitations.md` — the unaudited and unimplemented surface.
- `decisions/` — one record per normative change; `../governance/DECISIONS.md` is the index of every
  decided question, including the monetary scope (GD-0002) and what it does **not** yet authorise.
- `legal/monetary-scope-options.md` — the three monetary scopes, what each costs legally, and the one
  that was chosen.
- `legal/mica-classification-brief.md` — the brief for counsel that GD-0002 requires before any coin
  exists: MiCA's own decision tree with its article numbers, and the questions a classifier must
  answer per unit. It makes no classification. The regulation's text was read from the EU
  Publications Office Cellar (CELEX 32023R1114).
- `legal/trademark-search-OWN-1.md` — the public-register evidence for the open naming decision
  (OWN-1): the "collides with the Kia mark" premise could **not** be confirmed, while classes 9 and
  42 are crowded with `…UVO…` marks. Not a clearance opinion.

## For someone joining the project

- `../GOVERNANCE.md` — how decisions are made and how the standard evolves.
- `../CONTRIBUTING.md` — how to build, test and submit.
- `../SECURITY.md` — how to report a vulnerability.

## Status of this documentation

Every claim here is tagged in the prose as **VERIFIED** (a command was run and
its output observed) or **EXPECTED** (reasoned from the code or specification).
Where something is asserted but not demonstrated, `limitations.md` says so.
