# UVO-0003 — Identity and ownership

**Status:** implemented. **Normative.** Enforced in `uvo-hide`, `uvo-state` and
`uvo-execution`; the identity substrate is HIDE (`spec/identity/hide-profile.md`).

This document defines what a UVO **identity** is, what **owns** value, the
snapshot the economic engine sees, and the rules under which the identity's
trusted device set changes. It is normative: an implementation that disagrees
with it disagrees with the invariants. Where the text names a symbol, the symbol
is the definition (`uvo-hide`, `uvo-state`, `uvo-execution`, `uvo-transaction`).

---

## 1. An identity is a log, not a key

> **An identity is a hash-linked, append-only log of signed device events. It is
> never a key.**

An identity is the whole history of its devices — creation, enrolment,
revocation, recovery — where every entry links to the entire prior history and
carries a signature over that link
(`hide_identity::IdentityLog`, `Entry::signed_bytes`). A "key" is only ever a
*device* of an identity, and a device is only ever trusted *while the log says so
at a given position*.

Two identifiers follow from this, and they are not interchangeable:

| Name | Type | Is | Length | Derivation |
|---|---|---|---|---|
| **Entity identity** | `EntityId` (`uvo_types`) | the identity's stable name, equal to the **HIDE log root** | 32 bytes | `Identity::root()` → `Hash32(log.root())`, the link of entry 0 |
| **Device identity** | `DeviceId` (`uvo_types`) | one device of an identity | 32 bytes | SHA-256 of the device's verifying key (`hide_identity::device_id`) |

`EntityId` is the object that is **owned, named by transactions and pinned by
relying parties**. `DeviceId` is the object that **acts** (signs). A device never
owns value; it only exercises the authority of the identity it belongs to.

The engine stores an identity under its `EntityId`; it never stores a key.

---

## 2. Ownership belongs to the identity

> **Value is owned by an `EntityId`, never by a `DeviceId`, and never by a key.**

Every value object (`uvo_value::ValueObject`) carries `owner: EntityId`
(`spec/value/objects.md`). Balance, locks and transfers are all functions of the
**identity**, not of any device:

- `uvo_state::State::balance_of(owner: EntityId, asset) -> Quantity` sums the
  unspent, unlocked objects of one `EntityId`.
- A transfer authorises an input when either
  (a) some signer is the **owner identity with a currently-trusted device**, or
  (b) some signer is a **delegate identity with a currently-trusted device**
  holding a mandate from the owner (`spec/identity/mandates.md`), possibly a
  sub-mandate whose **whole delegation chain** is walked back to the owner and
  verified at every hop (a missing, revoked, amplifying or foreign-principal hop
  is refused).

In both cases the unit of authority is the identity. Replacing every device of an
identity changes *who may sign*, never *who owns*:

```
owner(ValueObject) : EntityId        # fixed for the object's life
signs(Transaction) : [DeviceId]      # a device of the owner, or an authorised delegate
```

This is the reason recovery preserves ownership (§5).

---

## 3. Authority is evaluated at the position of a log entry

HIDE answers exactly one question for UVO:

> **"Which device of this identity is trusted right now?"**

and it answers it *at a log position*. Concretely (`hide_identity::apply`/`replay`,
`Membership`):

- A device may act only while it is a member of the trusted set at the entry in
  question.
- A **revoked** device cannot enrol itself and cannot revoke another device after
  its removal — it is no longer trusted at any later position.
- **Revocation is not retroactive.** Entries signed *before* a device's removal
  stay valid; the check is positional, not "was-ever-trusted" and not
  "is-trusted-at-the-end".
- The **last** remaining device cannot be revoked: HIDE refuses with `WouldOrphan`,
  so an identity is never left with no way to act.

UVO's cryptographic half is therefore a *membership* test at a position, not a
key comparison. The economic engine consumes only the resulting snapshot (§4).

---

## 4. The identity snapshot the engine sees

The economic engine never walks an identity log. It reads one frozen value,
`uvo_state::IdentitySnapshot`:

| Field | Type | Meaning |
|---|---|---|
| `root` | `Hash32` | the HIDE log root — the identity name, **stable across recovery** (INV-18) |
| `devices` | `Vec<DeviceId>` | the devices **trusted now**, in a stable order |
| `epoch` | `u64` | a monotone counter, bumped on every accepted update |

`IdentitySnapshot::trusts(device)` is membership in `devices`.
`State::identities: BTreeMap<EntityId, IdentitySnapshot>` maps each identity name
to its current snapshot.

Consequences that the engine relies on:

- **Trust is a set, not a key.** A snapshot is compared as a set of device ids.
- **`epoch` orders updates.** It is `0` at creation and `existing.epoch + 1` for
  every accepted update (`apply_bind_identity`); it is not the number of devices
  and carries no ordering of *which* device signed.
- **The snapshot is the whole interface.** Nothing in the mandate, transfer,
  issue, lock or unlock path reads key material; each reads
  `snapshot.trusts(device)` (`uvo_execution::trusted` / `identity_authorised`).

---

## 5. Continuity: recovery preserves ownership (INV-18)

> **A device set may be replaced wholesale. The identity name — and therefore
> every object it owns — does not change.**

Recovery is the one path that may replace **every** device of an identity, and it
is signed by the **offline recovery key** (`hide_identity::IdentityLog::recover`;
only that key may sign a `Recover` entry). Its economic effect is fixed:

