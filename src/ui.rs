use crate::config::Settings;
use crate::layout::{SITES, site_of};
use crate::render::Camera;
use crate::server::Decision;
use crate::sim::{Status, World};
use crate::toast::{self, Toast};
use egui::{Align2, Color32, CornerRadius, FontId, Frame, Id, Margin, Pos2, Rect, RichText, Stroke, Vec2, pos2, vec2};
use std::sync::mpsc::Sender;

pub(crate) const INK: Color32 = Color32::from_rgb(58, 46, 44);
pub(crate) const SOFT: Color32 = Color32::from_rgb(128, 112, 104);
const PAPER: Color32 = Color32::from_rgb(255, 252, 244);
const ACCENT: Color32 = Color32::from_rgb(198, 95, 70);
pub(crate) const GREEN: Color32 = Color32::from_rgb(76, 175, 98);
pub(crate) const YELLOW: Color32 = Color32::from_rgb(244, 188, 48);
pub(crate) const RED: Color32 = Color32::from_rgb(224, 72, 62);

pub struct Approval {
    pub id: u64,
    pub key: String,
    pub source: String,
    pub project: String,
    pub tool: String,
    pub detail: String,
    pub shown_at: f64,
    pub reply: Sender<Decision>,
}

#[derive(Default)]
pub struct UiState {
    pub selected: Option<usize>,
    pub picking_floor: bool,
    pub places_open: bool,
    pub settings_open: bool,
    pub hovered: Option<usize>,
    pub notice: Option<(String, f64)>,
    pub toasts: Vec<Toast>,
}

pub enum Command {
    Act(usize, usize),
    Say(usize),
    Walk(usize, &'static str),
    Home(usize),
    Pin(String, usize),
    Unpin(usize),
    Decide(u64, Decision),
    ToggleNight,
    Site(usize),
    SettingsChanged,
}

pub struct Connections {
    pub port: Option<u16>,
    pub claude: bool,
    pub codex: bool,
    pub hook_path: String,
}

pub fn status_color(status: Status) -> Color32 {
    match status {
        Status::Available => GREEN,
        Status::Playing => YELLOW,
        Status::Busy => RED,
    }
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        "/System/Library/Fonts/Supplemental/Ayuthaya.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "C:/Windows/Fonts/LeelawUI.ttf",
    ];
    if let Some(bytes) = candidates.iter().find_map(|path| std::fs::read(path).ok()) {
        fonts.font_data.insert("system".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        for family in fonts.families.values_mut() {
            family.push("system".into());
        }
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| {
        let visuals = &mut style.visuals;
        visuals.override_text_color = Some(INK);
        visuals.window_fill = PAPER;
        visuals.panel_fill = PAPER;
        visuals.extreme_bg_color = Color32::from_rgb(245, 237, 222);
        for widget in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.active, &mut visuals.widgets.open] {
            widget.corner_radius = CornerRadius::same(8);
            widget.bg_stroke = Stroke::NONE;
            widget.expansion = 0.0;
        }
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(244, 234, 216);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(250, 218, 184);
        visuals.widgets.active.weak_bg_fill = Color32::from_rgb(242, 196, 156);
        style.spacing.button_padding = vec2(10.0, 6.0);
        style.spacing.item_spacing = vec2(6.0, 5.0);
        style.interaction.selectable_labels = false;
        style.animation_time = 0.0;
    });
}

fn card() -> Frame {
    Frame::new()
        .fill(PAPER)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(12))
        .stroke(Stroke::new(1.0, Color32::from_rgb(228, 214, 192)))
        .shadow(egui::Shadow { offset: [0, 5], blur: 16, spread: 0, color: Color32::from_black_alpha(48) })
}

fn title(text: &str) -> RichText {
    RichText::new(text).size(16.0).strong()
}

fn small(text: impl Into<String>) -> RichText {
    RichText::new(text).size(11.5).color(SOFT)
}

pub fn show(ctx: &egui::Context, world: &World, camera: &Camera, state: &mut UiState, approvals: &[Approval], settings: &mut Settings, links: &Connections) -> Vec<Command> {
    let mut commands = Vec::new();
    let screen = ctx.content_rect();
    let heads: Vec<Pos2> = world
        .actors
        .iter()
        .map(|actor| {
            let point = camera.to_screen(actor.head, glam::Vec2::new(screen.width(), screen.height()));
            pos2(point.x, point.y)
        })
        .collect();
    let zoom = (900.0 / camera.span).clamp(0.75, 1.7);
    tags(ctx, world, camera.site, state, settings, &heads, zoom);
    bubbles(ctx, world, camera.site, &heads, zoom, screen);
    header(ctx, world, camera.site, state, settings, &mut commands);
    if state.settings_open {
        settings_panel(ctx, settings, links, &mut commands);
    }
    approval_cards(ctx, world, approvals, &mut commands);
    if let Some(actor) = state.selected {
        character_menu(ctx, world, state, settings, actor, heads[actor], screen, &mut commands);
    }
    toast::show(ctx, &mut state.toasts, world.now);
    footer(ctx, world, state);
    commands
}

