"""The Spheradian boot timeline: pure math model shared by Plymouth and wgpu 3D boot.

Implements Path A (real-time 3D GPU awakening in Rust + wgpu, Atmosphere B
obsidian + volumetric sapphire/ice-cyan lighting, camera entering the sphere
into a serene 3D geodesic interior with P0/P1 ergonomic anchors).

Visual tokens and 3D camera/dome parameters are governed by the single source of truth:
  config/includes.chroot/usr/share/spheradianos/boot-handoff.json

Two seamlessly linked stages:
  Stage 0 — Plymouth (early initramfs/kernel boot over DRM/KMS):
    Renders the exact volumetric sapphire 3D sphere at camera z = 3.80 (FOV 52 deg),
    subtle orbital meridian rings, crisp SPHERADIAN wordmark, and 6 honest systemd
    readiness capsules (hollow -> filled). On `spheradian-ready`, converges to the
    exact Frame 0 pose of the real-time wgpu 3D engine so handoff has zero flash/jump.

  Stage 1 — spheradian-boot-3d (real-time Rust + wgpu inside Wayland):
    Act I   (0.00 - 0.95 s) Coalescence : organic harmonic surface waves & luminous core
    Act II  (0.95 - 1.55 s) Calibration : waves damp to pure glass; gimbal rings lock
    Act III (1.55 - 2.75 s) Entry       : zero-roll quintic camera dolly z=3.80 -> 0.00
                                          through the translucent sapphire membrane into
                                          the 3D icosahedral geodesic dome (R = 14.0)
    Act IV  (2.75 - 3.25 s) Settle      : interior horizon + top context bar (universal
                                          search) + persistent 2D minimap settle cleanly;
                                          hands off immediately to SpheradianDE.

Nothing here touches a clock, GPU, or display server, so all invariants are unit-testable.
"""

import json
import math
from pathlib import Path

CONTRACT_PATH = (
    Path(__file__).resolve().parent.parent / "config/includes.chroot/usr/share/spheradianos/boot-handoff.json"
)
CONTRACT = json.loads(CONTRACT_PATH.read_text(encoding="utf-8"))

BRAND_WORDMARK = CONTRACT["brand_wordmark"]  # "SPHERADIAN"
ATMOSPHERE = CONTRACT["atmosphere"]  # "B_obsidian_sapphire"

# --- Shared Palette (Atmosphere B: deep obsidian + volumetric sapphire/ice-cyan) ---
BG_SRGB = tuple(CONTRACT["colors"]["bg"]["srgb"])  # (5, 8, 16) #050810
BG_HORIZON_SRGB = tuple(CONTRACT["colors"]["bg_horizon"]["srgb"])  # (10, 22, 43) #0A162B
# Plymouth truncates float * 255 to uint8, so bias by +0.5/255 for exact pixels.
BG_PLYMOUTH = tuple(round((c + 0.5) / 255.0, 4) for c in BG_SRGB)

COLOR_SURFACE = tuple(CONTRACT["colors"]["surface"]["srgb"])  # #0D1626
COLOR_BORDER = tuple(CONTRACT["colors"]["border"]["srgb"])  # #263E63
COLOR_GRID = tuple(CONTRACT["colors"]["grid"]["srgb"])  # #1D3C66
COLOR_AXIS = tuple(CONTRACT["colors"]["axis"]["srgb"])  # #3A7BD5
COLOR_SAPPHIRE_DEEP = tuple(CONTRACT["colors"]["sapphire_deep"]["srgb"])  # #0E3278
COLOR_SAPPHIRE_MID = tuple(CONTRACT["colors"]["sapphire_mid"]["srgb"])  # #2A7FFF
COLOR_CYAN_RIM = tuple(CONTRACT["colors"]["cyan_rim"]["srgb"])  # #7CE8FF
COLOR_FG = tuple(CONTRACT["colors"]["fg"]["srgb"])  # #EBF3FA
COLOR_FG_MUTED = tuple(CONTRACT["colors"]["fg_muted"]["srgb"])  # #8EA6C4
COLOR_ACCENT = tuple(CONTRACT["colors"]["accent"]["srgb"])  # #4EA8FF

# --- 3D Sphere & Camera Contract (shared with spheradian-boot-3d & SpheradianDE) ---
SPHERE_OUTER_RADIUS = float(CONTRACT["sphere_3d"]["outer_radius"])  # 1.15
ENTRY_CAMERA_Z = float(CONTRACT["sphere_3d"]["entry_camera_z"])  # 3.80
ENTRY_FOV_DEG = float(CONTRACT["sphere_3d"]["entry_fov_deg"])  # 52.0
TRANSIT_FOV_PEAK_DEG = float(CONTRACT["sphere_3d"]["transit_fov_peak_deg"])  # 66.0
INTERIOR_FOV_DEG = float(CONTRACT["sphere_3d"]["interior_fov_deg"])  # 62.0
DOME_RADIUS = float(CONTRACT["sphere_3d"]["dome_radius"])  # 14.0

