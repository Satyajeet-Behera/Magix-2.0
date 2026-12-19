# Magix for Windows

Native Windows client for **Magix** — a lightweight, security-hardened voice-and-screen computer-use agent with **zero Electron and zero WebView2** and a glowing blue J.A.R.V.I.S.-inspired HUD (`#060B18` obsidian/navy, `#00E5FF` electric cyan, `#1E88E5` cobalt blue).

---

## Architecture Overview

Magix on Windows splits UI/OS control from reasoning/provider orchestration across two local processes communicating over loopback WebSocket (`ws://127.0.0.1:8765/v1/session`) with an owner-token handshake (`FREEFALL_OWNER_TOKEN`):

- **Native Rust Client (`windows/crates/`)**
  - **UI (`crates/app/src/ui/`)**: Win32 + Direct2D/DirectWrite — embedded `magix.ico` system tray icon, dark-navy/cyan HUD floating Command Box, click-through screen overlay (`WDA_EXCLUDEFROMCAPTURE`) with Companion Drop and draw shapes, anti-spoof `ConfirmPill`, 5-step Onboarding, 7-pane Settings, and 6-clock History waterfall.
  - **OS Backends (`crates/app/src/`)**: UI Automation (`uia.rs`), Windows Graphics Capture (`win/`), keyboard/mouse injection and wait-free low-level hooks (`hooks.rs`, `keys.rs`), WASAPI audio & WinRT SpeechSynthesizer (`audio.rs`), Windows Credential Manager (`credman.rs`), WinHTTP key checks (`keycheck.rs`), safe open & clipboard (`open_copy.rs`).
  - **Shared Workspace Crates**: `freefall-protocol` (`crates/protocol`), `freefall-client-core` (`crates/core`), `freefall-pycompat` (`crates/pycompat`), `freefall-gate` (`crates/gate`), `freefall-lines` (`crates/lines`) — preserved for wire compatibility with `windows/brain/`.
  - **Binary**: `freefall-windows.exe` (`windows/crates/app`, reporting `magix-windows/0.1.0`).
- **Hardened Python 3.13 Brain (`windows/brain/` + `windows/.venv`)**
  - Local reasoning/tool loop, MCP server, provider adapters, safety gate, and optional local speech-to-text (`onnx-asr` + `onnxruntime`).
  - Launched automatically by `freefall-windows.exe` (checking `windows/.venv/Scripts/python.exe` with `PYTHONPATH=windows/brain/src`, `FREEFALL_OWNER_TOKEN`, and `FREEFALL_EXIT_WITH_APP=1`).

---

## Local Setup

Run all commands below in **PowerShell** from the repository root (unless noted as inside `windows/`).

### 1. Python 3.13 Virtual Environment (`windows/.venv`)

Create the isolated virtual environment and install pinned dependencies using `uv`:

```powershell
# Create Python 3.13 venv in windows/.venv
uv venv --python 3.13 windows/.venv

# Install hash-locked Windows brain dependencies
# (use reference_mac/scripts/brain-lock-windows.txt if not copied into windows/)
uv pip install --python windows/.venv/Scripts/python.exe `
  -r reference_mac/scripts/brain-lock-windows.txt

# Install voice, test, and local on-device STT dependencies
uv pip install --python windows/.venv/Scripts/python.exe `
  sounddevice==0.5.6 `
  pytest==9.2.0 `
  onnx-asr==0.13.0 `
  onnxruntime==1.23.2 `
  numpy==2.5.5

# Install the hardened Windows brain in editable mode (no dependency upgrades)
uv pip install --python windows/.venv/Scripts/python.exe `
  --no-deps -e windows/brain
```

### 2. Rust Toolchain (`1.98.1`)

#### Option A: Standalone `.exe` via `x86_64-pc-windows-gnullvm` (no Visual Studio Build Tools)

Produces a self-contained binary with **zero external MinGW runtime DLLs**:

```powershell
rustup toolchain install 1.98.1 --target x86_64-pc-windows-gnullvm
```

Pass the following `RUSTFLAGS` when building or testing with `gnullvm` + `rust-lld`:

```powershell
$env:RUSTFLAGS = "-C linker-flavor=ld.lld -C link-self-contained=yes -C target-feature=+crt-static"
```

#### Option B: Standard MSVC Toolchain (Visual Studio Build Tools)

If you already have Visual Studio Build Tools ("Desktop development with C++") installed, you can use the default `x86_64-pc-windows-msvc` target without custom `RUSTFLAGS`:

```powershell
rustup toolchain install 1.98.1 --target x86_64-pc-windows-msvc
```

---

## Build, Test, and Run

Run Cargo commands from `windows/`:

```powershell
cd windows
```

### Build

```powershell
# Debug build (gnullvm standalone)
$env:RUSTFLAGS = "-C linker-flavor=ld.lld -C link-self-contained=yes -C target-feature=+crt-static"
cargo build --target x86_64-pc-windows-gnullvm --workspace --locked

# Release build (size-optimized, LTO, stripped symbols)
cargo build --target x86_64-pc-windows-gnullvm --release -p freefall-windows --locked
```

For MSVC users, omit `$env:RUSTFLAGS` and `--target x86_64-pc-windows-gnullvm`.

### Test

```powershell
# Rust unit & integration tests
cargo test --target x86_64-pc-windows-gnullvm --workspace --locked

