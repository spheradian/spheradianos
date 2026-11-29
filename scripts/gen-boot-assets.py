#!/usr/bin/env python3
"""Generate Plymouth theme assets for SpheradianOS (Path A — Atmosphere B).

Produces deterministic, stdlib-only procedural 3D-shaded RGBA PNGs and Plymouth
scripts from config/includes.chroot/usr/share/spheradianos/boot-handoff.json:
  - aura.png        : deep obsidian-sapphire volumetric radial depth field
  - orb.png         : ray-sphere shaded translucent sapphire glass orb with deep
                      obsidian body, luminous inner core, internal geodesic light
                      filaments, crisp specular glass highlight, and Fresnel rim
  - ring-back.png   : far arc of 3D-tilted orbital gimbal rings (Z behind orb)
  - ring-front.png  : near arc of 3D-tilted orbital gimbal rings (Z in front of orb)
  - wordmark.png    : crisp geometric "SPHERADIAN" wordmark (#EBF3FA, WCAG AAA)
  - seg-pending.png : hollow readiness capsule (systemd milestone pending)
  - seg-ready.png   : filled luminous sapphire capsule (milestone complete)

Stage 0 (Plymouth) ignites this sculpted 3D sapphire orb during early kernel
boot and converges cleanly on `spheradian-ready` to the exact apparent angular
diameter and lighting of Frame 0 in `spheradian-boot-3d` (real-time Rust + wgpu).
"""

import math
import struct
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import boot_timeline as tl  # noqa: E402

REPO_ROOT = Path(__file__).resolve().parent.parent
THEMES_DIR = REPO_ROOT / "config/includes.chroot/usr/share/plymouth/themes"
BOOTLOADERS_DIR = REPO_ROOT / "config/bootloaders"
ANIM_DIR = THEMES_DIR / "spheradian"
STILL_DIR = THEMES_DIR / "spheradian-still"

# Sphere body occupies ORB_BODY_RATIO of half-sprite so the margin carries bloom.
ORB_BODY_RATIO = 0.76


def write_png(path: Path, width: int, height: int, pixels: bytes) -> None:
    """Write an 8-bit RGBA PNG with stdlib zlib (deterministic)."""
    if len(pixels) != width * height * 4:
        raise ValueError("RGBA pixel buffer size mismatch")
    rows = bytearray()
    stride = width * 4
    for y in range(height):
        rows.append(0)
        rows.extend(pixels[y * stride : (y + 1) * stride])

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(rows), 9))
        + chunk(b"IEND", b"")
    )
    path.write_bytes(png)


def _clamp01(v: float) -> float:
    return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)


def _lin_to_srgb8(v: float) -> int:
    v = _clamp01(v)
    s = 12.92 * v if v <= 0.0031308 else 1.055 * (v ** (1.0 / 2.4)) - 0.055
    return int(round(_clamp01(s) * 255.0))


def make_aura_png(size: int = 160) -> bytes:
    """Deep obsidian-sapphire volumetric radial depth field behind the sphere."""
    buf = bytearray(size * size * 4)
    half = (size - 1) * 0.5
    for y in range(size):
        ny = (y - half) / half
        for x in range(size):
            nx = (x - half) / half
            r = math.hypot(nx, ny)
            if r >= 1.0:
                continue
            core = math.exp(-r * r * 6.5)
            halo = ((1.0 - r) ** 3.0) * 0.42
            lr = 0.008 * halo + 0.025 * core
            lg = 0.055 * halo + 0.190 * core
            lb = 0.240 * halo + 0.620 * core
            alpha = _clamp01(halo * 0.68 + core * 0.52)
            i = (y * size + x) * 4
            buf[i] = _lin_to_srgb8(lr)
            buf[i + 1] = _lin_to_srgb8(lg)
            buf[i + 2] = _lin_to_srgb8(lb)
            buf[i + 3] = int(round(alpha * 255.0))
    return bytes(buf)


