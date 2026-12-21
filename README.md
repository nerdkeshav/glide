<div align="center">

<img src="assets/glide-icon.svg" alt="Glide Logo" width="84" height="84" />

# Glide

**An unofficial, reverse-engineered Windows counterpart to OpenAI's Skydive — built in Rust by [Keshav Pandey](https://github.com/nerdkeshav) (15), powered by Gemini Live.**

<p>
  <a href="https://github.com/nerdkeshav/glide/releases"><img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows" /></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Built%20with-Rust-B7410E?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" /></a>
  <a href="#-quick-start"><img src="https://img.shields.io/badge/Portable%20EXE-4.96%20MB-2E8555?style=for-the-badge" alt="Size 4.96 MB" /></a>
  <a href="https://ai.google.dev/gemini-api/docs/live"><img src="https://img.shields.io/badge/Powered%20by-Gemini%20Live-4285F4?style=for-the-badge&logo=googlegemini&logoColor=white" alt="Gemini Live" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-PolyForm%20Strict%201.0-D95D39?style=for-the-badge" alt="PolyForm Strict 1.0" /></a>
</p>

<p>
  <a href="https://github.com/nerdkeshav/glide/stargazers"><img src="https://img.shields.io/github/stars/nerdkeshav/glide?style=social" alt="GitHub stars" /></a>
  &nbsp;
  <a href="https://github.com/nerdkeshav/glide/raw/main/Glide.exe"><img src="https://img.shields.io/badge/Download-Glide.exe-D95D39?style=flat-square&logo=windows&logoColor=white" alt="Download Glide.exe" /></a>
  &nbsp;
  <a href="https://github.com/nerdkeshav/glide/issues"><img src="https://img.shields.io/github/issues/nerdkeshav/glide?style=flat-square" alt="Issues" /></a>
</p>

<p>
  <a href="#-why-i-built-this">Overview</a> &middot;
  <a href="#-highlights">Highlights</a> &middot;
  <a href="#-themes--compact-pill">Themes</a> &middot;
  <a href="#-quick-start">Quick Start</a> &middot;
  <a href="#-controls--instant-human-takeover">Controls</a> &middot;
  <a href="#-built-in-computer-use-tools">Tools</a> &middot;
  <a href="#-glide-vs-openai-skydive">Comparison</a> &middot;
  <a href="#-architecture">Architecture</a> &middot;
  <a href="#-building-from-source">Build</a> &middot;
  <a href="#-privacy--safety">Safety</a> &middot;
  <a href="#-faq">FAQ</a> &middot;
  <a href="#-license">License</a>
</p>

<br />

<img src="assets/hero-banner.png" alt="Glide — Real-time Windows computer use powered by Gemini Live" width="100%" />

<sub><em>Glide is an independent, unofficial project created by <strong>Keshav Pandey</strong> (<a href="https://github.com/nerdkeshav">@nerdkeshav</a>). Not affiliated with, endorsed by, or sponsored by OpenAI or Google. Source-available under <a href="LICENSE">PolyForm Strict 1.0.0</a> (view &amp; noncommercial use only — no modifications or redistribution).</em></sub>

</div>

---

## 💡 Why I Built This

OpenAI's **Skydive** showed what desktop AI actually feels like when it isn't trapped in a chat box: streaming your screen, hearing your voice, drawing annotations right on your display, and acting in real time. It shipped on macOS first — with **Windows still "coming soon."**

I'm **Keshav Pandey** ([@nerdkeshav](https://github.com/nerdkeshav)) — I'm 15, I use Windows, and I didn't want to wait.

So I reverse-engineered the core real-time computer-use experience from scratch in **Rust + raw Win32** and wired it straight to **Google's Gemini Live (`BidiGenerateContent`)** WebSocket API. No Electron bloat, no Python environment, no OpenSSL DLLs, no installer — just a single **4.96 MB portable `Glide.exe`** you can double-click and run.

