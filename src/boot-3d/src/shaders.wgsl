// SpheradianOS Real-Time 3D Boot Shaders (Path A / Atmosphere B)
// Clean-room WGSL: Obsidian depth + volumetric sapphire/ice-cyan organic glass sphere
// + 3D orbital gimbal rings + interior icosahedral geodesic dome + ergonomic P0/P1 HUD.

struct Globals {
    view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,    // xyz = camera pos, w = time
    params0: vec4<f32>,    // x = wave_amp, y = orb_alpha, z = ring_alpha, w = veil_alpha
    params1: vec4<f32>,    // x = dome_alpha, y = mote_alpha, z = aspect, w = hud_alpha
    ring_rot: mat4x4<f32>, // dynamic orbital ring calibration transform
};

@group(0) @binding(0)
var<uniform> g: Globals;

// ============================================================================
// 1. FULLSCREEN VOLUMETRIC BACKDROP & MEMBRANE REFRACTIVE VEIL
// ============================================================================

struct FullscreenOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_backdrop(@builtin(vertex_index) vid: u32) -> FullscreenOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(3.0, 1.0),
    );
    var out: FullscreenOut;
    let p = pos[vid];
    out.clip_pos = vec4<f32>(p, 0.9999, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

@fragment
fn fs_backdrop(in: FullscreenOut) -> @location(0) vec4<f32> {
    // Aspect-corrected centered coordinates
    let centered = vec2<f32>((in.uv.x - 0.5) * g.params1.z, in.uv.y - 0.5);
    let r = length(centered);

    // Base deep obsidian (#050810 linear)
    var col = vec3<f32>(0.001518, 0.002428, 0.005182);

    // Exterior volumetric sapphire aura behind the orb (matches Plymouth aura.png seamlessly)
    let orb_a = g.params0.y;
    let aura_core = exp(-r * r * 9.5);
    let aura_halo = pow(max(0.0, 1.0 - r * 1.55), 3.0) * 0.28;
    let ext_aura = vec3<f32>(0.006, 0.042, 0.190) * aura_halo
                 + vec3<f32>(0.020, 0.155, 0.520) * aura_core * 0.48;
    col += ext_aura * orb_a;

    // Interior serene horizon depth gradient inside the geodesic dome (Acts III-IV)
    // Rich obsidian-sapphire equatorial glow at periphery, dark calm center for WCAG AAA windows!
    let dome_a = g.params1.x;
    let horizon_band = exp(-pow((in.uv.y - 0.5) / 0.20, 2.0));
    let edge_vignette = smoothstep(0.18, 1.10, r);
    let int_glow = vec3<f32>(0.0038, 0.0145, 0.0460) * horizon_band * (0.40 + 0.60 * edge_vignette);
    col += int_glow * dome_a;

    // Membrane transit Fresnel refractive veil (soft cool cyan-sapphire halo around lens edge,
    // NEVER a blinding white flash!)
    let veil = g.params0.w;
    if (veil > 0.001) {
        let ring_wave = exp(-pow((r - 0.42) / 0.32, 2.0));
        let edge_sheen = smoothstep(0.08, 0.95, r);
        let veil_col = vec3<f32>(0.075, 0.360, 0.880) * edge_sheen
                     + vec3<f32>(0.220, 0.780, 1.000) * ring_wave * 0.65;
        col += veil_col * veil;
    }

    return vec4<f32>(col, 1.0);
}

// ============================================================================
// 2. REAL-TIME PROCEDURAL ORGANIC SAPPHIRE GLASS SPHERE (Acts I-III)
// ============================================================================

struct MeshIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
};

struct OrbOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) local_dir: vec3<f32>,
};

fn harmonic_disp(p: vec3<f32>, t: f32) -> f32 {
    // Smooth silky multi-harmonic liquid-glass surface tension waves
    let w1 = sin(p.x * 3.0 + t * 2.5) * cos(p.y * 2.8 - t * 2.0) * cos(p.z * 2.6 + t * 1.6);
    let w2 = sin(p.y * 4.6 + p.z * 3.8 - t * 3.0) * 0.34;
    let w3 = cos(p.z * 4.2 - p.x * 3.5 + t * 2.2) * 0.26;
    return w1 + w2 + w3;
}