def make_orb_png(size: int = 192) -> bytes:
    """Deep translucent obsidian-sapphire 3D glass orb with luminous core & internal ribs."""
    buf = bytearray(size * size * 4)
    half = (size - 1) * 0.5
    # Key light (upper-left-front) & cool cyan back-rim light
    l1x, l1y, l1z = -0.44, 0.58, 0.6855
    l2x, l2y, l2z = 0.64, -0.36, 0.6788
    # Half-vector for crisp glass specular (V = (0, 0, 1))
    h1x, h1y, h1z = l1x, l1y, l1z + 1.0
    h1n = math.sqrt(h1x * h1x + h1y * h1y + h1z * h1z)
    h1x, h1y, h1z = h1x / h1n, h1y / h1n, h1z / h1n

    for y in range(size):
        py = -(y - half) / (half * ORB_BODY_RATIO)
        for x in range(size):
            px = (x - half) / (half * ORB_BODY_RATIO)
            r2 = px * px + py * py
            r = math.sqrt(r2)
            i = (y * size + x) * 4

            if r <= 1.015:
                edge_aa = _clamp01((1.015 - r) / 0.024)
                rc = min(r, 0.9999)
                nx = px / max(r, 1e-6) * rc
                ny = py / max(r, 1e-6) * rc
                nz = math.sqrt(max(0.0, 1.0 - rc * rc))

                # Sharp Schlick Fresnel glass rim (intense luminous ice-cyan at silhouette)
                fresnel = (1.0 - nz) ** 3.6
                fresnel_soft = (1.0 - nz) ** 1.8

                # Subtle wrap diffuse for deep obsidian-sapphire glass depth
                wrap1 = _clamp01((nx * l1x + ny * l1y + nz * l1z + 0.25) / 1.25)
                rim_back = (max(0.0, nx * l2x + ny * l2y + nz * l2z) ** 3.0) * fresnel_soft

                # Concentrated luminous inner sapphire/cyan core (deep inside the glass!)
                # Slightly offset toward light to feel volumetric
                core_r2 = (px * 1.15) ** 2 + (py * 1.15) ** 2
                inner_core = math.exp(-core_r2 * 6.8)
                inner_halo = math.exp(-core_r2 * 2.4) * 0.45

                # Subtle internal organic energy filaments + faint spherical latitude/meridian ribs
                lon = math.atan2(nx, nz)
                lat = math.asin(max(-1.0, min(1.0, ny)))
                rib_eq = math.exp(-((lat / 0.055) ** 2)) * 0.45
                rib_lat = math.exp(-(((abs(lat) - 0.55) / 0.045) ** 2)) * 0.20
                rib_mer = (max(0.0, math.cos(lon * 6.0)) ** 32.0) * 0.26 * (1.0 - abs(ny) * 0.7)
                caustic = (
                    0.5 + 0.5 * math.sin(nx * 5.8 + ny * 4.1 + nz * 3.6) * math.cos(ny * 5.2 - nx * 3.8 + 0.6)
                ) ** 3.2
                internal_light = (rib_eq + rib_lat + rib_mer + caustic * 0.28) * (0.28 + 0.72 * nz)

                # Sharp optical glass specular highlight + secondary rim glint
                ndoth1 = max(0.0, nx * h1x + ny * h1y + nz * h1z)
                spec1 = (ndoth1**140.0) * 1.35 + (ndoth1**24.0) * 0.14

                # Deep obsidian glass body -> royal sapphire depth -> glowing cyan core & Fresnel rim
                lr = (
                    0.0020
                    + 0.0055 * wrap1
                    + 0.025 * inner_halo
                    + 0.240 * inner_core
                    + 0.045 * internal_light
                    + 0.220 * fresnel
                    + 0.080 * rim_back
                    + 0.850 * spec1
                )
                lg = (
                    0.0070
                    + 0.0360 * wrap1
                    + 0.140 * inner_halo
                    + 0.680 * inner_core
                    + 0.250 * internal_light
                    + 0.760 * fresnel
                    + 0.340 * rim_back
                    + 0.960 * spec1
                )
                lb = (
                    0.0280
                    + 0.1450 * wrap1
                    + 0.460 * inner_halo
                    + 1.000 * inner_core
                    + 0.680 * internal_light
                    + 1.000 * fresnel
                    + 0.820 * rim_back
                    + 1.000 * spec1
                )

                body_alpha = _clamp01(0.92 + 0.08 * fresnel + 0.08 * inner_core)
                alpha = body_alpha * edge_aa

                if r > 0.95:
                    bloom = math.exp(-(((r - 0.985) / 0.12) ** 2)) * 0.58
                    alpha = max(alpha, bloom)
                    lr = max(lr, 0.07 * bloom)
                    lg = max(lg, 0.34 * bloom)
                    lb = max(lb, 0.92 * bloom)

                buf[i] = _lin_to_srgb8(lr)
                buf[i + 1] = _lin_to_srgb8(lg)
                buf[i + 2] = _lin_to_srgb8(lb)
                buf[i + 3] = int(round(_clamp01(alpha) * 255.0))
            else:
                d = r - 1.0
                if d < 0.32:
                    bloom = ((1.0 - d / 0.32) ** 3.0) * 0.48
                    buf[i] = _lin_to_srgb8(0.05 * bloom)
                    buf[i + 1] = _lin_to_srgb8(0.28 * bloom)
                    buf[i + 2] = _lin_to_srgb8(0.88 * bloom)
                    buf[i + 3] = int(round(_clamp01(bloom) * 255.0))
    return bytes(buf)


