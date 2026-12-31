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
  over the 35 workspace files (2041 mutants, 1723 caught, 315 unviable, 0 surviving) and the three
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
- `audit-scope.md` — the engagement package for a third-party cryptographic audit: the component
  scope with the property asked of each, the out-of-scope list, the threat claims to falsify, the
  inputs handed over and what the report must contain. It also carries the **acceptance criteria**
  for the other two security conditions (hardware key protection; an operated transparency log with
  a co-signing witness). No audit is commissioned, and none is claimed.
- `legal/counsel-brief-OWN-1.md` — the brief to hand a trademark attorney: the ask, the scope of
  search required (including the registers the 2026-12-11 reading could not reach), the evidence
  already in hand, and what a usable clearance opinion must contain. It is an instruction to
  counsel, not an opinion.
- `legal/counsel-transmittal-OWN-1.md` — the package for the OWN-1 engagement: the cover,
  the facts sheet, the question order and the attachment index, prepared so the owner can send
  it once a firm is chosen. It adds no opinion of its own; the repository sends nothing.
- `legal/mica-unit-description.md` — the per-unit description a MiCA classification attaches to,
  each field mapped to the gate it feeds; the regulation's article text stays in
  `legal/mica-classification-brief.md`. It describes no unit and classifies nothing.
- `status/2026-12-13-own-5-and-own-6-decision-input.md` — the input for the two owner decisions the
  security programme leaves open: the hybrid-signature constraint that decides which platform can
  hold the signing key, the measured signer seam (none exists today: the three call sites that would
  change), the candidate platform classes each with the single question it must answer, and what an
  operated transparency log with a co-signing witness must satisfy. Input, not a decision.
- `status/2026-12-13-hybrid-split-designs.md` — the three ways a hybrid signature can be
  split between a device and software, what each one holds and what it leaves unprotected,
  and the measured limit that shapes all three: the two halves sign a payload produced by a
  **private** binding inside the pinned `hide-sign 0.10.0`, so a signature assembled from two
  separately-held halves is not expressible through the interface this repository compiles
  against. It also states the signing-oracle question (a device that signs any context it is
  handed) and what the criterion's negative test must assert per design. No vendor is named
  and no criterion is met.
- `legal/cover-notes-2026-12-13.md` — the cover note for each of the three engagements already
  written: the trademark clearance request to counsel (OWN-1), the request for proposal to an
  audit firm (OWN-5 (b)) and the ask to whoever would operate the key-transparency log
  (OWN-6), each with what is attached, what is asked, what is deliberately not asserted, and
  how the answer is recorded (a `governance/DECISIONS.md` row, a record under `decisions/`, and
  an update to the limitations page and its site mirror). Drafts for the owner to send; no
  agent sends them.
- `status/2026-12-13-verification-tooling.md` — what runs where: the one-command
  verifier, the guard that keeps it from missing a gate, the cheap mutant-scope guard, the
  pre-push hook, the separate mutation workflow, and what the mutation record carries. Each
  row states what the piece protects **and** what it does not do, because a hook nobody
  enabled looks identical to a hook that never fires.
- `status/2026-12-15-protocol-audit-and-gaps.md` — the full protocol audit: what is solid,
  what is thin, the spec-to-code-to-vector coverage per document, which of INV-01..INV-20
  are one-sided, what is proven against what is claimed by formal/fuzz/mutation/independent
  implementations, the ranked attacks a serious external reviewer would make, fourteen
  ranked ideas each marked CODEABLE-NOW or BLOCKED and on whom, and the fix plan. Section
  10 records what moved the day after and where the list stands. Read-only audit: it ran
  none of the heavy commands, so a "green" it reports is the repository's own claim.
- `status/2026-12-16-wire-transport-and-driver.md` — the wire round (GD-0023): the TCP
  carrier over loopback, the chained-HotStuff driver over it (blocks, signed votes,
  certificates carrying the signed votes, view change, refusal without a quorum), the
  process-per-member binary, the cross-domain proof crossing a socket, and the Kani codec
  verdicts — with the command that verifies each claim, the frozen digest and the list of
  what deliberately stayed unbuilt (deployment, discovery, synchronisation over a wire,
  TLS / NR-8, a Byzantine campaign).

## For someone joining the project

- `../GOVERNANCE.md` — how decisions are made and how the standard evolves.
- `../CONTRIBUTING.md` — how to build, test and submit.
- `../SECURITY.md` — how to report a vulnerability.

## Status of this documentation

Every claim here is tagged in the prose as **VERIFIED** (a command was run and
its output observed) or **EXPECTED** (reasoned from the code or specification).
Where something is asserted but not demonstrated, `limitations.md` says so.
