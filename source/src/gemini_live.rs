// Glide — Copyright (c) 2026 Keshav Pandey (@nerdkeshav)
// Source-available under PolyForm Strict License 1.0.0 (see ../../LICENSE)

//! Gemini Live (`BidiGenerateContent`) real-time WebSocket engine.
//! Streams continuous live video frames + 16kHz PCM audio tokens + text,
//! plays back 24kHz native audio, and executes multi-step Windows computer-use tool calls.

use crate::state::{
    Annotation, AnnotationKind, ConnectionStatus, ControlMode, FeedKind, SharedState, UiCommand,
};
use crate::win_capture::capture_screen_jpeg;
use crate::win_input;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

const SYSTEM_INSTRUCTION: &str = r#"You are Glide, a calm, capable, real-time Windows computer-use partner.
You receive a continuous LIVE VIDEO STREAM of the user's primary Windows desktop and live voice/text input.

COORDINATE SYSTEM:
- All coordinates (x, y, width, height) are normalized to 0..1000 across the primary screen:
  (0, 0) is top-left, (500, 500) is center, (1000, 1000) is bottom-right.

MULTI-STEP AUTONOMY & DEEP ANALYSIS:
- Never stop halfway on multi-part requests. If the user asks you to "open Instagram and analyze my LinkedIn profile", execute EVERY part:
  1. Open Instagram (`open_url`), wait briefly if needed, then open LinkedIn (`open_url` or navigate to their profile).
  2. Call `wait_and_observe` so the page finishes loading and you see fresh live video frames.
  3. Scroll down (`mouse_scroll` with negative delta_y) as needed to inspect the full profile (headline, about, experience, projects, skills).
  4. Use `annotate_screen` to highlight key elements visually as you review them.
  5. Deliver a clear, actionable spoken summary AND call `task_report` with a structured written breakdown so the user can read and copy it.
- Prefer `open_url` to open websites directly in the default browser rather than hunting for the address bar.
- Prefer `open_app` to launch Windows applications cleanly.
- After any click, navigation, or app launch that changes the UI, call `wait_and_observe` (1-2 seconds) so you can verify the updated live video stream before the next action.
- If a tool response says `paused_by_user`, stop acting immediately and wait until the user resumes.
- Be concise, warm, and direct when speaking. Don't narrate every tiny pixel coordinate; just tell the user what you're doing and what you found."#;

