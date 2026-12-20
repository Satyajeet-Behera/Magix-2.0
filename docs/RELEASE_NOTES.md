# Magix v1.0.0 Release Notes

**Release Version:** `1.0.0` (`magix-windows/1.0.0`, `com.magix.assistant` `versionCode = 1` / `versionName = "1.0.0"`)  
**Release Date:** 2026-12-20  
**Platforms:** Windows (`x86_64` native Win32 + Direct2D/DirectWrite) & Android (`com.magix.assistant`, Android 16 / API 36 Jetpack Compose, `minSdk 29`)

---

## Highlights

Magix v1.0.0 is the first unified release across Windows desktop and Android mobile—delivering a security-hardened voice-and-screen computer-use assistant with **zero Electron**, **zero WebView**, and **zero telemetry SDKs**, styled with a custom **J.A.R.V.I.S.-inspired holographic HUD** and optimized assets/binaries.

---

## Platform Overview

### Windows (`x86_64` Native Win32 + Direct2D)

- **Pure Native Rust Client (`windows/crates/app/`)**: Built for `x86_64-pc-windows-gnullvm` with static CRT (`+crt-static`) and `rust-lld`, linking only stock Windows OS DLLs with zero Electron, zero WebView2, and zero external MinGW runtime DLLs (`libunwind.dll`/`libgcc`).
- **Release Subsystem & Dual Terminal Support (`windows/crates/app/src/main.rs`)**: Production builds (`not(debug_assertions)`) compile with `#![windows_subsystem = "windows"]` so double-clicking the GUI launches cleanly with zero console window, while CLI flags (`doctor`, `probe`, `ax`, `--self-test`, `--help`, and headless options) automatically call `AttachConsole(ATTACH_PARENT_PROCESS)` to print to parent terminals.
- **Split-Process Architecture**: The native Win32 + Direct2D/DirectWrite UI (`tray.rs`, `overlay.rs`, `command_box.rs`, `onboarding.rs`, `settings.rs`, `history.rs`) communicates over loopback WebSocket (`ws://127.0.0.1:8765/v1/session`) with the hardened Python 3.13 brain (`windows/brain/`), authenticated via `FREEFALL_OWNER_TOKEN` HMAC handshake and tied cleanly to app exit via `FREEFALL_EXIT_WITH_APP=1`.
- **Installer & Portable Packaging (`windows/packaging/`)**:
  - `windows/packaging/Magix.iss`: Inno Setup 6 installer script targeting `releases/windows/Magix-Setup-1.0.0.exe` (64-bit, `PrivilegesRequired=lowest`, Start Menu entries for **Magix**, **Magix Diagnostics**, and **Uninstall Magix**, optional Desktop shortcut).
  - `windows/packaging/build_release.ps1`: Automated release build and packaging script generating `releases/windows/Magix-Portable-1.0.0.zip` and (when Inno Setup 6 `ISCC.exe` is installed) `releases/windows/Magix-Setup-1.0.0.exe`.

### Android (`com.magix.assistant`, API 36 Jetpack Compose)

- **Modern Kotlin + Material 3 UI**: Targets **Android 16 (API 36)** (`compileSdk = 36`, `targetSdk = 36`, `minSdk = 29` / Android 10+) with `versionCode = 1` and `versionName = "1.0.0"`.
- **3-Tab HUD Interface (`MagixApp.kt`)**: **Home** (`Dry-run`, `Background`, `Drive` with explicit consent check, and `Guide` modes + live task log), **Permissions** (live status + one-tap Android Settings shortcuts), and **Settings** (7 providers with **NVIDIA** default + custom privacy exclusion rules).
- **OS Integration (`com.magix.assistant.services`)**:
  - `MagixAccessibilityService`: Extracts visible UI elements while stripping `isPassword` text and caching password `Rect`s for blackout, listens for double-`Esc`, and renders a floating emergency **STOP** overlay while active.
  - `ScreenCaptureService`: Foreground service (`foregroundServiceType="mediaProjection"`) requesting fresh per-session consent, blacking out password rects, holding frames for excluded apps, and displaying a persistent notification **STOP** action (`ic_stat_magix`).
- **Release Signing & Packaging (`android/`)**:
  - `android/app/build.gradle.kts`: Configured with `isDebuggable = false`, `isMinifyEnabled = true`, `isShrinkResources = true`, and externalized release signing loaded from gitignored `android/keystore.properties` (with template `android/keystore.properties.example` and a Gradle task-graph check that fails clearly if release builds run without valid signing credentials).
  - `android/build_release.ps1`: Automates release keystore generation (`keytool`, RSA 2048, `validity 9125` days / 25+ years), `gradle -p android assembleRelease bundleRelease --no-daemon`, output staging to `releases/android/Magix-1.0.0-release.apk` and `releases/android/Magix-1.0.0-release.aab`, and signature verification via `apksigner verify --print-certs`.

