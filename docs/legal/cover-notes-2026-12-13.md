# Cover notes — the two engagements, ready to send

- **Prepared:** 2026-12-13.
- **What this is:** the short accompanying note for each of the two engagement packages
  already written — the trademark brief for counsel (OWN-1) and the cryptographic
  audit scope (OWN-5 (b)). Each is a draft for the **owner** to send; an agent
  sends nothing, and no engagement exists until the owner signs it.
- **What this is not:** an engagement, a decision or a clearance. `governance/DECISIONS.md`
  keeps **OWN-1** and **OWN-5** open, and `docs/audit-scope.md` states that no audit is
  commissioned. Nothing here moves either one.
- **The third package** — what an operator of the key-transparency log must satisfy
  (OWN-6) — needs no cover note of its own: its five questions are already written for
  the owner in `docs/status/2026-12-13-own-5-and-own-6-decision-input.md` § *OWN-6*.

## Note 1 — to a trademark attorney (closes OWN-1)

**Subject:** Clearance opinion request — the mark "UVO" (classes in the brief)

> We would like a clearance opinion on the word mark **UVO** for the classes named in
> the brief attached.
>
> Two documents are attached. The **brief** (`docs/legal/counsel-brief-OWN-1.md`) is the
> ask: the classes, the scope of search we need, and what a usable opinion has to
> contain. The **evidence** (`docs/legal/trademark-search-OWN-1.md`) is our own reading
> of the public registers, and it is attached because it is the reason the question is
> open rather than settled: an earlier internal note asserted a collision with an
> automotive mark, our reading **could not confirm it**, and it found classes 9 and 42
> crowded with `…UVO…` marks. It also states plainly where our reading stopped — the
> USPTO and WIPO searches were unreachable to a non-browser client and are recorded as
> **unverified** — because those are the registers we are asking you to reach.
>
> To be clear about what we are not saying: there is no use in commerce to disclose, no
> filing has been decided, and we claim no mark to be available. A third document,
> `docs/legal/mica-unit-description.md`, is unrelated to the mark; it is here only
> because it is the other item of legal work in flight, and we do not expect it to
> affect the clearance question.
>
> If a written opinion is impractical without a scope conversation, we would rather have
> the scope question back than a general answer.
>
> What happens with your answer: it is recorded in our decision log — a row in
> `governance/DECISIONS.md` and, if it is a normative decision, a record under
> `docs/decisions/` — **OWN-1 is closed as taken**, and the published limitations are
> updated if the answer changes what we publish. Until then the name stays provisional,
> and nothing public is renamed.

## Note 2 — to a cryptographic audit firm (OWN-5 (b))

**Subject:** Request for proposal — hybrid signature combiner and canonical encoding

> We would like the work described in the attached scope **priced and executed as
> written**.
>
> `docs/audit-scope.md` is the package: the six in-scope components each with the
> property we ask you to test, the explicitly out-of-scope list, the threat claims we ask
> you to attempt to **falsify** (each tied to a register entry), the inputs we hand over
> as exact paths, and what the report must contain — including a severity per finding on
> a stated scale, the exact commit audited, the environment, and a statement of coverage.
>
> Supporting documents, with the honest status each one carries: `docs/threat-model.md`
> and `docs/trust-model.md` (the threat and trust registers); `docs/invariants-status.md`
> (every invariant is **tested**, none is **proven**); `docs/mutation-testing.md` (a
> measured claim about our **tests** — that no simple edit of the code goes unnoticed —
> not about correctness); `formal/tla/UvoTransition.tla` and its `.cfg` (a **bounded**
> model that checks twelve invariants over an abstraction; it is **not** a refinement
> proof, and the scope says so); and
> `docs/status/2026-12-13-hybrid-split-designs.md`, which measures where the platform
> question and the code meet, including why an unsigned half cannot be combined into a
> hybrid signature through the pinned HIDE interface.
>
> What we are not asserting, so that no inference is drawn from silence: no invariant is
> proven, this repository ships no token and operates no service, and we are **not**
> asking you to review the upstream primitives (`ml-dsa`, `hpke`, `ed25519-dalek` and the
> RustCrypto crates) — the scope excludes them and states why.
>
> The tree is identified by a full commit sha; we will send the sha of the exact tree we
> want audited when you start (`git rev-parse HEAD`, with any tag), so a finding binds to
> bytes rather than to a moment.
>
> What happens with your report: findings are recorded as they arrive — a decision record
> and a log row — and a closure updates `docs/limitations.md` and its site mirror at
> `site/src/content/docs/limitations.mdx`. **No finding is edited out of the record**,
> and no acceptance criterion is described as met beyond what the evidence closes.

## What both notes promise, and what neither does

- **Recorded, not absorbed.** Either answer becomes a row in `governance/DECISIONS.md`;
  a normative one also becomes a record under `docs/decisions/`, following
  `governance/README.md`.
- **Limitations stay true.** Closing a condition updates `docs/limitations.md` **and** its
  hand-maintained site mirror, which is the rule `docs/audit-scope.md` § *How the
  conditions close* already states.
- **No agent sends, signs or accepts.** Both packages wait for the owner; the repository
  records the answer, it does not seek it.
