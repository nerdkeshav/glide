// Glide — Copyright (c) 2026 Keshav Pandey (@nerdkeshav)
// Source-available under PolyForm Strict License 1.0.0 (see ../../LICENSE)

use crate::config::{AppConfig, HotkeyChord, ThemePreset};
use crate::state::{ConnectionStatus, ControlMode, FeedKind, SharedState, UiCommand};
use eframe::egui;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveView {
    Main,
    SettingsAppearance,
    SettingsControls,
    SettingsLive,
}

struct Palette {
    bg: egui::Color32,
    surface: egui::Color32,
    surface_alt: egui::Color32,
    border: egui::Color32,
    ink: egui::Color32,
    muted: egui::Color32,
    accent: egui::Color32,
    ok: egui::Color32,
    warn: egui::Color32,
    is_dark: bool,
}

impl Palette {
    fn from_config(cfg: &AppConfig) -> Self {
        let [ar, ag, ab] = cfg.accent_rgb;
        let accent = egui::Color32::from_rgb(ar, ag, ab);
        match cfg.theme {
            ThemePreset::PaperLight => Self {
                bg: egui::Color32::from_rgb(247, 245, 240),
                surface: egui::Color32::from_rgb(255, 255, 255),
                surface_alt: egui::Color32::from_rgb(239, 235, 227),
                border: egui::Color32::from_rgb(225, 220, 210),
                ink: egui::Color32::from_rgb(31, 30, 28),
                muted: egui::Color32::from_rgb(112, 108, 100),
                accent,
                ok: egui::Color32::from_rgb(46, 133, 85),
                warn: egui::Color32::from_rgb(196, 118, 32),
                is_dark: false,
            },
            ThemePreset::WarmSlate => Self {
                bg: egui::Color32::from_rgb(27, 28, 30),
                surface: egui::Color32::from_rgb(36, 38, 41),
                surface_alt: egui::Color32::from_rgb(45, 48, 52),
                border: egui::Color32::from_rgb(60, 64, 70),
                ink: egui::Color32::from_rgb(239, 236, 230),
                muted: egui::Color32::from_rgb(154, 152, 147),
                accent,
                ok: egui::Color32::from_rgb(82, 196, 132),
                warn: egui::Color32::from_rgb(235, 168, 72),
                is_dark: true,
            },
            ThemePreset::SageStudio => Self {
                bg: egui::Color32::from_rgb(241, 244, 240),
                surface: egui::Color32::from_rgb(250, 252, 249),
                surface_alt: egui::Color32::from_rgb(229, 236, 229),
                border: egui::Color32::from_rgb(211, 221, 212),
                ink: egui::Color32::from_rgb(30, 42, 34),
                muted: egui::Color32::from_rgb(98, 114, 103),
                accent,
                ok: egui::Color32::from_rgb(44, 134, 88),
                warn: egui::Color32::from_rgb(186, 122, 38),
                is_dark: false,
            },
            ThemePreset::NordicMist => Self {
                bg: egui::Color32::from_rgb(243, 245, 248),
                surface: egui::Color32::from_rgb(255, 255, 255),
                surface_alt: egui::Color32::from_rgb(232, 237, 244),
                border: egui::Color32::from_rgb(216, 223, 234),
                ink: egui::Color32::from_rgb(27, 36, 48),
                muted: egui::Color32::from_rgb(102, 114, 130),
                accent,
                ok: egui::Color32::from_rgb(38, 138, 92),
                warn: egui::Color32::from_rgb(198, 124, 34),
                is_dark: false,
            },
        }
    }
}

const ACCENT_SWATCHES: &[(&str, [u8; 3])] = &[
    ("Terracotta", [217, 93, 57]),
    ("Sage", [58, 125, 92]),
    ("Cobalt", [47, 111, 237]),
    ("Amber", [224, 146, 48]),
    ("Plum", [148, 72, 118]),
    ("Ink", [52, 58, 66]),
];

const MODEL_PRESETS: &[(&str, &str)] = &[
    ("gemini-live-1", "Gemini Live 1 (Recommended)"),
    ("gemini-4-live", "Gemini 4 Live"),
    ("gemini-2.5-flash-native-audio-preview-12-2025", "Gemini 2.5 Flash Live"),
];

