use crate::art::{bounds, unproject};
use crate::plan::MAIN;
use egui_wgpu::{Renderer as UiRenderer, RendererOptions, ScreenDescriptor};
use glam::Vec2;

const DAY_BG: wgpu::Color = wgpu::Color { r: 0.106, g: 0.114, b: 0.212, a: 1.0 };
const NIGHT_BG: wgpu::Color = wgpu::Color { r: 0.055, g: 0.063, b: 0.125, a: 1.0 };

#[derive(Clone, Copy)]
pub struct Camera {
    pub site: usize,
    pub focus: Vec2,
    pub span: f32,
    pub aspect: f32,
}

impl Camera {
    pub fn home(aspect: f32) -> Self {
        Self::at(MAIN, aspect)
    }

    pub fn at(site: usize, aspect: f32) -> Self {
        let (min, max) = bounds(site);
        let size = max - min;
        Self { site, focus: (min + max) * 0.5, span: (size.x / aspect).max(size.y), aspect }
    }

    fn keep_inside(&self, focus: Vec2) -> Vec2 {
        let (min, max) = bounds(self.site);
        focus.clamp(min, max)
    }

    pub fn to_screen(&self, point: Vec2, size: Vec2) -> Vec2 {
        (point - self.focus) * (size.y / self.span) + size * 0.5
    }

    fn to_image(self, screen: Vec2, size: Vec2) -> Vec2 {
        (screen - size * 0.5) * (self.span / size.y) + self.focus
    }

    pub fn to_floor(&self, screen: Vec2, size: Vec2) -> Vec2 {
        unproject(self.to_image(screen, size))
    }

    pub fn pan(&mut self, from: Vec2, to: Vec2, size: Vec2) {
        let shift = self.to_image(from, size) - self.to_image(to, size);
        self.focus = self.keep_inside(self.focus + shift);
    }

    pub fn zoom(&mut self, factor: f32, around: Vec2, size: Vec2) {
        let before = self.to_image(around, size);
        self.span = (self.span * factor).clamp(220.0, 2200.0);
        let after = self.to_image(around, size);
        self.focus = self.keep_inside(self.focus + before - after);
    }
}

pub struct UiFrame {
    pub textures: egui::TexturesDelta,
    pub primitives: Vec<egui::ClippedPrimitive>,
    pub pixels_per_point: f32,
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    ui: UiRenderer,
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

impl Renderer {
    pub fn new(adapter: &wgpu::Adapter, format: wgpu::TextureFormat) -> Result<Self, String> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: None,
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|error| error.to_string())?;
        let ui = UiRenderer::new(&device, format, RendererOptions { msaa_samples: 1, ..Default::default() });
        Ok(Self { device, queue, ui })
    }

    pub fn draw(&mut self, output: &wgpu::TextureView, size: (u32, u32), night: bool, ui: UiFrame) {
        let screen = ScreenDescriptor { size_in_pixels: [size.0, size.1], pixels_per_point: ui.pixels_per_point };
        self.upload_textures(&ui.textures);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let extra = self.ui.update_buffers(&self.device, &self.queue, &mut encoder, &ui.primitives, &screen);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: output,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(if night { NIGHT_BG } else { DAY_BG }), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.ui.render(&mut pass, &ui.primitives, &screen);
        }
        self.queue.submit(extra.into_iter().chain([encoder.finish()]));
        self.release_textures(ui.textures);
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::project;

    #[test]
    fn floor_and_screen_round_trip() {
        let camera = Camera { site: MAIN, focus: Vec2::new(500.0, 400.0), span: 600.0, aspect: 1.6 };
        let size = Vec2::new(1280.0, 800.0);
        let point = Vec2::new(11.0, 7.5);
        let screen = camera.to_screen(project(point), size);
        assert!(camera.to_floor(screen, size).distance(point) < 0.01);
    }
}
