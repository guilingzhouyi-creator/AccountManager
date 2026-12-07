# Google Account Manager Documentation Hub

> [English](README.md) · [简体中文](README.zh-CN.md) · [Project Root README](../README.md) · [Changelog](../CHANGELOG.md)
>
> Last Verified: 2026-12-07 (`v0.2.3`)

Unified documentation index for **Google Account Manager**, covering offline `.vault` cryptography, isolated fingerprint browser orchestration, Clash/Mihomo proxy integration, AI agent diagnostics, and cross-platform Windows/macOS packaging.

---

## 1. Reading Paths by Role

| Audience | Start Here | Next Step |
| :--- | :--- | :--- |
| **End Users** | [`../README.md`](../README.md) | [`release-and-packaging.md`](release-and-packaging.md) · [`../SUPPORT.md`](../SUPPORT.md) |
| **AI Coding Agents** | [`../AGENTS.md`](../AGENTS.md) · [`agent-guide.md`](agent-guide.md) | [`architecture.md`](architecture.md) |
| **Core Contributors** | [`architecture.md`](architecture.md) · [`security-and-cryptography.md`](security-and-cryptography.md) | [`../CONTRIBUTING.md`](../CONTRIBUTING.md) |
| **Release Maintainers** | [`release-and-packaging.md`](release-and-packaging.md) | [`releases/v0.2.3.md`](releases/v0.2.3.md) · [`../CHANGELOG.md`](../CHANGELOG.md) |

---

## 2. Complete Documentation Layout

```text
GoogleAccountManager/
├── README.{md,zh-CN.md}                        # Overview, pillars, quick start & verification
├── AGENTS.md                                   # Root orientation & toolchain invariants for AI agents
├── CHANGELOG.{md,zh-CN.md}                     # Bilingual release notes (v0.1.0 .. v0.2.3)
├── CONTRIBUTING.{md,zh-CN.md}                  # Engineering guardrails & PR checklist
├── SECURITY.{md,zh-CN.md}                      # Cryptographic & runtime trust boundaries
├── SUPPORT.{md,zh-CN.md}                       # Troubleshooting & support routing
├── CODE_OF_CONDUCT.{md,zh-CN.md}               # Contributor Covenant v2.1
└── docs/
    ├── README.{md,zh-CN.md}                    # This bilingual documentation index
    ├── architecture.{md,zh-CN.md}              # Dual-engine IPC/HTTP, browser & proxy subsystems
    ├── security-and-cryptography.{md,zh-CN.md} # GACV vault format, Argon2id/AES-GCM, CDP & log redaction
    ├── agent-guide.{md,zh-CN.md}               # Agent diagnostics schema, events.jsonl & verification gates
    ├── release-and-packaging.{md,zh-CN.md}     # Platform slicing, version guard & NSIS/macOS bundles
    ├── releases/                               # Immutable SemVer release dossiers (v0.1.0 .. v0.2.3)
    └── archive/plans/                          # Historical implementation planning snapshots
```
