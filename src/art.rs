use crate::layout::forward;
use crate::plan::{DEPTH, ROOMS, SITES, Wall, WallKind, furniture, site_of, solids, walls};
use crate::pose::Prop;
use crate::render::Camera;
use crate::sim::{Actor, World};
use egui::epaint::Mesh;
use egui::{Color32, Context, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use std::collections::HashMap;

include!(concat!(env!("OUT_DIR"), "/art.rs"));

const HALF: glam::Vec2 = glam::Vec2::new(32.0, 16.0);
const MARGIN: f32 = 40.0;
const BACK_HEIGHT: f32 = 84.0;
const ORIGIN: glam::Vec2 = glam::Vec2::new(MARGIN + DEPTH * HALF.x, MARGIN + BACK_HEIGHT);
pub const PERSON: f32 = 86.0;
const DESK_WIDTH: f32 = 80.0;

pub fn project(floor: glam::Vec2) -> glam::Vec2 {
    ORIGIN + glam::Vec2::new(floor.x - floor.y, floor.x + floor.y) * HALF
}

pub fn bounds(site: usize) -> (glam::Vec2, glam::Vec2) {
    let (min, max) = (SITES[site].min, SITES[site].max);
    let left = project(glam::Vec2::new(min.x, max.y)).x;
    let right = project(glam::Vec2::new(max.x, min.y)).x;
    let top = project(min).y - BACK_HEIGHT;
    let bottom = project(max).y;
    (glam::Vec2::new(left, top) - MARGIN, glam::Vec2::new(right, bottom) + MARGIN)
}

pub fn unproject(point: glam::Vec2) -> glam::Vec2 {
    let local = (point - ORIGIN) / HALF;
    glam::Vec2::new(local.x + local.y, local.y - local.x) * 0.5
}

#[derive(Default)]
pub struct Art {
    textures: HashMap<&'static str, TextureHandle>,
}

fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut data).ok()?;
    let size = [info.width as usize, info.height as usize];
    let data = &data[..info.buffer_size()];
    match info.color_type {
        png::ColorType::Rgba => Some(egui::ColorImage::from_rgba_unmultiplied(size, data)),
        png::ColorType::GrayscaleAlpha => {
            let rgba: Vec<u8> = data.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect();
            Some(egui::ColorImage::from_rgba_unmultiplied(size, &rgba))
        }
        _ => None,
    }
}

impl Art {
    pub fn portrait(&mut self, ctx: &Context, id: &str) -> Option<TextureHandle> {
        self.texture(ctx, &format!("{id}-front-left"))
    }

    fn texture(&mut self, ctx: &Context, name: &str) -> Option<TextureHandle> {
        if let Some(texture) = self.textures.get(name) {
            return Some(texture.clone());
        }
        let &(key, bytes) = FILES.iter().find(|(key, _)| *key == name)?;
        let options = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
        let texture = ctx.load_texture(key, decode(bytes)?, options);
        self.textures.insert(key, texture.clone());
        Some(texture)
    }
}

struct View<'a> {
    camera: &'a Camera,
    size: glam::Vec2,
}

impl View<'_> {
    fn point(&self, image: glam::Vec2) -> Pos2 {
        let point = self.camera.to_screen(image, self.size);
        pos2(point.x, point.y)
    }

    fn length(&self, image: f32) -> f32 {
        image * self.size.y / self.camera.span
    }
}

struct Sprite {
    texture: TextureHandle,
    foot: glam::Vec2,
    size: Vec2,
    anchor: f32,
    mirrored: bool,
    angle: f32,
    depth: f32,
}

fn sized(texture: &TextureHandle, height: f32) -> Vec2 {
    let size = texture.resolution_vec2();
    vec2(size.x * height / size.y, height)
}

fn facing(yaw: f32) -> (&'static str, bool) {
    let way = forward(yaw);
    if way.x.abs() > way.y.abs() + 0.01 {
        if way.x > 0.0 { ("front-left", false) } else { ("rear-left", true) }
    } else if way.y > 0.0 {
        ("front-right", false)
    } else {
        ("rear-left", false)
    }
}

