// Glide — Copyright (c) 2026 Keshav Pandey (@nerdkeshav)
// Source-available under PolyForm Strict License 1.0.0 (see ../../LICENSE)

//! Native Win32 computer-use input synthesizer.
//! All injected inputs carry `AGENT_EXTRA_INFO` so our low-level hooks never confuse
//! the agent's own mouse/keyboard actions with human interruption.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::thread;
use std::time::Duration;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNORMAL,
};

pub const AGENT_EXTRA_INFO: usize = 0x4745_4D49; // "GEMI"

pub fn primary_screen_size() -> (i32, i32) {
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN).max(1);
        let h = GetSystemMetrics(SM_CYSCREEN).max(1);
        (w, h)
    }
}

/// Convert normalized 0..1000 coordinates to SendInput absolute coordinates (0..65535).
fn norm_to_abs(x_norm: f32, y_norm: f32) -> (i32, i32) {
    let x = ((x_norm.clamp(0.0, 1000.0) / 1000.0) * 65535.0).round() as i32;
    let y = ((y_norm.clamp(0.0, 1000.0) / 1000.0) * 65535.0).round() as i32;
    (x, y)
}

fn send_mouse(dx: i32, dy: i32, mouse_data: u32, flags: u32) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: mouse_data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: AGENT_EXTRA_INFO,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn move_mouse_norm(x_norm: f32, y_norm: f32) {
    let (ax, ay) = norm_to_abs(x_norm, y_norm);
    send_mouse(ax, ay, 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE);
}

pub fn click_norm(x_norm: f32, y_norm: f32, button: &str, clicks: u32) {
    let (ax, ay) = norm_to_abs(x_norm, y_norm);
    send_mouse(ax, ay, 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE);
    thread::sleep(Duration::from_millis(25));

    let (down, up) = match button.to_ascii_lowercase().as_str() {
        "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        "middle" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
    };

    let count = clicks.clamp(1, 3);
    for i in 0..count {
        send_mouse(ax, ay, 0, down | MOUSEEVENTF_ABSOLUTE);
        thread::sleep(Duration::from_millis(22));
        send_mouse(ax, ay, 0, up | MOUSEEVENTF_ABSOLUTE);
        if i + 1 < count {
            thread::sleep(Duration::from_millis(55));
        }
    }
}

pub fn drag_norm(from_x: f32, from_y: f32, to_x: f32, to_y: f32) {
    let (sx, sy) = norm_to_abs(from_x, from_y);
    let (ex, ey) = norm_to_abs(to_x, to_y);
    send_mouse(sx, sy, 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE);
    thread::sleep(Duration::from_millis(30));
    send_mouse(sx, sy, 0, MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_ABSOLUTE);

    let steps = 14;
    for s in 1..=steps {
        let t = s as f32 / steps as f32;
        let cx = sx + ((ex - sx) as f32 * t) as i32;
        let cy = sy + ((ey - sy) as f32 * t) as i32;
        send_mouse(cx, cy, 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE);
        thread::sleep(Duration::from_millis(14));
    }
    send_mouse(ex, ey, 0, MOUSEEVENTF_LEFTUP | MOUSEEVENTF_ABSOLUTE);
}

pub fn scroll_norm(x_norm: f32, y_norm: f32, delta_y: i32) {
    move_mouse_norm(x_norm, y_norm);
    thread::sleep(Duration::from_millis(20));
    // Standard wheel detent is 120; positive scrolls up, negative scrolls down
    let wheel = (delta_y.clamp(-15, 15) * 120) as u32;
    send_mouse(0, 0, wheel, MOUSEEVENTF_WHEEL);
}

