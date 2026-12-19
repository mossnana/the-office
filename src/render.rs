use crate::figure::Draw;
use crate::layout::{DEPTH, WIDTH};
use crate::mesh::{Mesh, Vertex};
use crate::scene::Scene;
use bytemuck::{Pod, Zeroable};
use egui_wgpu::{Renderer as UiRenderer, RendererOptions, ScreenDescriptor};
use glam::{Mat4, Vec2, Vec3, Vec4, vec3};

const SAMPLES: u32 = 4;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;
const SHADOW_SIZE: u32 = 2048;
const MAX_DRAWS: usize = 1024;
const DAY_BG: wgpu::Color = wgpu::Color { r: 0.427, g: 0.549, b: 0.596, a: 1.0 };
const NIGHT_BG: wgpu::Color = wgpu::Color { r: 0.075, g: 0.09, b: 0.145, a: 1.0 };

fn orthographic(width: f32, height: f32, near: f32, far: f32) -> Mat4 {
    let depth = 1.0 / (near - far);
    Mat4::from_cols(
        Vec4::X * (2.0 / width),
        Vec4::Y * (2.0 / height),
        Vec4::Z * depth,
        Vec4::new(0.0, 0.0, near * depth, 1.0),
    )
}

fn look_at(eye: Vec3, target: Vec3) -> Mat4 {
    let forward = (target - eye).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    Mat4::from_cols(right.extend(0.0), up.extend(0.0), (-forward).extend(0.0), Vec4::W).transpose() * Mat4::from_translation(-eye)
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub focus: Vec3,
    pub span: f32,
    pub aspect: f32,
}

impl Camera {
    pub fn home(aspect: f32) -> Self {
        Self { focus: vec3(WIDTH * 0.5, 0.25, DEPTH * 0.49), span: (38.0 / aspect).max(26.0), aspect }
    }

    fn away() -> Vec3 {
        vec3(1.0, 0.98, 1.0).normalize()
    }

    pub fn matrix(&self) -> Mat4 {
        let eye = self.focus + Self::away() * 40.0;
        orthographic(self.span * self.aspect, self.span, 1.0, 90.0) * look_at(eye, self.focus)
    }

    pub fn to_screen(&self, point: Vec3, size: Vec2) -> Vec2 {
        let clip = self.matrix().project_point3(point);
        Vec2::new((clip.x * 0.5 + 0.5) * size.x, (0.5 - clip.y * 0.5) * size.y)
    }

    pub fn to_floor(&self, screen: Vec2, size: Vec2) -> Vec2 {
        let clip = vec3(screen.x / size.x * 2.0 - 1.0, 1.0 - screen.y / size.y * 2.0, 0.0);
        let origin = self.matrix().inverse().project_point3(clip);
        let direction = -Self::away();
        let hit = origin + direction * (-origin.y / direction.y);
        Vec2::new(hit.x, hit.z)
    }

    pub fn pan(&mut self, from: Vec2, to: Vec2, size: Vec2) {
        let shift = self.to_floor(from, size) - self.to_floor(to, size);
        self.focus.x = (self.focus.x + shift.x).clamp(0.0, WIDTH);
        self.focus.z = (self.focus.z + shift.y).clamp(0.0, DEPTH);
    }

    pub fn zoom(&mut self, factor: f32, around: Vec2, size: Vec2) {
        let before = self.to_floor(around, size);
        self.span = (self.span * factor).clamp(4.0, 42.0);
        let after = self.to_floor(around, size);
        let shift = before - after;
        self.focus.x = (self.focus.x + shift.x).clamp(0.0, WIDTH);
        self.focus.z = (self.focus.z + shift.y).clamp(0.0, DEPTH);
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view: Mat4,
    light: Mat4,
    sun: [f32; 4],
}

pub struct UiFrame {
    pub textures: egui::TexturesDelta,
    pub primitives: Vec<egui::ClippedPrimitive>,
    pub pixels_per_point: f32,
}

struct Targets {
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    size: (u32, u32),
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    solid: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    globals_group: wgpu::BindGroup,
    shadow_group: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    targets: Option<Targets>,
    ui: UiRenderer,
    scene: Scene,
}

pub fn find_gpu(instance: &wgpu::Instance, surface: Option<&wgpu::Surface>) -> Result<wgpu::Adapter, String> {
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        force_fallback_adapter: false,
        compatible_surface: surface,
        apply_limit_buckets: false,
    };
    let adapter = pollster::block_on(instance.request_adapter(&options)).map_err(|error| error.to_string())?;
    let info = adapter.get_info();
    if info.device_type == wgpu::DeviceType::Cpu {
        return Err(format!("only a software renderer is available ({})", info.name));
    }
    Ok(adapter)
}

fn buffer(device: &wgpu::Device, queue: &wgpu::Queue, usage: wgpu::BufferUsages, bytes: &[u8]) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: bytes.len() as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buffer, 0, bytes);
    buffer
}

