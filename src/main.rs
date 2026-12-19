#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use glam::Vec2;
use paper_office::agents::reservations;
use paper_office::cast::Cast;
use paper_office::config::{self, Settings};
use paper_office::figure::{Draw, Figure, build_prop};
use paper_office::install::{self, Tool};
use paper_office::layout::Layout;
use paper_office::mesh::Mesh;
use paper_office::payload::{AgentEvent, Signal, shorten};
use paper_office::pose::{PROPS, Prop};
use paper_office::render::{Camera, Renderer, UiFrame, find_gpu};
use paper_office::rng::Rng;
use paper_office::scene;
use paper_office::server::{Message, Remote, Server};
use paper_office::sim::{Pace, Status, World};
use paper_office::ui::{self, Approval, Command, Connections, UiState};
use serde_json::{Value, json};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{CursorIcon, Window, WindowId};

struct Office {
    world: World,
    figures: Vec<Figure>,
    props: Vec<(Prop, Range<u32>)>,
    settings: Settings,
    state: UiState,
    approvals: Vec<Approval>,
    links: Connections,
    camera: Camera,
    context: egui::Context,
    approvals_enabled: Arc<AtomicBool>,
}

impl Office {
    fn new(mesh: &mut Mesh, settings: Settings) -> Self {
        let layout = Layout::new();
        let cast = Cast::load(&layout);
        let figures = cast.characters.iter().map(|character| Figure::build(mesh, &character.look)).collect();
        let props = PROPS.into_iter().map(|prop| (prop, build_prop(mesh, prop))).collect();
        let mut world = World::new(cast, layout, Rng::from_clock());
        world.lively = settings.lively;
        let context = egui::Context::default();
        ui::setup(&context);
        let hook = std::env::current_exe().unwrap_or_default().with_file_name(format!("paper-office-hook{}", std::env::consts::EXE_SUFFIX));
        let links = Connections { port: None, claude: false, codex: false, hook_path: hook.to_string_lossy().into_owned() };
        Self { world, figures, props, settings, state: UiState::default(), approvals: Vec::new(), links, camera: Camera::home(1.6), context, approvals_enabled: Arc::default() }
    }

    fn refresh_links(&mut self) {
        self.links.claude = install::is_installed(&Tool::Claude.settings_path());
        self.links.codex = install::is_installed(&Tool::Codex.settings_path());
    }

    fn update(&mut self, dt: f32) {
        for index in 0..self.world.actors.len() {
            let key = self.world.agents.job_of(index).map(|job| job.key.clone());
            self.world.actors[index].asking = key.is_some_and(|key| self.approvals.iter().any(|approval| approval.key == key));
        }
        self.world.update(dt);
        if self.state.notice.as_ref().is_some_and(|(_, until)| self.world.now >= *until) {
            self.state.notice = None;
        }
        let now = self.world.now;
        let reactions = self.world.agents.expire(now);
        self.world.react(reactions);
    }

    fn draws(&mut self, screens: &[Range<u32>; 2]) -> Vec<Draw> {
        let mut draws = Vec::with_capacity(160);
        for (index, figure) in self.figures.iter().enumerate() {
            let actor = &mut self.world.actors[index];
            let prop = self.props.iter().find(|(prop, _)| *prop == actor.prop).map(|(_, range)| range.clone());
            actor.head = figure.place(actor.pos, actor.yaw, &actor.pose, prop, &mut draws) + glam::Vec3::Y * 0.18;
        }
        for index in 0..self.figures.len() {
            let desk = self.world.layout.desks[self.world.cast.characters[index].desk];
            if self.world.agents.is_working(index) && !desk.standing {
                let variant = (self.world.now * 1.5) as usize % 2;
                draws.push((screens[variant].clone(), scene::screen_matrix(desk.pos, desk.yaw)));
            }
        }
        draws
    }

    fn interface(&mut self, input: egui::RawInput) -> egui::FullOutput {
        let context = self.context.clone();
        let mut commands = Vec::new();
        let output = context.run_pass(input, |ctx| {
            commands.extend(ui::show(ctx, &self.world, &self.camera, &mut self.state, &self.approvals, &mut self.settings, &self.links));
        });
        commands.into_iter().for_each(|command| self.run(command));
        output
    }