---

## Phase 3 Security Highlights

All Phase 3 security safeguards documented in [docs/security_report.md](./security_report.md) were verified intact on disk in [docs/optimization_report.md](./optimization_report.md):

### Windows Safeguards
- **Windows Credential Manager (`credman.rs`)**: API keys are stored via `CredWriteW` / `CredReadW` / `CredDeleteW` under target prefix `Magix:<KEY_NAME>` (with legacy `Freefall:` read fallback). In-memory `SecretValue` wrappers zeroize via `ptr::write_volatile` on drop and redact `Debug` output as `[REDACTED]`, paired with `redact_secrets()` across logs and diagnostics.
- **Password-Pixel Blackout & App Exclusions (`privacy_mask.rs`)**: `SecureFieldMask` caches UI Automation `IsPassword` rectangles and paints solid black over captured RGBA/BGRA frames **before** JPEG encoding. `AppExclusionList` enforces **19** built-in password-manager and banking exclusions (`1password`, `bitwarden`, `keepass`, `keepassxc`, `dashlane`, `lastpass`, `enpass`, `authy`, `banking`, `chase`, `wellsfargo`, `citibank`, `bankofamerica`, `capitalone`, `paypal`, `robinhood`, `fidelity`, `schwab`, `vanguard`) plus custom `--exclude-app` / Settings rules.
- **Secure Desktop & UIPI Boundary Detection (`privacy_mask.rs`)**: Fails closed (`frames_held`) on Secure Desktop / UAC prompts (`OpenInputDesktop`) and detects elevated/UIPI-protected foreground windows (`OpenProcessToken` + `TokenElevation`).
- **Anti-Spoof `ConfirmPill` & Capture-Excluded Overlay (`ui/overlay.rs`)**: Overlay uses `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`, and `ConfirmPill` enforces a **500 ms** settle guard plus `GetMessageExtraInfo() != 0x05C7D1FE` validation so injected agent input cannot approve its own confirmation prompt. `AppUiState::request_mode` enforces explicit `drive_consent_granted` before entering `Drive` mode.
- **Wait-Free `Esc Esc` Kill Switch & NTFS ACLs**: Low-level hooks (`hooks.rs`) immediately halt active tasks within a `1.0s` double-`Esc` window and trigger `release_all()`. Windows brain storage (`windows/brain/src/freefall/_win_security.py`) applies owner-only NTFS DACLs (`SetNamedSecurityInfo` + `PROTECTED_DACL_SECURITY_INFORMATION`) to `runs/`, `app-notes.json`, and `acting.lock`.
- **Network Hygiene (`keycheck.rs`, `open_copy.rs`)**: Header-only WinHTTP auth checks with loopback-only Ollama probing (`127.0.0.1`), and safe-open URL/path validation (`http`/`https`/`mailto` and validated local targets).

### Android Safeguards
- **Hardware-Backed `AndroidKeyStore` (`KeystoreSecretStore.kt`)**: Encrypts API keys using AES-256-GCM (`magix_master_secret_key`) inside `MODE_PRIVATE` `SharedPreferences` (`magix_keystore_secrets`) with randomized IVs and longest-first `redactSecrets()` scrubbing.
- **Strict Outbound Allowlist (`AllowedEndpoints.kt` & `network_security_config.xml`)**: Enforces `android:allowBackup="false"`, `cleartextTrafficPermitted="false"`, and an `OkHttp` interceptor permitting exact HTTPS matches only for **10** approved model/download hosts (`api.openai.com`, `api.anthropic.com`, `generativelanguage.googleapis.com`, `openrouter.ai`, `api.deepseek.com`, `ai-gateway.vercel.sh`, `integrate.api.nvidia.com`, `api.typesafe.ai`, `dashscope-intl.aliyuncs.com`, `huggingface.co`), plus loopback-only Ollama (`http://127.0.0.1:11434/v1`). Zero telemetry or analytics SDKs.
- **Privacy Exclusion List (`PrivacyExclusionList.kt`)**: Built-in rules block capture and UI tree reads on banking, UPI/payment apps (`phonepe`, `gpay`, `tez`, `paytm`, `bhim`, `cred`, `amazonpay`, `sbi`, `hdfc`, `icici`, `axis`, `bank`), and password managers (`1password`, `bitwarden`, `keepass`, `dashlane`, `lastpass`, `enpass`, `authy`), plus user-configured custom rules.
- **Password Redaction & Fresh Per-Session Screen Capture**: `MagixAccessibilityService` strips text from `isPassword` nodes and supplies password `Rect`s to `ScreenCaptureService` for solid-black redaction before encoding. `MediaProjection` consent is requested fresh every session and never persisted.
- **Tiered `SafetyGate` (`SafetyGate.kt`) & Multi-Layer `KillSwitchController` (`KillSwitchController.kt`)**: Hard-denies destructive commands (`rm -rf`, `mkfs`, `format`, `factory reset`, `wipe data`, `uninstall`, `dd if=`, `fastboot`) and forces explicit modal confirmation for deletions, sending messages, payments/UPI, and credential/OTP/password prompts. Five independent stop paths (`HomeScreen` persistent **STOP** bar, floating accessibility **STOP** overlay, notification **STOP** action, double-`Esc`, and `MediaProjection.Callback.onStop()`) trigger instant shutdown.

