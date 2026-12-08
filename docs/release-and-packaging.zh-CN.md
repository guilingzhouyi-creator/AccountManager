# 发布与跨平台打包手册

> [English](release-and-packaging.md) · [简体中文](release-and-packaging.zh-CN.md) · [文档中心](README.zh-CN.md) · [更新日志](../CHANGELOG.zh-CN.md)

**账号管理器 (Account Manager)** 采用严格的平台产物后缀隔离（Windows 使用 `-w`、macOS 使用 `-m`）以及四维版本号碰撞防线，确保每次交付物可验证、可追溯。

---

## 1. 平台源码切分引擎（`scripts/build/slice-platform.mjs`）

执行 `npm run slice:all`（或 `slice:w` / `slice:m`）将在 `dist-packages/` 下生成纯净单平台构建树：

- **`dist-packages/source-windows/`**（`vX.Y.Zw`）：启用 `winreg`、`tauri-winres`、`mimalloc-alloc` 与符号剥离链接参数，对应 `AccountManager-w.exe` 与 `Account-Manager-w.exe`。
- **`dist-packages/source-macos/`**（`vX.Y.Zm`）：彻底剥离 `winreg` 与 `tauri-winres` 等 Windows 专属依赖并开启 `-Wl,-dead_strip`，原生支持 Apple Silicon (`aarch64-apple-darwin`) 与 Intel (`x86_64-apple-darwin`) Universal 2 构建。

---

## 2. 四维版本号防重叠守卫（`scripts/build/version-tracker.mjs`）

打包前 `checkVersionOverlap()` 自动执行四维重叠核查：
1. 平台构建清单 `dist-release/<platform>/RELEASE_INFO.json`
2. `dist-release/<platform>/` 目录下同版本历史安装包/压缩包
3. 全局发布台账 `dist-release/RELEASE_LEDGER.json`
4. Git 仓库已发布的 `vX.Y.Z` 标签

通过 `npm run version:bump`（修订号）、`npm run version:bump:minor`（次版本）或 `npm run version:bump:major`（主版本），可原子化同步 `package.json`、`package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/launcher/Cargo.toml`、`src-tauri/tauri.conf.json` 与 `RELEASE_LEDGER.json`。

---

## 3. 发行制品矩阵与快捷指令

```text
dist-release/
├── RELEASE_LEDGER.json
├── windows/
│   ├── Account-Manager-vX.Y.Z-windows-x64-setup.exe
│   ├── Account-Manager-vX.Y.Z-windows-x64.zip
│   ├── Account-Manager-w.exe
│   ├── AccountManager-w.exe
│   ├── WebView2Loader.dll
│   ├── 快捷方式创建助手.bat / 卸载快捷方式.bat / 使用与安装说明.txt
│   ├── RELEASE_INFO.json
│   └── SHA256SUMS.txt
└── macos/
    ├── AccountManager-m.app
    ├── AccountManager-m-macOS.zip
    ├── Account-Manager-m.tar.gz          # 内含 .app、双架构二进制与 INSTALL-macOS.txt / install-macos.sh
    ├── AccountManager-m / Account-Manager-m
    ├── INSTALL-macOS.txt / install-macos.sh
    ├── RELEASE_INFO.json
    └── SHA256SUMS.txt
```

```powershell
# 本地打包 Windows NSIS 安装包、便携 Zip 与 SHA256SUMS.txt
npm run build:w

# 校验发行产物零调试符号、零 .pdb、零前端 console.* 与无诊断/测试残留
npm run verify:prod

# 同步桌面快捷方式至 dist-release/windows/AccountManager-w.exe
npm run shortcut:update

# 深度回收构建缓存并清理历史过期制品
npm run clean:deep

# 生成本地 CycloneDX 1.5 软件物料清单（SBOM）
node scripts/build/generate-sbom.mjs --platform=windows
```

### CI/CD 供应链安全与自动发布流水线

- **双端持续集成（`.github/workflows/windows-ci.yml`、`.github/workflows/macos-ci.yml`）**：全量采用 SHA 固定版本 Action、`contents: read` 最小权限、`Swatinem/rust-cache` 加速，并执行 `docs:verify`、`oxlint`、双特性 `cargo clippy -D warnings`、单元测试与平台切片核验；macOS Universal 2（`arm64` + `x86_64`）直接在 `macos-latest` 原生 runner 上完成构建，不再依赖远端 Linux 交叉编译机。
- **供应链与仓库安全审计（`.github/workflows/security-audit.yml`）**：每周定时及每次 Push/PR 自动运行 `cargo audit`、`cargo-deny`（`deny.toml`）、`zizmor` 工作流安全扫描、二进制追踪清理及 PR Conventional Commits 校验。
- **不可变双草稿先行发行流水线（`.github/workflows/release.yml`）**：推送带注释 SemVer Tag（`vX.Y.Z`）自动触发，严格校验 `package.json` / `Cargo.toml` / `tauri.conf.json` 与 `CHANGELOG*.md` / `docs/releases/vX.Y.Z.md` 一致性后并行打包 Windows + macOS 制品，生成 CycloneDX 1.5 SBOM 与统一 `SHA256SUMS.txt`，先创建 Draft Release 并签发 SLSA 构建出处证明（`actions/attest-build-provenance`），最后原子转正发布。
