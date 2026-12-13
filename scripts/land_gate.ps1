<#
UVO land gate — the command `agentq land` runs before it merges this repository.

It runs the commands the repository's own Definition of Done names
(`governance/LEVELS.md`): the workspace test suite, the differential conformance
gate, the specification-status gate and the four cheap document guards (the audit
scope, the key-material sites, the decision records and the owner rows). The
mutation and formal jobs are heavier and live in CI
(`.github/workflows/ci.yml`), so a land slot does not carry them.

Set UVO_SKIP_PUSH_CHECKS=1 to skip — the same escape used for a documentation-only
land.

Declared in `bin/agentq-config.json` as `landGate.uvo`. Exit non-zero to block.
#>
$ErrorActionPreference = 'Continue'
Set-Location (git rev-parse --show-toplevel)

if ($env:UVO_SKIP_PUSH_CHECKS -eq '1') {
  Write-Host 'land_gate: skipped by UVO_SKIP_PUSH_CHECKS'
  exit 0
}

Write-Host 'land_gate: cargo test --workspace'
& cargo test --workspace
if ($LASTEXITCODE -ne 0) {
  [Console]::Error.WriteLine('land_gate: workspace tests failed')
  exit 1
}

Write-Host 'land_gate: node conformance/harness/run.mjs --require-complete'
& node conformance/harness/run.mjs --require-complete
if ($LASTEXITCODE -ne 0) {
  [Console]::Error.WriteLine('land_gate: the differential conformance gate failed')
  exit 1
}

Write-Host 'land_gate: node scripts/check-spec-status.mjs'
& node scripts/check-spec-status.mjs
if ($LASTEXITCODE -ne 0) {
  [Console]::Error.WriteLine('land_gate: the specification-status gate failed')
  exit 1
}

# The two document guards are as cheap as the gate above and they answer the same
# kind of question: does the tree still say something true? A stale reference in
# `docs/audit-scope.md`, or a new place that materialises signing key material
# without saying why, is worth catching before the CI round trip. The heavier
# checks (mutation, formal, the site build) stay in CI.
Write-Host 'land_gate: node scripts/check-audit-scope-symbols.mjs'
& node scripts/check-audit-scope-symbols.mjs
if ($LASTEXITCODE -ne 0) {
  [Console]::Error.WriteLine('land_gate: the audit-scope reference gate failed')
  exit 1
}

Write-Host 'land_gate: node scripts/check-key-material-sites.mjs'
& node scripts/check-key-material-sites.mjs
if ($LASTEXITCODE -ne 0) {
  [Console]::Error.WriteLine('land_gate: the key-material sites gate failed')
  exit 1
}

Write-Host 'land_gate: node scripts/check-verify-coverage.mjs'
& node scripts/check-verify-coverage.mjs
if ($LASTEXITCODE -ne 0) {
  [Console]::Error.WriteLine('land_gate: the verifier-coverage gate failed')
  exit 1
}

Write-Host 'land_gate: node scripts/check-decision-records.mjs'
& node scripts/check-decision-records.mjs
if ($LASTEXITCODE -ne 0) {
  [Console]::Error.WriteLine('land_gate: the decision-records gate failed')
  exit 1
}

Write-Host 'land_gate: node scripts/check-owner-rows.mjs'
& node scripts/check-owner-rows.mjs
if ($LASTEXITCODE -ne 0) {
  [Console]::Error.WriteLine('land_gate: the owner-rows gate failed')
  exit 1
}

Write-Host 'land_gate: OK'
exit 0
