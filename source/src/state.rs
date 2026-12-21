// Glide — Copyright (c) 2026 Keshav Pandey (@nerdkeshav)
// Source-available under PolyForm Strict License 1.0.0 (see ../../LICENSE)

use crate::config::AppConfig;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Control mode of the real-time agent.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlMode {
    /// Human has full control. Mic & video streaming paused; no tool actions executed.
    Paused = 0,
    /// Hands-free autonomous mode (resumed via Ctrl+Alt or UI button).
    /// Streams live video + audio; touching mouse/keyboard instantly returns to Paused.
    Active = 1,
    /// Hold-to-Talk mode (holding Ctrl+Shift).
    /// Streams live voice + video while held; releasing immediately returns to Paused.
    PushToTalk = 2,
}

impl ControlMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => ControlMode::Active,
            2 => ControlMode::PushToTalk,
            _ => ControlMode::Paused,
        }
    }

    pub fn is_live(self) -> bool {
        matches!(self, ControlMode::Active | ControlMode::PushToTalk)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting(String),
    Error(String),
}

#[derive(Debug, Clone)]
pub enum FeedKind {
    UserVoice,
    UserText,
    AgentVoice,
    ActionChip { tool: String, detail: String },
    AnalysisReport { title: String, body: String },
    SystemNote,
}

#[derive(Debug, Clone)]
pub struct FeedEntry {
    pub kind: FeedKind,
    pub text: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationKind {
    HighlightBox,
    FocusRing,
    Pointer,
    ClickRipple,
}

#[derive(Debug, Clone)]
pub struct Annotation {
    pub kind: AnnotationKind,
    /// Normalized screen coordinates 0..1000
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub label: String,
    pub color: [u8; 3],
    pub created_at: Instant,
    pub duration: Duration,
}

impl Annotation {
    pub fn progress(&self) -> f32 {
        let elapsed = self.created_at.elapsed().as_secs_f32();
        let total = self.duration.as_secs_f32().max(0.1);
        (elapsed / total).clamp(0.0, 1.0)
    }

    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() >= self.duration
    }
}

#[derive(Debug, Clone)]
pub enum UiCommand {
    SendText(String),
    Reconnect,
    Disconnect,
    ClearAnnotations,
}

pub struct SharedState {
    pub config: RwLock<AppConfig>,
    mode: AtomicU8,
    pub connection: RwLock<ConnectionStatus>,
    pub pause_reason: RwLock<String>,
    pub feed: Mutex<Vec<FeedEntry>>,
    pub annotations: Mutex<Vec<Annotation>>,
    pub playback_pcm: Mutex<VecDeque<i16>>,
    pub mic_rms_bits: AtomicU32,
    pub agent_speaking: AtomicBool,
    pub frames_sent: AtomicU32,
    pub cmd_tx: mpsc::UnboundedSender<UiCommand>,
    pub audio_tx: mpsc::UnboundedSender<Vec<u8>>,
    /// Timestamp (ms since app start) until which human-input auto-pause ignores modifier releases
    /// right after Ctrl+Alt resume.
    resume_grace_until_ms: AtomicU32,
    app_start: Instant,
}

