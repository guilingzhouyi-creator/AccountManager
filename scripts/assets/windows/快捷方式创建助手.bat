@echo off
chcp 65001 >nul
title 账号管理器 - 桌面快捷方式创建助手

set "SILENT_MODE=0"
if /i "%~1"=="/silent" set "SILENT_MODE=1"

echo ======================================================
echo    账号管理器 (Windows) - 快捷方式助手
echo ======================================================
echo.

set "SCRIPT_DIR=%~dp0"
set "STANDALONE_EXE=%SCRIPT_DIR%Account-Manager-w.exe"
set "CORE_EXE=%SCRIPT_DIR%AccountManager-w.exe"

if exist "%CORE_EXE%" (
    set "TARGET_EXE=%CORE_EXE%"
) else if exist "%STANDALONE_EXE%" (
    set "TARGET_EXE=%STANDALONE_EXE%"
) else (
    echo [错误] 未在当前目录下找到应用程序可执行文件！
    echo 请确保本脚本与 AccountManager-w.exe 或 Account-Manager-w.exe 位于同一目录下。
    echo.
    if "%SILENT_MODE%"=="0" pause
    exit /b 1
)

echo 目标程序: %TARGET_EXE%
echo 正在创建桌面与开始菜单快捷方式...
echo.

powershell.exe -NoProfile -ExecutionPolicy Bypass -Command ^
    "$targetExe = $env:TARGET_EXE; " ^
    "$workDir = $env:SCRIPT_DIR; " ^
    "$wsh = New-Object -ComObject WScript.Shell; " ^
    "$desktop = [Environment]::GetFolderPath('Desktop'); " ^
    "Get-ChildItem -LiteralPath $desktop -Filter '*Google*.lnk' -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue; " ^
    "$shortcutPath = Join-Path $desktop '账号管理器.lnk'; " ^
    "$shortcut = $wsh.CreateShortcut($shortcutPath); " ^
    "$shortcut.TargetPath = $targetExe; " ^
    "$shortcut.WorkingDirectory = $workDir; " ^
    "$shortcut.Description = '账号管理器 (Account Manager)'; " ^
    "$shortcut.IconLocation = ($targetExe + ',0'); " ^
    "$shortcut.Save(); " ^
    "$startMenu = [Environment]::GetFolderPath('Programs'); " ^
    "Get-ChildItem -LiteralPath $startMenu -Filter '*Google*.lnk' -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue; " ^
    "$startShortcutPath = Join-Path $startMenu '账号管理器.lnk'; " ^
    "$startShortcut = $wsh.CreateShortcut($startShortcutPath); " ^
    "$startShortcut.TargetPath = $targetExe; " ^
    "$startShortcut.WorkingDirectory = $workDir; " ^
    "$startShortcut.Description = '账号管理器 (Account Manager)'; " ^
    "$startShortcut.IconLocation = ($targetExe + ',0'); " ^
    "$startShortcut.Save();"

if %ERRORLEVEL% EQU 0 (
    echo [成功] 快捷方式已成功创建！
    echo  1. 桌面快捷方式: [桌面]\账号管理器.lnk
    echo  2. 开始菜单快捷方式: [开始菜单]\账号管理器.lnk
    echo.
    echo 现在您可以直接从桌面或开始菜单启动应用。
) else (
    echo [警告] 快捷方式创建遇到异常，请尝试右键以管理员身份运行。
)

echo.
if "%SILENT_MODE%"=="0" pause
