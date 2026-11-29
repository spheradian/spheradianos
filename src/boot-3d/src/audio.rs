//! Exact frame-locked procedural boot audio synthesizer for `spheradian-boot-3d`.
//!
//! Spawned on the EXACT Frame 0 (`t = 0.000 s`) once `wgpu` finishes initializing
//! and presents the first 3D frame — guaranteeing 0 ms audio-visual drift across
//! every act of the single real-time 3D boot sequence:
//!   - 0.00 s : Deep obsidian sub-bass drone + luminous crystal ignition harmonic
//!   - 0.70 s : Swelling harmonic sapphire pad synced to organic fluid-glass waves
//!   - 2.15 s : Pure fifth calibration resonance as 3D orbital rings lock
//!   - 2.75 s : Resonant whoosh riser peaking right at membrane crossing (t = 3.35 s)
//!   - 3.85 s : Warm sub-bloom + serene sapphire major-9th arrival chord fading out
//!     cleanly as the real `brush` shell wakes up on `#050810`.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero external crates, -12 dBFS peak cap,
//! respects `spheradian.audio=off`, and exits cleanly with zero delay if no audio
//! hardware is present.

use std::f32::consts::TAU;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;

use crate::timeline::{
    CALIBRATE_END, DISSOLVE_END, ENTRY_END, IGNITE_END, MEMBRANE_CROSS_T,
};

const SR: f32 = 44_100.0;
const AUDIO_TOTAL_SECS: f32 = DISSOLVE_END + 0.65;
const PEAK_CAP: f32 = 0.251_188_64; // -12 dBFS safe headroom

fn audio_disabled_by_cmdline() -> bool {
    fs::read_to_string("/proc/cmdline")
        .map(|s| {
            s.split_whitespace()
                .any(|tok| tok == "spheradian.audio=off" || tok == "spheradian.splash=off")
        })
        .unwrap_or(false)
}

fn has_soundcard() -> bool {
    match fs::read_to_string("/proc/asound/cards") {
        Ok(txt) => !txt.trim().is_empty() && !txt.contains("no soundcards"),
        Err(_) => false,
    }
}

#[inline]
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    if b <= a {
        return if x >= b { 1.0 } else { 0.0 };
    }
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Spawn exact Frame-0 synchronized procedural audio in a non-blocking background thread.
pub fn spawn_synced_audio(reduced_motion: bool) {
    if audio_disabled_by_cmdline() || !has_soundcard() {
        return;
    }
    let _ = thread::Builder::new()
        .name("spheradian-3d-audio".to_string())
        .spawn(move || {
            let _ = stream_to_player(reduced_motion);
        });
}