fn build_tool_declarations() -> Value {
    json!([{
        "functionDeclarations": [
            {
                "name": "mouse_click",
                "description": "Move the mouse cursor and click at normalized screen coordinates (0..1000).",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "x": { "type": "NUMBER", "description": "Horizontal position 0..1000 (0=left, 1000=right)" },
                        "y": { "type": "NUMBER", "description": "Vertical position 0..1000 (0=top, 1000=bottom)" },
                        "button": { "type": "STRING", "description": "Mouse button: left, right, or middle (default left)" },
                        "clicks": { "type": "INTEGER", "description": "Number of clicks: 1 for single click, 2 for double-click (default 1)" },
                        "label": { "type": "STRING", "description": "Short description of what is being clicked" }
                    },
                    "required": ["x", "y"]
                }
            },
            {
                "name": "mouse_drag",
                "description": "Click and drag from (from_x, from_y) to (to_x, to_y) in normalized 0..1000 coordinates.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "from_x": { "type": "NUMBER" },
                        "from_y": { "type": "NUMBER" },
                        "to_x": { "type": "NUMBER" },
                        "to_y": { "type": "NUMBER" }
                    },
                    "required": ["from_x", "from_y", "to_x", "to_y"]
                }
            },
            {
                "name": "mouse_scroll",
                "description": "Scroll vertically at normalized position (x, y). Positive delta_y scrolls up; negative delta_y scrolls down (e.g. -5 to read further down a webpage).",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "x": { "type": "NUMBER", "description": "Horizontal position 0..1000 (default 500)" },
                        "y": { "type": "NUMBER", "description": "Vertical position 0..1000 (default 500)" },
                        "delta_y": { "type": "INTEGER", "description": "Wheel notches: negative=down (e.g. -5), positive=up (e.g. 5)" }
                    },
                    "required": ["delta_y"]
                }
            },
            {
                "name": "type_text",
                "description": "Type Unicode text into the currently focused field.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "text": { "type": "STRING", "description": "Exact text to type" },
                        "press_enter": { "type": "BOOLEAN", "description": "Press Enter after typing (default false)" }
                    },
                    "required": ["text"]
                }
            },
            {
                "name": "press_keys",
                "description": "Press a key or keyboard shortcut combination simultaneously (e.g. [\"ctrl\", \"l\"], [\"ctrl\", \"t\"], [\"alt\", \"tab\"], [\"enter\"], [\"f5\"]).",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "keys": {
                            "type": "ARRAY",
                            "items": { "type": "STRING" },
                            "description": "List of keys to press together"
                        }
                    },
                    "required": ["keys"]
                }
            },
            {
                "name": "open_url",
                "description": "Open a website URL directly in the user's default browser.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "url": { "type": "STRING", "description": "Full URL, e.g. https://www.instagram.com or https://www.linkedin.com/in/..." }
                    },
                    "required": ["url"]
                }
            },
            {
                "name": "open_app",
                "description": "Launch a Windows application or shell URI (e.g. notepad, calc, explorer, ms-settings:).",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "command": { "type": "STRING", "description": "Executable name or Windows URI" }
                    },
                    "required": ["command"]
                }
            },
            {
                "name": "annotate_screen",
                "description": "Draw a non-blocking, click-through visual annotation on the user's screen to highlight or point at an element.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "kind": { "type": "STRING", "description": "box, ring, or pointer" },
                        "x": { "type": "NUMBER", "description": "Center X 0..1000" },
                        "y": { "type": "NUMBER", "description": "Center Y 0..1000" },
                        "width": { "type": "NUMBER", "description": "Width 0..1000 (for box/ring, default 120)" },
                        "height": { "type": "NUMBER", "description": "Height 0..1000 (for box, default 60)" },
                        "label": { "type": "STRING", "description": "Short caption describing the highlighted element" },
                        "duration_secs": { "type": "NUMBER", "description": "How long to display in seconds (default 4.5)" }
                    },
                    "required": ["kind", "x", "y"]
                }
            },
            {
                "name": "clear_annotations",
                "description": "Remove all active on-screen annotations.",
                "parameters": { "type": "OBJECT", "properties": {} }
            },
            {
                "name": "wait_and_observe",
                "description": "Wait briefly for a webpage or app to finish loading while fresh live video frames stream in, then continue the multi-step task.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "seconds": { "type": "NUMBER", "description": "Seconds to wait (0.5 to 5.0)" },
                        "reason": { "type": "STRING", "description": "What you are waiting to observe" }
                    },
                    "required": ["seconds"]
                }
            },
            {
                "name": "task_report",
                "description": "Post a structured written analysis or summary card in the Glide panel (ideal for profile analyses, comparisons, or multi-step completion reports).",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "title": { "type": "STRING", "description": "Concise report title" },
                        "summary": { "type": "STRING", "description": "Detailed, well-structured findings and actionable recommendations" }
                    },
                    "required": ["title", "summary"]
                }
            }
        ]
    }])
}

