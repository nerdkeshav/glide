// Glide — Copyright (c) 2026 Keshav Pandey (@nerdkeshav)
// Source-available under PolyForm Strict License 1.0.0 (see ../../LICENSE)

//! Global low-level Win32 keyboard & mouse hooks for zero-latency human takeover,
//! Hold-to-Talk (Ctrl+Shift), and Hands-Free Resume (Ctrl+Alt).

use crate::config::HotkeyChord;
use crate::state::{ControlMode, FeedKind, SharedState};
use crate::win_input::AGENT_EXTRA_INFO;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, OnceLock};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static GLOBAL_STATE: OnceLock<Arc<SharedState>> = OnceLock::new();

static CTRL_DOWN: AtomicBool = AtomicBool::new(false);
static SHIFT_DOWN: AtomicBool = AtomicBool::new(false);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);
static RALT_DOWN: AtomicBool = AtomicBool::new(false);
static F8_DOWN: AtomicBool = AtomicBool::new(false);
static F9_DOWN: AtomicBool = AtomicBool::new(false);

static LAST_MOUSE_X: AtomicI32 = AtomicI32::new(i32::MIN);
static LAST_MOUSE_Y: AtomicI32 = AtomicI32::new(i32::MIN);

const LLKHF_INJECTED_FLAG: u32 = 0x0000_0010;
const LLMHF_INJECTED_FLAG: u32 = 0x0000_0001;

fn chord_is_down(chord: HotkeyChord) -> bool {
    match chord {
        HotkeyChord::CtrlShift => CTRL_DOWN.load(Ordering::Relaxed) && SHIFT_DOWN.load(Ordering::Relaxed),
        HotkeyChord::CtrlAlt => CTRL_DOWN.load(Ordering::Relaxed) && ALT_DOWN.load(Ordering::Relaxed),
        HotkeyChord::AltShift => ALT_DOWN.load(Ordering::Relaxed) && SHIFT_DOWN.load(Ordering::Relaxed),
        HotkeyChord::RightAlt => RALT_DOWN.load(Ordering::Relaxed),
        HotkeyChord::F8 => F8_DOWN.load(Ordering::Relaxed),
        HotkeyChord::F9 => F9_DOWN.load(Ordering::Relaxed),
    }
}

fn vk_belongs_to_chord(vk: u16, chord: HotkeyChord) -> bool {
    match chord {
        HotkeyChord::CtrlShift => matches!(vk, VK_LCONTROL | VK_RCONTROL | VK_CONTROL | VK_LSHIFT | VK_RSHIFT | VK_SHIFT),
        HotkeyChord::CtrlAlt => matches!(vk, VK_LCONTROL | VK_RCONTROL | VK_CONTROL | VK_LMENU | VK_RMENU | VK_MENU),
        HotkeyChord::AltShift => matches!(vk, VK_LMENU | VK_RMENU | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_SHIFT),
        HotkeyChord::RightAlt => vk == VK_RMENU,
        HotkeyChord::F8 => vk == VK_F8,
        HotkeyChord::F9 => vk == VK_F9,
    }
}

