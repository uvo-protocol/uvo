# 0001 - The decision log

Row: `GD-0001` in `../../governance/DECISIONS.md` (2026-12-07, accepted).
This is the founding meta-decision: it fixes where decisions are recorded, not
what the protocol permits.

## The decision

`../../governance/DECISIONS.md` is the log of decided questions, and every
decision that changes what the specification permits carries a numbered record
in this directory as well as a row in that log. The record carries the reasoning
and the evidence; the row carries the one-line decision a reader scans.

## Why it exists

A standard that cannot show why it changed is not auditable. A reader has to be
able to answer "when did this rule appear, on what grounds, and what did it
replace" without reconstructing it from a commit history: the log answers the
first and the last question, the record answers the middle one.

## What it fixes

- One place for the decisions taken: `../../governance/DECISIONS.md`, with the
  rules for adding one in the same file (`## Adding an entry`).
- One place for the reasoning and the evidence behind each of them: this
  directory.
- The two are kept in step mechanically, not by discipline:
  `../../scripts/check-decision-records.mjs` requires every `GD-` row to name a
  record file that exists, and every record file to be named by a row. The check
  was added on 2026-12-13; the pair it guards was correct that day (16 rows, 16
  records, no orphan), so the guard is a ratchet and not a repair.

## What it does not decide

The first ten decisions (`D1`..`D10` in the same file) were taken from the
research synthesis (`../01-research-synthesis.md` section 6) and are recorded as
rows only: they predate this convention and their rationale lives in that
document. For the `GD-` series every row has a file here, and the series starts
at `0002` only because `0001` is this convention itself, whose record is the
file you are reading.

## References

- `../../governance/DECISIONS.md` - the log, and `## Adding an entry`.
- `../../governance/README.md` - how a normative change is made.
- `../../scripts/check-decision-records.mjs` - the guard over the pair.