def make_orbital_ring_half_png(
    size: int = 224,
    front_half: bool = True,
) -> bytes:
    """Split 3D-tilted dual orbital gimbal rings into back (behind orb) & front (in front)."""
    buf = bytearray(size * size * 4)
    half = (size - 1) * 0.5
    rings = (
        # (rx_ratio, ry_ratio, tilt_deg, thickness, gain)
        (0.92, 0.27, -15.0, 1.45, 1.00),
        (0.82, 0.36, 20.0, 1.05, 0.58),
    )

    for y in range(size):
        dy = y - half
        for x in range(size):
            dx = x - half
            acc_r = acc_g = acc_b = acc_a = 0.0
            for rx_r, ry_r, tilt_deg, thick, gain in rings:
                ang = math.radians(tilt_deg)
                ca, sa = math.cos(ang), math.sin(ang)
                ux = dx * ca + dy * sa
                uy = -dx * sa + dy * ca
                # Front half = uy >= 0 (passes in front of sphere); back half = uy < 0
                if front_half and uy < -1.5:
                    continue
                if (not front_half) and uy > 1.5:
                    continue
                rx = half * rx_r
                ry = half * ry_r
                inv_rx2 = 1.0 / (rx * rx)
                inv_ry2 = 1.0 / (ry * ry)
                f = ux * ux * inv_rx2 + uy * uy * inv_ry2 - 1.0
                grad = math.hypot(2.0 * ux * inv_rx2, 2.0 * uy * inv_ry2)
                if grad < 1e-6:
                    continue
                dist = abs(f) / grad
                if dist > thick * 4.2:
                    continue
                # Smooth seam blend across uy == 0
                seam = _clamp01((uy + 1.5) / 3.0) if front_half else _clamp01((-uy + 1.5) / 3.0)
                core = _clamp01(1.0 - max(0.0, dist - thick * 0.4) / (thick * 1.1))
                glow = math.exp(-dist * dist / (thick * thick * 3.6)) * 0.48
                depth_t = _clamp01(0.5 + 0.5 * (uy / max(ry, 1.0)))
                depth_gain = (0.30 + 0.70 * depth_t) * gain * seam
                a = _clamp01((core * 0.88 + glow) * depth_gain)
                if a > acc_a:
                    acc_a = a
                    acc_r = max(acc_r, 0.04 + 0.30 * depth_t)
                    acc_g = max(acc_g, 0.22 + 0.65 * depth_t)
                    acc_b = max(acc_b, 0.68 + 0.32 * depth_t)
            if acc_a >= 0.004:
                i = (y * size + x) * 4
                buf[i] = _lin_to_srgb8(acc_r)
                buf[i + 1] = _lin_to_srgb8(acc_g)
                buf[i + 2] = _lin_to_srgb8(acc_b)
                buf[i + 3] = int(round(_clamp01(acc_a) * 255.0))
    return bytes(buf)