    fn run(&mut self, command: Command) {
        match command {
            Command::Act(actor, action) => {
                self.world.act(actor, action);
                self.state.selected = None;
            }
            Command::Say(actor) => self.world.say_something(actor),
            Command::Walk(actor, place) => {
                self.world.walk_to_place(actor, place);
                self.deselect();
            }
            Command::Home(actor) => {
                self.world.go_home(actor);
                self.deselect();
            }
            Command::Pin(cwd, actor) => {
                let id = self.world.cast.characters[actor].id.clone();
                self.settings.pins.insert(cwd, id);
                config::save_settings(&self.settings);
            }
            Command::Unpin(actor) => {
                let id = &self.world.cast.characters[actor].id;
                self.settings.pins.retain(|_, pinned| pinned != id);
                config::save_settings(&self.settings);
            }
            Command::Decide(id, decision) => {
                if let Some(index) = self.approvals.iter().position(|approval| approval.id == id) {
                    let approval = self.approvals.remove(index);
                    if approval.reply.send(decision).is_err() {
                        self.notify("That request was already answered in the terminal.");
                    }
                    self.show_next_approval();
                }
            }
            Command::ToggleNight => {
                self.settings.night = !self.settings.night;
                config::save_settings(&self.settings);
            }
            Command::SettingsChanged => {
                self.approvals_enabled.store(self.settings.approvals, Ordering::Relaxed);
                self.world.lively = self.settings.lively;
                config::save_settings(&self.settings);
            }
        }
    }

    fn deselect(&mut self) {
        self.state.selected = None;
        self.state.places_open = false;
        self.state.picking_floor = false;
    }

    fn notify(&mut self, text: &str) {
        self.state.notice = Some((text.to_owned(), self.world.now + 4.0));
    }

    fn show_next_approval(&mut self) {
        if let Some(next) = self.approvals.first_mut() {
            next.shown_at = self.world.now;
        }
    }

    fn apply(&mut self, event: &AgentEvent) {
        let ids: Vec<&str> = self.world.cast.characters.iter().map(|character| character.id.as_str()).collect();
        let reserved = reservations(&ids, &self.settings.pins);
        let offset = self.world.random_offset();
        let now = self.world.now;
        let reactions = self.world.agents.apply(event, now, &reserved, offset);
        self.world.react(reactions);
    }

    fn withdraw_approvals(&mut self, event: &AgentEvent) {
        let key = event.key();
        let session = event.session_key();
        let helpers = format!("{session}:");
        let first = self.approvals.first().map(|approval| approval.id);
        self.approvals.retain(|approval| match event.signal {
            Signal::Ended => approval.key != session && !approval.key.starts_with(&helpers),
            Signal::Prompt | Signal::TurnDone | Signal::TurnFailed | Signal::Interrupted | Signal::HelperDone => approval.key != key,
            _ => true,
        });
        if first != self.approvals.first().map(|approval| approval.id) {
            self.show_next_approval();
        }
    }

    fn receive(&mut self, message: Message) {
        match message {
            Message::Event(event) => {
                self.withdraw_approvals(&event);
                self.apply(&event);
            }
            Message::Permission { id, event, reply } => {
                self.apply(&event);
                debug_assert_eq!(event.signal, Signal::Permission);
                let key = event.key();
                if let Some(actor) = self.world.agents.jobs.iter().find(|job| job.key == key).and_then(|job| job.actor) {
                    self.world.say_ask(actor);
                }
                self.approvals.push(Approval {
                    id,
                    key,
                    project: event.project(),
                    source: event.source,
                    tool: event.tool,
                    detail: event.detail,
                    shown_at: self.world.now,
                    reply,
                });
            }
            Message::PermissionGone(id) => {
                let was_first = self.approvals.first().is_some_and(|approval| approval.id == id);
                self.approvals.retain(|approval| approval.id != id);
                if was_first {
                    self.show_next_approval();
                }
            }
            Message::Remote { actor, command, reply } => {
                let _ = reply.send(self.remote(&actor, command));
            }
            Message::Describe(reply) => {
                let _ = reply.send(self.describe());
            }
        }
    }

    fn remote(&mut self, actor: &str, command: Remote) -> Result<(), String> {
        let actor = self.world.find(actor).ok_or("unknown character")?;
        match command {
            Remote::Say(text) if text.is_empty() => self.world.say_something(actor),
            Remote::Say(text) => self.world.say(actor, text),
            Remote::Action(label) => {
                let actions = &self.world.cast.characters[actor].actions;
                let index = actions.iter().position(|action| action.label.eq_ignore_ascii_case(&label)).ok_or("unknown action")?;
                self.world.act(actor, index);
            }
            Remote::Walk(place) if place == "desk" => drop(self.world.go_home(actor)),
            Remote::Walk(place) => {
                if !self.world.walk_to_place(actor, &place) {
                    return Err("unknown place".into());
                }
            }
        }
        Ok(())
    }

