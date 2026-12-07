# 支持与排障指南（Support）

[English](SUPPORT.md) · [简体中文](SUPPORT.zh-CN.md) · [贡献指南](CONTRIBUTING.zh-CN.md) · [安全策略](SECURITY.zh-CN.md)

请按问题类型选择下方渠道反馈，并注意在上传任何日志前移除个人隐私数据。

| 问题类型 | 反馈渠道 | 建议附带信息 |
| :--- | :--- | :--- |
| **日常使用与功能咨询** | **GitHub Discussions** | 应用版本号（`vX.Y.Zw` / `vX.Y.Zm`）、操作系统、浏览器与代理客户端版本 |
| **缺陷反馈、浏览器拉起或代理嗅探异常** | **GitHub Issues**（`Bug Report` 模板） | 脱敏后的 `GAM_Diagnostic_Report_*.txt` 摘要或相关时间段日志 |
| **新特性与跨平台建议** | **GitHub Issues**（`Feature Request` 模板） | 使用场景、Windows/macOS 行为预期及离线安全影响 |
| **安全漏洞与凭据泄露风险** | **GitHub Security Advisories** *(仅限私密提交)* | 见 [`SECURITY.zh-CN.md`](SECURITY.zh-CN.md) |

## 提交 Issue 前快速自检

```powershell
# 1. 验证独立启动器版本号
.\dist-release\windows\Google-Account-Manager-w.exe --version

# 2. 在应用内导出已自动脱敏的诊断报告包：
#    点击「日志查看器」->「导出完整诊断包」，生成 GAM_Diagnostic_Report_*.txt

# 3. 检查本地日志与崩溃记录位置（切勿上传 *.vault 文件！）
Get-ChildItem "$env:USERPROFILE\.google_account_manager\logs"
```

严禁向公开 Issue 上传 `*.vault` 保险箱文件、含真实密钥的代理配置或未脱敏的 OAuth 授权回调链接。
