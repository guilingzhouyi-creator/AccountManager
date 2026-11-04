# 全仓高级编程规范与架构深化实施方案 (Tier-1 Advanced Standardization Plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 针对自审中揭示的高级编程规范差距，对全仓进行深度工业化与商业级标准改造：解耦 2070 行单体 `proxy.rs` 为现代化高内聚子模块集群、建立前后端集中式全局常量中枢、实施 Rust 现代内联与强类型安全改造，确保测试矩阵全绿与质量门禁严格通过。

**Architecture:** 
1. **模块化重构层 (`proxy`)**：将 2071 行单体 `proxy.rs` 彻底解耦为 `proxy/{types, discovery, controller, parser, allocator, mod}.rs`，使用查表与策略模式，消除圈复杂度与深层嵌套，对外提供 100% 兼容的 Facade 门面；
2. **常量中枢化层**：在前端建立 `src/constants/index.ts`，在后端建立 `src-tauri/src/constants.rs`，消除全仓 120+ 处硬编码魔法数字与字面量；
3. **语言防御与类型安全层**：全面升级 Rust 2021+ 现代格式化内联 `{var}`，消除剩余裸 `.unwrap()`，补齐模块头 `CMT-HDR-001` 与安全规范；
4. **验证与门禁治理层**：保持 65+ 项 Rust 测试与 21+ 项 TypeScript 测试全绿，重新 Ratchet Auto Review 基线，显著压降告警总数（由 850 进一步压降），验证平台切片构建。

**Tech Stack:** Rust 2021, Tauri 2.0, TypeScript 5.7, Node.js 24, auto-refactor v0.4.0, GitHub Actions CI.

**Spec:** Codebase self-audit findings and user `/goal` directive for complete tier-1 standardization and edge-case hardening.

---

## Global Constraints

- 严禁破坏现有 Tauri Command API 契约与对外暴露的公共函数签名。
- 保证 `cargo test --no-default-features` 测试 100% 通过（65+ 项测试）。
- 保证 `npm test` 测试 100% 通过（21+ 项测试）。
- 保证 Auto Review 质量门禁 `npm run review:gate` 保持 Exit Code 0，`newIssues = 0`。
- 所有新增与重构模块必须遵循六字段工业级模块头规范 `CMT-HDR-001`（宽度 ≤ 100 列）。
- 保证生产全自动切片与构建脚本 `node scripts/build-platform.mjs --slice` 成功执行无警告。

## Review Focus

1. `proxy` 模块拆分后，`commands.rs`, `server.rs`, `browser/launcher.rs` 中的调用是否无缝过渡，无循环依赖。
2. 跨平台（Windows 命名管道 / 注册表 与 Unix socket / scutil）的条件编译是否在全平台完整保留，无边界丢失。
3. 全局常量中枢提取后，原业务逻辑的边界值与时间单位换算（ms vs s）是否 100% 等价。
4. 解耦后每个单文件代码行数严格控制在合理范围（< 500 行）。
5. Baseline 告警数在 850 条的基础上发生显著收敛压降，且零新增任何级别阻断。

---

## Tasks

### Task 1: 建立全仓统一常量中枢 (Constants Centralization)

**Files:**
- Create: `src/constants/index.ts`
- Create: `src-tauri/src/constants.rs`
- Modify: `src/utils/parser.ts`
- Modify: `src/utils/sort.ts`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: 创建前端全局常量中枢 `src/constants/index.ts`**
  集中定义时间常数（`MS_PER_DAY`, `MS_PER_HOUR`, `MS_PER_SECOND`）、业务分隔符、默认日期约束、卡片与表格视图枚举常数。

- [ ] **Step 2: 改造前端 `parser.ts` 与 `sort.ts` 接入常量中枢**
  重构魔法数字与重复字面量，复用常量中枢导出。

- [ ] **Step 3: 创建后端全局常量中枢 `src-tauri/src/constants.rs`**
  集中定义网络超时常量（`TCP_PROBE_TIMEOUT_MS`, `CONTROLLER_TIMEOUT_MS`）、默认端口配置、保险箱头标识与缓存上限。

- [ ] **Step 4: 挂载后端常量并在 `lib.rs` 透明重导出**
  确保全局可用，不产生跨模块冗余定义。

- [ ] **Step 5: 验证并提交**
  运行 `npm test` 与 `cargo check --no-default-features`，执行 Git 提交：
  `feat(constants): 建立前后端统一常量中枢并重构魔法数字`。

---