    fn describe(&self) -> Value {
        let characters: Vec<Value> = (0..self.world.actors.len())
            .map(|index| {
                let character = &self.world.cast.characters[index];
                let status = match self.world.status(index) {
                    Status::Available => "green",
                    Status::Playing => "yellow",
                    Status::Busy => "red",
                };
                json!({
                    "id": character.id,
                    "name": character.name,
                    "status": status,
                    "project": self.world.agents.job_of(index).map(|job| job.project()),
                    "actions": character.actions.iter().map(|action| action.label.as_str()).collect::<Vec<_>>(),
                })
            })
            .collect();
        let places: Vec<&str> = self.world.layout.places.iter().map(|place| place.id).collect();
        json!({"characters": characters, "places": places, "waiting": self.world.agents.waiting(), "approvals": self.approvals.len()})
    }

    fn actor_at(&self, point: Vec2, size: Vec2) -> Option<usize> {
        let scale = size.y / self.camera.span;
        (0..self.world.actors.len())
            .filter_map(|index| {
                let actor = &self.world.actors[index];
                let height = if actor.is_seated() { 0.75 } else { 0.85 };
                let center = self.camera.to_screen(glam::vec3(actor.pos.x, height, actor.pos.y), size);
                let offset = (point - center) / scale;
                let tag = self.camera.to_screen(actor.head, size);
                let on_tag = (point.x - tag.x).abs() < 34.0 && (point.y - tag.y).abs() < 11.0;
                let on_body = offset.x.abs() < 0.36 && offset.y.abs() < 0.8;
                (on_tag || on_body).then_some((index, offset.length()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }
}

struct Graphics {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    input: egui_winit::State,
}

struct App {
    office: Office,
    mesh: Option<Mesh>,
    graphics: Option<Graphics>,
    server: Option<Server>,
    failure: Option<String>,
    last_tick: Instant,
    last_frame: Instant,
    dirty: bool,
    ui_wake: Option<Instant>,
    occluded: bool,
    focused: bool,
    cursor: Vec2,
    press: Option<(Vec2, bool)>,
}

impl App {
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let icon = winit::window::Icon::from_rgba(include_bytes!("../assets/icon-64.rgba").to_vec(), 64, 64).ok();
        let attributes = Window::default_attributes()
            .with_title("The Office — Dunder Mifflin Scranton")
            .with_window_icon(icon)
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(760.0, 520.0));
        let window = Arc::new(event_loop.create_window(attributes).map_err(|error| error.to_string())?);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone()).map_err(|error| error.to_string())?;
        let adapter = find_gpu(&instance, Some(&surface))?;
        let size = window.inner_size();
        let capabilities = surface.get_capabilities(&adapter);
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("the GPU cannot draw to this window")?;
        config.format = capabilities.formats.iter().copied().find(|format| !format.is_srgb()).unwrap_or(config.format);
        config.present_mode = wgpu::PresentMode::Fifo;
        config.desired_maximum_frame_latency = 1;
        let mut mesh = self.mesh.take().ok_or("the window was already opened")?;
        let scene = scene::build(&mut mesh, &self.office.world.layout);
        let renderer = Renderer::new(&adapter, config.format, mesh, scene)?;
        surface.configure(&renderer.device, &config);
        let input = egui_winit::State::new(
            self.office.context.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(renderer.device.limits().max_texture_dimension_2d as usize),
        );
        self.office.camera = Camera::home(config.width as f32 / config.height as f32);
        self.graphics = Some(Graphics { window, surface, config, renderer, input });
        Ok(())
    }

    fn points(&self) -> Vec2 {
        self.graphics.as_ref().map_or(Vec2::ONE, |graphics| {
            let size = graphics.window.inner_size().to_logical::<f32>(graphics.window.scale_factor());
            Vec2::new(size.width, size.height)
        })
    }

    fn tick(&mut self) {
        let elapsed = self.last_tick.elapsed().as_secs_f32();
        self.last_tick = Instant::now();
        let mut remaining = elapsed.min(5.0);
        while remaining > 0.0 {
            let step = remaining.min(0.05);
            self.office.update(step);
            remaining -= step;
        }
    }

    fn render(&mut self) {
        self.tick();
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        self.dirty = false;
        self.last_frame = Instant::now();
        let draws = self.office.draws(graphics.renderer.screens());
        let input = graphics.input.take_egui_input(&graphics.window);
        let output = self.office.interface(input);
        graphics.input.handle_platform_output(&graphics.window, output.platform_output);
        self.ui_wake = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .filter(|viewport| viewport.repaint_delay < Duration::from_secs(3600))
            .map(|viewport| Instant::now() + viewport.repaint_delay);
        let frame = UiFrame {
            primitives: self.office.context.tessellate(output.shapes, output.pixels_per_point),
            textures: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
        };
        let texture = match graphics.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => Some(texture),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                graphics.surface.configure(&graphics.renderer.device, &graphics.config);
                match graphics.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(texture) | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => Some(texture),
                    _ => None,
                }
            }
            _ => None,
        };
        let Some(texture) = texture else {
            graphics.renderer.keep_textures(frame.textures);
            self.ui_wake = Some(Instant::now() + Duration::from_millis(250));
            return;
        };
        let view = texture.texture.create_view(&Default::default());
        graphics.renderer.draw(&view, (graphics.config.width, graphics.config.height), &self.office.camera, &draws, self.office.settings.night, frame);
        graphics.window.pre_present_notify();
        graphics.renderer.queue.present(texture);
    }

    fn click(&mut self, point: Vec2) {
        let size = self.points();
        if let (true, Some(actor)) = (self.office.state.picking_floor, self.office.state.selected) {
            let target = self.office.camera.to_floor(point, size);
            self.office.world.walk_to_point(actor, target);
            self.office.deselect();
            return;
        }
        let hit = self.office.actor_at(point, size);
        self.office.deselect();
        self.office.state.selected = hit;
    }

    fn pointer_moved(&mut self, point: Vec2, over_ui: bool) {
        let size = self.points();
        let previous = std::mem::replace(&mut self.cursor, point);
        if let Some((start, dragging)) = &mut self.press {
            *dragging |= start.distance(point) > 5.0;
            if *dragging {
                self.office.camera.pan(previous, point, size);
                self.dirty = true;
            }
            return;
        }
        let hovered = if over_ui { None } else { self.office.actor_at(point, size) };
        if hovered != self.office.state.hovered {
            self.office.state.hovered = hovered;
            self.dirty = true;
        }
        if let (false, Some(graphics)) = (over_ui, &self.graphics) {
            let icon = if hovered.is_some() || self.office.state.picking_floor { CursorIcon::Pointer } else { CursorIcon::Default };
            graphics.window.set_cursor(icon);
        }
    }
}

