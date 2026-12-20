# Magix v1.0.0 Installation & Release Build Guide

This guide walks you step by step through building, installing, and setting up **Magix v1.0.0** on **Windows** and **Android**—written for everyday users as well as developers running local builds.

> [!NOTE]
> **Release Build Status:** The v1.0.0 packaging scripts, signing configuration, and optimizations are in place in the repository, while compiling the final release binaries (`Magix-Setup-1.0.0.exe`, `Magix-Portable-1.0.0.zip`, `Magix-1.0.0-release.apk`, and `Magix-1.0.0-release.aab`) awaits running the local `build_release.ps1` scripts on your machine (agent shell execution was unavailable at release prep time).

---

## Part 1: Windows (Build & Install)

### What You Need Before Building on Windows
1. **Windows 10 or Windows 11 (64-bit / x86_64)**
2. **Rust `1.98.1`** with the `x86_64-pc-windows-gnullvm` target (no Visual Studio C++ Build Tools required):
   ```powershell
   rustup toolchain install 1.98.1 --target x86_64-pc-windows-gnullvm
   ```
3. **Inno Setup 6** *(optional, only needed to create the `.exe` installer; the portable `.zip` is always created without it)*:
   ```powershell
   winget install JRSoftware.InnoSetup
   ```
4. **Python 3.13 Brain Environment (`windows/.venv`)** *(needed for live AI reasoning and voice mode)*:
   - `Magix-Setup-1.0.0.exe` and `Magix-Portable-1.0.0.zip` package the standalone native `freefall-windows.exe` app and the `windows/brain/` source files without bundling a Python runtime.
   - To run live AI tasks, create `windows/.venv` once using the commands in [windows/README.md](../windows/README.md#local-setup) (or start an external brain on `ws://127.0.0.1:8765/v1/session`). Standalone diagnostics (`--self-test`, `doctor`, `probe`, `ax`, `--fake`, and opening the Win32 HUD) work directly without `.venv`.

### Step 1: Build the Windows v1.0.0 Release Packages
1. Open **PowerShell** in the `Magix` repository root folder.
2. Run the release packaging script (with `-RunTests` to run the Rust unit tests before packaging):
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\windows\packaging\build_release.ps1 -RunTests
   ```
3. Wait for the build to finish. The script automatically creates:
   - **`releases/windows/Magix-Portable-1.0.0.zip`** — ready-to-extract portable package containing `freefall-windows.exe`, `brain/`, `README.md`, and `magix.ico`.
   - **`releases/windows/Magix-Setup-1.0.0.exe`** — 64-bit Windows installer built via Inno Setup 6 (`windows/packaging/Magix.iss`), created automatically if `ISCC.exe` is installed.

### Step 2: Install Magix on Windows

#### Option A: Using the Installer (`Magix-Setup-1.0.0.exe`)
1. Open the `releases\windows\` folder and double-click **`Magix-Setup-1.0.0.exe`**.
2. **If Windows SmartScreen appears** *(expected for self-built unsigned installers)*:
   - Because you built this installer locally without paying for a commercial code-signing certificate, Windows Defender SmartScreen displays a blue popup saying **"Windows protected your PC"**.
   - Click **`More info`** (underlined link under the message).
   - A new button labeled **`Run anyway`** appears at the bottom—click **`Run anyway`** to start the installer.
3. Follow the Inno Setup wizard:
   - Installs per-user by default (`{autopf}\Magix`, no admin prompt required unless you choose a system-wide directory).
   - Optionally check **Create a desktop shortcut**.
   - Adds **Magix**, **Magix Diagnostics**, and **Uninstall Magix** to the Start Menu.
4. Launch **Magix** when installation finishes (or later from the Start Menu).

#### Option B: Using the Portable ZIP (`Magix-Portable-1.0.0.zip`)
1. Right-click `releases\windows\Magix-Portable-1.0.0.zip` -> **Extract All...** into a folder such as `C:\Tools\Magix\`.
2. Double-click **`freefall-windows.exe`** inside the extracted folder.
   - If SmartScreen prompts on first launch, click **`More info`** -> **`Run anyway`**.

### Step 3: First Launch & Quick Verification on Windows
- **System Tray & Command Box**: Magix opens directly as a quiet background tray icon + glowing cyan HUD Command Box with **no console window**.
- **Emergency Stop**: Press **`Esc` twice within 1 second** at any time (or click **Stop** in the Command Box or tray menu) to halt actions immediately.
- **API Keys**: Save your provider API key in **Settings**; keys are encrypted by Windows Credential Manager under `Magix:<KEY_NAME>`.
- **Diagnostics**: Open **Magix Diagnostics** from the Start Menu, or run the following in PowerShell to inspect your desktop state, exclusions, audio devices, Credential Manager status, and Python brain path:
  ```powershell
  .\freefall-windows.exe doctor
  .\freefall-windows.exe --self-test
  ```

---

## Part 2: Android (Keystore, Build, Backup & Sideload)

### What You Need Before Building on Android
1. **JDK 17 or newer** (provides `keytool`)
2. **Android SDK** with **Platform API 36**, **Build-Tools**, and **Platform-Tools (`adb`)**
3. **Gradle** (either `gradle` on your `PATH`, `android\gradlew.bat`, or the cached Gradle distribution in `%USERPROFILE%\.gradle\wrapper\dists\`)
4. **An Android phone running Android 10 (API 29) or newer** *(Android 13+ permission steps are noted below)*

### Step 1: Generate Your Release Keystore & Build the APK / AAB
1. Open **PowerShell** in the `Magix` repository root folder.
2. Run the automated Android release build script:
   ```powershell
   .\android\build_release.ps1 -RunTests
   ```
   *(Omit `-RunTests` if you only want to build without running unit tests first.)*
3. Here is what the script walks you through on your first run:
   - **Keystore Creation (`android/keystore/magix-release.jks`)**: If no keystore exists yet, the script runs `keytool` (`RSA 2048`, alias `magix`, valid for **9,125 days / 25 years**). Follow the prompts to set a strong keystore password and optional certificate details (Name/Organization).
   - **Signing Config (`android/keystore.properties`)**: If `android/keystore.properties` does not exist yet, the script asks for your `storePassword` and `keyPassword` using masked password prompts and writes a local gitignored `android/keystore.properties` file. *(Alternatively, you can copy `android/keystore.properties.example` to `android/keystore.properties` and edit the `CHANGE_ME` values yourself before running the script.)*
   - **Release Build**: Runs `gradle -p android assembleRelease bundleRelease --no-daemon` with R8 full-mode shrinking, resource shrinking, and `isDebuggable = false`.
   - **Verification**: Copies the signed outputs to `releases/android/` and runs `apksigner verify --print-certs` to confirm the APK signature is valid.
4. Confirm both release files exist after the script prints **`Magix Android v1.0.0 release build complete!`**:
   - **`releases/android/Magix-1.0.0-release.apk`** (for direct phone installation / sideloading)
   - **`releases/android/Magix-1.0.0-release.aab`** (Android App Bundle for Play Store / bundle distribution)

---

### Step 2: Safely Back Up Your Android Keystore Offline (Do This Immediately!)

> [!CAUTION]
> **Protect your release keystore like a master password.** Both `android/keystore/magix-release.jks` and `android/keystore.properties` are excluded from Git by `.gitignore` so secrets are never leaked to a repository—which also means **Git will not back them up for you**.

If you lose `magix-release.jks` or forget its passwords:
- You **cannot** install future `v1.x` / `v2.0` release APKs over your existing app without uninstalling first (which erases local app settings and AndroidKeyStore-encrypted API keys).
- You **cannot** publish updates to the same package ID (`com.magix.assistant`) on any app store that uses that upload key.

**How to back it up safely offline:**
1. Copy **both** of these files onto an **offline encrypted USB flash drive** (e.g., BitLocker To Go, VeraCrypt container, or password-protected encrypted archive):
   - `android\keystore\magix-release.jks`
   - `android\keystore.properties`
2. Store the keystore password, key password, and alias (`magix`) inside an **offline/encrypted password manager** (such as KeePassXC or Bitwarden) in a separate entry.
3. Keep the encrypted backup drive in a safe physical location (and optionally a second offline backup in a different safe place).
4. **Never** commit `.jks` or `keystore.properties` to Git, email them unencrypted, or upload them to public cloud drives without strong encryption.

---

### Step 3: Uninstall Any Previous Debug Build First

If you previously installed a debug build (`app-debug.apk`) of Magix on your phone, **you must uninstall it before installing `Magix-1.0.0-release.apk`**. Android blocks installing a release-signed APK over a debug-signed APK because their signing keys do not match (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`).