fn desk_art(yaw: f32) -> (&'static str, bool) {
    let way = forward(yaw);
    let sideways = way.x.abs() > way.y.abs();
    let towards_viewer = way.x + way.y > 0.0;
    if towards_viewer { ("desk-right-rear", sideways) } else { ("desk-left-front", !sideways) }
}

fn person(art: &mut Art, ctx: &Context, id: &str, actor: &Actor, now: f64) -> Option<Sprite> {
    let (direction, mirrored) = facing(actor.yaw);
    let walking = actor.is_walking();
    let (name, mirrored) = if walking {
        (format!("{id}-{direction}-walk{}", (now * 7.0) as usize % 4 + 1), mirrored)
    } else if mirrored {
        (format!("{id}-rear-right"), false)
    } else {
        (format!("{id}-{direction}"), false)
    };
    let texture = art.texture(ctx, &name)?;
    let pose = &actor.pose;
    let lift = if actor.is_seated() { pose.lift + 0.16 } else { pose.lift };
    let foot = project(actor.pos);
    Some(Sprite {
        size: sized(&texture, PERSON),
        texture,
        foot: foot - glam::Vec2::Y * (lift * 90.0),
        anchor: 0.97,
        mirrored,
        angle: if walking { 0.0 } else { pose.sway * 0.35 + pose.lean * 0.08 + pose.tilt * 0.05 },
        depth: foot.y,
    })
}

fn prop_name(prop: Prop, id: &str) -> Option<&'static str> {
    match prop {
        Prop::Mug if id == "michael-scott" => Some("prop-worlds-best-boss"),
        Prop::Box => Some("prop-paper-box"),
        Prop::Dundie => Some("prop-dundie"),
        Prop::Jello => Some("prop-jello-stapler"),
        Prop::Pretzel => Some("prop-pretzel"),
        Prop::Cat => Some("prop-angela-cat"),
        Prop::Candle => Some("prop-serenity-candle"),
        _ => None,
    }
}

fn draw(painter: &egui::Painter, view: &View, sprite: &Sprite, tint: Color32) {
    let size = vec2(view.length(sprite.size.x), view.length(sprite.size.y));
    let foot = view.point(sprite.foot);
    let rect = Rect::from_min_size(foot - vec2(size.x * 0.5, size.y * sprite.anchor), size);
    let (left, right) = if sprite.mirrored { (1.0, 0.0) } else { (0.0, 1.0) };
    let mut mesh = Mesh::with_texture(sprite.texture.id());
    mesh.add_rect_with_uv(rect, Rect::from_min_max(pos2(left, 0.0), pos2(right, 1.0)), tint);
    if sprite.angle != 0.0 {
        mesh.rotate(egui::emath::Rot2::from_angle(sprite.angle), foot);
    }
    painter.add(mesh);
}

fn shade(color: u32, factor: f32, night: bool) -> Color32 {
    let tint = if night { [0.45, 0.48, 0.68] } else { [1.0, 1.0, 1.0] };
    let channel = |shift: u32, tint: f32| (((color >> shift) & 0xff) as f32 * factor * tint).min(255.0) as u8;
    Color32::from_rgb(channel(16, tint[0]), channel(8, tint[1]), channel(0, tint[2]))
}

fn quad(painter: &egui::Painter, view: &View, corners: [glam::Vec2; 4], fill: Color32) {
    let points = corners.iter().map(|&corner| view.point(corner)).collect();
    painter.add(egui::Shape::convex_polygon(points, fill, egui::Stroke::NONE));
}

fn raised(point: glam::Vec2, height: f32) -> glam::Vec2 {
    point - glam::Vec2::Y * height
}

fn floor_quad(min: glam::Vec2, max: glam::Vec2, height: f32) -> [glam::Vec2; 4] {
    [min, glam::Vec2::new(max.x, min.y), max, glam::Vec2::new(min.x, max.y)].map(|corner| raised(project(corner), height))
}

fn face(from: glam::Vec2, to: glam::Vec2, base: f32, height: f32) -> [glam::Vec2; 4] {
    let (from, to) = (project(from), project(to));
    [raised(from, base), raised(to, base), raised(to, base + height), raised(from, base + height)]
}

enum Item {
    Sprite(Sprite),
    Wall(Wall, usize),
    Solid(crate::plan::Solid),
}

