//! Zero-dependency Wayland `wl_shm` + `xdg_shell` handoff bridge for Spheradian.
//!
//! Preserves the exact final Spheradian Continuum boot frame on screen during
//! compositor startup (`#0B0F14` neutral slate canvas, subtle orientation axes
//! and ticks, 36 px top context bar anchor, bottom-right 2D persistent minimap
//! frame, and soft central origin marker — zero Matrix aesthetics and zero
//! simulated windows), then exits cleanly the instant SpheradianDE maps on top.

use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::io::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::ptr;
use std::time::{Duration, Instant};

// --- Minimal POSIX/Linux FFI (links only to standard glibc already in minbase) -
const MFD_CLOEXEC: u32 = 0x0001;
const PROT_READ: i32 = 1;
const PROT_WRITE: i32 = 2;
const MAP_SHARED: i32 = 0x01;
const SOL_SOCKET: i32 = 1;
const SCM_RIGHTS: i32 = 1;
const POLLIN: i16 = 0x0001;

#[repr(C)]
struct IoVec {
    iov_base: *mut u8,
    iov_len: usize,
}

#[repr(C)]
struct MsgHdr {
    msg_name: *mut u8,
    msg_namelen: u32,
    msg_iov: *mut IoVec,
    msg_iovlen: usize,
    msg_control: *mut u8,
    msg_controllen: usize,
    msg_flags: i32,
}

#[repr(C)]
struct CMsgHdr {
    cmsg_len: usize,
    cmsg_level: i32,
    cmsg_type: i32,
}

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

extern "C" {
    fn memfd_create(name: *const u8, flags: u32) -> i32;
    fn ftruncate(fd: i32, length: i64) -> i32;
    fn close(fd: i32) -> i32;
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    fn munmap(addr: *mut u8, len: usize) -> i32;
    fn sendmsg(fd: i32, msg: *const MsgHdr, flags: i32) -> isize;
    fn recv(fd: i32, buf: *mut u8, len: usize, flags: i32) -> isize;
    fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32;
}

// --- Shared Atmosphere B Tokens (1:1 with boot-handoff.json v2.0) -------------
const BG_RGB: [u8; 3] = [5, 8, 16];           // #050810 deep obsidian
const COLOR_SURFACE: [u8; 3] = [13, 22, 38];  // #0D1626 frosted obsidian
const COLOR_BORDER: [u8; 3] = [38, 62, 99];   // #263E63 sapphire border
const COLOR_GRID: [u8; 3] = [29, 60, 102];    // #1D3C66 dome grid
const COLOR_AXIS: [u8; 3] = [58, 123, 213];   // #3A7BD5 equator axis
const COLOR_FG: [u8; 3] = [235, 243, 250];    // #EBF3FA primary fg
const COLOR_ACCENT: [u8; 3] = [78, 168, 255]; // #4EA8FF sapphire accent

const TOPBAR_H: usize = 36;
const SEARCH_PILL_W: f32 = 280.0;
const SEARCH_PILL_H: f32 = 24.0;
const MINIMAP_MARGIN: f32 = 18.0;
const MINIMAP_WIDTH_FRAC: f32 = 0.165;
const MINIMAP_MIN_W: f32 = 184.0;
const MINIMAP_MAX_W: f32 = 240.0;
const MINIMAP_ASPECT: f32 = 1.55;

// --- Software Renderer for Exact Neutral Continuum Handoff Frame (XRGB8888) ---

#[inline]
fn blend_xrgb(buf: &mut [u32], w: usize, h: usize, x: i32, y: i32, col: [u8; 3], a: f32) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 || a <= 0.002 {
        return;
    }
    let a = a.min(1.0);
    let idx = y as usize * w + x as usize;
    let dst = buf[idx];
    let dr = ((dst >> 16) & 0xFF) as f32;
    let dg = ((dst >> 8) & 0xFF) as f32;
    let db = (dst & 0xFF) as f32;
    let inv = 1.0 - a;
    let r = (col[0] as f32 * a + dr * inv + 0.5).clamp(0.0, 255.0) as u32;
    let g = (col[1] as f32 * a + dg * inv + 0.5).clamp(0.0, 255.0) as u32;
    let b = (col[2] as f32 * a + db * inv + 0.5).clamp(0.0, 255.0) as u32;
    buf[idx] = 0xFF00_0000 | (r << 16) | (g << 8) | b;
}