impl Renderer {
    pub fn new(adapter: &wgpu::Adapter, format: wgpu::TextureFormat, mesh: Mesh, scene: Scene) -> Result<Self, String> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: None,
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|error| error.to_string())?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let shadow_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: SHADOW_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &shadow_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&shadow_sampler) },
            ],
        });

        let vertex_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4];
        let instance_attributes = wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
        let buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &vertex_attributes,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Mat4>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &instance_attributes,
            }),
        ];
        let pipeline = |shadow: bool, blend: Option<wgpu::BlendState>| {
            let groups = [Some(&globals_layout), Some(&shadow_layout)];
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: if shadow { &groups[..1] } else { &groups },
                immediate_size: 0,
            });
            let targets = [Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(if shadow { "shadow_vertex" } else { "vertex" }),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: if shadow { SHADOW_FORMAT } else { DEPTH_FORMAT },
                    depth_write_enabled: Some(blend.is_none()),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: if shadow {
                        wgpu::DepthBiasState { constant: 1, slope_scale: 1.5, clamp: 0.0 }
                    } else {
                        Default::default()
                    },
                }),
                multisample: wgpu::MultisampleState { count: if shadow { 1 } else { SAMPLES }, ..Default::default() },
                fragment: (!shadow).then_some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let solid = pipeline(false, None);
        let glass = pipeline(false, Some(wgpu::BlendState::ALPHA_BLENDING));
        let shadow = pipeline(true, None);
        let vertices = buffer(&device, &queue, wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&mesh.vertices));
        let indices = buffer(&device, &queue, wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&mesh.indices));
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (MAX_DRAWS * size_of::<Mat4>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ui = UiRenderer::new(&device, format, RendererOptions { msaa_samples: 1, ..Default::default() });
        Ok(Self {
            device,
            queue,
            format,
            solid,
            glass,
            shadow,
            globals,
            globals_group,
            shadow_group,
            shadow_view,
            vertices,
            indices,
            instances,
            targets: None,
            ui,
            scene,
        })
    }

    fn resize_targets(&mut self, size: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|targets| targets.size == size) {
            return;
        }
        self.targets = None;
        let target = |format| {
            self.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: SAMPLES,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        self.targets = Some(Targets { color: target(self.format), depth: target(DEPTH_FORMAT), size });
    }

    pub fn draw(&mut self, output: &wgpu::TextureView, size: (u32, u32), camera: &Camera, draws: &[Draw], night: bool, ui: UiFrame) {
        self.resize_targets(size);
        let sun = if night { vec3(0.55, 0.52, 0.65).normalize() } else { vec3(0.42, 0.82, 0.62).normalize() };
        let center = vec3(WIDTH * 0.5, 0.0, DEPTH * 0.5);
        let light = orthographic(36.0, 30.0, 1.0, 65.0) * look_at(center + sun * 32.0, center);
        let globals = Globals { view: camera.matrix(), light, sun: sun.extend(if night { 1.0 } else { 0.0 }).to_array() };
        let background = if night { NIGHT_BG } else { DAY_BG };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let draws = &draws[..draws.len().min(MAX_DRAWS - 1)];
        let mut matrices = Vec::with_capacity(draws.len() + 1);
        matrices.push(Mat4::IDENTITY);
        matrices.extend(draws.iter().map(|(_, matrix)| *matrix));
        self.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&matrices));

        let screen = ScreenDescriptor { size_in_pixels: [size.0, size.1], pixels_per_point: ui.pixels_per_point };
        self.upload_textures(&ui.textures);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let extra = self.ui.update_buffers(&self.device, &self.queue, &mut encoder, &ui.primitives, &screen);
        let targets = self.targets.as_ref().expect("targets were just created");
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                depth_stencil_attachment: Some(depth_attachment(&self.shadow_view, wgpu::StoreOp::Store)),
                ..Default::default()
            });
            pass.set_pipeline(&self.shadow);
            self.draw_solid(&mut pass, draws);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.color,
                    depth_slice: None,
                    resolve_target: Some(output),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(background), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(depth_attachment(&targets.depth, wgpu::StoreOp::Discard)),
                ..Default::default()
            });
            pass.set_pipeline(&self.solid);
            pass.set_bind_group(1, &self.shadow_group, &[]);
            self.draw_solid(&mut pass, draws);
            pass.set_pipeline(&self.glass);
            pass.draw_indexed(self.scene.glass.clone(), 0, 0..1);
        }
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: output,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.ui.render(&mut pass, &ui.primitives, &screen);
        }
        self.queue.submit(extra.into_iter().chain([encoder.finish()]));
        self.release_textures(ui.textures);
    }

    fn draw_solid(&self, pass: &mut wgpu::RenderPass, draws: &[Draw]) {
        pass.set_bind_group(0, &self.globals_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(self.scene.solid.clone(), 0, 0..1);
        for (index, (range, _)) in draws.iter().enumerate() {
            let instance = index as u32 + 1;
            pass.draw_indexed(range.clone(), 0, instance..instance + 1);
        }
    }

    pub fn keep_textures(&mut self, textures: egui::TexturesDelta) {
        self.upload_textures(&textures);
        self.release_textures(textures);
    }

    fn upload_textures(&mut self, textures: &egui::TexturesDelta) {
        for (id, deltas) in &textures.set {
            for delta in deltas {
                self.ui.update_texture(&self.device, &self.queue, *id, delta);
            }
        }
    }

    fn release_textures(&mut self, mut textures: egui::TexturesDelta) {
        for id in &textures.free {
            self.ui.free_texture(id);
        }
        textures.clear();
    }

    pub fn screens(&self) -> &[std::ops::Range<u32>; 2] {
        &self.scene.screens
    }
}

fn depth_attachment(view: &wgpu::TextureView, store: wgpu::StoreOp) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store }),
        stencil_ops: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_and_screen_round_trip() {
        let camera = Camera { focus: vec3(9.0, 0.3, 6.0), span: 12.0, aspect: 1.6 };
        let size = Vec2::new(1280.0, 800.0);
        let point = Vec2::new(11.0, 7.5);
        let screen = camera.to_screen(vec3(point.x, 0.0, point.y), size);
        assert!(camera.to_floor(screen, size).distance(point) < 0.01);
    }
}
