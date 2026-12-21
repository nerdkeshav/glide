// Glide — Copyright (c) 2026 Keshav Pandey (@nerdkeshav)
// Source-available under PolyForm Strict License 1.0.0 (see ../../LICENSE)

//! Fast native Win32 GDI screen capture + downscale + pure-Rust JPEG encoding
//! for streaming live video frames to Gemini Live.

use jpeg_encoder::{ColorType, Encoder};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

/// Captures the primary Windows desktop, scales down to `max_width` preserving aspect ratio,
/// and encodes as a compact JPEG ready for Gemini Live `realtimeInput.video`.
pub fn capture_screen_jpeg(max_width: u32, quality: u8) -> Result<Vec<u8>, String> {
    unsafe {
        let src_w = GetSystemMetrics(SM_CXSCREEN);
        let src_h = GetSystemMetrics(SM_CYSCREEN);
        if src_w <= 0 || src_h <= 0 {
            return Err("Invalid screen dimensions".into());
        }

        let hdc_screen = GetDC(std::ptr::null_mut());
        if hdc_screen.is_null() {
            return Err("GetDC failed".into());
        }

        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem.is_null() {
            ReleaseDC(std::ptr::null_mut(), hdc_screen);
            return Err("CreateCompatibleDC failed".into());
        }

        let hbitmap = CreateCompatibleBitmap(hdc_screen, src_w, src_h);
        if hbitmap.is_null() {
            DeleteDC(hdc_mem);
            ReleaseDC(std::ptr::null_mut(), hdc_screen);
            return Err("CreateCompatibleBitmap failed".into());
        }

        let old_obj = SelectObject(hdc_mem, hbitmap);
        let blt_ok = BitBlt(hdc_mem, 0, 0, src_w, src_h, hdc_screen, 0, 0, SRCCOPY);
        SelectObject(hdc_mem, old_obj);

        if blt_ok == 0 {
            DeleteObject(hbitmap);
            DeleteDC(hdc_mem);
            ReleaseDC(std::ptr::null_mut(), hdc_screen);
            return Err("BitBlt failed".into());
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: src_w,
                biHeight: -src_h, // top-down DIB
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

        let mut bgra = vec![0u8; (src_w as usize) * (src_h as usize) * 4];
        let lines = GetDIBits(
            hdc_mem,
            hbitmap,
            0,
            src_h as u32,
            bgra.as_mut_ptr() as *mut _,
            &mut bmi,
            DIB_RGB_COLORS,
        );

        DeleteObject(hbitmap);
        DeleteDC(hdc_mem);
        ReleaseDC(std::ptr::null_mut(), hdc_screen);

        if lines == 0 {
            return Err("GetDIBits failed".into());
        }

        let (dst_w, dst_h) = if (src_w as u32) > max_width && max_width >= 320 {
            let scale = max_width as f32 / src_w as f32;
            (max_width, ((src_h as f32 * scale).round() as u32).max(1))
        } else {
            (src_w as u32, src_h as u32)
        };

        let mut rgb = vec![0u8; (dst_w as usize) * (dst_h as usize) * 3];
        let sw = src_w as usize;
        let sh = src_h as usize;
        let dw = dst_w as usize;
        let dh = dst_h as usize;

        if dw == sw && dh == sh {
            for i in 0..(sw * sh) {
                rgb[i * 3] = bgra[i * 4 + 2];
                rgb[i * 3 + 1] = bgra[i * 4 + 1];
                rgb[i * 3 + 2] = bgra[i * 4];
            }
        } else {
            // Fast bilinear downscale BGRA -> RGB
            let x_ratio = (sw as f32) / (dw as f32);
            let y_ratio = (sh as f32) / (dh as f32);
            for y in 0..dh {
                let sy_f = y as f32 * y_ratio;
                let sy0 = (sy_f as usize).min(sh - 1);
                let sy1 = (sy0 + 1).min(sh - 1);
                let fy = sy_f - sy0 as f32;
                let row0 = sy0 * sw * 4;
                let row1 = sy1 * sw * 4;

                for x in 0..dw {
                    let sx_f = x as f32 * x_ratio;
                    let sx0 = (sx_f as usize).min(sw - 1);
                    let sx1 = (sx0 + 1).min(sw - 1);
                    let fx = sx_f - sx0 as f32;

                    let p00 = row0 + sx0 * 4;
                    let p10 = row0 + sx1 * 4;
                    let p01 = row1 + sx0 * 4;
                    let p11 = row1 + sx1 * 4;

                    let w00 = (1.0 - fx) * (1.0 - fy);
                    let w10 = fx * (1.0 - fy);
                    let w01 = (1.0 - fx) * fy;
                    let w11 = fx * fy;

                    let out = (y * dw + x) * 3;
                    rgb[out] = (bgra[p00 + 2] as f32 * w00
                        + bgra[p10 + 2] as f32 * w10
                        + bgra[p01 + 2] as f32 * w01
                        + bgra[p11 + 2] as f32 * w11) as u8;
                    rgb[out + 1] = (bgra[p00 + 1] as f32 * w00
                        + bgra[p10 + 1] as f32 * w10
                        + bgra[p01 + 1] as f32 * w01
                        + bgra[p11 + 1] as f32 * w11) as u8;
                    rgb[out + 2] = (bgra[p00] as f32 * w00
                        + bgra[p10] as f32 * w10
                        + bgra[p01] as f32 * w01
                        + bgra[p11] as f32 * w11) as u8;
                }
            }
        }

        let mut jpeg_buf = Vec::with_capacity(64 * 1024);
        let encoder = Encoder::new(&mut jpeg_buf, quality.clamp(35, 95));
        encoder
            .encode(&rgb, dst_w as u16, dst_h as u16, ColorType::Rgb)
            .map_err(|e| format!("JPEG encode error: {}", e))?;

        Ok(jpeg_buf)
    }
}