ACT1_COALESCE_END = float(CONTRACT["sphere_3d"]["acts_seconds"]["coalesce_end"])  # 0.95
ACT2_CALIBRATE_END = float(CONTRACT["sphere_3d"]["acts_seconds"]["calibrate_end"])  # 1.55
ACT3_ENTER_SPHERE_END = float(CONTRACT["sphere_3d"]["acts_seconds"]["enter_sphere_end"])  # 2.75
ACT4_SETTLE_END = float(CONTRACT["sphere_3d"]["acts_seconds"]["settle_end"])  # 3.25

# --- Layout Tokens (shared with SpheradianDE P0 2D Safe Mode & P1 Sphere) -----
TOPBAR_HEIGHT_PX = int(CONTRACT["layout"]["topbar"]["height_px"])
SEARCH_PILL_W_PX = int(CONTRACT["layout"]["topbar"]["search_pill_width_px"])
SEARCH_PILL_H_PX = int(CONTRACT["layout"]["topbar"]["search_pill_height_px"])

MINIMAP_MARGIN_PX = float(CONTRACT["layout"]["minimap_2d"]["margin_px"])
MINIMAP_WIDTH_FRAC = float(CONTRACT["layout"]["minimap_2d"]["width_fraction"])
MINIMAP_MIN_W_PX = float(CONTRACT["layout"]["minimap_2d"]["min_width_px"])
MINIMAP_MAX_W_PX = float(CONTRACT["layout"]["minimap_2d"]["max_width_px"])
MINIMAP_ASPECT = float(CONTRACT["layout"]["minimap_2d"]["aspect_ratio"])

# --- Early Boot (Plymouth) Phases (seconds) -----------------------------------
PRESENCE_END = float(CONTRACT["phases_seconds"]["presence_end"])  # 0.45
IGNITE_END = PRESENCE_END
AWAKEN_END = float(CONTRACT["phases_seconds"]["awaken_end"])  # 1.80
GATHER_END = AWAKEN_END
ORGANIZE_END = float(CONTRACT["phases_seconds"]["organize_end"])  # 3.20
SIGNATURE_START = float(CONTRACT["phases_seconds"]["signature_start"])  # 0.60
SIGNATURE_END = float(CONTRACT["phases_seconds"]["signature_end"])  # 2.40


# --- Sphere Angular Size Match (Plymouth <-> wgpu Frame 0) --------------------
# Exact apparent angular radius of sphere R=1.15 at camera z=3.80 with vertical FOV=52 deg:
#   sin(alpha) = R / z  =>  r_ndc = tan(asin(R / z)) / tan(fov / 2)
# Screen radius in fraction of viewport height = 0.5 * r_ndc.
def sphere_screen_radius_fraction(radius=SPHERE_OUTER_RADIUS, cam_z=ENTRY_CAMERA_Z, fov_deg=ENTRY_FOV_DEG):
    """Exact fraction of viewport height occupied by the 3D sphere's apparent radius."""
    if cam_z <= radius:
        return 1.0
    sin_a = radius / cam_z
    tan_a = sin_a / math.sqrt(max(1e-6, 1.0 - sin_a * sin_a))
    tan_half_fov = math.tan(math.radians(fov_deg * 0.5))
    return 0.5 * (tan_a / tan_half_fov)


# Apparent radius ~0.20 of viewport height (~40% diameter) at default FOV.
SPHERE_REST_HEIGHT_FRAC = sphere_screen_radius_fraction()

# --- Reversible Calm Loop (WCAG 2.3.1 safe, <= 0.65 Hz) -----------------------
ORIGIN_MIN_SCALE = 0.68
ORIGIN_FULL_SCALE = 1.00
ORIGIN_HANDOFF_OPACITY = 1.00  # Full volumetric orb handed directly to wgpu Frame 0!
BREATH = ((0.024, 0.34, 0.0), (0.012, 0.58, 1.1))

# --- Honest Progress Milestones (systemd -> Plymouth status updates) ----------
MILESTONES = (
    ("systemd-journald.service", "logging"),
    ("systemd-udevd.service", "devices"),
    ("systemd-tmpfiles-setup.service", "filesystems"),
    ("dbus.service", "message bus"),
    ("systemd-logind.service", "seats and login"),
    ("systemd-user-sessions.service", "sessions"),
)
HANDOFF_STATUS = CONTRACT["accessibility"]["handoff_status_token"]  # "spheradian-ready"
WAKE_SECONDS = 0.40
ASLEEP_GLOW = 0.38


