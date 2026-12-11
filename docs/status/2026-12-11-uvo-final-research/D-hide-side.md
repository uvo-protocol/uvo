# D-hide — what UVO needs from HIDE, and what HIDE should create

**Question.** How does UVO (`E:\gh\uvo`) depend on HIDE (`E:\gh\HIDE`): the exact pinned
dependency and its guarantees, what HIDE does NOT guarantee, and what documentation/decisions
should be CREATED in `E:\gh\HIDE` for this relationship.

**Method.** Read-only over both trees on **2026-12-11**, `rg` only. No file in `E:\gh\HIDE` was
modified. Every claim is tagged **VERIFIED** (read the file / ran the command) or **EXPECTED**
(inferred). Revision read: UVO reference implementation at the Genesis phase; HIDE working tree
at `Cargo.toml:10` `version = "0.10.0"`.

**Headline.** HIDE **already references UVO**, and the integration documents already exist in both
repos (`docs/integrations/uvo.md` and `uvo-profile.md`, status **proposal**). The remaining work is
**acceptance and drift-closure**, not authorship: the HIDE copies are un-indexed, still marked
proposal, the `uvo.md` copy in HIDE has drifted behind UVO's, and HIDE's own tracker has no row.

---

## 1. The exact UVO → HIDE dependency (VERIFIED)

| What | Value | Evidence |
|---|---|---|
| Crate manifests HIDE is consumed through | `hide-identity`, `hide-sign` (code) + `hide-format` (pinned only) | `crates/uvo-hide/Cargo.toml:11-12` (`hide-identity.workspace`, `hide-sign.workspace`) |
| Exact version pin | **`=0.10.0`** for all three — an exact requirement, not a caret | `Cargo.toml:35` `hide-identity = "=0.10.0"`; `:36` `hide-sign = "=0.10.0"`; `:37` `hide-format = "=0.10.0"` |
| Runtime version string UVO records | `"0.10.0"` | `crates/uvo-hide/src/lib.rs:34` `pub const HIDE_VERSION: &str = "0.10.0";` |
| Signature suite id UVO stamps | `SUITE_HYBRID_ED25519_ML_DSA_65 = 1` | `crates/uvo-crypto/src/lib.rs:20`; used at `crates/uvo-hide/src/lib.rs:83,97` |
| HIDE's own workspace version | `0.10.0` | `E:\gh\HIDE\Cargo.toml:10` (`[workspace.package] version = "0.10.0"`) |
| Features | **none** (no `features = [...]` on any HIDE dep) | `Cargo.toml:35-37`, `crates/uvo-hide/Cargo.toml` |

**Consumed HIDE surface (symbols the adapter calls), VERIFIED** by reading the adapter and cross-checked
against the HIDE-side profile (`E:\gh\HIDE\docs\integrations\uvo-profile.md:46-63`):

- `hide-sign`: `SigningIdentity` (`generate`/`from_bytes`/`to_bytes`/`verifying_key`/`sign`),
  `VerifyingIdentity` (`from_bytes`/`verify`), and the two length constants
  (`SIGNATURE_LENGTH = 3373`, `VERIFYING_KEY_LENGTH = 1984`) — used in `crates/uvo-hide/src/lib.rs:47-107`.
- `hide-identity`: `IdentityLog::{create,enrol,revoke,recover,root,membership}`,
  `Membership::{contains,devices}`, `device_id(&VerifyingIdentity)` — used in `crates/uvo-hide/src/lib.rs:63-65` and the `Identity` impl (see the `identity_create_enrol_revoke_recover` test at `:208-233`).
- **`hide-format` is pinned but NOT called** by any UVO crate. VERIFIED: `rg -n "hide_format" E:\gh\uvo --glob '!**/target/**'` returns only the workspace pin (`Cargo.toml:37`) and documentation; UVO has its **own** canonical encoder (`uvo-format`). The pin exists for version coherence, not as a consumed surface.
- **Not consumed in Genesis**: `hide-crypto`, `hide-object`, `hide-keyring`, `hide-epoch`,
  `hide-transparency`, `hide-mls` (`spec/identity/hide-profile.md:§2.3`, `uvo-profile.md:§2.3`).
- **`IdentityLog::verify` is NOT called in Genesis** — the CLI holds the log it just built; a deployment
  receiving a peer log would call it (`uvo-profile.md` §2.2).

---

## 2. Every HIDE guarantee UVO relies on — and whether HIDE documents it

