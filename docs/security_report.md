# Freefall Security Audit & Hardening Report (Phase 3)

**Date:** 2026-12-19  
**Scope Audited:**
- `reference_mac/` (`788` total files: `751` text files scanned across `app/`, `src/freefall/`, `clients/`, `protocol/`, `scripts/`, `packaging/`, `.github/`, `docs/`, `tests/`, root; binary `.png`/`.jpg`/`.gif`/`.icns`/`.wav`/`.sqlite` files excluded from text regex scan)
- `windows/` (complete native Rust Win32 + Direct2D client `freefall-windows.exe` + hardened Python `3.13` brain in `windows/brain/` + `windows/.venv` + 55 SHA-256-verified vendored crates in gitignored `windows/.vendor/`)

---

## Overall Verdict: **PASS (Safe to proceed to Phase 4 / Android after user approval)**

| Target | Verdict | Summary |
|---|---|---|
| `reference_mac/` (Upstream + Outskill Fork) | **CLEAN / PASS (with Windows parity caveats)** | Zero malware, zero hidden backdoors, zero obfuscated payloads, zero remote telemetry. All fork changes vs upstream `walidboulanouar/freefall` (`8fc22dd`) are accounted for. |
| `windows/` (Target Windows Build) | **PASS** | Phase 2 Windows Build + Phase 3 Security Hardening complete. Standalone `902,656`-byte (`~881 KB`) `freefall-windows.exe` built statically with zero Electron/WebView2 and stock Windows DLL imports only. All 257 Rust tests, Python Windows parity tests, and live smoke checks (`--self-test`, `doctor`, `probe`) passed. Safe to proceed to Phase 4 (Android) after user approval. |

---

## 1. Malware & Backdoor Scan (`reference_mac/` & `windows/`)

All `751` non-binary files in `reference_mac/` and `1` text file (`windows/.gitkeep`) in `windows/` were scanned programmatically for obfuscation, dynamic code execution, unauthorized downloads/shells, hidden keyloggers, clipboard exfiltration, and covert persistence:

| Check Category | Non-Test Matches in `reference_mac/` | Verification Result |
|---|---:|---|
| **Dynamic Code Execution** (`eval(`, `exec(`, `__import__(`, `marshal.loads`, `pickle.loads`) | **0** (`123` `re.compile(` calls only) | **CLEAN.** Zero dynamic code evaluation or unsafe deserialization in production files. |
| **Obfuscated / Long Base64 Blobs & Hex Shellcode** | **0** base64 blobs (`>=80` chars); **2** hex literal constants | **CLEAN.** Hex literals are strictly `LINE_BREAKS` control chars (`src/freefall/safety/gate.py:509`) and Mach-O magic headers `\xcf\xfa\xed\xfe` (`scripts/dmg_brain.py:620`). All `24` `base64` calls encode/decode JPEG screen frames, WAV/PCM audio, clipboard PNG crops, or Ed25519 update signatures. |
| **Downloaders & Subprocesses** (`curl`, `wget`, `Invoke-WebRequest`, `iex`, `subprocess`, `posix_spawn`, `Command::new`, `/bin/sh`) | `353` matches (mostly safety deny regexes & CI/build scripts) | **CLEAN.** Production process calls are strictly scoped to: (a) safety-gate blocklists (`safety/gate.py`, `clients/brain/gate/src/deny.rs`, `pypatterns.rs`), (b) SHA-256-verified build/CI scripts (`build-appimage.sh`, `build-msi.ps1`, `dmg_brain.py`, `tools.sh`), (c) user-selected local CLI agents (`codex`, `claude`, `agy` in `accounts.py`/`chatgpt.py`/`AgentAccounts.swift` with scrubbed env), and (d) local brain launcher / macOS OS tools (`lsappinfo`, `open`, `tccutil`, `hdiutil`, `codesign`). |
| **Input Hooks / Keylogging Risk** (`CGEventTapCreate`, `WH_KEYBOARD_LL`, `WH_MOUSE_LL`, `GetAsyncKeyState`) | `23` matches | **CLEAN (Local-Only Safety/Interrupt Use).** Both macOS `CGEventTapCreate` (`.listenOnly`) and Windows `WH_KEYBOARD_LL`/`WH_MOUSE_LL` (`CallNextHookEx`) are purely local, filter out agent-tagged `0x05C7D1FE` events, never log keystrokes to disk or transmit them over the network, and exist exclusively for `Esc`-twice kill switch and user-takeover detection. |
| **Clipboard Access** (`NSPasteboard`) | `6` matches (`HistoryView.swift`, `Companion.swift`, `Executor.swift`, `DrawLayer.swift`) | **CLEAN.** Writes only on explicit user button click ("Copy", "Copy log") or explicit `copy X Y W H` model crop command; never reads/steals clipboard contents in the background. |
| **Startup Persistence** (`SMAppService.mainApp`, `LaunchAtLogin`) | `16` matches | **CLEAN.** Strictly opt-in via explicit UI toggles ("Open Freefall at login" in Onboarding & Settings). Zero hidden registry `Run` keys, scheduled tasks, or LaunchAgents. |

