<#
UVO land gate — the command `agentq land` runs before it merges this repository.

It runs the commands the repository's own Definition of Done names
(`governance/LEVELS.md`): the workspace test suite, the differential conformance
gate and the specification-status gate. The mutation and formal jobs are heavier
and live in CI (`.github/workflows/ci.yml`), so a land slot does not carry them.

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

Write-Host 'land_gate: OK'
exit 0