fn tags(ctx: &egui::Context, world: &World, site: usize, state: &UiState, settings: &Settings, heads: &[Pos2], zoom: f32) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    for (index, head) in heads.iter().enumerate().filter(|(index, _)| world.site(*index) == site) {
        let status = world.status(index);
        let picked = state.selected == Some(index) || state.hovered == Some(index);
        let radius = if picked { 6.5 } else { 5.0 } * zoom;
        let name = (settings.show_names || picked).then(|| {
            let font = FontId::proportional(11.5 * zoom.min(1.25));
            painter.layout_no_wrap(world.cast.characters[index].first_name().to_owned(), font, INK)
        });
        match name {
            Some(galley) => {
                let size = vec2(galley.size().x + radius * 2.0 + 17.0, galley.size().y + 5.0);
                let rect = Rect::from_center_size(*head, size);
                let fill = if picked { PAPER } else { Color32::from_rgba_unmultiplied(255, 252, 244, 215) };
                painter.rect_filled(rect, size.y * 0.5, fill);
                painter.circle_filled(pos2(rect.left() + 6.0 + radius, head.y), radius, status_color(status));
                painter.galley(pos2(rect.left() + radius * 2.0 + 10.0, head.y - galley.size().y * 0.5), galley, INK);
            }
            None => {
                painter.circle_filled(*head, radius + 2.0, PAPER);
                painter.circle_filled(*head, radius, status_color(status));
            }
        }
    }
}

fn bubbles(ctx: &egui::Context, world: &World, site: usize, heads: &[Pos2], zoom: f32, screen: Rect) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let mut order: Vec<usize> = (0..heads.len()).filter(|&index| world.site(index) == site && world.actors[index].bubble.is_some()).collect();
    order.sort_by(|a, b| heads[*b].y.total_cmp(&heads[*a].y));
    let mut placed: Vec<Rect> = Vec::new();
    for index in order {
        let Some(bubble) = &world.actors[index].bubble else {
            continue;
        };
        let galley = painter.layout(bubble.text.clone(), FontId::proportional(13.0 * zoom.clamp(0.95, 1.2)), INK, 210.0);
        let size = galley.size() + vec2(20.0, 14.0);
        let anchor = heads[index] - vec2(0.0, 14.0 * zoom);
        let mut rect = Rect::from_min_size(anchor - vec2(size.x * 0.5, size.y + 9.0), size);
        while let Some(other) = placed.iter().find(|other| other.expand(3.0).intersects(rect)) {
            rect = rect.translate(vec2(0.0, other.top() - rect.bottom() - 5.0));
        }
        let left = rect.left().clamp(screen.left() + 8.0, (screen.right() - size.x - 8.0).max(screen.left() + 8.0));
        rect = Rect::from_min_size(pos2(left, rect.top().max(screen.top() + 8.0)), size);
        placed.push(rect);
        let tail_x = anchor.x.clamp(rect.left() + 16.0, rect.right() - 16.0);
        painter.rect_filled(rect.translate(vec2(0.0, 3.0)), 12.0, Color32::from_black_alpha(34));
        painter.add(egui::Shape::convex_polygon(
            vec![pos2(tail_x - 7.0, rect.bottom() - 1.0), pos2(tail_x + 7.0, rect.bottom() - 1.0), pos2(tail_x, rect.bottom() + 8.0)],
            PAPER,
            Stroke::NONE,
        ));
        painter.rect_filled(rect, 12.0, PAPER);
        painter.galley(rect.min + vec2(10.0, 7.0), galley, INK);
    }
}

fn dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(11.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 5.0, color);
}

fn arrow_button(ui: &mut egui::Ui, direction: f32) -> egui::Response {
    let response = ui.add(egui::Button::new("").min_size(vec2(30.0, 26.0)));
    let center = response.rect.center();
    let tip = center + vec2(0.0, 5.0 * direction);
    let base = center.y - 4.0 * direction;
    ui.painter().add(egui::Shape::convex_polygon(vec![pos2(center.x - 6.0, base), pos2(center.x + 6.0, base), tip], INK, Stroke::NONE));
    response
}