- The **`root` never changes.** `apply_bind_identity` refuses any update whose
  `root` differs from the stored snapshot's root
  (`RejectionCode::InvalidIdentityUpdate`, "the identity root may not change
  (recovery preserves it)").
- Because ownership is keyed by `EntityId = root` (§2), and the root is fixed,
  **recovery preserves ownership**. Every object the identity owned before
  recovery is still owned by the same identity after it. This is INV-18.

A relying party that pinned the 32-byte `root` before recovery still recognises
the same identity after it (HIDE's `RecoveryBinding` ties `root ‖ recovery_key` to
the founder's signature, so a verifier that pins the root learns the one genuine
recovery key).

The engine records that an update arrived *through the recovery path*
(`via_recovery`, §6). It does **not** itself verify the offline recovery key;
that verification is HIDE's, and a profile that requires the engine to check it
cryptographically is not implemented (see `docs/limitations.md`).

---

## 6. The `BindIdentity` instruction

The trusted device set is changed by exactly one operation,
`Instruction::BindIdentity` (numeric tag `4`), body `TxBody::BindIdentity`:

| Field | Type | Meaning |
|---|---|---|
| `identity` | `EntityId` | the identity whose device set is being set |
| `root` | `Hash32` | the HIDE log root (must equal the stored root on any update) |
| `devices` | `Vec<DeviceId>` | the devices trusted after this operation (MUST be non-empty) |
| `via_recovery` | `bool` | `true` when the update was produced through the recovery path |

### 6.1 The instruction is exempt from the untrusted-device gate

Every other instruction is refused if a declared signer's device is not currently
trusted by its identity (INV-08, `RejectionCode::UntrustedDevice`). `BindIdentity`
is **exempt** from that gate, because it is the operation that *changes* the
device set — a founding bind names an unknown identity, and a recovery bind names
a device not yet in the set. It is authorised by the rules in §6.2 instead. All
declared signers must still have a **verified** hybrid signature
(`RejectionCode::SignatureMissing` applies as normal).

### 6.2 Continuity rules

Let `devices` be the declared set and `signers` the declared signers.

| Case | Precondition | Authorisation rule | `epoch` |
|---|---|---|---|
| **Creation** (identity is unknown to the state) | `devices` non-empty | **self-authored**: at least one signer `s` with `s.identity == identity && devices.contains(s.device)` MUST have signed | set to `0` |
| **Ordinary update** (identity exists, `via_recovery == false`) | `root` equals stored root; `devices` non-empty | at least one signer `s` with `s.identity == identity && existing.trusts(s.device)` MUST have signed — a **currently-trusted device** | `existing.epoch + 1` |
| **Recovery update** (identity exists, `via_recovery == true`) | `root` equals stored root; `devices` non-empty | at least one signer `s` with `s.identity == identity && devices.contains(s.device)` MUST have signed — the **new** device set self-attests the update | `existing.epoch + 1` |

Additional hard rules, enforced in `uvo_execution::apply_bind_identity`:

1. **Non-empty device set.** `devices` MUST contain at least one device;
   otherwise `RejectionCode::InvalidIdentityUpdate`.
2. **Root immutability.** On any update, `root` MUST equal the stored root;
   otherwise `RejectionCode::InvalidIdentityUpdate`. This is the code path that
   realises INV-18.
3. **Creation is the only case that fixes `epoch = 0`.** Every subsequent update
   increments `epoch` by one.

### 6.3 Where the recovery path is decided

The `via_recovery` flag asserts that the accompanying HIDE log entry was a
`Recover` signed by the offline recovery key. The economic engine trusts that
assertion (it has no recovery key). The identity layer — HIDE, or the deployment
that verifies the log — is responsible for ensuring `via_recovery = true` only
when a genuine `Recover` entry exists. Setting the flag without one is an
identity-layer failure, not an economic one; it is out of the engine's reach and
is named here so no reader assumes otherwise.

---

## 7. Everything a relying party needs

To accept a UVO identity, a relying party needs exactly:

1. the 32-byte **`root`** (`EntityId`) it pins or is given;
2. the **current device set** (`devices`) and its `epoch`;
3. the **hybrid verification** of each declared signer (`spec/identity/hide-profile.md`).

It does **not** need the full log, any key material, or a directory. It may
optionally verify the full log (and, via HIDE, the `RecoveryBinding`) when it
wants proof that a device set is the genuine successor of a pinned root rather
than a self-asserted one.

---

## 8. What this document does not claim

- It does **not** establish that a signature was made by a *person*. A signature
  proves a **key** signed; there is no key-to-person binding and no attestation
  (HIDE inventory §10a; `docs/limitations.md`).
- It does **not** operate a key-transparency **service**. HIDE provides the
  Merkle/checkpoint/witness-cosignature *verifiers*; no log or witness is
  operated, so a split view cannot be detected. UVO consumes the verifiers only.
- It does **not** protect keys in hardware. Keys are software seeds.
- It does **not** make revocation retroactive — by design (§3).

---

## References

- `spec/identity/hide-profile.md` (UVO-0004) — the exact HIDE surface, the hybrid
  signature and the pin.
- `spec/identity/mandates.md` (UVO-0009) — the grant that lets a *delegate*
  identity act, and the `BindIdentity` **permission** that scopes it.
- `spec/value/objects.md` (UVO-0006) — object identity and the owned-vs-shared
  decision.
- `docs/invariants-status.md` — INV-03, INV-08, INV-18 and their tests.