impl SharedState {
    pub fn new(
        config: AppConfig,
        cmd_tx: mpsc::UnboundedSender<UiCommand>,
        audio_tx: mpsc::UnboundedSender<Vec<u8>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            config: RwLock::new(config),
            mode: AtomicU8::new(ControlMode::Paused as u8),
            connection: RwLock::new(ConnectionStatus::Disconnected),
            pause_reason: RwLock::new("Ready — press Ctrl+Alt to resume or hold Ctrl+Shift to talk".into()),
            feed: Mutex::new(Vec::new()),
            annotations: Mutex::new(Vec::new()),
            playback_pcm: Mutex::new(VecDeque::with_capacity(48000)),
            mic_rms_bits: AtomicU32::new(0),
            agent_speaking: AtomicBool::new(false),
            frames_sent: AtomicU32::new(0),
            cmd_tx,
            audio_tx,
            resume_grace_until_ms: AtomicU32::new(0),
            app_start: Instant::now(),
        })
    }

    pub fn now_ms(&self) -> u32 {
        self.app_start.elapsed().as_millis().min(u32::MAX as u128) as u32
    }

    pub fn mode(&self) -> ControlMode {
        ControlMode::from_u8(self.mode.load(Ordering::Acquire))
    }

    pub fn in_resume_grace(&self) -> bool {
        let until = self.resume_grace_until_ms.load(Ordering::Acquire);
        self.now_ms() < until
    }

    pub fn set_mode(&self, next: ControlMode, reason: impl Into<String>) {
        let prev = self.mode();
        self.mode.store(next as u8, Ordering::Release);
        if next == ControlMode::Active && prev != ControlMode::Active {
            // 550ms grace window so releasing Ctrl+Alt does not immediately trigger human-takeover pause
            let until = self.now_ms().saturating_add(550);
            self.resume_grace_until_ms.store(until, Ordering::Release);
        }
        if next == ControlMode::Paused {
            self.flush_playback();
        }
        if let Ok(mut r) = self.pause_reason.write() {
            *r = reason.into();
        }
    }

    pub fn flush_playback(&self) {
        if let Ok(mut q) = self.playback_pcm.lock() {
            q.clear();
        }
        self.agent_speaking.store(false, Ordering::Release);
    }

    pub fn push_playback_pcm(&self, samples: &[i16]) {
        if let Ok(mut q) = self.playback_pcm.lock() {
            // Keep max ~10 seconds buffered to prevent runaway latency
            if q.len() + samples.len() > 240_000 {
                let drop_n = (q.len() + samples.len()).saturating_sub(240_000);
                let n = drop_n.min(q.len());
                q.drain(..n);
            }
            q.extend(samples.iter().copied());
        }
        self.agent_speaking.store(true, Ordering::Release);
    }

    pub fn set_mic_rms(&self, rms: f32) {
        self.mic_rms_bits.store(rms.to_bits(), Ordering::Relaxed);
    }

    pub fn mic_rms(&self) -> f32 {
        f32::from_bits(self.mic_rms_bits.load(Ordering::Relaxed))
    }

    pub fn set_connection(&self, status: ConnectionStatus) {
        if let Ok(mut c) = self.connection.write() {
            *c = status;
        }
    }

    pub fn connection_status(&self) -> ConnectionStatus {
        self.connection
            .read()
            .map(|c| c.clone())
            .unwrap_or(ConnectionStatus::Disconnected)
    }

    pub fn push_feed(&self, kind: FeedKind, text: impl Into<String>) {
        let text = text.into();
        if text.trim().is_empty() {
            return;
        }
        let now = self.now_ms() / 1000;
        let ts = format!("{:02}:{:02}", (now / 60) % 60, now % 60);
        if let Ok(mut feed) = self.feed.lock() {
            // Coalesce streaming transcription deltas of the same speaker
            if let Some(last) = feed.last_mut() {
                let same_stream = matches!(
                    (&last.kind, &kind),
                    (FeedKind::AgentVoice, FeedKind::AgentVoice)
                        | (FeedKind::UserVoice, FeedKind::UserVoice)
                );
                if same_stream && last.text.len() < 1200 {
                    last.text.push_str(&text);
                    return;
                }
            }
            feed.push(FeedEntry {
                kind,
                text,
                timestamp: ts,
            });
            if feed.len() > 150 {
                let excess = feed.len() - 150;
                feed.drain(..excess);
            }
        }
    }

    pub fn add_annotation(&self, ann: Annotation) {
        if let Ok(mut list) = self.annotations.lock() {
            list.retain(|a| !a.is_expired());
            list.push(ann);
            if list.len() > 24 {
                let excess = list.len() - 24;
                list.drain(..excess);
            }
        }
    }

    pub fn clear_annotations(&self) {
        if let Ok(mut list) = self.annotations.lock() {
            list.clear();
        }
    }
}