> **TL;DR:** Live desktop video + bidirectional 16 kHz / 24 kHz voice + 11 native Win32 tools + click-through screen annotations + instant physical mouse/keyboard takeover — all in one tiny Rust binary.

---

## ✨ Highlights

- **Real-Time Multimodal Streaming** — Continuously streams downscaled JPEG desktop frames (default `1.0 FPS`, `1280p`) alongside live `16 kHz` PCM16 microphone audio over a single TLS WebSocket (`BidiGenerateContent`), with native `24 kHz` spoken voice responses and barge-in interruption.
- **Zero-Latency Human Takeover** — Global low-level Win32 hooks (`WH_KEYBOARD_LL` & `WH_MOUSE_LL`) detect physical mouse movement (`≥ 14 px` default deadzone) or keystrokes while in Hands-Free mode and instantly return full control to you — zero delay, zero fighting the cursor.
- **Click-Through On-Screen Annotations** — Draws highlight boxes, pulsing focus rings, target pointers, click ripples, and a subtle live status border on a transparent, topmost layered window (`WDA_EXCLUDEFROMCAPTURE` so Gemini sees your clean desktop, never its own overlays).
- **Multi-Step Autonomy + Report Cards** — Chains `open_url`, `open_app`, `wait_and_observe`, `mouse_scroll`, `annotate_screen`, and `task_report` to finish multi-part workflows end-to-end and leave a copyable structured breakdown in the panel.
- **True Portability (4.96 MB, Zero DLLs)** — Pure-Rust TLS (`rustls` + `ring` + `webpki-roots`), OpenGL UI (`eframe` + `glow`), pure-Rust JPEG encoding (`jpeg-encoder`), and native WASAPI audio (`cpal`). Settings live portably right beside `Glide.exe` in `glide_config.json`.
- **Customizable Workspace** — 4 tactile themes, 6 accent swatches, configurable hotkeys, adjustable video FPS/width/JPEG quality, font scaling, always-on-top toggle, and a `340 × 74` **Compact Floating Pill** mode.

---

## 🎨 Themes & Compact Pill

Every panel color adapts live without restarting — with exact palettes crafted for both daylight desks and dark studios, plus a tiny floating pill that stays out of your way while Glide works.

<div align="center">
  <img src="assets/themes-grid.png" alt="Glide 4 built-in themes and compact floating pill mode" width="100%" />
</div>

Available accent swatches: `Terracotta` &middot; `Sage` &middot; `Cobalt` &middot; `Amber` &middot; `Plum` &middot; `Ink`.

---

## 🚀 Quick Start

### Option 1 — Portable Binary (Recommended)

