# 0017 - The hardware-held key lives in one secure element that holds both halves

Row: `GD-0017` in `../../governance/DECISIONS.md` (2026-12-13, accepted; owner
decision of the same day).

## The decision

The owner chose the platform class for condition (2) of the security programme
(`../audit-scope.md`): **one secure element per key, holding both halves of the
hybrid signature**.

1. For keys a person holds: a device secure element of the Android Keystore
   class, which gained hardware-backed ML-DSA key generation and attestation in
   Android 17 on Tensor G6 / Titan M3 (the citation is the class-level fact; no
   capability is asserted for any particular handset in this repository).
2. For keys a service or a node holds: a cloud HSM or KMS that supports both
   Ed25519 and ML-DSA-65, so the same "one element, both halves" rule holds
   where there is no phone.

The choice is a **platform class, not a vendor**. The vendor, the attestation
story and the key ceremony are settled with the auditor's opinion. Condition (2)
stays **not met** until a signing key is generated inside such an element and the
acceptance criteria in `../audit-scope.md` are demonstrated.

## Why this class and not the other two

A signature under UVO is Ed25519 **and** ML-DSA-65 under one context, and
verification accepts neither half alone. Measured against the pinned interface
(`hide-sign` 0.10.0): the payload both halves sign is built by a **private**
`bind(context, message)` (`src/lib.rs:300`), the two half lengths are private
constants (`src/lib.rs:36-38`), and `sign()` is the only public producer of the
hybrid blob (`src/lib.rs:167-176`). A half held in one place and the other half
held somewhere else therefore cannot be combined into a signature through HIDE.
Combining them outside HIDE would mean reimplementing HIDE's construction inside
UVO, which `../../AGENTS.md` forbids ("Never invent crypto. Signatures and
identity come from HIDE").

| Design | Expressible through the pinned HIDE interface | Condition (2) |
|---|---|---|
| Both halves in one secure element | Yes: one `DeviceSigner` implementation | Reachable |
| Classical half in the element, ML-DSA half in software | No: the halves cannot be joined into one signature | Not reachable this way |
| Both halves non-exportable, in two separate elements | No: same reason | Not reachable this way |

The three designs are worked through clause by clause in
`../status/2026-12-13-hybrid-split-designs.md`, which is where the constraint
above was first written down.

## What this decision does not do

- It does not commission the audit. That remains **OWN-5** in the log, a spend
  and procurement decision, and it is the owner's.
- It does not meet condition (2). The software seed stays exportable through
  `Device::seed`, and no device-backed implementation exists
  (`../limitations.md`).
- It does not pick a vendor, an attestation format, a key-ceremony procedure or
  an availability claim for the transparency log (that last one is **OWN-6**).

## References

- `../audit-scope.md` - condition (2) and the acceptance criteria that make it
  checkable rather than a phrase.
- `../status/2026-12-13-own-5-and-own-6-decision-input.md` - the candidate
  platform classes and the single question each has to answer.
- `../status/2026-12-13-hybrid-split-designs.md` - the three designs, measured.
- `../../crates/uvo-hide/src/lib.rs` - the `DeviceSigner` seam a platform plugs
  into, and the only place key material is created.
