//! Single unified real-time 3D boot choreography (`spheradian-boot-3d` — Path A / Atmosphere B).
//!
//! ONE continuous, self-contained 3D awakening + exact Frame-0 synchronized audio:
//!   - 0.00 - 0.85 s (Ignition)    : From pure obsidian #050810, the 3D sapphire glass
//!                                   orb ignites and expands (scale 0.06 -> 1.00) with
//!                                   3D occluded orbital rings and SPHERADIAN wordmark.
//!   - 0.85 - 2.15 s (Awakening)   : Organic real-time fluid-glass harmonic waves ripple
//!                                   across the translucent sapphire sphere.
//!   - 2.15 - 2.75 s (Calibration) : Waves damp smoothly into pure optical glass; orbital
//!                                   rings lock; SPHERADIAN recedes cleanly.
//!   - 2.75 - 3.95 s (Sphere Entry): Zero-roll quintic camera dolly (z = 5.20 -> 0.00)
//!                                   glides straight through the sapphire membrane
//!                                   (peak at MEMBRANE_CROSS_T = 3.35 s) into the pure
//!                                   3D icosahedral geodesic dome interior.
//!   - 3.95 - 4.55 s (Dissolve)    : Geodesic dome gently dissolves into pure obsidian
//!                                   #050810 matching `foot` + `brush` pixel-for-pixel
//!                                   (ZERO simulated desktop HUD, ZERO fake windows!).

use std::f32::consts::PI;

pub const SPHERE_OUTER_RADIUS: f32 = 1.0;
pub const ENTRY_CAMERA_Z: f32 = 5.2;
pub const ENTRY_FOV_DEG: f32 = 52.0;
pub const TRANSIT_FOV_PEAK_DEG: f32 = 66.0;
pub const INTERIOR_FOV_DEG: f32 = 62.0;
pub const DOME_RADIUS: f32 = 14.0;

pub const IGNITE_END: f32 = 0.85;
pub const AWAKEN_END: f32 = 2.15;
pub const CALIBRATE_END: f32 = 2.75;
pub const ENTRY_END: f32 = 3.95;
pub const MEMBRANE_CROSS_T: f32 = 3.45;
pub const DISSOLVE_END: f32 = 4.55;

#[derive(Clone, Copy, Debug)]
pub struct SceneState {
    pub time: f32,
    pub cam_z: f32,
    pub fov_deg: f32,
    pub orb_scale: f32,
    pub wave_amp: f32,
    pub orb_alpha: f32,
    pub ring_alpha: f32,
    pub ring_lock: f32,
    pub veil_alpha: f32,
    pub dome_alpha: f32,
    pub mote_alpha: f32,
    pub wordmark_alpha: f32,
    pub settled: bool,
}

#[inline]
pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

#[inline]
pub fn smooth(start: f32, end: f32, t: f32) -> f32 {
    if end <= start {
        return if t >= end { 1.0 } else { 0.0 };
    }
    let u = clamp01((t - start) / (end - start));
    u * u * (3.0 - 2.0 * u)
}

#[inline]
pub fn smootherstep(start: f32, end: f32, t: f32) -> f32 {
    if end <= start {
        return if t >= end { 1.0 } else { 0.0 };
    }
    let u = clamp01((t - start) / (end - start));
    u * u * u * (u * (u * 6.0 - 15.0) + 10.0)
}