def make_capsule_png(width: int, height: int, filled: bool) -> bytes:
    """Honest readiness capsule: hollow sapphire outline (pending) -> glowing filled (ready)."""
    buf = bytearray(width * height * 4)
    r = (height - 2) / 2.0
    cy = (height - 1) / 2.0
    x_left = r + 1.0
    x_right = width - 1.0 - r - 1.0

    for y in range(height):
        for x in range(width):
            cx = min(max(float(x), x_left), x_right)
            d = math.hypot(x - cx, y - cy) - r
            if filled:
                cov = _clamp01(0.65 - d)
                glow = _clamp01(1.0 - abs(y - cy) / max(r, 1.0)) * 0.35
                cr = int(round(tl.COLOR_ACCENT[0] + (tl.COLOR_CYAN_RIM[0] - tl.COLOR_ACCENT[0]) * glow))
                cg = int(round(tl.COLOR_ACCENT[1] + (tl.COLOR_CYAN_RIM[1] - tl.COLOR_ACCENT[1]) * glow))
                cb = int(round(tl.COLOR_ACCENT[2] + (tl.COLOR_CYAN_RIM[2] - tl.COLOR_ACCENT[2]) * glow))
                alpha = cov * 0.96
            else:
                border = _clamp01(1.0 - abs(d + 0.6) / 0.95)
                cr, cg, cb = tl.COLOR_BORDER
                alpha = border * 0.82
            i = (y * width + x) * 4
            buf[i : i + 4] = bytes((cr, cg, cb, int(round(alpha * 255.0))))
    return bytes(buf)


# Crisp geometric stroke font on a 5x7 grid for "SPHERADIAN" (zero external font deps).
GLYPHS = {
    "S": (
        ((1, 0), (4, 0)),
        ((0, 1), (1, 0)),
        ((0, 1), (0, 2.5)),
        ((0, 2.5), (4, 4.0)),
        ((4, 4.0), (4, 6)),
        ((4, 6), (3, 7)),
        ((0, 7), (3, 7)),
    ),
    "P": (
        ((0, 0), (0, 7)),
        ((0, 0), (3.2, 0)),
        ((3.2, 0), (4, 1)),
        ((4, 1), (4, 2.8)),
        ((4, 2.8), (3.2, 3.6)),
        ((0, 3.6), (3.2, 3.6)),
    ),
    "H": (((0, 0), (0, 7)), ((4, 0), (4, 7)), ((0, 3.5), (4, 3.5))),
    "E": (((0, 0), (0, 7)), ((0, 0), (4, 0)), ((0, 3.5), (3.2, 3.5)), ((0, 7), (4, 7))),
    "R": (
        ((0, 0), (0, 7)),
        ((0, 0), (3.2, 0)),
        ((3.2, 0), (4, 1)),
        ((4, 1), (4, 2.7)),
        ((4, 2.7), (3.2, 3.5)),
        ((0, 3.5), (3.2, 3.5)),
        ((2.2, 3.5), (4, 7)),
    ),
    "A": (((0, 7), (2, 0)), ((2, 0), (4, 7)), ((0.8, 4.6), (3.2, 4.6))),
    "D": (
        ((0, 0), (0, 7)),
        ((0, 0), (2.6, 0)),
        ((2.6, 0), (4, 1.5)),
        ((4, 1.5), (4, 5.5)),
        ((4, 5.5), (2.6, 7)),
        ((0, 7), (2.6, 7)),
    ),
    "I": (((0.8, 0), (3.2, 0)), ((2, 0), (2, 7)), ((0.8, 7), (3.2, 7))),
    "N": (((0, 7), (0, 0)), ((0, 0), (4, 7)), ((4, 7), (4, 0))),
    " ": (),
}


def _seg_dist(px: float, py: float, ax: float, ay: float, bx: float, by: float) -> float:
    vx, vy = bx - ax, by - ay
    l2 = vx * vx + vy * vy
    if l2 <= 1e-6:
        return math.hypot(px - ax, py - ay)
    t = _clamp01(((px - ax) * vx + (py - ay) * vy) / l2)
    return math.hypot(px - (ax + t * vx), py - (ay + t * vy))