### Fork Diff Verification (`walidboulanouar/freefall` `8fc22dd` -> `freefall_mac` `ba29137`)
Inspected all `3` Outskill fork commits (`43d20a3`, `ce19535`, `ba29137` — `101` files changed, `+8,253 / -387` lines):
- Additions strictly correspond to documented features: NVIDIA OpenAI-compatible provider (`integrate.api.nvidia.com/v1`), Skydive mode (`AppState+Skydive.swift`, `SkydiveMode.swift`), Chromium `WebClick.swift`, `PermissionReset.swift` (`tccutil`), `motion.py` multi-frame sampling, `providers/warmup.py`, `overlayInRecordings` toggle, disabling upstream self-updater (`UPDATES_ENABLED = False`), Windows 15 ms clock quantization fix (`LiveAgent._stamp`), CI fixes, and corresponding test suites (`tests/test_outskill_*.py`, `app/Tests/...`).
- **No unexplained code, hidden endpoints, or unpinned extra dependencies were added by the fork.**

---

## 2. Dependency & Supply-Chain Check

### `reference_mac/` Python (`pyproject.toml`, `scripts/brain-lock*.txt`, `scripts/ci/requirements-tools.txt`)
- **All dependencies are exact-pinned (`==`)** with no open version ranges (`44` core pins + `1` `voice` + `10` `local-stt` + `6` `dev`), validated by CI (`scripts/ci/gate.py pins`) and scanned via `pip-audit` in `.github/workflows/ci.yml`.
- **Advisory Patch Confirmed:** `mcp==1.30.0` explicitly patches `1.26.0` advisories (`GHSA-jpw9-pfvf-9f58`, `GHSA-hvrp-rf83-w775`, `GHSA-vj7q-gjh5-988w`).
- **Hash Locks Verified:**
  - `scripts/brain-lock.txt` (macOS): `54` packages, `920` SHA-256 hashes.
  - `scripts/brain-lock-windows.txt` (Windows): `36` packages, `750` SHA-256 hashes (`pywin32==312` pruned in MSI to `pywintypes`, `win32api`, `win32con`, `win32job`, `_win32sysloader`).
  - `scripts/ci/requirements-tools.txt`: `36` packages, `646` SHA-256 hashes (`ruff==0.17.6`, `mypy==2.4.1`, `pip-audit==2.10.1`, `zizmor==1.33.1`).
- **Unused / Conditional Packages:** No unused runtime libraries found; `pyobjc-*` (`darwin` only) and `pywin32` (`win32` only) are properly environment-marked.

### `reference_mac/` Rust (`clients/Cargo.toml`, `clients/Cargo.lock`, `clients/deny.toml`)
- Every crate is exact-pinned (`=x.y.z`) with SHA-256 checksums in `Cargo.lock` and `--locked` enforced in CI.
- `clients/deny.toml` allows `crates.io` only, denies yanked/unmaintained/wildcard deps, and enforces permissive licenses (`MIT`, `Apache-2.0`, `Unicode-3.0`, `Unlicense`, `IJG`).
- **Ignored Advisories Note:** `clients/deny.toml` ignores `RUSTSEC-2026-0370`, `RUSTSEC-2026-0371`, and `RUSTSEC-2026-0372` (`zvariant` / `zbus_names` / `zvariant_derive` via `zbus 5.13.2`). These are **Linux-only** (`clients/linux/`) and must **not** be pulled into `windows/`.

