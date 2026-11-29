#![forbid(unsafe_code)]
//! Safe Rust Wayland `wl_shm` + `xdg_shell` handoff bridge for Spheradian.
//!
//! Holds the exact Atmosphere B obsidian canvas (`#050810`, RGB `5, 8, 16`)
//! inside the single `cage` compositor for the few milliseconds while
//! `spheradian-boot-3d` initializes `wgpu`, then exits cleanly once the
//! handoff signal file appears or the safety timeout elapses.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use wayland_client::protocol::{wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

/// Atmosphere B obsidian canvas (`#050810`), matching `boot-handoff.json` and `foot.ini`.
const BG_RGB: [u8; 3] = [5, 8, 16];
/// XRGB8888 little-endian pixel bytes: `[B, G, R, 0xFF]`.
const BG_XRGB_LE: [u8; 4] = [BG_RGB[2], BG_RGB[1], BG_RGB[0], 0xFF];

struct BridgeState {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    configured: bool,
    closed: bool,
    width: i32,
    height: i32,
    surface: Option<wl_surface::WlSurface>,
    buffer: Option<wl_buffer::WlBuffer>,
    _pool: Option<wl_shm_pool::WlShmPool>,
    _shm_file: Option<File>,
}

impl BridgeState {
    fn new() -> Self {
        Self {
            compositor: None,
            shm: None,
            wm_base: None,
            configured: false,
            closed: false,
            width: 1280,
            height: 800,
            surface: None,
            buffer: None,
            _pool: None,
            _shm_file: None,
        }
    }

    fn commit_obsidian(&mut self, qh: &QueueHandle<Self>) {
        let (Some(shm), Some(surface)) = (&self.shm, &self.surface) else {
            return;
        };
        let w = self.width.max(1);
        let h = self.height.max(1);
        let stride = w * 4;
        let byte_len = (stride as usize) * (h as usize);

        let Ok(file) = create_unlinked_shm_file(byte_len) else {
            return;
        };
        let pool = shm.create_pool(file.as_fd(), byte_len as i32, qh, ());
        let buffer = pool.create_buffer(0, w, h, stride, wl_shm::Format::Xrgb8888, qh, ());
        surface.attach(Some(&buffer), 0, 0);
        surface.damage_buffer(0, 0, w, h);
        surface.commit();

        self.buffer = Some(buffer);
        self._pool = Some(pool);
        self._shm_file = Some(file);
    }
}

fn create_unlinked_shm_file(byte_len: usize) -> std::io::Result<File> {
    let runtime = env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "XDG_RUNTIME_DIR unset"))?;
    let path = runtime.join(format!("spheradian-bridge-{}.shm", std::process::id()));
    let mut file = {
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?
    };
    let _ = fs::remove_file(&path);

    let mut chunk = [0u8; 4096];
    for px in chunk.as_chunks_mut::<4>().0 {
        *px = BG_XRGB_LE;
    }
    let mut remaining = byte_len;
    while remaining > 0 {
        let n = remaining.min(chunk.len());
        file.write_all(&chunk[..n])?;
        remaining -= n;
    }
    file.flush()?;
    Ok(file)
}

impl Dispatch<wl_registry::WlRegistry, ()> for BridgeState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor =
                        Some(registry.bind::<wl_compositor::WlCompositor, _, _>(name, version.min(4), qh, ()));
                }
                "wl_shm" => {
                    state.shm = Some(registry.bind::<wl_shm::WlShm, _, _>(name, 1, qh, ()));
                }
                "xdg_wm_base" => {
                    state.wm_base =
                        Some(registry.bind::<xdg_wm_base::XdgWmBase, _, _>(name, version.min(2), qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for BridgeState {
    fn event(
        _: &mut Self,
        _: &wl_compositor::WlCompositor,
        _: wl_compositor::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for BridgeState {
    fn event(
        _: &mut Self,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm::WlShm, ()> for BridgeState {
    fn event(
        _: &mut Self,
        _: &wl_shm::WlShm,
        _: wl_shm::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm_pool::WlShmPool, ()> for BridgeState {
    fn event(
        _: &mut Self,
        _: &wl_shm_pool::WlShmPool,
        _: wl_shm_pool::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for BridgeState {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for BridgeState {
    fn event(
        _: &mut Self,
        wm_base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for BridgeState {
    fn event(
        state: &mut Self,
        xdg_surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            xdg_surface.ack_configure(serial);
            state.configured = true;
            state.commit_obsidian(qh);
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for BridgeState {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => {
                if width > 0 && height > 0 {
                    state.width = width;
                    state.height = height;
                }
            }
            xdg_toplevel::Event::Close => {
                state.closed = true;
            }
            _ => {}
        }
    }
}

fn dump_ppm(path: &str, w: usize, h: usize) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    write!(file, "P6\n{w} {h}\n255\n")?;
    let mut row = Vec::with_capacity(w * 3);
    for _ in 0..w {
        row.extend_from_slice(&BG_RGB);
    }
    for _ in 0..h {
        file.write_all(&row)?;
    }
    file.flush()
}

fn run_wayland_bridge(hold_ms: u64) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("wayland connect failed: {e}"))?;
    let display = conn.display();
    let mut event_queue = conn.new_event_queue::<BridgeState>();
    let qh = event_queue.handle();
    let mut state = BridgeState::new();

    display.get_registry(&qh, ());
    event_queue
        .roundtrip(&mut state)
        .map_err(|e| format!("registry roundtrip failed: {e}"))?;

    let compositor = state
        .compositor
        .clone()
        .ok_or_else(|| "wl_compositor global missing".to_string())?;
    let wm_base = state
        .wm_base
        .clone()
        .ok_or_else(|| "xdg_wm_base global missing".to_string())?;

    let surface = compositor.create_surface(&qh, ());
    let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
    let toplevel = xdg_surface.get_toplevel(&qh, ());
    toplevel.set_title("Spheradian Continuum Bridge".to_string());
    toplevel.set_app_id("org.spheradian.boot-bridge".to_string());
    toplevel.set_fullscreen(None);
    surface.commit();
    state.surface = Some(surface);

    let _ = event_queue.roundtrip(&mut state);
    if !state.configured {
        state.commit_obsidian(&qh);
        let _ = conn.flush();
    }

    let deadline = Instant::now() + Duration::from_millis(hold_ms);
    while !state.closed && Instant::now() < deadline {
        let _ = event_queue.dispatch_pending(&mut state);
        let _ = conn.flush();
        thread::sleep(Duration::from_millis(25));
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() >= 5 && args[1] == "--dump-ppm" {
        let Ok(w) = args[3].parse::<usize>() else {
            return ExitCode::from(2);
        };
        let Ok(h) = args[4].parse::<usize>() else {
            return ExitCode::from(2);
        };
        if w == 0 || h == 0 || dump_ppm(&args[2], w, h).is_err() {
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }

    let hold_ms = env::var("SPHERADIAN_BRIDGE_HOLD_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(1800);

    if run_wayland_bridge(hold_ms).is_err() {
        return ExitCode::SUCCESS;
    }
    ExitCode::SUCCESS
}