Choose **one** of these methods:
- **On your phone:** Long-press the **Magix** app icon -> tap **App info** (or **ℹ**) -> tap **Uninstall** -> **OK**. *(Or go to **Settings -> Apps -> Magix -> Uninstall**.)*
- **Via USB (`adb`):**
  ```powershell
  adb uninstall com.magix.assistant
  ```

---

### Step 4: Sideload `Magix-1.0.0-release.apk` onto Your Phone

#### Method A: Install Over USB Using `adb`
1. On your phone, open **Settings -> About phone** and tap **Build number** 7 times until Developer options are enabled.
2. Open **Settings -> System -> Developer options** and turn on **USB debugging**.
3. Plug your phone into your PC via USB and tap **Allow** on the *"Allow USB debugging?"* prompt on the phone screen.
4. Confirm your phone is detected:
   ```powershell
   adb devices
   ```
5. Install the signed release APK:
   ```powershell
   adb install -r releases\android\Magix-1.0.0-release.apk
   ```
   *(If `adb` is not on your `PATH`, use `%LOCALAPPDATA%\Android\Sdk\platform-tools\adb.exe`.)*

#### Method B: Install Directly on the Phone (File Transfer, No `adb` Needed)
1. Copy `releases\android\Magix-1.0.0-release.apk` to your phone's **Downloads** folder (via USB file transfer, Nearby Share / Quick Share, etc.).
2. Open the **Files** app on your phone and tap **`Magix-1.0.0-release.apk`**.
3. If Android asks to allow installing unknown apps for your file manager, tap **Settings**, toggle **Allow from this source**, go back, and tap **Install**.