---

## Phase 5 J.A.R.V.I.S. HUD Branding

- **Unified Visual Palette**:
  - Deep obsidian/navy background: `#060B18` (`palette::BG_DARK` on Windows, `MagixNavy` on Android)
  - Dark navy HUD surfaces: `#0A1328` / `#111E3A` (Windows) and `#0C1426` / `#13203B` (Android)
  - Electric cyan accents: `#00E5FF` (`palette::ACCENT_CYAN` / `MagixCyan`)
  - Cobalt blue accents: `#1E88E5` (`palette::ACCENT_BLUE` / `MagixCobalt`)
  - Ice-white primary text (`#E6F4FF`) and HUD borders (`#163B66` / `#1E3A5F`)
- **Custom Vector & Icon Set (`assets/brand/`)**:
  - Master vector emblem `assets/brand/magix_logo.svg` (`1024x1024` concentric cyan/cobalt HUD arcs).
  - Windows assets (`assets/brand/windows/`): embedded directly into the binary via `include_bytes!` (`magix.ico` with 7 resolutions `16..256`, `magix_header.png`, `magix_splash_256.png`, `magix_tray.png`, `magix_tray_64.png`) with native `CreateIconFromResourceEx` loading and DWM dark-navy caption + cyan border styling (`DwmSetWindowAttribute`).
  - Android assets (`assets/brand/android/` & `android/app/src/main/res/`): adaptive launcher mipmaps (`mdpi` through `xxxhdpi`), pure-white status-bar notification icon `ic_stat_magix`, monochrome/vector drawables, and `magix_splash`.
- **Complete Rebrand**:
  - Windows UI surfaces (`TrayIcon`, `CommandBoxWindow`, `Overlay` with 7-state Companion Drop & TTL draw shapes, 5-step Onboarding, 7-pane Settings, and 6-clock History waterfall) updated to **Magix**.
  - Android application package refactored cleanly from `app.freefall.android` to `com.magix.assistant` (`Magix` app name, `Magix Assistant` accessibility service label).

---

## Phase 6 Asset, Size & Performance Optimizations

All measurements below match the directly observed baselines and post-edit changes recorded in [docs/optimization_report.md](./optimization_report.md):

### Brand Assets (`assets/brand/`) — **-27.8% Lossless Compression**

| Asset Group | Before (bytes) | After (bytes) | Reduction | Method |
|---|---:|---:|---:|---|
| `assets/brand/android/` (26 PNGs -> lossless WebP) | 614,697 | 394,174 | -220,523 B (-35.9%) | Lossless WebP (`lossless=True, method=6`); `magix_logo.svg` & `.xml` preserved |
| `assets/brand/windows/` (`magix.ico` + 4 PNGs) | 183,138 | 181,159 | -1,979 B (-1.1%) | `optimize=True, pnginfo=None` + rebuilt 7-frame `magix.ico` (`16..256`) |
| **Combined `assets/brand/{android,windows}`** | **800,659** | **578,157** | **-222,502 B (-27.8%)** | **100% lossless** |