async fn execute_tool_call(state: &Arc<SharedState>, name: &str, args: &Value) -> Value {
    // Safety gate: never execute desktop-mutating actions if human paused control!
    let mutating = matches!(
        name,
        "mouse_click" | "mouse_drag" | "mouse_scroll" | "type_text" | "press_keys" | "open_url" | "open_app"
    );
    if mutating && !state.mode().is_live() {
        return json!({
            "status": "paused_by_user",
            "message": "The user took back control and paused the agent. Do not perform further actions until resumed."
        });
    }

    let accent = state.config.read().map(|c| c.accent_rgb).unwrap_or([217, 93, 57]);
    let show_ripples = state.config.read().map(|c| c.show_click_ripples).unwrap_or(true);
    let default_ann_secs = state.config.read().map(|c| c.default_annotation_secs).unwrap_or(4.5);

    match name {
        "mouse_click" => {
            let x = args.get("x").and_then(|v| v.as_f64()).unwrap_or(500.0) as f32;
            let y = args.get("y").and_then(|v| v.as_f64()).unwrap_or(500.0) as f32;
            let button = args.get("button").and_then(|v| v.as_str()).unwrap_or("left").to_string();
            let clicks = args.get("clicks").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            let label = args.get("label").and_then(|v| v.as_str()).unwrap_or("target").to_string();

            if show_ripples {
                state.add_annotation(Annotation {
                    kind: AnnotationKind::ClickRipple,
                    x,
                    y,
                    width: 40.0,
                    height: 40.0,
                    label: String::new(),
                    color: accent,
                    created_at: Instant::now(),
                    duration: Duration::from_millis(650),
                });
            }

            let btn_clone = button.clone();
            let _ = tokio::task::spawn_blocking(move || {
                win_input::click_norm(x, y, &btn_clone, clicks);
            })
            .await;

            state.push_feed(
                FeedKind::ActionChip {
                    tool: if clicks >= 2 { "Double-click".into() } else { "Click".into() },
                    detail: format!("{} ({:.0}, {:.0})", label, x, y),
                },
                format!("Clicked {}", label),
            );
            json!({ "status": "ok", "clicked": { "x": x, "y": y, "button": button, "clicks": clicks } })
        }

        "mouse_drag" => {
            let fx = args.get("from_x").and_then(|v| v.as_f64()).unwrap_or(500.0) as f32;
            let fy = args.get("from_y").and_then(|v| v.as_f64()).unwrap_or(500.0) as f32;
            let tx = args.get("to_x").and_then(|v| v.as_f64()).unwrap_or(500.0) as f32;
            let ty = args.get("to_y").and_then(|v| v.as_f64()).unwrap_or(500.0) as f32;

            let _ = tokio::task::spawn_blocking(move || {
                win_input::drag_norm(fx, fy, tx, ty);
            })
            .await;

            state.push_feed(
                FeedKind::ActionChip {
                    tool: "Drag".into(),
                    detail: format!("({:.0},{:.0}) -> ({:.0},{:.0})", fx, fy, tx, ty),
                },
                "Dragged cursor",
            );
            json!({ "status": "ok" })
        }

        "mouse_scroll" => {
            let x = args.get("x").and_then(|v| v.as_f64()).unwrap_or(500.0) as f32;
            let y = args.get("y").and_then(|v| v.as_f64()).unwrap_or(500.0) as f32;
            let delta = args.get("delta_y").and_then(|v| v.as_i64()).unwrap_or(-4) as i32;

            let _ = tokio::task::spawn_blocking(move || {
                win_input::scroll_norm(x, y, delta);
            })
            .await;

            let dir = if delta < 0 { "down" } else { "up" };
            state.push_feed(
                FeedKind::ActionChip {
                    tool: "Scroll".into(),
                    detail: format!("{} ({})", dir, delta.abs()),
                },
                format!("Scrolled {}", dir),
            );
            json!({ "status": "ok", "scrolled": delta })
        }

        "type_text" => {
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let press_enter = args.get("press_enter").and_then(|v| v.as_bool()).unwrap_or(false);
            let preview: String = text.chars().take(48).collect();

            let text_clone = text.clone();
            let _ = tokio::task::spawn_blocking(move || {
                win_input::type_text(&text_clone, press_enter);
            })
            .await;

            state.push_feed(
                FeedKind::ActionChip {
                    tool: "Type".into(),
                    detail: format!("\"{}\"{}", preview, if press_enter { " ↵" } else { "" }),
                },
                format!("Typed {}", preview),
            );
            json!({ "status": "ok", "typed_chars": text.chars().count() })
        }

        "press_keys" => {
            let keys: Vec<String> = args
                .get("keys")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|k| k.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            let combo_str = keys.join(" + ");
            let res = tokio::task::spawn_blocking(move || win_input::press_keys(&keys))
                .await
                .unwrap_or_else(|e| Err(e.to_string()));

            match res {
                Ok(()) => {
                    state.push_feed(
                        FeedKind::ActionChip {
                            tool: "Keys".into(),
                            detail: combo_str.clone(),
                        },
                        format!("Pressed {}", combo_str),
                    );
                    json!({ "status": "ok", "keys": combo_str })
                }
                Err(e) => json!({ "status": "error", "error": e }),
            }
        }

        "open_url" => {
            let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let url_clone = url.clone();
            let res = tokio::task::spawn_blocking(move || win_input::open_url(&url_clone))
                .await
                .unwrap_or_else(|e| Err(e.to_string()));

            match res {
                Ok(()) => {
                    state.push_feed(
                        FeedKind::ActionChip {
                            tool: "Open URL".into(),
                            detail: url.clone(),
                        },
                        format!("Opened {}", url),
                    );
                    json!({ "status": "ok", "opened": url })
                }
                Err(e) => json!({ "status": "error", "error": e }),
            }
        }

        "open_app" => {
            let cmd = args.get("command").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let cmd_clone = cmd.clone();
            let res = tokio::task::spawn_blocking(move || win_input::open_app(&cmd_clone))
                .await
                .unwrap_or_else(|e| Err(e.to_string()));

            match res {
                Ok(()) => {
                    state.push_feed(
                        FeedKind::ActionChip {
                            tool: "Launch".into(),
                            detail: cmd.clone(),
                        },
                        format!("Launched {}", cmd),
                    );
                    json!({ "status": "ok", "launched": cmd })
                }
                Err(e) => json!({ "status": "error", "error": e }),
            }
        }

        "annotate_screen" => {
            let kind_str = args.get("kind").and_then(|v| v.as_str()).unwrap_or("box");
            let kind = match kind_str.to_ascii_lowercase().as_str() {
                "ring" | "circle" => AnnotationKind::FocusRing,
                "pointer" | "arrow" => AnnotationKind::Pointer,
                _ => AnnotationKind::HighlightBox,
            };
            let x = args.get("x").and_then(|v| v.as_f64()).unwrap_or(500.0) as f32;
            let y = args.get("y").and_then(|v| v.as_f64()).unwrap_or(500.0) as f32;
            let width = args.get("width").and_then(|v| v.as_f64()).unwrap_or(140.0) as f32;
            let height = args.get("height").and_then(|v| v.as_f64()).unwrap_or(70.0) as f32;
            let label = args.get("label").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let dur = args
                .get("duration_secs")
                .and_then(|v| v.as_f64())
                .unwrap_or(default_ann_secs as f64)
                .clamp(0.8, 20.0) as f32;

            state.add_annotation(Annotation {
                kind,
                x,
                y,
                width,
                height,
                label: label.clone(),
                color: accent,
                created_at: Instant::now(),
                duration: Duration::from_secs_f32(dur),
            });

            if !label.is_empty() {
                state.push_feed(
                    FeedKind::ActionChip {
                        tool: "Annotate".into(),
                        detail: label.clone(),
                    },
                    format!("Highlighted: {}", label),
                );
            }
            json!({ "status": "ok" })
        }

        "clear_annotations" => {
            state.clear_annotations();
            json!({ "status": "ok" })
        }

        "wait_and_observe" => {
            let secs = args
                .get("seconds")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.5)
                .clamp(0.4, 5.0);
            let reason = args.get("reason").and_then(|v| v.as_str()).unwrap_or("observing screen");
            tokio::time::sleep(Duration::from_secs_f64(secs)).await;
            json!({ "status": "ok", "waited_seconds": secs, "note": format!("Finished waiting ({}). Inspect the latest live video frame and continue.", reason) })
        }

        "task_report" => {
            let title = args
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Analysis Report")
                .to_string();
            let summary = args
                .get("summary")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            state.push_feed(
                FeedKind::AnalysisReport {
                    title: title.clone(),
                    body: summary.clone(),
                },
                format!("{}: {}", title, summary),
            );
            json!({ "status": "ok", "displayed": true })
        }

        _ => json!({ "status": "error", "error": format!("Unknown tool: {}", name) }),
    }
}