---

### Step 5: Enable Required Permissions on Android

Open **Magix** on your phone and switch to the **Permissions** tab—each permission has a live status indicator and a shortcut button straight to the right Android settings page.

1. **Enable Accessibility -> Magix Assistant** *(Required for reading on-screen controls & Drive mode gestures)*
   - In Magix **Permissions**, tap the Accessibility shortcut (or open phone **Settings -> Accessibility -> Installed apps -> Magix Assistant**).
   - Toggle **Use Magix Assistant** **ON** and tap **Allow**.
   - **Important for Android 13+ sideloaded APKs ("Restricted setting"):** If the **Use Magix Assistant** switch is greyed out and shows *"For your security, this setting is currently unavailable"*:
     1. Open phone **Settings -> Apps -> See all apps -> Magix**.
     2. Tap the **⋮** (three-dot menu in the top-right corner) -> tap **Allow restricted settings**.
     3. Unlock with your fingerprint or PIN.
     4. Return to **Settings -> Accessibility -> Installed apps -> Magix Assistant** and turn **Use Magix Assistant** **ON**.

2. **Enable Screen Capture** *(Required for visual screen context)*
   - In Magix **Home** or **Permissions**, tap **Start Screen Capture**.
   - Android displays a system consent popup—choose **Entire screen** (if prompted) and tap **Start now**.
   - For your privacy, Android requires **fresh consent every session** and never keeps screen capture permission permanently across restarts. A persistent **STOP** notification stays visible in your notification shade whenever capture is active.

3. **Enable Notifications** *(Recommended on Android 13+ / API 33+)*
   - Tap **Allow** when Magix asks for notification permission (or go to **Settings -> Apps -> Magix -> Notifications -> Allow notifications**).
   - Keeping notifications enabled ensures the persistent **STOP** button is always one swipe away while screen capture is running.

4. **Microphone** *(Optional)*
   - Grant under **Settings -> Apps -> Magix -> Permissions -> Microphone** if using voice features.

5. **Configure API Keys & Privacy Exclusions**:
   - Open Magix **Settings**, choose your model provider (**NVIDIA** is selected by default), enter your API key (stored locally via hardware-backed `AndroidKeyStore` AES-256-GCM), and optionally add custom banking/private app keywords beyond the built-in UPI, banking, and password-manager exclusions.