def make_wordmark_png(text: str = tl.BRAND_WORDMARK, scale: float = 2.6) -> tuple[int, int, bytes]:
    """Crisp anti-aliased uppercase geometric 'SPHERADIAN' wordmark (#EBF3FA, WCAG AAA)."""
    pad_x = 8
    pad_y = 6
    adv = int(round(9.4 * scale))
    glyph_h = int(round(7.0 * scale))
    width = pad_x * 2 + max(1, len(text) - 1) * adv + int(round(4.5 * scale))
    height = pad_y * 2 + glyph_h
    stroke = 0.55 * scale
    buf = bytearray(width * height * 4)

    segs = []
    for idx, ch in enumerate(text):
        ox = pad_x + idx * adv
        for (x0, y0), (x1, y1) in GLYPHS.get(ch, ()):
            segs.append((ox + x0 * scale, pad_y + y0 * scale, ox + x1 * scale, pad_y + y1 * scale))

    cr, cg, cb = tl.COLOR_FG
    for y in range(height):
        for x in range(width):
            best = 999.0
            for ax, ay, bx, by in segs:
                if x < min(ax, bx) - stroke - 3 or x > max(ax, bx) + stroke + 3:
                    continue
                d = _seg_dist(x + 0.5, y + 0.5, ax, ay, bx, by)
                if d < best:
                    best = d
            cov = _clamp01((stroke - best + 0.7) / 1.4)
            if cov > 0.0:
                i = (y * width + x) * 4
                buf[i : i + 4] = bytes((cr, cg, cb, int(round(cov * 255.0))))
    return width, height, bytes(buf)


def build_animated_script() -> str:
    """Plymouth Stage 0: Pure obsidian `#050810` curtain (single unified 3D animation).

    Suppresses kernel/initramfs console text cleanly without playing a separate 2D PNG
    animation before `spheradian-boot-3d`. The ONE real-time 3D GPU animation (with
    Frame-0 synchronized audio) begins cleanly out of `#050810` once Wayland/wgpu starts.
    """
    bg_r, bg_g, bg_b = tl.BG_PLYMOUTH
    milestone_names = ", ".join(f'"{name}"' for name, _ in tl.MILESTONES)

    return f"""// SpheradianOS Boot — Stage 0: Clean Obsidian Curtain (#050810)
// Keeps the display silent and dark until the single real-time 3D wgpu boot
// animation (`spheradian-boot-3d`) ignites with Frame-0 synchronized audio.

Window.SetBackgroundTopColor({bg_r}, {bg_g}, {bg_b});
Window.SetBackgroundBottomColor({bg_r}, {bg_g}, {bg_b});

// Place a near-invisible sprite so Plymouth immediately flushes the #050810 KMS
// scanout buffer and hides SeaBIOS/ISOLINUX text on frame 0 without playing a
// competing 2D animation before `spheradian-boot-3d`.
curtain_sp = Sprite(Image("aura.png").Scale(16, 16));
curtain_sp.SetPosition(Window.GetWidth() / 2 - 8, Window.GetHeight() / 2 - 8, 1);
curtain_sp.SetOpacity(0.01);

MILESTONE_COUNT = {len(tl.MILESTONES)};
milestone_names = [{milestone_names}];
for (m = 0; m < MILESTONE_COUNT; m++) {{
    woke_at[m] = -1.0;
}}

clock = 0.0;
ready = 0;

fun on_refresh() {{
    clock += 0.02;
}}

fun on_status(status) {{
    if (status == "{tl.HANDOFF_STATUS}") {{
        ready = 1;
        return;
    }}
    for (m = 0; m < MILESTONE_COUNT; m++) {{
        if (status == milestone_names[m] && woke_at[m] < 0.0) {{
            woke_at[m] = clock;
        }}
    }}
}}

fun on_quit() {{
    ready = 1;
}}

Plymouth.SetRefreshFunction(on_refresh);
Plymouth.SetUpdateStatusFunction(on_status);
Plymouth.SetQuitFunction(on_quit);
"""


