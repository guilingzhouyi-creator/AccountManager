# 三维度全链路工业级规范化改造实施方案 (Tri-Dimensional Standardization Plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 全面落地用户要求的三维度（CI 门禁与构建安全、代码纯净度与现代 Rust 防御、架构模块化与大文件解耦）全链路工业级规范化改造，彻底消除高危技术债务，大幅压降 Auto Review 警告，保障跨平台稳定发布。

**Architecture:** 
1. 安全与 CI 门禁层：构建脚本全面参数化消除命令注入（`SEC-VUL-002`），GitHub Actions CI 挂载 Auto Review 质量门禁；
2. 语言与质量核心层：Rust 2021+ 现代格式化内联绑定，防御性错误处理根除裸 `.unwrap()`，安全数值转换，补齐 `// SAFETY:` 契约证明；
3. 架构解耦层：1200 行单体 `browser.rs` 模块化重构为 `browser/{geo, detector, fingerprint, launcher, mod}.rs`，接口 100% 兼容。

**Tech Stack:** Rust 2021, Tauri 2.0, TypeScript 5.7, Node.js 22, GitHub Actions CI, auto-refactor v0.4.0.

**Spec:** Codebase audit findings from Auto Review and user `/goal` directive for complete tri-dimensional standardization.

---

## Global Constraints

- 严禁破坏现有对外暴露的 Tauri Command API 签名与调用契约。
- 保证 `cargo test --no-default-features` 65+ 项测试 100% 通过。
- 保证 `npm test` 21+ 项测试 100% 通过。
- 保证 Auto Review 质量门禁 `npm run review:gate` 以 Exit Code 0 通过，`newIssues = 0`。
- 所有新增模块必须遵守六字段工业级模块头 `CMT-HDR-001`。
- 保证跨平台构建脚本（Windows / macOS）与平台切片功能正常。

## Review Focus

1. `browser` 模块拆分后，`commands.rs` 和 `main.rs` 中的调用是否无缝过渡，无循环依赖。
2. 消除 `.unwrap()` 时是否正确保留了预期的错误提示与返回分支，不掩盖底层 I/O 故障。
3. `build-platform.mjs` 等脚本参数化后，在 Windows 与 macOS 环境下的命令调用是否健壮。
4. 格式化内联 `{var}` 是否与变量作用域完全一致。
5. Baseline 警告数量是否出现显著收敛且未引入任何阻断项。

---

## Tasks

### Task 1: 构建系统安全与 GitHub Actions CI 质量门禁挂载

**Files:**
- Modify: `scripts/build-platform.mjs`
- Modify: `scripts/remote-verify.mjs`
- Modify: `scripts/slice-platform.mjs`
- Modify: `scripts/auto-review.mjs`
- Modify: `.github/workflows/macos-ci.yml`

- [ ] **Step 1: 改造 `scripts/build-platform.mjs` 消除命令拼接注入 (`SEC-VUL-002`)**
  将 `execSync` 字符串拼接重构为 `spawnSync` / `execFileSync` 参数数组模式，提取通用安全执行包装函数 `safeExec(cmd, args, options)`。

- [ ] **Step 2: 改造 `scripts/remote-verify.mjs` 与 `scripts/slice-platform.mjs`**
  同样将动态命令执行重构为安全参数数组，消除命令拼接警告。

- [ ] **Step 3: 优化 `scripts/auto-review.mjs` 跨环境适配与 CI 门禁**
  增强对环境变量 `AUTO_REFACTOR_ENGINE` 与 CI 虚拟环境路径的识别容错，支持静默或非交互执行。

- [ ] **Step 4: 在 `.github/workflows/macos-ci.yml` 挂载 Auto Review 审查步骤**
  在 CI 流程中拉取 `vscode-extensions/auto-refactor` 并执行 `npm run review:gate`。

- [ ] **Step 5: 验证并提交**
  运行 `node scripts/build-platform.mjs --slice` 确认功能正常，执行 Git 提交。

---

### Task 2: 物理卫生、文件换行与常量化重构

**Files:**
- Modify: `vite.config.ts`
- Modify: `src/utils/sort.ts`
- Modify: `src/utils/parser.ts`
- Modify: `src-tauri/src/logger.rs`

- [ ] **Step 1: 统一代码文件行尾符为标准 LF 并清理 EOF 空行**
  修复 `vite.config.ts`、`src/utils/sort.ts` 等文件的 CRLF 为 LF（消除 `HYG-EOL-001`），规范文件末尾唯一空行（消除 `HYG-TRL-001`）。

- [ ] **Step 2: 规范注释宽度与客观叙述词汇**
  修复超 100 列注释（`CMT-WID-001`），修正 `logger.rs` 等文件中残留的主观词汇（如“终极”替换为“最终保障”，消除 `CMT-TRM-001` / `GOV-SAN-002`）。

