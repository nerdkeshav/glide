// Glide — Copyright (c) 2026 Keshav Pandey (@nerdkeshav)
// Source-available under PolyForm Strict License 1.0.0 (see ../../LICENSE)

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
mod gemini_live;
mod state;
mod ui;
mod win_capture;
mod win_hooks;
mod win_input;
mod win_overlay;

use crate::audio::AudioEngine;
use crate::config::AppConfig;
use crate::state::SharedState;
use crate::ui::GlideApp;
use eframe::egui;
use tokio::sync::mpsc;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

fn main() -> eframe::Result<()> {
    // Enable Per-Monitor V2 DPI awareness so screen capture & SendInput coordinates are exact
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let cfg = AppConfig::load();
    let initial_size = if cfg.compact_mode && !cfg.api_key.trim().is_empty() {
        [340.0, 74.0]
    } else {
        [440.0, 620.0]
    };
    let always_on_top = cfg.always_on_top;

    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
    let (audio_tx, audio_rx) = mpsc::unbounded_channel();
    let state = SharedState::new(cfg, cmd_tx, audio_tx);

    // Start native background subsystems
    win_hooks::spawn_hook_thread(state.clone());
    win_overlay::spawn_overlay_thread(state.clone());
    let _audio_engine = AudioEngine::start(state.clone());
    gemini_live::spawn_live_engine(state.clone(), cmd_rx, audio_rx);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Glide — Gemini Live Computer Use")
        .with_inner_size(initial_size)
        .with_min_inner_size([320.0, 70.0]);

    if always_on_top {
        viewport = viewport.with_always_on_top();
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Glide",
        native_options,
        Box::new(move |_cc| Ok(Box::new(GlideApp::new(state)))),
    )
}