def clamp(value, low=0.0, high=1.0):
    return max(low, min(high, value))


def smooth(start, end, t):
    """Cubic Hermite smoothstep: zero velocity at both ends."""
    if end <= start:
        return 1.0 if t >= end else 0.0
    u = clamp((t - start) / (end - start))
    return u * u * (3.0 - 2.0 * u)


def smootherstep(start, end, t):
    """Quintic smootherstep: zero velocity and acceleration at both ends."""
    if end <= start:
        return 1.0 if t >= end else 0.0
    u = clamp((t - start) / (end - start))
    return u * u * u * (u * (u * 6.0 - 15.0) + 10.0)


def relative_luminance(rgb):
    """WCAG 2.x relative luminance for an sRGB 8-bit triple."""
    vals = []
    for c in rgb:
        s = c / 255.0
        vals.append(s / 12.92 if s <= 0.04045 else ((s + 0.055) / 1.055) ** 2.4)
    return 0.2126 * vals[0] + 0.7152 * vals[1] + 0.0722 * vals[2]


def contrast_ratio(rgb_a, rgb_b):
    """WCAG 2.x contrast ratio between two sRGB colors."""
    la, lb = relative_luminance(rgb_a), relative_luminance(rgb_b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)


def topbar_rect(width, height):
    """Top context-bar anchor rectangle (x, y, w, h) matching P0 2D & P1 Sphere."""
    _ = height
    return 0.0, 0.0, float(width), float(TOPBAR_HEIGHT_PX)


def minimap_rect(width, height):
    """Persistent 2D minimap rectangle (x, y, w, h) anchored bottom-right."""
    w = clamp(float(width) * MINIMAP_WIDTH_FRAC, MINIMAP_MIN_W_PX, MINIMAP_MAX_W_PX)
    h = round(w / MINIMAP_ASPECT)
    x = max(0.0, float(width) - w - MINIMAP_MARGIN_PX)
    y = max(float(TOPBAR_HEIGHT_PX) + 8.0, float(height) - h - MINIMAP_MARGIN_PX)
    return x, y, w, float(h)


# --- Stage 0 (Plymouth) pure curves -------------------------------------------


def orb_opacity(t, ready=False):
    """Volumetric sapphire sphere ignites cleanly in 0..0.45s and stays solid for wgpu Frame 0."""
    if ready:
        return 1.0
    return smooth(0.0, PRESENCE_END, t)


def orb_scale(t, ready=False):
    """Gentle expansion from 0.68 -> 1.00, converging exactly to 1.00 on handoff."""
    if ready:
        return ORIGIN_FULL_SCALE
    grown = ORIGIN_MIN_SCALE + (ORIGIN_FULL_SCALE - ORIGIN_MIN_SCALE) * smootherstep(0.0, AWAKEN_END, t)
    breath = sum(a * math.sin(2.0 * math.pi * rate * t + phase) for a, rate, phase in BREATH)
    return grown * (1.0 + breath)


def ring_opacity(t, ready=False):
    """Orbital gimbal rings around the sapphire sphere."""
    if ready:
        return 0.85
    return 0.85 * smooth(0.25, AWAKEN_END, t)


def aura_opacity(t, ready=False):
    """Volumetric sapphire radial depth backdrop."""
    if ready:
        return 0.95
    return 0.95 * smooth(0.0, 1.0, t)


def readiness_opacity(t, ready=False):
    """Six honest systemd readiness capsules: visible during boot, clear on wgpu handoff."""
    if ready:
        return 0.0
    return smooth(0.35, 0.95, t)


def wordmark_opacity(t, ready=False):
    """Crisp 'SPHERADIAN' wordmark during Plymouth boot; stays visible into wgpu Act I."""
    if ready:
        return 0.92
    return 0.92 * smooth(SIGNATURE_START, SIGNATURE_START + 0.55, t)


# --- Stage 1 (Real-Time wgpu 3D) Camera & Scene State -------------------------