impl ApplicationHandler<Message> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.graphics.is_some() {
            return;
        }
        if let Err(error) = self.open(event_loop) {
            self.failure = Some(error);
            event_loop.exit();
            return;
        }
        self.office.refresh_links();
        self.last_tick = Instant::now();
        self.dirty = true;
    }

    fn user_event(&mut self, _: &ActiveEventLoop, message: Message) {
        let wants_attention = matches!(message, Message::Permission { .. });
        self.tick();
        self.office.receive(message);
        self.dirty = true;
        if let (true, false, Some(graphics)) = (wants_attention, self.focused, &self.graphics) {
            graphics.window.request_user_attention(Some(winit::window::UserAttentionType::Informational));
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        if event == WindowEvent::RedrawRequested {
            self.render();
            return;
        }
        let response = graphics.input.on_window_event(&graphics.window, &event);
        let over_ui = self.office.context.is_pointer_over_egui();
        let scale = graphics.window.scale_factor();
        self.dirty |= response.repaint && !matches!(event, WindowEvent::CursorMoved { .. }) || over_ui;
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                graphics.config.width = size.width;
                graphics.config.height = size.height;
                graphics.surface.configure(&graphics.renderer.device, &graphics.config);
                self.office.camera.aspect = size.width as f32 / size.height as f32;
                self.dirty = true;
            }
            WindowEvent::Occluded(occluded) => {
                self.occluded = occluded;
                self.dirty = true;
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                if focused {
                    self.office.refresh_links();
                }
                self.dirty = true;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let point: PhysicalPosition<f64> = position;
                self.pointer_moved(Vec2::new((point.x / scale) as f32, (point.y / scale) as f32), over_ui);
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, .. } if !response.consumed && !over_ui => {
                self.press = Some((self.cursor, false));
            }
            WindowEvent::MouseInput { state: ElementState::Released, button, .. } => {
                if let Some((_, dragged)) = self.press.take()
                    && !dragged
                    && button == MouseButton::Left
                {
                    self.click(self.cursor);
                }
                self.dirty = true;
            }
            WindowEvent::MouseWheel { delta, .. } if !over_ui => {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 0.1,
                    MouseScrollDelta::PixelDelta(offset) => offset.y as f32 * 0.004,
                };
                let size = self.points();
                self.office.camera.zoom((-amount).exp(), self.cursor, size);
                self.dirty = true;
            }
            WindowEvent::PinchGesture { delta, .. } => {
                let size = self.points();
                self.office.camera.zoom((-delta as f32).exp(), self.cursor, size);
                self.dirty = true;
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => match event.logical_key.as_ref() {
                Key::Named(NamedKey::Escape) => {
                    self.office.deselect();
                    self.office.state.settings_open = false;
                    self.dirty = true;
                }
                Key::Character("r" | "R") => {
                    self.office.camera = Camera::home(self.office.camera.aspect);
                    self.dirty = true;
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if self.occluded {
            if now >= self.last_tick + Duration::from_secs(1) {
                self.tick();
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.last_tick + Duration::from_secs(1)));
            return;
        }
        let world = &self.office.world;
        let lively_frame = Duration::from_millis(if self.focused { 33 } else { 50 });
        let mut due = match world.pace() {
            Pace::Lively => self.last_frame + lively_frame,
            Pace::Gentle => self.last_frame + Duration::from_millis(110),
            Pace::Still => self.last_tick + Duration::from_secs(60),
        };
        due = due.min(self.last_tick + Duration::from_secs_f64((world.next_change() - world.now).clamp(0.0, 60.0)));
        if let Some(approval) = self.office.approvals.first() {
            let arms_in = approval.shown_at + 0.75 - world.now;
            if arms_in > -0.2 {
                due = due.min(self.last_tick + Duration::from_secs_f64(arms_in.max(0.0)));
            }
        }
        if let Some((_, until)) = &self.office.state.notice {
            due = due.min(self.last_tick + Duration::from_secs_f64((until - world.now).max(0.0)));
        }
        if let Some(wake) = self.ui_wake {
            due = due.min(wake);
        }
        if self.dirty {
            due = now;
        }
        due = due.max(self.last_frame + lively_frame);
        if now >= due {
            if let Some(graphics) = &self.graphics {
                graphics.window.request_redraw();
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(now + lively_frame));
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(due));
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(server) = &self.server {
            server.withdraw();
        }
    }
}

