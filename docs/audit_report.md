# Freefall Cross-Platform Audit Report & Porting Plan (Windows & Android)

> **Phase 1 Status:** Read-only audit of all **788 files** in `reference_mac/` (commit `ba291372fbd50b0ddc9ccb645d556fefb0a2e27f` of `https://github.com/toolod-glitch/freefall_mac`). No Windows or Android application code has been written yet.

---

## 1. Executive Summary & Codebase Inventory

`reference_mac/` is **freefall_mac** (`0.3.0-outskill.1`), Outskill's fork of **Freefall `0.3.0`** (MIT License) — an open-source, model-agnostic voice-and-screen computer-use agent. Rather than being a single-language macOS app, the repository is a **multi-runtime monorepo** centered around a WebSocket client-brain protocol (`protocol/freefall-protocol.v1.json`):

1. **macOS Native Client (`app/`, 225 files):** Swift 5-mode (`swift-tools-version: 6.0`) AppKit + SwiftUI client (`FreefallApp`, `FreefallClient`, `FreefallCore`), headless test CLI (`freefall-client`), test target (`FixtureApp`), Apple resources, scripts, and 98 Swift test files.
2. **Python "Brain" Server & CLI (`src/freefall/`, 112 files):** Python 3.11+ async WebSocket server (`ws://127.0.0.1:8765/v1/session`), LLM planner loop, decision backends, safety gate, privacy/redaction, provider HTTP/WS adapters, audio/VAD/local-STT, MCP server, optional Dexter pointer client, and standalone CLI (`freefall`).
3. **Rust Cross-Platform Clients & Brain Port (`clients/`, 116 files):** Cargo workspace (`edition 2024`, MSRV `1.85`, CI pinned `1.98.1`) containing `protocol`, `core`, `linux`, **a headless `windows` client + WiX MSI packager**, and partial Rust ports of the brain's regex/safety gate and command line parser (`brain/pycompat`, `brain/gate`, `brain/lines`).
4. **Protocol, Packaging, CI, Docs, Benchmarks & Python Tests (`protocol/`, `scripts/`, `packaging/`, `.github/`, `docs/`, `benchmarks/`, `tests/`, root — 335 files):** JSON Schema Draft 2020-12 contract, SHA-256 hash-locked Python environments (`brain-lock.txt`, `brain-lock-windows.txt`), 224 Python test modules (`2,132` tests), 16 WAV fixtures, 15 benchmark JSONs, and static website.

### File Count Accounting (All 788 Non-`.git` Files Audited)

| Area | Files | Languages / Formats | Role |
|---|---:|---|---|
| Root (`README.md`, `CHANGELOG.md`, `BENCHMARKS.md`, `CONTRIBUTING.md`, `SECURITY.md`, `LICENSE`, `Makefile`, `pyproject.toml`, `.env.example`, `.gitignore`) | 10 | Markdown, TOML, Make | Project docs, pinned Python metadata, CI/build targets |
| `.github/` (`CODEOWNERS`, `dependabot.yml`, `pull_request_template.md`, 4 workflows) | 7 | YAML, Markdown | Multi-OS CI (`macos`, `ubuntu`, `windows`), CodeQL, OSSF Scorecard, Release |
| `app/` (`Package.swift`, `.gitignore`, `Resources/` [6], `scripts/` [13], `FreefallApp/` [24], `FreefallClient/` [36], `FreefallCore/` [39], `freefall-client/` [6], `FixtureApp/` [1], `Tests/` [98]) | 225 | Swift, Shell, Python, Plist/Entitlements, `.icns` | macOS GUI app, headless CLI, test fixture, macOS backends |
| `src/freefall/` (root [29], `act/` [12], `audio/` [8], `brain/` [5], `capture/` [7], `decide/` [9], `live/` [9], `mcp/` [1], `point/` [4], `providers/` [16], `safety/` [6], `server/` [4], `tasks/` [2]) | 112 | Python 3.11+, JSON | Planner brain, safety gate, LLM/Live adapters, STT/VAD, WS/MCP servers |
| `clients/` (root [7], `protocol/` [4], `core/` [19], `brain/` [31], `windows/` [28], `linux/` [26], `scripts/` [1]) | 116 | Rust, PowerShell, WiX, Shell, Python, JSON | Headless Windows/Linux clients, shared core, partial Rust brain |
| `protocol/` (`freefall-protocol.v1.json`, `README.md`) | 2 | JSON Schema, Markdown | Wire contract enforced across Python, Swift, and Rust |
| `scripts/` (`bench_*.py`, `dmg_brain.py`, `brain-lock*.txt`, `build_dmg.sh`, `check_dmg.sh`, `install.sh`, `ci/` [7]) | 16 | Python, Shell, Lockfiles | DMG/MSI brain staging, benchmarking, CI gates & security scans |
| `packaging/` (`homebrew/freefall.rb`) | 1 | Ruby | Homebrew cask template |
| `benchmarks/` + `assets/` + `docs/` | 53 | JSON, HTML, CSS, Markdown, PNG/GIF/SVG | Benchmarks, docs images, static site & release notes |
| `tests/` (224 `test_*.py`, 6 test helpers, 16 `.wav` fixtures) | 246 | Python, WAV (16 kHz PCM16) | Offline test suite & voice benchmarks |
| **Total** | **788** | | **100% audited** |

---

## 2. Exact Tech Stack, Languages & Dependencies

### 2.1 macOS Client (`app/Package.swift`, `Freefall-Info.plist`)
- **Language & Build:** Swift (`swift-tools-version: 6.0`, forced to `.swiftLanguageMode(.v5)`), built using **Apple Command Line Tools** without Xcode (`swift build && swift test`). Targets `macOS 14.0+` (`arm64` in DMG).
- **Compiler Workaround (`ViewState.swift`):** Defines `typealias ViewState<Value> = State<Value>` because `@State` in macOS 27 SDK resolves to a Swift macro requiring Xcode's `SwiftUIMacros` plugin (absent in Command Line Tools).
- **Apple Frameworks Linked:** `AppKit`, `SwiftUI`, `ScreenCaptureKit`, `ApplicationServices`, `AVFoundation`, `Speech`, `Carbon`, `CoreAudio`, `AudioToolbox`, `CoreImage`, `CoreMedia`, `CoreVideo`, `ImageIO`, `UniformTypeIdentifiers`, `QuartzCore`, `CryptoKit`, `Security`, `ServiceManagement`, `Combine`, `Darwin`.
- **External Swift Package Dependencies:** **Zero** third-party SwiftPM dependencies.