def camera_3d_state(t, reduced_motion=False):
    """Exact camera & scene parameters for the real-time wgpu 3D boot sequence.

    Matches src/boot-3d/src/scene.rs so Python tests verify every 3D invariant:
      - Frame 0 (t=0): camera at z = 3.80, FOV = 52 deg (matches Plymouth orb).
      - Act III (1.55..2.75 s): smooth zero-roll quintic dolly z = 3.80 -> 0.00.
      - Act IV (2.75..3.25 s): interior geodesic dome + HUD anchors settled at origin.
      - reduced_motion: immediately at settled interior origin, zero motion.
    """
    if reduced_motion:
        return {
            "cam_z": 0.0,
            "fov_deg": INTERIOR_FOV_DEG,
            "wave_amp": 0.0,
            "orb_alpha": 0.0,
            "veil_alpha": 0.0,
            "dome_alpha": 1.0,
            "hud_alpha": 1.0,
            "wordmark_alpha": 0.0,
            "settled": True,
        }

    # Act I -> II: organic harmonic wave amplitude ramps up gently then damps to 0.
    wave_in = smooth(0.0, 0.45, t)
    wave_out = 1.0 - smootherstep(ACT1_COALESCE_END, ACT2_CALIBRATE_END, t)
    wave_amp = 0.085 * wave_in * wave_out

    # Act III: quintic zero-roll camera dolly straight into the sphere center (3.80 -> 0.0).
    entry_u = smootherstep(ACT2_CALIBRATE_END, ACT3_ENTER_SPHERE_END, t)
    cam_z = ENTRY_CAMERA_Z * (1.0 - entry_u)

    # Subtle perceptual FOV breath during transit (52 -> 66 -> 62 deg).
    fov_base = ENTRY_FOV_DEG + (INTERIOR_FOV_DEG - ENTRY_FOV_DEG) * entry_u
    fov_kick = (TRANSIT_FOV_PEAK_DEG - max(ENTRY_FOV_DEG, INTERIOR_FOV_DEG)) * math.sin(
        math.pi * entry_u
    ) ** 2
    fov_deg = fov_base + fov_kick

    # Outer volumetric sphere dissolves as camera crosses membrane (z = 1.45 -> 0.55).
    # Clean monotonic distance-based dissolve: 1.0 for cam_z >= 1.45, 0.0 for cam_z <= 0.55.
    orb_alpha = smooth(0.55, 1.45, cam_z)

    # Soft cool cyan-sapphire Fresnel refractive veil peaks right as camera crosses r = outer_radius.
    membrane_dist = abs(cam_z - SPHERE_OUTER_RADIUS) / 0.58
    veil_alpha = 0.44 * math.exp(-membrane_dist * membrane_dist) if entry_u > 0.01 else 0.0

    # Interior 3D geodesic dome emerges as we cross inside the sphere.
    dome_alpha = smootherstep(0.32, 0.88, entry_u)

    # Ergonomic P0/P1 HUD anchors (top context bar + persistent 2D minimap) settle in Act IV.
    hud_alpha = smootherstep(ACT3_ENTER_SPHERE_END - 0.15, ACT4_SETTLE_END, t)

    # Wordmark visible in Act I, smoothly gone before entering the sphere.
    wordmark_alpha = 0.92 * (1.0 - smooth(ACT1_COALESCE_END - 0.1, ACT2_CALIBRATE_END, t))

    return {
        "cam_z": cam_z,
        "fov_deg": fov_deg,
        "wave_amp": wave_amp,
        "orb_alpha": orb_alpha,
        "veil_alpha": veil_alpha,
        "dome_alpha": dome_alpha,
        "hud_alpha": hud_alpha,
        "wordmark_alpha": wordmark_alpha,
        "settled": t >= ACT4_SETTLE_END,
    }


def still_frame():
    """Reduced-motion Plymouth fallback: calm lit sapphire sphere, zero motion."""
    return {
        "orb_opacity": 1.0,
        "orb_scale": ORIGIN_FULL_SCALE,
        "ring_opacity": 0.85,
        "aura_opacity": 0.95,
        "readiness_opacity": 0.95,
        "wordmark_opacity": 0.92,
    }


def handoff_frame():
    """Exact Plymouth handoff pose matching Frame 0 of real-time wgpu 3D boot."""
    return {
        "orb_opacity": 1.0,
        "orb_scale": ORIGIN_FULL_SCALE,
        "ring_opacity": 0.85,
        "aura_opacity": 0.95,
        "readiness_opacity": 0.0,
        "wordmark_opacity": 0.92,
    }


def readiness(events):
    """Monotonic readiness state for the six real systemd milestones."""
    names = [name for name, _ in MILESTONES]
    awake = [False] * len(names)
    for event in events:
        if event in names:
            awake[names.index(event)] = True
    return awake


def wake_level(t, woke_at):
    if woke_at is None:
        return 0.0
    return smooth(woke_at, woke_at + WAKE_SECONDS, t)
