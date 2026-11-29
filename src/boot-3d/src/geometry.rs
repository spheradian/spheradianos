//! Procedural 3D geometry builders for `spheradian-boot-3d` (zero external assets).
//!
//! Generates:
//!   - Subdivided icosphere (outer sapphire glass orb + inner luminous core)
//!   - 3D tilted orbital gimbal rings (true depth-occluded 3D ribbons)
//!   - 3D icosahedral geodesic interior dome + calibrated equatorial horizon + cardinal anchors
//!   - 3D volumetric depth motes for physical camera-entry parallax
//!   - Screen-space 2D HUD geometry (SPHERADIAN wordmark + P0/P1 top context bar + 2D minimap)

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec3};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct MeshVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct LineVertex {
    pub pos: [f32; 3],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct MoteVertex {
    pub center: [f32; 3],
    pub offset: [f32; 2],
    pub size: f32,
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct HudVertex {
    pub pos: [f32; 2], // NDC [-1, 1]
    pub color: [f32; 4],
}

/// Build a unit-radius subdivided icosphere (subdiv=4 -> 2562 verts, 5120 tris).
pub fn build_icosphere(subdivisions: u32) -> (Vec<MeshVertex>, Vec<u32>) {
    let phi = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let mut positions: Vec<Vec3> = vec![
        Vec3::new(-1.0, phi, 0.0),
        Vec3::new(1.0, phi, 0.0),
        Vec3::new(-1.0, -phi, 0.0),
        Vec3::new(1.0, -phi, 0.0),
        Vec3::new(0.0, -1.0, phi),
        Vec3::new(0.0, 1.0, phi),
        Vec3::new(0.0, -1.0, -phi),
        Vec3::new(0.0, 1.0, -phi),
        Vec3::new(phi, 0.0, -1.0),
        Vec3::new(phi, 0.0, 1.0),
        Vec3::new(-phi, 0.0, -1.0),
        Vec3::new(-phi, 0.0, 1.0),
    ]
    .into_iter()
    .map(|v| v.normalize())
    .collect();

    let mut indices: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    for _ in 0..subdivisions {
        let mut midpoint_cache: HashMap<(u32, u32), u32> = HashMap::new();
        let mut next_indices = Vec::with_capacity(indices.len() * 4);
        let mut get_mid = |a: u32, b: u32, pos: &mut Vec<Vec3>| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&idx) = midpoint_cache.get(&key) {
                return idx;
            }
            let mid = (pos[a as usize] + pos[b as usize]).normalize();
            let idx = pos.len() as u32;
            pos.push(mid);
            midpoint_cache.insert(key, idx);
            idx
        };

        for [a, b, c] in indices {
            let ab = get_mid(a, b, &mut positions);
            let bc = get_mid(b, c, &mut positions);
            let ca = get_mid(c, a, &mut positions);
            next_indices.push([a, ab, ca]);
            next_indices.push([b, bc, ab]);
            next_indices.push([c, ca, bc]);
            next_indices.push([ab, bc, ca]);
        }
        indices = next_indices;
    }

    let verts = positions
        .into_iter()
        .map(|p| MeshVertex {
            pos: p.to_array(),
            normal: p.to_array(),
            color: [1.0, 1.0, 1.0, 1.0],
        })
        .collect();
    let flat_indices: Vec<u32> = indices.into_iter().flatten().collect();
    (verts, flat_indices)
}

/// Build a thin 3D luminous orbital gimbal ring ribbon around the sphere.
pub fn build_orbital_ring(
    radius: f32,
    half_width: f32,
    tilt_x_deg: f32,
    tilt_z_deg: f32,
    segments: u32,
    color: [f32; 4],
) -> (Vec<MeshVertex>, Vec<u32>) {
    let rot = Mat3::from_rotation_z(tilt_z_deg.to_radians())
        * Mat3::from_rotation_x(tilt_x_deg.to_radians());
    let mut verts = Vec::with_capacity((segments as usize + 1) * 2);
    let mut indices = Vec::with_capacity(segments as usize * 6);

    for i in 0..=segments {
        let theta = (i as f32 / segments as f32) * TAU;
        let (st, ct) = theta.sin_cos();
        let radial = Vec3::new(ct, 0.0, st);
        let p_in = rot * (radial * (radius - half_width));
        let p_out = rot * (radial * (radius + half_width));
        let n = (rot * Vec3::Y).normalize();
        // Subtle azimuthal energy shimmer along the ring
        let pulse = 0.72 + 0.28 * (theta * 2.0 + 0.7).sin();
        let c = [
            color[0] * pulse,
            color[1] * pulse,
            color[2] * pulse,
            color[3],
        ];
        verts.push(MeshVertex {
            pos: p_in.to_array(),
            normal: n.to_array(),
            color: c,
        });
        verts.push(MeshVertex {
            pos: p_out.to_array(),
            normal: n.to_array(),
            color: c,
        });
    }

    for i in 0..segments {
        let base = i * 2;
        indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
    }
    (verts, indices)
}