const VOICES: &[&str] = &["Puck", "Charon", "Kore", "Fenrir", "Aoede"];

pub struct GlideApp {
    state: Arc<SharedState>,
    view: ActiveView,
    prompt_input: String,
    api_key_draft: String,
    show_api_key: bool,
    last_always_on_top: bool,
    last_compact: bool,
}

impl GlideApp {
    pub fn new(state: Arc<SharedState>) -> Self {
        let (api_key, always_on_top, compact) = state
            .config
            .read()
            .map(|c| (c.api_key.clone(), c.always_on_top, c.compact_mode))
            .unwrap_or_default();

        Self {
            state,
            view: ActiveView::Main,
            prompt_input: String::new(),
            api_key_draft: api_key,
            show_api_key: false,
            last_always_on_top: always_on_top,
            last_compact: compact,
        }
    }

    fn apply_theme(&self, ctx: &egui::Context, pal: &Palette, font_scale: f32) {
        let mut visuals = if pal.is_dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };

        visuals.panel_fill = pal.bg;
        visuals.window_fill = pal.bg;
        visuals.extreme_bg_color = pal.surface;
        visuals.faint_bg_color = pal.surface_alt;
        visuals.override_text_color = Some(pal.ink);

        visuals.widgets.noninteractive.bg_fill = pal.surface;
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, pal.border);
        visuals.widgets.noninteractive.rounding = egui::Rounding::same(10.0);

        visuals.widgets.inactive.bg_fill = pal.surface_alt;
        visuals.widgets.inactive.weak_bg_fill = pal.surface_alt;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, pal.border);
        visuals.widgets.inactive.rounding = egui::Rounding::same(9.0);

        visuals.widgets.hovered.bg_fill = pal.surface;
        visuals.widgets.hovered.weak_bg_fill = pal.surface;
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.2, pal.accent);
        visuals.widgets.hovered.rounding = egui::Rounding::same(9.0);

        visuals.widgets.active.bg_fill = pal.accent;
        visuals.widgets.active.weak_bg_fill = pal.accent;
        visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5, egui::Color32::WHITE);
        visuals.widgets.active.rounding = egui::Rounding::same(9.0);

        visuals.selection.bg_fill = pal.accent.linear_multiply(0.25);
        visuals.selection.stroke = egui::Stroke::new(1.0, pal.accent);

        ctx.set_visuals(visuals);
        ctx.set_pixels_per_point(ctx.native_pixels_per_point().unwrap_or(1.0) * font_scale.clamp(0.85, 1.25));
    }

    fn send_prompt(&mut self) {
        let trimmed = self.prompt_input.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.prompt_input.clear();
        self.state.push_feed(FeedKind::UserText, trimmed.clone());
        if self.state.mode() == ControlMode::Paused {
            self.state
                .set_mode(ControlMode::Active, "Hands-Free live — executing your request");
        }
        let _ = self.state.cmd_tx.send(UiCommand::SendText(trimmed));
    }

    fn render_onboarding(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.vertical_centered(|ui| {
            ui.add_space(36.0);
            // Warm tactile emblem
            let (rect, _) = ui.allocate_exact_size(egui::vec2(52.0, 52.0), egui::Sense::hover());
            ui.painter().circle_filled(rect.center(), 24.0, pal.accent);
            ui.painter().circle_stroke(
                rect.center(),
                12.0,
                egui::Stroke::new(2.5, egui::Color32::WHITE),
            );
            ui.add_space(14.0);

            ui.label(
                egui::RichText::new("Welcome to Glide")
                    .size(22.0)
                    .strong()
                    .color(pal.ink),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Real-time voice & vision computer-use powered by Gemini Live.")
                    .size(13.0)
                    .color(pal.muted),
            );
            ui.add_space(22.0);
        });

        egui::Frame::none()
            .fill(pal.surface)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .rounding(egui::Rounding::same(14.0))
            .inner_margin(egui::Margin::same(18.0))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Gemini API Key")
                        .size(13.0)
                        .strong()
                        .color(pal.ink),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Stored locally beside Glide.exe in glide_config.json (never shared elsewhere).")
                        .size(11.5)
                        .color(pal.muted),
                );
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    let edit = egui::TextEdit::singleline(&mut self.api_key_draft)
                        .password(!self.show_api_key)
                        .hint_text("AIzaSy...")
                        .desired_width(ui.available_width() - 62.0);
                    let resp = ui.add(edit);
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.save_onboarding_key();
                    }
                    if ui
                        .button(if self.show_api_key { "Hide" } else { "Show" })
                        .clicked()
                    {
                        self.show_api_key = !self.show_api_key;
                    }
                });

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let save_btn = egui::Button::new(
                        egui::RichText::new("Save & Launch")
                            .color(egui::Color32::WHITE)
                            .strong(),
                    )
                    .fill(pal.accent)
                    .rounding(egui::Rounding::same(9.0))
                    .min_size(egui::vec2(128.0, 34.0));

                    if ui.add_enabled(!self.api_key_draft.trim().is_empty(), save_btn).clicked() {
                        self.save_onboarding_key();
                    }
                    ui.add_space(8.0);
                    ui.hyperlink_to(
                        egui::RichText::new("Get a free key at AI Studio ↗")
                            .size(12.0)
                            .color(pal.accent),
                        "https://aistudio.google.com/apikey",
                    );
                });
            });

        ui.add_space(18.0);
        egui::Frame::none()
            .fill(pal.surface_alt)
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(egui::Margin::same(14.0))
            .show(ui, |ui| {
                ui.label(egui::RichText::new("How controls work").size(12.5).strong().color(pal.ink));
                ui.add_space(6.0);
                ui.label(egui::RichText::new("• Hold Ctrl + Shift  →  Talk live while holding; release to pause").size(12.0).color(pal.muted));
                ui.label(egui::RichText::new("• Press Ctrl + Alt   →  Resume hands-free; sit back & dictate").size(12.0).color(pal.muted));
                ui.label(egui::RichText::new("• Touch mouse/keys   →  Instant pause — you immediately take back control").size(12.0).color(pal.muted));
            });
    }

    fn save_onboarding_key(&mut self) {
        let key = self.api_key_draft.trim().to_string();
        if key.is_empty() {
            return;
        }
        if let Ok(mut cfg) = self.state.config.write() {
            cfg.api_key = key;
            cfg.save();
        }
        self.state.push_feed(
            FeedKind::SystemNote,
            "API key saved. Press Ctrl+Alt for hands-free mode, or hold Ctrl+Shift to talk.",
        );
    }

    fn render_compact_pill(&mut self, ui: &mut egui::Ui, pal: &Palette, cfg: &AppConfig) {
        let mode = self.state.mode();
        let conn = self.state.connection_status();
        let dot_color = match mode {
            ControlMode::Active => pal.accent,
            ControlMode::PushToTalk => pal.ok,
            ControlMode::Paused => pal.muted,
        };

        egui::Frame::none()
            .fill(pal.surface)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .rounding(egui::Rounding::same(14.0))
            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 5.0, dot_color);

                    let label = match mode {
                        ControlMode::Active => "Hands-Free",
                        ControlMode::PushToTalk => "Listening...",
                        ControlMode::Paused => "Paused",
                    };
                    ui.label(egui::RichText::new(label).strong().size(13.0).color(pal.ink));

                    // Subtle mic meter bar
                    let rms = (self.state.mic_rms() * 4.5).clamp(0.0, 1.0);
                    let (mrect, _) = ui.allocate_exact_size(egui::vec2(44.0, 6.0), egui::Sense::hover());
                    ui.painter().rect_filled(mrect, 3.0, pal.surface_alt);
                    let fill_w = mrect.width() * rms;
                    if fill_w > 1.0 {
                        let filled = egui::Rect::from_min_size(mrect.min, egui::vec2(fill_w, mrect.height()));
                        ui.painter().rect_filled(filled, 3.0, dot_color);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Expand").clicked() {
                            if let Ok(mut c) = self.state.config.write() {
                                c.compact_mode = false;
                                c.save();
                            }
                        }

                        let toggle_text = if mode.is_live() { "Pause" } else { "Resume" };
                        let btn = egui::Button::new(
                            egui::RichText::new(toggle_text)
                                .color(if mode.is_live() { pal.ink } else { egui::Color32::WHITE })
                                .size(12.0),
                        )
                        .fill(if mode.is_live() { pal.surface_alt } else { pal.accent });

                        if ui.add(btn).clicked() {
                            if mode.is_live() {
                                self.state.set_mode(ControlMode::Paused, "Paused manually");
                            } else {
                                self.state.set_mode(ControlMode::Active, "Hands-Free live");
                            }
                        }
                    });
                });

                ui.add_space(4.0);
                let sub = match conn {
                    ConnectionStatus::Connected => format!(
                        "{} talk · {} resume · touch mouse to pause",
                        cfg.ptt_hotkey.label(),
                        cfg.resume_hotkey.label()
                    ),
                    ConnectionStatus::Connecting => "Connecting to Gemini Live...".into(),
                    ConnectionStatus::Reconnecting(r) => format!("Reconnecting ({})...", r),
                    ConnectionStatus::Error(e) => e,
                    ConnectionStatus::Disconnected => format!(
                        "Standby · {} resume · {} hold-to-talk",
                        cfg.resume_hotkey.label(),
                        cfg.ptt_hotkey.label()
                    ),
                };
                ui.label(egui::RichText::new(sub).size(11.0).color(pal.muted));
            });
    }

    fn render_header(&mut self, ui: &mut egui::Ui, pal: &Palette, cfg: &AppConfig) {
        let mode = self.state.mode();
        let conn = self.state.connection_status();

        ui.horizontal(|ui| {
            // App wordmark + live orb
            let dot_color = match mode {
                ControlMode::Active => pal.accent,
                ControlMode::PushToTalk => pal.ok,
                ControlMode::Paused => pal.muted,
            };
            let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
            ui.painter().circle_filled(rect.center(), 5.5, dot_color);

            ui.label(egui::RichText::new("Glide").size(16.0).strong().color(pal.ink));

            // Connection pill
            let (conn_txt, conn_col) = match &conn {
                ConnectionStatus::Connected => ("Live", pal.ok),
                ConnectionStatus::Connecting => ("Connecting…", pal.warn),
                ConnectionStatus::Reconnecting(_) => ("Reconnecting…", pal.warn),
                ConnectionStatus::Error(_) => ("Error", egui::Color32::from_rgb(200, 62, 54)),
                ConnectionStatus::Disconnected => ("Standby", pal.muted),
            };
            egui::Frame::none()
                .fill(pal.surface_alt)
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(7.0, 2.0))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(conn_txt).size(11.0).color(conn_col));
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let in_settings = self.view != ActiveView::Main;
                if ui
                    .selectable_label(in_settings, if in_settings { "← Back" } else { "Settings" })
                    .clicked()
                {
                    self.view = if in_settings {
                        ActiveView::Main
                    } else {
                        ActiveView::SettingsAppearance
                    };
                }

                if ui.button("Pill").on_hover_text("Switch to compact floating pill").clicked() {
                    if let Ok(mut c) = self.state.config.write() {
                        c.compact_mode = true;
                        c.save();
                    }
                }

                let mic_lbl = if cfg.mic_enabled { "Mic On" } else { "Mic Off" };
                if ui.selectable_label(cfg.mic_enabled, mic_lbl).clicked() {
                    if let Ok(mut c) = self.state.config.write() {
                        c.mic_enabled = !c.mic_enabled;
                        c.save();
                    }
                }

                let spk_lbl = if cfg.speaker_enabled { "Audio On" } else { "Muted" };
                if ui.selectable_label(cfg.speaker_enabled, spk_lbl).clicked() {
                    if let Ok(mut c) = self.state.config.write() {
                        c.speaker_enabled = !c.speaker_enabled;
                        c.save();
                    }
                }
            });
        });
    }

    fn render_control_banner(&mut self, ui: &mut egui::Ui, pal: &Palette, cfg: &AppConfig) {
        let mode = self.state.mode();
        let reason = self
            .state
            .pause_reason
            .read()
            .map(|r| r.clone())
            .unwrap_or_default();

        let (mode_title, pill_color) = match mode {
            ControlMode::Active => ("Hands-Free Live", pal.accent),
            ControlMode::PushToTalk => ("Hold-to-Talk Active", pal.ok),
            ControlMode::Paused => ("Paused · You have control", pal.muted),
        };

        egui::Frame::none()
            .fill(pal.surface)
            .stroke(egui::Stroke::new(
                if mode.is_live() { 1.5 } else { 1.0 },
                if mode.is_live() { pill_color } else { pal.border },
            ))
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(mode_title).size(13.5).strong().color(pal.ink));
                        ui.label(egui::RichText::new(reason).size(11.5).color(pal.muted));
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn_text = if mode.is_live() { "Pause" } else { "Resume" };
                        let btn = egui::Button::new(
                            egui::RichText::new(btn_text)
                                .strong()
                                .color(if mode.is_live() { pal.ink } else { egui::Color32::WHITE }),
                        )
                        .fill(if mode.is_live() { pal.surface_alt } else { pal.accent })
                        .min_size(egui::vec2(82.0, 30.0));

                        if ui.add(btn).clicked() {
                            if mode.is_live() {
                                self.state.set_mode(ControlMode::Paused, "Paused manually — you have control");
                            } else {
                                self.state.set_mode(
                                    ControlMode::Active,
                                    "Hands-Free live — sit back & speak (touch keyboard/mouse to pause)",
                                );
                            }
                        }
                    });
                });

                ui.add_space(8.0);
                // Live mic energy bar + keycap hints
                let rms = (self.state.mic_rms() * 4.5).clamp(0.0, 1.0);
                let (bar_rect, _) =
                    ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
                ui.painter().rect_filled(bar_rect, 2.0, pal.surface_alt);
                if rms > 0.01 {
                    let filled = egui::Rect::from_min_size(
                        bar_rect.min,
                        egui::vec2(bar_rect.width() * rms, bar_rect.height()),
                    );
                    ui.painter().rect_filled(filled, 2.0, pill_color);
                }

                ui.add_space(7.0);
                ui.horizontal_wrapped(|ui| {
                    let hint = format!(
                        "Hold {} to talk  ·  Press {} hands-free  ·  Touch mouse/keys to pause",
                        cfg.ptt_hotkey.label(),
                        cfg.resume_hotkey.label()
                    );
                    ui.label(egui::RichText::new(hint).size(11.0).color(pal.muted));
                });
            });

        if let ConnectionStatus::Error(err) = self.state.connection_status() {
            ui.add_space(6.0);
            egui::Frame::none()
                .fill(egui::Color32::from_rgba_unmultiplied(200, 62, 54, 24))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(200, 62, 54)))
                .rounding(egui::Rounding::same(9.0))
                .inner_margin(egui::Margin::same(9.0))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(err)
                            .size(11.5)
                            .color(egui::Color32::from_rgb(200, 62, 54)),
                    );
                });
        }
    }

    fn render_feed(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let entries = self
            .state
            .feed
            .lock()
            .map(|f| f.clone())
            .unwrap_or_default();

        let feed_h = (ui.available_height() - 56.0).max(120.0);
        egui::ScrollArea::vertical()
            .max_height(feed_h)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if entries.is_empty() {
                    ui.add_space(28.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("Ready when you are.")
                                .size(14.5)
                                .strong()
                                .color(pal.ink),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("Hold Ctrl + Shift to speak, press Ctrl + Alt to sit back hands-free,\nor type a multi-step task below.")
                                .size(12.0)
                                .color(pal.muted),
                        );
                    });
                }

                for entry in &entries {
                    match &entry.kind {
                        FeedKind::UserVoice | FeedKind::UserText => {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                egui::Frame::none()
                                    .fill(pal.surface_alt)
                                    .rounding(egui::Rounding::same(11.0))
                                    .inner_margin(egui::Margin::symmetric(11.0, 8.0))
                                    .show(ui, |ui| {
                                        ui.set_max_width(ui.available_width() * 0.84);
                                        ui.label(egui::RichText::new(&entry.text).size(12.5).color(pal.ink));
                                    });
                            });
                        }
                        FeedKind::AgentVoice => {
                            egui::Frame::none()
                                .fill(pal.surface)
                                .stroke(egui::Stroke::new(1.0, pal.border))
                                .rounding(egui::Rounding::same(11.0))
                                .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new(&entry.text).size(12.5).color(pal.ink));
                                });
                        }
                        FeedKind::ActionChip { tool, detail } => {
                            ui.horizontal(|ui| {
                                egui::Frame::none()
                                    .fill(pal.accent.linear_multiply(0.14))
                                    .rounding(egui::Rounding::same(7.0))
                                    .inner_margin(egui::Margin::symmetric(7.0, 3.0))
                                    .show(ui, |ui| {
                                        ui.label(egui::RichText::new(tool).size(11.0).strong().color(pal.accent));
                                    });
                                ui.label(egui::RichText::new(detail).size(11.5).color(pal.muted));
                            });
                        }
                        FeedKind::AnalysisReport { title, body } => {
                            egui::Frame::none()
                                .fill(pal.surface)
                                .stroke(egui::Stroke::new(1.2, pal.accent))
                                .rounding(egui::Rounding::same(12.0))
                                .inner_margin(egui::Margin::same(12.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(title).size(13.5).strong().color(pal.ink));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui.small_button("Copy").clicked() {
                                                ui.output_mut(|o| o.copied_text = format!("{}\n\n{}", title, body));
                                            }
                                        });
                                    });
                                    ui.add_space(5.0);
                                    ui.label(egui::RichText::new(body).size(12.0).color(pal.ink));
                                });
                        }
                        FeedKind::SystemNote => {
                            ui.label(
                                egui::RichText::new(format!("{}  {}", entry.timestamp, entry.text))
                                    .size(11.0)
                                    .color(pal.muted),
                            );
                        }
                    }
                    ui.add_space(7.0);
                }
            });
    }

    fn render_prompt_bar(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.add_space(6.0);
        egui::Frame::none()
            .fill(pal.surface)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(egui::Margin::symmetric(10.0, 7.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let edit = egui::TextEdit::singleline(&mut self.prompt_input)
                        .frame(false)
                        .hint_text("Type a task (e.g. Open Instagram & analyze my LinkedIn profile)…")
                        .desired_width(ui.available_width() - 68.0);
                    let resp = ui.add(edit);
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.send_prompt();
                        resp.request_focus();
                    }

                    let send_btn = egui::Button::new(
                        egui::RichText::new("Send").color(egui::Color32::WHITE).strong(),
                    )
                    .fill(pal.accent)
                    .rounding(egui::Rounding::same(8.0))
                    .min_size(egui::vec2(56.0, 26.0));
                    if ui.add_enabled(!self.prompt_input.trim().is_empty(), send_btn).clicked() {
                        self.send_prompt();
                    }
                });
            });
    }

    fn render_settings(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.view, ActiveView::SettingsAppearance, "Appearance");
            ui.selectable_value(&mut self.view, ActiveView::SettingsControls, "Controls & Keys");
            ui.selectable_value(&mut self.view, ActiveView::SettingsLive, "Gemini Live");
        });
        ui.add_space(10.0);

        let mut changed = false;
        let mut needs_reconnect = false;

        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Ok(mut cfg) = self.state.config.write() {
                match self.view {
                    ActiveView::SettingsAppearance => {
                        egui::Frame::none()
                            .fill(pal.surface)
                            .stroke(egui::Stroke::new(1.0, pal.border))
                            .rounding(egui::Rounding::same(12.0))
                            .inner_margin(egui::Margin::same(14.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("Theme").strong().size(13.0));
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    for preset in ThemePreset::ALL {
                                        if ui.selectable_label(cfg.theme == preset, preset.label()).clicked() {
                                            cfg.theme = preset;
                                            cfg.accent_rgb = preset.default_accent();
                                            changed = true;
                                        }
                                    }
                                });

                                ui.add_space(14.0);
                                ui.label(egui::RichText::new("Accent Color").strong().size(13.0));
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    for (name, rgb) in ACCENT_SWATCHES {
                                        let c = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                        let selected = cfg.accent_rgb == *rgb;
                                        let btn = egui::Button::new(
                                            egui::RichText::new(*name)
                                                .size(11.5)
                                                .color(egui::Color32::WHITE),
                                        )
                                        .fill(c)
                                        .stroke(egui::Stroke::new(
                                            if selected { 2.0 } else { 0.0 },
                                            pal.ink,
                                        ));
                                        if ui.add(btn).clicked() {
                                            cfg.accent_rgb = *rgb;
                                            changed = true;
                                        }
                                    }
                                });

                                ui.add_space(14.0);
                                if ui.checkbox(&mut cfg.always_on_top, "Keep Glide floating above other windows").changed() {
                                    changed = true;
                                }
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ui.label("Text & UI scale");
                                    if ui.add(egui::Slider::new(&mut cfg.font_scale, 0.85..=1.25).fixed_decimals(2)).changed() {
                                        changed = true;
                                    }
                                });
                            });
                    }

                    ActiveView::SettingsControls => {
                        egui::Frame::none()
                            .fill(pal.surface)
                            .stroke(egui::Stroke::new(1.0, pal.border))
                            .rounding(egui::Rounding::same(12.0))
                            .inner_margin(egui::Margin::same(14.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("Shortcut Keys").strong().size(13.0));
                                ui.add_space(8.0);

                                ui.horizontal(|ui| {
                                    ui.label("Hold-to-Talk (hold to converse, release to pause):");
                                    egui::ComboBox::from_id_salt("ptt_key")
                                        .selected_text(cfg.ptt_hotkey.label())
                                        .show_ui(ui, |ui| {
                                            for k in HotkeyChord::ALL {
                                                if ui.selectable_value(&mut cfg.ptt_hotkey, k, k.label()).changed() {
                                                    changed = true;
                                                }
                                            }
                                        });
                                });

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label("Resume Hands-Free (press when paused):");
                                    egui::ComboBox::from_id_salt("resume_key")
                                        .selected_text(cfg.resume_hotkey.label())
                                        .show_ui(ui, |ui| {
                                            for k in HotkeyChord::ALL {
                                                if ui.selectable_value(&mut cfg.resume_hotkey, k, k.label()).changed() {
                                                    changed = true;
                                                }
                                            }
                                        });
                                });

                                ui.add_space(12.0);
                                if ui.checkbox(&mut cfg.auto_pause_on_human_input, "Auto-pause when I touch my keyboard or mouse").changed() {
                                    changed = true;
                                }
                                ui.horizontal(|ui| {
                                    ui.label("Mouse takeover sensitivity (px)");
                                    if ui.add(egui::Slider::new(&mut cfg.mouse_interrupt_deadzone_px, 4..=45)).changed() {
                                        changed = true;
                                    }
                                });

                                ui.add_space(12.0);
                                ui.label(egui::RichText::new("On-Screen Annotations").strong().size(13.0));
                                ui.add_space(4.0);
                                if ui.checkbox(&mut cfg.annotations_enabled, "Show click-through visual highlights on screen").changed() {
                                    changed = true;
                                }
                                if ui.checkbox(&mut cfg.show_click_ripples, "Show subtle ripple where Glide clicks").changed() {
                                    changed = true;
                                }
                                ui.horizontal(|ui| {
                                    ui.label("Annotation duration (sec)");
                                    if ui.add(egui::Slider::new(&mut cfg.default_annotation_secs, 1.5..=12.0).fixed_decimals(1)).changed() {
                                        changed = true;
                                    }
                                });
                                if ui.button("Clear active annotations").clicked() {
                                    let _ = self.state.cmd_tx.send(UiCommand::ClearAnnotations);
                                }
                            });
                    }

                    ActiveView::SettingsLive => {
                        egui::Frame::none()
                            .fill(pal.surface)
                            .stroke(egui::Stroke::new(1.0, pal.border))
                            .rounding(egui::Rounding::same(12.0))
                            .inner_margin(egui::Margin::same(14.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("Gemini API Key").strong().size(13.0));
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    let edit = egui::TextEdit::singleline(&mut cfg.api_key)
                                        .password(!self.show_api_key)
                                        .desired_width(ui.available_width() - 60.0);
                                    if ui.add(edit).changed() {
                                        changed = true;
                                    }
                                    if ui.button(if self.show_api_key { "Hide" } else { "Show" }).clicked() {
                                        self.show_api_key = !self.show_api_key;
                                    }
                                });

                                ui.add_space(12.0);
                                ui.label(egui::RichText::new("Model").strong().size(13.0));
                                ui.horizontal_wrapped(|ui| {
                                    for (id, label) in MODEL_PRESETS {
                                        if ui.selectable_label(cfg.model == *id, *label).clicked() {
                                            cfg.model = (*id).to_string();
                                            changed = true;
                                            needs_reconnect = true;
                                        }
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Custom model ID:");
                                    if ui.text_edit_singleline(&mut cfg.model).changed() {
                                        changed = true;
                                    }
                                });

                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    ui.label("Voice:");
                                    egui::ComboBox::from_id_salt("voice_sel")
                                        .selected_text(&cfg.voice_name)
                                        .show_ui(ui, |ui| {
                                            for v in VOICES {
                                                if ui.selectable_value(&mut cfg.voice_name, (*v).to_string(), *v).changed() {
                                                    changed = true;
                                                    needs_reconnect = true;
                                                }
                                            }
                                        });
                                });

                                ui.add_space(12.0);
                                ui.label(egui::RichText::new("Live Video Stream").strong().size(13.0));
                                ui.horizontal(|ui| {
                                    ui.label("Video token cadence (FPS)");
                                    if ui.add(egui::Slider::new(&mut cfg.video_fps, 0.5..=2.0).fixed_decimals(1)).changed() {
                                        changed = true;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Max frame width (px)");
                                    for w in [960u32, 1280, 1536] {
                                        if ui.selectable_label(cfg.video_max_width == w, format!("{}p", w)).clicked() {
                                            cfg.video_max_width = w;
                                            changed = true;
                                        }
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("JPEG quality");
                                    if ui.add(egui::Slider::new(&mut cfg.video_jpeg_quality, 45..=90)).changed() {
                                        changed = true;
                                    }
                                });

                                ui.add_space(12.0);
                                if ui.button("Apply & Reconnect Live Session").clicked() {
                                    cfg.save();
                                    needs_reconnect = true;
                                }
                            });
                    }

                    ActiveView::Main => {}
                }

                if changed {
                    cfg.save();
                }
            }
        });

        if needs_reconnect {
            let _ = self.state.cmd_tx.send(UiCommand::Reconnect);
        }
    }
}

