# Security Policy

## Reporting a Vulnerability

If you discover a security or privacy issue in Glide, please **do not** disclose it publicly in an issue before it can be addressed.

Instead, report it privately via **GitHub Security Advisories** (`Security` tab → `Report a vulnerability`) on [nerdkeshav/glide](https://github.com/nerdkeshav/glide/security/advisories) (maintained by **Keshav Pandey** / [@nerdkeshav](https://github.com/nerdkeshav)).

## How Glide Protects Your Privacy & Control

- **Local-only API key storage:** Your Gemini API key is saved only inside `glide_config.json` right next to `Glide.exe` (or `%APPDATA%\Glide\glide_config.json` if the executable folder is read-only). It is never committed, logged, or sent anywhere except directly to Google's Gemini Live WebSocket endpoint (`wss://generativelanguage.googleapis.com`).
- **No telemetry or analytics:** Glide sends zero analytics, crash reports, or usage tracking anywhere.
- **No hardcoded credentials:** Source code and the prebuilt `Glide.exe` contain no embedded API keys, personal file paths, or account tokens.
- **Overlay capture exclusion:** The transparent annotation overlay sets `WDA_EXCLUDEFROMCAPTURE` so Glide's own highlights do not pollute screenshots sent back to the model.
- **Instant physical takeover:** Low-level keyboard and mouse hooks (`WH_KEYBOARD_LL` / `WH_MOUSE_LL`) ignore synthetic events tagged with `AGENT_EXTRA_INFO`, ensuring physical human movement or keystrokes immediately pause execution.
- **Tool safety gate:** Mutating desktop actions (`mouse_click`, `mouse_drag`, `mouse_scroll`, `type_text`, `press_keys`, `open_url`, `open_app`) check `ControlMode::is_live()` before executing and return `paused_by_user` if you took back control.

## Why Antivirus Tools May Flag `Glide.exe`

`Glide.exe` is an unsigned indie binary that legitimately uses standard Win32 desktop-automation APIs:

- `SetWindowsHookExW` (`WH_KEYBOARD_LL`, `WH_MOUSE_LL`) — for Hold-to-Talk, Hands-Free Resume, `Esc` emergency pause, and instant human takeover
- `SendInput` — for executing requested clicks, typing, dragging, and scrolling
- `BitBlt` / `GetDIBits` — for live screen capture streamed only while active

Because these APIs are also inspected heuristically by security scanners, some antivirus tools or Windows SmartScreen may show a warning on unsigned builds. You can verify the binary against [`SHA256SUMS.txt`](./SHA256SUMS.txt) or build it yourself from [`source/`](./source/).
