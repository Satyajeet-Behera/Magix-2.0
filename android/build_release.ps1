param(
    [switch]$RunTests
)

$ErrorActionPreference = 'Stop'

$AndroidDir = $PSScriptRoot
$RepoRoot = Split-Path -Parent $AndroidDir
$KeystoreDir = Join-Path $AndroidDir 'keystore'
$KeystorePath = Join-Path $KeystoreDir 'magix-release.jks'
$KeystorePropsPath = Join-Path $AndroidDir 'keystore.properties'
$ReleasesDir = Join-Path $RepoRoot 'releases\android'
$ReleaseApkDest = Join-Path $ReleasesDir 'Magix-1.0.0-release.apk'
$ReleaseAabDest = Join-Path $ReleasesDir 'Magix-1.0.0-release.aab'

function Get-AndroidSdkDir {
    foreach ($envVar in @($env:ANDROID_HOME, $env:ANDROID_SDK_ROOT)) {
        if (-not [string]::IsNullOrWhiteSpace($envVar) -and (Test-Path $envVar)) {
            return $envVar
        }
    }

    $LocalProps = Join-Path $AndroidDir 'local.properties'
    if (Test-Path $LocalProps) {
        foreach ($line in (Get-Content -Path $LocalProps)) {
            if ($line -match '^\s*sdk\.dir\s*=\s*(.+)$') {
                $candidate = $Matches[1].Trim().Replace('\:', ':').Replace('\\', '\')
                if (Test-Path $candidate) {
                    return $candidate
                }
            }
        }
    }

    $DefaultSdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
    if (Test-Path $DefaultSdk) {
        return $DefaultSdk
    }

    return $null
}

function Resolve-Keytool {
    $cmd = Get-Command keytool -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    $candidates = @()
    if (-not [string]::IsNullOrWhiteSpace($env:JAVA_HOME)) {
        $candidates += (Join-Path $env:JAVA_HOME 'bin\keytool.exe')
    }
    $candidates += "$env:ProgramFiles\Android\Android Studio\jbr\bin\keytool.exe"
    $candidates += (Get-ChildItem -Path "$env:ProgramFiles\Java\jdk*\bin\keytool.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -ExpandProperty FullName)
    $candidates += (Get-ChildItem -Path "$env:ProgramFiles\Eclipse Adoptium\*\bin\keytool.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -ExpandProperty FullName)
    $candidates += (Get-ChildItem -Path "$env:ProgramFiles\Microsoft\*\bin\keytool.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -ExpandProperty FullName)

    foreach ($path in $candidates) {
        if ($path -and (Test-Path $path)) {
            return $path
        }
    }

    throw 'Could not find keytool.exe. Install JDK 17+ or add JAVA_HOME\bin to PATH.'
}

function Resolve-Gradle {
    $cmd = Get-Command gradle -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    $wrapper = Join-Path $AndroidDir 'gradlew.bat'
    if (Test-Path $wrapper) { return $wrapper }

    $wrapperDists = Join-Path $env:USERPROFILE '.gradle\wrapper\dists'
    if (Test-Path $wrapperDists) {
        $distGradle = Get-ChildItem -Path $wrapperDists -Filter 'gradle.bat' -Recurse -ErrorAction SilentlyContinue |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($distGradle) {
            return $distGradle.FullName
        }
    }

    throw 'Could not find gradle or gradlew.bat. Install Gradle or add it to PATH.'
}

function Resolve-ApkSigner {
    $cmd = Get-Command apksigner -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    $sdkDir = Get-AndroidSdkDir
    if ($sdkDir) {
        $buildToolsDir = Join-Path $sdkDir 'build-tools'
        if (Test-Path $buildToolsDir) {
            $apksigner = Get-ChildItem -Path $buildToolsDir -Directory -ErrorAction SilentlyContinue |
                Sort-Object -Property {
                    $ver = $null
                    if ([version]::TryParse(($_.Name -replace '[^0-9.].*$', ''), [ref]$ver)) { $ver } else { [version]'0.0.0' }
                } -Descending |
                ForEach-Object { Join-Path $_.FullName 'apksigner.bat' } |
                Where-Object { Test-Path $_ } |
                Select-Object -First 1
            if ($apksigner) {
                return $apksigner
            }
        }
    }

    throw 'Could not find apksigner.bat. Install Android SDK Build-Tools or add build-tools to PATH.'
}

function ConvertFrom-SecureStringToPlain {
    param([System.Security.SecureString]$SecureValue)
    if (-not $SecureValue -or $SecureValue.Length -eq 0) {
        return ''
    }
    $bstr = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($SecureValue)
    try {
        return [System.Runtime.InteropServices.Marshal]::PtrToStringAuto($bstr)
    } finally {
        [System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
    }
}

Push-Location $RepoRoot
try {
    New-Item -ItemType Directory -Force -Path $KeystoreDir | Out-Null
    New-Item -ItemType Directory -Force -Path $ReleasesDir | Out-Null

    # 1. Generate release keystore if missing (25+ years = 9125 days)
    if (-not (Test-Path $KeystorePath)) {
        Write-Host '[1/4] Generating release keystore at android/keystore/magix-release.jks (9125 days)...' -ForegroundColor Cyan
        Write-Host '      Enter a strong keystore password and certificate details when prompted by keytool.' -ForegroundColor Yellow
        $KeytoolExe = Resolve-Keytool
        & $KeytoolExe -genkeypair -v -keystore android/keystore/magix-release.jks -alias magix -keyalg RSA -keysize 2048 -validity 9125
        if ($LASTEXITCODE -ne 0) {
            throw "keytool failed with exit code $LASTEXITCODE"
        }
    } else {
        Write-Host '[1/4] Using existing keystore: android/keystore/magix-release.jks' -ForegroundColor Green
    }

    # Ensure android/keystore.properties exists and has no placeholder passwords
    if (-not (Test-Path $KeystorePropsPath)) {
        Write-Host ''
        Write-Host 'android/keystore.properties not found.' -ForegroundColor Yellow
        Write-Host 'Creating local gitignored android/keystore.properties from prompt...' -ForegroundColor Cyan
        $StoreSec = Read-Host 'Enter keystore storePassword' -AsSecureString
        $KeySec = Read-Host "Enter keyPassword for alias 'magix' (leave blank if same as storePassword)" -AsSecureString

        $StorePlain = ConvertFrom-SecureStringToPlain $StoreSec
        $KeyPlain = ConvertFrom-SecureStringToPlain $KeySec
        if ([string]::IsNullOrEmpty($KeyPlain)) {
            $KeyPlain = $StorePlain
        }
        if ([string]::IsNullOrWhiteSpace($StorePlain)) {
            throw 'storePassword cannot be empty. Copy android/keystore.properties.example to android/keystore.properties and configure it.'
        }

        $PropsLines = @(
            'storeFile=keystore/magix-release.jks'
            'keyAlias=magix'
            ("storePassword={0}" -f $StorePlain.Replace('\', '\\'))
            ("keyPassword={0}" -f $KeyPlain.Replace('\', '\\'))
        )
        [System.IO.File]::WriteAllText(
            $KeystorePropsPath,
            (($PropsLines -join "`n") + "`n"),
            (New-Object System.Text.UTF8Encoding($false))
        )
        $StorePlain = $null
        $KeyPlain = $null
        Write-Host 'Created android/keystore.properties.' -ForegroundColor Green
    }

    $PropsContent = Get-Content -Path $KeystorePropsPath -Raw
    if ($PropsContent -match '(?m)^\s*(storePassword|keyPassword)\s*=\s*CHANGE_ME\s*$') {
        throw 'android/keystore.properties still contains CHANGE_ME placeholders. Update storePassword and keyPassword before building.'
    }

    # 2. Build signed Release APK + AAB
    $GradleExe = Resolve-Gradle
    if ($RunTests) {
        Write-Host '[2/4] Running unit tests and building Release APK + AAB...' -ForegroundColor Cyan
        & $GradleExe -p android testDebugUnitTest assembleRelease bundleRelease --no-daemon
    } else {
        Write-Host '[2/4] Building Release APK + AAB (gradle -p android assembleRelease bundleRelease --no-daemon)...' -ForegroundColor Cyan
        & $GradleExe -p android assembleRelease bundleRelease --no-daemon
    }
    if ($LASTEXITCODE -ne 0) {
        throw "Gradle release build failed with exit code $LASTEXITCODE"
    }

    # 3. Copy release artifacts to releases/android/
    $BuiltApk = Join-Path $AndroidDir 'app\build\outputs\apk\release\app-release.apk'
    $BuiltAab = Join-Path $AndroidDir 'app\build\outputs\bundle\release\app-release.aab'

    if (-not (Test-Path $BuiltApk)) {
        throw "Expected signed release APK not found at $BuiltApk"
    }
    if (-not (Test-Path $BuiltAab)) {
        throw "Expected signed release AAB not found at $BuiltAab"
    }

    Write-Host '[3/4] Copying release artifacts to releases/android/...' -ForegroundColor Cyan
    Copy-Item -Path $BuiltApk -Destination $ReleaseApkDest -Force
    Copy-Item -Path $BuiltAab -Destination $ReleaseAabDest -Force

    # 4. Verify APK signature
    Write-Host '[4/4] Verifying APK signature with apksigner...' -ForegroundColor Cyan
    $ApkSignerExe = Resolve-ApkSigner
    & $ApkSignerExe verify --print-certs releases/android/Magix-1.0.0-release.apk
    if ($LASTEXITCODE -ne 0) {
        throw "apksigner verification failed with exit code $LASTEXITCODE"
    }

    $ApkInfo = Get-Item -Path $ReleaseApkDest
    $AabInfo = Get-Item -Path $ReleaseAabDest
    $ApkHash = (Get-FileHash -Path $ReleaseApkDest -Algorithm SHA256).Hash
    $AabHash = (Get-FileHash -Path $ReleaseAabDest -Algorithm SHA256).Hash

    Write-Host ''
    Write-Host 'Magix Android v1.0.0 release build complete!' -ForegroundColor Green
    Write-Host ("  APK: {0} ({1} bytes, SHA256={2})" -f $ReleaseApkDest, $ApkInfo.Length, $ApkHash)
    Write-Host ("  AAB: {0} ({1} bytes, SHA256={2})" -f $ReleaseAabDest, $AabInfo.Length, $AabHash)
} finally {
    Pop-Location
}