1. **Download [`Glide.exe`](https://github.com/nerdkeshav/glide/raw/main/Glide.exe)** *(4.96 MB — also check [Releases](https://github.com/nerdkeshav/glide/releases) once tagged).*
2. **Double-click `Glide.exe`** — no installer, no Python, no extra DLLs required.
3. **Paste your Gemini API key** from [Google AI Studio](https://aistudio.google.com/apikey) and click **Save & Launch**.
4. **Press `Ctrl + Alt`** for Hands-Free mode, or **hold `Ctrl + Shift`** to talk live.

Your API key and preferences are saved locally right beside `Glide.exe` in `glide_config.json` (falling back to `%APPDATA%\Glide\glide_config.json` if the folder is read-only).

<details>
<summary><strong>Verify Binary Integrity (SHA-256)</strong></summary>

```powershell
Get-FileHash .\Glide.exe -Algorithm SHA256
```

Expected hash (also in [`SHA256SUMS.txt`](SHA256SUMS.txt)):

```text
5E77586FE647F3397EAE539B1A924AE30A27FCE139361D708C54AE414049C8E2  Glide.exe
```

</details>

---

## ⌨️ Controls & Instant Human Takeover

You are **always** in charge of your PC. Glide starts in `Paused` mode, separates its own injected inputs from yours using the `AGENT_EXTRA_INFO` tag (`0x47454D49`), and hard-gates every mutating Win32 tool call against `ControlMode::is_live()`.

<div align="center">
  <img src="assets/controls-flow.png" alt="Glide 3-state control loop and instant human takeover diagram" width="100%" />
</div>

| Default Shortcut | Action | Behavior |
| :--- | :--- | :--- |
| **Hold `Ctrl + Shift`** | **Hold-to-Talk** | Streams live mic + video while held; releasing pauses immediately and flushes audio playback. |
| **Press `Ctrl + Alt`** | **Hands-Free Resume** | Hands control to Glide so you can sit back and dictate multi-step tasks (`550 ms` release grace window). |
| **Move mouse / press any key** | **Instant Auto-Pause** | While in Hands-Free mode, any click, scroll, keypress, or cursor move `≥ 14 px` pauses Glide immediately. |
| **Press `Esc`** | **Emergency Pause** | Immediately pauses from any active mode and clears buffered playback audio. |

> **All hotkeys are remappable** in `Settings → Controls & Keys`: `Ctrl + Shift`, `Ctrl + Alt`, `Alt + Shift`, `Right Alt`, `F8`, or `F9`.

---

## 🛠️ Built-in Computer-Use Tools

Glide declares **11 native function-calling tools** directly in the Gemini Live `BidiGenerateContent` setup handshake. All screen coordinates use a normalized `0..1000` grid (mapped to Win32 `0..65535` absolute coordinates with Per-Monitor V2 DPI awareness).

| Tool | Safety-Gated? | Description |
| :--- | :---: | :--- |
| `mouse_click` | Yes | Left, right, or middle click (1–3 clicks) at normalized `(x, y)` with optional click ripple. |
| `mouse_drag` | Yes | Smooth interpolated 14-step drag from `(from_x, from_y)` to `(to_x, to_y)`. |
| `mouse_scroll` | Yes | Vertical wheel scroll at `(x, y)` (`delta_y` clamped to `-15..=15`, `120` units per detent). |
| `type_text` | Yes | Unicode keystroke typing via `KEYEVENTF_UNICODE` with optional trailing `Enter`. |
| `press_keys` | Yes | Simultaneous hotkey chords (e.g. `["ctrl", "l"]`, `["alt", "tab"]`, `["win"]`, `["f5"]`). |
| `open_url` | Yes | Opens HTTP/HTTPS websites directly in your default browser via `ShellExecuteW`. |
| `open_app` | Yes | Launches Windows executables or shell URIs (e.g. `notepad`, `calc`, `ms-settings:`). |
| `annotate_screen` | No | Draws click-through `box`, `ring`, or `pointer` overlays with smooth fade-out (`0.8–20 s`). |
| `clear_annotations` | No | Clears all active on-screen visual highlights. |
| `wait_and_observe` | No | Waits `0.4–5.0 s` while fresh live frames stream in before verifying the next step. |
| `task_report` | No | Posts a structured, one-click-copyable analysis card directly inside the Glide feed. |

---

## ⚖️ Glide vs. OpenAI Skydive

An honest side-by-side look at what Glide brings to Windows today versus OpenAI's official Skydive release.

| Feature | Glide | OpenAI Skydive |
| :--- | :--- | :--- |
| **Platform** | **Windows 10 / 11 (x64)** — available now | macOS first; Windows planned |
| **Stack & Footprint** | Pure Rust + Win32 (`~4.96 MB` portable `.exe`) | Built into ChatGPT Desktop app |
| **AI Backend** | **Google Gemini Live** (`BidiGenerateContent`) | OpenAI GPT-6 family |
| **Pricing / Access** | Free software; bring your own Gemini API key | ChatGPT Pro / Business Premium tiers |
| **Live Video & Voice** | Continuous JPEG stream + `16 kHz` in / `24 kHz` out | Real-time desktop video + voice/text |
| **On-Screen Annotations** | Click-through box, focus ring, pointer, click ripples | Interactive on-screen annotations |
| **Human Takeover** | Low-level Win32 hooks (`WH_KEYBOARD_LL` / `WH_MOUSE_LL`) | Built-in user handoff |
| **Overlay Capture Safety** | Excluded via `WDA_EXCLUDEFROMCAPTURE` | Native OS integration |
| **Compact Floating Mode** | `340 × 74 px` pill + 4 themes + 6 accents | Native floating desktop UI |
| **Source Visibility** | Source-available ([PolyForm Strict 1.0.0](LICENSE)) | Closed source / proprietary |
| **Affiliation** | Independent project by **Keshav Pandey** ([@nerdkeshav](https://github.com/nerdkeshav)), 15 | Official OpenAI product |

---

## 🏗️ Architecture

Glide separates capture, input synthesis, overlay rendering, audio I/O, and networking onto lightweight dedicated threads sharing a lock-minimal `SharedState` (`Arc<SharedState>`).

<div align="center">
  <img src="assets/architecture.png" alt="Glide native Rust and Win32 architecture diagram" width="100%" />
</div>

### Source Module Map (`source/src/`)

| File | Responsibility |
| :--- | :--- |
| [`main.rs`](source/src/main.rs) | Enables `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`, loads config, spawns background subsystems, launches `eframe`. |
| [`config.rs`](source/src/config.rs) | Theme presets, hotkey chords, `AppConfig` defaults, portable `glide_config.json` path with `%APPDATA%` fallback. |
| [`state.rs`](source/src/state.rs) | `ControlMode` (`Paused` / `Active` / `PushToTalk`), `ConnectionStatus`, transcript coalescing, annotation list, PCM queue. |
| [`gemini_live.rs`](source/src/gemini_live.rs) | Tokio async `BidiGenerateContent` WebSocket session, frame/audio pump, 85 s idle close, 11 tool handlers & safety gate. |
| [`audio.rs`](source/src/audio.rs) | WASAPI capture (`cpal`) linearly resampled to `16 kHz` PCM16 mono + `24 kHz` PCM16 playback + live RMS energy meter. |
| [`win_capture.rs`](source/src/win_capture.rs) | Win32 GDI `BitBlt` + `GetDIBits` desktop capture, bilinear downscale, pure-Rust `jpeg-encoder` encoding. |
| [`win_hooks.rs`](source/src/win_hooks.rs) | Global `WH_KEYBOARD_LL` & `WH_MOUSE_LL` hooks for hotkeys, `Esc` pause, grace window, and physical input takeover. |
| [`win_input.rs`](source/src/win_input.rs) | `SendInput` mouse/keyboard synthesis tagged with `AGENT_EXTRA_INFO`, Unicode typing, and `ShellExecuteW` launchers. |
| [`win_overlay.rs`](source/src/win_overlay.rs) | Topmost, transparent, click-through layered window with premultiplied BGRA drawing and `WDA_EXCLUDEFROMCAPTURE`. |
| [`ui.rs`](source/src/ui.rs) | `eframe` / `egui` onboarding card, main feed, analysis report cards, compact floating pill, and 3-tab Settings panel. |

---

## ⚙️ Configuration & Models

### Built-In Model Presets

| Model ID | Label in Settings | Notes |
| :--- | :--- | :--- |
| `gemini-live-1` | Gemini Live 1 *(Recommended)* | Default preset in `AppConfig` |
| `gemini-4-live` | Gemini 4 Live | Selectable in Settings |
| `gemini-2.5-flash-native-audio-preview-12-2025` | Gemini 2.5 Flash Live | Selectable fallback preview |
| *Custom model ID* | Free-text field | Enter any Gemini Live-compatible model ID |

**Supported Built-In Voices:** `Puck` *(default)* &middot; `Charon` &middot; `Kore` &middot; `Fenrir` &middot; `Aoede`.

<details>
<summary><strong>Full Default <code>glide_config.json</code> Schema</strong></summary>

```json
{
  "api_key": "",
  "model": "gemini-live-1",
  "voice_name": "Puck",
  "video_fps": 1.0,
  "video_max_width": 1280,
  "video_jpeg_quality": 72,
  "mic_enabled": true,
  "speaker_enabled": true,
  "ptt_hotkey": "CtrlShift",
  "resume_hotkey": "CtrlAlt",
  "auto_pause_on_human_input": true,
  "mouse_interrupt_deadzone_px": 14,
  "annotations_enabled": true,
  "default_annotation_secs": 4.5,
  "show_click_ripples": true,
  "theme": "PaperLight",
  "accent_rgb": [217, 93, 57],
  "always_on_top": true,
  "compact_mode": false,
  "window_opacity": 0.98,
  "font_scale": 1.0
}
```

*Note: `glide_config.json` is listed in `.gitignore` so you never accidentally commit your API key.*

</details>

---

## 🔨 Building from Source

> Note: Source code is provided for inspection and personal, noncommercial builds under [PolyForm Strict 1.0.0](LICENSE) — please do not publish modified copies or redistribute builds.

### Prerequisites
- Windows 10/11 (x64)
- [Rust stable toolchain](https://rustup.rs/) (`x86_64-pc-windows-msvc` recommended, or `x86_64-pc-windows-gnu` with MinGW-w64)

### Build Commands

```powershell
cd source
cargo build --release
```

Output binary: `source\target\release\glide.exe` (~5 MB with `opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`).

If you cross-compile or build with the GNU target, `source/.cargo/config.toml` already configures static `libgcc` and `winpthread` linking via `x86_64-w64-mingw32-gcc` so the output remains a zero-DLL portable executable.

---

## 🔐 Privacy & Safety

- **No hardcoded keys or personal data:** Neither `source/` nor the tracked `Glide.exe` contains any embedded API keys, telemetry IDs, emails, or local Windows paths.
- **Direct connection only:** Your API key is stored locally in `glide_config.json` and sent strictly to `wss://generativelanguage.googleapis.com` when you connect.
- **Zero telemetry:** Glide collects zero analytics, crash reports, or usage metrics.
- **Always-on safety gate:** Every desktop-mutating tool (`mouse_click`, `mouse_drag`, `mouse_scroll`, `type_text`, `press_keys`, `open_url`, `open_app`) verifies `state.mode().is_live()` before running and returns `paused_by_user` if you took control.
- **Idle WebSocket auto-close:** When left paused for more than `85 seconds`, Glide cleanly closes the live socket before Gemini Live's inactivity timeout.
- **Self-exclusion on screen capture:** The overlay window enables `WDA_EXCLUDEFROMCAPTURE` so Glide's boxes and ripples do not obstruct what Gemini sees.

See [`SECURITY.md`](SECURITY.md) for vulnerability reporting and SmartScreen / antivirus context.

---

## ❓ FAQ

<details>
<summary><strong>Does Glide cost money to run?</strong></summary>

Glide itself is completely free for noncommercial/personal use. You supply your own Gemini API key from [Google AI Studio](https://aistudio.google.com/apikey), so any API usage follows Google's pricing and free-tier quotas. Lowering `video_fps` (e.g. `0.5 FPS`) or `video_max_width` (`960p`) in Settings reduces live video token usage.

</details>

<details>
<summary><strong>Why did Windows SmartScreen or my antivirus flag <code>Glide.exe</code>?</strong></summary>

Because `Glide.exe` is an unsigned indie executable that uses Win32 global input hooks (`SetWindowsHookExW`), `SendInput`, and screen capture (`BitBlt`) — APIs required for real-time computer use and instant human takeover. You can verify the hash in [`SHA256SUMS.txt`](SHA256SUMS.txt), audit every line of `source/`, or compile it locally yourself.

</details>

<details>
<summary><strong>Can I use Glide on macOS or Linux?</strong></summary>

Not yet — Glide relies directly on native Win32 APIs (`GDI`, `SendInput`, `WH_KEYBOARD_LL`/`WH_MOUSE_LL`, layered `HWND`, and `WASAPI`) to stay tiny, fast, and dependency-free on Windows 10/11.

</details>

<details>
<summary><strong>Does Glide support multi-monitor setups?</strong></summary>

Currently `win_capture.rs`, `win_input.rs`, and `win_overlay.rs` target the **primary display** (`SM_CXSCREEN` × `SM_CYSCREEN`) with Per-Monitor V2 DPI awareness enabled. Multi-monitor selection is a great feature idea to track in Issues.

</details>

<details>
<summary><strong>Why PolyForm Strict 1.0.0 instead of MIT?</strong></summary>

I wanted everyone to be able to inspect the Rust code, verify it's safe, and run Glide freely for personal and noncommercial use — while keeping full ownership of my work and preventing unauthorized clones, re-uploads, or modified forks.

</details>

<details>
<summary><strong>Can I publish a modified version or re-upload <code>Glide.exe</code>?</strong></summary>

No — under [PolyForm Strict 1.0.0](LICENSE), modifications, derivative works, and redistribution are not permitted. You're welcome to link directly to this repository and share feedback or bugs via GitHub Issues!

</details>

---

## 📁 Repository Structure

```text
glide/
├── Glide.exe                     # Portable Windows x64 binary (4.96 MB, zero DLLs)
├── SHA256SUMS.txt                # Verified SHA-256 checksum for Glide.exe
├── LICENSE                       # PolyForm Strict License 1.0.0 (source-available)
├── NOTICE                        # Copyright, plain-English summary & trademarks
├── SECURITY.md                   # Privacy guarantees, SmartScreen FAQ & reporting
├── CONTRIBUTING.md               # Feedback, bug reporting & issue guidelines
├── .github/workflows/release.yml # Tag-triggered Windows release builder
├── assets/                       # Logo, hero banner, themes grid & architecture visuals
└── source/
    ├── .cargo/config.toml        # Static MinGW/GNU linking config (zero DLLs)
    ├── Cargo.toml                # Crate manifest & size-optimized release profile
    └── src/                      # 10 clean Rust modules (3,650 LOC total)
```

---

## 👨‍💻 Author & Credits

- **Creator, Design & Engineering:** **Keshav Pandey** ([@nerdkeshav](https://github.com/nerdkeshav)) — 15-year-old indie developer.
- **Powered by:** [Google Gemini Live API](https://ai.google.dev/gemini-api/docs/live) (`BidiGenerateContent`) and the Rust ecosystem (`eframe`/`egui`, `tokio`, `tokio-tungstenite`, `rustls`, `cpal`, `jpeg-encoder`, `windows-sys`).

If you feature, review, or reference Glide in a post, video, or article, please credit **Keshav Pandey ([@nerdkeshav](https://github.com/nerdkeshav))** and link directly back to [`github.com/nerdkeshav/glide`](https://github.com/nerdkeshav/glide).

---

## 📜 License

Copyright &copy; 2026 **Keshav Pandey** ([@nerdkeshav](https://github.com/nerdkeshav)). Licensed under the **[PolyForm Strict License 1.0.0](LICENSE)** (source-available).

| Permission | Allowed? | Details |
| :--- | :---: | :--- |
| View & inspect source code | ✅ Yes | Audit safety, learn from the architecture |
| Download & use personally / noncommercially | ✅ Yes | Personal projects, research, education, noncommercial orgs |
| Modify or create derivative works | ❌ No | Not permitted without written permission |
| Redistribute binaries or source | ❌ No | Link to this repo instead of re-uploading |
| Commercial use | ❌ No | Contact the author via GitHub for permission |

See [`LICENSE`](LICENSE) for the exact legal terms and [`NOTICE`](NOTICE) for the plain-English summary.

---

<div align="center">

### Made with Rust, late nights, and curiosity.

If Glide saves you from waiting for Windows support — **drop a ⭐ on the repo**, test it out, and open an [Issue](https://github.com/nerdkeshav/glide/issues) with what you build or break!

<sub>Created &amp; maintained by <strong>Keshav Pandey</strong> (<a href="https://github.com/nerdkeshav">@nerdkeshav</a>) &middot; Glide is independent and not affiliated with OpenAI or Google.</sub>

</div>