| Guarantee UVO relies on | HIDE documents it? | Quote / evidence (HIDE) |
|---|---|---|
| **Hybrid Ed25519 AND ML-DSA-65; both halves must verify** | **YES** | `spec/hide-1.md §8`; `docs/stability.md` (`hide-sign` = *stable-intent*); decision `if classical && quantum` at `crates/hide-sign/src/lib.rs:299`. `docs/integrations/uvo-profile.md:§3`: *"a signature is accepted only when **both** halves accept … UVO adds no primitive on top and accepts no half alone."* |
| **One 32-byte seed derives both halves** (HKDF domain separation) | **YES** | `crates/hide-sign/src/lib.rs:47-48` (`ED25519_INFO`/`ML_DSA_INFO`), applied `:140-141`; `uvo-profile.md` §3. |
| **Key/signature sizes 1984 / 3373 bytes** | **YES** | `crates/hide-sign/src/lib.rs:41,43`; `spec/identity/hide-profile.md:§3` restates them for UVO. |
| **Domain separation** — context bound length-prefixed; `HIDE/`-prefixed contexts reserved and refused | **YES** | `bind` `crates/hide-sign/src/lib.rs:314`; `RESERVED_CONTEXT_PREFIX` `:54`, refused by `sign_application` `:181`; `uvo-profile.md` §4. UVO's two contexts are `UVO/1.0 transaction` / `UVO/1.0 mandate` (`crates/uvo-hide/src/lib.rs:37-39`). |
| **Identity = hash-linked device log**; `root()` is the stable 32-byte name; authority evaluated **at a position**; revocation **not retroactive**; only the offline recovery key replaces every device | **YES** | `crates/hide-identity/src/lib.rs:410` (`root`), `:373` (`recover`), `:87` (`device_id`); `spec/hide-1.md §10`; `docs/TRACKER.md` "Identity". UVO relies: `threat-model.md:29` (INV-18, root preserved across recovery); `trust-model.md:74-76` ("Recovery is delegated to HIDE"). |
| **Canonical encoding = deterministic CBOR (RFC 8949 §4.2), canonicality-checked** | **YES (documented)** — but **not consumed by UVO** | `docs/integrations/uvo.md:23`; `docs/architecture.md`. UVO has its own encoder; it pins `hide-format` but never calls it (§1). Do **not** claim UVO relies on HIDE's CBOR. |
| **Pre-1.0 maturity / RC wire format / unaudited** | **YES** | `README.md:14-15`; `SECURITY.md:6`; `docs/stability.md` header. *"HIDE is experimental and unaudited."* |

The HIDE-side prose guarantee document is `E:\gh\HIDE\docs\integrations\uvo.md` (status *proposal*):
*"What a consumer MAY rely on"* and *"What a consumer MUST NOT assume"*. The code-anchored twin is
`uvo-profile.md`. **VERIFIED:** the `uvo-profile.md` copies in the two repos are **byte-identical**
(SHA-256 `FC9CCADC…AECE8`); the `uvo.md` copies are **NOT** (§6).

---

## 3. What HIDE does NOT guarantee — gaps UVO must handle itself

Quoted from `E:\gh\HIDE\docs\integrations\uvo.md` (*MUST NOT assume*), corroborated by a whole-tree
`rg` on HIDE (`research/hide-inventory.md` §4: sweeps for
`capability|permission|mandate|delegat|spending|budget` and `wallet|payment|transaction|balance|escrow`
return **empty**). All VERIFIED.

1. **No authorization / capability / permission / mandate / spending model.** HIDE answers only
   *"which device of this identity is trusted now."* UVO builds all of it (`uvo-authority`,
   `spec/identity/mandates.md`). HIDE's adapter doc says so at `crates/uvo-hide/src/lib.rs:20-27`.
2. **No transparency *service*** (operated log, witness, gossip). Only the RFC 6962 / checkpoint /
   cosignature **verifiers** exist. *"A log without a witness is a promise, not a proof."* Neither repo
   runs the service (`spec/identity/hide-profile.md:§5.2`).
3. **No key ↔ person binding.** UVO's `trust-model.md:67`: *"A valid signature proves a key signed; there
   is no …"*. Absent in both repos.
4. **No audit.** HIDE is `unaudited`, several upstream crates too (`SECURITY.md`, `docs/audit-status.md`).
5. **No hardware key protection, no ratchet, no anti-rollback.** Forward secrecy is *by erasure only*
   (`docs/integrations/uvo.md`; UVO `threat-model.md:37`).
6. **No post-quantum group messaging** (`hide-mls` is classical X25519, Rust-only).
7. **No stable "1.0" contract**, and — the load-bearing one — `docs/stability.md` rates
   **`hide-identity` and `hide-format` as *evolving***: *"a minor bump may change it without a migration
   note."* `hide-sign` is only *stable-intent*. See §4.
