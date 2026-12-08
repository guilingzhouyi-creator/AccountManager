@echo off
chcp 65001 >nul
title 账号管理器 - 快捷方式清理助手

set "SILENT_MODE=0"
if /i "%~1"=="/silent" set "SILENT_MODE=1"

echo ======================================================
echo    账号管理器 (Windows) - 快捷方式清理
echo ======================================================
echo.

powershell.exe -NoProfile -ExecutionPolicy Bypass -Command ^
    "$desktop = [Environment]::GetFolderPath('Desktop'); " ^
    "$shortcutPath = Join-Path $desktop '账号管理器.lnk'; " ^
    "if (Test-Path -LiteralPath $shortcutPath) { Remove-Item -LiteralPath $shortcutPath -Force; Write-Host '已移除桌面快捷方式。' }; " ^
    "Get-ChildItem -LiteralPath $desktop -Filter '*Google*.lnk' -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue; " ^
    "$startMenu = [Environment]::GetFolderPath('Programs'); " ^
    "$startShortcutPath = Join-Path $startMenu '账号管理器.lnk'; " ^
    "if (Test-Path -LiteralPath $startShortcutPath) { Remove-Item -LiteralPath $startShortcutPath -Force; Write-Host '已移除开始菜单快捷方式。' }; " ^
    "Get-ChildItem -LiteralPath $startMenu -Filter '*Google*.lnk' -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue;"

echo.
echo [完成] 快捷方式清理操作已执行完毕。
echo.
if "%SILENT_MODE%"=="0" pause