def build_still_script() -> str:
    """Reduced-motion Plymouth fallback: calm lit volumetric sapphire orb, zero motion."""
    bg_r, bg_g, bg_b = tl.BG_PLYMOUTH
    orb_diam_frac = 2.0 * tl.SPHERE_REST_HEIGHT_FRAC
    orb_sprite_frac = orb_diam_frac / ORB_BODY_RATIO

    return f"""// SpheradianOS Boot — Reduced-motion still fallback (WCAG 2.3.3, zero animation)
// Generated by scripts/gen-boot-assets.py from boot-handoff.json v2.0.

Window.SetBackgroundTopColor({bg_r}, {bg_g}, {bg_b});
Window.SetBackgroundBottomColor({bg_r}, {bg_g}, {bg_b});

// Place a near-invisible sprite so Plymouth immediately flushes the #050810 KMS
// scanout buffer and hides SeaBIOS/ISOLINUX text on frame 0 without playing a
// competing 2D animation before `spheradian-boot-3d`.
curtain_sp = Sprite(Image("aura.png").Scale(16, 16));
curtain_sp.SetPosition(Window.GetWidth() / 2 - 8, Window.GetHeight() / 2 - 8, 1);
curtain_sp.SetOpacity(0.01);

W = Window.GetWidth();
H = Window.GetHeight();
CX = W / 2;
CY = H / 2;

aura_size = Math.Int(H * 1.18);
aura_sprite = Sprite(Image("aura.png").Scale(aura_size, aura_size));
aura_sprite.SetPosition(CX - aura_size / 2, CY - aura_size / 2, 1);
aura_sprite.SetOpacity(0.95);

ring_size = Math.Int(H * {orb_diam_frac * 1.56:.5f});
rb = Image("ring-back.png").Scale(ring_size, ring_size);
ring_back_sprite = Sprite(rb);
ring_back_sprite.SetPosition(CX - rb.GetWidth() / 2, CY - rb.GetHeight() / 2, 3);
ring_back_sprite.SetOpacity(0.88);

orb_target = Math.Int(H * {orb_sprite_frac:.5f});
if (orb_target < 96) orb_target = 96;
orb_img = Image("orb.png").Scale(orb_target, orb_target);
orb_sprite = Sprite(orb_img);
orb_sprite.SetPosition(CX - orb_target / 2, CY - orb_target / 2, 10);
orb_sprite.SetOpacity(1.0);

rf = Image("ring-front.png").Scale(ring_size, ring_size);
ring_front_sprite = Sprite(rf);
ring_front_sprite.SetPosition(CX - rf.GetWidth() / 2, CY - rf.GetHeight() / 2, 13);
ring_front_sprite.SetOpacity(0.88);

wm_raw = Image("wordmark.png");
wm_scale = H / 720.0;
if (wm_scale < 0.85) wm_scale = 0.85;
if (wm_scale > 2.2) wm_scale = 2.2;
wm_w = Math.Int(wm_raw.GetWidth() * wm_scale);
wm_h = Math.Int(wm_raw.GetHeight() * wm_scale);
wm_sprite = Sprite(wm_raw.Scale(wm_w, wm_h));
wm_sprite.SetPosition(CX - wm_w / 2, Math.Int(H * 0.785) - wm_h / 2, 18);
wm_sprite.SetOpacity(0.92);

seg_img = Image("seg-ready.png");
seg_w = seg_img.GetWidth();
seg_h = seg_img.GetHeight();
seg_gap = Math.Int(seg_w * 0.45);
seg_count = {len(tl.MILESTONES)};
seg_x0 = CX - (seg_count * seg_w + (seg_count - 1) * seg_gap) / 2;
seg_y = Math.Int(H * 0.855) - seg_h / 2;
for (m = 0; m < seg_count; m++) {{
    sp[m] = Sprite(seg_img);
    sp[m].SetPosition(seg_x0 + m * (seg_w + seg_gap), seg_y, 17);
    sp[m].SetOpacity(0.75);
}}
"""