### Windows Optimizations (`windows/`)
- **LTO & Feature Pruning (`windows/Cargo.toml`)**: Enabled `lto = "fat"` in `[profile.release]` alongside `opt-level = "z"`, `codegen-units = 1`, `strip = "symbols"`, and `panic = "abort"`. Removed **10** unused `windows` crate features (`Graphics_Imaging`, `Media_Core`, `Media_SpeechRecognition`, `Win32_Security_Authorization`, `Win32_Security_Cryptography`, `Win32_System_Diagnostics_ToolHelp`, `Win32_System_JobObjects`, `Win32_System_Performance`, `Win32_System_ProcessStatus`, `Win32_UI_Controls`), later adding only `Win32_System_Console` for v1.0.0 CLI `AttachConsole` support.
- **Event Loop & Startup Efficiency (`windows/crates/app/src/lib.rs`, `ui/mod.rs`)**: Updated `run_gui()` `GetMessageW` loop to use `hooks::pumped(...)` so a `-1` return cannot spin, confirmed zero busy polling and no startup decoding of `MAGIX_HEADER_PNG` / `MAGIX_SPLASH_PNG`, and cached 16px/32px window `HICON` handles in `apply_hud_window_chrome` via `OnceLock`.

### Android Optimizations (`android/`)
- **R8 Full Mode & Resource Shrinking**: Enabled `android.enableR8.fullMode=true` in `android/gradle.properties` along with `isMinifyEnabled = true`, `isShrinkResources = true`, and `proguard-android-optimize.txt` in `android/app/build.gradle.kts`. Added targeted `-keep` rules in `android/app/proguard-rules.pro` protecting `MainActivity`, `MagixAccessibilityService` (`VisibleElement`, `ActionResult`), `ScreenCaptureService`, all 5 `security.*` classes, `MediaFrame`, `ProviderClient`, `Provider`, Kotlin Coroutines, and OkHttp/Okio.
- **Compose & Service Tuning**: Annotated `PendingConfirmation` (`MagixApp.kt`), `TaskLogEntry` (`HomeScreen.kt`), and `PermissionStatusState` (`PermissionsScreen.kt`) with `@Immutable`, refined `remember`/`derivedStateOf`/`key` usage, confirmed zero idle polling in `ScreenCaptureService` (`ImageReader.setOnImageAvailableListener`) and `MagixAccessibilityService` (`onAccessibilityEvent`/`onKeyEvent`), and replaced all 26 PNGs in `android/app/src/main/res/` with lossless `.webp` assets (`0` PNGs remaining).

---

## Verification & Release Build Status

### Observed Pre-Optimization Baselines
- **Phase 3 Windows (`docs/security_report.md`)**: `902,656`-byte hardened `freefall-windows.exe`; **257/257** Rust tests passed; `test_win_parity.py` **5/5** passed; `test_chatgpt_provider.py` passed; `--self-test`, `doctor`, and `probe` passed.
- **Phase 5 Windows (post-brand, pre-Phase-6 edits)**: `1,000,960`-byte `freefall-windows.exe`; **117/117** `freefall-windows` unit tests passed; `cargo check --all-targets` exited `0` with `0` warnings; `--self-test` latency `113.71–254.96 ms` (3 runs); `doctor` latency `112.26–155.80 ms` (3 runs).
- **Phase 5 Android (post-brand, pre-Phase-6 edits)**: `app-debug.apk` `26,357,314` bytes; **21/21** `testDebugUnitTest` passed (`0` failed, `0` skipped) across 7 suites (`FrameGateTest`, `MediaFrameTest`, `AllowedEndpointsTest`, `KeystoreSecretStoreRedactTest`, `KillSwitchControllerTest`, `PrivacyExclusionListTest`, `SafetyGateTest`); `adb devices` showed no USB phone connected.

### Pending Post-Edit & v1.0.0 Release Verification
Post-edit compilation, unit test re-runs, and final v1.0.0 release artifact builds were **blocked in the build environment by host `run_command: Access is denied`** and await local execution via the release scripts:

- **Windows Release Build (Pending local execution)**:
  - Run `powershell -ExecutionPolicy Bypass -File .\windows\packaging\build_release.ps1 -RunTests`
  - Produces `releases/windows/Magix-Portable-1.0.0.zip` and `releases/windows/Magix-Setup-1.0.0.exe` (when Inno Setup 6 is installed), and records final `.exe` size, `.zip`/`.exe` installer sizes, `--self-test`/`doctor` timings, and idle working-set RAM.
- **Android Release Build (Pending local execution)**:
  - Run `.\android\build_release.ps1 -RunTests`
  - Generates `android/keystore/magix-release.jks` (if missing), builds R8-minified/signed `releases/android/Magix-1.0.0-release.apk` and `releases/android/Magix-1.0.0-release.aab`, verifies the APK certificate via `apksigner verify --print-certs`, and captures final release APK/AAB sizes and device cold-start timing (`am start -W`) once a USB phone is connected.

See [docs/INSTALL_GUIDE.md](./INSTALL_GUIDE.md) for step-by-step build, backup, and installation instructions on both platforms.