# Python brain tests
.\.venv\Scripts\python.exe -m pytest brain/tests
```

> **Note for 360 Total Security users:** See the antivirus false-positive note under [Known Windows Limitations](#known-windows-limitations) if `pytest` fails creating `tmp_path` directory links.

### Run & CLI Flags

The built binary lives at `windows/target/x86_64-pc-windows-gnullvm/release/freefall-windows.exe` (or `target/debug/freefall-windows.exe` for debug / MSVC builds).

```powershell
# Default launch: starts system tray icon, overlay, and floating Command Box
.\target\x86_64-pc-windows-gnullvm\release\freefall-windows.exe

# Run diagnostics (checks Python brain, UIA, capture, audio, credentials, desktop state)
.\target\x86_64-pc-windows-gnullvm\release\freefall-windows.exe doctor

# Inspect UI Automation tree for the active window
.\target\x86_64-pc-windows-gnullvm\release\freefall-windows.exe ax

# Probe screen capture, monitor geometry, and input/elevation boundaries
.\target\x86_64-pc-windows-gnullvm\release\freefall-windows.exe probe

# Run with fake screen/brain backend (for offline testing and CI)
.\target\x86_64-pc-windows-gnullvm\release\freefall-windows.exe --fake

# Run a single text command without opening interactive voice capture
.\target\x86_64-pc-windows-gnullvm\release\freefall-windows.exe --text "Describe what is on screen"

# Exclude additional sensitive apps or window titles from full-screen captures
.\target\x86_64-pc-windows-gnullvm\release\freefall-windows.exe --exclude-app "Signal" --exclude-app "Bank"
```

---

## Active Phase 3 Security Safeguards

All core hardening fixes required by the Phase 3 security audit (`docs/security_report.md`) are built into `windows/`:

1. **Windows Credential Manager (`credman.rs`)**: API keys are stored via `CredWriteW` / `CredReadW` / `CredDeleteW` under target prefix `Magix:<KEY_NAME>` (with legacy `Freefall:` read fallback) instead of plaintext config files or global environment variables. Keys are passed only to the child brain process paired with `FREEFALL_OWNER_TOKEN`. `redact_secrets()` scrubs sensitive values across logs and diagnostics.
2. **Password-Field Blackouts (`SecureFieldMask`)**: Caches UI Automation `IsPassword` element bounding rects and paints solid black over them in RGBA/BGRA capture buffers **before** JPEG encoding.
3. **Sensitive App Exclusions (`AppExclusionList`)**: Built-in defaults exclude common password managers (`1password`, `bitwarden`, `keepass`, `keepassxc`, `dashlane`, `lastpass`, `enpass`, `authy`) and banking keywords, extensible via `--exclude-app` and **Settings → Privacy**. Excluded windows are blacked out in full-screen captures.
4. **Secure Desktop Fail-Closed Hold**: Detects Secure Desktop / UAC prompts via `OpenInputDesktop` and holds frames (`frames_held`) rather than capturing or continuing silently.
5. **`Esc Esc` Kill Switch & Wait-Free Hooks**: Low-level `WH_KEYBOARD_LL` / `WH_MOUSE_LL` hooks use wait-free atomics/`try_send`, ignore agent-tagged input (`0x05C7D1FE`), stop execution on double-`Esc` within `1.0s`, and release all held keys/mouse buttons (`release_all`).
6. **Anti-Spoof `ConfirmPill`**: High-risk actions require confirmation through a non-activating overlay pill excluded from screen capture (`WDA_EXCLUDEFROMCAPTURE`), with a `0.5s` settle guard and `GetMessageExtraInfo() != 0x05C7D1FE` validation so the agent cannot click its own approval prompt.
7. **NTFS Owner-Only ACLs**: Local logs, notes, and state files under `%LOCALAPPDATA%\Magix` / `~/.magix` are restricted to the current Windows user SID instead of relying on POSIX `0o700`/`0o600` mode bits.

---

## Known Windows Limitations (Manual Test Checklist)

Test these behaviors manually on a real Windows desktop:

- **UIPI / Elevated (Administrator) Windows**: A non-elevated Magix process cannot inject input into or intercept `Esc Esc` hooks while an Administrator window has focus. Magix detects elevated foreground windows (`TokenElevation`) and shows a boundary warning — verify that the notice appears and that you can switch back to a non-elevated window cleanly.
- **Windows Graphics Capture (WGC) Yellow Capture Border**: Windows 10/11 displays a yellow border around windows or monitors while WGC capture is active. This is enforced by the OS as a user-privacy indicator.
- **Microphone Privacy Settings**: If voice input fails to enumerate or open a microphone, enable desktop app microphone access in Windows Settings:
  ```powershell
  start ms-settings:privacy-microphone
  ```
- **360 Total Security False Positive on `pytest` `tmp_path`**: Some antivirus suites (notably 360 Total Security) flag `pytest`'s `tmp_path-current` junction/symlink directory manipulation as suspicious. If tests fail with permission errors inside `%TEMP%\pytest-of-*`, add an exclusion for the pytest basetemp directory or run:
  ```powershell
  .\.venv\Scripts\python.exe -m pytest brain/tests --basetemp=brain\.scratch\pytest-tmp
  ```
