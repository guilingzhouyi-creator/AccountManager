# 贡献指南（Contributing）

[English](CONTRIBUTING.md) · [简体中文](CONTRIBUTING.zh-CN.md) · [AI Agent 指南](AGENTS.md) · [文档中心](docs/README.zh-CN.md)

感谢为 **账号管理器 (Account Manager)** 贡献代码。鉴于本项目直接处理本地加密保险箱、密钥派生与多实例浏览器凭据隔离，所有变更均需遵循严格的安全性、可靠性与代码卫生标准。

---

## 工程护栏与开发准则

1. **Rust 与 Web 静态零告警与零 Panic 门禁**：
   - Rust 代码（含 `--no-default-features` 核心态、`--features diagnostics,testing` 与默认 `desktop,mimalloc-alloc` 桌面态）强制启用 `unwrap_used`/`expect_used`/`panic`/`unsafe_op_in_unsafe_fn = deny`，并通过 `cargo clippy --all-targets -- -D warnings`。
   - 前端与工程脚本必须通过 `oxlint src scripts tests`、`vue-tsc && vite build` 与 `npm run verify:prod`。
   - 默认发行包严禁携带 `testing` / `diagnostics` 特性、`.pdb` 文件或 COFF 调试符号（`DebugDirectory == 0`）。
2. **密码学与内存安全红线**：
   - 保持 `Argon2id`（`64 MiB` / `t=3` / `p=1`）+ `AES-256-GCM`、`zeroize` 内存清零、`.tmp` + `sync_all` 原子落盘与常量时间比对语义不被削弱。
   - 严禁在日志、测试样本或报错文案中泄露真实密码、2FA 密钥、Bearer Token、Cookie 或用户 `.vault` 数据。
3. **脚本与配置去宿主机硬编码**：
   - 严禁在仓库源码与脚本中硬编码个人盘符路径或主机凭据；路径一律基于 `$PSScriptRoot` / `import.meta.url` 动态解析。
4. **版本号防碰撞与发版秩序**：
   - 发布前使用 `npm run version:bump`（或 `minor` / `major`）原子同步 `package.json`、`package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 与 `dist-release/RELEASE_LEDGER.json`，避免与既有 Git Tag 或发行制品冲突。
5. **双语文档与契约同步**：
   - 所有 Markdown 文件必须保持 UTF-8 无 BOM、单一 EOF 换行、零 `TODO`/`TBD`/`FIXME` 占位符及零本地 `file:///` URI。
   - 变更对外行为、架构或发布流程时，需同步更新成对的 `*.md` / `*.zh-CN.md` 文档及 `CHANGELOG.{md,zh-CN.md}` 中的 `[Unreleased]` 章节。

---

## 提交 PR 前自检清单

请在仓库根目录依次执行以下验证门禁：

```powershell
# 0. 激活仓库 Git Hooks (.githooks/pre-commit & commit-msg)
npm run hooks:install

# 1. 单元测试与前端生产构建
npm test
cargo test --no-default-features --manifest-path src-tauri/Cargo.toml
npm run build

# 2. 零告警静态检查与文档契约门禁
cargo clippy --no-default-features --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
oxlint src scripts tests
npm run docs:verify

# 3. 全仓质量看板与 Auto Review 门禁
npm run audit
npm run review:gate
```

Commit 信息与 PR 标题须遵循 Conventional Commits 规范（`<type>(<scope>): <subject>`）。
