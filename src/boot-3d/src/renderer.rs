//! Real-time `wgpu` 30.0 3D renderer for SpheradianOS boot (Path A / Atmosphere B).
//!
//! Renders both to a live Wayland/X11 `winit` surface (with hardware Vulkan/GL -> Lavapipe
//! fallback) and to an offscreen headless GPU texture for automated frame verification.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::sync::Arc;
use wgpu::util::DeviceExt;

use crate::geometry::{
    build_depth_motes, build_geodesic_dome, build_icosphere, build_orbital_ring,
    build_wordmark_hud, HudVertex, LineVertex, MeshVertex, MoteVertex,
};
use crate::timeline::{SceneState, DOME_RADIUS};

const MAX_HUD_VERTS: usize = 8192;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    cam_pos: [f32; 4],
    params0: [f32; 4],
    params1: [f32; 4],
    ring_rot: [[f32; 4]; 4],
}

pub struct BootRenderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
    pub width: u32,
    pub height: u32,

    depth_view: wgpu::TextureView,
    globals_buffer: wgpu::Buffer,
    globals_bind_group: wgpu::BindGroup,

    backdrop_pipeline: wgpu::RenderPipeline,
    orb_pipeline: wgpu::RenderPipeline,
    ring_pipeline: wgpu::RenderPipeline,
    dome_pipeline: wgpu::RenderPipeline,
    mote_pipeline: wgpu::RenderPipeline,
    hud_pipeline: wgpu::RenderPipeline,

    orb_vb: wgpu::Buffer,
    orb_ib: wgpu::Buffer,
    orb_index_count: u32,

    ring_vb: wgpu::Buffer,
    ring_ib: wgpu::Buffer,
    ring_index_count: u32,

    dome_vb: wgpu::Buffer,
    dome_vert_count: u32,

    mote_vb: wgpu::Buffer,
    mote_ib: wgpu::Buffer,
    mote_index_count: u32,

    hud_vb: wgpu::Buffer,
}