fn header(ctx: &egui::Context, world: &World, site: usize, state: &mut UiState, settings: &Settings, commands: &mut Vec<Command>) {
    let logo_id = Id::unique("app_logo");
    let logo = match ctx.data(|data| data.get_temp::<egui::TextureHandle>(logo_id)) {
        Some(handle) => handle,
        None => {
            let image = egui::ColorImage::from_rgba_unmultiplied([64, 64], include_bytes!("../assets/icon-64.rgba"));
            let handle = ctx.load_texture("app_logo", image, egui::TextureOptions::LINEAR);
            ctx.data_mut(|data| data.insert_temp(logo_id, handle.clone()));
            handle
        }
    };
    egui::Area::new(Id::unique("header")).anchor(Align2::LEFT_TOP, vec2(16.0, 16.0)).show(ctx, |ui| {
        card().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Image::new((logo.id(), vec2(22.0, 22.0))).corner_radius(CornerRadius::same(4)));
                ui.label(title(&world.cast.company));
                ui.add_space(6.0);
                for status in [Status::Busy, Status::Available, Status::Playing] {
                    let count = (0..world.actors.len()).filter(|&actor| world.status(actor) == status).count();
                    dot(ui, status_color(status));
                    ui.label(format!("{count}"));
                }
                if world.agents.waiting() > 0 {
                    ui.label(small(format!("{} waiting for a desk", world.agents.waiting())));
                }
                if ui.button(if settings.night { "Day" } else { "Night" }).clicked() {
                    commands.push(Command::ToggleNight);
                }
                if ui.button("Settings").clicked() {
                    state.settings_open = !state.settings_open;
                }
            });
            ui.horizontal(|ui| {
                let busy: Vec<usize> = (0..world.actors.len()).filter(|&actor| world.status(actor) == Status::Busy).map(|actor| world.site(actor)).collect();
                let arrows = [(-1.0, (site + SITES.len() - 1) % SITES.len(), busy.iter().any(|&other| other < site)), (1.0, (site + 1) % SITES.len(), busy.iter().any(|&other| other > site))];
                for (arrow, target, alert) in arrows {
                    if arrow_button(ui, arrow).on_hover_text(SITES[target].label).clicked() {
                        commands.push(Command::Site(target));
                    }
                    if alert {
                        dot(ui, RED);
                    }
                }
                ui.label(title(SITES[site].label));
                ui.label(small(format!("{}/{}", site + 1, SITES.len())));
            });
        });
    });
}

fn settings_panel(ctx: &egui::Context, settings: &mut Settings, links: &Connections, commands: &mut Vec<Command>) {
    egui::Area::new(Id::unique("settings")).anchor(Align2::LEFT_TOP, vec2(16.0, 116.0)).show(ctx, |ui| {
        card().show(ui, |ui| {
            ui.set_width(320.0);
            let mut changed = ui.checkbox(&mut settings.approvals, "Answer permission requests here").changed();
            changed |= ui.checkbox(&mut settings.show_names, "Show names").changed();
            changed |= ui.checkbox(&mut settings.lively, "Lively office (off saves battery)").changed();
            if changed {
                commands.push(Command::SettingsChanged);
            }
            ui.separator();
            match links.port {
                Some(port) => ui.label(small(format!("Webhook: 127.0.0.1:{port}"))),
                None => ui.label(RichText::new("The webhook could not start.").color(RED)),
            };
            for (name, id, connected) in [("Claude Code", "claude", links.claude), ("Codex", "codex", links.codex)] {
                ui.horizontal(|ui| {
                    dot(ui, if connected { GREEN } else { Color32::from_rgb(200, 190, 178) });
                    ui.label(format!("{name}: {}", if connected { "connected" } else { "not connected" }));
                });
                if !connected {
                    let command = format!("\"{}\" install {id}", links.hook_path);
                    ui.add(egui::Label::new(RichText::new(command).monospace().size(10.5)).selectable(true).wrap());
                }
            }
        });
    });
}