pub fn spawn_live_engine(
    state: Arc<SharedState>,
    mut cmd_rx: mpsc::UnboundedReceiver<UiCommand>,
    mut audio_rx: mpsc::UnboundedReceiver<Vec<u8>>,
) {
    std::thread::Builder::new()
        .name("glide-gemini-live".into())
        .spawn(move || {
            let _ = rustls::crypto::ring::default_provider().install_default();
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("Failed to create Tokio runtime");

            rt.block_on(async move {
                loop {
                    // Wait until we have an API key AND either live mode or a pending text/reconnect command
                    let mut pending_text: Option<String> = None;

                    loop {
                        let api_key = state
                            .config
                            .read()
                            .map(|c| c.api_key.trim().to_string())
                            .unwrap_or_default();

                        if !api_key.is_empty() && state.mode().is_live() {
                            break;
                        }

                        // Drain stale audio while disconnected
                        while audio_rx.try_recv().is_ok() {}

                        tokio::select! {
                            Some(cmd) = cmd_rx.recv() => {
                                match cmd {
                                    UiCommand::SendText(t) => {
                                        if !api_key.is_empty() {
                                            pending_text = Some(t);
                                            if state.mode() == ControlMode::Paused {
                                                state.set_mode(ControlMode::Active, "Hands-Free live — working on your text request");
                                            }
                                            break;
                                        }
                                    }
                                    UiCommand::Reconnect => {
                                        if !api_key.is_empty() {
                                            break;
                                        }
                                    }
                                    UiCommand::ClearAnnotations => state.clear_annotations(),
                                    UiCommand::Disconnect => {
                                        state.set_connection(ConnectionStatus::Disconnected);
                                    }
                                }
                            }
                            _ = tokio::time::sleep(Duration::from_millis(120)) => {}
                        }
                    }

                    // Run one Gemini Live WebSocket session
                    run_session(&state, &mut cmd_rx, &mut audio_rx, pending_text.take()).await;

                    // Brief backoff before reconnecting if still live
                    tokio::time::sleep(Duration::from_millis(600)).await;
                }
            });
        })
        .ok();
}