### 2.2 Python Brain (`pyproject.toml`, `scripts/brain-lock*.txt`)
- **Language & Build:** Python `>= 3.11` (installers pin CPython `3.13.18` on macOS, `3.13.17` embeddable PSF-signed on Windows, `3.12.16` on Linux AppImage), `setuptools==84.2.1`.
- **Core Pinned Dependencies (44 exact `==` pins):**
  - **Networking / Web / WS / MCP:** `mcp==1.30.0`, `httpx==0.29.0`, `httpx-sse==0.4.3`, `httpcore==1.0.9`, `anyio==4.16.0`, `websockets==15.0.1`, `python-socks==3.2.2`, `starlette==1.10.0`, `uvicorn==0.57.0`, `sse-starlette==3.8.0`, `h11==0.16.0`, `idna==3.20`, `certifi==2026.11.20`.
  - **Schema / Validation / Serialization / Auth:** `pydantic==2.14.4`, `pydantic-core==2.50.5`, `pydantic-settings==2.16.4`, `annotated-types==0.8.0`, `attrs==26.1.0`, `jsonschema==4.26.0`, `jsonschema-specifications==2025.9.1`, `referencing==0.37.0`, `rpds-py==2026.9.1`, `typing-extensions==4.16.0`, `typing-inspection==0.4.5`, `cryptography==51.0.1`, `cffi==2.1.1`, `pycparser==3.12`, `pyjwt==2.15.1`, `msgpack==1.2.4`, `python-dotenv==1.2.4`, `python-multipart==0.0.34`, `click==8.5.1`.
  - **Imaging & Capture:** `pillow==13.0.0`, `mss==10.2.0`.
  - **Windows-Only (`sys_platform == 'win32'`):** `pywin32==312` (required by `mcp`, pruned on MSI to `pywintypes`, `win32api`, `win32con`, `win32job`, `_win32sysloader`).
  - **macOS-Only (`sys_platform == 'darwin'`, 9 pins):** `pyobjc-core==13.1`, `pyobjc-framework-{Cocoa,Quartz,ScreenCaptureKit,ApplicationServices,AVFoundation,CoreMedia,CoreAudio,CoreText}==13.1`.
- **Optional Extras:**
  - `voice`: `sounddevice==0.5.6`.
  - `local-stt` (`3.12 <= python < 3.14`, ~121 MB): `onnx-asr==0.13.0`, `onnxruntime==1.23.2`, `numpy==2.5.5`, `flatbuffers==26.12.11`, `protobuf==7.37.0`, `sympy==1.14.0`, `mpmath==1.3.0`, `coloredlogs==15.0.1`, `humanfriendly==10.1`, `packaging==26.4`.
  - `dev`: `pytest==9.2.0`, `coverage==7.18.0`, `iniconfig==2.3.1`, `packaging==26.4`, `pluggy==1.7.0`, `pygments==2.21.0`.
- **LLM Design Rule (`CONTRIBUTING.md`):** **Zero vendor LLM SDKs**; every model adapter (`OpenAI`, `Anthropic`, `Gemini`, `OpenRouter`, `DeepSeek`, `Vercel`, `NVIDIA`, `Ollama`/`LM Studio`/`vLLM`) is a thin `httpx` / `websockets` client.