/// Build the serene 3D Interior Geodesic Dome (icosahedral mesh + horizon + cardinal landmarks).
///
/// Designed specifically to give unmistakable 3D spatial grounding while preserving WCAG AAA
/// contrast in the central workspace (no distracting visual noise behind windows).
pub fn build_geodesic_dome(radius: f32) -> Vec<LineVertex> {
    let mut lines = Vec::new();

    // 1. Subdivided icosahedral geodesic mesh (subdiv = 2 -> elegant 3D triangular dome)
    let (iso_verts, iso_idx) = build_icosphere(2);
    let mut edges: HashMap<(u32, u32), ()> = HashMap::new();
    for tri in iso_idx.as_chunks::<3>().0 {
        let pairs = [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])];
        for (a, b) in pairs {
            let key = if a < b { (a, b) } else { (b, a) };
            if edges.insert(key, ()).is_some() {
                continue;
            }
            let pa = Vec3::from_array(iso_verts[a as usize].pos);
            let pb = Vec3::from_array(iso_verts[b as usize].pos);
            let mid_lat = ((pa.y + pb.y) * 0.5).abs();
            // Brighter near horizon, gently attenuated toward poles & far distance
            let lat_gain = 1.0 - 0.58 * mid_lat;
            // Atmosphere B dome_grid (#1D3C66 linear-ish balanced for additive/alpha lines)
            let ca = [0.055 * lat_gain, 0.165 * lat_gain, 0.360 * lat_gain, 0.44 * lat_gain];
            lines.push(LineVertex {
                pos: (pa * radius).to_array(),
                color: ca,
            });
            lines.push(LineVertex {
                pos: (pb * radius).to_array(),
                color: ca,
            });
        }
    }

    // 2. Calibrated Equatorial Horizon Ring + secondary latitude reference rings (±24°, ±64°)
    let eq_segs = 128_u32;
    let rings = [
        (0.0_f32, [0.16, 0.50, 0.96, 0.72]),    // Primary equatorial horizon
        (24.0_f32, [0.06, 0.22, 0.48, 0.30]),   // Upper workspace guide
        (-24.0_f32, [0.06, 0.22, 0.48, 0.30]),  // Lower workspace guide
        (64.0_f32, [0.09, 0.34, 0.72, 0.38]),   // Zenith polar crown
        (-64.0_f32, [0.09, 0.34, 0.72, 0.38]),  // Nadir polar crown
    ];
    for (deg, color) in rings {
        let phi = deg.to_radians();
        let y = radius * phi.sin();
        let r = radius * phi.cos();
        for s in 0..eq_segs {
            let t0 = (s as f32 / eq_segs as f32) * TAU;
            let t1 = ((s + 1) as f32 / eq_segs as f32) * TAU;
            lines.push(LineVertex {
                pos: [r * t0.sin(), y, -r * t0.cos()],
                color,
            });
            lines.push(LineVertex {
                pos: [r * t1.sin(), y, -r * t1.cos()],
                color,
            });
        }
    }

    // 3. Four Cardinal Meridian Arcs & Horizon Sector Beacons (N / E / S / W)
    for c in 0..4 {
        let theta = (c as f32) * (PI * 0.5);
        let is_forward = c == 0; // -Z forward anchor
        let m_color = if is_forward {
            [0.24, 0.68, 1.0, 0.54]
        } else {
            [0.10, 0.34, 0.72, 0.34]
        };
        let segs = 48_u32;
        let min_phi = -64.0_f32.to_radians();
        let max_phi = 64.0_f32.to_radians();
        for s in 0..segs {
            let p0 = min_phi + (s as f32 / segs as f32) * (max_phi - min_phi);
            let p1 = min_phi + ((s + 1) as f32 / segs as f32) * (max_phi - min_phi);
            let v0 = [
                radius * p0.cos() * theta.sin(),
                radius * p0.sin(),
                -radius * p0.cos() * theta.cos(),
            ];
            let v1 = [
                radius * p1.cos() * theta.sin(),
                radius * p1.sin(),
                -radius * p1.cos() * theta.cos(),
            ];
            lines.push(LineVertex { pos: v0, color: m_color });
            lines.push(LineVertex { pos: v1, color: m_color });
        }

        // Horizon beacon tick slightly closer (radius * 0.96) for crisp spatial landmarking
        let b_r = radius * 0.97;
        let tick_h = 0.65;
        let bx = b_r * theta.sin();
        let bz = -b_r * theta.cos();
        let beacon_col = [0.48, 0.91, 1.0, 0.85];
        lines.push(LineVertex {
            pos: [bx, -tick_h, bz],
            color: beacon_col,
        });
        lines.push(LineVertex {
            pos: [bx, tick_h, bz],
            color: beacon_col,
        });
    }

    lines
}

