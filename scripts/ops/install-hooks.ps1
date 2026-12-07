# ==============================================================================
# Script: scripts/install-hooks.ps1
# Role: One-click installer for git hooks in google-account-manager
# ==============================================================================

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $repoRoot

git config core.hooksPath .githooks
if ($LASTEXITCODE -eq 0) {
    Write-Host "✔ [Git Hooks] 成功配置本地 Git Hooks 路径为: .githooks" -ForegroundColor Green
    Write-Host "  已激活门禁: pre-commit (测试与编译守卫), commit-msg (语义化提交校验)" -ForegroundColor Cyan
} else {
    Write-Host "✖ [Git Hooks] 配置失败，退出码: $LASTEXITCODE" -ForegroundColor Red
    exit 1
}
