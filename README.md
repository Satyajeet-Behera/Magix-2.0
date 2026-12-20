# Magix v1.0.0

**Magix** is a lightweight, security-hardened voice-and-screen computer-use assistant for **Windows (`x86_64`)** and **Android (API 36)**, designed with a **J.A.R.V.I.S.-inspired holographic HUD** (`#060B18` obsidian navy, `#00E5FF` electric cyan, `#1E88E5` cobalt blue), **zero Electron**, **zero WebView**, and **zero telemetry**.

---

## Key Capabilities

- **Cross-Platform Native Clients**:
  - **Windows (`magix-windows/1.0.0`)**: Native Rust Win32 + Direct2D/DirectWrite GUI (`freefall-windows.exe` with production `windows_subsystem = "windows"` and `AttachConsole` CLI support) paired with a local hardened Python 3.13 brain (`windows/brain/`).
  - **Android (`com.magix.assistant` v1.0.0)**: Kotlin + Jetpack Compose Material 3 client targeting **Android 16 (API 36)** (`minSdk 29`), with `MagixAccessibilityService`, per-session `MediaProjection` `ScreenCaptureService`, and R8 full-mode shrinking.
- **Safety & Privacy First (Phase 3 Verified)**:
  - **Encrypted Local Credential Storage**: Windows Credential Manager (`Magix:<KEY_NAME>`) with zeroizing `SecretValue` wrappers; Android hardware-backed `AndroidKeyStore` AES-256-GCM (`KeystoreSecretStore`).
  - **Password & App Privacy Protection**: Live password-field blackouts before frame encoding (`SecureFieldMask` on Windows; `MagixAccessibilityService` + `ScreenCaptureService` on Android), built-in exclusions for banking/UPI/password-manager apps (`AppExclusionList` / `PrivacyExclusionList`), and Secure Desktop fail-closed frame holds on Windows.
  - **Strict Network Allowlist**: Zero telemetry/analytics SDKs; Android enforces `cleartextTrafficPermitted="false"`, `android:allowBackup="false"`, and an exact HTTPS host allowlist (`AllowedEndpoints`).
  - **Tiered Safety Gates & Instant Kill Switch**: Destructive action hard-denies, anti-spoof confirmation prompts (`ConfirmPill` on Windows, `SafetyGate` modal on Android), and instant multi-layer emergency stops (`Esc` twice within 1 second, tray/notification/floating **STOP** controls).
- **Lean Footprint (Phase 6 Optimized)**:
  - Lossless brand asset compression across `assets/brand/` (`800,659 -> 578,157` bytes, **`-27.8%`**), including lossless WebP icons for Android (`-35.9%`).
  - Windows `lto = "fat"` + `opt-level = "z"` + 10 pruned `windows` crate features + `OnceLock`-cached `HICON` handles.
  - Android `android.enableR8.fullMode=true`, `isMinifyEnabled = true`, `isShrinkResources = true`, `@Immutable` Compose state tuning, and zero idle polling.

---

## Quick Start (Build v1.0.0 Locally)

> [!NOTE]
> Post-edit v1.0.0 release binaries await local execution of the `build_release.ps1` scripts (command execution was unavailable in the release-prep sandbox).

### Windows Release Build
```powershell
powershell -ExecutionPolicy Bypass -File .\windows\packaging\build_release.ps1 -RunTests
```
Outputs to `releases/windows/Magix-Portable-1.0.0.zip` and (with Inno Setup 6 installed) `releases/windows/Magix-Setup-1.0.0.exe`.

### Android Release Build
```powershell
.\android\build_release.ps1 -RunTests
```
Generates `android/keystore/magix-release.jks` if missing, builds R8-optimized signed artifacts to `releases/android/Magix-1.0.0-release.apk` and `releases/android/Magix-1.0.0-release.aab`, and verifies the APK signature via `apksigner`.

---

## Documentation

| Document | Description |
|---|---|
| [Installation & Build Guide](docs/INSTALL_GUIDE.md) | Step-by-step instructions for building, SmartScreen handling, keystore backup, sideloading, and Android permissions |
| [Release Notes (v1.0.0)](docs/RELEASE_NOTES.md) | Full v1.0.0 summary covering features, Phase 3 security, Phase 5 branding, Phase 6 optimizations, and verification status |
| [Security Audit & Hardening Report](docs/security_report.md) | Phase 3 malware scan, supply-chain lock audit, network/privacy audit, and verified Windows safeguards |
| [Optimization & Verification Report](docs/optimization_report.md) | Phase 6 asset compression metrics, Windows/Android tuning, baseline vs pending benchmarks, and security audit check |
| [Windows Client Guide](windows/README.md) | Architecture, Python 3.13 `.venv` & Rust `1.98.1` setup, CLI flags (`doctor`, `probe`, `ax`, `--self-test`), and Windows notes |
| [Android Client Guide](android/README.md) | Kotlin/Compose architecture, Gradle build/test commands, USB `adb` install, and security/permissions reference |

---

## Repository Structure

```text
Magix/
├── android/            # Android Kotlin + Jetpack Compose client (com.magix.assistant) & build_release.ps1
├── assets/brand/       # Master SVG (magix_logo.svg) + optimized Windows ICO/PNG & Android WebP/XML assets
├── docs/               # Release notes, install guide, security report, and optimization report
├── releases/           # Output staging dirs (.gitkeep tracked; built binaries/archives gitignored)
├── windows/            # Native Rust Win32 + Direct2D client, hardened Python brain, & Inno Setup packaging
└── reference_mac/      # Read-only upstream reference repository
```