8. **No verification of a peer-supplied identity log exercised by UVO** today: `IdentityLog::verify` is
   never called in Genesis (`uvo-profile.md` §2.2). A talking-peer deployment must add it — HIDE provides
   it, UVO does not yet use it.

---

## 4. Version-pinning risk — what breaks on a HIDE bump

The pin is the **exact `=0.10.0`** requirement (§1). Consequences, all VERIFIED against
`docs/stability.md`:

1. **No automatic security fixes.** Because the requirement is `=`, a HIDE **0.10.1** patch
   (`docs/stability.md`: patches carry *"security fixes"*) is **not** picked up; UVO stays on the pinned
   bytes until a human deliberately edits `Cargo.toml:35-37`. That is the intended trade (the format is
   an RC), but it means a HIDE security release is a **UVO action item**, not automatic.
2. **A HIDE 0.11 minor can break the adapter at compile time.** `hide-identity` is **evolving**: its
   *"Rust event types and `Membership` may still change shape"*. UVO's `Identity` wraps
   `IdentityLog`/`Membership` directly (`crates/uvo-hide/src/lib.rs`), so a minor that changes those
   types fails UVO's build. `hide-sign` is *stable-intent* but still 0.x.
3. **A frozen-format change breaks UVO's vectors.** The wire is *"frozen from 0.9.0"* and changes
   *"only if a security flaw forces it"*. If `SIGNATURE_LENGTH`/`VERIFYING_KEY_LENGTH` bytes ever change,
   UVO's frozen conformance vectors (which assume 3373 / 1984) break. HIDE's stated policy is to **add a
   new suite id** rather than mutate suite 1 (`docs/stability.md`; `README.md` Cryptography) — UVO would
   then have to register a new `SUITE_*` and re-freeze.
4. **The `1` is shared by accident, not by contract.** UVO's `SUITE_HYBRID_ED25519_ML_DSA_65 = 1`
   (`uvo-crypto/src/lib.rs:20`) and HIDE's `pub const SUITE: u16 = 1` (`crates/hide-format/src/lib.rs:13`)
   are two **independent** constants that happen to agree; neither repo references the other's. A HIDE
   re-suite would silently leave UVO stamping suite 1.
5. **Domain-separation literals are NOT the crate version.** HIDE's `ED25519_INFO = "HIDE/0.5 …"` /
   `ML_DSA_INFO`, and `hide-identity`'s `"HIDE/0.6 identity entry"` / `"HIDE/0.6 device id"`
   (`uvo-profile.md` §6) are **wire-format tags**; bumping them changes every derived key and signature.
   UVO must never assume the token inside `HIDE/x.y` equals `HIDE_VERSION`.

---

## 5. What to CREATE / complete in `E:\gh\HIDE`

**Convention note (VERIFIED).** HIDE has **no** `docs/decisions/` and **no** `docs/adr/` (unlike
`standard`, `codai`, `axiom`). Its own decision vehicles are `docs/TRACKER.md` + `docs/tracker.csv`,
`CHANGELOG.md`, `docs/next-round-ideas.md`, `docs/advisories.md`, and the Codwen ledger
`docs/HIDE.ledger.jsonl`. A "decision record" for this relationship therefore belongs in **HIDE's own
tracker/CHANGELOG**, and the two integration notes stay where they are.

