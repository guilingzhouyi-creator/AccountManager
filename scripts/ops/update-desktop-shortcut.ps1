$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$workDir = Join-Path $repoRoot "dist-release\windows"
$targetExe = Join-Path $workDir "AccountManager-w.exe"
if (-not (Test-Path -LiteralPath $targetExe -PathType Leaf)) {
    $fallbackExe = Join-Path $workDir "Account-Manager-w.exe"
    if (Test-Path -LiteralPath $fallbackExe -PathType Leaf) {
        $targetExe = $fallbackExe
    } else {
        throw "Release executable not found under: $workDir"
    }
}

$desktop = [Environment]::GetFolderPath('Desktop')
$zhAppName = ([char]0x8D26) + ([char]0x53F7) + ([char]0x7BA1) + ([char]0x7406) + ([char]0x5668)
$shortcutName = "$zhAppName.lnk"

$packageJsonPath = Join-Path $repoRoot "package.json"
$ver = "v0.2.3"
if (Test-Path -LiteralPath $packageJsonPath -PathType Leaf) {
    try {
        $pkg = Get-Content -LiteralPath $packageJsonPath -Raw | ConvertFrom-Json
        if ($pkg.version) { $ver = "v$($pkg.version)" }
    } catch {}
}
$description = "$zhAppName $ver"

$wsh = New-Object -ComObject WScript.Shell

$legacyLinks = @(Get-ChildItem -LiteralPath $desktop -Filter "*Google*.lnk" -ErrorAction SilentlyContinue)
foreach ($legacy in $legacyLinks) {
    Remove-Item -LiteralPath $legacy.FullName -Force -ErrorAction SilentlyContinue
    Write-Host "Removed legacy shortcut: $($legacy.Name)"
}

$shortcutPath = Join-Path $desktop $shortcutName
$sc = $wsh.CreateShortcut($shortcutPath)
$sc.TargetPath = $targetExe
$sc.WorkingDirectory = $workDir
$sc.IconLocation = "$targetExe,0"
$sc.Description = $description
$sc.Save()
Write-Host "Synchronized shortcut: $shortcutPath -> $targetExe"