impl Item {
    fn depth(&self) -> f32 {
        match self {
            Item::Sprite(sprite) => sprite.depth,
            Item::Wall(wall, _) => project((wall.from + wall.to) * 0.5).y,
            Item::Solid(solid) => project((solid.min + solid.max) * 0.5).y + solid.base * 0.01,
        }
    }
}

fn pieces(wall: Wall) -> impl Iterator<Item = Item> {
    let count = (wall.from.distance(wall.to) / 0.5).ceil().max(1.0) as usize;
    (0..count).map(move |index| {
        let at = |step: usize| wall.from.lerp(wall.to, step as f32 / count as f32);
        Item::Wall(Wall { from: at(index), to: at(index + 1), kind: wall.kind }, index)
    })
}

fn draw_wall(painter: &egui::Painter, view: &View, wall: &Wall, index: usize, night: bool) {
    let along_x = wall.from.y == wall.to.y;
    let factor = if along_x { 1.0 } else { 0.82 };
    let (height, fill, cap) = match wall.kind {
        WallKind::Back => (BACK_HEIGHT, shade(0xd8ceb8, factor, night), shade(0x8f8674, 1.0, night)),
        WallKind::Inner => (26.0, shade(0xe4dac4, factor, night).gamma_multiply(0.85), shade(0x6e6557, 1.0, night)),
        WallKind::Glass => (44.0, shade(0xbfe4f2, factor, night).gamma_multiply(0.3), shade(0x6f8c99, 1.0, night)),
    };
    quad(painter, view, face(wall.from, wall.to, 0.0, height), fill);
    if wall.kind == WallKind::Back && along_x && matches!(index % 8, 2..=4) {
        let glass = if night { Color32::from_rgb(40, 48, 92) } else { Color32::from_rgb(170, 214, 238) };
        quad(painter, view, face(wall.from, wall.to, 30.0, 38.0), glass);
    }
    let top = [wall.from, wall.to].map(|end| view.point(raised(project(end), height)));
    painter.line_segment(top, egui::Stroke::new(view.length(3.0), cap));
}

fn draw_solid(painter: &egui::Painter, view: &View, solid: &crate::plan::Solid, night: bool) {
    let (min, max) = (solid.min, solid.max);
    let south = face(glam::Vec2::new(min.x, max.y), max, solid.base, solid.height);
    let east = face(max, glam::Vec2::new(max.x, min.y), solid.base, solid.height);
    quad(painter, view, south, shade(solid.color, 0.82, night));
    quad(painter, view, east, shade(solid.color, 0.66, night));
    quad(painter, view, floor_quad(min, max, solid.base + solid.height), shade(solid.color, 1.0, night));
}