fn start_server(settings: &Settings, proxy: EventLoopProxy<Message>) -> Option<Server> {
    let proxy = Mutex::new(proxy);
    let outbox = Arc::new(move |message| {
        if let Ok(proxy) = proxy.lock() {
            let _ = proxy.send_event(message);
        }
    });
    let started = Server::start(settings, outbox).and_then(|server| server.announce().map(|()| server));
    started.map_err(|error| eprintln!("webhook: {}", shorten(&error.to_string(), 200))).ok()
}

#[cfg(target_os = "macos")]
fn show_failure(text: &str) {
    let script = "on run argv\ndisplay alert \"The Office cannot start\" message (item 1 of argv) as critical\nend run";
    let _ = std::process::Command::new("osascript").args(["-e", script, text]).status();
}

#[cfg(windows)]
fn show_failure(text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: *mut std::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    let wide = |value: &str| value.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, caption) = (wide(text), wide("The Office cannot start"));
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x10) };
}

#[cfg(not(any(windows, target_os = "macos")))]
fn show_failure(_: &str) {}

fn main() {
    let settings = config::load_settings();
    let mut mesh = Mesh::default();
    let office = Office::new(&mut mesh, settings);
    #[cfg(feature = "snapshot")]
    if std::env::args().nth(1).as_deref() == Some("--snapshot") {
        snapshot::run(office, mesh);
        return;
    }
    let event_loop = EventLoop::<Message>::with_user_event().build().expect("the window system is available");
    let server = start_server(&office.settings, event_loop.create_proxy());
    let mut app = App {
        office,
        mesh: Some(mesh),
        graphics: None,
        server,
        failure: None,
        last_tick: Instant::now(),
        last_frame: Instant::now() - Duration::from_secs(1),
        dirty: true,
        ui_wake: None,
        occluded: false,
        focused: true,
        cursor: Vec2::ZERO,
        press: None,
    };
    app.office.links.port = app.server.as_ref().map(|server| server.info.port);
    if let Some(server) = &app.server {
        app.office.approvals_enabled = server.approvals.clone();
    }
    if let Err(error) = event_loop.run_app(&mut app) {
        app.failure = Some(error.to_string());
    }
    if let Some(failure) = app.failure {
        let text = format!("The Office needs a working graphics card and driver.\n\n{failure}");
        eprintln!("{text}");
        show_failure(&text);
        std::process::exit(1);
    }
}

