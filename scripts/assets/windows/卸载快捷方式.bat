@echo off
chcp 65001 >nul
title Google 账号管理保险箱 - 快捷方式清理助手

echo ======================================================
echo    Google 账号管理保险箱 (Windows) - 快捷方式清理
echo ======================================================
echo.

powershell.exe -NoProfile -ExecutionPolicy Bypass -Command ^
    "$desktop = [Environment]::GetFolderPath('Desktop'); " ^
    "$shortcutPath = Join-Path $desktop 'Google 账号管理保险箱.lnk'; " ^
    "if (Test-Path $shortcutPath) { Remove-Item $shortcutPath -Force; Write-Host '已移除桌面快捷方式。' }; " ^
    "$startMenu = [Environment]::GetFolderPath('Programs'); " ^
    "$startShortcutPath = Join-Path $startMenu 'Google 账号管理保险箱.lnk'; " ^
    "if (Test-Path $startShortcutPath) { Remove-Item $startShortcutPath -Force; Write-Host '已移除开始菜单快捷方式。' }; "

echo.
echo [完成] 快捷方式清理操作已执行完毕。
echo.
pause