### 2.3 Rust Workspace (`clients/Cargo.toml`, `clients/Cargo.lock`)
- **Language & Build:** Rust `edition = "2024"`, `rust-version = "1.85"`, CI pinned `1.98.1`, `[profile.release]` uses `lto = true`, `codegen-units = 1`, `strip = true`.
- **Shared Crates:** `serde = "=1.0.230"`, `serde_json = "=1.0.157"`, `tungstenite = "=0.30.0"` (loopback WS without TLS), `regex = "=1.13.2"`, `fancy-regex = "=0.20.2"`, `getrandom = "=0.4.4"`.
- **Windows Crate (`clients/windows`):** `windows = "=0.62.2"` (Microsoft official Win32/WinRT projection, 28 features covering `Graphics_Capture`, `Direct3D11`, `Dxgi`, `Gdi`, `Imaging` [WIC], `Win32_UI_Accessibility`, `Win32_UI_HiDpi`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_WindowsAndMessaging`, `Dwm`, `Threading`, `RemoteDesktop`), linked statically (`+crt-static`, zero Visual C++ redistributable runtime).
- **Linux Crate (`clients/linux`):** `x11rb = "=0.13.2"`, `zbus = "=5.13.2"`, `jpeg-encoder = "=0.6.1"`, optional `pipewire = "=0.9.2"`.

---

## 3. Core Features & End-to-End Architecture

### 3.1 Client-Brain Loop & Wire Protocol (`protocol/freefall-protocol.v1.json`)
1. **Launch & Ownership Handshake:** The client spawns the Python brain (`freefall serve`) on `ws://127.0.0.1:8765/v1/session` (scanning up to +10 ports if occupied) passing a 32-byte `FREEFALL_OWNER_TOKEN` in env and a parent-exit pipe. `session.create` exchanges an `owner_nonce` and `HMAC-SHA256(token, "freefall owner app\n" + nonce)` and refuses all brain commands until `session.created` returns `HMAC-SHA256(token, "freefall owner brain\n" + nonce)`.
2. **Binary Media Streaming:** 13-byte big-endian header (`>BdI`: `kind: uint8`, `ts: float64`, `seq: uint32`):
   - `1` (`screen_frame`, client->brain): change-gated JPEG (up to `1280px` on Mac, `1920px` on Windows/Linux), paired with `media.frame.meta` (`display`, `scale`, `changed_rect`, `captured` timestamp).
   - `2` (`audio_in`, client->brain): 24 kHz mono PCM16LE audio chunks (40 ms).
   - `3` (`voice_out`, brain->client): 24 kHz mono PCM16LE spoken reply audio.
3. **Continuous Screen & Accessibility Grounding:**
   - **FrameGate (`256×160` luma grid):** Suppresses unchanged frames (`threshold=6`), tracks cell-level `32×20` `ChangeMask` drift so animated ads/banners don't falsely mark distant UI targets stale, and emits `0.5 Hz–1 Hz` heartbeats.
   - **Private Mode & FrameGuard:** Binds session to one target app instance (`pid` + `process_start_time`), hides other windows behind black masks, and fails closed if a foreign frame appears or PID is reused.
   - **Secure Field Protection:** Mac (`SecureFieldMask`) proactively blacks out focused/scanned/Chromium `AXWebArea` password boxes in pixels before JPEG encoding and sends `frames_held` if AX is blocked. All clients strip password values from `ax.elements` / `ax.result`.
4. **Input Paths (Instant, Planner, Live, Dexter):**
   - **Instant Commands (`instant.py`):** Zero-LLM, ~1–23 ms local execution for `"scroll down/up"`, `"left, down, right"` arrow sequences, `"next/previous tab"`, `"zoom in/out"`, `"press <combo>"`, `"click/double click/right click"`, `"type ..."`, `"open <app|folder|URL>"`, and `"again"` / `"a little more"`.
   - **Streaming Planner Loop (`brain/loop.py`):** Streams `provider.stream()` through `StreamGuard` -> `LineParser`, executing each line (`click`, `double`, `drag`, `scroll`, `type`, `press`, `hold`, `release`, `press #N`, `type #N`, `focus #N`, `open`, `copy`, `draw` shapes) the moment `\n` arrives while checking overlapped `early_done`, mid-turn `needs_replan`, and `motion_frames` (1–2 earlier frames when screen moved).
   - **4-Tier Safety Gate (`safety/gate.py`):**
     - *Tier 1 (Deny):* Regex/lexer blocklist over 7 normalizations (`$IFS`, ANSI-C `$'...'`, Windows `^` escapes, PowerShell `-enc`/Defender tampering, self-launching `freefall --live`).
     - *Tier 2 (Always Confirm):* Delete/quit/close/send chords, multiline typing, typed lines buffered up to Return (`TypedLine`), >4000 chars.
     - *Fast Path:* Skips remote decider for single `press #N`/`type #N` on known non-sensitive plain text/search fields.
     - *Tier 3/4 (Risk Decider + Floor):* Calls typed decider (`OpenAI Decisions`, `Gemini Decisions`, `Jev`, `Nemotron`, `Structured`, or offline `LocalDecider`) with fail-closed fallback (`confirm` on malformed/timeout).
   - **Four Execution Modes:**
     - `Dry-run`: Plans everything, moves companion, posts zero OS events.
     - `Background` *(Mac app default)*: Acts inside target app via Accessibility (`AXPress`/`AXValue`/`SetFocus`) or background PID/window events (`CGEvent.postToPid` / `PostMessageW`) while user pointer stays untouched.
     - `Drive`: Explicit opt-in; injects real HID events (`CGEvent` / `SendInput`), pauses immediately on user mouse/key takeover (configurable `PointerTolerance`).
     - `Guide`: Explains, speaks, points, and draws 15 overlay shapes (`box`, `circle`, `ellipse`, `line`, `arrow`, `stroke`, `step`, `label`, `card`, `text`, `pen`, `marker`, `erase`, `clear`, `answer`) that follow moving windows and vanish on single `Esc`; strictly refuses all acting verbs.
   - **Live / Skydive Mode (`live/agent.py`):** Always-on multimodal WebSocket (`gemini-live-1` default, `gemini-live-duplex-1` experimental, `openai-realtime`) with tool calls (`act`, `find`, `check`, `say`, `draw`, `task`), speaker echo gate, backchannel filtering (`"mm-hm"`), spoken `"stop"`, live task steering (`"no, the other one"`), and repeat suppression (`1.5s`).
   - **Voice In & Out:** Push-to-talk (`⌃Space`) with `EarlyTranscriber` (speculative STT at 250 ms quiet pause), `EnergyVAD` (with steady-fan noise escape), cloud STT (`OpenAI`, `DeepSeek`, `Gemini`), loopback `whisper-local`, bundled ONNX models (`parakeet:v3`, `canary:180m-flash`, `whisper:small/turbo`), and Mac `SFSpeechRecognizer` fallback; TTS via `AVSpeechSynthesizer` or OpenAI `gpt-4o-mini-tts`.
   - **Desktop GUI (`FreefallApp`) & Six-Clock Telemetry:** Menu-bar status item, popover/floating command box, 5-step 3-tab onboarding (incl. capture-free `"First look"`, single-page permissions + `tccutil` reset, Login Keychain, Skydive switch), 60 Hz transparent companion + anti-spoof `ConfirmPill`, 7-pane Settings, 6-clock `HistoryView` waterfall (`obs`, `net`, `inf`, `line`, `disp`, `app`, `fb`), per-app notes, local memory, and MCP server (`freefall mcp`).

---

## 4. Complete macOS-Specific Surface Audit (Non-Portable APIs, System Calls & Paths)

Every item below will **NOT** compile or run natively on Windows or Android and requires platform-specific replacement:

| Domain | macOS-Only APIs, Frameworks, Binaries & Paths in `reference_mac/` | Source Files |
|---|---|---|
| **UI, Tray & Overlays** | `AppKit`, `SwiftUI` (`@ViewState` macro workaround), `NSApplication` (`.accessory`, `LSUIElement`), `NSStatusBar.system.statusItem`, `NSPopover`, `NSPanel` (`.nonactivatingPanel`, `.screenSaver` level, `collectionBehavior`, `sharingType`), `NSScreen.auxiliaryTopLeftArea`/`RightArea` (notch), `NSVisualEffectView`, `NSMenu`, `NSAlert`, `NSWorkspace.shared`, `NSPasteboard.general`, `NSAccessibility.post(..., .announcementRequested)`, `DistributedNotificationCenter` | `FreefallApp/*.swift`, `FreefallClient/UI/*.swift`, `FreefallCore/CommandBox.swift` |
| **Screen Capture** | `ScreenCaptureKit` (`SCShareableContent`, `SCStream`, `SCContentFilter`, `SCScreenshotManager`), `CoreVideo` (`CVPixelBuffer`), `CoreMedia` (`CMSampleBuffer`), `CoreImage` (`CIContext`, `CIImage`), `ImageIO` (`CGImageDestination`), `CGWindowListCopyWindowInfo`, `CGDisplayCopyDisplayMode`, `PyObjC` `ScreenCaptureKit`/`Quartz` | `FreefallClient/{Capture,Displays,OwnWindows}.swift`, `src/freefall/capture/{backends,displays}.py` |
| **Accessibility** | `ApplicationServices` (`AXUIElementCreateApplication`, `AXUIElementCreateSystemWide`, `AXUIElementSetMessagingTimeout`, `AXUIElementCopyElementAtPosition`, `AXManualAccessibility`, `AXTextMarkerRange*`, `AXUIElementsForSearchPredicate`, `AXPress`, `AXSecureTextField`), `PyObjC` `ApplicationServices` | `FreefallClient/{AX,Elements,LiveSupport,SecureFieldMask,WebClick}.swift`, `FreefallCore/ElementContext.swift`, `src/freefall/act/ax.py` |
| **Input Injection & Monitoring** | `CGEventSource`, `CGEvent.post(tap: .cghidEventTap)`, `CGEvent.postToPid(_:)`, undocumented `CGEventField(91/92)`, `kCGEventSourceUserData`, `CGEvent.tapCreate(.cgSessionEventTap, .listenOnly)`, `CFMachPort`, `CFRunLoop`, macOS ANSI `CGKeyCode` (`Keys.swift`), `Carbon` HIToolbox (`RegisterEventHotKey`, `TISCopyCurrentKeyboardLayoutInputSource`, `UCKeyTranslate`, `IsSecureEventInputEnabled`), `com.apple.symbolichotkeys` / `HIToolbox` defaults | `FreefallClient/{EventPoster,Executor,InputTap,InjectedInput,KeyboardLayout,SecureFieldMask}.swift`, `FreefallApp/main.swift`, `FreefallCore/{Keys,Shortcuts,EventPlan}.swift`, `src/freefall/act/{quartz,interrupt,keys}.py` |
| **Permissions & TCC** | `AXIsProcessTrusted`, `AXIsProcessTrustedWithOptions`, `CGPreflightScreenCaptureAccess`, `CGRequestScreenCaptureAccess`, `CGPreflightListenEventAccess`, `CGPreflightPostEventAccess`, `AVCaptureDevice.authorizationStatus`, `SFSpeechRecognizer.authorizationStatus`, `/usr/bin/tccutil reset`, `x-apple.systempreferences:com.apple.preference.security?Privacy_*`, macOS 27.3 `"System & App Protection Override"` | `FreefallApp/{AppState,OnboardingView}.swift`, `FreefallCore/{PermissionReset,ControlPermission,InputReadiness}.swift`, `src/freefall/cli.py` |
| **Audio, Speech & TTS** | `AVFoundation` (`AVAudioEngine`, `AVAudioConverter`, `AVSpeechSynthesizer`), `CoreAudio` (`AudioObjectGetPropertyData`, `kAudioHardwarePropertyDevices`), `AudioToolbox` (`kAudioOutputUnitProperty_CurrentDevice`), `Speech` (`SFSpeechRecognizer` `requiresOnDeviceRecognition`), `NSLocale.preferredLanguages()` | `FreefallClient/{Audio,Speech,OnDeviceSpeech,Companion,LiveSupport}.swift`, `src/freefall/audio/local_speech.py` |
| **Security, Signing & Startup** | `Security` (`SecItem*` Keychain, `SecStaticCode*`, `SecRequirementCreateWithString`), `CryptoKit` (`HMAC<SHA256>`), `ServiceManagement` (`SMAppService.mainApp`), `codesign`, `openssl` local signing keychain, `hdiutil`, `plutil`, `Freefall.entitlements`, `Brain.entitlements`, `Freefall-Info.plist` | `FreefallClient/{KeychainWrite,Companion}.swift`, `FreefallCore/{BrainLaunch,UpdateInstall}.swift`, `app/Resources/*`, `scripts/{build_dmg,check_dmg,install}.sh`, `app/scripts/*` |
| **Darwin Syscalls & CLI Tools** | `sysctl([CTL_KERN, KERN_PROC, KERN_PROC_PID])` (`kinfo_proc.kp_proc.p_starttime`), `sysctlbyname("hw.model")`, `proc_pidpath`, `mach_timebase_info`, `mach_absolute_time`, `posix_spawn_file_actions_addchdir_np`, `POSIX_SPAWN_CLOEXEC_DEFAULT`, `killpg`, `os.getuid()`, `fcntl.flock`, `termios.tcflush`, `atexit`/`SIGINT`, `/usr/bin/lsappinfo`, `/usr/bin/open`, `/usr/bin/defaults`, `/usr/bin/security`, `say`, `afconvert`, `osascript`, `screencapture`, `lsof` | `FreefallClient/{ProcessIdentity+Darwin,BrainProcess,SecureFieldMask}.swift`, `FreefallCore/{AgentAccounts,ChatGPTPlan,Safety}.swift`, `src/freefall/{act/focus,providers/chatgpt,safety/acting,safety/terminal,server/__init__,bench_live}.py` |
| **macOS Paths & Bundle IDs** | `~/Library/Application Support/Freefall/*`, `~/Library/Logs/Freefall/brain.log`, `~/Library/Keychains/freefall-signing.keychain-db`, `~/Library/Application Support/com.pais.handy/models`, `~/.config/freefall/config.toml`, `~/.freefall/control-<port>.sock` (`AF_UNIX`), `/Applications`, `/opt/homebrew/bin`, `Contents/Resources/brain/python/bin/python3`, `/AppTranslocation/`, `ai.freefall.app`, `com.apple.*`, `--platform macos-arm64` | `FreefallCore/*`, `FreefallClient/*`, `src/freefall/{app_status,audio/local_speech,brain/loop,config,datadir,server/__init__}.py` |

*(Note: `NSKeyedArchiver`/`NSKeyedUnarchiver` is **not** used anywhere in `reference_mac`; all client persistence uses `Codable` JSON, `UserDefaults`, Keychain, or `PropertyListSerialization`.)*

---

## 5. Existing Windows Baseline vs Parity Gaps (`reference_mac/`)

Because `reference_mac/` already includes a **Rust headless Windows client (`clients/windows/`)** and Python Win32 helpers (`src/freefall/`), Phase 2 can leverage substantial tested Win32 foundations while closing critical feature, UI, and safety gaps:

### What Already Exists & Works in `reference_mac`
- **Rust Windows Backend (`clients/windows/`):**
  - `WinCapture`: `Windows.Graphics.Capture` (`CreateForMonitor` + Private-mode `CreateForWindow` with pre/post `GetProcessTimes` ownership checks) -> D3D11 staging readback -> WIC JPEG encoder (`0.7`), per-monitor DPI awareness (`PMv2`).
  - `WinAx`: `CUIAutomation` single-cache-request tree builder (`IsPassword` never cached, subtree excluded, live value read only for non-password edits <= 200 chars), UIA actions (`Invoke`, `Toggle`, `SelectionItem`, `ExpandCollapse`, `LegacyIAccessible`, `SetFocus`, `Value.SetValue`), Explorer shell chrome exclusion & UWP `ApplicationFrameHost` attribution.
  - `WinInput`: `PostMessageW` Background targeting (`WindowFromPoint` + `GetGUIThreadInfo`), `SendInput` Drive execution (`EVENT_TAG = 0x05C7_D1FE`, 15 ms per-char typing pacing, 1,000-char limit, `VkKeyScanExW` layout lookup, `GetAsyncKeyState` modifier guard), and `WH_KEYBOARD_LL` + `WH_MOUSE_LL` Esc-twice / takeover monitor.
  - **Packaging:** `build-msi.ps1` + `Freefall.wxs` (WiX 5.0.2) bundling statically linked `freefall-windows.exe` + Authenticode-verified PSF-signed embeddable Python `3.13.17` + hash-locked brain (`brain-lock-windows.txt`).

### Gaps & Bugs Found in `reference_mac` (Must Fix in Phase 2)
1. **No Windows GUI at All:** Zero tray icon (`Shell_NotifyIcon`), popover/command box, 5-step onboarding, Settings, 6-clock History waterfall, floating companion overlay, `ConfirmPill`, or 15-shape `DrawOverlay` (`protocol` explicitly marks Windows `TODO`).
2. **Drive Mode Hard-Blocked in Rust Runner:** `clients/core/src/runner.rs` rejects `--mode drive` because there is no consent UI (`WinInput::drive` exists and passes `e2e_windows.rs`, but isn't user-accessible).
3. **Zero Audio/Voice/Speech on Windows Client:** No WASAPI microphone streaming (`MediaKind::AudioIn`), no push-to-talk hotkey (`RegisterHotKey`), no `local-stt` extra in `brain-lock-windows.txt`, no Windows SAPI / WinRT TTS (`voice.out`), and no Live mode UI (`SkydiveMode`).
4. **Missing Security Blackout (`SecureFieldMask` Parity Gap):** `WinAx` hides password fields from `ax.elements`, **but `WinCapture` does NOT black out password field bounding rects on JPEG frames** or hold frames (`frames_held`) when UIA is unavailable/elevated.
5. **Missing Credential Storage & Multi-Monitor UI:** No Windows Credential Manager (`CredWriteW`) / DPAPI secret storage; CLI lacks `--display` picker and cross-monitor window migration (`movedDisplay`).
6. **Python Brain Windows Bugs & Parity Gaps:**
   - `live/agent.py` (`LIVE_PROMPT`) and `providers/gemini_computer_use.py` read the brain host's `sys.platform` instead of `session.platform`.
   - `live/resolve.py` (`TEXT_ROLES`/`BUTTON_ROLES`) and `safety/gate.py` (`FAST_INPUT_ROLES`) only match macOS `AX*` role strings (`AXTextField`, `AXSearchField`), omitting Windows/Linux normalized roles (`field`, `combobox`, `document`).
   - `providers/chatgpt.py` (`ownership_issue()`) hard-fails on Windows because it requires `os.getuid()`.
   - `conftest.py` still has **30 skipped Windows tests** (`chatgpt_provider`, `elements` `/tmp`, `data_dir` POSIX `0o700`, `config_errors` `HOME`, `safety_tasks_capture` logs).
   - `src/freefall/act/windows.py` lacks layout-aware `VkKeyScanExW` lookup and `act/focus.py` returns `None` on Windows.

---

## 6. Cross-Platform Porting Plan

### 6.1 Windows Port (`windows/`) — Ultra-Lightweight Native Stack

**Design Goal:** Lowest possible RAM footprint (~15–40 MB UI client RAM), tiny native binary (~3–8 MB `.exe`), zero Electron / WebView2 / JVM / Qt overhead, static CRT (`+crt-static`), full parity with `FreefallApp` + `FreefallClient`.

#### Recommended Windows Tech Stack
- **Language & Core:** **Rust (`edition 2024`)** extending `reference_mac/clients/{protocol,core,windows}` via `windows = "=0.62.2"` (`+crt-static`, LTO, strip).
- **UI, Tray & Overlays (Zero-WebView):**
  - **Overlay & DrawLayer (`OverlayPanel` / `DrawOverlay`):** Pure Win32 `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` + `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` (toggled per `letModelSeeFreefall`), rendered via **Direct2D + DirectComposition** at 60 Hz, dynamically toggling `WS_EX_TRANSPARENT` around `ConfirmPill` and `Draw` card hit rects.
  - **App Windows (Tray Popover, Command Box, Onboarding, Settings, History):** Native Win32 `Shell_NotifyIconW` tray icon + **D3D11-backed `egui` (or pure Win32 + Direct2D)** compiled statically into the single `freefall-windows.exe` — zero Electron/WebView2 runtime, ~5–8 MB `.exe`, ~25–35 MB active RAM, <15 MB idle in tray.
- **Audio & Speech:** **WASAPI** (`IMMDeviceEnumerator`, `IAudioClient`, `IAudioCaptureClient`, `IAudioRenderClient`) via `windows` crate (24 kHz mono PCM16LE); **WinRT `Windows.Media.SpeechSynthesis.SpeechSynthesizer`** (plus OpenAI streaming PCM TTS); **WinRT `Windows.Media.SpeechRecognition.SpeechRecognizer`** / optional `local-stt` (`onnxruntime` in bundled Python brain).
- **Secrets & Packaging:** **Windows Credential Manager (`CredWriteW` / `CredReadW` / `CredDeleteW`, `CRED_TYPE_GENERIC`)** for API keys; **WiX 5.0.2 MSI** bundling PSF-signed Python `3.13` embeddable brain.

#### Feature-by-Feature Mapping: macOS -> Windows

| Feature / Subsystem | macOS (`reference_mac/app`) | Windows Equivalent (`windows/`) | Notes / Parity Action |
|---|---|---|---|
| **Menu Bar / Tray** | `NSStatusBar.system.statusItem` + `NSMenu` | `Shell_NotifyIconW` + `CreatePopupMenu`/`TrackPopupMenu` | Restores minimized command box on left click; shows mode & recipient menu on right click |
| **Popover & Command Box** | `NSPopover` + fallback floating `NSPanel` | Borderless Win32 `WM_NCHITTEST` resizable popup anchored to taskbar/top-right + `SetForegroundWindow` focus handoff (`AttachThreadInput`/tracking last `HWND`) | Focus handoff returns keyboard focus to `lastOtherHwnd` upon submit |
| **Companion & ConfirmPill** | `OverlayPanel` (`NSPanel`, `.screenSaver`) + SwiftUI `Canvas` | Win32 `WS_EX_LAYERED \| WS_EX_NOACTIVATE \| WS_EX_TOOLWINDOW \| WS_EX_TOPMOST` + `Direct2D`/`DirectComposition` | `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` hides/shows overlay in WGC; anti-spoof checks `GetMessageExtraInfo() != EVENT_TAG` + 0.5s settle |
| **DrawOverlay (15 shapes + AnswerCard)** | `DrawOverlayController` + `CGWindowListCopyWindowInfo` tracking | Win32 `Direct2D`/`DirectWrite` per-monitor layered window + `SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE)` tracking target `HWND`s | Advertise `"draw"` and `"draw.visible"` capabilities; single `Esc` clears |
| **Screen Capture** | `ScreenCaptureKit` (`SCStream` + `SCScreenshotManager`) | `Windows.Graphics.Capture` (`CreateForMonitor` / `CreateForWindow`) + D3D11 staging + WIC JPEG *(already in `clients/windows`)* | Add `--display` selector, `movedDisplay` cross-monitor tracking, and `IsBorderRequired(false)` on Win11+ |
| **Secure Field Pixel Masking** | `SecureFieldMask` (`AXUIElement` + `IsSecureEventInputEnabled` + `CIImage` black box) | `IUIAutomation` cached `UIA_IsPasswordPropertyId` rects + `OpenInputDesktop` UAC/Secure Desktop check + pixel black fill before WIC JPEG | Hold frames (`frames_held`) whenever UIA fails or secure desktop is active |
| **Accessibility & Elements** | `AXUIElement` (`AXSearch`, `AXNode`, `WebClick`) | `IUIAutomation` (`WinAx` in `clients/windows`) + Chromium UIA async tree polling (`WebClick` port) | Update Python `live/resolve.py` & `safety/gate.py` to accept normalized UIA roles (`field`, `combobox`, `document`) |
| **Background Input** | `AXPress`/`AXValue` + `CGEvent.postToPid` | UIA Patterns (`Invoke`, `Toggle`, `Value`, `SelectionItem`, `ExpandCollapse`, `SetFocus`) + `PostMessageW` *(already in `clients/windows`)* | Disclose when target app requires `Drive` mode (modifier chords, Canvas/WinUI3) |
| **Drive Input** | `CGEvent.post(.cghidEventTap)` + `UCKeyTranslate` | `SendInput` (`EVENT_TAG`, 15 ms char pacing, `VkKeyScanExW` layout lookup) *(already in `clients/windows`)* | Unlock `--mode drive` once GUI consent dialog is wired |
| **Global Stop & Hotkeys** | `CGEvent.tapCreate` (`Esc Esc`) + Carbon `RegisterEventHotKey` | `WH_KEYBOARD_LL` + `WH_MOUSE_LL` (`clients/windows/src/hooks.rs`) + PTT key-down/key-up detection | `WH_KEYBOARD_LL` provides exact press/release timing for hold-to-talk unlike `RegisterHotKey` |
| **Mic Audio & Playback** | `AVAudioEngine` + `CoreAudio` + `AVAudioConverter` | WASAPI (`IMMDeviceEnumerator`, `IAudioClient` capture + render, software resampler to 24 kHz PCM16LE) | Match `MicrophoneAudioWatch` stall detection (`2.0s` warn, `12.0s` stop) |
| **STT & TTS** | `SFSpeechRecognizer` + `local_speech` + `AVSpeechSynthesizer` + OpenAI TTS | Windows `SpeechRecognizer` / Python `local-stt` (`parakeet:v3` via `onnxruntime`) + WinRT `SpeechSynthesizer` / OpenAI TTS | Add `local-stt` support to `brain-lock-windows.txt` / MSI optional download |
| **Secrets & Config Paths** | Login Keychain + `~/Library/Application Support/Freefall` + `~/.freefall` | Windows Credential Manager (`CredWriteW`) + `%LOCALAPPDATA%\Freefall\` + `%APPDATA%\Freefall\` (NTFS user ACLs) | Migrate `~/.freefall` & `~/.config/freefall` cleanly |
| **Startup at Login & Updates** | `SMAppService.mainApp` + signed `.dmg` updater | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (or Task Scheduler) + signed MSI updater | Keeps `UpdateCheck.enabled = false` in fork unless configured |
| **Open Target & Clipboard** | `NSWorkspace.open` + `NSPasteboard` | `ShellExecuteExW` (validated `http`/`https`/`mailto`/folder/Start Menu Apps) + `SetClipboardData(CF_DIB/CF_PNG)` | Implement `open` & `copy` in `clients/core` + `clients/windows` |

---

### 6.2 Android Port (`android/`) — Kotlin + Jetpack Compose + Rust JNI Core

#### Recommended Android Tech Stack
- **UI & App Framework:** **Kotlin 2.x + Jetpack Compose (Material 3)** + Coroutines/Flow + AndroidX Lifecycle/Navigation.
- **Networking & Serialization:** **OkHttp 4/5** (WebSockets + REST SSE streaming to providers without heavy vendor SDKs) + **`kotlinx.serialization`** (JSON + big-endian 13-byte `>BdI` binary `MediaFrame` codec).
- **Shared Safety & Grammar Core (via JNI):** Compile `reference_mac/clients/brain/{pycompat,gate,lines}` + `clients/protocol` to Android ABIs (`arm64-v8a`, `armeabi-v7a`, `x86_64`) via **`cargo-ndk`** (`uniffi` or thin `jni` C-ABI) for **100% safety gate & command grammar parity** with ~1.5 MB `.so` footprint.
- **Where the Brain Runs on Android (Hybrid Architecture):**
  1. **Primary (Standalone On-Device Kotlin Brain):** Port the lightweight `Brain` planner loop, `SafetyGate` (backed by Rust `freefall-gate` JNI), `Instant` matcher, `LocalDecider`, and thin `OkHttp` provider adapters directly into a Kotlin `:brain` library module. Zero Python runtime needed, small APK, works over cellular/Wi-Fi.
  2. **Optional Companion Mode (Remote Desktop Brain):** Allow connecting to a user's PC running `freefall serve` over `wss://` (with TLS + owner proof) for desktop-hosted local models (`Whisper`, `Nemotron`, `Codex CLI`).
- **Media, Speech & Security:**
  - `MediaProjectionManager` + `VirtualDisplay` + `ImageReader` (`RGBA_8888`, stride-normalized -> JPEG)
  - `AccessibilityService` (`AccessibilityNodeInfo` + `dispatchGesture`)
  - `WindowManager` (`TYPE_ACCESSIBILITY_OVERLAY`) running Jetpack Compose inside the `AccessibilityService` lifecycle for companion, `ConfirmPill`, emergency stop pill, and `DrawOverlay`
  - `AudioRecord` (16/24 kHz mono PCM16) + `AudioTrack` (24 kHz mono PCM16) + Android `SpeechRecognizer` (`OnDeviceSpeechRecognizer` on API 33+) + `TextToSpeech` + optional `onnxruntime-android` (`parakeet:v3` / `Silero VAD`)
  - `EncryptedSharedPreferences` / Android `KeyStore` (AES-256-GCM hardware-backed)

#### Required Android Permissions, Manifest & System Services

| Component | Manifest Permission / Declaration | Purpose & OS Rules |
|---|---|---|
| **Screen Capture** | `FOREGROUND_SERVICE` + `FOREGROUND_SERVICE_MEDIA_PROJECTION` | Mandatory on Android 10+/14+ before `MediaProjectionManager.getMediaProjection()`; persistent notification required; Android 14+ enforces single-use projection tokens per consent dialog |
| **Accessibility Control** | `BIND_ACCESSIBILITY_SERVICE` + `@xml/freefall_accessibility_config` (`canPerformGestures="true"`, `canRetrieveWindowContent="true"`, `flagRetrieveInteractiveWindows="true"`, `flagReportViewIds="true"`, `flagRequestFilterKeyEvents="true"`) | Reads UI node tree (`AccessibilityNodeInfo`), executes `ACTION_CLICK` / `ACTION_SET_TEXT` / `ACTION_SCROLL_FORWARD`, injects touch/swipe paths via `dispatchGesture`, detects password nodes (`isPassword`) |
| **Always-On-Top Overlays** | `TYPE_ACCESSIBILITY_OVERLAY` (inside `AccessibilityService`) + optional `SYSTEM_ALERT_WINDOW` | Renders floating Command Bubble, Companion Drop, `ConfirmPill`, Emergency Stop button, and `DrawOverlay` shapes/cards across all apps (`FLAG_NOT_FOCUSABLE \| FLAG_NOT_TOUCHABLE` when idle) |
| **Microphone & Voice** | `RECORD_AUDIO` + `FOREGROUND_SERVICE_MICROPHONE` | Push-to-talk and Live mode 24 kHz PCM capture + `AcousticEchoCanceler` |
| **Notifications & Network** | `INTERNET`, `ACCESS_NETWORK_STATE`, `POST_NOTIFICATIONS` (Android 13+) | Outbound provider API calls, WebSocket Live sessions, and mandatory Foreground Service controls (Pause/Stop actions) |
| **App Launching (`open`)** | `<queries>` intent (`ACTION_MAIN` / `CATEGORY_LAUNCHER`) or `QUERY_ALL_PACKAGES` | Resolves `"open Chrome"` / `"open Settings"` via `PackageManager` + `startActivity()` |

#### Feature-by-Feature Mapping: macOS -> Android

| Feature / Subsystem | macOS (`reference_mac/app`) | Android Equivalent (`android/`) |
|---|---|---|
| **Menu Bar / Tray** | `NSStatusBar` + `NSMenu` | Persistent Foreground Service Notification (with Pause/Stop/Open Box actions) + **Quick Settings `TileService`** + floating draggable Bubble (`TYPE_ACCESSIBILITY_OVERLAY`) |
| **Command Box & Onboarding** | `NSPopover` / `NSPanel` / `OnboardingView` | Jetpack Compose `Activity` (Onboarding, Settings, History) + Floating Compose overlay sheet (`FLAG_NOT_FOCUSABLE` toggled when user taps to type) |
| **Companion & DrawOverlay** | `OverlayPanel` + `DrawOverlay` (15 shapes) | `ComposeView` / Android `Canvas` attached via `WindowManager` (`TYPE_ACCESSIBILITY_OVERLAY`), using `FLAG_NOT_TOUCHABLE` except over `ConfirmPill`, emergency Stop button, and dismissible `AnswerCard` |
| **Screen Capture** | `ScreenCaptureKit` (`SCStream`) | `MediaProjection` + `VirtualDisplay` + `ImageReader` (`RGBA_8888`), stride-aware `FrameGate` (`256×160` luma diff) |
| **Secure Field Masking** | `SecureFieldMask` + `IsSecureEventInputEnabled` | Android OS blacks `FLAG_SECURE` windows; additionally query `AccessibilityNodeInfo.isPassword()` bounds in active windows to paint black rects onto `Bitmap` before JPEG encode; hold frames if `AccessibilityService` disabled |
| **Accessibility Elements** | `AXNode` (`AXSearch`) | `AccessibilityService.windows` -> recursive `AccessibilityNodeInfo` walk (prioritizing popups/menus, stripping `isPassword` text & nodes, mapping `boundsInScreen` to frame coords) |
| **Background Mode** | `AXPress` / `AXValue` / `CGEvent.postToPid` | `AccessibilityNodeInfo.performAction()` (`ACTION_CLICK`, `ACTION_LONG_CLICK`, `ACTION_FOCUS`, `ACTION_SET_TEXT`, `ACTION_SCROLL_FORWARD/BACKWARD`, `GLOBAL_ACTION_*`) on foreground/split-screen window |
| **Drive Mode** | `CGEvent.post(.cghidEventTap)` | `AccessibilityService.dispatchGesture(GestureDescription)` for tap, double-tap, long-press, swipe/scroll, drag; IME / `ACTION_SET_TEXT` for typing |
| **Guide Mode** | Points, speaks & draws on screen | Identical! Draws 15 shapes + numbered badges + `AnswerCard` on `TYPE_ACCESSIBILITY_OVERLAY`, refuses all gestures/actions |
| **Push-to-Talk & Global Stop** | `⌃Space` Carbon hotkey + `CGEventTap` (`Esc Esc`) | Floating Hold-to-Talk overlay pill + Quick Settings tile + Accessibility `onKeyEvent` (`Esc` twice / Volume shortcut) + `TYPE_TOUCH_INTERACTION_START` pause + dedicated one-tap Stop button |
| **On-Device Speech & TTS** | `SFSpeechRecognizer` / `Parakeet v3` + `AVSpeechSynthesizer` | `SpeechRecognizer.createOnDeviceSpeechRecognizer()` (API 33+) / `onnxruntime-android` (`parakeet:v3` optional pack) + `android.speech.tts.TextToSpeech` |
| **Secrets Storage** | macOS Login Keychain (`SecItem*`) | Android `KeyStore` + `EncryptedSharedPreferences` |

---

## 7. Strict OS Limitations, Risks & Workarounds

### 7.1 Android Strict Limitations
1. **No Hidden-App Background Input (`CGEvent.postToPid` Gap):** Android provides no API to click or type into occluded background apps. *Workaround:* Map `Background` mode to Direct Accessibility Node actions (`AccessibilityNodeInfo.performAction`) on the visible/split-screen window without touch animations, and use `open <app>` to switch tasks cleanly.
2. **No Global Touch-Takeover Tap (`CGEventTap` Gap):** Android blocks global raw touch sniffing across apps. *Workaround:* Combine `AccessibilityEvent.TYPE_TOUCH_INTERACTION_START` (auto-pause active gestures), `flagRequestFilterKeyEvents` (hardware `Esc` twice / Volume shortcut), an always-visible one-tap Stop pill, and a Notification Stop button.
3. **`MediaProjection` Re-Consent & `FLAG_SECURE`:** Android 14+ requires fresh user consent per projection session and blacks out `FLAG_SECURE` apps at OS level. *Workaround:* Keep one active projection session alive across tasks (pausing capture when idle) and detect/report OS `FLAG_SECURE` black screens clearly.
4. **No Arbitrary Key Injection (`press ctrl+...`):** Android `AccessibilityService` cannot inject arbitrary hardware key chords into third-party apps. *Workaround:* Map desktop shortcuts to `GLOBAL_ACTION_*`, `ACTION_COPY`/`PASTE`/`SET_SELECTION`, `ACTION_IME_ENTER`, and an optional bundled Freefall IME service for raw keystrokes.
5. **No Local Python / `codex` CLI Subprocesses:** SELinux `noexec` blocks `.venv` Python binaries. *Workaround:* Native Kotlin brain + Rust `freefall-gate`/`freefall-lines` JNI + optional `wss://` pairing to a desktop `freefall serve` brain.
6. **Play Store Accessibility Policy:** Google Play restricts `BIND_ACCESSIBILITY_SERVICE`. *Workaround:* Distribute via direct APK / GitHub Releases first; scope Accessibility declarations carefully if Play release is later desired.

### 7.2 Windows Strict Limitations
1. **UAC / UIPI Elevation Lockout:** Standard-privilege `SendInput`, `PostMessageW`, and `WH_KEYBOARD_LL` hooks cannot control elevated (Admin) apps or capture `Esc Esc` while an elevated window has focus. *Workaround:* Detect foreground elevated processes (`OpenProcessToken` / `TokenElevation`), warn users, pause/hold frames during Secure Desktop (`OpenInputDesktop` failure), and support optional Authenticode-signed `uiAccess="true"` manifest.
2. **Background Mode on Modern Windows Frameworks:** `PostMessageW` fails on many WinUI 3, Electron, Chromium `<canvas>`, and DX apps when unfocused. *Workaround:* Prioritize UIA patterns (`Invoke`, `Toggle`, `Value`, `TextPattern`) + Chromium UIA hit-test polling (`WebClick` port) + clean fallback notice to `Drive` mode.
3. **WGC Yellow Capture Border & Missing Password Pixel Blackout:** Windows 10/11 draws a yellow border on WGC items and `clients/windows` lacks JPEG password blackouts. *Workaround:* Use `SetIsBorderRequired(false)` where permitted on Win11 22H2+ and implement `SecureFieldMask` in `windows/src/` using cached `UIA_IsPasswordPropertyId` bounds + `frames_held`.
4. **Low-Level Hook Silent Timeout Drop (`LowLevelHooksTimeout`):** Windows drops stalled `WH_*_LL` hooks silently. *Workaround:* Keep hook callbacks wait-free (atomics + bounded `try_send` only) and add a hook pump health monitor.
5. **Missing `chatgpt:` Codex CLI Support & `local-stt` in Current MSI:** `providers/chatgpt.py` crashes on Windows (`os.getuid`) and `brain-lock-windows.txt` excludes `local-stt`. *Workaround:* Port `chatgpt.py` ownership checks to Win32 ACLs/executables and add optional `local-stt` (`onnxruntime`) or Windows Speech support.
