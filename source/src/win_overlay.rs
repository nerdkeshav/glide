// Glide — Copyright (c) 2026 Keshav Pandey (@nerdkeshav)
// Source-available under PolyForm Strict License 1.0.0 (see ../../LICENSE)

//! Transparent, click-through, topmost Win32 layered overlay window
//! for crisp on-screen annotations (highlight boxes, focus rings, pointers, click ripples)
//! and a subtle live status border glow.

use crate::state::{Annotation, AnnotationKind, ControlMode, SharedState};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::Arc;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Premultiplied BGRA pixel blend
#[inline]
fn blend_pixel(buf: &mut [u8], w: i32, h: i32, x: i32, y: i32, r: u8, g: u8, b: u8, a: u8) {
    if x < 0 || y < 0 || x >= w || y >= h || a == 0 {
        return;
    }
    let idx = ((y * w + x) * 4) as usize;
    let sa = a as f32 / 255.0;
    let inv = 1.0 - sa;

    let dst_b = buf[idx] as f32;
    let dst_g = buf[idx + 1] as f32;
    let dst_r = buf[idx + 2] as f32;
    let dst_a = buf[idx + 3] as f32;

    let out_b = (b as f32) * sa + dst_b * inv;
    let out_g = (g as f32) * sa + dst_g * inv;
    let out_r = (r as f32) * sa + dst_r * inv;
    let out_a = (a as f32) + dst_a * inv;

    buf[idx] = out_b.clamp(0.0, 255.0) as u8;
    buf[idx + 1] = out_g.clamp(0.0, 255.0) as u8;
    buf[idx + 2] = out_r.clamp(0.0, 255.0) as u8;
    buf[idx + 3] = out_a.clamp(0.0, 255.0) as u8;
}

fn draw_rect_outline(
    buf: &mut [u8],
    sw: i32,
    sh: i32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    thickness: i32,
    color: [u8; 3],
    alpha: u8,
) {
    let [r, g, b] = color;
    for t in 0..thickness {
        for x in (x0 + t)..=(x1 - t) {
            blend_pixel(buf, sw, sh, x, y0 + t, r, g, b, alpha);
            blend_pixel(buf, sw, sh, x, y1 - t, r, g, b, alpha);
        }
        for y in (y0 + t)..=(y1 - t) {
            blend_pixel(buf, sw, sh, x0 + t, y, r, g, b, alpha);
            blend_pixel(buf, sw, sh, x1 - t, y, r, g, b, alpha);
        }
    }
}

fn fill_rect(
    buf: &mut [u8],
    sw: i32,
    sh: i32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
    alpha: u8,
) {
    let [r, g, b] = color;
    let lx = x0.max(0);
    let rx = x1.min(sw - 1);
    let ty = y0.max(0);
    let by = y1.min(sh - 1);
    for y in ty..=by {
        for x in lx..=rx {
            blend_pixel(buf, sw, sh, x, y, r, g, b, alpha);
        }
    }
}

fn draw_ring(
    buf: &mut [u8],
    sw: i32,
    sh: i32,
    cx: f32,
    cy: f32,
    radius: f32,
    thickness: f32,
    color: [u8; 3],
    alpha: u8,
) {
    let [r, g, b] = color;
    let outer = radius + thickness * 0.5 + 1.5;
    let x0 = (cx - outer).floor() as i32;
    let x1 = (cx + outer).ceil() as i32;
    let y0 = (cy - outer).floor() as i32;
    let y1 = (cy + outer).ceil() as i32;

    for y in y0.max(0)..=y1.min(sh - 1) {
        let dy = y as f32 - cy;
        for x in x0.max(0)..=x1.min(sw - 1) {
            let dx = x as f32 - cx;
            let dist = (dx * dx + dy * dy).sqrt();
            let d = (dist - radius).abs();
            let half = thickness * 0.5;
            if d < half + 1.2 {
                let cov = (1.0 - ((d - half).max(0.0) / 1.2)).clamp(0.0, 1.0);
                let a = ((alpha as f32) * cov) as u8;
                blend_pixel(buf, sw, sh, x, y, r, g, b, a);
            }
        }
    }
}

