// Glide — Copyright (c) 2026 Keshav Pandey (@nerdkeshav)
// Source-available under PolyForm Strict License 1.0.0 (see ../../LICENSE)

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    PaperLight,
    WarmSlate,
    SageStudio,
    NordicMist,
}

impl ThemePreset {
    pub const ALL: [ThemePreset; 4] = [
        ThemePreset::PaperLight,
        ThemePreset::WarmSlate,
        ThemePreset::SageStudio,
        ThemePreset::NordicMist,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            ThemePreset::PaperLight => "Paper Light",
            ThemePreset::WarmSlate => "Warm Slate",
            ThemePreset::SageStudio => "Sage Studio",
            ThemePreset::NordicMist => "Nordic Mist",
        }
    }

    pub fn default_accent(&self) -> [u8; 3] {
        match self {
            ThemePreset::PaperLight => [217, 93, 57],   // Terracotta
            ThemePreset::WarmSlate => [230, 159, 69],   // Warm Amber
            ThemePreset::SageStudio => [58, 125, 92],   // Botanical Sage
            ThemePreset::NordicMist => [47, 111, 237],  // Nordic Cobalt
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HotkeyChord {
    CtrlShift,
    CtrlAlt,
    AltShift,
    RightAlt,
    F8,
    F9,
}

impl HotkeyChord {
    pub const ALL: [HotkeyChord; 6] = [
        HotkeyChord::CtrlShift,
        HotkeyChord::CtrlAlt,
        HotkeyChord::AltShift,
        HotkeyChord::RightAlt,
        HotkeyChord::F8,
        HotkeyChord::F9,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            HotkeyChord::CtrlShift => "Ctrl + Shift",
            HotkeyChord::CtrlAlt => "Ctrl + Alt",
            HotkeyChord::AltShift => "Alt + Shift",
            HotkeyChord::RightAlt => "Right Alt",
            HotkeyChord::F8 => "F8",
            HotkeyChord::F9 => "F9",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub api_key: String,
    pub model: String,
    pub voice_name: String,

    // Live streaming parameters
    pub video_fps: f32,
    pub video_max_width: u32,
    pub video_jpeg_quality: u8,
    pub mic_enabled: bool,
    pub speaker_enabled: bool,

    // Control & interruption behavior
    pub ptt_hotkey: HotkeyChord,
    pub resume_hotkey: HotkeyChord,
    pub auto_pause_on_human_input: bool,
    pub mouse_interrupt_deadzone_px: i32,

    // On-screen annotations
    pub annotations_enabled: bool,
    pub default_annotation_secs: f32,
    pub show_click_ripples: bool,

    // Appearance & window customization
    pub theme: ThemePreset,
    pub accent_rgb: [u8; 3],
    pub always_on_top: bool,
    pub compact_mode: bool,
    pub window_opacity: f32,
    pub font_scale: f32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            model: "gemini-live-1".to_string(),
            voice_name: "Puck".to_string(),

            video_fps: 1.0,
            video_max_width: 1280,
            video_jpeg_quality: 72,
            mic_enabled: true,
            speaker_enabled: true,

            ptt_hotkey: HotkeyChord::CtrlShift,
            resume_hotkey: HotkeyChord::CtrlAlt,
            auto_pause_on_human_input: true,
            mouse_interrupt_deadzone_px: 14,

            annotations_enabled: true,
            default_annotation_secs: 4.5,
            show_click_ripples: true,

            theme: ThemePreset::PaperLight,
            accent_rgb: ThemePreset::PaperLight.default_accent(),
            always_on_top: true,
            compact_mode: false,
            window_opacity: 0.98,
            font_scale: 1.0,
        }
    }
}

impl AppConfig {
    /// Portable config path: stored right beside the executable (`glide_config.json`),
    /// falling back to `%APPDATA%\Glide\glide_config.json` only if the exe folder isn't writable.
    pub fn config_path() -> PathBuf {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let portable = dir.join("glide_config.json");
                if portable.exists() || Self::dir_writable(dir) {
                    return portable;
                }
            }
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            let dir = PathBuf::from(appdata).join("Glide");
            let _ = std::fs::create_dir_all(&dir);
            return dir.join("glide_config.json");
        }
        PathBuf::from("glide_config.json")
    }

    fn dir_writable(dir: &std::path::Path) -> bool {
        let probe = dir.join(".glide_write_probe");
        match std::fs::write(&probe, b"ok") {
            Ok(_) => {
                let _ = std::fs::remove_file(&probe);
                true
            }
            Err(_) => false,
        }
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}
