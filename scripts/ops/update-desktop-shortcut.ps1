$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$workDir = Join-Path $repoRoot "dist-release\windows"
$targetExe = Join-Path $workDir "GoogleAccountManager-w.exe"
if (-not (Test-Path -LiteralPath $targetExe -PathType Leaf)) {
    $fallbackExe = Join-Path $workDir "Google-Account-Manager-w.exe"
    if (Test-Path -LiteralPath $fallbackExe -PathType Leaf) {
        $targetExe = $fallbackExe
    } else {
        throw "Release executable not found under: $workDir"
    }
}

$desktop = [Environment]::GetFolderPath('Desktop')
$zhVaultSuffix = ([char]0x8D26) + ([char]0x53F7) + ([char]0x7BA1) + ([char]0x7406) + ([char]0x4FDD) + ([char]0x9669) + ([char]0x7BB1)
$shortcutName = "Google $zhVaultSuffix.lnk"

$packageJsonPath = Join-Path $repoRoot "package.json"
$ver = "v0.2.3"
if (Test-Path -LiteralPath $packageJsonPath -PathType Leaf) {
    try {
        $pkg = Get-Content -LiteralPath $packageJsonPath -Raw | ConvertFrom-Json
        if ($pkg.version) { $ver = "v$($pkg.version)" }
    } catch {}
}
$description = "Google & ChatGPT $zhVaultSuffix $ver"

$wsh = New-Object -ComObject WScript.Shell

$links = @(Get-ChildItem -LiteralPath $desktop -Filter "*Google*.lnk" -ErrorAction SilentlyContinue)
if ($links.Count -eq 0) {
    $shortcutPath = Join-Path $desktop $shortcutName
    $sc = $wsh.CreateShortcut($shortcutPath)
    $sc.TargetPath = $targetExe
    $sc.WorkingDirectory = $workDir
    $sc.IconLocation = "$targetExe,0"
    $sc.Description = $description
    $sc.Save()
    Write-Host "Created new shortcut: $shortcutPath -> $targetExe"
} else {
    foreach ($lnk in $links) {
        $sc = $wsh.CreateShortcut($lnk.FullName)
        $sc.TargetPath = $targetExe
        $sc.WorkingDirectory = $workDir
        $sc.IconLocation = "$targetExe,0"
        $sc.Description = $description
        $sc.Save()
        Write-Host "Updated: $($lnk.Name) -> $($sc.TargetPath)"
    }
}