| # | Create / change (in HIDE) | Purpose (one line) | Acceptance check |
|---|---|---|---|
| A | Flip `docs/integrations/uvo.md` **and** `docs/integrations/uvo-profile.md` from `Status: **proposal**` to **accepted** with a maintainer date | The consumer boundary becomes citable, not a draft | The `Status:` line reads accepted + a sign-off date; `rg -n "Status:" docs/integrations/uvo*.md` shows no "proposal" |
| B | Add a row to `docs/tracker.csv` **and** `docs/TRACKER.md` recording the accepted integration | HIDE's tracker is canonical; a decision with no row does not exist | `rg -n -i uvo docs/tracker.csv docs/TRACKER.md` returns the row, whose Evidence column names a runnable command (`cargo run -p hide-sign --example uvo_message`) |
| C | Link both files in the `docs/README.md` document table | The docs index currently omits `docs/integrations/` entirely (VERIFIED: no "integration"/"uvo" match) | `rg -n "integrations/uvo" docs/README.md` returns both links |
| D | Add a short **"consumer pin"** paragraph to `docs/stability.md` naming UVO as an exact-`=0.10.0` consumer, with the *evolving*-crate caveat | Makes the pin policy citable from HIDE's side (today only UVO states it) | `stability.md` names the exact-pin consumer and the `hide-identity`/`hide-format` "evolving" caveat |
| E | Add a **frozen cross-repo vector**: `seed(32) → verifying_key(1984)` and `sign("UVO/1.0 transaction", msg32) → sig(3373)`, listed in `conformance/vectors/manifest.json`, and a cryptographic regeneration of the example | Pin byte-exactness of the consumed surface across both repos; the example today is **non-cryptographic** (`uvo_message.rs:24` "an opaque message") | The vector exists with a SHA-256 in `manifest.json` and both the Rust reference and the independent Node impl reproduce it; UVO has a test consuming the same bytes. **Protocol-change discipline applies** — deliberate, never a side effect |
| F | Re-sync HIDE's `docs/integrations/uvo.md` | HIDE's working-tree copy has **drifted** behind UVO's (missing the 2026-12-11 "Where the consumer stands today" section) | `(Get-FileHash E:\gh\HIDE\docs\integrations\uvo.md).Hash` equals `E:\gh\uvo\cross-repo-docs\HIDE\docs\integrations\uvo.md` |
| G | Fix the stale sentence in `uvo.md`: *"the README fuzz-target count … understates the real number"* | The count is now correct (VERIFIED: `README.md:43`, `docs/architecture.md:101,115` all say **sixteen**; 16 files under `fuzz/fuzz_targets/`) | The stale sentence is removed/corrected |

**No HIDE crate source change is required.** The relationship is documentation-only plus one vector and
one example — matching HIDE's own `uvo.md` "Change discipline" and the UVO `LANDING-MANIFEST.md` (which
records `uvo-profile.md` landed with **"no crate source, no crypto change"**, commit `4481f1a`).

**Cross-repo drift already tracked (VERIFIED):** `E:\gh\uvo\cross-repo-docs\LANDING-MANIFEST.md`
records that on 2026-12-11 three notes (`uvo.md`, axiom ADR-0002, codai 0016) were advanced and
re-landed; it claims HIDE's `uvo.md` was re-landed as `6f69eb8bb47d`. **The HIDE working-tree copy I
read does not contain the advanced paragraph** — a live drift between the intended landed state and the
checked-out tree (VERIFIED hash divergence; §below).

---

## 6. Drift and evidence summary

- `uvo.md`: HIDE copy SHA-256 `D2F7559474409104BFFF91E9CE668F09FAA14D62D4B4D19FACAF365C26F9AF57`
  vs UVO copy `64617B2E12667F170B0AB66E7E9A23762C45DAFB9AE12028058B8C5FF813CB01` → **differ** (UVO
  copy carries the extra "Where the consumer stands today (2026-12-11)" section).
- `uvo-profile.md`: both SHA-256 `FC9CCADC788DB72D2F34FB0F98392DEF1A17BFFC5A0821F92ACACEB3DE8AECE8`
  → **identical**.
- HIDE already references UVO in exactly three source/docs places: `crates/hide-sign/examples/uvo_message.rs`,
  `docs/integrations/uvo.md`, `docs/integrations/uvo-profile.md`. **No HIDE crate source references UVO.**

**Reproduce the key claims:**

```powershell
rg -n "hide-identity|hide-sign|hide-format" E:\gh\uvo\Cargo.toml
rg -n "HIDE_VERSION|TX_CONTEXT|MANDATE_CONTEXT" E:\gh\uvo\crates\uvo-hide\src\lib.rs
rg -n "SUITE_HYBRID_ED25519_ML_DSA_65" E:\gh\uvo\crates\uvo-crypto\src\lib.rs
rg -n -i "uvo" E:\gh\HIDE -g '!**/target/**' -g '!**/node_modules/**'
Get-FileHash E:\gh\HIDE\docs\integrations\uvo.md,E:\gh\uvo\cross-repo-docs\HIDE\docs\integrations\uvo.md
```

---

## 7. Fix plan (next agent)

1. Obtain maintainer sign-off, then apply **A–D** (status flip + tracker row + index + stability note) —
   all documentation-only, no crate source.
2. Apply **F** and **G** (re-sync `uvo.md`, drop the stale fuzz-count sentence) as a docs-only commit.
3. Create **E** (the frozen vector + cryptographic example) as a separate, deliberate protocol-artifact
   change with its own review; add a matching UVO-side consuming test.
4. Verify by **content**, not branch name: `git show <ref>:docs/integrations/uvo.md` and the manifest
   SHA-256, per the repo's landing rules.
