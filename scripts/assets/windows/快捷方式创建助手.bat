@echo off
chcp 65001 >nul
title Google 账号管理保险箱 - 桌面快捷方式创建助手

echo ======================================================
echo    Google 账号管理保险箱 (Windows) - 快捷方式助手
echo ======================================================
echo.

set "SCRIPT_DIR=%~dp0"
set "STANDALONE_EXE=%SCRIPT_DIR%Google-Account-Manager-w.exe"
set "CORE_EXE=%SCRIPT_DIR%GoogleAccountManager-w.exe"

if exist "%STANDALONE_EXE%" (
    set "TARGET_EXE=%STANDALONE_EXE%"
) else if exist "%CORE_EXE%" (
    set "TARGET_EXE=%CORE_EXE%"
) else (
    echo [错误] 未在当前目录下找到应用程序可执行文件！
    echo 请确保本脚本与 Google-Account-Manager-w.exe 位于同一目录下。
    echo.
    pause
    exit /b 1
)

echo 目标程序: %TARGET_EXE%
echo 正在创建桌面与开始菜单快捷方式...
echo.

powershell.exe -NoProfile -ExecutionPolicy Bypass -Command ^
    "$wsh = New-Object -ComObject WScript.Shell; " ^
    "$desktop = [Environment]::GetFolderPath('Desktop'); " ^
    "$shortcutPath = Join-Path $desktop 'Google 账号管理保险箱.lnk'; " ^
    "$shortcut = $wsh.CreateShortcut($shortcutPath); " ^
    "$shortcut.TargetPath = '%TARGET_EXE%'; " ^
    "$shortcut.WorkingDirectory = '%SCRIPT_DIR%'; " ^
    "$shortcut.Description = 'Google & ChatGPT 账号管理保险箱'; " ^
    "$shortcut.IconLocation = '%TARGET_EXE%,0'; " ^
    "$shortcut.Save(); " ^
    "$startMenu = [Environment]::GetFolderPath('Programs'); " ^
    "$startShortcutPath = Join-Path $startMenu 'Google 账号管理保险箱.lnk'; " ^
    "$startShortcut = $wsh.CreateShortcut($startShortcutPath); " ^
    "$startShortcut.TargetPath = '%TARGET_EXE%'; " ^
    "$startShortcut.WorkingDirectory = '%SCRIPT_DIR%'; " ^
    "$startShortcut.Description = 'Google & ChatGPT 账号管理保险箱'; " ^
    "$startShortcut.IconLocation = '%TARGET_EXE%,0'; " ^
    "$startShortcut.Save(); "

if %ERRORLEVEL% EQU 0 (
    echo [成功] 快捷方式已成功创建！
    echo  1. 桌面快捷方式: [桌面]\Google 账号管理保险箱.lnk
    echo  2. 开始菜单快捷方式: [开始菜单]\Google 账号管理保险箱.lnk
    echo.
    echo 现在您可以直接从桌面或开始菜单启动应用。
) else (
    echo [警告] 快捷方式创建遇到异常，请尝试右键以管理员身份运行。
)

echo.
pause
