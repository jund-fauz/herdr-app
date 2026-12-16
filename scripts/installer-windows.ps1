# Packs a built herdr-app.exe as the Herdr Advanced installer, in dist\.
#   scripts\installer-windows.ps1 [-Exe target\release\herdr-app.exe]
param([string]$Exe = "$PSScriptRoot\..\target\release\herdr-app.exe")
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot\..").Path
$Exe = (Resolve-Path $Exe).Path
$version = (Select-String "$root\Cargo.toml" -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 is needed: winget install JRSoftware.InnoSetup" }
& $iscc /Qp "/DAppVersion=$version" "/DExe=$Exe" "/DOut=$root\dist" "$root\distribution\windows\herdr-advanced.iss"
if ($LASTEXITCODE) { throw "The installer wasn't built (exit $LASTEXITCODE)." }
Get-Item "$root\dist\HerdrAdvanced-Setup-$version.exe"