pub fn evaluate(t: f32, reduced_motion: bool) -> SceneState {
    if reduced_motion {
        // Reduced motion: calm instant obsidian canvas ready for brush (zero camera motion)
        return SceneState {
            time: DISSOLVE_END,
            cam_z: 0.0,
            fov_deg: INTERIOR_FOV_DEG,
            orb_scale: 1.0,
            wave_amp: 0.0,
            orb_alpha: 0.0,
            ring_alpha: 0.0,
            ring_lock: 1.0,
            veil_alpha: 0.0,
            dome_alpha: 0.0,
            mote_alpha: 0.0,
            wordmark_alpha: 0.0,
            settled: true,
        };
    }

    let t = t.max(0.0);

    // 1. Ignition from pure obsidian darkness #050810 (0.00 -> 0.85 s)
    let ignite = smootherstep(0.0, IGNITE_END, t);
    let orb_scale = 0.06 + 0.94 * ignite;
    let base_orb_alpha = smooth(0.0, 0.35, t);
    let base_ring_alpha = 0.88 * smooth(0.30, 0.95, t);
    let wm_in = 0.92 * smooth(0.45, 1.00, t);

    // 2. Organic fluid-glass waves (0.25 -> 2.75 s), damping cleanly to pure optical glass
    let wave_in = smooth(0.25, 0.85, t);
    let wave_out = 1.0 - smootherstep(AWAKEN_END, CALIBRATE_END, t);
    let wave_amp = 0.066 * wave_in * wave_out;

    // 3. Ring calibration lock & wordmark fade before entering the sphere
    let ring_lock = smootherstep(AWAKEN_END, CALIBRATE_END, t);
    let wm_out = 1.0 - smooth(AWAKEN_END, CALIBRATE_END - 0.10, t);

    // 4. Zero-roll quintic camera dolly z = 5.20 -> 0.00 straight into the sphere
    let entry_u = smootherstep(CALIBRATE_END, ENTRY_END, t);
    let cam_z = ENTRY_CAMERA_Z * (1.0 - entry_u);

    let fov_base = ENTRY_FOV_DEG + (INTERIOR_FOV_DEG - ENTRY_FOV_DEG) * entry_u;
    let kick_peak = TRANSIT_FOV_PEAK_DEG - ENTRY_FOV_DEG.max(INTERIOR_FOV_DEG);
    let s = (PI * entry_u).sin();
    let fov_deg = fov_base + kick_peak * s * s;

    let orb_alpha = base_orb_alpha * smooth(0.55, 1.45, cam_z);
    let ring_alpha = base_ring_alpha * smooth(0.85, 1.85, cam_z);

    let veil_alpha = if entry_u > 0.01 {
        let d = (cam_z - SPHERE_OUTER_RADIUS).abs() / 0.58;
        0.44 * (-d * d).exp()
    } else {
        0.0
    };

    // 5. Interior 3D geodesic dome emerges during entry, then dissolves cleanly into
    //    pure obsidian #050810 matching `foot` + `brush` pixel-for-pixel!
    let dome_in = smootherstep(0.28, 0.85, entry_u);
    let dissolve = 1.0 - smootherstep(ENTRY_END + 0.08, DISSOLVE_END, t);
    let dome_alpha = dome_in * dissolve;
    let mote_alpha = clamp01(0.32 * ignite + 0.50 * (PI * entry_u).sin()) * dissolve;

    SceneState {
        time: t,
        cam_z,
        fov_deg,
        orb_scale,
        wave_amp,
        orb_alpha,
        ring_alpha,
        ring_lock,
        veil_alpha,
        dome_alpha,
        mote_alpha,
        wordmark_alpha: wm_in * wm_out,
        settled: t >= DISSOLVE_END,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_animation_ignites_from_dark_and_dissolves_cleanly_to_obsidian() {
        let s0 = evaluate(0.0, false);
        assert_eq!(s0.orb_alpha, 0.0);
        assert!((s0.cam_z - ENTRY_CAMERA_Z).abs() < 1e-5);
        assert!(!s0.settled);

        let mid = evaluate(1.5, false);
        assert!(mid.wave_amp > 0.05);
        assert!((mid.orb_alpha - 1.0).abs() < 1e-4);

        let inside = evaluate(ENTRY_END, false);
        assert!(inside.cam_z.abs() < 1e-5);
        assert!((inside.dome_alpha - 1.0).abs() < 1e-4);

        let end = evaluate(DISSOLVE_END, false);
        assert!(end.settled);
        assert!(end.dome_alpha.abs() < 1e-5);
        assert!(end.orb_alpha.abs() < 1e-5);
    }

    #[test]
    fn camera_enters_sphere_monotonically_without_roll_or_overshoot() {
        let mut prev_z = ENTRY_CAMERA_Z + 1.0;
        for step in 0..=100 {
            let t = step as f32 * 0.05;
            let s = evaluate(t, false);
            assert!(s.cam_z <= prev_z + 1e-5);
            assert!(s.cam_z >= 0.0);
            prev_z = s.cam_z;
        }
    }

    #[test]
    fn reduced_motion_settles_immediately_to_calm_obsidian() {
        let s = evaluate(0.0, true);
        assert_eq!(s.cam_z, 0.0);
        assert_eq!(s.wave_amp, 0.0);
        assert_eq!(s.dome_alpha, 0.0);
        assert!(s.settled);
    }
}