impl eframe::App for GlideApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let cfg = self
            .state
            .config
            .read()
            .map(|c| c.clone())
            .unwrap_or_default();

        // Sync window always-on-top & compact pill size dynamically
        if cfg.always_on_top != self.last_always_on_top {
            self.last_always_on_top = cfg.always_on_top;
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if cfg.always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            }));
        }
        if cfg.compact_mode != self.last_compact {
            self.last_compact = cfg.compact_mode;
            let size = if cfg.compact_mode {
                egui::vec2(340.0, 74.0)
            } else {
                egui::vec2(440.0, 620.0)
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }

        let pal = Palette::from_config(&cfg);
        self.apply_theme(ctx, &pal, cfg.font_scale);

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.bg).inner_margin(egui::Margin::same(12.0)))
            .show(ctx, |ui| {
                if cfg.api_key.trim().is_empty() {
                    self.render_onboarding(ui, &pal);
                } else if cfg.compact_mode {
                    self.render_compact_pill(ui, &pal, &cfg);
                } else {
                    self.render_header(ui, &pal, &cfg);
                    ui.add_space(10.0);
                    if self.view == ActiveView::Main {
                        self.render_control_banner(ui, &pal, &cfg);
                        ui.add_space(10.0);
                        self.render_feed(ui, &pal);
                        self.render_prompt_bar(ui, &pal);
                    } else {
                        self.render_settings(ui, &pal);
                    }
                }
            });

        // Smooth 20Hz repaint when live (for mic bar / transcripts), 5Hz when paused
        let repaint_ms = if self.state.mode().is_live() { 50 } else { 200 };
        ctx.request_repaint_after(std::time::Duration::from_millis(repaint_ms));
    }
}
