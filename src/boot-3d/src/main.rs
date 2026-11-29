//! SpheradianOS Single Real-Time 3D Boot Engine (`spheradian-boot-3d`) — Path A / Atmosphere B.
//!
//! ONE unified real-time 3D GPU animation (`wgpu` 30.0) + exact Frame-0 synchronized
//! procedural audio (`audio.rs`):
//!   - Hidden mouse cursor throughout the entire boot sequence.
//!   - Zero simulated desktop UI, zero fake windows, zero Matrix aesthetics.
//!   - On Frame 0 (after `wgpu` finishes initializing), resets the clock to `t = 0.000 s`
//!     and launches low-latency procedural audio locked to every 3D act (ignition ->
//!     fluid-glass awakening -> calibration -> zero-roll camera entry into the 3D
//!     icosahedral geodesic sphere -> clean dissolve into `#050810` for `foot` + `brush`).

#![forbid(unsafe_code)]

mod audio;
mod geometry;
mod renderer;
mod timeline;

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::renderer::{create_headless_renderer, create_windowed_renderer, BootRenderer};
use crate::timeline::{evaluate, DISSOLVE_END, ENTRY_END};

#[derive(Clone, Debug)]
struct Config {
    reduced_motion: bool,
    hold: bool,
    handoff_signal: Option<PathBuf>,
    dump_frames: Option<PathBuf>,
    dump_width: u32,
    dump_height: u32,
}

fn kernel_cmdline_has_reduced_motion() -> bool {
    fs::read_to_string("/proc/cmdline")
        .map(|s| s.split_whitespace().any(|tok| tok == "spheradian.motion=reduced"))
        .unwrap_or(false)
}