fn send_key_vk(vk: u16, key_up: bool) {
    let flags = if key_up { KEYEVENTF_KEYUP } else { 0 };
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: AGENT_EXTRA_INFO,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn type_text(text: &str, press_enter: bool) {
    for unit in text.encode_utf16() {
        let down = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: AGENT_EXTRA_INFO,
                },
            },
        };
        let up = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: AGENT_EXTRA_INFO,
                },
            },
        };
        let pair = [down, up];
        unsafe {
            SendInput(2, pair.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
        thread::sleep(Duration::from_millis(6));
    }
    if press_enter {
        thread::sleep(Duration::from_millis(20));
        send_key_vk(VK_RETURN, false);
        thread::sleep(Duration::from_millis(18));
        send_key_vk(VK_RETURN, true);
    }
}

fn map_key_name(name: &str) -> Option<u16> {
    let lower = name.trim().to_ascii_lowercase();
    match lower.as_str() {
        "ctrl" | "control" | "lctrl" => Some(VK_CONTROL),
        "alt" | "menu" | "lalt" => Some(VK_MENU),
        "shift" | "lshift" => Some(VK_SHIFT),
        "win" | "super" | "meta" | "lwin" | "windows" => Some(VK_LWIN),
        "enter" | "return" => Some(VK_RETURN),
        "tab" => Some(VK_TAB),
        "esc" | "escape" => Some(VK_ESCAPE),
        "space" | " " => Some(VK_SPACE),
        "backspace" | "bksp" => Some(VK_BACK),
        "delete" | "del" => Some(VK_DELETE),
        "insert" | "ins" => Some(VK_INSERT),
        "home" => Some(VK_HOME),
        "end" => Some(VK_END),
        "pageup" | "pgup" => Some(VK_PRIOR),
        "pagedown" | "pgdn" => Some(VK_NEXT),
        "up" | "arrowup" => Some(VK_UP),
        "down" | "arrowdown" => Some(VK_DOWN),
        "left" | "arrowleft" => Some(VK_LEFT),
        "right" | "arrowright" => Some(VK_RIGHT),
        "f1" => Some(VK_F1),
        "f2" => Some(VK_F2),
        "f3" => Some(VK_F3),
        "f4" => Some(VK_F4),
        "f5" => Some(VK_F5),
        "f6" => Some(VK_F6),
        "f7" => Some(VK_F7),
        "f8" => Some(VK_F8),
        "f9" => Some(VK_F9),
        "f10" => Some(VK_F10),
        "f11" => Some(VK_F11),
        "f12" => Some(VK_F12),
        _ => {
            let mut chars = lower.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                match ch {
                    'a'..='z' => Some((b'A' + (ch as u8 - b'a')) as u16),
                    '0'..='9' => Some(ch as u16),
                    '-' => Some(VK_OEM_MINUS),
                    '=' => Some(VK_OEM_PLUS),
                    '.' => Some(VK_OEM_PERIOD),
                    ',' => Some(VK_OEM_COMMA),
                    '/' => Some(VK_OEM_2),
                    _ => None,
                }
            } else {
                None
            }
        }
    }
}

pub fn press_keys(keys: &[String]) -> Result<(), String> {
    let mut vks = Vec::with_capacity(keys.len());
    for k in keys {
        match map_key_name(k) {
            Some(vk) => vks.push(vk),
            None => return Err(format!("Unknown key name: {}", k)),
        }
    }
    if vks.is_empty() {
        return Err("Empty key list".into());
    }
    for &vk in &vks {
        send_key_vk(vk, false);
        thread::sleep(Duration::from_millis(16));
    }
    thread::sleep(Duration::from_millis(24));
    for &vk in vks.iter().rev() {
        send_key_vk(vk, true);
        thread::sleep(Duration::from_millis(12));
    }
    Ok(())
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn open_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("URL cannot be empty".into());
    }
    let normalized = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{}", trimmed)
    };
    let op = to_wide("open");
    let target = to_wide(&normalized);
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if res > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecuteW failed with code {}", res))
    }
}

pub fn open_app(command: &str) -> Result<(), String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("Command cannot be empty".into());
    }
    let op = to_wide("open");
    let target = to_wide(trimmed);
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if res > 32 {
        Ok(())
    } else {
        Err(format!("Failed to launch '{}' (code {})", trimmed, res))
    }
}
