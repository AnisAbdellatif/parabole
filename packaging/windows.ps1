# Builds dist\Parabole-<version>-windows-x64.zip (exe + libmpv-2.dll). Run from a VS developer shell.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value

if (-not $env:MPV_DEV_DIR) { ./packaging/windows-mpv.ps1 }
cargo build --release
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

Remove-Item -Recurse -Force dist -ErrorAction SilentlyContinue
$stage = "dist\Parabole"
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item target\release\parabole.exe $stage
Copy-Item "$env:MPV_DEV_DIR\libmpv-2.dll" $stage
Compress-Archive -Path $stage -DestinationPath "dist\Parabole-$version-windows-x64.zip"
Write-Host "built dist\Parabole-$version-windows-x64.zip"

# Per-user setup.exe (Inno Setup is preinstalled on GitHub's Windows images). Numeric file version: X.Y.Z.slot, slot = beta number, 99 = stable.
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (Test-Path $iscc) {
    $core, $pre = $version -split '-', 2
    $slot = if ($pre -match '(\d+)$') { $Matches[1] } else { '99' }
    & $iscc /Q "/DAppVersion=$version" "/DAppNumVersion=$core.$slot" "/DSourceDir=$PWD\$stage" "/DOutputDir=$PWD\dist" `
        "/DOutputName=Parabole-$version-windows-x64-setup" packaging\windows\installer.iss
    if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed' }
    Write-Host "built dist\Parabole-$version-windows-x64-setup.exe"
} elseif ($env:CI) { throw 'Inno Setup missing on the runner' }
