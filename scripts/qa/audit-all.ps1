# ==============================================================================
# Script: scripts/audit-all.ps1
# Role: PowerShell wrapper for scripts/audit-all.mjs
# ==============================================================================
[CmdletBinding()]
param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$RemainingArgs
)

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $repoRoot

$auditJs = Join-Path $repoRoot "scripts\qa\audit-all.mjs"
node $auditJs @RemainingArgs
exit $LASTEXITCODE
