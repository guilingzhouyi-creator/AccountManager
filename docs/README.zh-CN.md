# Google Account Manager 文档中心

> [English](README.md) · [简体中文](README.zh-CN.md) · [项目根 README](../README.zh-CN.md) · [更新日志](../CHANGELOG.zh-CN.md)
>
> 最后验证：2026-12-07（`v0.2.3`）

**Google Account Manager** 统一技术文档地图，涵盖离线 `.vault` 密码学规范、多实例指纹浏览器与代理联动架构、AI Agent 诊断契约及 Windows / macOS 跨平台发版打包体系。

---

## 1. 按角色推荐阅读路径

| 读者角色 | 推荐入口 | 进阶阅读 |
| :--- | :--- | :--- |
| **终端用户** | [`../README.zh-CN.md`](../README.zh-CN.md) | [`release-and-packaging.zh-CN.md`](release-and-packaging.zh-CN.md) · [`../SUPPORT.zh-CN.md`](../SUPPORT.zh-CN.md) |
| **AI Coding Agent** | [`../AGENTS.md`](../AGENTS.md) · [`agent-guide.zh-CN.md`](agent-guide.zh-CN.md) | [`architecture.zh-CN.md`](architecture.zh-CN.md) |
| **核心开发者与贡献者** | [`architecture.zh-CN.md`](architecture.zh-CN.md) · [`security-and-cryptography.zh-CN.md`](security-and-cryptography.zh-CN.md) | [`../CONTRIBUTING.zh-CN.md`](../CONTRIBUTING.zh-CN.md) |
| **发版与质量维护者** | [`release-and-packaging.zh-CN.md`](release-and-packaging.zh-CN.md) | [`releases/v0.2.3.md`](releases/v0.2.3.md) · [`../CHANGELOG.zh-CN.md`](../CHANGELOG.zh-CN.md) |

---

## 2. 仓库文档全貌

```text
GoogleAccountManager/
├── README.{md,zh-CN.md}                        # 项目总览、核心保障、快速开始与自检命令
├── AGENTS.md                                   # AI Agent 根目录导读与 R 盘工具链约定
├── CHANGELOG.{md,zh-CN.md}                     # 双语版本更新日志（v0.1.0 .. v0.2.3）
├── CONTRIBUTING.{md,zh-CN.md}                  # 工程护栏与 PR 门禁清单
├── SECURITY.{md,zh-CN.md}                      # 密码学边界与漏洞披露策略
├── SUPPORT.{md,zh-CN.md}                       # 问题分流与自诊断指南
├── CODE_OF_CONDUCT.{md,zh-CN.md}               # 贡献者行为准则
└── docs/
    ├── README.{md,zh-CN.md}                    # 当前双语文档索引
    ├── architecture.{md,zh-CN.md}              # 双通道通信、前端组合式层与 Rust 子系统架构
    ├── security-and-cryptography.{md,zh-CN.md} # GACV 保险箱格式、Argon2id/AES-GCM、CDP 与脱敏规则
    ├── agent-guide.{md,zh-CN.md}               # Agent 诊断报告 Schema、events.jsonl 与门禁命令
    ├── release-and-packaging.{md,zh-CN.md}     # 平台源码切片、四维版本防撞与安装包分发
    ├── releases/                               # 不可变版本发布档案（v0.1.0 .. v0.2.3）
    └── archive/plans/                          # 历史开发阶段设计归档
```
