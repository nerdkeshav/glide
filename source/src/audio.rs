// Glide — Copyright (c) 2026 Keshav Pandey (@nerdkeshav)
// Source-available under PolyForm Strict License 1.0.0 (see ../../LICENSE)

//! Native Windows WASAPI audio capture (16 kHz PCM16 mono LE) and playback (24 kHz PCM16 mono LE)
//! powered by `cpal` with lightweight linear resampling.

use crate::state::SharedState;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use std::sync::Arc;

pub struct AudioEngine {
    _input_stream: Option<Stream>,
    _output_stream: Option<Stream>,
}

impl AudioEngine {
    pub fn start(state: Arc<SharedState>) -> Self {
        let host = cpal::default_host();
        let input_stream = Self::start_input(&host, state.clone());
        let output_stream = Self::start_output(&host, state);
        Self {
            _input_stream: input_stream,
            _output_stream: output_stream,
        }
    }

    fn start_input(host: &cpal::Host, state: Arc<SharedState>) -> Option<Stream> {
        let device = host.default_input_device()?;
        let config = device.default_input_config().ok()?;
        let channels = config.channels() as usize;
        let in_rate = config.sample_rate().0 as f32;
        let out_rate = 16_000.0f32;
        let step = in_rate / out_rate;

        let mut phase = 0.0f32;
        let mut pcm_accum: Vec<u8> = Vec::with_capacity(4096);

        let err_fn = |err| {
            eprintln!("Audio input error: {}", err);
        };

        let mut process_mono = move |mono: &[f32]| {
            if mono.is_empty() {
                return;
            }
            let live = state.mode().is_live();
            let mic_on = state.config.read().map(|c| c.mic_enabled).unwrap_or(true);

            // Compute RMS for UI level meter
            let mut sum_sq = 0.0f32;
            for &s in mono {
                sum_sq += s * s;
            }
            let rms = (sum_sq / mono.len() as f32).sqrt().min(1.0);
            state.set_mic_rms(if live && mic_on { rms } else { 0.0 });

            if !live || !mic_on {
                pcm_accum.clear();
                return;
            }

            // Linear resample to 16 kHz PCM16 LE
            let len_f = mono.len() as f32;
            while phase < len_f {
                let idx = phase as usize;
                let frac = phase - idx as f32;
                let s0 = mono[idx];
                let s1 = mono[(idx + 1).min(mono.len() - 1)];
                let sample = (s0 + (s1 - s0) * frac).clamp(-1.0, 1.0);
                let i16_val = (sample * 32767.0) as i16;
                pcm_accum.extend_from_slice(&i16_val.to_le_bytes());
                phase += step;
            }
            phase -= len_f;

            // Send ~100ms chunks (1600 samples = 3200 bytes)
            if pcm_accum.len() >= 3200 {
                let chunk = pcm_accum.split_off(0);
                let _ = state.audio_tx.send(chunk);
            }
        };

        let stream = match config.sample_format() {
            SampleFormat::F32 => device
                .build_input_stream(
                    &config.into(),
                    move |data: &[f32], _| {
                        let frames = data.len() / channels.max(1);
                        let mut mono = Vec::with_capacity(frames);
                        for f in 0..frames {
                            let mut acc = 0.0f32;
                            for c in 0..channels {
                                acc += data[f * channels + c];
                            }
                            mono.push(acc / channels as f32);
                        }
                        process_mono(&mono);
                    },
                    err_fn,
                    None,
                )
                .ok()?,
            SampleFormat::I16 => device
                .build_input_stream(
                    &config.into(),
                    move |data: &[i16], _| {
                        let frames = data.len() / channels.max(1);
                        let mut mono = Vec::with_capacity(frames);
                        for f in 0..frames {
                            let mut acc = 0.0f32;
                            for c in 0..channels {
                                acc += data[f * channels + c] as f32 / 32768.0;
                            }
                            mono.push(acc / channels as f32);
                        }
                        process_mono(&mono);
                    },
                    err_fn,
                    None,
                )
                .ok()?,
            SampleFormat::U16 => device
                .build_input_stream(
                    &config.into(),
                    move |data: &[u16], _| {
                        let frames = data.len() / channels.max(1);
                        let mut mono = Vec::with_capacity(frames);
                        for f in 0..frames {
                            let mut acc = 0.0f32;
                            for c in 0..channels {
                                acc += (data[f * channels + c] as f32 - 32768.0) / 32768.0;
                            }
                            mono.push(acc / channels as f32);
                        }
                        process_mono(&mono);
                    },
                    err_fn,
                    None,
                )
                .ok()?,
            _ => return None,
        };

        let _ = stream.play();
        Some(stream)
    }

    fn start_output(host: &cpal::Host, state: Arc<SharedState>) -> Option<Stream> {
        let device = host.default_output_device()?;
        let config = device.default_output_config().ok()?;
        let channels = config.channels() as usize;
        let out_rate = config.sample_rate().0 as f32;
        let in_rate = 24_000.0f32; // Gemini Live native output is 24 kHz PCM16 mono
        let ratio = in_rate / out_rate;

        let mut frac = 0.0f32;
        let mut cur_sample = 0.0f32;
        let mut next_sample = 0.0f32;

        let err_fn = |err| {
            eprintln!("Audio output error: {}", err);
        };

        let mut next_out_sample = move || -> f32 {
            let speaker_on = state.config.read().map(|c| c.speaker_enabled).unwrap_or(true);
            if !speaker_on {
                if let Ok(mut q) = state.playback_pcm.lock() {
                    q.clear();
                }
                state.agent_speaking.store(false, std::sync::atomic::Ordering::Release);
                return 0.0;
            }

            frac += ratio;
            while frac >= 1.0 {
                frac -= 1.0;
                cur_sample = next_sample;
                let popped = state.playback_pcm.lock().ok().and_then(|mut q| {
                    let s = q.pop_front();
                    if q.is_empty() {
                        state.agent_speaking.store(false, std::sync::atomic::Ordering::Release);
                    }
                    s
                });
                next_sample = match popped {
                    Some(v) => v as f32 / 32768.0,
                    None => 0.0,
                };
            }
            cur_sample + (next_sample - cur_sample) * frac
        };

        let stream = match config.sample_format() {
            SampleFormat::F32 => device
                .build_output_stream(
                    &config.into(),
                    move |data: &mut [f32], _| {
                        for frame in data.chunks_mut(channels.max(1)) {
                            let s = next_out_sample();
                            for ch in frame.iter_mut() {
                                *ch = s;
                            }
                        }
                    },
                    err_fn,
                    None,
                )
                .ok()?,
            SampleFormat::I16 => device
                .build_output_stream(
                    &config.into(),
                    move |data: &mut [i16], _| {
                        for frame in data.chunks_mut(channels.max(1)) {
                            let s = (next_out_sample().clamp(-1.0, 1.0) * 32767.0) as i16;
                            for ch in frame.iter_mut() {
                                *ch = s;
                            }
                        }
                    },
                    err_fn,
                    None,
                )
                .ok()?,
            _ => return None,
        };

        let _ = stream.play();
        Some(stream)
    }
}