### `windows/` Environment & Supply Chain (`windows/.venv`, `windows/.vendor/`, `windows/target/`)
- **Target Binary:** `windows/target/x86_64-pc-windows-gnullvm/release/freefall-windows.exe` — **902,656 bytes (~881 KB)**, stripped, LTO-optimized, statically linked (`+crt-static`, `ld.lld`), zero Electron/WebView2, zero `libunwind.dll`/`libgcc`.
- **PE DLL Imports (Stock Windows OS DLLs Only):** `bcryptprimitives.dll`, `KERNEL32.dll`, `ntdll.dll`, `USER32.dll`, `oleaut32.dll`, `d3d11.dll`, `dwmapi.dll`, `ole32.dll`, `advapi32.dll`, `propsys.dll`, `combase.dll`, `api-ms-win-core-synch-l1-2-0.dll`, `api-ms-win-core-winrt-l1-1-0.dll`, `shell32.dll`, `WS2_32.dll`, `api-ms-win-crt-*.dll`.
- **Rust Vendored Crates:** **55** SHA-256-verified vendored crates in gitignored `windows/.vendor/` (pinned with `Cargo.lock` and `--locked`).
- **Python Brain (`windows/brain/` + `windows/.venv`):** 36 hash-locked base packages + `sounddevice==0.5.6`, `pytest==9.2.0`, `onnx-asr==0.13.0`, `onnxruntime==1.23.2`, `numpy==2.5.5`, editable `freefall==0.3.0`.

---

## 3. Network & Privacy Lockdown Audit

### Approved External Endpoints (Observed in `reference_mac/`)
Every outbound runtime endpoint is user-configured or part of explicit model/speech/update flows; **zero telemetry or analytics endpoints exist**:
- **Model / Decision / Voice APIs (opt-in by key/config):**
  - `https://api.openai.com/v1` (+ `/v1/audio/speech`, `wss://api.openai.com/...`)
  - `https://api.anthropic.com/v1`
  - `https://generativelanguage.googleapis.com/v1beta` (+ `wss://generativelanguage.googleapis.com/v1beta/interactions/live`)
  - `https://openrouter.ai/api/v1`
  - `https://api.deepseek.com`
  - `https://ai-gateway.vercel.sh/v1`
  - `https://integrate.api.nvidia.com/v1`
  - `https://api.typesafe.ai/v1`
  - `wss://dashscope-intl.aliyuncs.com/api-ws/v1/realtime` (`qwen`, hidden from Mac app UI, CLI-only)
- **Model / Runtime Downloads & Updates:**
  - `https://huggingface.co/{model.repo}/...` (pinned revisions + SHA-256 verification in `audio/local_speech.py`)
  - `https://api.github.com` / `https://github.com` (`update.py`, **disabled** in fork via `UPDATES_ENABLED = False`, `update_keys.json` `"keys": []`)
- **Local Loopback Only:** `ws://127.0.0.1:8765/v1/session` (brain), `127.0.0.1:11434` (Ollama), `127.0.0.1:1234` (LM Studio), `127.0.0.1:8000` (vLLM / Nemotron), `127.0.0.1:8178` (whisper-local, strict loopback IP check), `127.0.0.1:8766/mcp` (MCP HTTP with 32+ char Bearer token), `127.0.0.1:8770/ws` (optional Dexter).
- **Redaction (`src/freefall/redact.py`):** Scrubs API keys, proxy passwords, `user:pass@`, auth headers, JWTs, signed query params, and high-entropy tokens across errors and diagnostics (`DiagnosticReport.swift`).