fn draw_annotation(buf: &mut [u8], sw: i32, sh: i32, ann: &Annotation) {
    let p = ann.progress();
    // Smooth fade-out during the final 25% of duration
    let fade = if p > 0.75 {
        ((1.0 - p) / 0.25).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let cx = (ann.x / 1000.0) * sw as f32;
    let cy = (ann.y / 1000.0) * sh as f32;

    match ann.kind {
        AnnotationKind::ClickRipple => {
            let r = 10.0 + p * 38.0;
            let a = ((1.0 - p) * 220.0) as u8;
            draw_ring(buf, sw, sh, cx, cy, r, 3.0, ann.color, a);
            draw_ring(buf, sw, sh, cx, cy, r * 0.55, 2.0, [255, 255, 255], a / 2);
        }
        AnnotationKind::FocusRing => {
            let pulse = 1.0 + 0.08 * (p * 18.0).sin();
            let base_r = ((ann.width.max(40.0) / 1000.0) * sw as f32 * 0.5).clamp(24.0, 140.0);
            let a = (fade * 235.0) as u8;
            draw_ring(buf, sw, sh, cx, cy, base_r * pulse, 4.0, ann.color, a);
            draw_ring(buf, sw, sh, cx, cy, base_r * pulse + 6.0, 2.0, ann.color, a / 3);
        }
        AnnotationKind::HighlightBox => {
            let bw = ((ann.width.max(40.0) / 1000.0) * sw as f32) as i32;
            let bh = ((ann.height.max(28.0) / 1000.0) * sh as f32) as i32;
            let x0 = (cx as i32 - bw / 2).max(2);
            let y0 = (cy as i32 - bh / 2).max(2);
            let x1 = (x0 + bw).min(sw - 3);
            let y1 = (y0 + bh).min(sh - 3);
            fill_rect(buf, sw, sh, x0, y0, x1, y1, ann.color, (fade * 36.0) as u8);
            draw_rect_outline(buf, sw, sh, x0, y0, x1, y1, 3, ann.color, (fade * 235.0) as u8);
        }
        AnnotationKind::Pointer => {
            let a = (fade * 240.0) as u8;
            // Draw crisp target dot + pointer stem
            draw_ring(buf, sw, sh, cx, cy, 10.0, 3.5, ann.color, a);
            draw_ring(buf, sw, sh, cx, cy, 3.5, 4.0, [255, 255, 255], a);
            for i in 10..42 {
                let px = cx as i32 + i;
                let py = cy as i32 - i;
                blend_pixel(buf, sw, sh, px, py, ann.color[0], ann.color[1], ann.color[2], a);
                blend_pixel(buf, sw, sh, px + 1, py, ann.color[0], ann.color[1], ann.color[2], a);
                blend_pixel(buf, sw, sh, px, py + 1, ann.color[0], ann.color[1], ann.color[2], a);
            }
        }
    }
}

pub fn spawn_overlay_thread(state: Arc<SharedState>) {
    std::thread::Builder::new()
        .name("glide-overlay".into())
        .spawn(move || unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let class_name = to_wide("GlideOverlayWindowClass");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(overlay_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let sw = GetSystemMetrics(SM_CXSCREEN).max(1);
            let sh = GetSystemMetrics(SM_CYSCREEN).max(1);

            let ex_style = WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST
                | WS_EX_NOACTIVATE
                | WS_EX_TOOLWINDOW;
            let title = to_wide("Glide Overlay");
            let hwnd = CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                sw,
                sh,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return;
            }

            // Exclude our own overlay from screen capture so Gemini sees the clean desktop
            SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);

            let hdc_screen = GetDC(std::ptr::null_mut());
            let hdc_mem = CreateCompatibleDC(hdc_screen);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: sw,
                    biHeight: -sh,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [RGBQUAD {
                    rgbBlue: 0,
                    rgbGreen: 0,
                    rgbRed: 0,
                    rgbReserved: 0,
                }],
            };

            let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
            let hbmp = CreateDIBSection(
                hdc_mem,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits_ptr,
                std::ptr::null_mut(),
                0,
            );
            if hbmp.is_null() || bits_ptr.is_null() {
                DeleteDC(hdc_mem);
                ReleaseDC(std::ptr::null_mut(), hdc_screen);
                return;
            }
            let old_bmp = SelectObject(hdc_mem, hbmp);
            let buf_len = (sw as usize) * (sh as usize) * 4;

            let mut was_dirty = true;
            let mut msg: MSG = std::mem::zeroed();

            loop {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        SelectObject(hdc_mem, old_bmp);
                        DeleteObject(hbmp);
                        DeleteDC(hdc_mem);
                        ReleaseDC(std::ptr::null_mut(), hdc_screen);
                        return;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let mode = state.mode();
                let (annotations_enabled, accent) = state
                    .config
                    .read()
                    .map(|c| (c.annotations_enabled, c.accent_rgb))
                    .unwrap_or((true, [217, 93, 57]));

                let active_anns: Vec<Annotation> = if annotations_enabled {
                    if let Ok(mut list) = state.annotations.lock() {
                        list.retain(|a| !a.is_expired());
                        list.clone()
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                };

                let has_visual = !active_anns.is_empty() || mode.is_live();

                if has_visual || was_dirty {
                    let pixels = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, buf_len);
                    pixels.fill(0);

                    // Subtle, non-intrusive 3px edge frame when agent is live
                    if mode.is_live() {
                        let edge_color = match mode {
                            ControlMode::Active => accent,
                            ControlMode::PushToTalk => [58, 155, 110],
                            ControlMode::Paused => accent,
                        };
                        draw_rect_outline(pixels, sw, sh, 0, 0, sw - 1, sh - 1, 3, edge_color, 130);
                    }

                    for ann in &active_anns {
                        draw_annotation(pixels, sw, sh, ann);
                    }

                    let pt_src = POINT { x: 0, y: 0 };
                    let pt_dst = POINT { x: 0, y: 0 };
                    let size = SIZE { cx: sw, cy: sh };
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };

                    UpdateLayeredWindow(
                        hwnd,
                        hdc_screen,
                        &pt_dst,
                        &size,
                        hdc_mem,
                        &pt_src,
                        0,
                        &blend,
                        ULW_ALPHA,
                    );
                    was_dirty = has_visual;
                }

                std::thread::sleep(std::time::Duration::from_millis(if has_visual { 33 } else { 90 }));
            }
        })
        .ok();
}