fn update_key_state(vk: u16, is_down: bool) {
    match vk {
        VK_LCONTROL | VK_RCONTROL | VK_CONTROL => CTRL_DOWN.store(is_down, Ordering::Relaxed),
        VK_LSHIFT | VK_RSHIFT | VK_SHIFT => SHIFT_DOWN.store(is_down, Ordering::Relaxed),
        VK_LMENU | VK_MENU => ALT_DOWN.store(is_down, Ordering::Relaxed),
        VK_RMENU => {
            ALT_DOWN.store(is_down, Ordering::Relaxed);
            RALT_DOWN.store(is_down, Ordering::Relaxed);
        }
        VK_F8 => F8_DOWN.store(is_down, Ordering::Relaxed),
        VK_F9 => F9_DOWN.store(is_down, Ordering::Relaxed),
        _ => {}
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        let injected = (kb.flags & LLKHF_INJECTED_FLAG) != 0 || kb.dwExtraInfo == AGENT_EXTRA_INFO;

        if !injected {
            let is_down = wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN;
            let is_up = wparam as u32 == WM_KEYUP || wparam as u32 == WM_SYSKEYUP;
            let vk = kb.vkCode as u16;

            if is_down || is_up {
                update_key_state(vk, is_down);

                if let Some(state) = GLOBAL_STATE.get() {
                    let (ptt_chord, resume_chord, auto_pause) = {
                        if let Ok(cfg) = state.config.read() {
                            (cfg.ptt_hotkey, cfg.resume_hotkey, cfg.auto_pause_on_human_input)
                        } else {
                            (HotkeyChord::CtrlShift, HotkeyChord::CtrlAlt, true)
                        }
                    };

                    let current_mode = state.mode();

                    // 1. Escape always immediately pauses
                    if is_down && vk == VK_ESCAPE && current_mode.is_live() {
                        state.set_mode(ControlMode::Paused, "Paused via Esc — you have control");
                        state.push_feed(FeedKind::SystemNote, "Paused (Esc). You have control.");
                    } else {
                        let ptt_held = chord_is_down(ptt_chord);
                        let resume_held = chord_is_down(resume_chord);

                        // 2. Hold-to-Talk (default: Ctrl + Shift)
                        if ptt_held && !resume_held {
                            if current_mode != ControlMode::PushToTalk {
                                state.set_mode(
                                    ControlMode::PushToTalk,
                                    format!("Hold-to-Talk active ({} held) — speak now", ptt_chord.label()),
                                );
                            }
                        } else if current_mode == ControlMode::PushToTalk && !ptt_held {
                            // Released PTT chord -> pause immediately
                            state.set_mode(
                                ControlMode::Paused,
                                format!("Paused ({} released) — press {} to resume hands-free", ptt_chord.label(), resume_chord.label()),
                            );
                        }
                        // 3. Hands-Free Resume (default: Ctrl + Alt) when Paused
                        else if is_down && resume_held && !ptt_held && current_mode == ControlMode::Paused {
                            // Reset mouse baseline so the next mouse delta is measured cleanly from here
                            LAST_MOUSE_X.store(i32::MIN, Ordering::Relaxed);
                            LAST_MOUSE_Y.store(i32::MIN, Ordering::Relaxed);
                            state.set_mode(
                                ControlMode::Active,
                                format!("Hands-Free live — sit back & speak (touch keyboard/mouse to pause)"),
                            );
                            state.push_feed(FeedKind::SystemNote, "Resumed hands-free mode.");
                        }
                        // 4. Instant Human Takeover on any other physical keypress while Hands-Free Active
                        else if is_down
                            && auto_pause
                            && current_mode == ControlMode::Active
                            && !state.in_resume_grace()
                            && !vk_belongs_to_chord(vk, resume_chord)
                            && !vk_belongs_to_chord(vk, ptt_chord)
                        {
                            state.set_mode(
                                ControlMode::Paused,
                                format!("Paused — keyboard touched (press {} to resume)", resume_chord.label()),
                            );
                            state.push_feed(FeedKind::SystemNote, "Human takeover: keyboard touched, agent paused.");
                        }
                    }
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let ms = &*(lparam as *const MSLLHOOKSTRUCT);
        let injected = (ms.flags & LLMHF_INJECTED_FLAG) != 0 || ms.dwExtraInfo == AGENT_EXTRA_INFO;

        if !injected {
            if let Some(state) = GLOBAL_STATE.get() {
                if state.mode() == ControlMode::Active && !state.in_resume_grace() {
                    let (auto_pause, deadzone, resume_label) = {
                        if let Ok(cfg) = state.config.read() {
                            (
                                cfg.auto_pause_on_human_input,
                                cfg.mouse_interrupt_deadzone_px.max(4),
                                cfg.resume_hotkey.label(),
                            )
                        } else {
                            (true, 14, "Ctrl + Alt")
                        }
                    };

                    if auto_pause {
                        let msg = wparam as u32;
                        let is_click_or_wheel = matches!(
                            msg,
                            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL
                        );

                        let triggered = if is_click_or_wheel {
                            true
                        } else if msg == WM_MOUSEMOVE {
                            let prev_x = LAST_MOUSE_X.swap(ms.pt.x, Ordering::Relaxed);
                            let prev_y = LAST_MOUSE_Y.swap(ms.pt.y, Ordering::Relaxed);
                            if prev_x == i32::MIN || prev_y == i32::MIN {
                                false
                            } else {
                                let dx = (ms.pt.x - prev_x).abs();
                                let dy = (ms.pt.y - prev_y).abs();
                                dx + dy >= deadzone
                            }
                        } else {
                            false
                        };

                        if triggered {
                            state.set_mode(
                                ControlMode::Paused,
                                format!("Paused — mouse moved/clicked (press {} to resume)", resume_label),
                            );
                            state.push_feed(FeedKind::SystemNote, "Human takeover: mouse touched, agent paused.");
                        }
                    }
                } else {
                    // Keep tracking mouse position while paused so resume starts clean
                    if wparam as u32 == WM_MOUSEMOVE {
                        LAST_MOUSE_X.store(ms.pt.x, Ordering::Relaxed);
                        LAST_MOUSE_Y.store(ms.pt.y, Ordering::Relaxed);
                    }
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

pub fn spawn_hook_thread(state: Arc<SharedState>) {
    let _ = GLOBAL_STATE.set(state);
    std::thread::Builder::new()
        .name("glide-win-hooks".into())
        .spawn(|| unsafe {
            let kb_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), std::ptr::null_mut(), 0);
            let ms_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), std::ptr::null_mut(), 0);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if !kb_hook.is_null() {
                UnhookWindowsHookEx(kb_hook);
            }
            if !ms_hook.is_null() {
                UnhookWindowsHookEx(ms_hook);
            }
        })
        .ok();
}