/// Build 3D volumetric starlight/spatial depth motes in concentric shells around the sphere.
pub fn build_depth_motes(count: usize, max_radius: f32) -> (Vec<MoteVertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(count * 4);
    let mut indices = Vec::with_capacity(count * 6);
    let mut seed: u32 = 0x5F37_59DF;
    let mut next_f32 = || -> f32 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed as f32) / (u32::MAX as f32)
    };

    let golden_angle = PI * (3.0 - 5.0_f32.sqrt());
    for i in 0..count {
        let u = (i as f32 + 0.5) / (count as f32);
        let y = 1.0 - 2.0 * u;
        let rad_xy = (1.0 - y * y).max(0.0).sqrt();
        let theta = golden_angle * (i as f32) + next_f32() * 0.35;
        // Distribute motes between r = 1.65 (outside orb) and max_radius * 0.94 (inside dome)
        let shell_r = 1.65 + (max_radius * 0.94 - 1.65) * next_f32().powf(0.72);
        let center = [
            shell_r * rad_xy * theta.cos(),
            shell_r * y,
            shell_r * rad_xy * theta.sin(),
        ];
        // Avoid placing motes directly on the camera flight line (x^2 + y^2 < 0.35^2, z > 0)
        if center[2] > 0.0 && (center[0] * center[0] + center[1] * center[1]) < 0.35 * 0.35 {
            continue;
        }
        let size = 0.018 + 0.026 * next_f32();
        let tint = next_f32();
        let color = if tint > 0.65 {
            [0.48, 0.91, 1.0, 0.72] // Ice-cyan mote
        } else {
            [0.24, 0.58, 1.0, 0.55] // Sapphire mote
        };

        let base = verts.len() as u32;
        let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        for offset in corners {
            verts.push(MoteVertex {
                center,
                offset,
                size,
                color,
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (verts, indices)
}

// --- Screen-Space 2D HUD & Geometric Wordmark Builder -------------------------

fn px_to_ndc(x: f32, y: f32, w: f32, h: f32) -> [f32; 2] {
    [(x / w) * 2.0 - 1.0, 1.0 - (y / h) * 2.0]
}

type GlyphSegment = ((f32, f32), (f32, f32));

#[allow(clippy::too_many_arguments)]
fn push_thick_segment(
    verts: &mut Vec<HudVertex>,
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    half_thick: f32,
    w: f32,
    h: f32,
    color: [f32; 4],
) {
    let dx = bx - ax;
    let dy = by - ay;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-4 {
        return;
    }
    let nx = -dy / len * half_thick;
    let ny = dx / len * half_thick;
    let p0 = px_to_ndc(ax + nx, ay + ny, w, h);
    let p1 = px_to_ndc(ax - nx, ay - ny, w, h);
    let p2 = px_to_ndc(bx - nx, by - ny, w, h);
    let p3 = px_to_ndc(bx + nx, by + ny, w, h);
    verts.push(HudVertex { pos: p0, color });
    verts.push(HudVertex { pos: p1, color });
    verts.push(HudVertex { pos: p2, color });
    verts.push(HudVertex { pos: p0, color });
    verts.push(HudVertex { pos: p2, color });
    verts.push(HudVertex { pos: p3, color });
}

fn glyph_segments(ch: char) -> &'static [GlyphSegment] {
    match ch {
        'S' => &[
            ((1.0, 0.0), (4.0, 0.0)),
            ((0.0, 1.0), (1.0, 0.0)),
            ((0.0, 1.0), (0.0, 2.5)),
            ((0.0, 2.5), (4.0, 4.0)),
            ((4.0, 4.0), (4.0, 6.0)),
            ((4.0, 6.0), (3.0, 7.0)),
            ((0.0, 7.0), (3.0, 7.0)),
        ],
        'P' => &[
            ((0.0, 0.0), (0.0, 7.0)),
            ((0.0, 0.0), (3.2, 0.0)),
            ((3.2, 0.0), (4.0, 1.0)),
            ((4.0, 1.0), (4.0, 2.8)),
            ((4.0, 2.8), (3.2, 3.6)),
            ((0.0, 3.6), (3.2, 3.6)),
        ],
        'H' => &[
            ((0.0, 0.0), (0.0, 7.0)),
            ((4.0, 0.0), (4.0, 7.0)),
            ((0.0, 3.5), (4.0, 3.5)),
        ],
        'E' => &[
            ((0.0, 0.0), (0.0, 7.0)),
            ((0.0, 0.0), (4.0, 0.0)),
            ((0.0, 3.5), (3.2, 3.5)),
            ((0.0, 7.0), (4.0, 7.0)),
        ],
        'R' => &[
            ((0.0, 0.0), (0.0, 7.0)),
            ((0.0, 0.0), (3.2, 0.0)),
            ((3.2, 0.0), (4.0, 1.0)),
            ((4.0, 1.0), (4.0, 2.7)),
            ((4.0, 2.7), (3.2, 3.5)),
            ((0.0, 3.5), (3.2, 3.5)),
            ((2.2, 3.5), (4.0, 7.0)),
        ],
        'A' => &[
            ((0.0, 7.0), (2.0, 0.0)),
            ((2.0, 0.0), (4.0, 7.0)),
            ((0.8, 4.6), (3.2, 4.6)),
        ],
        'D' => &[
            ((0.0, 0.0), (0.0, 7.0)),
            ((0.0, 0.0), (2.6, 0.0)),
            ((2.6, 0.0), (4.0, 1.5)),
            ((4.0, 1.5), (4.0, 5.5)),
            ((4.0, 5.5), (2.6, 7.0)),
            ((0.0, 7.0), (2.6, 7.0)),
        ],
        'I' => &[
            ((0.8, 0.0), (3.2, 0.0)),
            ((2.0, 0.0), (2.0, 7.0)),
            ((0.8, 7.0), (3.2, 7.0)),
        ],
        'N' => &[
            ((0.0, 7.0), (0.0, 0.0)),
            ((0.0, 0.0), (4.0, 7.0)),
            ((4.0, 7.0), (4.0, 0.0)),
        ],
        _ => &[],
    }
}

/// Build the geometric "SPHERADIAN" wordmark matching Plymouth's exact coordinates.
pub fn build_wordmark_hud(width: f32, height: f32, alpha: f32) -> Vec<HudVertex> {
    let mut verts = Vec::new();
    if alpha <= 0.005 {
        return verts;
    }
    let text = "SPHERADIAN";
    let wm_scale = (height / 720.0).clamp(0.85, 2.2) * 2.6;
    let adv = 9.4 * wm_scale;
    let total_w = (text.len() - 1) as f32 * adv + 4.5 * wm_scale;
    let glyph_h = 7.0 * wm_scale;
    let x0 = width * 0.5 - total_w * 0.5;
    let y0 = height * 0.785 - glyph_h * 0.5;
    let half_stroke = 0.55 * wm_scale;
    // #EBF3FA linear
    let color = [0.831, 0.896, 0.956, alpha];

    for (idx, ch) in text.chars().enumerate() {
        let ox = x0 + (idx as f32) * adv;
        for &((ax, ay), (bx, by)) in glyph_segments(ch) {
            push_thick_segment(
                &mut verts,
                ox + ax * wm_scale,
                y0 + ay * wm_scale,
                ox + bx * wm_scale,
                y0 + by * wm_scale,
                half_stroke,
                width,
                height,
                color,
            );
        }
    }
    verts
}