- [ ] **Step 3: 提取重复字面量与魔法数字**
  在 `logger.rs`、`parser.ts` 中提取时间常数（`86400`、`3600`、`1000`）与标识常量。

- [ ] **Step 4: 验证并提交**
  运行 `npm test` 与 `npm run review:gate` 确保零错误，执行 Git 提交。

---

### Task 3: Rust 现代性与安全防御改造 (Modernization & Defensive Hardening)

**Files:**
- Modify: `src-tauri/src/logger.rs`
- Modify: `src-tauri/src/dialog.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/crypto.rs`
- Modify: `src-tauri/src/bin/standalone.rs`
- Modify: `src-tauri/build.rs`

- [ ] **Step 1: 全面升级格式化宏为 Rust 2021+ 内联捕获 (`RSM-FORMAT-001`)**
  将 `format!("{}: {}", a, b)` 批量优化为 `format!("{a}: {b}")`。

- [ ] **Step 2: 消除危险裸解包 (`RSM-UNWRAP-001` / `GOV-EXC-002`)**
  对 Mutex 锁使用 `.map_err()` 或语义断言 `.expect("mutex poison invariant")`，对 I/O 与解析使用 `?` 或带详细说明的 fallback。

- [ ] **Step 3: 规范数值类型转换 (`RSM-CAST-001`) 与补齐 `// SAFETY:` 证明 (`RSM-SAF-001`)**
  在 Win32 API / unsafe 块前补充健全的 `// SAFETY:` 契约证明，对无损转换使用 `u64::from(...)`。

- [ ] **Step 4: 运行 Rust 核心测试与 Auto Review**
  执行 `cargo test --no-default-features` 确保 65 个测试全绿，更新 baseline 并验证 gate。

- [ ] **Step 5: 提交**
  执行 Git 提交。

---

### Task 4: 架构解耦与单体大文件重构 (`browser.rs` 模块化)

**Files:**
- Create: `src-tauri/src/browser/mod.rs`
- Create: `src-tauri/src/browser/geo.rs`
- Create: `src-tauri/src/browser/detector.rs`
- Create: `src-tauri/src/browser/fingerprint.rs`
- Create: `src-tauri/src/browser/launcher.rs`
- Remove: `src-tauri/src/browser.rs`

- [ ] **Step 1: 创建子模块目录 `src-tauri/src/browser/` 并迁移 `geo.rs`**
  迁移 `infer_geo_from_node`, `probe_proxy_geo`, `resolve_geo_profile`，扁平化 6 层深层嵌套，采用查表法（Lookup Table）优化圈复杂度。

- [ ] **Step 2: 迁移 `detector.rs`**
  迁移系统默认浏览器探测与 Chromium 可执行路径查找逻辑（`get_system_default_browser`, `find_chromium_executable` 等）。

- [ ] **Step 3: 迁移 `fingerprint.rs`**
  迁移防关联指纹生成与沙箱配置（`generate_fingerprint_config`, `prepare_profile_dir_with_geo` 等）。

- [ ] **Step 4: 迁移 `launcher.rs`**
  迁移启动参数拼装、密码同步与进程拉起（`launch_account_browser`, `build_browser_launch_args` 等）。

- [ ] **Step 5: 组装 `mod.rs` 保持 100% 对外接口兼容**
  在 `mod.rs` 中重导出所有公共 API，并在 `lib.rs` 中透明重导出，确保外部代码无需修改一行。

- [ ] **Step 6: 验证全量编译与测试**
  运行 `cargo test --no-default-features`，验证 65 项测试全部通过。

- [ ] **Step 7: 提交**
  执行 Git 提交。

---

### Task 5: 平台切片、制品封装、远端推送与最终交付

**Files:**
- Update: `dist-packages/source-windows`
- Update: `dist-packages/source-macos`
- Update: `dist-release/windows`
- Update: `.auto-refactor/baseline.json`

- [ ] **Step 1: 运行全量平台切片与生产发布封装**
  执行 `node scripts/build-platform.mjs --slice`，同步切片源码与生产独立运行包。

- [ ] **Step 2: 重新运行 Auto Review 全量扫描与 Baseline Ratchet**
  执行 `npm run review:update-baseline`，统计压降后的警告总数，执行 `npm run review:gate` 验证零新增问题。

- [ ] **Step 3: 推送最新改动至远端 GitHub 仓库**
  执行 `git push origin main`。

- [ ] **Step 4: 汇总成文并完成交付**
  输出完整的改造审计对比报告与交付结论，标记 `<!-- GOAL_COMPLETE -->`。