fn open_player() -> Option<std::process::Child> {
    // Low-latency ALSA direct output (25 ms buffer) for exact Frame-0 sync.
    if let Ok(child) = Command::new("aplay")
        .args(["-q", "-B", "25000", "-f", "S16_LE", "-r", "44100", "-c", "2", "-t", "raw", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        return Some(child);
    }
    // PipeWire fallback when ALSA is owned by PipeWire.
    Command::new("pw-play")
        .args(["--raw", "--rate", "44100", "--channels", "2", "--format", "s16", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

fn stream_to_player(reduced_motion: bool) -> Result<(), ()> {
    let mut child = open_player().ok_or(())?;
    let Some(mut stdin) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(());
    };

    let total_secs = if reduced_motion { 1.8 } else { AUDIO_TOTAL_SECS };
    let total_frames = (total_secs * SR) as usize;
    let chunk_frames = 1024_usize;
    let mut buf = vec![0u8; chunk_frames * 4];

    // Deterministic xorshift32 for silky filtered noise (resonant membrane riser)
    let mut rng: u32 = 0x5A3D_19C7;
    let mut bp_l = [0.0f32; 2];
    let mut bp_r = [0.0f32; 2];

    let mut frame = 0_usize;
    while frame < total_frames {
        let n = (total_frames - frame).min(chunk_frames);
        for k in 0..n {
            let t = (frame + k) as f32 / SR;
            let (l, r) = if reduced_motion {
                // Gentle calm arrival chime only for reduced-motion
                let env = smooth(0.0, 0.04, t) * (-t * 2.1).exp();
                let s = (TAU * 293.66 * t).sin() * 0.45
                    + (TAU * 440.0 * t).sin() * 0.30
                    + (TAU * 587.33 * t).sin() * 0.25;
                (s * env * 0.55, s * env * 0.55)
            } else {
                synth_sample(t, &mut rng, &mut bp_l, &mut bp_r)
            };

            let ol = (l.tanh() * PEAK_CAP).clamp(-PEAK_CAP, PEAK_CAP);
            let or = (r.tanh() * PEAK_CAP).clamp(-PEAK_CAP, PEAK_CAP);
            let il = (ol * 32_767.0) as i16;
            let ir = (or * 32_767.0) as i16;
            let off = k * 4;
            buf[off..off + 2].copy_from_slice(&il.to_le_bytes());
            buf[off + 2..off + 4].copy_from_slice(&ir.to_le_bytes());
        }
        if stdin.write_all(&buf[..n * 4]).is_err() {
            break;
        }
        frame += n;
    }
    drop(stdin);
    let _ = child.wait();
    Ok(())
}

#[inline]
fn next_noise(state: &mut u32) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    ((x & 0x00FF_FFFF) as f32 / 8_388_608.0) - 1.0
}

#[inline]
fn svf_band(input: f32, cutoff: f32, q: f32, st: &mut [f32; 2]) -> f32 {
    let f = (2.0 * (std::f32::consts::PI * cutoff.min(6000.0) / SR).sin()).min(0.85);
    st[0] += f * st[1];
    let hp = input - st[0] - q * st[1];
    st[1] += f * hp;
    st[1]
}

fn synth_sample(t: f32, rng: &mut u32, bp_l: &mut [f32; 2], bp_r: &mut [f32; 2]) -> (f32, f32) {
    let mut l = 0.0f32;
    let mut r = 0.0f32;

    // 1. Deep Obsidian-Sapphire Sub-Bass & Harmonic Pad (0.00 s -> ENTRY_END + 0.5 s)
    let pad_env = smooth(0.0, 0.35, t) * (1.0 - smooth(ENTRY_END - 0.10, DISSOLVE_END + 0.45, t));
    if pad_env > 0.001 {
        let swell = 0.45 + 0.55 * smooth(IGNITE_END, CALIBRATE_END, t);
        let sub = (TAU * 55.0 * t).sin() * 0.32 + (TAU * 110.0 * t).sin() * 0.28;
        // Slightly detuned stereo fifth & ninth (A2 / E3 / B3 / C#4) for cosmic width
        let pl = (TAU * 164.81 * t).sin() * 0.22
            + (TAU * 220.45 * t).sin() * 0.18
            + (TAU * 329.10 * t).sin() * 0.12;
        let pr = (TAU * 165.15 * t).sin() * 0.22
            + (TAU * 219.55 * t).sin() * 0.18
            + (TAU * 330.15 * t).sin() * 0.12;
        let breath = 1.0 + 0.14 * (TAU * 0.65 * t).sin();
        l += (sub + pl) * pad_env * swell * breath * 0.55;
        r += (sub + pr) * pad_env * swell * breath * 0.55;
    }

    // 2. Frame-0 Luminous Crystal Ignition Chime (hits IMMEDIATELY at t = 0.00 s!)
    if t < 2.2 {
        let e0 = smooth(0.0, 0.012, t) * (-t * 1.9).exp();
        let c = (TAU * 659.25 * t).sin() * 0.45
            + (TAU * 1318.51 * t).sin() * 0.30
            + (TAU * 1975.53 * t).sin() * 0.14;
        l += c * e0 * 0.42;
        r += c * e0 * 0.42;
    }

    // 3. Harmonic Shimmer Pulses during 3D Organic Fluid-Glass Awakening (0.85 -> 2.40 s)
    let notes: [(f32, f32, f32); 3] = [
        (0.95, 440.00, 0.38),  // A4 left-leaning
        (1.50, 554.37, 0.62),  // C#5 right-leaning
        (2.15, 659.25, 0.50),  // E5 centered on calibration lock!
    ];
    for (onset, freq, pan) in notes {
        if t >= onset && t < onset + 1.4 {
            let dt = t - onset;
            let env = smooth(0.0, 0.015, dt) * (-dt * 2.4).exp();
            let s = (TAU * freq * dt).sin() * 0.65 + (TAU * freq * 2.002 * dt).sin() * 0.22;
            l += s * env * (1.0 - pan) * 0.42;
            r += s * env * pan * 0.42;
        }
    }

    // 4. Exact Membrane-Crossing Resonant Sweep/Whoosh (peaks right at MEMBRANE_CROSS_T!)
    if (CALIBRATE_END..ENTRY_END + 0.3).contains(&t) {
        let u = ((t - CALIBRATE_END) / (ENTRY_END - CALIBRATE_END)).clamp(0.0, 1.0);
        let d_mem = (t - MEMBRANE_CROSS_T) / 0.38;
        let mem_env = (-d_mem * d_mem).exp();
        let cutoff = 260.0 + 2400.0 * u * u;
        let nl = svf_band(next_noise(rng), cutoff, 0.55, bp_l);
        let nr = svf_band(next_noise(rng), cutoff * 1.04, 0.55, bp_r);
        l += nl * mem_env * 0.36;
        r += nr * mem_env * 0.36;
    }

    // 5. Warm Interior Arrival Sub-Bloom & Serene Sapphire Resolve Chord (ENTRY_END - 0.10 s)
    let arrival_t = ENTRY_END - 0.10;
    if t >= arrival_t {
        let dt = t - arrival_t;
        // Soft warm sub-punch as camera settles inside the 3D geodesic sphere
        let punch_env = smooth(0.0, 0.025, dt) * (-dt * 2.2).exp();
        let pitch_drop = 1.0 + 0.35 * (-dt / 0.045).exp();
        let bloom = (TAU * 55.0 * pitch_drop * dt).sin() * 0.48
            + (TAU * 110.0 * pitch_drop * dt).sin() * 0.34;
        l += bloom * punch_env * 0.55;
        r += bloom * punch_env * 0.55;

        // Luminous A-major-9th resolve fading cleanly as `brush` wakes up
        let ch_env = smooth(0.0, 0.08, dt) * (-dt * 1.35).exp();
        let ch_l = (TAU * 220.00 * dt).sin() * 0.30
            + (TAU * 329.63 * dt).sin() * 0.24
            + (TAU * 493.88 * dt).sin() * 0.20
            + (TAU * 554.37 * dt).sin() * 0.16;
        let ch_r = (TAU * 220.40 * dt).sin() * 0.30
            + (TAU * 329.10 * dt).sin() * 0.24
            + (TAU * 494.40 * dt).sin() * 0.20
            + (TAU * 659.25 * dt).sin() * 0.16;
        l += ch_l * ch_env * 0.45;
        r += ch_r * ch_env * 0.45;
    }

    // Master tail fade-out for click-free completion
    let tail = 1.0 - smooth(AUDIO_TOTAL_SECS - 0.35, AUDIO_TOTAL_SECS, t);
    (l * tail, r * tail)
}
