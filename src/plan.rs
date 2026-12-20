use glam::Vec2;

const SCALE: f32 = 15.0;
const CORNER: Vec2 = Vec2::new(16.0, 4.0);
pub const WIDTH: f32 = 46.0;
pub const DEPTH: f32 = 43.0;
pub const MAIN: usize = 0;

pub struct Site {
    pub label: &'static str,
    pub min: Vec2,
    pub max: Vec2,
}

const fn site(label: &'static str, x: f32, z: f32, width: f32, depth: f32) -> Site {
    Site { label, min: Vec2::new(x, z), max: Vec2::new(x + width, z + depth) }
}

pub const SITES: &[Site] = &[
    site("Scranton Office", 0.0, 0.0, 620.0 / SCALE, 294.0 / SCALE),
    site("Scranton Warehouse", 0.0, 22.0, 16.0, 11.0),
    site("Corporate HQ, New York", 19.0, 22.0, 16.0, 11.0),
    site("Nashua Branch", 0.0, 35.0, 10.0, 8.0),
    site("Utica Branch", 12.0, 35.0, 10.0, 8.0),
    site("Vance Refrigeration", 24.0, 35.0, 10.0, 8.0),
    site("Carol's Realty", 36.0, 35.0, 10.0, 8.0),
];

pub fn site_of(point: Vec2) -> Option<usize> {
    SITES.iter().position(|site| point.cmpge(site.min).all() && point.cmple(site.max).all())
}

const fn floor(site: usize, color: u32) -> Room {
    Room { label: "", min: SITES[site].min, max: SITES[site].max, color }
}

pub const fn at(x: f32, y: f32) -> Vec2 {
    Vec2::new((x - CORNER.x) / SCALE, (y - CORNER.y) / SCALE)
}