def theme_files() -> dict[str, bytes]:
    """Return all deterministic Plymouth theme files relative to themes/."""
    aura = make_aura_png(160)
    orb = make_orb_png(192)
    ring_back = make_orbital_ring_half_png(224, front_half=False)
    ring_front = make_orbital_ring_half_png(224, front_half=True)
    wm_w, wm_h, wordmark = make_wordmark_png(tl.BRAND_WORDMARK, scale=2.6)
    seg_pending = make_capsule_png(28, 7, filled=False)
    seg_ready = make_capsule_png(28, 7, filled=True)

    def encode_png(width: int, height: int, pixels: bytes) -> bytes:
        if len(pixels) != width * height * 4:
            raise ValueError("RGBA pixel buffer size mismatch")
        rows = bytearray()
        stride = width * 4
        for y in range(height):
            rows.append(0)
            rows.extend(pixels[y * stride : (y + 1) * stride])

        def chunk(tag: bytes, data: bytes) -> bytes:
            crc = zlib.crc32(tag + data) & 0xFFFFFFFF
            return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

        ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
        return (
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", ihdr)
            + chunk(b"IDAT", zlib.compress(bytes(rows), 9))
            + chunk(b"IEND", b"")
        )

    files: dict[str, bytes] = {
        "spheradian/aura.png": encode_png(160, 160, aura),
        "spheradian/orb.png": encode_png(192, 192, orb),
        "spheradian/ring-back.png": encode_png(224, 224, ring_back),
        "spheradian/ring-front.png": encode_png(224, 224, ring_front),
        "spheradian/wordmark.png": encode_png(wm_w, wm_h, wordmark),
        "spheradian/seg-pending.png": encode_png(28, 7, seg_pending),
        "spheradian/seg-ready.png": encode_png(28, 7, seg_ready),
        "spheradian/spheradian.script": build_animated_script().encode(),
        "spheradian/spheradian.plymouth": (
            b"[Plymouth Theme]\n"
            b"Name=Spheradian\n"
            b"Description=Spheradian volumetric sapphire orb ignition (Path A / Atmosphere B)\n"
            b"ModuleName=script\n\n"
            b"[script]\n"
            b"ImageDir=/usr/share/plymouth/themes/spheradian\n"
            b"ScriptFile=/usr/share/plymouth/themes/spheradian/spheradian.script\n"
        ),
        "spheradian-still/spheradian-still.script": build_still_script().encode(),
        "spheradian-still/spheradian-still.plymouth": (
            b"[Plymouth Theme]\n"
            b"Name=Spheradian Still\n"
            b"Description=Spheradian reduced-motion volumetric sapphire orb (WCAG 2.3.3)\n"
            b"ModuleName=script\n\n"
            b"[script]\n"
            b"ImageDir=/usr/share/plymouth/themes/spheradian\n"
            b"ScriptFile=/usr/share/plymouth/themes/spheradian-still/spheradian-still.script\n"
        ),
    }
    return files


# --- Bootloader menu art (ISOLINUX black curtain & GRUB menu background) ------

ISOLINUX_SIZE = (640, 480)
GRUB_ART_SIZE = (960, 600)
GRUB_SPHERE_CENTRE = (0.5, 0.31)
GRUB_SPHERE_RADIUS = 0.2
GRUB_ART_GAIN = 0.75
_GRUB_SEED_COLOUR = (225, 235, 255)
_GRUB_REGION_COLOURS = (
    (58, 214, 197),
    (74, 163, 255),
    (155, 123, 255),
    (255, 111, 168),
    (255, 179, 71),
    (226, 234, 250),
)


def _png_chunk(kind: bytes, body: bytes) -> bytes:
    checksum = zlib.crc32(kind + body) & 0xFFFFFFFF
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", checksum)


def encode_png_rgb(width: int, height: int, pixels: bytes) -> bytes:
    """8-bit RGB, no interlace, filter 0: a PNG subset both GRUB and vesamenu read."""
    stride = width * 3
    raw = b"".join(b"\x00" + pixels[row * stride : (row + 1) * stride] for row in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + _png_chunk(b"IHDR", header)
        + _png_chunk(b"IDAT", zlib.compress(raw, 9))
        + _png_chunk(b"IEND", b"")
    )