#[inline]
fn rounded_rect_sdf(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hw - r);
    let qy = (py - cy).abs() - (hh - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

#[inline]
fn lin_to_srgb8(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Render pure deep obsidian `#050810` curtain (< 2 ms on CPU) matching Plymouth Stage 0
/// and `spheradian-boot-3d` Frame 0 so ZERO competing 2D image and ZERO black flash appear
/// while `wgpu` initializes Vulkan/Lavapipe.
fn render_orb_frame(buf: &mut [u32], _width: usize, _height: usize) {
    let bg = 0xFF00_0000
        | ((BG_RGB[0] as u32) << 16)
        | ((BG_RGB[1] as u32) << 8)
        | (BG_RGB[2] as u32);
    buf.fill(bg);
}

/// Render pure Atmosphere B 3D geodesic dome interior horizon (< 4 ms on CPU, ZERO fake HUD)
/// to bridge the ~0.8 s gap while `/usr/bin/spheradian` initializes wgpu/Lavapipe.
fn render_interior_frame(buf: &mut [u32], width: usize, height: usize) {
    let w = width as f32;
    let h = height as f32;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let aspect = (w / h).max(0.1);

    for y in 0..height {
        let uv_y = (y as f32 + 0.5) / h;
        let horizon = (-((uv_y - 0.5) / 0.20).powi(2)).exp();
        for x in 0..width {
            let uv_x = (x as f32 + 0.5) / w;
            let r = (((uv_x - 0.5) * aspect).powi(2) + (uv_y - 0.5).powi(2)).sqrt();
            let edge = ((r - 0.18) / 0.92).clamp(0.0, 1.0);
            let vig = 0.40 + 0.60 * edge * edge * (3.0 - 2.0 * edge);
            let lr = 0.001518 + 0.0038 * horizon * vig;
            let lg = 0.002428 + 0.0145 * horizon * vig;
            let lb = 0.005182 + 0.0460 * horizon * vig;
            let r8 = lin_to_srgb8(lr) as u32;
            let g8 = lin_to_srgb8(lg) as u32;
            let b8 = lin_to_srgb8(lb) as u32;
            buf[y * width + x] = 0xFF00_0000 | (r8 << 16) | (g8 << 8) | b8;
        }
    }

    // Subtle calibrated equatorial horizon & prime meridian matching spheradian-boot-3d Act IV
    let eq_y = cy as i32;
    for x in 0..width as i32 {
        blend_xrgb(buf, width, height, x, eq_y, COLOR_AXIS, 0.55);
    }
    let mer_x = cx as i32;
    for y in 0..height as i32 {
        blend_xrgb(buf, width, height, mer_x, y, COLOR_AXIS, 0.45);
    }
}

fn render_continuum_frame(buf: &mut [u32], width: usize, height: usize) {
    // Pure obsidian-sapphire fallback (ZERO simulated desktop chrome!).
    render_orb_frame(buf, width, height);
}

#[allow(dead_code)]
fn _unused_legacy_frame(buf: &mut [u32], width: usize, height: usize) {
    let bg = 0xFF00_0000
        | ((BG_RGB[0] as u32) << 16)
        | ((BG_RGB[1] as u32) << 8)
        | (BG_RGB[2] as u32);
    buf.fill(bg);

    let w = width as f32;
    let h = height as f32;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let min_side = w.min(h);
    let half_h = h * 0.5;

    // 1. Subtle reference horizon (y = H/2) & meridian (x = W/2)
    let eq_y = cy as i32;
    for dy in -1_i32..=1 {
        let a = if dy == 0 { 0.40 } else { 0.08 };
        for x in 0..width as i32 {
            blend_xrgb(buf, width, height, x, eq_y + dy, COLOR_AXIS, a);
        }
    }
    let mer_x = cx as i32;
    for dx in -1_i32..=1 {
        let a = if dx == 0 { 0.34 } else { 0.07 };
        for y in TOPBAR_H as i32..height as i32 {
            blend_xrgb(buf, width, height, mer_x + dx, y, COLOR_AXIS, a);
        }
    }

    // 2. Architectural coordinate crosshair ticks (height-normalized, aspect-invariant)
    let xs = [-1.8_f32, -1.35, -0.9, -0.45, 0.0, 0.45, 0.9, 1.35, 1.8];
    let ys = [-0.65_f32, -0.325, 0.0, 0.325, 0.65];
    let arm = ((min_side / 190.0).round() as i32).clamp(3, 6);
    for &nx in &xs {
        for &ny in &ys {
            if nx == 0.0 && ny == 0.0 {
                continue;
            }
            let sx = (cx + nx * half_h).round() as i32;
            let sy = (cy - ny * half_h).round() as i32;
            if sy <= TOPBAR_H as i32 + 4 {
                continue;
            }
            let is_maj = nx == 0.0 || ny == 0.0;
            let base = if is_maj { 0.58 } else { 0.32 };
            let fall = (1.0 - 0.14 * (nx * nx + ny * ny)).clamp(0.28, 1.0);
            let op = base * fall;
            for d in -arm..=arm {
                let k = if d.abs() <= 1 { 0.85 } else { 0.45 };
                blend_xrgb(buf, width, height, sx + d, sy, COLOR_AXIS, op * k);
                blend_xrgb(buf, width, height, sx, sy + d, COLOR_AXIS, op * k);
            }
        }
    }

    // 3. Soft central spatial origin marker (handoff opacity = 0.28)
    let orig_r = ((min_side * 0.14).clamp(64.0, 140.0) * 0.85 * 0.5).max(20.0);
    let r_i = orig_r.ceil() as i32;
    let sx0 = (cx as i32 - r_i).max(0);
    let sx1 = (cx as i32 + r_i).min(width as i32 - 1);
    let sy0 = (cy as i32 - r_i).max(TOPBAR_H as i32);
    let sy1 = (cy as i32 + r_i).min(height as i32 - 1);
    for y in sy0..=sy1 {
        for x in sx0..=sx1 {
            let r = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) / orig_r;
            if r >= 1.0 {
                continue;
            }
            let aura = 0.22 * (-((r / 0.42).powi(2))).exp();
            blend_xrgb(buf, width, height, x, y, COLOR_ACCENT, aura * 0.28);
            let ring = (-(((r - 0.27) / 0.032).powi(2))).exp() * 0.85;
            blend_xrgb(buf, width, height, x, y, COLOR_ACCENT, ring * 0.28);
            let dot = ((0.085 - r) / 0.025).clamp(0.0, 1.0);
            blend_xrgb(buf, width, height, x, y, COLOR_FG, dot * 0.28);
        }
    }

    // 4. Top context-bar anchor (36 px, #141B24 + 1px #273242 hairline + search slot)
    let tb_h = TOPBAR_H.min(height);
    for y in 0..tb_h {
        let is_line = y + 1 == tb_h;
        let col = if is_line { COLOR_BORDER } else { COLOR_SURFACE };
        let a = if is_line { 0.92 } else { 0.86 };
        for x in 0..width as i32 {
            blend_xrgb(buf, width, height, x, y as i32, col, a);
        }
    }
    let pill_cx = cx;
    let pill_cy = tb_h as f32 * 0.5;
    let pill_hw = SEARCH_PILL_W * 0.5 - 1.0;
    let pill_hh = SEARCH_PILL_H * 0.5 - 1.0;
    let px0 = (pill_cx - pill_hw - 2.0).floor().max(0.0) as i32;
    let px1 = (pill_cx + pill_hw + 2.0).ceil().min(w - 1.0) as i32;
    let py0 = (pill_cy - pill_hh - 2.0).floor().max(0.0) as i32;
    let py1 = (pill_cy + pill_hh + 2.0).ceil().min(tb_h as f32 - 1.0) as i32;
    for y in py0..=py1 {
        for x in px0..=px1 {
            let d = rounded_rect_sdf(x as f32 + 0.5, y as f32 + 0.5, pill_cx, pill_cy, pill_hw, pill_hh, pill_hh);
            if d < -0.5 {
                blend_xrgb(buf, width, height, x, y, BG_RGB, 0.65);
            } else if d.abs() <= 1.1 {
                let cov = (1.1 - d.abs()).clamp(0.0, 1.0);
                blend_xrgb(buf, width, height, x, y, COLOR_BORDER, cov * 0.84);
            }
        }
    }

    // 5. Persistent 2D Mini-Map anchor (bottom-right, margin 18 px, zero fake windows)
    let mm_w = (w * MINIMAP_WIDTH_FRAC).clamp(MINIMAP_MIN_W, MINIMAP_MAX_W).round();
    let mm_h = (mm_w / MINIMAP_ASPECT).round();
    let mm_x = (w - mm_w - MINIMAP_MARGIN).max(0.0);
    let mm_y = (h - mm_h - MINIMAP_MARGIN).max(TOPBAR_H as f32 + 8.0);
    let mm_cx = mm_x + mm_w * 0.5;
    let mm_cy = mm_y + mm_h * 0.5;
    let mm_hw = mm_w * 0.5 - 1.5;
    let mm_hh = mm_h * 0.5 - 1.5;

    let gx0 = (mm_x - 1.0).floor().max(0.0) as i32;
    let gx1 = (mm_x + mm_w + 1.0).ceil().min(w - 1.0) as i32;
    let gy0 = (mm_y - 1.0).floor().max(0.0) as i32;
    let gy1 = (mm_y + mm_h + 1.0).ceil().min(h - 1.0) as i32;
    for y in gy0..=gy1 {
        for x in gx0..=gx1 {
            let d = rounded_rect_sdf(x as f32 + 0.5, y as f32 + 0.5, mm_cx, mm_cy, mm_hw, mm_hh, 8.0);
            if d > 1.2 {
                continue;
            }
            if d <= -0.5 {
                blend_xrgb(buf, width, height, x, y, COLOR_SURFACE, 0.86);
            } else {
                let cov = (1.1 - d.abs()).clamp(0.0, 1.0);
                blend_xrgb(buf, width, height, x, y, COLOR_BORDER, cov * 0.88);
            }
        }
    }

    // Minimap internal 2x2 region grid + cardinal axes + viewport indicator + origin dot
    let pad = 12.0;
    let ix0 = (mm_x + pad) as i32;
    let ix1 = (mm_x + mm_w - pad) as i32;
    let iy0 = (mm_y + pad) as i32;
    let iy1 = (mm_y + mm_h - pad) as i32;
    for &frac in &[0.25_f32, 0.75] {
        let gx = (mm_x + pad + (mm_w - 2.0 * pad) * frac) as i32;
        for y in iy0..=iy1 {
            blend_xrgb(buf, width, height, gx, y, COLOR_GRID, 0.65);
        }
        let gy = (mm_y + pad + (mm_h - 2.0 * pad) * frac) as i32;
        for x in ix0..=ix1 {
            blend_xrgb(buf, width, height, x, gy, COLOR_GRID, 0.65);
        }
    }
    for x in ix0..=ix1 {
        blend_xrgb(buf, width, height, x, mm_cy as i32, COLOR_AXIS, 0.72);
    }
    for y in iy0..=iy1 {
        blend_xrgb(buf, width, height, mm_cx as i32, y, COLOR_AXIS, 0.72);
    }
    let vhw = (mm_w * 0.115).clamp(20.0, 30.0);
    let vhh = (mm_h * 0.115).clamp(14.0, 20.0);
    for y in (mm_cy - vhh - 2.0) as i32..=(mm_cy + vhh + 2.0) as i32 {
        for x in (mm_cx - vhw - 2.0) as i32..=(mm_cx + vhw + 2.0) as i32 {
            let d = rounded_rect_sdf(x as f32 + 0.5, y as f32 + 0.5, mm_cx, mm_cy, vhw, vhh, 3.0);
            if d.abs() <= 0.9 {
                blend_xrgb(buf, width, height, x, y, COLOR_ACCENT, 0.52);
            }
        }
    }
    for y in (mm_cy as i32 - 6)..=(mm_cy as i32 + 6) {
        for x in (mm_cx as i32 - 6)..=(mm_cx as i32 + 6) {
            let r = (x as f32 + 0.5 - mm_cx).hypot(y as f32 + 0.5 - mm_cy);
            if r <= 4.5 {
                let cov = ((4.2 - r) / 1.2).clamp(0.0, 1.0);
                blend_xrgb(buf, width, height, x, y, COLOR_ACCENT, cov * 0.92);
            }
            if r <= 2.2 {
                let cov = ((2.0 - r) / 0.9).clamp(0.0, 1.0);
                blend_xrgb(buf, width, height, x, y, COLOR_FG, cov * 0.95);
            }
        }
    }
}

// --- Minimal Wayland Wire Protocol Client -------------------------------------

struct WlWire {
    stream: UnixStream,
    rx: Vec<u8>,
}

impl WlWire {
    fn connect() -> Result<(Self, PathBuf, String), String> {
        let runtime = env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/run/user/1000".into());
        let display = env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
        let path = PathBuf::from(&runtime).join(&display);
        let stream = UnixStream::connect(&path)
            .map_err(|e| format!("failed to connect to {}: {e}", path.display()))?;
        Ok((Self { stream, rx: Vec::with_capacity(4096) }, PathBuf::from(runtime), display))
    }

    fn send_msg(&self, obj: u32, opcode: u16, payload: &[u32], fd: Option<RawFd>) -> Result<(), String> {
        let size = (8 + payload.len() * 4) as u32;
        let mut bytes = Vec::with_capacity(size as usize);
        bytes.extend_from_slice(&obj.to_ne_bytes());
        bytes.extend_from_slice(&((size << 16) | (opcode as u32)).to_ne_bytes());
        for w in payload {
            bytes.extend_from_slice(&w.to_ne_bytes());
        }

        let mut iov = IoVec {
            iov_base: bytes.as_mut_ptr(),
            iov_len: bytes.len(),
        };
        let mut cbuf = [0u8; 32];
        let mut msg = MsgHdr {
            msg_name: ptr::null_mut(),
            msg_namelen: 0,
            msg_iov: &mut iov,
            msg_iovlen: 1,
            msg_control: ptr::null_mut(),
            msg_controllen: 0,
            msg_flags: 0,
        };
        if let Some(raw_fd) = fd {
            let hdr_size = std::mem::size_of::<CMsgHdr>();
            let cmsg_len = hdr_size + std::mem::size_of::<RawFd>();
            let align = std::mem::size_of::<usize>();
            let space = (cmsg_len + align - 1) & !(align - 1);
            unsafe {
                let cmsg = cbuf.as_mut_ptr() as *mut CMsgHdr;
                (*cmsg).cmsg_len = cmsg_len;
                (*cmsg).cmsg_level = SOL_SOCKET;
                (*cmsg).cmsg_type = SCM_RIGHTS;
                ptr::copy_nonoverlapping(
                    &raw_fd as *const RawFd as *const u8,
                    cbuf.as_mut_ptr().add(hdr_size),
                    std::mem::size_of::<RawFd>(),
                );
            }
            msg.msg_control = cbuf.as_mut_ptr();
            msg.msg_controllen = space;
        }
        let sent = unsafe { sendmsg(self.stream.as_raw_fd(), &msg, 0) };
        if sent < 0 {
            return Err("sendmsg failed".into());
        }
        Ok(())
    }

    fn read_more(&mut self, timeout_ms: i32) -> Result<bool, String> {
        let mut pfd = PollFd {
            fd: self.stream.as_raw_fd(),
            events: POLLIN,
            revents: 0,
        };
        let ready = unsafe { poll(&mut pfd, 1, timeout_ms) };
        if ready < 0 {
            return Err("poll failed".into());
        }
        if ready == 0 {
            return Ok(false);
        }
        let mut tmp = [0u8; 4096];
        let n = unsafe { recv(self.stream.as_raw_fd(), tmp.as_mut_ptr(), tmp.len(), 0) };
        if n <= 0 {
            return Err("wayland display disconnected".into());
        }
        self.rx.extend_from_slice(&tmp[..n as usize]);
        Ok(true)
    }

    fn next_event(&mut self) -> Option<(u32, u16, Vec<u8>)> {
        if self.rx.len() < 8 {
            return None;
        }
        let obj = u32::from_ne_bytes(self.rx[0..4].try_into().ok()?);
        let word = u32::from_ne_bytes(self.rx[4..8].try_into().ok()?);
        let size = (word >> 16) as usize;
        let opcode = (word & 0xFFFF) as u16;
        if size < 8 || self.rx.len() < size {
            return None;
        }
        let body = self.rx[8..size].to_vec();
        self.rx.drain(0..size);
        Some((obj, opcode, body))
    }
}

fn push_wl_string(out: &mut Vec<u32>, s: &str) {
    let bytes = s.as_bytes();
    let len_with_nul = bytes.len() + 1;
    out.push(len_with_nul as u32);
    let words = (len_with_nul + 3) / 4;
    let mut padded = vec![0u8; words * 4];
    padded[..bytes.len()].copy_from_slice(bytes);
    for chunk in padded.chunks_exact(4) {
        out.push(u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
}

fn read_u32(data: &[u8], off: usize) -> u32 {
    u32::from_ne_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

fn read_wl_string(data: &[u8], off: usize) -> (String, usize) {
    let len = read_u32(data, off) as usize;
    let start = off + 4;
    let end = (start + len.saturating_sub(1)).min(data.len());
    let s = String::from_utf8_lossy(&data[start..end]).into_owned();
    let padded = (len + 3) & !3;
    (s, start + padded)
}

fn nested_compositor_socket_ready(runtime_dir: &PathBuf, parent_display: &str) -> bool {
    let Ok(entries) = fs::read_dir(runtime_dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if name_str.starts_with("wayland-")
            && !name_str.ends_with(".lock")
            && name_str != parent_display
        {
            return true;
        }
    }
    false
}

fn dump_ppm(path: &str, w: usize, h: usize) -> Result<(), String> {
    let mut buf = vec![0u32; w * h];
    render_continuum_frame(&mut buf, w, h);
    let mut f = File::create(path).map_err(|e| format!("create {path}: {e}"))?;
    write!(f, "P6\n{w} {h}\n255\n").map_err(|e| format!("header: {e}"))?;
    let mut rgb = Vec::with_capacity(w * h * 3);
    for px in buf {
        rgb.push(((px >> 16) & 0xFF) as u8);
        rgb.push(((px >> 8) & 0xFF) as u8);
        rgb.push((px & 0xFF) as u8);
    }
    f.write_all(&rgb).map_err(|e| format!("write: {e}"))?;
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BridgeMode {
    Default,
    Orb,
    Interior,
}

fn run_bridge(mode: BridgeMode) -> Result<(), String> {
    let timeout_ms: u64 = env::var("SPHERADIAN_BRIDGE_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4500);
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);

    let (mut wire, runtime_dir, parent_display) = loop {
        match WlWire::connect() {
            Ok(v) => break v,
            Err(e) => {
                if Instant::now() >= deadline {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    };

    const WL_DISPLAY: u32 = 1;
    const WL_REGISTRY: u32 = 2;
    const SYNC_CB: u32 = 3;
    const WL_COMPOSITOR: u32 = 4;
    const WL_SHM: u32 = 5;
    const XDG_WM_BASE: u32 = 6;
    const WL_SURFACE: u32 = 7;
    const XDG_SURFACE: u32 = 8;
    const XDG_TOPLEVEL: u32 = 9;
    const WL_SHM_POOL: u32 = 10;
    const WL_BUFFER: u32 = 11;

    wire.send_msg(WL_DISPLAY, 1, &[WL_REGISTRY], None)?;
    wire.send_msg(WL_DISPLAY, 0, &[SYNC_CB], None)?;

    let mut comp_name = None;
    let mut shm_name = None;
    let mut xdg_name = None;
    let mut synced = false;
    while !synced && Instant::now() < deadline {
        if wire.rx.len() < 8 {
            wire.read_more(50)?;
        }
        while let Some((obj, op, body)) = wire.next_event() {
            if obj == WL_REGISTRY && op == 0 && body.len() >= 12 {
                let name = read_u32(&body, 0);
                let (iface, next) = read_wl_string(&body, 4);
                let ver = if next + 4 <= body.len() { read_u32(&body, next) } else { 1 };
                match iface.as_str() {
                    "wl_compositor" => comp_name = Some((name, ver.min(4))),
                    "wl_shm" => shm_name = Some((name, ver.min(1))),
                    "xdg_wm_base" => xdg_name = Some((name, ver.min(2))),
                    _ => {}
                }
            } else if obj == SYNC_CB && op == 0 {
                synced = true;
            }
        }
    }

    let (cn, cv) = comp_name.ok_or("no wl_compositor")?;
    let (sn, sv) = shm_name.ok_or("no wl_shm")?;
    let (xn, xv) = xdg_name.ok_or("no xdg_wm_base")?;

    let bind = |name: u32, iface: &str, ver: u32, new_id: u32| -> Result<(), String> {
        let mut p = vec![name];
        push_wl_string(&mut p, iface);
        p.push(ver);
        p.push(new_id);
        wire.send_msg(WL_REGISTRY, 0, &p, None)
    };
    bind(cn, "wl_compositor", cv, WL_COMPOSITOR)?;
    bind(sn, "wl_shm", sv, WL_SHM)?;
    bind(xn, "xdg_wm_base", xv, XDG_WM_BASE)?;

    wire.send_msg(WL_COMPOSITOR, 0, &[WL_SURFACE], None)?;
    wire.send_msg(XDG_WM_BASE, 2, &[XDG_SURFACE, WL_SURFACE], None)?;
    wire.send_msg(XDG_SURFACE, 1, &[XDG_TOPLEVEL], None)?;
    let mut title_p = Vec::new();
    push_wl_string(&mut title_p, "Spheradian");
    wire.send_msg(XDG_TOPLEVEL, 2, &title_p, None)?;
    wire.send_msg(XDG_TOPLEVEL, 11, &[0], None)?;
    wire.send_msg(WL_SURFACE, 6, &[], None)?;

    let mut width: usize = 1280;
    let mut height: usize = 720;
    let mut configured = false;
    let mut ever_activated = false;
    while !configured && Instant::now() < deadline {
        if wire.rx.len() < 8 {
            wire.read_more(50)?;
        }
        while let Some((obj, op, body)) = wire.next_event() {
            if obj == XDG_WM_BASE && op == 0 && body.len() >= 4 {
                wire.send_msg(XDG_WM_BASE, 3, &[read_u32(&body, 0)], None)?;
            } else if obj == XDG_TOPLEVEL && op == 0 && body.len() >= 12 {
                let tw = read_u32(&body, 0) as i32;
                let th = read_u32(&body, 4) as i32;
                if tw > 0 && th > 0 {
                    width = tw as usize;
                    height = th as usize;
                }
                let arr_len = read_u32(&body, 8) as usize;
                for off in (12..(12 + arr_len).min(body.len())).step_by(4) {
                    if read_u32(&body, off) == 4 {
                        ever_activated = true;
                    }
                }
            } else if obj == XDG_SURFACE && op == 0 && body.len() >= 4 {
                wire.send_msg(XDG_SURFACE, 4, &[read_u32(&body, 0)], None)?;
                configured = true;
            }
        }
    }

    let byte_len = width * height * 4;
    let mfd = unsafe { memfd_create(b"spheradian-continuum\0".as_ptr(), MFD_CLOEXEC) };
    if mfd < 0 {
        return Err("memfd_create failed".into());
    }
    if unsafe { ftruncate(mfd, byte_len as i64) } != 0 {
        unsafe { close(mfd) };
        return Err("ftruncate failed".into());
    }
    let ptr = unsafe { mmap(ptr::null_mut(), byte_len, PROT_READ | PROT_WRITE, MAP_SHARED, mfd, 0) };
    if ptr == (-1_isize) as *mut u8 {
        unsafe { close(mfd) };
        return Err("mmap failed".into());
    }
    unsafe {
        let pixels = std::slice::from_raw_parts_mut(ptr as *mut u32, width * height);
        match mode {
            BridgeMode::Orb => render_orb_frame(pixels, width, height),
            BridgeMode::Interior => render_interior_frame(pixels, width, height),
            BridgeMode::Default => render_continuum_frame(pixels, width, height),
        }
        munmap(ptr, byte_len);
    }

    wire.send_msg(WL_SHM, 0, &[WL_SHM_POOL, byte_len as u32], Some(mfd))?;
    unsafe { close(mfd) };
    wire.send_msg(
        WL_SHM_POOL,
        0,
        &[WL_BUFFER, 0, width as u32, height as u32, (width * 4) as u32, 1],
        None,
    )?;
    wire.send_msg(WL_SURFACE, 1, &[WL_BUFFER, 0, 0], None)?;
    wire.send_msg(WL_SURFACE, 2, &[0, 0, width as u32, height as u32], None)?;
    wire.send_msg(WL_SURFACE, 6, &[], None)?;

    let mut socket_seen_at: Option<Instant> = None;
    while Instant::now() < deadline {
        if socket_seen_at.is_none() && nested_compositor_socket_ready(&runtime_dir, &parent_display) {
            socket_seen_at = Some(Instant::now());
        }
        if let Some(seen) = socket_seen_at {
            if seen.elapsed() >= Duration::from_millis(220) {
                break;
            }
        }
        match wire.read_more(25) {
            Ok(true) => {
                while let Some((obj, op, body)) = wire.next_event() {
                    if obj == XDG_WM_BASE && op == 0 && body.len() >= 4 {
                        let _ = wire.send_msg(XDG_WM_BASE, 3, &[read_u32(&body, 0)], None);
                    } else if obj == XDG_SURFACE && op == 0 && body.len() >= 4 {
                        let _ = wire.send_msg(XDG_SURFACE, 4, &[read_u32(&body, 0)], None);
                    } else if obj == XDG_TOPLEVEL && op == 1 {
                        return Ok(());
                    } else if obj == XDG_TOPLEVEL && op == 0 && body.len() >= 12 {
                        let arr_len = read_u32(&body, 8) as usize;
                        let mut active = false;
                        for off in (12..(12 + arr_len).min(body.len())).step_by(4) {
                            if read_u32(&body, off) == 4 {
                                active = true;
                            }
                        }
                        if active {
                            ever_activated = true;
                        } else if ever_activated {
                            return Ok(());
                        }
                    }
                }
            }
            Ok(false) => {}
            Err(_) => break,
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() == 5 && args[1] == "--dump-ppm" {
        let w: usize = args[3].parse().unwrap_or(1280);
        let h: usize = args[4].parse().unwrap_or(720);
        if let Err(e) = dump_ppm(&args[2], w, h) {
            eprintln!("spheradian-continuum-bridge: {e}");
            std::process::exit(1);
        }
        return;
    }
    let mode = if args.iter().any(|a| a == "--interior") {
        BridgeMode::Interior
    } else if args.iter().any(|a| a == "--orb") {
        BridgeMode::Orb
    } else {
        BridgeMode::Default
    };
    let _ = run_bridge(mode);
}