#[cfg(feature = "snapshot")]
mod snapshot {
    use super::*;

    pub fn run(mut office: Office, mut mesh: Mesh) {
        let arguments: Vec<String> = std::env::args().skip(2).collect();
        let number = |index: usize, fallback: f32| arguments.get(index).and_then(|value| value.parse().ok()).unwrap_or(fallback);
        let mode = arguments.get(1).map_or("calm", String::as_str).to_owned();
        let (width, height) = (2048u32, 1280u32);
        let scene = scene::build(&mut mesh, &office.world.layout);
        println!("{} vertices, {} triangles", mesh.vertices.len(), mesh.indices.len() / 3);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = find_gpu(&instance, None).expect("a GPU");
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut renderer = Renderer::new(&adapter, format, mesh, scene).expect("a renderer");
        let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        office.camera = Camera::home(width as f32 / height as f32);
        office.camera.span = number(3, office.camera.span);
        office.camera.focus.x = number(4, office.camera.focus.x);
        office.camera.focus.z = number(5, office.camera.focus.z);
        if mode == "night" {
            office.settings.night = true;
            demo(&mut office);
        } else if mode != "calm" {
            demo(&mut office);
        }
        (0..(number(2, 3.0) * 30.0) as u32).for_each(|_| office.update(1.0 / 30.0));
        if mode == "menu" {
            office.state.selected = Some(0);
            office.state.settings_open = true;
        }
        let size = egui::vec2(width as f32 * 0.5, height as f32 * 0.5);
        for _ in 0..3 {
            let draws = office.draws(renderer.screens());
            let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
            input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(2.0);
            let output = office.interface(input);
            let frame = UiFrame {
                primitives: office.context.tessellate(output.shapes, output.pixels_per_point),
                textures: output.textures_delta,
                pixels_per_point: output.pixels_per_point,
            };
            renderer.draw(&texture.create_view(&Default::default()), (width, height), &office.camera, &draws, office.settings.night, frame);
        }
        save(&renderer, &texture, width, height, &arguments[0]);
    }

    fn demo(office: &mut Office) {
        for (session, name) in [("a", "UserPromptSubmit"), ("b", "UserPromptSubmit"), ("c", "PreToolUse")] {
            let event = json!({"hook_event_name": name, "session_id": session, "cwd": format!("/work/shop-{session}"), "tool_name": "Bash", "tool_input": {"command": "cargo test"}});
            office.apply(&paper_office::payload::parse("claude", &event).expect("an event"));
        }
        let ask = json!({"hook_event_name": "PermissionRequest", "session_id": "a", "cwd": "/work/shop-a", "tool_name": "Bash", "tool_input": {"command": "git push origin main", "description": "Publish the release branch"}});
        let (reply, answer) = std::sync::mpsc::channel();
        std::mem::forget(answer);
        office.receive(Message::Permission { id: 1, event: paper_office::payload::parse("claude", &ask).expect("an event"), reply });
        for actor in [0, 3, 6, 7, 8, 18] {
            office.world.act(actor, 0);
        }
    }

    fn save(renderer: &Renderer, texture: &wgpu::Texture, width: u32, height: u32, path: &str) {
        let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (width * height * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = renderer.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        renderer.queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |result| result.expect("readable pixels"));
        renderer.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("the GPU finishes");
        let file = std::fs::File::create(path).expect("a writable path");
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let pixels = buffer.slice(..).get_mapped_range().expect("mapped pixels").to_vec();
        encoder.write_header().and_then(|mut writer| writer.write_image_data(&pixels)).expect("a PNG");
    }
}
