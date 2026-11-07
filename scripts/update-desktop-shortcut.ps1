$targetExe = "C:\CODE_game-development\google-account-manager\dist-release\windows\GoogleAccountManager-w.exe"
$workDir = "C:\CODE_game-development\google-account-manager\dist-release\windows"
$desktop = [Environment]::GetFolderPath('Desktop')

$packageJsonPath = Join-Path $PSScriptRoot "..\package.json"
$ver = "v0.2.1"
if (Test-Path $packageJsonPath) {
    try {
        $pkg = Get-Content $packageJsonPath -Raw | ConvertFrom-Json
        if ($pkg.version) { $ver = "v$($pkg.version)" }
    } catch {}
}

$wsh = New-Object -ComObject WScript.Shell

$links = Get-ChildItem -Path $desktop -Filter "*Google*.lnk"
if ($links.Count -eq 0) {
    $sc = $wsh.CreateShortcut("$desktop\Google 账号管理保险箱.lnk")
    $sc.TargetPath = $targetExe
    $sc.WorkingDirectory = $workDir
    $sc.IconLocation = "$targetExe,0"
    $sc.Description = "Google & ChatGPT 账号管理保险箱 $ver"
    $sc.Save()
    Write-Host "Created new shortcut: $desktop\Google 账号管理保险箱.lnk"
} else {
    foreach ($lnk in $links) {
        $sc = $wsh.CreateShortcut($lnk.FullName)
        $sc.TargetPath = $targetExe
        $sc.WorkingDirectory = $workDir
        $sc.IconLocation = "$targetExe,0"
        $sc.Description = "Google & ChatGPT 账号管理保险箱 $ver"
        $sc.Save()
        Write-Host "Updated: $($lnk.Name) -> $($sc.TargetPath)"
    }
}
