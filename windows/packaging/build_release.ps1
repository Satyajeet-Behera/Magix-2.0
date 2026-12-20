[CmdletBinding()]
param(
    [string]$Version = "1.0.0",
    [switch]$RunTests,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$PackagingDir = $PSScriptRoot
$WindowsDir = Split-Path -Parent $PackagingDir
$RepoRoot = Split-Path -Parent $WindowsDir
$ManifestPath = Join-Path $WindowsDir "Cargo.toml"
$TargetTriple = "x86_64-pc-windows-gnullvm"
$BuiltExe = Join-Path $WindowsDir "target\$TargetTriple\release\freefall-windows.exe"
$StageRoot = Join-Path $PackagingDir "out"
$PortableName = "Magix-Portable-$Version"
$PortableStageDir = Join-Path $StageRoot $PortableName
$ReleaseOutDir = Join-Path $RepoRoot "releases\windows"
$PortableZip = Join-Path $ReleaseOutDir "$PortableName.zip"
$IssPath = Join-Path $PackagingDir "Magix.iss"
$BrainDir = Join-Path $WindowsDir "brain"
$ReadmePath = Join-Path $WindowsDir "README.md"
$IconPath = Join-Path $RepoRoot "assets\brand\windows\magix.ico"
$VendorDir = Join-Path $WindowsDir ".vendor"

function Find-RustLld {
    $candidates = New-Object System.Collections.Generic.List[string]

    $rustcCmd = Get-Command rustc.exe -ErrorAction SilentlyContinue
    if ($null -eq $rustcCmd) {
        $rustcCmd = Get-Command rustc -ErrorAction SilentlyContinue
    }
    if ($null -ne $rustcCmd) {
        $sysroot = (& $rustcCmd.Source --print sysroot 2>$null | Out-String).Trim()
        if ($sysroot) {
            $candidates.Add((Join-Path $sysroot "lib\rustlib\x86_64-pc-windows-gnu\bin\rust-lld.exe"))
            $candidates.Add((Join-Path $sysroot "lib\rustlib\x86_64-pc-windows-gnullvm\bin\rust-lld.exe"))
            $candidates.Add((Join-Path $sysroot "lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe"))
        }
    }

    $rustupToolchains = @()
    if ($env:RUSTUP_HOME) {
        $rustupToolchains += (Join-Path $env:RUSTUP_HOME "toolchains")
    }
    if ($env:USERPROFILE) {
        $rustupToolchains += (Join-Path $env:USERPROFILE ".rustup\toolchains")
    }
    foreach ($toolchainsRoot in ($rustupToolchains | Select-Object -Unique)) {
        if (Test-Path -LiteralPath $toolchainsRoot -PathType Container) {
            $candidates.Add((Join-Path $toolchainsRoot "1.98.1-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\rust-lld.exe"))
            Get-ChildItem -LiteralPath $toolchainsRoot -Directory -ErrorAction SilentlyContinue | ForEach-Object {
                $candidates.Add((Join-Path $_.FullName "lib\rustlib\x86_64-pc-windows-gnu\bin\rust-lld.exe"))
                $candidates.Add((Join-Path $_.FullName "lib\rustlib\x86_64-pc-windows-gnullvm\bin\rust-lld.exe"))
                $candidates.Add((Join-Path $_.FullName "lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe"))
            }
        }
    }

    $pathLld = Get-Command rust-lld.exe -ErrorAction SilentlyContinue
    if ($null -ne $pathLld) {
        $candidates.Add($pathLld.Source)
    }

    foreach ($c in $candidates) {
        if ($c -and (Test-Path -LiteralPath $c -PathType Leaf)) {
            return $c
        }
    }
    return $null
}

function Find-Iscc {
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($null -ne $cmd) {
        return $cmd.Source
    }

    $probePaths = New-Object System.Collections.Generic.List[string]
    if (${env:ProgramFiles(x86)}) {
        $probePaths.Add((Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"))
    }
    if ($env:ProgramFiles) {
        $probePaths.Add((Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe"))
    }
    if ($env:LOCALAPPDATA) {
        $probePaths.Add((Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"))
    }
    foreach ($p in $probePaths) {
        if ($p -and (Test-Path -LiteralPath $p -PathType Leaf)) {
            return $p
        }
    }
    return $null
}

function Copy-FilteredTree {
    param(
        [Parameter(Mandatory = $true)][string]$SourceDir,
        [Parameter(Mandatory = $true)][string]$DestDir
    )

    $excludedDirs = @("__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache", ".scratch", ".venv", ".git")
    New-Item -ItemType Directory -Force -Path $DestDir | Out-Null

    Get-ChildItem -LiteralPath $SourceDir -Force | ForEach-Object {
        if ($_.PSIsContainer) {
            if ($excludedDirs -notcontains $_.Name) {
                Copy-FilteredTree -SourceDir $_.FullName -DestDir (Join-Path $DestDir $_.Name)
            }
        } else {
            if ($_.Extension -notin @(".pyc", ".pyo")) {
                Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $DestDir $_.Name) -Force
            }
        }
    }
}

New-Item -ItemType Directory -Force -Path $StageRoot | Out-Null
New-Item -ItemType Directory -Force -Path $ReleaseOutDir | Out-Null

if (-not $SkipBuild) {
    $cargoArgsCommon = @(
        "--manifest-path", $ManifestPath,
        "--target", $TargetTriple,
        "-p", "freefall-windows",
        "--locked"
    )

    $vendorConfigPath = $null
    if (Test-Path -LiteralPath $VendorDir -PathType Container) {
        $vendorForward = ($VendorDir -replace "\\", "/")
        $vendorConfigPath = Join-Path $StageRoot "vendor-config.toml"
        $vendorToml = @(
            "[source.crates-io]",
            'replace-with = "vendored"',
            "",
            "[source.vendored]",
            "directory = `"$vendorForward`""
        ) -join "`n"
        [System.IO.File]::WriteAllText($vendorConfigPath, $vendorToml, [System.Text.UTF8Encoding]::new($false))
        $cargoArgsCommon += @("--offline", "--config", $vendorConfigPath)
    }

    $rustLld = Find-RustLld
    $prevRustFlags = $env:RUSTFLAGS
    $prevTargetLinker = $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER
    try {
        if ($rustLld) {
            Write-Host "Using rust-lld: $rustLld"
            $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER = $rustLld
        } else {
            Write-Warning "rust-lld.exe not located explicitly; falling back to default linker lookup."
        }
        $env:RUSTFLAGS = "-C linker-flavor=ld.lld -C link-self-contained=yes -C target-feature=+crt-static"

        if ($RunTests) {
            Write-Host "Running Windows unit tests ($TargetTriple)..."
            & cargo test @cargoArgsCommon
            if ($LASTEXITCODE -ne 0) {
                throw "cargo test failed with exit code $LASTEXITCODE"
            }
        }

        Write-Host "Building release binary ($TargetTriple)..."
        & cargo build --release @cargoArgsCommon
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release failed with exit code $LASTEXITCODE"
        }
    }
    finally {
        $env:RUSTFLAGS = $prevRustFlags
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER = $prevTargetLinker
        if ($vendorConfigPath -and (Test-Path -LiteralPath $vendorConfigPath)) {
            Remove-Item -LiteralPath $vendorConfigPath -Force -ErrorAction SilentlyContinue
        }
    }
}

if (-not (Test-Path -LiteralPath $BuiltExe -PathType Leaf)) {
    throw "Expected release binary not found: $BuiltExe"
}

Write-Host "Staging portable package in $PortableStageDir..."
if (Test-Path -LiteralPath $PortableStageDir) {
    Remove-Item -LiteralPath $PortableStageDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $PortableStageDir | Out-Null

Copy-Item -LiteralPath $BuiltExe -Destination (Join-Path $PortableStageDir "freefall-windows.exe") -Force
if (Test-Path -LiteralPath $ReadmePath -PathType Leaf) {
    Copy-Item -LiteralPath $ReadmePath -Destination (Join-Path $PortableStageDir "README.md") -Force
}
if (Test-Path -LiteralPath $IconPath -PathType Leaf) {
    Copy-Item -LiteralPath $IconPath -Destination (Join-Path $PortableStageDir "magix.ico") -Force
}
if (Test-Path -LiteralPath $BrainDir -PathType Container) {
    Copy-FilteredTree -SourceDir $BrainDir -DestDir (Join-Path $PortableStageDir "brain")
} else {
    throw "Expected windows/brain directory not found: $BrainDir"
}

Write-Host "Creating portable zip: $PortableZip..."
if (Test-Path -LiteralPath $PortableZip) {
    Remove-Item -LiteralPath $PortableZip -Force
}
Compress-Archive -Path $PortableStageDir -DestinationPath $PortableZip -CompressionLevel Optimal -Force

$isccPath = Find-Iscc
$setupExe = Join-Path $ReleaseOutDir "Magix-Setup-$Version.exe"
if ($isccPath) {
    Write-Host "Building Inno Setup installer with $isccPath..."
    & $isccPath "/DExeSource=$BuiltExe" "/DMyAppVersion=$Version" $IssPath
    if ($LASTEXITCODE -ne 0) {
        throw "ISCC.exe failed with exit code $LASTEXITCODE"
    }
} else {
    Write-Warning "Inno Setup 6 (ISCC.exe) not found. Portable ZIP created; skipping installer EXE. Install Inno Setup 6 (e.g. 'winget install JRSoftware.InnoSetup') and run: ISCC.exe `"$IssPath`""
}

Write-Host ""
Write-Host "Release packaging summary:"
$exeInfo = Get-Item -LiteralPath $BuiltExe
Write-Host ("  Binary:    {0} ({1:N0} bytes)" -f $exeInfo.FullName, $exeInfo.Length)
$zipInfo = Get-Item -LiteralPath $PortableZip
Write-Host ("  Portable:  {0} ({1:N0} bytes)" -f $zipInfo.FullName, $zipInfo.Length)
if (Test-Path -LiteralPath $setupExe -PathType Leaf) {
    $setupInfo = Get-Item -LiteralPath $setupExe
    Write-Host ("  Installer: {0} ({1:N0} bytes)" -f $setupInfo.FullName, $setupInfo.Length)
}
