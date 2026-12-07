# Support & Troubleshooting Channels

[English](SUPPORT.md) · [简体中文](SUPPORT.zh-CN.md) · [Contributing](CONTRIBUTING.md) · [Security Policy](SECURITY.md)

Use the appropriate channel below so maintainers can diagnose issues quickly without exposing private credentials.

| Topic | Where to Go | What to Include |
| :--- | :--- | :--- |
| **Usage Questions & Workflow Tips** | **GitHub Discussions** | Version (`vX.Y.Zw` / `vX.Y.Zm`), OS version, view/proxy setup |
| **Bugs, Browser Launch or Proxy Detection Issues** | **GitHub Issues** (`Bug Report`) | Redacted `GAM_Diagnostic_Report_*.txt` or `events.jsonl` excerpt, browser/proxy client version |
| **Feature Proposals** | **GitHub Issues** (`Feature Request`) | Use case, Windows/macOS parity impact, offline safety notes |
| **Security Vulnerabilities** | **GitHub Security Advisories** *(private)* | See [`SECURITY.md`](SECURITY.md) |

## Self-Diagnosis Before Opening an Issue

```powershell
# 1. Verify standalone launcher version cleanly
.\dist-release\windows\Google-Account-Manager-w.exe --version

# 2. Export a redacted diagnostic bundle inside the app:
#    Log Viewer Modal -> "导出完整诊断包" (writes sanitized GAM_Diagnostic_Report_*.txt)

# 3. Inspect user runtime home (never attach *.vault files!)
Get-ChildItem "$env:USERPROFILE\.google_account_manager\logs"
```

Never attach `.vault` files, unredacted `proxy_db.json` secrets, or raw OAuth redirect URLs containing authorization codes to public tickets.