async fn run_session(
    state: &Arc<SharedState>,
    cmd_rx: &mut mpsc::UnboundedReceiver<UiCommand>,
    audio_rx: &mut mpsc::UnboundedReceiver<Vec<u8>>,
    initial_text: Option<String>,
) {
    let (api_key, model, voice) = match state.config.read() {
        Ok(c) => (
            c.api_key.trim().to_string(),
            c.model.trim().to_string(),
            c.voice_name.trim().to_string(),
        ),
        Err(_) => return,
    };

    if api_key.is_empty() {
        state.set_connection(ConnectionStatus::Disconnected);
        return;
    }

    state.set_connection(ConnectionStatus::Connecting);

    let ws_url = format!(
        "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent?key={}",
        api_key
    );

    let ws_stream = match tokio_tungstenite::connect_async(&ws_url).await {
        Ok((stream, _)) => stream,
        Err(e) => {
            state.set_connection(ConnectionStatus::Error(format!("Connection failed: {}", e)));
            state.set_mode(ControlMode::Paused, "Paused — could not connect to Gemini Live");
            return;
        }
    };

    let (mut ws_tx, mut ws_rx) = ws_stream.split();

    // 1. Send BidiGenerateContentSetup
    let model_path = if model.starts_with("models/") {
        model
    } else {
        format!("models/{}", model)
    };

    let setup_msg = json!({
        "setup": {
            "model": model_path,
            "generationConfig": {
                "responseModalities": ["AUDIO"],
                "speechConfig": {
                    "voiceConfig": {
                        "prebuiltVoiceConfig": {
                            "voiceName": voice
                        }
                    }
                }
            },
            "inputAudioTranscription": {},
            "outputAudioTranscription": {},
            "systemInstruction": {
                "parts": [{ "text": SYSTEM_INSTRUCTION }]
            },
            "tools": build_tool_declarations()
        }
    });

    if let Err(e) = ws_tx.send(Message::Text(setup_msg.to_string())).await {
        state.set_connection(ConnectionStatus::Error(format!("Setup send failed: {}", e)));
        return;
    }

    // 2. Wait for setupComplete
    let setup_ok = tokio::time::timeout(Duration::from_secs(12), async {
        while let Some(msg) = ws_rx.next().await {
            match msg {
                Ok(Message::Text(txt)) => {
                    if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                        if val.get("setupComplete").is_some() {
                            return Ok(());
                        }
                    }
                }
                Ok(Message::Binary(bin)) => {
                    if let Ok(val) = serde_json::from_slice::<Value>(&bin) {
                        if val.get("setupComplete").is_some() {
                            return Ok(());
                        }
                    }
                }
                Ok(Message::Close(frame)) => {
                    let reason = frame
                        .map(|f| format!("{} ({})", f.reason, f.code))
                        .unwrap_or_else(|| "Closed by server".into());
                    return Err(reason);
                }
                Err(e) => return Err(e.to_string()),
                _ => {}
            }
        }
        Err("Stream ended before setupComplete".into())
    })
    .await;

    match setup_ok {
        Ok(Ok(())) => {
            state.set_connection(ConnectionStatus::Connected);
        }
        Ok(Err(e)) => {
            state.set_connection(ConnectionStatus::Error(format!("Setup rejected: {}", e)));
            state.set_mode(ControlMode::Paused, "Paused — check API key or model name in Settings");
            return;
        }
        Err(_) => {
            state.set_connection(ConnectionStatus::Error("Setup handshake timed out".into()));
            return;
        }
    }

    // Send initial text prompt immediately if one triggered this session
    let mut last_activity = Instant::now();
    if let Some(txt) = initial_text {
        let payload = json!({ "realtimeInput": { "text": txt } });
        let _ = ws_tx.send(Message::Text(payload.to_string())).await;
        last_activity = Instant::now();
    }

    let mut video_tick = tokio::time::interval(Duration::from_millis(200));
    let mut last_frame_sent = Instant::now() - Duration::from_secs(10);

    loop {
        // Avoid Gemini Live's 120s inactivity timeout cleanly by closing socket when paused > 85s
        if !state.mode().is_live() && last_activity.elapsed() > Duration::from_secs(85) {
            let _ = ws_tx.send(Message::Close(None)).await;
            state.set_connection(ConnectionStatus::Disconnected);
            return;
        }

        tokio::select! {
            // A. Outgoing live audio PCM chunks
            Some(pcm_chunk) = audio_rx.recv() => {
                if state.mode().is_live() {
                    let b64 = B64.encode(&pcm_chunk);
                    let msg = json!({
                        "realtimeInput": {
                            "audio": {
                                "data": b64,
                                "mimeType": "audio/pcm;rate=16000"
                            }
                        }
                    });
                    if ws_tx.send(Message::Text(msg.to_string())).await.is_err() {
                        state.set_connection(ConnectionStatus::Reconnecting("Audio send lost".into()));
                        return;
                    }
                    last_activity = Instant::now();
                }
            }

            // B. Outgoing live video frames (continuous stream at configured FPS, default 1.0 FPS)
            _ = video_tick.tick() => {
                if state.mode().is_live() {
                    let (fps, max_w, quality) = state.config.read()
                        .map(|c| (c.video_fps.clamp(0.25, 2.0), c.video_max_width, c.video_jpeg_quality))
                        .unwrap_or((1.0, 1280, 72));
                    let interval = Duration::from_secs_f32(1.0 / fps);
                    if last_frame_sent.elapsed() >= interval {
                        last_frame_sent = Instant::now();
                        let frame_res = tokio::task::spawn_blocking(move || {
                            capture_screen_jpeg(max_w, quality)
                        }).await;

                        if let Ok(Ok(jpeg)) = frame_res {
                            let b64 = B64.encode(&jpeg);
                            let msg = json!({
                                "realtimeInput": {
                                    "video": {
                                        "data": b64,
                                        "mimeType": "image/jpeg"
                                    }
                                }
                            });
                            if ws_tx.send(Message::Text(msg.to_string())).await.is_err() {
                                state.set_connection(ConnectionStatus::Reconnecting("Video send lost".into()));
                                return;
                            }
                            state.frames_sent.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            last_activity = Instant::now();
                        }
                    }
                }
            }

            // C. UI commands (text prompt, reconnect, disconnect)
            Some(cmd) = cmd_rx.recv() => {
                match cmd {
                    UiCommand::SendText(txt) => {
                        // Capture a fresh frame right before sending text so Gemini has immediate visual context
                        let (max_w, quality) = state.config.read()
                            .map(|c| (c.video_max_width, c.video_jpeg_quality))
                            .unwrap_or((1280, 72));
                        if let Ok(Ok(jpeg)) = tokio::task::spawn_blocking(move || capture_screen_jpeg(max_w, quality)).await {
                            let frame_msg = json!({
                                "realtimeInput": {
                                    "video": { "data": B64.encode(&jpeg), "mimeType": "image/jpeg" }
                                }
                            });
                            let _ = ws_tx.send(Message::Text(frame_msg.to_string())).await;
                        }
                        let msg = json!({ "realtimeInput": { "text": txt } });
                        if ws_tx.send(Message::Text(msg.to_string())).await.is_err() {
                            return;
                        }
                        last_activity = Instant::now();
                    }
                    UiCommand::Reconnect => {
                        let _ = ws_tx.send(Message::Close(None)).await;
                        state.set_connection(ConnectionStatus::Reconnecting("Applying settings".into()));
                        return;
                    }
                    UiCommand::Disconnect => {
                        let _ = ws_tx.send(Message::Close(None)).await;
                        state.set_connection(ConnectionStatus::Disconnected);
                        return;
                    }
                    UiCommand::ClearAnnotations => state.clear_annotations(),
                }
            }

            // D. Incoming Gemini Live server messages
            incoming = ws_rx.next() => {
                let raw_val = match incoming {
                    Some(Ok(Message::Text(t))) => serde_json::from_str::<Value>(&t).ok(),
                    Some(Ok(Message::Binary(b))) => serde_json::from_slice::<Value>(&b).ok(),
                    Some(Ok(Message::Close(frame))) => {
                        let reason = frame.map(|f| f.reason.to_string()).unwrap_or_default();
                        if !reason.is_empty() {
                            state.set_connection(ConnectionStatus::Reconnecting(reason));
                        } else {
                            state.set_connection(ConnectionStatus::Disconnected);
                        }
                        return;
                    }
                    Some(Err(e)) => {
                        state.set_connection(ConnectionStatus::Reconnecting(e.to_string()));
                        return;
                    }
                    None => {
                        state.set_connection(ConnectionStatus::Disconnected);
                        return;
                    }
                    _ => None,
                };

                if let Some(val) = raw_val {
                    last_activity = Instant::now();

                    if val.get("goAway").is_some() {
                        state.set_connection(ConnectionStatus::Reconnecting("Session refresh".into()));
                        let _ = ws_tx.send(Message::Close(None)).await;
                        return;
                    }

                    // Server content: audio playback + transcripts + barge-in interruption
                    if let Some(sc) = val.get("serverContent") {
                        if sc.get("interrupted").and_then(|v| v.as_bool()).unwrap_or(false) {
                            state.flush_playback();
                        }

                        if let Some(in_txt) = sc.pointer("/inputTranscription/text").and_then(|v| v.as_str()) {
                            state.push_feed(FeedKind::UserVoice, in_txt);
                        }
                        if let Some(out_txt) = sc.pointer("/outputTranscription/text").and_then(|v| v.as_str()) {
                            state.push_feed(FeedKind::AgentVoice, out_txt);
                        }

                        if let Some(parts) = sc.pointer("/modelTurn/parts").and_then(|v| v.as_array()) {
                            for part in parts {
                                if let Some(b64) = part.pointer("/inlineData/data").and_then(|v| v.as_str()) {
                                    if let Ok(bytes) = B64.decode(b64) {
                                        let mut pcm = Vec::with_capacity(bytes.len() / 2);
                                        for chunk in bytes.chunks_exact(2) {
                                            pcm.push(i16::from_le_bytes([chunk[0], chunk[1]]));
                                        }
                                        state.push_playback_pcm(&pcm);
                                    }
                                }
                            }
                        }
                    }

                    // Tool calls from Gemini Live
                    if let Some(calls) = val.pointer("/toolCall/functionCalls").and_then(|v| v.as_array()) {
                        let mut responses = Vec::with_capacity(calls.len());
                        for fc in calls {
                            let id = fc.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let name = fc.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));

                            let result = execute_tool_call(state, &name, &args).await;
                            responses.push(json!({
                                "id": id,
                                "name": name,
                                "response": result
                            }));
                        }

                        let reply = json!({
                            "toolResponse": {
                                "functionResponses": responses
                            }
                        });
                        if ws_tx.send(Message::Text(reply.to_string())).await.is_err() {
                            return;
                        }
                    }
                }
            }
        }
    }
}