def _add_glow(canvas, width, height, cx, cy, radius, colour, strength):
    reach = int(radius * 3) + 1
    for y in range(max(0, int(cy) - reach), min(height, int(cy) + reach + 1)):
        for x in range(max(0, int(cx) - reach), min(width, int(cx) + reach + 1)):
            d2 = ((x + 0.5 - cx) ** 2 + (y + 0.5 - cy) ** 2) / (radius * radius)
            if d2 < 9:
                weight = strength * math.exp(-d2)
                base = (y * width + x) * 3
                for channel in range(3):
                    canvas[base + channel] += colour[channel] * weight


def render_grub_art() -> bytes:
    """Deterministic gathered-sphere art shown only when the hidden GRUB menu is opened."""
    width, height = GRUB_ART_SIZE
    canvas = [0.0] * (width * height * 3)
    cx, cy = GRUB_SPHERE_CENTRE[0] * width, GRUB_SPHERE_CENTRE[1] * height
    radius = GRUB_SPHERE_RADIUS * height
    meridian_step, dot_step = 30, 10
    parallels = (-60, -30, 0, 30, 60)
    tilt = math.radians(20)
    still_spin = math.radians(18)
    region_span = 360 // len(_GRUB_REGION_COLOURS)
    dots = []
    coords = [
        (lat, lon) for lon in range(0, 360, meridian_step) for lat in range(-90 + dot_step, 90, dot_step)
    ]
    for lat in parallels:
        for lon in range(0, 360, dot_step):
            if lon % meridian_step:
                coords.append((lat, lon))
    for lat_deg, lon_deg in coords:
        lat, lon = math.radians(lat_deg), math.radians(lon_deg)
        around = lon + still_spin
        x = math.cos(lat) * math.sin(around)
        depth = math.cos(lat) * math.cos(around)
        y = math.sin(lat) * math.cos(tilt) - depth * math.sin(tilt)
        z = math.sin(lat) * math.sin(tilt) + depth * math.cos(tilt)
        region = int(math.degrees(lon) % 360) // region_span
        dots.append((z, x, y, _GRUB_REGION_COLOURS[region]))
    for z, x, y, colour in sorted(dots):
        depth_cue = 0.2 + 0.8 * (z + 1) / 2
        _add_glow(canvas, width, height, cx + x * radius, cy - y * radius, 2.2, colour, 0.9 * depth_cue)
    _add_glow(canvas, width, height, cx, cy, radius * 0.09, _GRUB_SEED_COLOUR, 1.0)
    _add_glow(canvas, width, height, cx, cy, radius * 0.3, _GRUB_SEED_COLOUR, 0.25)
    return bytes(int(min(255.0, value * GRUB_ART_GAIN) + 0.5) for value in canvas)


def bootloader_files() -> dict[str, bytes]:
    """Generated bootloader files, as {path relative to config/bootloaders: bytes}."""
    black = bytes(ISOLINUX_SIZE[0] * ISOLINUX_SIZE[1] * 3)
    return {
        "isolinux/splash.png": encode_png_rgb(*ISOLINUX_SIZE, black),
        "grub-pc/spheradian/background.png": encode_png_rgb(*GRUB_ART_SIZE, render_grub_art()),
    }


def generate() -> None:
    ANIM_DIR.mkdir(parents=True, exist_ok=True)
    STILL_DIR.mkdir(parents=True, exist_ok=True)

    expected = theme_files()
    # Remove any stale files in either theme directory
    for d in (ANIM_DIR, STILL_DIR):
        for p in list(d.iterdir()):
            if p.is_file() and str(p.relative_to(THEMES_DIR)) not in expected:
                p.unlink()

    for rel, data in expected.items():
        dst = THEMES_DIR / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_bytes(data)

    total = sum(len(v) for v in expected.values())
    print(f"Generated Atmosphere B Plymouth themes (shared PNGs): {total} bytes ({total / 1024:.2f} KiB)")


if __name__ == "__main__":
    generate()
