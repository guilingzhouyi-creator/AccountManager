#!/usr/bin/env bash
# ==============================================================================
# Script: scripts/install-hooks.sh
# Role: One-click installer for git hooks in google-account-manager
# ==============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

cd "$REPO_ROOT"
git config core.hooksPath .githooks
chmod +x .githooks/* 2>/dev/null || true

echo "✔ [Git Hooks] 成功配置本地 Git Hooks 路径为: .githooks"
echo "  已激活门禁: pre-commit (测试与编译守卫), commit-msg (语义化提交校验)"