impl BootRenderer {
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let depth_view = create_depth_view(&device, width, height);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("spheradian-boot-3d-shaders"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders.wgsl").into()),
        });

        let init_globals = Globals {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            cam_pos: [0.0, 0.0, 5.2, 0.0],
            params0: [0.0, 1.0, 0.88, 0.0],
            params1: [0.0, 0.35, width as f32 / height as f32, 0.0],
            ring_rot: Mat4::IDENTITY.to_cols_array_2d(),
        };
        let globals_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("globals"),
            contents: bytemuck::bytes_of(&init_globals),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("globals-layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals-bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("boot-3d-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let depth_none = Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24Plus,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        let depth_test_write = Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24Plus,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        let depth_test_only = Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24Plus,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        let color_alpha = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        })];

        let color_replace = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::REPLACE),
            write_mask: wgpu::ColorWrites::ALL,
        })];

        let mesh_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<MeshVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4],
        };

        let line_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
        };

        let mote_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<MoteVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3,
                1 => Float32x2,
                2 => Float32,
                3 => Float32x4
            ],
        };

        let hud_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<HudVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
        };

        let backdrop_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("backdrop"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_backdrop"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_backdrop"),
                targets: &color_replace,
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth_none.clone(),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let orb_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("orb"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_orb"),
                buffers: &[Some(mesh_layout.clone())],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_orb"),
                targets: &color_alpha,
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: depth_test_write,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let ring_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ring"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_ring"),
                buffers: &[Some(mesh_layout)],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_ring"),
                targets: &color_alpha,
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth_test_only.clone(),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let dome_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dome"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_dome"),
                buffers: &[Some(line_layout)],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_dome"),
                targets: &color_alpha,
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: depth_none.clone(),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let mote_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mote"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_mote"),
                buffers: &[Some(mote_layout)],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_mote"),
                targets: &color_alpha,
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth_test_only,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let hud_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hud"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_hud"),
                buffers: &[Some(hud_layout)],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_hud"),
                targets: &color_alpha,
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth_none,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // Build procedural 3D meshes
        let (orb_verts, orb_idx) = build_icosphere(4);
        let orb_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("orb-vb"),
            contents: bytemuck::cast_slice(&orb_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let orb_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("orb-ib"),
            contents: bytemuck::cast_slice(&orb_idx),
            usage: wgpu::BufferUsages::INDEX,
        });

        // Combine dual 3D tilted orbital gimbal rings matching Plymouth Stage 0
        let (mut ring_verts, mut ring_idx) =
            build_orbital_ring(1.42, 0.016, 17.0, -15.0, 128, [0.34, 0.86, 1.0, 0.92]);
        let base2 = ring_verts.len() as u32;
        let (r2_v, r2_i) =
            build_orbital_ring(1.28, 0.011, -22.0, 20.0, 112, [0.16, 0.56, 0.98, 0.68]);
        ring_verts.extend(r2_v);
        ring_idx.extend(r2_i.into_iter().map(|i| i + base2));

        let ring_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ring-vb"),
            contents: bytemuck::cast_slice(&ring_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ring_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ring-ib"),
            contents: bytemuck::cast_slice(&ring_idx),
            usage: wgpu::BufferUsages::INDEX,
        });

        let dome_verts = build_geodesic_dome(DOME_RADIUS);
        let dome_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("dome-vb"),
            contents: bytemuck::cast_slice(&dome_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let (mote_verts, mote_idx) = build_depth_motes(240, DOME_RADIUS);
        let mote_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mote-vb"),
            contents: bytemuck::cast_slice(&mote_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let mote_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mote-ib"),
            contents: bytemuck::cast_slice(&mote_idx),
            usage: wgpu::BufferUsages::INDEX,
        });

        let hud_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud-vb"),
            size: (MAX_HUD_VERTS * std::mem::size_of::<HudVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            device,
            queue,
            format,
            width,
            height,
            depth_view,
            globals_buffer,
            globals_bind_group,
            backdrop_pipeline,
            orb_pipeline,
            ring_pipeline,
            dome_pipeline,
            mote_pipeline,
            hud_pipeline,
            orb_vb,
            orb_ib,
            orb_index_count: orb_idx.len() as u32,
            ring_vb,
            ring_ib,
            ring_index_count: ring_idx.len() as u32,
            dome_vb,
            dome_vert_count: dome_verts.len() as u32,
            mote_vb,
            mote_ib,
            mote_index_count: mote_idx.len() as u32,
            hud_vb,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.width = width;
        self.height = height;
        self.depth_view = create_depth_view(&self.device, width, height);
    }

    pub fn render_to_view(&self, target_view: &wgpu::TextureView, state: &SceneState) {
        let w = self.width as f32;
        let h = self.height as f32;
        let aspect = (w / h).max(0.1);

        let cam_pos = Vec3::new(0.0, 0.0, state.cam_z);
        let view = glam::camera::rh::view::look_to_mat4(cam_pos, Vec3::NEG_Z, Vec3::Y);
        let proj = glam::camera::rh::proj::directx::perspective(
            state.fov_deg.to_radians(),
            aspect,
            0.05,
            80.0,
        );
        let view_proj = proj * view;

        // Smooth ring calibration: gentle sway in Act I, locks level in Act II
        let sway = (1.0 - state.ring_lock) * 0.24 * (state.time * 1.1).sin();
        let yaw = state.time * 0.42 * (1.0 - state.ring_lock * 0.65);
        let ring_rot = Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(sway);

        let globals = Globals {
            view_proj: view_proj.to_cols_array_2d(),
            cam_pos: [cam_pos.x, cam_pos.y, cam_pos.z, state.time],
            params0: [
                state.wave_amp,
                state.orb_alpha,
                state.ring_alpha,
                state.veil_alpha,
            ],
            params1: [state.dome_alpha, state.mote_alpha, aspect, state.orb_scale],
            ring_rot: ring_rot.to_cols_array_2d(),
        };
        self.queue
            .write_buffer(&self.globals_buffer, 0, bytemuck::bytes_of(&globals));

        // Build ONLY the SPHERADIAN wordmark (zero simulated desktop HUD chrome!)
        let mut hud_verts = build_wordmark_hud(w, h, state.wordmark_alpha);
        if hud_verts.len() > MAX_HUD_VERTS {
            hud_verts.truncate(MAX_HUD_VERTS);
        }
        if !hud_verts.is_empty() {
            self.queue
                .write_buffer(&self.hud_vb, 0, bytemuck::cast_slice(&hud_verts));
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("boot-3d-encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("boot-3d-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.001518,
                            g: 0.002428,
                            b: 0.005182,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            pass.set_bind_group(0, &self.globals_bind_group, &[]);

            // 1. Volumetric obsidian-sapphire backdrop + membrane Fresnel veil
            pass.set_pipeline(&self.backdrop_pipeline);
            pass.draw(0..3, 0..1);

            // 2. Interior 3D icosahedral geodesic dome + calibrated equatorial horizon
            if state.dome_alpha > 0.004 {
                pass.set_pipeline(&self.dome_pipeline);
                pass.set_vertex_buffer(0, self.dome_vb.slice(..));
                pass.draw(0..self.dome_vert_count, 0..1);
            }

            // 3. 3D Volumetric spatial depth motes (parallax sensation of entry)
            if state.mote_alpha > 0.004 && self.mote_index_count > 0 {
                pass.set_pipeline(&self.mote_pipeline);
                pass.set_vertex_buffer(0, self.mote_vb.slice(..));
                pass.set_index_buffer(self.mote_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.mote_index_count, 0, 0..1);
            }

            // 4. Real-time procedural organic sapphire glass sphere
            if state.orb_alpha > 0.004 {
                pass.set_pipeline(&self.orb_pipeline);
                pass.set_vertex_buffer(0, self.orb_vb.slice(..));
                pass.set_index_buffer(self.orb_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.orb_index_count, 0, 0..1);
            }

            // 5. True depth-occluded 3D luminous orbital gimbal rings
            if state.ring_alpha > 0.004 {
                pass.set_pipeline(&self.ring_pipeline);
                pass.set_vertex_buffer(0, self.ring_vb.slice(..));
                pass.set_index_buffer(self.ring_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.ring_index_count, 0, 0..1);
            }

            // 6. Crisp 2D HUD anchors & wordmark
            if !hud_verts.is_empty() {
                pass.set_pipeline(&self.hud_pipeline);
                pass.set_vertex_buffer(0, self.hud_vb.slice(..));
                pass.draw(0..hud_verts.len() as u32, 0..1);
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
    }

    /// Render a single frame offscreen to raw RGB24 bytes (for `--dump-frames` verification).
    pub fn render_offscreen_rgb(&self, state: &SceneState) -> Result<Vec<u8>, String> {
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen-target"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        self.render_to_view(&view, state);

        let bytes_per_row_unpadded = self.width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let bytes_per_row = bytes_per_row_unpadded.div_ceil(align) * align;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("offscreen-readback"),
            size: (bytes_per_row * self.height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("copy-encoder"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(std::iter::once(encoder.finish()));

        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv()
            .map_err(|e| format!("map recv failed: {e}"))?
            .map_err(|e| format!("map_async failed: {e:?}"))?;

        let data = slice
            .get_mapped_range()
            .map_err(|e| format!("get_mapped_range failed: {e}"))?;
        let mut rgb = Vec::with_capacity((self.width * self.height * 3) as usize);
        for y in 0..self.height {
            let row = &data[(y * bytes_per_row) as usize..((y * bytes_per_row) + self.width * 4) as usize];
            for px in row.as_chunks::<4>().0 {
                rgb.push(px[0]);
                rgb.push(px[1]);
                rgb.push(px[2]);
            }
        }
        drop(data);
        readback.unmap();
        Ok(rgb)
    }
}

pub fn create_windowed_renderer(
    window: Arc<winit::window::Window>,
) -> Result<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration, BootRenderer), String> {
    let size = window.inner_size();
    let width = size.width.max(1);
    let height = size.height.max(1);

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all(),
        ..wgpu::InstanceDescriptor::new_with_display_handle(Box::new(window.clone()))
    });

    let surface = instance
        .create_surface(window)
        .map_err(|e| format!("create_surface failed: {e}"))?;

    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .or_else(|_| {
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            force_fallback_adapter: true,
            apply_limit_buckets: false,
        }))
    })
    .map_err(|e| format!("no compatible wgpu adapter: {e}"))?;

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("spheradian-boot-3d-device"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|e| format!("request_device failed: {e}"))?;

    let caps = surface.get_capabilities(&adapter);
    let format = caps
        .formats
        .iter()
        .copied()
        .find(|f| f.is_srgb())
        .unwrap_or(caps.formats[0]);

    let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
        wgpu::PresentMode::Mailbox
    } else {
        wgpu::PresentMode::Fifo
    };

    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width,
        height,
        present_mode,
        alpha_mode: caps.alpha_modes[0],
        color_space: wgpu::SurfaceColorSpace::Auto,
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    };
    surface.configure(&device, &config);

    let renderer = BootRenderer::new(device, queue, format, width, height);
    Ok((surface, config, renderer))
}

pub fn create_headless_renderer(width: u32, height: u32) -> Result<BootRenderer, String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .or_else(|_| {
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: true,
            apply_limit_buckets: false,
        }))
    })
    .map_err(|e| format!("no headless wgpu adapter: {e}"))?;

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("spheradian-boot-3d-headless"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|e| format!("headless request_device failed: {e}"))?;

    Ok(BootRenderer::new(
        device,
        queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        width,
        height,
    ))
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("boot-3d-depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth24Plus,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}
