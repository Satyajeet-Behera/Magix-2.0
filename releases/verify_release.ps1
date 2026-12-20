[CmdletBinding()]
param(
    [string]$Version = "1.0.0",
    [string]$DeviceSerial = "",
    [switch]$RequireSetupExe,
    [switch]$SkipAdbInstall,
    [switch]$SkipWindowsSelfTest
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$ReleasesDir = $PSScriptRoot
$RepoRoot = Split-Path -Parent $ReleasesDir
$AndroidDir = Join-Path $RepoRoot "android"
$WindowsDir = Join-Path $RepoRoot "windows"

$WindowsExe = Join-Path $WindowsDir "target\x86_64-pc-windows-gnullvm\release\freefall-windows.exe"
$WindowsPortableZip = Join-Path $ReleasesDir "windows\Magix-Portable-$Version.zip"
$WindowsSetupExe = Join-Path $ReleasesDir "windows\Magix-Setup-$Version.exe"
$AndroidApk = Join-Path $ReleasesDir "android\Magix-$Version-release.apk"
$AndroidAab = Join-Path $ReleasesDir "android\Magix-$Version-release.aab"
$Sha256SumsPath = Join-Path $ReleasesDir "SHA256SUMS.txt"

function Get-AndroidSdkDir {
    foreach ($envVar in @($env:ANDROID_HOME, $env:ANDROID_SDK_ROOT)) {
        if (-not [string]::IsNullOrWhiteSpace($envVar) -and (Test-Path -LiteralPath $envVar -PathType Container)) {
            return $envVar
        }
    }

    $localProps = Join-Path $AndroidDir "local.properties"
    if (Test-Path -LiteralPath $localProps -PathType Leaf) {
        $lines = Get-Content -LiteralPath $localProps
        if ($null -ne $lines) {
            foreach ($line in $lines) {
                if ($line -match '^\s*sdk\.dir\s*=\s*(.+)$') {
                    $candidate = $Matches[1].Trim().Replace('\:', ':').Replace('\\', '\')
                    if (Test-Path -LiteralPath $candidate -PathType Container) {
                        return $candidate
                    }
                }
            }
        }
    }

    if ($env:LOCALAPPDATA) {
        $defaultSdk = Join-Path $env:LOCALAPPDATA "Android\Sdk"
        if (Test-Path -LiteralPath $defaultSdk -PathType Container) {
            return $defaultSdk
        }
    }

    return $null
}

function Resolve-ApkSigner {
    $cmd = Get-Command apksigner -ErrorAction SilentlyContinue
    if ($null -ne $cmd) {
        return $cmd.Source
    }

    $sdkDir = Get-AndroidSdkDir
    if ($sdkDir) {
        $buildToolsDir = Join-Path $sdkDir "build-tools"
        if (Test-Path -LiteralPath $buildToolsDir -PathType Container) {
            $apksigner = Get-ChildItem -LiteralPath $buildToolsDir -Directory -ErrorAction SilentlyContinue |
                Sort-Object -Property {
                    $ver = $null
                    if ([version]::TryParse(($_.Name -replace '[^0-9.].*$', ''), [ref]$ver)) {
                        $ver
                    } else {
                        [version]"0.0.0"
                    }
                } -Descending |
                ForEach-Object { Join-Path $_.FullName "apksigner.bat" } |
                Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
                Select-Object -First 1
            if ($apksigner) {
                return $apksigner
            }
        }
    }

    throw "Could not locate apksigner or apksigner.bat. Install Android SDK Build-Tools or add it to PATH."
}

function Resolve-Adb {
    $cmd = Get-Command adb -ErrorAction SilentlyContinue
    if ($null -ne $cmd) {
        return $cmd.Source
    }

    $sdkDir = Get-AndroidSdkDir
    if ($sdkDir) {
        $adbExe = Join-Path $sdkDir "platform-tools\adb.exe"
        if (Test-Path -LiteralPath $adbExe -PathType Leaf) {
            return $adbExe
        }
    }

    throw "Could not locate adb.exe. Install Android SDK Platform-Tools or add adb to PATH."
}

function Get-RepoRelativeUnixPath {
    param(
        [Parameter(Mandatory = $true)][string]$FullPath
    )

    $rootNormalized = [System.IO.Path]::GetFullPath($RepoRoot).TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
    $fileNormalized = [System.IO.Path]::GetFullPath($FullPath)
    if ($fileNormalized.StartsWith($rootNormalized, [System.StringComparison]::OrdinalIgnoreCase)) {
        return ($fileNormalized.Substring($rootNormalized.Length) -replace '\\', '/')
    }
    return ($fileNormalized -replace '\\', '/')
}

function Invoke-NativeAllowStderr {
    param(
        [Parameter(Mandatory = $true)][string]$Executable,
        [Parameter(Mandatory = $true)][string[]]$Arguments
    )

    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $output = & $Executable @Arguments 2>&1 | ForEach-Object { "$_" }
        $exitCode = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prevEap
    }
    return [PSCustomObject]@{
        ExitCode = $exitCode
        Output   = ($output -join [Environment]::NewLine)
    }
}

Push-Location $RepoRoot
try {
    Write-Host "=== Magix v$Version Release Verification ===" -ForegroundColor Cyan

    # 1. Check git status and ensure sensitive/release artifacts are excluded & untracked
    Write-Host "[1/5] Checking git status and .gitignore exclusions..." -ForegroundColor Cyan
    $gitCmd = Get-Command git -ErrorAction SilentlyContinue
    if ($null -eq $gitCmd) {
        throw "git command not found on PATH."
    }

    & $gitCmd.Source status --short --branch
    if ($LASTEXITCODE -ne 0) {
        throw "git status failed with exit code $LASTEXITCODE"
    }

    $trackedFiles = @(& $gitCmd.Source ls-files)
    if ($LASTEXITCODE -ne 0) {
        throw "git ls-files failed with exit code $LASTEXITCODE"
    }
    $forbiddenTracked = @(
        $trackedFiles | Where-Object {
            $_ -match '(^|/)keystore\.properties$' -or
            $_ -match '\.(jks|keystore|exe|apk|aab)$' -or
            $_ -match '^releases/windows/.*\.zip$'
        }
    )
    if ($forbiddenTracked.Count -gt 0) {
        throw ("Forbidden secret or binary files are tracked by git: " + ($forbiddenTracked -join ", "))
    }

    $ignoreProbes = @(
        "android/keystore.properties",
        "android/keystore/magix-release.jks",
        "releases/windows/Magix-Portable-$Version.zip",
        "releases/windows/Magix-Setup-$Version.exe",
        "releases/android/Magix-$Version-release.apk",
        "releases/android/Magix-$Version-release.aab"
    )
    foreach ($probe in $ignoreProbes) {
        $ignoreRes = Invoke-NativeAllowStderr -Executable $gitCmd.Source -Arguments @("check-ignore", "-q", $probe)
        if ($ignoreRes.ExitCode -ne 0) {
            throw ".gitignore rule check failed: '$probe' is not ignored by git."
        }
    }
    Write-Host "      git status clean of tracked secrets/binaries and .gitignore rules verified." -ForegroundColor Green

    # 2. Verify release binaries and archives exist and are non-empty
    Write-Host "[2/5] Verifying release binaries and archives..." -ForegroundColor Cyan
    $requiredArtifacts = @(
        @{ Label = "Windows release binary"; Path = $WindowsExe },
        @{ Label = "Windows portable zip"; Path = $WindowsPortableZip },
        @{ Label = "Android release APK"; Path = $AndroidApk },
        @{ Label = "Android release AAB"; Path = $AndroidAab }
    )

    $verifiedArtifacts = New-Object System.Collections.Generic.List[string]
    foreach ($item in $requiredArtifacts) {
        if (-not (Test-Path -LiteralPath $item.Path -PathType Leaf)) {
            throw "Missing required release artifact ($($item.Label)): $($item.Path). Run the platform build_release.ps1 script first."
        }
        $fileInfo = Get-Item -LiteralPath $item.Path
        if ($fileInfo.Length -le 0) {
            throw "Release artifact is empty (0 bytes): $($item.Path)"
        }
        Write-Host ("      OK: {0} ({1:N0} bytes)" -f (Get-RepoRelativeUnixPath $item.Path), $fileInfo.Length) -ForegroundColor Green
        $verifiedArtifacts.Add($item.Path)
    }

    if (Test-Path -LiteralPath $WindowsSetupExe -PathType Leaf) {
        $setupInfo = Get-Item -LiteralPath $WindowsSetupExe
        if ($setupInfo.Length -le 0) {
            throw "Windows installer EXE is empty (0 bytes): $WindowsSetupExe"
        }
        Write-Host ("      OK: {0} ({1:N0} bytes)" -f (Get-RepoRelativeUnixPath $WindowsSetupExe), $setupInfo.Length) -ForegroundColor Green
        $verifiedArtifacts.Add($WindowsSetupExe)
    } elseif ($RequireSetupExe) {
        throw "Missing required Windows installer (-RequireSetupExe): $WindowsSetupExe"
    } else {
        Write-Warning "Optional Inno Setup installer not present (ISCC.exe not run): $WindowsSetupExe"
    }

    if (-not $SkipWindowsSelfTest) {
        Write-Host "      Running Windows binary self-test..." -ForegroundColor DarkCyan
        & $WindowsExe --self-test
        if ($LASTEXITCODE -ne 0) {
            throw "Windows binary --self-test failed with exit code $LASTEXITCODE"
        }
    }

    # 3. Verify Android release APK signature with apksigner
    Write-Host "[3/5] Verifying Android release APK signature with apksigner..." -ForegroundColor Cyan
    $apkSignerExe = Resolve-ApkSigner
    & $apkSignerExe verify --print-certs $AndroidApk
    if ($LASTEXITCODE -ne 0) {
        throw "apksigner verify failed with exit code $LASTEXITCODE for $AndroidApk"
    }
    Write-Host "      apksigner verify passed." -ForegroundColor Green

    # 4. Write releases/SHA256SUMS.txt from actual artifact hashes
    Write-Host "[4/5] Writing releases/SHA256SUMS.txt from actual artifact hashes..." -ForegroundColor Cyan
    $hashLines = New-Object System.Collections.Generic.List[string]
    foreach ($artifactPath in ($verifiedArtifacts | Sort-Object { Get-RepoRelativeUnixPath $_ })) {
        $hash = (Get-FileHash -LiteralPath $artifactPath -Algorithm SHA256).Hash.ToLowerInvariant()
        $relPath = Get-RepoRelativeUnixPath $artifactPath
        $hashLines.Add("$hash  $relPath")
    }
    $sumsContent = ($hashLines -join "`n") + "`n"
    [System.IO.File]::WriteAllText($Sha256SumsPath, $sumsContent, [System.Text.UTF8Encoding]::new($false))
    Write-Host "      Wrote $Sha256SumsPath:" -ForegroundColor Green
    foreach ($line in $hashLines) {
        Write-Host "        $line"
    }

    # 5. Uninstall prior package and install release APK onto connected USB phone via adb
    if ($SkipAdbInstall) {
        Write-Host "[5/5] Skipping USB phone install (-SkipAdbInstall)." -ForegroundColor Yellow
    } else {
        Write-Host "[5/5] Installing release APK onto connected USB phone via adb..." -ForegroundColor Cyan
        $adbExe = Resolve-Adb
        $devicesOutput = @(& $adbExe devices)
        if ($LASTEXITCODE -ne 0) {
            throw "adb devices failed with exit code $LASTEXITCODE"
        }

        $readyDevices = @(
            $devicesOutput | Where-Object { $_ -match '^\S+\s+device\s*$' }
        )
        $pendingDevices = @(
            $devicesOutput | Where-Object { $_ -match '^\S+\s+(unauthorized|offline)\s*$' }
        )

        if ($readyDevices.Count -eq 0) {
            if ($pendingDevices.Count -gt 0) {
                throw ("USB phone detected but not ready (" + ($pendingDevices -join "; ") + "). Approve USB debugging on the device and retry.")
            }
            throw "No USB Android device detected by 'adb devices'. Connect a phone with USB debugging enabled, or re-run with -SkipAdbInstall."
        }

        $targetSerial = $DeviceSerial.Trim()
        $readySerials = @($readyDevices | ForEach-Object { ($_ -split '\s+')[0] })
        if ([string]::IsNullOrWhiteSpace($targetSerial)) {
            if ($readySerials.Count -gt 1) {
                throw ("Multiple ready ADB devices detected (" + ($readySerials -join ", ") + "). Re-run with -DeviceSerial <serial>.")
            }
            $targetSerial = $readySerials[0]
        } elseif ($readySerials -notcontains $targetSerial) {
            throw "Requested device serial '$targetSerial' is not in ready 'adb devices' list ($($readySerials -join ', '))."
        }

        Write-Host "      Target device: $targetSerial" -ForegroundColor DarkCyan
        Write-Host "      Running: adb -s $targetSerial uninstall com.magix.assistant" -ForegroundColor DarkCyan
        $uninstallRes = Invoke-NativeAllowStderr -Executable $adbExe -Arguments @("-s", $targetSerial, "uninstall", "com.magix.assistant")
        if ($uninstallRes.ExitCode -eq 0) {
            Write-Host "      Uninstalled existing com.magix.assistant build." -ForegroundColor Green
        } elseif ($uninstallRes.Output -match 'DELETE_FAILED_INTERNAL_ERROR|Unknown package|not installed') {
            Write-Host "      No existing com.magix.assistant package on device; continuing with fresh install." -ForegroundColor Yellow
        } else {
            throw "adb uninstall com.magix.assistant failed (exit $($uninstallRes.ExitCode)): $($uninstallRes.Output)"
        }

        Write-Host "      Running: adb -s $targetSerial install $AndroidApk" -ForegroundColor DarkCyan
        & $adbExe -s $targetSerial install $AndroidApk
        if ($LASTEXITCODE -ne 0) {
            throw "adb install failed with exit code $LASTEXITCODE"
        }
        Write-Host "      Installed Magix-$Version-release.apk onto USB phone ($targetSerial)." -ForegroundColor Green
    }

    Write-Host ""
    Write-Host "Magix v$Version release verification complete." -ForegroundColor Green
} finally {
    Pop-Location
}