pub fn paint(art: &mut Art, ctx: &Context, world: &mut World, camera: &Camera, night: bool) {
    let screen = ctx.content_rect();
    let view = View { camera, size: glam::Vec2::new(screen.width(), screen.height()) };
    let painter = ctx.layer_painter(egui::LayerId::background());
    let tint = if night { Color32::from_rgb(150, 156, 196) } else { Color32::WHITE };

    let shown = |point: glam::Vec2| site_of(point) == Some(camera.site);
    for room in ROOMS.iter().filter(|room| shown((room.min + room.max) * 0.5)) {
        quad(&painter, &view, floor_quad(room.min, room.max, 0.0), shade(room.color, 1.0, night));
        let mut x = room.min.x + 1.0;
        while x < room.max.x {
            painter.line_segment([view.point(project(glam::Vec2::new(x, room.min.y))), view.point(project(glam::Vec2::new(x, room.max.y)))], egui::Stroke::new(1.0, Color32::from_black_alpha(18)));
            x += 1.0;
        }
    }
    let (min, size) = (SITES[camera.site].min, SITES[camera.site].max);
    quad(&painter, &view, face(glam::Vec2::new(min.x, size.y), size, -16.0, 16.0), shade(0x4a453f, 1.0, night));
    quad(&painter, &view, face(size, glam::Vec2::new(size.x, min.y), -16.0, 16.0), shade(0x3b3732, 1.0, night));

    let mut items: Vec<Item> = walls().into_iter().filter(|wall| shown((wall.from + wall.to) * 0.5)).flat_map(pieces).collect();
    items.extend(solids().into_iter().filter(|solid| shown((solid.min + solid.max) * 0.5)).map(Item::Solid));
    for piece in furniture().into_iter().filter(|piece| shown(piece.pos)) {
        if let Some(texture) = art.texture(ctx, piece.sprite) {
            let pixels = texture.resolution_vec2();
            let foot = project(piece.pos);
            let anchor = if piece.sprite.starts_with("desk-") { 0.76 } else if piece.mirrored { 0.71 } else { 0.86 };
            items.push(Item::Sprite(Sprite { size: sized(&texture, piece.width * pixels.y / pixels.x), texture, foot, anchor, mirrored: piece.mirrored, angle: 0.0, depth: foot.y }));
        }
    }
    for (index, actor) in world.actors.iter_mut().enumerate() {
        let character = &world.cast.characters[index];
        let desk = world.layout.desks[character.desk];
        if !shown(desk.seat()) {
            continue;
        }
        let (desk_name, mirrored) = desk_art(desk.yaw);
        if let Some(texture) = art.texture(ctx, desk_name) {
            let foot = project(desk.pos);
            items.push(Item::Sprite(Sprite { size: sized(&texture, DESK_WIDTH * texture.resolution_vec2().y / texture.resolution_vec2().x), texture, foot, anchor: 0.76, mirrored, angle: 0.0, depth: foot.y }));
        }
        actor.head = project(actor.pos) - glam::Vec2::Y * (PERSON + 8.0);
        let Some(sprite) = person(art, ctx, &character.id, actor, world.now) else {
            continue;
        };
        if let Some(texture) = prop_name(actor.prop, &character.id).and_then(|name| art.texture(ctx, name)) {
            let foot = sprite.foot + glam::Vec2::new(18.0, -34.0);
            items.push(Item::Sprite(Sprite { size: sized(&texture, 30.0), texture, foot, anchor: 1.0, mirrored: false, angle: 0.0, depth: sprite.depth + 0.1 }));
        }
        items.push(Item::Sprite(sprite));
    }
    items.sort_by(|a, b| a.depth().total_cmp(&b.depth()));
    for item in &items {
        match item {
            Item::Sprite(sprite) => draw(&painter, &view, sprite, tint),
            Item::Wall(wall, index) => draw_wall(&painter, &view, wall, *index, night),
            Item::Solid(solid) => draw_solid(&painter, &view, solid, night),
        }
    }
    for room in ROOMS.iter().filter(|room| !room.label.is_empty() && shown((room.min + room.max) * 0.5)) {
        let spot = project(glam::Vec2::new((room.min.x + room.max.x) * 0.5, room.max.y - 0.7));
        let text = painter.layout_no_wrap(room.label.to_owned(), egui::FontId::proportional(view.length(12.0)), Color32::WHITE);
        let rect = egui::Align2::CENTER_CENTER.anchor_size(view.point(spot), text.size());
        painter.rect_filled(rect.expand(view.length(4.0)), view.length(5.0), Color32::from_black_alpha(130));
        painter.galley(rect.min, text, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::Cast;

    #[test]
    fn every_sprite_the_office_needs_is_embedded_and_decodes() {
        for character in Cast::built_in().characters {
            for direction in ["front-left", "front-right", "rear-left", "rear-right"] {
                let still = format!("{}-{direction}", character.id);
                assert!(FILES.iter().any(|(name, _)| *name == still), "{still}");
                for frame in 1..=4 {
                    let step = format!("{still}-walk{frame}");
                    assert!(direction == "rear-right" || FILES.iter().any(|(name, _)| *name == step), "{step}");
                }
            }
        }
        assert!(FILES.iter().all(|(_, bytes)| decode(bytes).is_some()));
    }

    #[test]
    fn sideways_desks_are_mirrored() {
        use std::f32::consts::{FRAC_PI_2, PI};
        assert_eq!(desk_art(0.0), ("desk-right-rear", false));
        assert_eq!(desk_art(FRAC_PI_2), ("desk-right-rear", true));
        assert_eq!(desk_art(PI), ("desk-left-front", true));
        assert_eq!(desk_art(-FRAC_PI_2), ("desk-left-front", false));
    }

    #[test]
    fn floor_projection_round_trip() {
        let floor = glam::Vec2::new(7.0, 11.0);
        assert!(unproject(project(floor)).distance(floor) < 0.001);
    }
}