fn approval_cards(ctx: &egui::Context, world: &World, approvals: &[Approval], commands: &mut Vec<Command>) {
    let Some(approval) = approvals.first() else {
        return;
    };
    let who = world.agents.jobs.iter().find(|job| job.key == approval.key).and_then(|job| job.actor);
    egui::Area::new(Id::unique("approval")).anchor(Align2::RIGHT_TOP, vec2(-16.0, 16.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        card().show(ui, |ui| {
            ui.set_width(370.0);
            let name = who.map_or("Someone", |actor| world.cast.characters[actor].first_name());
            ui.horizontal(|ui| {
                dot(ui, RED);
                ui.label(title(&format!("{name} needs your permission")));
            });
            ui.label(small(format!("{} in {}", approval.source, approval.project)));
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Tool: {}", approval.tool)).strong());
            Frame::new().fill(Color32::from_rgb(245, 237, 222)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(8)).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt(approval.id).max_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(&approval.detail).monospace().size(12.0)).selectable(true).wrap());
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let ready = world.now - approval.shown_at > 0.7;
                let button = |label: &str, fill: Color32| {
                    egui::Button::new(RichText::new(label).color(Color32::WHITE).strong()).fill(fill).min_size(vec2(96.0, 30.0))
                };
                if ui.add_enabled(ready, button("Allow once", GREEN.gamma_multiply(0.9))).clicked() {
                    commands.push(Command::Decide(approval.id, Decision::Allow));
                }
                if ui.add_enabled(ready, button("Deny", RED)).clicked() {
                    commands.push(Command::Decide(approval.id, Decision::Deny));
                }
                if approvals.len() > 1 {
                    ui.label(small(format!("{} more waiting", approvals.len() - 1)));
                }
            });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn character_menu(ctx: &egui::Context, world: &World, state: &mut UiState, settings: &Settings, actor: usize, head: Pos2, screen: Rect, commands: &mut Vec<Command>) {
    let character = &world.cast.characters[actor];
    let status = world.status(actor);
    let width = 236.0;
    let x = if head.x + width + 70.0 < screen.right() { head.x + 44.0 } else { head.x - width - 68.0 };
    let place = pos2(x.max(8.0), (head.y - 40.0).max(80.0));
    egui::Area::new(Id::unique("menu")).fixed_pos(place).constrain_to(screen.shrink(8.0)).order(egui::Order::Middle).show(ctx, |ui| {
        card().show(ui, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                dot(ui, status_color(status));
                ui.label(title(&character.name));
            });
            ui.label(small(&character.role));
            let job = world.agents.job_of(actor);
            if let Some(job) = job {
                let kind = if job.is_helper() { format!("{} helper", job.helper_type) } else { "session".into() };
                ui.label(small(format!("{} {kind} in {}", job.source, job.project())));
                if job.working && !job.detail.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&job.detail).monospace().size(11.0)).truncate());
                }
            }
            ui.separator();
            let wide = |ui: &mut egui::Ui, label: &str| {
                let button = egui::Button::new(label).min_size(vec2(ui.available_width(), 28.0));
                ui.add(button).clicked()
            };
            if state.places_open {
                if wide(ui, "Back") {
                    state.places_open = false;
                }
                if wide(ui, "Click a spot on the floor") {
                    state.picking_floor = true;
                    state.places_open = false;
                }
                egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                    if wide(ui, "Own desk") {
                        commands.push(Command::Home(actor));
                    }
                    for place in world.layout.places.iter().filter(|place| site_of(place.pos) == Some(world.site(actor))) {
                        if wide(ui, place.label) {
                            commands.push(Command::Walk(actor, place.id));
                        }
                    }
                });
                return;
            }
            egui::ScrollArea::vertical().id_salt("actions").max_height(230.0).show(ui, |ui| {
                for (index, action) in character.actions.iter().enumerate() {
                    if wide(ui, &action.label) {
                        commands.push(Command::Act(actor, index));
                    }
                }
            });
            ui.separator();
            if wide(ui, "Say something") {
                commands.push(Command::Say(actor));
            }
            if wide(ui, "Walk to...") {
                state.places_open = true;
            }
            let pinned = settings.pins.iter().find(|(_, id)| **id == character.id);
            if let Some((cwd, _)) = pinned {
                if wide(ui, &format!("Unpin from {}", crate::payload::project_name(cwd))) {
                    commands.push(Command::Unpin(actor));
                }
            } else if let Some(job) = job.filter(|job| !job.is_helper() && !job.cwd.is_empty())
                && wide(ui, &format!("Pin to {}", job.project()))
            {
                commands.push(Command::Pin(job.cwd.clone(), actor));
            }
        });
    });
}

fn footer(ctx: &egui::Context, world: &World, state: &UiState) {
    let text = match (&state.notice, state.selected) {
        (_, Some(actor)) if state.picking_floor => {
            format!("Click the floor to send {} there. Esc to cancel.", world.cast.characters[actor].first_name())
        }
        (Some((text, _)), _) => text.clone(),
        _ => return,
    };
    let lift = toast::reserved_height(ctx.content_rect(), state.toasts.len());
    egui::Area::new(Id::unique("footer")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -18.0 - lift)).interactable(false).show(ctx, |ui| {
        card().fill(ACCENT).show(ui, |ui| ui.label(RichText::new(text).color(Color32::WHITE).size(14.0)));
    });
}