@vertex
fn vs_orb(in: MeshIn) -> OrbOut {
    let t = g.cam_pos.w;
    let amp = g.params0.x;
    let dir = normalize(in.pos);

    // Gentle axial precession during Act I, smoothly aligned for Act II-III
    let spin = t * 0.24;
    let cs = cos(spin);
    let sn = sin(spin);
    let p_rot = vec3<f32>(dir.x * cs + dir.z * sn, dir.y, -dir.x * sn + dir.z * cs);

    let d = harmonic_disp(p_rot, t) * amp;
    let scale = g.params1.w;
    let displaced = dir * ((1.0 + d) * scale);

    // Finite-difference displaced normal on tangent plane for liquid-glass specular ripples
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(dir.y) > 0.92) {
        up = vec3<f32>(1.0, 0.0, 0.0);
    }
    let t1 = normalize(cross(up, dir));
    let t2 = cross(dir, t1);
    let eps = 0.03;
    let d1 = harmonic_disp(normalize(p_rot + t1 * eps), t) * amp;
    let d2 = harmonic_disp(normalize(p_rot + t2 * eps), t) * amp;
    let p1 = normalize(dir + t1 * eps) * ((1.0 + d1) * scale);
    let p2 = normalize(dir + t2 * eps) * ((1.0 + d2) * scale);
    let n_disp = normalize(cross(p1 - displaced, p2 - displaced));
    // Ensure outward-facing normal
    let n_out = select(-n_disp, n_disp, dot(n_disp, dir) > 0.0);

    var out: OrbOut;
    out.clip_pos = g.view_proj * vec4<f32>(displaced, 1.0);
    out.world_pos = displaced;
    out.world_normal = n_out;
    out.local_dir = p_rot;
    return out;
}

@fragment
fn fs_orb(in: OrbOut) -> @location(0) vec4<f32> {
    let alpha_scale = g.params0.y;
    if (alpha_scale <= 0.004) {
        discard;
    }

    let t = g.cam_pos.w;
    let n = normalize(in.world_normal);
    let v = normalize(g.cam_pos.xyz - in.world_pos);
    let ndotv = max(0.0, dot(n, v));

    // Key & cool cyan rim lights matching Plymouth Frame 0
    let l1 = normalize(vec3<f32>(-0.44, 0.58, 0.6855));
    let l2 = normalize(vec3<f32>(0.64, -0.36, 0.6788));
    let h1 = normalize(l1 + v);

    // Sharp Schlick Fresnel optical glass rim
    let fresnel = pow(1.0 - ndotv, 3.4);
    let fresnel_soft = pow(1.0 - ndotv, 1.7);

    // Wrap diffuse in deep obsidian-sapphire glass
    let wrap1 = clamp((dot(n, l1) + 0.25) / 1.25, 0.0, 1.0);
    let rim_back = pow(max(0.0, dot(n, l2)), 3.0) * fresnel_soft;

    // Concentrated volumetric luminous inner core visible through the dark glass
    let core_r2 = 1.0 - ndotv * ndotv;
    let inner_core = exp(-core_r2 * 5.8);
    let inner_halo = exp(-core_r2 * 2.1) * 0.45;

    // Internal glowing spherical latitude/meridian ribs + animated sapphire caustics
    let ld = normalize(in.local_dir);
    let lat = asin(clamp(ld.y, -1.0, 1.0));
    let lon = atan2(ld.x, ld.z);
    let rib_eq = exp(-pow(lat / 0.052, 2.0)) * 0.46;
    let rib_lat = exp(-pow((abs(lat) - 0.55) / 0.042, 2.0)) * 0.22;
    let rib_mer = pow(max(0.0, cos(lon * 6.0)), 32.0) * 0.28 * (1.0 - abs(ld.y) * 0.68);
    let caustic_raw = 0.5 + 0.5 * sin(ld.x * 5.8 + ld.y * 4.1 + ld.z * 3.6 + t * 1.4)
                                * cos(ld.y * 5.2 - ld.x * 3.8 + 0.6 - t * 1.1);
    let caustic = pow(caustic_raw, 3.0);
    let internal_light = (rib_eq + rib_lat + rib_mer + caustic * 0.34) * (0.28 + 0.72 * ndotv);

    // Crisp optical glass specular highlight
    let ndoth1 = max(0.0, dot(n, h1));
    let spec1 = pow(ndoth1, 130.0) * 1.40 + pow(ndoth1, 22.0) * 0.14;

    var col = vec3<f32>(0.0020, 0.0070, 0.0280)
            + vec3<f32>(0.0055, 0.0360, 0.1450) * wrap1
            + vec3<f32>(0.025, 0.140, 0.460) * inner_halo
            + vec3<f32>(0.240, 0.680, 1.000) * inner_core
            + vec3<f32>(0.045, 0.250, 0.680) * internal_light
            + vec3<f32>(0.220, 0.760, 1.000) * fresnel
            + vec3<f32>(0.080, 0.340, 0.820) * rim_back
            + vec3<f32>(0.850, 0.960, 1.000) * spec1;

    let body_a = clamp(0.88 + 0.12 * fresnel + 0.10 * inner_core, 0.0, 1.0);
    return vec4<f32>(col, body_a * alpha_scale);
}