fn parse_args() -> Config {
    let mut cfg = Config {
        reduced_motion: kernel_cmdline_has_reduced_motion(),
        hold: false,
        handoff_signal: None,
        dump_frames: None,
        dump_width: 1280,
        dump_height: 720,
    };

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--reduced-motion" => cfg.reduced_motion = true,
            "--hold" => cfg.hold = true,
            "--handoff-signal" => {
                if let Some(p) = args.next() {
                    cfg.handoff_signal = Some(PathBuf::from(p));
                }
            }
            "--dump-frames" => {
                if let Some(d) = args.next() {
                    cfg.dump_frames = Some(PathBuf::from(d));
                }
            }
            "--size" => {
                if let Some(s) = args.next() {
                    if let Some((w, h)) = s.split_once('x') {
                        if let (Ok(wi), Ok(hi)) = (w.parse::<u32>(), h.parse::<u32>()) {
                            cfg.dump_width = wi.max(64);
                            cfg.dump_height = hi.max(64);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    cfg
}

fn write_ppm(path: &PathBuf, width: u32, height: u32, rgb: &[u8]) -> Result<(), String> {
    let header = format!("P6\n{width} {height}\n255\n");
    let mut out = Vec::with_capacity(header.len() + rgb.len());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(rgb);
    fs::write(path, out).map_err(|e| format!("write {} failed: {e}", path.display()))
}

fn run_dump_frames(cfg: &Config, dir: &PathBuf) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("mkdir {} failed: {e}", dir.display()))?;
    let renderer = create_headless_renderer(cfg.dump_width, cfg.dump_height)?;

    let shots = [
        ("act0_ignition.ppm", 0.35_f32, false),
        ("act1_coalesce.ppm", 1.50_f32, false),
        ("act2_calibrate.ppm", 2.55_f32, false),
        ("act3_entering_sphere.ppm", 3.35_f32, false),
        ("act4_interior_pure.ppm", ENTRY_END, false),
        ("act5_brush_handoff.ppm", DISSOLVE_END, false),
        ("reduced_motion.ppm", 0.00_f32, true),
    ];

    for (name, t, reduced) in shots {
        let state = evaluate(t, reduced);
        let rgb = renderer.render_offscreen_rgb(&state)?;
        write_ppm(&dir.join(name), cfg.dump_width, cfg.dump_height, &rgb)?;
    }
    Ok(())
}

struct BootApp {
    cfg: Config,
    window: Option<Arc<Window>>,
    surface: Option<wgpu::Surface<'static>>,
    surface_config: Option<wgpu::SurfaceConfiguration>,
    renderer: Option<BootRenderer>,
    started: Option<Instant>,
    skipped: bool,
    signaled_at: Option<Instant>,
    init_failed: bool,
}

impl BootApp {
    fn new(cfg: Config) -> Self {
        Self {
            cfg,
            window: None,
            surface: None,
            surface_config: None,
            renderer: None,
            started: None,
            skipped: false,
            signaled_at: None,
            init_failed: false,
        }
    }

    fn signal_handoff_if_needed(&mut self) {
        if self.signaled_at.is_some() {
            return;
        }
        if let Some(ref path) = self.cfg.handoff_signal {
            let _ = fs::write(path, b"settled\n");
        }
        self.signaled_at = Some(Instant::now());
    }

    fn trigger_skip(&mut self) {
        self.skipped = true;
    }
}

impl ApplicationHandler for BootApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title("Spheradian")
            .with_decorations(false)
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        if !self.cfg.hold {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }

        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("spheradian-boot-3d: create_window failed: {e}");
                self.init_failed = true;
                self.signal_handoff_if_needed();
                event_loop.exit();
                return;
            }
        };

        // Hide the mouse cursor throughout the entire boot sequence.
        window.set_cursor_visible(false);

        match create_windowed_renderer(window.clone()) {
            Ok((surface, surface_config, renderer)) => {
                self.window = Some(window.clone());
                self.surface = Some(surface);
                self.surface_config = Some(surface_config);
                self.renderer = Some(renderer);
                window.request_redraw();
            }
            Err(e) => {
                eprintln!("spheradian-boot-3d: wgpu init failed: {e}");
                self.init_failed = true;
                self.signal_handoff_if_needed();
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                self.signal_handoff_if_needed();
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    if let (Some(surface), Some(scfg), Some(renderer)) = (
                        self.surface.as_ref(),
                        self.surface_config.as_mut(),
                        self.renderer.as_mut(),
                    ) {
                        scfg.width = new_size.width;
                        scfg.height = new_size.height;
                        surface.configure(&renderer.device, scfg);
                        renderer.resize(new_size.width, new_size.height);
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    if self.cfg.hold {
                        match event.physical_key {
                            PhysicalKey::Code(KeyCode::Escape) | PhysicalKey::Code(KeyCode::KeyQ) => {
                                event_loop.exit();
                            }
                            PhysicalKey::Code(KeyCode::Space) => {
                                self.started = None;
                                self.skipped = false;
                            }
                            PhysicalKey::Code(KeyCode::KeyR) => {
                                self.cfg.reduced_motion = !self.cfg.reduced_motion;
                                self.started = None;
                            }
                            _ => {}
                        }
                    } else {
                        self.trigger_skip();
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left | MouseButton::Right,
                ..
            } => {
                if !self.cfg.hold {
                    self.trigger_skip();
                }
            }
            WindowEvent::Focused(false) => {
                if !self.cfg.hold && self.signaled_at.is_some() {
                    event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested => {
                let effective_reduced = self.cfg.reduced_motion || self.skipped;
                // Lock clock t=0.000 s AND spawn audio on the EXACT first real GPU frame!
                let start = match self.started {
                    Some(s) => s,
                    None => {
                        let now = Instant::now();
                        self.started = Some(now);
                        audio::spawn_synced_audio(effective_reduced);
                        now
                    }
                };
                let elapsed = start.elapsed().as_secs_f32();
                let state = evaluate(elapsed, effective_reduced);

                if let (Some(surface), Some(scfg), Some(renderer)) = (
                    self.surface.as_ref(),
                    self.surface_config.as_ref(),
                    self.renderer.as_ref(),
                ) {
                    match surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(frame)
                        | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                            let view = frame
                                .texture
                                .create_view(&wgpu::TextureViewDescriptor::default());
                            renderer.render_to_view(&view, &state);
                            renderer.queue.present(frame);
                        }
                        wgpu::CurrentSurfaceTexture::Lost
                        | wgpu::CurrentSurfaceTexture::Outdated => {
                            surface.configure(&renderer.device, scfg);
                        }
                        _ => {}
                    }
                }

                if !self.cfg.hold {
                    let ready_to_signal = if effective_reduced {
                        elapsed >= 0.12
                    } else {
                        state.settled
                    };
                    if ready_to_signal {
                        self.signal_handoff_if_needed();
                    }
                    if let Some(sig) = self.signaled_at {
                        if sig.elapsed() >= Duration::from_millis(1200) {
                            event_loop.exit();
                            return;
                        }
                    }
                }

                if let Some(ref win) = self.window {
                    win.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(ref win) = self.window {
            win.request_redraw();
        }
    }
}

fn main() {
    let cfg = parse_args();

    if let Some(ref dump_dir) = cfg.dump_frames {
        if let Err(e) = run_dump_frames(&cfg, dump_dir) {
            eprintln!("spheradian-boot-3d: {e}");
            std::process::exit(1);
        }
        return;
    }

    let event_loop = match EventLoop::new() {
        Ok(el) => el,
        Err(e) => {
            eprintln!("spheradian-boot-3d: EventLoop failed: {e}");
            if let Some(ref path) = cfg.handoff_signal {
                let _ = fs::write(path, b"fallback\n");
            }
            std::process::exit(1);
        }
    };
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = BootApp::new(cfg);
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("spheradian-boot-3d: event loop error: {e}");
        app.signal_handoff_if_needed();
        std::process::exit(1);
    }
    if app.init_failed {
        std::process::exit(1);
    }
}