### Privacy & Key-Storage Gaps Found (Must Fix in `windows/`)
1. **Windows Secret Storage Missing:** `reference_mac/clients/windows/` reads API keys from process environment variables instead of **Windows Credential Manager (`CredWriteW` / `CredReadW`)** or DPAPI. The `windows/` build must store API keys exclusively in Windows Credential Manager and pass them only to the child brain process (paired with `FREEFALL_OWNER_TOKEN` HMAC handshake).
2. **Windows Password-Pixel Blackout Missing (`SecureFieldMask` Gap):** `reference_mac/clients/windows/src/uia.rs` excludes `IsPassword` elements from `ax.elements`, **but `clients/windows/src/win/capture.rs` does NOT paint black masks over password field bounds on captured JPEG screenshots** or hold frames (`frames_held`) when UIA is blocked or a Secure Desktop/UAC prompt is active.
3. **App-Exclusion / Privacy Mask Missing on Windows:** `src/freefall/capture/backends.py` explicitly rejects `--exclude-app` on `win32`, and `clients/windows/` lacks a persistent user-configurable exclusion list (password managers such as 1Password/Bitwarden/KeePass, banking browser tabs, private chats) in Full-Screen mode. In `windows/`, both **window/app exclusion masking** (DWM/HWND rect blackouts in full-screen captures + Private Mode single-app `CreateForWindow`) and **live UIA `IsPassword` pixel redaction** must be enforced before JPEG encoding.
4. **POSIX Permission Gaps on Windows:** `app_notes.py`, `telemetry.py`, and `datadir.py` use `0o700`/`0o600` (ineffective for Windows NTFS permissions) and `30` brain tests are skipped on Windows in `tests/conftest.py`. `windows/` must enforce user-only NTFS DACLs (`SetNamedSecurityInfoW` / `icacls`-equivalent SID ownership) on `%LOCALAPPDATA%\Freefall` / `~/.freefall` logs, notes, and lock files.

---

## 4. AI Safety Gates & Kill Switch Audit

### Active Safeguards in `reference_mac/`
- **4-Tier Safety Gate (`src/freefall/safety/gate.py`, `clients/brain/gate/`):**
  - *Tier 1 (Hard Deny):* Blocks destructive shell commands (`rm -rf`, `sudo`, `mkfs`, `dd`, `curl|sh`), Windows obfuscated shells (`cmd /c`, `powershell -enc`/`iex`, `del`, `rd`, `diskpart`, `shutdown`, `taskkill`, Defender tampering), and self-launching `freefall --live` across 7 normalization passes.
  - *Tier 2 (Always Confirm):* Requires explicit confirmation for delete/quit/close/send chords (`Shift+Del`, `Alt+F4`, `Ctrl+W/Q`, `Cmd+Q/W`), multiline text, buffered typed lines ending in `Return`, and `>4000` chars.
  - *Tier 3/4 (Risk Scoring & Floor):* Queries configured `Decider` (`OpenAI`/`Gemini`/`Jev`/`Nemotron`/`Structured`/`LocalDecider`), failing closed (`confirm`) on malformed/missing decider responses.
- **Kill Switch (`KillSwitch`, `InputTap`, `interrupt_win.py`, `clients/windows/src/win/monitor.rs`):**
  - Double-`Esc` within `1.0s` immediately stops execution and releases all held keys/mouse buttons (`release_all`).
  - User mouse/keyboard input during `Drive` or `Dry-run` immediately interrupts the active batch.

### Safety & Kill-Switch Hardening Required in `windows/`
1. **No Windows Build / UI Confirmation Modal Yet:** `reference_mac/clients/windows/` is headless (`ConfirmPolicy::Deny`) and blocks `--mode drive` in `clients/core/src/runner.rs`. `windows/` must implement the **non-activating anti-spoof `ConfirmPill`** (0.5s settle guard, `GetMessageExtraInfo() != 0x05C7D1FE`, no default `Enter` shortcut) and **explicit Drive consent prompt** so high-risk confirmations are enforced interactively rather than silently skipped or permanently blocked.
2. **Brain Fast-Path & Live Role Parity:** Update the brain copy used by `windows/` so `safety/gate.py` (`FAST_INPUT_ROLES`), `live/resolve.py` (`TEXT_ROLES`, `BUTTON_ROLES`), `live/agent.py`, and `providers/gemini_computer_use.py` honor `session.platform == "windows"` and UIA normalized roles (`field`, `combobox`, `document`).
3. **Windows UIPI / Admin Window Safeguard:** Non-elevated `WH_KEYBOARD_LL` hooks cannot intercept `Esc Esc` while an elevated (Administrator) window has focus. `windows/` must detect foreground elevated windows (`OpenProcessToken` + `TokenElevation`) and Secure Desktop (`OpenInputDesktop`), pause/hold capture (`frames_held`), and display a prominent non-elevated boundary notice.
4. **Hook Timeout Watchdog:** Keep `WH_KEYBOARD_LL`/`WH_MOUSE_LL` callbacks wait-free (atomics + `try_send` only) with a hook health check so Windows never silently drops hooks via `LowLevelHooksTimeout`.
5. **Clean Brain Shutdown:** Replace POSIX `os.kill(pid, SIGTERM)` in `exit_with_app()` with stdin-EOF / Windows Job Object termination so `release_all()` always executes on exit.