// ============================================================================
// 3. 3D LUMINOUS ORBITAL GIMBAL RINGS (True depth occlusion around sphere)
// ============================================================================

struct RingOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) world_z: f32,
};

@vertex
fn vs_ring(in: MeshIn) -> RingOut {
    let p = (g.ring_rot * vec4<f32>(in.pos, 1.0)).xyz;
    var out: RingOut;
    out.clip_pos = g.view_proj * vec4<f32>(p, 1.0);
    out.color = in.color;
    out.world_z = p.z;
    return out;
}

@fragment
fn fs_ring(in: RingOut) -> @location(0) vec4<f32> {
    let ra = g.params0.z;
    if (ra <= 0.004) {
        discard;
    }
    // Front arc (z > 0) brighter ice-cyan, far arc (z < 0) deeper sapphire
    let depth_t = clamp(0.5 + in.world_z * 0.35, 0.18, 1.0);
    let col = in.color.rgb * (0.35 + 0.85 * depth_t);
    return vec4<f32>(col, in.color.a * ra * (0.40 + 0.60 * depth_t));
}

// ============================================================================
// 4. 3D INTERIOR ICOSAHEDRAL GEODESIC DOME & EQUATORIAL HORIZON
// ============================================================================

struct LineIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct LineOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) dist: f32,
};

@vertex
fn vs_dome(in: LineIn) -> LineOut {
    var out: LineOut;
    out.clip_pos = g.view_proj * vec4<f32>(in.pos, 1.0);
    out.color = in.color;
    out.dist = length(in.pos - g.cam_pos.xyz);
    return out;
}

@fragment
fn fs_dome(in: LineOut) -> @location(0) vec4<f32> {
    let da = g.params1.x;
    if (da <= 0.004) {
        discard;
    }
    let fog = clamp(1.18 - in.dist / 24.0, 0.22, 1.0);
    return vec4<f32>(in.color.rgb * fog, in.color.a * da * fog);
}

// ============================================================================
// 5. 3D VOLUMETRIC DEPTH MOTES (Parallax sensation of entering the sphere)
// ============================================================================

struct MoteIn {
    @location(0) center: vec3<f32>,
    @location(1) offset: vec2<f32>,
    @location(2) size: f32,
    @location(3) color: vec4<f32>,
};

struct MoteOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_mote(in: MoteIn) -> MoteOut {
    // Billboard aligned to world XY (camera always looks along -Z with zero roll)
    let p = in.center + vec3<f32>(in.offset.x * in.size, in.offset.y * in.size, 0.0);
    let dist = length(in.center - g.cam_pos.xyz);
    // Fade out gently if too close to camera lens
    let near_fade = smoothstep(0.35, 1.4, dist);
    let far_fade = clamp(1.15 - dist / 18.0, 0.15, 1.0);
    var out: MoteOut;
    out.clip_pos = g.view_proj * vec4<f32>(p, 1.0);
    out.uv = in.offset;
    out.color = vec4<f32>(in.color.rgb, in.color.a * near_fade * far_fade);
    return out;
}

@fragment
fn fs_mote(in: MoteOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    if (r2 > 1.0) {
        discard;
    }
    let glow = exp(-r2 * 4.2);
    return vec4<f32>(in.color.rgb, in.color.a * glow * g.params1.y);
}

// ============================================================================
// 6. CRISP 2D SCREEN-SPACE HUD & WORDMARK OVERLAY
// ============================================================================

struct HudIn {
    @location(0) pos: vec2<f32>,
    @location(1) color: vec4<f32>,
};

struct HudOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_hud(in: HudIn) -> HudOut {
    var out: HudOut;
    out.clip_pos = vec4<f32>(in.pos, 0.0, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_hud(in: HudOut) -> @location(0) vec4<f32> {
    return in.color;
}