pub struct Room {
    pub label: &'static str,
    pub min: Vec2,
    pub max: Vec2,
    pub color: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WallKind {
    Back,
    Inner,
    Glass,
}

#[derive(Clone, Copy)]
pub struct Wall {
    pub from: Vec2,
    pub to: Vec2,
    pub kind: WallKind,
}

pub struct Furniture {
    pub sprite: &'static str,
    pub pos: Vec2,
    pub width: f32,
    pub footprint: Vec2,
    pub mirrored: bool,
}

pub struct Solid {
    pub min: Vec2,
    pub max: Vec2,
    pub base: f32,
    pub height: f32,
    pub color: u32,
    pub blocks: bool,
}

const fn room(label: &'static str, x: f32, y: f32, to_x: f32, to_y: f32, color: u32) -> Room {
    Room { label, min: at(x, y), max: at(to_x, to_y), color }
}

pub const ROOMS: &[Room] = &[
    floor(1, 0x7b7a74),
    floor(2, 0x5f6b86),
    floor(3, 0x6d8078),
    floor(4, 0x7f7466),
    floor(5, 0x6b8795),
    floor(6, 0x8f7b86),
    room("", 16.0, 4.0, 636.0, 298.0, 0x64788a),
    room("", 16.0, 4.0, 55.0, 55.0, 0x84807a),
    room("MICHAEL", 55.0, 4.0, 150.0, 95.0, 0x8a7a66),
    room("CONFERENCE ROOM", 150.0, 4.0, 305.0, 95.0, 0x6f7f8c),
    room("???", 305.0, 4.0, 335.0, 130.0, 0x77726c),
    room("", 335.0, 4.0, 487.0, 130.0, 0x746c84),
    room("KITCHEN", 305.0, 130.0, 487.0, 195.0, 0xa39a86),
    room("", 305.0, 195.0, 487.0, 225.0, 0x84807a),
    room("MEN'S ROOM", 305.0, 225.0, 397.0, 298.0, 0x8ea2ad),
    room("WOMEN'S ROOM", 397.0, 225.0, 487.0, 298.0, 0xb09aa2),
    room("THE ANNEX", 487.0, 4.0, 636.0, 298.0, 0x6d7a80),
    room("BREAK ROOM", 540.0, 4.0, 636.0, 105.0, 0x7d8a78),
    room("KELLY", 575.0, 258.0, 636.0, 298.0, 0xa6808c),
];

fn run(walls: &mut Vec<Wall>, kind: WallKind, from: Vec2, to: Vec2, doors: &[(f32, f32)]) {
    let along_x = from.y == to.y;
    let (start, end) = if along_x { (from.x, to.x) } else { (from.y, to.y) };
    let point = |value: f32| if along_x { Vec2::new(value, from.y) } else { Vec2::new(from.x, value) };
    let mut cursor = start;
    for &(open, close) in doors.iter().chain(&[(end, end)]) {
        if open > cursor {
            walls.push(Wall { from: point(cursor), to: point(open), kind });
        }
        cursor = close;
    }
}

pub fn walls() -> Vec<Wall> {
    use WallKind::{Back, Inner};
    let mut walls = Vec::new();
    let w = &mut walls;
    run(w, Back, at(16.0, 4.0), at(636.0, 4.0), &[]);
    run(w, Back, at(16.0, 4.0), at(16.0, 298.0), &[]);
    run(w, Inner, at(16.0, 55.0), at(55.0, 55.0), &[(at(24.0, 0.0).x, at(48.0, 0.0).x)]);
    run(w, Inner, at(55.0, 4.0), at(55.0, 95.0), &[]);
    run(w, Inner, at(150.0, 4.0), at(150.0, 95.0), &[]);
    run(w, Inner, at(55.0, 95.0), at(305.0, 95.0), &[(at(118.0, 0.0).x, at(144.0, 0.0).x), (at(155.0, 0.0).x, at(181.0, 0.0).x)]);
    run(w, Inner, at(305.0, 4.0), at(305.0, 298.0), &[(at(0.0, 102.0).y, at(0.0, 126.0).y), (at(0.0, 160.0).y, at(0.0, 188.0).y)]);
    run(w, Inner, at(335.0, 4.0), at(335.0, 130.0), &[]);
    run(w, Inner, at(305.0, 130.0), at(487.0, 130.0), &[(at(440.0, 0.0).x, at(466.0, 0.0).x)]);
    run(w, Inner, at(305.0, 195.0), at(487.0, 195.0), &[(at(318.0, 0.0).x, at(344.0, 0.0).x), (at(452.0, 0.0).x, at(478.0, 0.0).x)]);
    run(w, Inner, at(305.0, 225.0), at(487.0, 225.0), &[(at(350.0, 0.0).x, at(376.0, 0.0).x), (at(440.0, 0.0).x, at(466.0, 0.0).x)]);
    run(w, Inner, at(397.0, 225.0), at(397.0, 298.0), &[]);
    run(w, Inner, at(487.0, 4.0), at(487.0, 298.0), &[(at(0.0, 150.0).y, at(0.0, 176.0).y)]);
    run(w, Inner, at(540.0, 4.0), at(540.0, 105.0), &[]);
    run(w, Inner, at(540.0, 105.0), at(636.0, 105.0), &[(at(558.0, 0.0).x, at(586.0, 0.0).x)]);
    run(w, Inner, at(575.0, 258.0), at(636.0, 258.0), &[(at(580.0, 0.0).x, at(606.0, 0.0).x)]);
    run(w, Inner, at(575.0, 258.0), at(575.0, 298.0), &[]);
    for site in &SITES[1..] {
        run(w, Back, site.min, at_corner(site.max.x, site.min.y), &[]);
        run(w, Back, site.min, at_corner(site.min.x, site.max.y), &[]);
    }
    walls
}

const fn at_corner(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

fn item(sprite: &'static str, x: f32, y: f32, width: f32, footprint_x: f32, footprint_z: f32) -> Furniture {
    Furniture { sprite, pos: at(x, y), width, footprint: Vec2::new(footprint_x, footprint_z), mirrored: false }
}

pub fn furniture() -> Vec<Furniture> {
    vec![
        Furniture { mirrored: true, ..item("room-meeting-table", 227.5, 49.5, 180.0, 5.0, 1.8) },
        item("room-meeting-chair-front-right", 196.0, 26.0, 28.0, 0.0, 0.0),
        item("room-meeting-chair-front-right", 218.0, 26.0, 28.0, 0.0, 0.0),
        item("room-meeting-chair-front-right", 240.0, 26.0, 28.0, 0.0, 0.0),
        item("room-meeting-chair-front-right", 262.0, 26.0, 28.0, 0.0, 0.0),
        item("room-meeting-chair-rear-left", 196.0, 72.0, 28.0, 0.0, 0.0),
        item("room-meeting-chair-rear-left", 218.0, 72.0, 28.0, 0.0, 0.0),
        item("room-meeting-chair-rear-left", 240.0, 72.0, 28.0, 0.0, 0.0),
        item("room-meeting-chair-rear-left", 262.0, 72.0, 28.0, 0.0, 0.0),
        item("room-whiteboard-mobile", 228.0, 14.0, 60.0, 1.2, 0.6),
        item("room-vending-machine", 556.0, 16.0, 52.0, 1.0, 0.9),
        item("room-vending-machine", 574.0, 16.0, 52.0, 1.0, 0.9),
        item("room-cafe-table", 592.0, 56.0, 52.0, 1.0, 1.0),
        item("room-cafe-chair-front-left", 572.0, 56.0, 26.0, 0.0, 0.0),
        item("room-cafe-chair-rear-right", 614.0, 56.0, 26.0, 0.0, 0.0),
        item("room-cafe-chair-front-left", 592.0, 34.0, 26.0, 0.0, 0.0),
        item("room-cafe-chair-rear-right", 592.0, 80.0, 26.0, 0.0, 0.0),
        item("room-water-cooler", 296.0, 110.0, 28.0, 0.6, 0.6),
        item("room-printer", 92.0, 190.0, 46.0, 1.0, 1.0),
        item("room-fridge", 318.0, 142.0, 42.0, 0.9, 0.9),
        item("room-kitchen-counter", 364.0, 139.0, 84.0, 2.4, 0.8),
        item("room-cafe-table", 436.0, 158.0, 56.0, 1.4, 1.4),
        item("room-snake-plant", 64.0, 16.0, 28.0, 0.6, 0.6),
        item("room-monstera-plant", 118.0, 212.0, 34.0, 0.7, 0.7),
        item("room-money-tree", 622.0, 120.0, 34.0, 0.7, 0.7),
        item("prop-paper-box", 320.0, 20.0, 34.0, 0.9, 0.9),
        item("prop-dundie", 140.0, 14.0, 18.0, 0.4, 0.4),
        Furniture { sprite: "prop-paper-box", pos: Vec2::new(1.2, 24.0), width: 34.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "prop-paper-box", pos: Vec2::new(2.3, 24.0), width: 34.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "prop-paper-box", pos: Vec2::new(3.4, 24.0), width: 34.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "prop-paper-box", pos: Vec2::new(1.2, 31.5), width: 34.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "prop-paper-box", pos: Vec2::new(2.3, 31.5), width: 34.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "prop-paper-box", pos: Vec2::new(13.0, 31.5), width: 34.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "prop-paper-box", pos: Vec2::new(14.2, 31.5), width: 34.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "room-water-cooler", pos: Vec2::new(15.0, 23.0), width: 28.0, footprint: Vec2::splat(0.6), mirrored: false },
        Furniture { sprite: "room-snake-plant", pos: Vec2::new(19.8, 22.8), width: 30.0, footprint: Vec2::splat(0.6), mirrored: false },
        Furniture { sprite: "room-money-tree", pos: Vec2::new(34.2, 32.2), width: 36.0, footprint: Vec2::splat(0.7), mirrored: false },
        Furniture { sprite: "room-vending-machine", pos: Vec2::new(34.0, 23.0), width: 52.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "room-whiteboard-mobile", pos: Vec2::new(24.0, 22.8), width: 60.0, footprint: Vec2::splat(0.6), mirrored: false },
        Furniture { sprite: "room-monstera-plant", pos: Vec2::new(0.8, 35.8), width: 34.0, footprint: Vec2::splat(0.7), mirrored: false },
        Furniture { sprite: "room-water-cooler", pos: Vec2::new(9.2, 35.8), width: 28.0, footprint: Vec2::splat(0.6), mirrored: false },
        Furniture { sprite: "room-snake-plant", pos: Vec2::new(12.8, 35.8), width: 30.0, footprint: Vec2::splat(0.6), mirrored: false },
        Furniture { sprite: "room-printer", pos: Vec2::new(21.0, 36.0), width: 46.0, footprint: Vec2::splat(1.0), mirrored: false },
        Furniture { sprite: "room-fridge", pos: Vec2::new(24.8, 35.8), width: 42.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "room-fridge", pos: Vec2::new(26.0, 35.8), width: 42.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "prop-paper-box", pos: Vec2::new(33.0, 42.0), width: 34.0, footprint: Vec2::splat(0.9), mirrored: false },
        Furniture { sprite: "room-money-tree", pos: Vec2::new(36.8, 35.8), width: 36.0, footprint: Vec2::splat(0.7), mirrored: false },
        Furniture { sprite: "room-cafe-table", pos: Vec2::new(43.5, 40.5), width: 52.0, footprint: Vec2::splat(1.0), mirrored: false },
        Furniture { sprite: "room-cafe-chair-front-left", pos: Vec2::new(42.3, 40.5), width: 26.0, footprint: Vec2::splat(0.0), mirrored: false },
        Furniture { sprite: "room-meeting-table", pos: Vec2::new(30.5, 29.5), width: 150.0, footprint: Vec2::new(3.6, 1.6), mirrored: false },
    ]
}

fn solid(x: f32, y: f32, to_x: f32, to_y: f32, base: f32, height: f32, color: u32) -> Solid {
    Solid { min: at(x, y), max: at(to_x, to_y), base, height, color, blocks: base == 0.0 }
}

pub fn solids() -> Vec<Solid> {
    let mut solids = vec![
        solid(182.0, 98.0, 268.0, 105.0, 0.0, 16.0, 0x8a6248),
        solid(18.0, 70.0, 27.0, 98.0, 0.0, 14.0, 0x8c4f45),
        solid(628.0, 30.0, 634.0, 88.0, 0.0, 14.0, 0x8c4f45),
    ];
    for x in [378.0, 468.0] {
        for y in [240.0, 264.0] {
            solids.push(solid(x, y, x + 12.0, y + 12.0, 0.0, 14.0, 0xeef2f4));
            solids.push(solid(x + 9.0, y, x + 12.0, y + 12.0, 14.0, 14.0, 0xdde3e8));
        }
    }
    for (x, z) in [(5.5, 23.0), (9.5, 23.0), (5.5, 30.5), (9.5, 30.5)] {
        for base in [0.0, 18.0, 36.0] {
            solids.push(Solid { min: Vec2::new(x, z), max: Vec2::new(x + 3.0, z + 0.9), base, height: 4.0, color: 0xb5762f, blocks: base == 0.0 });
        }
    }
    for (x, z) in [(20.0, 31.4), (1.0, 41.6), (13.0, 41.6), (25.0, 41.6), (37.0, 41.6)] {
        solids.push(Solid { min: Vec2::new(x, z), max: Vec2::new(x + 2.4, z + 0.8), base: 0.0, height: 14.0, color: 0x8c4f45, blocks: true });
    }
    for x in [316.0, 334.0, 352.0] {
        solids.push(solid(x, 286.0, x + 13.0, 296.0, 0.0, 18.0, 0xdde3e8));
    }
    solids
}