### Task 2: 架构解耦与单体重构 (`proxy.rs` 领域模块化拆分)

**Files:**
- Create: `src-tauri/src/proxy/types.rs`
- Create: `src-tauri/src/proxy/discovery.rs`
- Create: `src-tauri/src/proxy/controller.rs`
- Create: `src-tauri/src/proxy/parser.rs`
- Create: `src-tauri/src/proxy/allocator.rs`
- Create: `src-tauri/src/proxy/mod.rs`
- Remove: `src-tauri/src/proxy.rs`

- [ ] **Step 1: 创建 `src-tauri/src/proxy/types.rs`**
  迁移数据结构（`ProxyPortInfo`, `ProxyNode`, `SystemProxyInfo`, `DetectedClientInfo`, `ProxyEnvironment`, `ProxyDatabase` 等）与节点过滤常数；编写单元测试。

- [ ] **Step 2: 创建 `src-tauri/src/proxy/discovery.rs`**
  迁移本地端口探测（`is_local_port_open`）、进程枚举（`get_running_process_names`）、客户端识别（`sniff_clients`）以及跨平台系统代理检测（`get_system_proxy`）。

- [ ] **Step 3: 创建 `src-tauri/src/proxy/controller.rs`**
  迁移 HTTP、Windows Named Pipe、Unix Socket 多通道通讯，Chunked 解码器，密钥探测与策略组切换函数（`execute_switch_clash_node` 等）；全面升级为 Rust 2021 内联捕获 `{var}`。

- [ ] **Step 4: 创建 `src-tauri/src/proxy/parser.rs`**
  迁移本地 Clash/Sing-box YAML 与 JSON 配置文件流式扫描与节点解析（`parse_nodes_from_yaml_file` 等）。

- [ ] **Step 5: 创建 `src-tauri/src/proxy/allocator.rs`**
  迁移智能出口探测分配与环境诊断整合入口（`probe_proxy_environment`, `auto_allocate_proxy`）。

- [ ] **Step 6: 创建 `src-tauri/src/proxy/mod.rs` 并移除旧单体 `proxy.rs`**
  统一组装子模块并 `pub use` 所有符号，实现 100% 向后兼容。

- [ ] **Step 7: 验证编译与测试并提交**
  运行 `cargo test --no-default-features`，确保 65 项测试全部通过，执行 Git 提交：
  `refactor(proxy): 解耦 2070 行单体 proxy.rs 为 types/discovery/controller/parser/allocator 架构体系`。

---

### Task 3: 语言现代性、防御性错误处理与代码格式化深化

**Files:**
- Modify: `src-tauri/src/server.rs`
- Modify: `src-tauri/src/vault.rs`
- Modify: `src-tauri/src/main.rs`

- [ ] **Step 1: 优化 `server.rs` 中的格式化宏与错误处理**
  升级为现代格式化内联 `{var}`，消除残留的裸 `.unwrap()`。

- [ ] **Step 2: 优化 `vault.rs` 中的类型转换与防御性校验**
  审查数值转换，消除危险解包，增强边界异常捕获。

- [ ] **Step 3: 优化 `main.rs` 结构与注释放宽**
  治理长方法与深层嵌套，补全模块注释。

- [ ] **Step 4: 运行全量测试矩阵**
  运行 `cargo test --no-default-features` 与 `npm test`。

- [ ] **Step 5: 提交**
  执行 Git 提交：
  `refactor(core): 核心服务层现代格式化升级、防御性错误处理与边界强化`。

---

### Task 4: Auto Review 质量门禁基线收敛与全量切片构建

**Files:**
- Update: `.auto-refactor/baseline.json`
- Update: `dist-packages/source-windows`
- Update: `dist-packages/source-macos`
- Update: `dist-release/windows`

- [ ] **Step 1: 运行全量平台切片与生产发布封装**
  执行 `node scripts/build-platform.mjs --slice`，验证 Windows 独立包与源码切片封装退出码 0。

- [ ] **Step 2: 重新运行 Auto Review 扫描与 Baseline Ratchet**
  执行 `npm run review:update-baseline`，统计告警压降结果；执行 `npm run review:gate` 确保零新增问题（Exit Code 0）。

- [ ] **Step 3: 提交并推送到远端仓库**
  推送至 `origin main`。

---

### Task 5: 最终交付审计与总结

- [ ] **Step 1: 汇总输出前后审计指标对比表**
- [ ] **Step 2: 确认完成并输出 `<!-- GOAL_COMPLETE -->`**