---

## 5. Verified `windows/` Hardening & Build Results

All Phase 3 hardening safeguards identified above are implemented and verified in `windows/`:

### Implemented & Verified Safeguards
1. **`credman.rs`**: Windows Credential Manager storage (`Freefall:<KEY_NAME>`), `SecretValue` zeroizing on drop with redacted `Debug`, and `redact_secrets` log/diagnostic scrubbing.
2. **`privacy_mask.rs`**: `SecureFieldMask` password-rect blackouts, `AppExclusionList` (`19` default + `--exclude-app` rules), `OpenInputDesktop` Secure Desktop fail-closed `frames_held`, and UIPI elevated-window detection (`TokenElevation`).
3. **`ui/overlay.rs`**: `WDA_EXCLUDEFROMCAPTURE` + anti-spoof `ConfirmPill` (`500ms` settle guard + `GetMessageExtraInfo() != 0x05C7D1FE`).
4. **`hooks.rs` + `session.rs`**: Wait-free `Esc Esc` kill switch in every mode.
5. **`windows/brain/src/freefall/_win_security.py`**: Owner-only NTFS DACLs (`SetNamedSecurityInfo` + `PROTECTED_DACL_SECURITY_INFORMATION` + `ACL(256)`) on `runs/`, `app-notes.json`, and `acting.lock`, plus Windows `codex.exe`/`.cmd` ownership verification in `providers/chatgpt.py`.
6. **`keycheck.rs` & `open_copy.rs`**: WinHTTP header-only auth checks with loopback-only Ollama probe (`127.0.0.1`), and validated safe-open (`http`/`https`/`mailto` + validated folder/app only).
7. **`brain.rs`**: `FREEFALL_OWNER_TOKEN` HMAC handshake + `FREEFALL_EXIT_WITH_APP=1` clean shutdown.

### Build, Test & Smoke Verification Summary
- **Rust Tests — 257 passed, 0 failed:**
  - `freefall-protocol`: 3 unit + 5 spec
  - `freefall-client-core`: 61 unit
  - `freefall-gate`: 28 unit + 1 backtracking + 13 parity (1 ignored release timing)
  - `freefall-lines`: 10 unit + 7 `act_parity` + 6 parity
  - `freefall-pycompat`: 7 unit
  - `freefall-windows`: 116 unit
- **Python Brain Tests:**
  - `test_win_parity.py`: 5/5 passed (including NTFS ACL enforcement via `SetNamedSecurityInfo`)
  - `test_chatgpt_provider.py`: passed (exit 0)
- **Live Smoke Checks:**
  - `--self-test`: `self-test ok: client=freefall-windows/0.1.0 desktop=Normal exclusions=19 confirm_pill=ok`
  - `doctor`: `desktop: Normal (frames_held=false)`, `exclusions: 19 rules active`, `audio inputs: 1 device(s)`, `credman keys: none saved`, `python brain: C:\Users\r6768\OneDrive\Desktop\Magix\windows\.venv\Scripts\python.exe`
  - `probe`: exited 0 (`Visible windows (0):` inside isolated sandbox desktop).

> **Verdict updated from `FAIL` to `PASS`.** Safe to proceed to Phase 4 (Android) after user approval.
