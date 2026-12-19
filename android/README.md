# Magix Android

Lightweight Kotlin + Jetpack Compose (Material 3) Android client for **Magix**, featuring a J.A.R.V.I.S.-inspired holographic HUD theme (`#060B18` deep navy, `#00E5FF` electric cyan, `#1E88E5` cobalt blue) and targeting **Android 16 (API 36)** with `minSdk 29` (Android 10+).

No Electron, no WebView, no telemetry/analytics SDKs, and no third-party LLM SDKs.

## Architecture Overview

- **UI (`com.magix.assistant.ui`)**: Material 3 Compose HUD shell (`MagixTheme` / `MagixApp`) with 3 tabs (**Home**, **Permissions**, **Settings**), a persistent **STOP** bar whenever capture or an AI task is active, and an explicit **Confirmation Dialog** modal whenever `SafetyGate` returns `CONFIRM`.
- **Security (`com.magix.assistant.security`)**: Hardware-backed `AndroidKeyStore` AES-256-GCM secret storage, strict HTTPS endpoint allowlist, banking/UPI/password-manager exclusion list, action `SafetyGate`, and global `KillSwitchController`.
- **Protocol (`com.magix.assistant.protocol`)**: 13-byte big-endian `>BdI` `MediaFrame` codec (`SCREEN_FRAME=1`, `AUDIO_IN=2`, `VOICE_OUT=3`) and delta-based `FrameGate` to skip duplicate frames.
- **OS Services (`com.magix.assistant.services`)**:
  - `MagixAccessibilityService`: Reads active window elements while stripping password text and recording password `Rect`s for capture blackout, detects double-`Esc` kill switch, and renders a floating emergency **STOP** overlay while active.
  - `ScreenCaptureService`: Foreground service (`foregroundServiceType="mediaProjection"`) requesting fresh per-session consent, blacking out password rects, holding excluded-app frames, and exposing a persistent notification **STOP** action with `ic_stat_magix`.
  - `PermissionHelper`: Live status checks and one-tap Android Settings intents.
- **Network (`com.magix.assistant.network`)**: Minimal `OkHttp` `ProviderClient` with `AllowedEndpoints.okhttpInterceptor()` attached, supporting 7 providers (**NVIDIA** default, OpenAI, Anthropic, Gemini, OpenRouter, DeepSeek, Ollama).

## Prerequisites

- **JDK 17+** (JDK 17 recommended for AGP 8.9.1)
- **Android SDK** with Platform **API 36** and Build-Tools matching API 36
- Gradle (`./gradlew` if generated locally, or system/cached `gradle`)

## Build & Test Commands

Run from the `android/` directory:

```powershell
# Run pure JVM unit tests (security, protocol, FrameGate)
gradle testDebugUnitTest

# Assemble Debug APK
gradle assembleDebug

# Assemble Release APK (signed with your keystore if configured)
gradle assembleRelease
```

### APK Output Paths

- **Debug APK**: `android/app/build/outputs/apk/debug/app-debug.apk`
- **Release APK**: `android/app/build/outputs/apk/release/app-release-unsigned.apk` (or `app-release.apk` when signing is configured)

## Manual USB Install (Once Phone Is Plugged In)

1. Enable **Developer options** and **USB debugging** on the Android device.
2. Connect the device via USB and approve the debugging RSA prompt on the phone.
3. Verify the device is visible:

```powershell
adb devices
```

4. Install or update the APK:

```powershell
# Using adb
adb install -r android/app/build/outputs/apk/debug/app-debug.apk

# Or using the Android CLI
android install android/app/build/outputs/apk/debug/app-debug.apk
```

5. Launch **Magix** from the app drawer (or `adb shell am start -n com.magix.assistant/.MainActivity`).

## Android Settings Permissions Checklist

Use the in-app **Permissions** tab for guided live status and one-tap shortcuts:

1. **Accessibility** (Required for reading screen structure & Drive mode gestures)
   - Path: *Settings → Accessibility → Installed apps → Magix Assistant → Use Magix Assistant*
   - Note (Android 13+ sideloaded APKs): If toggled off/restricted, open *Settings → Apps → Magix → ⋮ (top right) → Allow restricted settings* first.
2. **Screen Capture** (Required for visual context)
   - Requested fresh **every session** via the system `MediaProjection` consent dialog (Android never persists this across sessions).
   - A persistent foreground notification with a **STOP** action stays visible while capturing.
3. **Notifications** (Recommended on Android 13+ / API 33+)
   - Path: *Settings → Apps → Magix → Notifications → Allow notifications*
   - Ensures the persistent **STOP** notification action is always reachable while capture is running.
4. **Microphone** (Optional, for future voice input)
   - Path: *Settings → Apps → Magix → Permissions → Microphone*

## Phase 3 Security Summary

- **AndroidKeyStore AES-256-GCM (`KeystoreSecretStore`)**: API keys are encrypted at rest inside `MODE_PRIVATE` `SharedPreferences` (`magix_keystore_secrets`) with a hardware-backed keystore key when available. Plaintext keys are never logged and are scrubbed from error strings via `redactSecrets`.
- **Network Security Config & Allowlist (`AllowedEndpoints`)**: `android:allowBackup="false"` and `cleartextTrafficPermitted="false"` enforced in `network_security_config.xml`. Outbound requests pass through `AllowedEndpoints.okhttpInterceptor()`, allowing only approved HTTPS provider domains with zero telemetry.
- **Privacy Exclusion List (`PrivacyExclusionList`)**: Built-in rules block capture and element extraction on banking, UPI/payment apps (PhonePe, GPay/Tez, Paytm, BHIM, CRED, Amazon Pay, SBI, HDFC, ICICI, Axis), and password managers (1Password, Bitwarden, KeePass, Dashlane, LastPass, Enpass, Authy). Users can add/remove custom package names or keywords in **Settings**.
- **Password Field Blackout**: `MagixAccessibilityService` strips text from `isPassword` nodes and passes their screen `Rect`s to `ScreenCaptureService` so password regions are painted black before encoding.
- **Safety Gate (`SafetyGate`)**: Hard-denies destructive commands (`rm -rf`, `format`, `factory reset`, `wipe data`, `uninstall`) and triggers an explicit in-app confirmation modal (`CONFIRM`) before deleting files, sending messages, making payments/UPI/transfers, or touching credential/OTP/password prompts.
- **Multi-Layer Kill Switch (`KillSwitchController`)**: Instantly stops capture and actions from:
  - In-app persistent **STOP** bar
  - Floating accessibility **STOP** overlay button
  - Notification **STOP** action
  - Double-`Esc` key press within 1.0 second
  - System `MediaProjection.Callback.onStop()` (screen lock or status-bar chip)
