# Account Manager Documentation Hub

> [English](README.md) · [简体中文](README.zh-CN.md) · [Project Root README](../README.md) · [Changelog](../CHANGELOG.md)
>
> Last Verified: 2026-12-08 (`v0.3.0`)

Unified documentation index for **Account Manager**, covering offline `.vault` cryptography, isolated fingerprint browser orchestration, Clash/Mihomo proxy integration, runtime logging, and cross-platform Windows/macOS packaging.

---

## 1. Reading Paths by Role

| Audience | Start Here | Next Step |
| :--- | :--- | :--- |
| **End Users** | [`../README.md`](../README.md) | [`release-and-packaging.md`](release-and-packaging.md) · [`../SUPPORT.md`](../SUPPORT.md) |
| **AI Coding Agents** | [`../AGENTS.md`](../AGENTS.md) · [`agent-guide.md`](agent-guide.md) | [`architecture.md`](architecture.md) |
| **Core Contributors** | [`architecture.md`](architecture.md) · [`security-and-cryptography.md`](security-and-cryptography.md) | [`../CONTRIBUTING.md`](../CONTRIBUTING.md) |
| **Release Maintainers** | [`release-and-packaging.md`](release-and-packaging.md) | [`releases/v0.3.0.md`](releases/v0.3.0.md) · [`../CHANGELOG.md`](../CHANGELOG.md) |

---

## 2. Complete Documentation Layout

```text
AccountManager/
├── README.{md,zh-CN.md}                        # Overview, pillars, quick start & verification
├── AGENTS.md                                   # Root orientation & toolchain invariants for AI agents
├── CHANGELOG.{md,zh-CN.md}                     # Bilingual release notes (v0.1.0 .. v0.3.0)
├── CONTRIBUTING.{md,zh-CN.md}                  # Engineering guardrails & PR checklist
├── SECURITY.{md,zh-CN.md}                      # Cryptographic & runtime trust boundaries
├── SUPPORT.{md,zh-CN.md}                       # Troubleshooting & support routing
├── CODE_OF_CONDUCT.{md,zh-CN.md}               # Contributor Covenant v2.1
└── docs/
    ├── README.{md,zh-CN.md}                    # This bilingual documentation index
    ├── architecture.{md,zh-CN.md}              # Dual-engine IPC/HTTP, browser & proxy subsystems
    ├── security-and-cryptography.{md,zh-CN.md} # AMVT v2 AAD vault format, Argon2id/AES-GCM, CDP & log redaction
    ├── agent-guide.{md,zh-CN.md}               # Logging schema, events.jsonl, verify:prod & verification gates
    ├── release-and-packaging.{md,zh-CN.md}     # Platform slicing, version guard & NSIS/macOS bundles
    ├── releases/                               # Immutable SemVer release dossiers (v0.1.0 .. v0.3.0)
    └── archive/plans/                          # Historical implementation planning snapshots
```
