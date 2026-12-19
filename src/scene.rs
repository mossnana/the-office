use crate::layout::{DEPTH, Layout, WIDTH};
use crate::mesh::{Mesh, Paint, hex};
use crate::rng::Rng;
use glam::{Mat4, Vec2, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI};
use std::ops::Range;

const WALL: f32 = 2.85;

pub struct Scene {
    pub solid: Range<u32>,
    pub glass: Range<u32>,
    pub screens: [Range<u32>; 2],
}

pub fn build(mesh: &mut Mesh, layout: &Layout) -> Scene {
    let start = mesh.mark();
    floor(mesh);
    walls(mesh);
    for (index, desk) in layout.desks.iter().enumerate() {
        mesh.at(vec3(desk.pos.x, 0.0, desk.pos.y), desk.yaw, |m| match index {
            0 => michael_desk(m),
            1 => reception_desk(m),
            25 | 26 => packing_bench(m),
            _ => office_desk(m, index),
        });
    }
    pod_screens(mesh);
    michael_office(mesh);
    conference_room(mesh);
    kitchen(mesh);
    annex(mesh);
    warehouse_bay(mesh);
    open_floor(mesh);
    reception(mesh);
    let solid = mesh.since(start);
    let start = mesh.mark();
    glass(mesh);
    let glass = mesh.since(start);
    let screens = [screen(mesh, 0), screen(mesh, 1)];
    Scene { solid, glass, screens }
}

pub fn screen_matrix(pos: Vec2, yaw: f32) -> Mat4 {
    Mat4::from_translation(vec3(pos.x, 0.0, pos.y)) * Mat4::from_rotation_y(yaw)
}

fn screen(m: &mut Mesh, variant: usize) -> Range<u32> {
    let start = m.mark();
    m.block(vec3(0.0, 1.03, 0.094), vec3(0.58, 0.34, 0.006), hex(0x8ee2f2).glow(0.9));
    for line in 0..5 {
        let width = [[0.4, 0.28, 0.46, 0.2, 0.34], [0.3, 0.44, 0.22, 0.4, 0.26]][variant][line];
        let indent = [0.0, 0.05, 0.05, 0.1, 0.0][line];
        m.block(vec3(0.24 - width * 0.5 - indent, 1.14 - line as f32 * 0.055, 0.088), vec3(width, 0.022, 0.006), hex(0x284b8c).glow(0.55));
    }
    m.since(start)
}

fn floor(m: &mut Mesh) {
    // Structural diorama slab
    m.round_box(vec3(WIDTH * 0.5, -0.27, DEPTH * 0.5), vec3(WIDTH + 0.5, 0.5, DEPTH + 0.5), 0.12, hex(0x6e6a64));
    m.round_box(vec3(WIDTH * 0.5, -0.62, DEPTH * 0.5), vec3(WIDTH + 0.1, 0.3, DEPTH + 0.1), 0.1, hex(0x46484f));

    // Main Scranton blue-grey carpet (matching dunder-mifflin-day.png)
    let mut rng = Rng::new(0x5EED_2005);
    for row in 0..9 {
        for col in 0..14 {
            let tone = hex(0x6e8896).shade(rng.range(0.96, 1.03));
            m.block(vec3(1.0 + col as f32 * 2.0, -0.005, 1.0 + row as f32 * 2.0), vec3(1.985, 0.03, 1.985), tone);
        }
    }

    let zone = |m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32, paint: Paint| {
        m.block(vec3((x0 + x1) * 0.5, 0.013, (z0 + z1) * 0.5), vec3(x1 - x0, 0.02, z1 - z0), paint);
    };
    // Michael's office — slightly deeper slate carpet
    zone(m, 0.2, 0.2, 5.72, 4.92, hex(0x627a88));
    // Conference room — subtle navy-grey carpet
    zone(m, 5.88, 0.2, 12.32, 4.92, hex(0x5a7082));
    // Kitchen — warm beige checkerboard tile (matching Claude-Office lunch/kitchen rooms)
    for col in 0..12 {
        for row in 0..10 {
            let tone = if (col + row) % 2 == 0 { hex(0xe8dec8) } else { hex(0xd2c4a6) };
            m.block(vec3(12.75 + col as f32 * 0.48, 0.014, 0.45 + row as f32 * 0.48), vec3(0.47, 0.02, 0.47), tone);
        }
    }
    // Annex floor — slightly warmer office carpet
    zone(m, 18.5, 0.2, 27.8, 8.72, hex(0x76858f));
    // Warehouse concrete slab
    zone(m, 18.5, 9.8, 27.8, 17.8, hex(0x9c9a94));
    // Safety stripe along warehouse edge
    for step in 0..18 {
        let tone = if step % 2 == 0 { hex(0xe9b949) } else { hex(0x3a3a3d) };
        m.block(vec3(18.75 + step as f32 * 0.5, 0.026, 9.82), vec3(0.5, 0.012, 0.14), tone);
    }
    // Subtle aisle runners under sales pods
    for x_mid in [9.025, 13.625] {
        m.round_box(vec3(x_mid, 0.014, 9.3), vec3(3.4, 0.024, 4.5), 0.01, hex(0x617a88));
    }
    // Entrance doormat
    m.round_box(vec3(0.75, 0.018, 15.6), vec3(1.1, 0.022, 1.8), 0.01, hex(0x4c4844));
}

fn walls(m: &mut Mesh) {
    let plaster = hex(0xe6dac2);
    let trim = hex(0x6b5642);
    // Back wall (z = 0) & left wall (x = 0)
    m.round_box(vec3(WIDTH * 0.5, WALL * 0.5, -0.04), vec3(WIDTH + 0.3, WALL, 0.24), 0.03, plaster);
    m.round_box(vec3(-0.04, WALL * 0.5, DEPTH * 0.5), vec3(0.24, WALL, DEPTH + 0.3), 0.03, plaster);
    // Dark wood baseboards
    m.round_box(vec3(WIDTH * 0.5, 0.1, 0.09), vec3(WIDTH, 0.2, 0.05), 0.01, trim);
    m.round_box(vec3(0.09, 0.1, DEPTH * 0.5), vec3(0.05, 0.2, DEPTH), 0.01, trim);

    // Dividing wall between Kitchen and Annex (hallway gap z: 4.1..5.8)
    m.round_box(vec3(18.4, WALL * 0.5, 2.05), vec3(0.18, WALL, 4.1), 0.02, hex(0xdfd1b6));
    m.round_box(vec3(18.4, WALL * 0.5, 7.3), vec3(0.18, WALL, 3.0), 0.02, hex(0xdfd1b6));
    // Partial Annex front wall (wide opening on right x: 25.0..27.8)
    m.round_box(vec3(21.7, 0.85, 8.8), vec3(6.6, 1.7, 0.18), 0.02, hex(0xdfd1b6));
    m.round_box(vec3(21.7, 1.72, 8.8), vec3(6.62, 0.06, 0.24), 0.02, trim);

    // Low divider between Accounting nook & Reception (Angela peeks over at Pam!)
    m.round_box(vec3(2.9, 0.62, 11.4), vec3(3.4, 1.24, 0.16), 0.02, hex(0xdcd0b8));
    m.round_box(vec3(2.9, 1.26, 11.4), vec3(3.44, 0.06, 0.22), 0.02, hex(0x8e7256));

    // Scranton Business Park windows (sky + red-brick buildings + parking lot)
    for x in [2.7, 6.9, 14.7, 21.8, 25.0] {
        m.at(vec3(x, 1.85, 0.09), 0.0, scranton_window);
    }
    for z in [2.5, 7.6, 12.2] {
        m.at(vec3(0.09, 1.85, z), FRAC_PI_2, scranton_window);
    }

    // Hanging fluorescent ceiling lights near walls (iconic dunder-mifflin-day.png detail)
    for (x, z, rot) in [(2.8, 1.6, 0.0), (9.0, 1.6, 0.0), (15.0, 1.6, 0.0), (22.8, 1.6, 0.0)] {
        m.at(vec3(x, 2.75, z), rot, |m| {
            m.round_box(vec3(0.0, 0.0, 0.0), vec3(2.6, 0.08, 0.28), 0.02, hex(0x52565e));
            m.block(vec3(0.0, -0.045, 0.0), vec3(2.44, 0.02, 0.18), hex(0xfff5dc).glow(0.85));
        });
    }

    sign(m);
    wall_panels(m);
}

fn scranton_window(m: &mut Mesh) {
    let frame = hex(0xf6f0e2);
    m.round_box(vec3(0.0, 0.0, 0.0), vec3(1.95, 1.32, 0.12), 0.03, frame);
    // Sky
    m.block(vec3(0.0, 0.18, 0.056), vec3(1.75, 0.74, 0.02), hex(0x9ecae4).glow(0.65));
    // Red-brick building across the Scranton parking lot
    m.block(vec3(-0.35, -0.18, 0.062), vec3(0.95, 0.48, 0.01), hex(0xa96f5e).glow(0.2));
    m.block(vec3(0.45, -0.22, 0.062), vec3(0.75, 0.4, 0.01), hex(0x9a6456).glow(0.2));
    // Tiny lit building windows
    for wx in [-0.65, -0.35, -0.05, 0.3, 0.6] {
        m.block(vec3(wx, -0.12, 0.069), vec3(0.11, 0.13, 0.006), hex(0xdbeaf4).glow(0.55));
    }
    // Parking lot asphalt strip
    m.block(vec3(0.0, -0.46, 0.062), vec3(1.75, 0.18, 0.01), hex(0x70747c).glow(0.15));
    // Mullions & sill
    m.block(vec3(0.0, 0.0, 0.078), vec3(0.055, 1.12, 0.03), frame);
    m.block(vec3(0.0, 0.0, 0.078), vec3(1.75, 0.05, 0.03), frame);
    m.round_box(vec3(0.0, -0.69, 0.1), vec3(2.08, 0.07, 0.24), 0.025, frame);
}

fn wall_panels(m: &mut Mesh) {
    // 1. Teamwork motivational poster on left wall (matching dunder-mifflin-day.png)
    m.at(vec3(0.13, 1.75, 10.6), FRAC_PI_2, |m| {
        m.round_box(vec3(0.0, 0.0, 0.0), vec3(0.82, 1.04, 0.04), 0.015, hex(0x282a30));
        m.block(vec3(0.0, 0.12, 0.024), vec3(0.66, 0.6, 0.008), hex(0x6ea0c8));
        m.block(vec3(0.0, -0.05, 0.028), vec3(0.66, 0.26, 0.008), hex(0x3a4856));
        m.block(vec3(0.0, -0.32, 0.024), vec3(0.46, 0.08, 0.008), hex(0xf6f2e8));
    });

    // 2. Red Fire Extinguisher below the poster
    m.at(vec3(0.24, 0.0, 10.6), 0.0, |m| {
        m.cylinder(vec3(0.0, 0.42, 0.0), 0.085, 0.46, hex(0xb82e28));
        m.cylinder(vec3(0.0, 0.88, 0.0), 0.035, 0.08, hex(0x28282c));
        m.capsule(vec3(0.0, 0.9, 0.04), vec3(0.0, 0.62, 0.12), 0.016, hex(0x222226));
    });

    // 3. Safety / "365" incident sign on left wall above corkboard
    m.at(vec3(0.13, 2.38, 9.0), FRAC_PI_2, |m| {
        m.round_box(vec3(0.0, 0.0, 0.0), vec3(0.86, 0.34, 0.04), 0.012, hex(0x282a30));
        m.block(vec3(0.0, 0.04, 0.024), vec3(0.72, 0.08, 0.006), hex(0xeee8dc));
        m.block(vec3(0.0, -0.08, 0.024), vec3(0.32, 0.1, 0.006), hex(0xd6483c).glow(0.4));
    });

    // 4. Two dark status plaques on Annex dividing wall facing Bullpen (matching dunder-mifflin-day.png)
    for (y, bar_color, fill) in [(2.05, 0xd84c40, 0.25f32), (1.55, 0x58c878, 0.65f32)] {
        m.at(vec3(18.28, y, 2.6), -FRAC_PI_2, |m| {
            m.round_box(vec3(0.0, 0.0, 0.0), vec3(1.15, 0.38, 0.05), 0.018, hex(0x262930));
            m.block(vec3(0.0, 0.08, 0.028), vec3(0.9, 0.06, 0.006), hex(0xe8e2d8).glow(0.35));
            m.block(vec3(-0.45 + 0.45 * fill, -0.07, 0.028), vec3(0.9 * fill, 0.08, 0.008), hex(bar_color).glow(0.8));
        });
    }

    // 5. Golden sales bell near Michael's office door
    m.at(vec3(5.05, 1.55, 5.12), 0.0, |m| {
        m.round_box(vec3(0.0, 0.0, 0.0), vec3(0.18, 0.28, 0.04), 0.01, hex(0x725036));
        m.lathe(vec3(0.0, -0.06, 0.09), &[(0.095, 0.0), (0.07, 0.07), (0.04, 0.14), (0.0, 0.16)], 14, true, hex(0xf0c552).glow(0.25));
    });
}

fn glyph(letter: char) -> [u8; 7] {
    match letter {
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        _ => [0; 7],
    }
}

fn sign(m: &mut Mesh) {
    // Classic Dunder Mifflin dark navy-blue wall sign above reception entrance
    let pixel = 0.044;
    m.at(vec3(0.13, 2.38, 17.5), FRAC_PI_2, |m| {
        m.round_box(vec3(1.9, -0.14, -0.01), vec3(4.15, 0.56, 0.07), 0.025, hex(0x1f365d));
        m.round_box(vec3(1.9, -0.14, 0.018), vec3(3.98, 0.44, 0.02), 0.01, hex(0x284b8c));
        for (index, letter) in "DUNDER MIFFLIN".chars().enumerate() {
            for (row, bits) in glyph(letter).into_iter().enumerate() {
                for column in 0..5 {
                    if bits >> (4 - column) & 1 == 1 {
                        let x = (index * 6 + column) as f32 * pixel + 0.06;
                        m.block(vec3(x, -(row as f32) * pixel, 0.048), vec3(pixel, pixel, 0.04), hex(0xf6f6f2).glow(0.35));
                    }
                }
            }
        }
    });
}

fn wood() -> Paint {
    hex(0xd0aa78)
}

fn metal() -> Paint {
    hex(0x525862)
}

fn chair(m: &mut Mesh, paint: Paint) {
    m.round_box(vec3(0.0, 0.31, 0.0), vec3(0.46, 0.09, 0.44), 0.04, paint);
    m.round_box(vec3(0.0, 0.62, -0.235), vec3(0.42, 0.5, 0.07), 0.034, paint);
    m.cylinder(vec3(0.0, 0.1, 0.0), 0.035, 0.18, metal());
    for step in 0..5 {
        let angle = step as f32 * PI * 0.4;
        let tip = vec3(angle.sin() * 0.24, 0.06, angle.cos() * 0.24);
        m.capsule(vec3(0.0, 0.1, 0.0), tip, 0.02, metal());
        m.ball(tip - Vec3::Y * 0.02, Vec3::splat(0.032), hex(0x282b30));
    }
}

fn monitor(m: &mut Mesh, x: f32) {
    m.round_box(vec3(x, 0.745, 0.15), vec3(0.24, 0.02, 0.16), 0.008, hex(0x3a3d46));
    m.round_box(vec3(x, 0.83, 0.17), vec3(0.05, 0.18, 0.04), 0.015, hex(0x3a3d46));
    m.round_box(vec3(x, 1.03, 0.125), vec3(0.66, 0.42, 0.05), 0.02, hex(0x3a3d46));
    m.block(vec3(x, 1.03, 0.098), vec3(0.58, 0.34, 0.006), hex(0x4b5563));
}

fn keyboard(m: &mut Mesh) {
    m.round_box(vec3(0.0, 0.75, -0.25), vec3(0.42, 0.022, 0.14), 0.009, hex(0xe8e4dc));
    m.round_box(vec3(-0.32, 0.752, -0.24), vec3(0.06, 0.025, 0.1), 0.011, hex(0xe8e4dc));
}

fn mug(m: &mut Mesh, pos: Vec3, paint: Paint) {
    m.cylinder(pos, 0.042, 0.1, paint);
    m.cylinder(pos + Vec3::Y * 0.096, 0.033, 0.006, hex(0x523420));
}

fn papers(m: &mut Mesh, pos: Vec3, yaw: f32) {
    m.at(pos, yaw, |m| {
        for layer in 0..4 {
            let shift = [0.0, 0.008, -0.006, 0.004][layer];
            m.block(vec3(shift, 0.006 + layer as f32 * 0.011, -shift), vec3(0.22, 0.01, 0.3), hex(0xfffaf0).shade(1.0 - layer as f32 * 0.01));
        }
    });
}

fn desk_cat(m: &mut Mesh, pos: Vec3) {
    let fur = hex(0xe0e2e6);
    m.at(pos, 0.4, |m| {
        m.ball(vec3(0.0, 0.06, 0.0), vec3(0.09, 0.065, 0.12), fur);
        m.ball(vec3(0.0, 0.13, 0.09), Vec3::splat(0.056), fur);
        for side in [-1.0, 1.0] {
            m.ball(vec3(side * 0.034, 0.18, 0.095), vec3(0.018, 0.028, 0.012), fur);
        }
        m.capsule(vec3(0.0, 0.05, -0.1), vec3(0.0, 0.15, -0.14), 0.016, fur);
    });
}

fn office_desk(m: &mut Mesh, index: usize) {
    let top = if index == 7 { hex(0xbd945c) } else { wood() };
    m.round_box(vec3(0.0, 0.71, 0.0), vec3(1.5, 0.05, 0.74), 0.02, top);
    for side in [-1.0, 1.0] {
        m.round_box(vec3(side * 0.71, 0.35, 0.0), vec3(0.05, 0.69, 0.62), 0.015, hex(0xe6dfd0));
    }
    m.round_box(vec3(0.5, 0.42, 0.03), vec3(0.36, 0.5, 0.52), 0.02, hex(0xdcd4c6));
    for drawer in 0..2 {
        m.round_box(vec3(0.5, 0.54 - drawer as f32 * 0.24, -0.24), vec3(0.3, 0.2, 0.03), 0.01, hex(0xcec8ba));
        m.round_box(vec3(0.5, 0.54 - drawer as f32 * 0.24, -0.262), vec3(0.1, 0.02, 0.02), 0.008, metal());
    }
    monitor(m, 0.0);
    keyboard(m);
    let chair_color = match index {
        6 | 7 | 8 | 9 => 0x3b4856,
        3 | 4 | 5 => 0x4b464a,
        _ => [0x4c5868, 0x5c5048, 0x485658][index % 3],
    };
    m.at(vec3(0.0, 0.0, -0.78), 0.0, |m| chair(m, hex(chair_color)));

    // Character-specific desk Easter eggs!
    match index {
        3 => {
            // Angela's desk cat!
            desk_cat(m, vec3(-0.52, 0.735, -0.04));
        }
        6 => {
            // Jim's desk — yellow Jell-O stapler cube!
            m.round_box(vec3(0.52, 0.8, 0.0), vec3(0.16, 0.12, 0.14), 0.03, hex(0xf5c83c).glow(0.3));
            m.block(vec3(0.52, 0.79, 0.0), vec3(0.09, 0.03, 0.04), hex(0x3a3d46));
            mug(m, vec3(-0.52, 0.735, -0.1), hex(0xf4f2ea));
        }
        7 => {
            // Dwight's desk — brass megaphone/bobblehead & neatly stacked yellow pads
            m.cylinder(vec3(-0.56, 0.735, 0.08), 0.04, 0.12, hex(0x6b5642));
            m.ball(vec3(-0.56, 0.9, 0.08), Vec3::splat(0.045), hex(0xefc4a0));
            m.block(vec3(0.54, 0.76, -0.08), vec3(0.24, 0.05, 0.3), hex(0xf0d66a));
        }
        8 => {
            // Stanley's crossword + pretzel plate
            papers(m, vec3(0.5, 0.735, -0.08), 0.15);
            m.cylinder(vec3(-0.52, 0.735, 0.02), 0.09, 0.02, hex(0xf6f6f2));
            m.ball(vec3(-0.52, 0.77, 0.02), vec3(0.055, 0.02, 0.045), hex(0xa86428));
        }
        5 => {
            // Kevin's candy jar & mug
            m.cylinder(vec3(0.54, 0.735, 0.06), 0.065, 0.13, hex(0x884838));
            mug(m, vec3(-0.54, 0.735, -0.08), hex(0xd6483c));
        }
        _ => match index % 3 {
            0 => {
                mug(m, vec3(0.52, 0.735, -0.12), hex(0x284b8c));
                papers(m, vec3(-0.54, 0.735, -0.04), 0.2);
            }
            1 => {
                m.cylinder(vec3(0.56, 0.735, 0.1), 0.065, 0.1, hex(0xc77a52));
                m.ball(vec3(0.56, 0.89, 0.1), vec3(0.09, 0.1, 0.09), hex(0x5f9a52));
                papers(m, vec3(-0.52, 0.735, -0.1), -0.12);
            }
            _ => {
                papers(m, vec3(0.52, 0.735, -0.06), -0.1);
                mug(m, vec3(-0.5, 0.735, -0.14), hex(0xf6f6f2));
            }
        },
    }
}

fn pod_screens(m: &mut Mesh) {
    // Low grey/wood desk dividers matching the real Scranton bullpen
    for (x, z, len) in [(2.525, 7.6, 1.5), (9.025, 9.3, 3.6), (13.625, 9.3, 3.6)] {
        m.round_box(vec3(x, 0.88, z), vec3(0.05, 0.36, len), 0.018, hex(0x8c9ca6));
        m.round_box(vec3(x, 0.7, z), vec3(0.09, 0.05, len), 0.015, hex(0xdcd4c6));
    }
}

fn michael_desk(m: &mut Mesh) {
    let walnut = hex(0x72462e);
    m.round_box(vec3(0.0, 0.71, 0.0), vec3(1.75, 0.07, 0.82), 0.03, walnut);
    m.round_box(vec3(0.0, 0.36, 0.27), vec3(1.55, 0.66, 0.05), 0.02, walnut.shade(0.84));
    for side in [-1.0, 1.0] {
        m.round_box(vec3(side * 0.68, 0.36, 0.0), vec3(0.36, 0.68, 0.68), 0.02, walnut.shade(0.92));
    }
    monitor(m, 0.0);
    keyboard(m);
    m.at(vec3(0.0, 0.0, -0.78), 0.0, |m| chair(m, hex(0x28282c)));
    // World's Best Boss mug!
    m.cylinder(vec3(0.56, 0.745, -0.1), 0.048, 0.11, hex(0xffffff));
    m.cylinder(vec3(0.56, 0.85, -0.1), 0.038, 0.006, hex(0x523420));
    m.block(vec3(0.56, 0.8, -0.052), vec3(0.05, 0.035, 0.008), hex(0x284b8c));
    // Dundie Award trophy!
    m.round_box(vec3(-0.62, 0.77, 0.16), vec3(0.11, 0.05, 0.11), 0.01, hex(0x4c301c));
    m.cylinder(vec3(-0.62, 0.795, 0.16), 0.03, 0.16, hex(0xf0c552).glow(0.3));
    m.ball(vec3(-0.62, 0.99, 0.16), Vec3::splat(0.038), hex(0xf0c552).glow(0.35));
    // Brass nameplate
    m.round_box(vec3(0.0, 0.77, 0.33), vec3(0.36, 0.06, 0.06), 0.015, hex(0xe8c456));
    papers(m, vec3(-0.56, 0.745, -0.12), 0.15);
}

fn reception_desk(m: &mut Mesh) {
    // Classic Pam Beesly wooden reception desk facing the entrance/camera
    m.round_box(vec3(0.0, 0.71, 0.0), vec3(2.48, 0.06, 0.78), 0.025, wood());
    m.round_box(vec3(0.0, 0.48, 0.35), vec3(2.54, 0.92, 0.1), 0.03, hex(0x6e8596));
    m.round_box(vec3(0.0, 0.96, 0.33), vec3(2.62, 0.06, 0.28), 0.025, hex(0xc79e6a));
    for side in [-1.0, 1.0] {
        m.round_box(vec3(side * 1.21, 0.35, 0.0), vec3(0.06, 0.69, 0.68), 0.02, hex(0x6e8596));
    }
    monitor(m, 0.0);
    keyboard(m);
    m.at(vec3(0.0, 0.0, -0.78), 0.0, |m| chair(m, hex(0x4a5568)));
    // Reception phone
    m.round_box(vec3(0.76, 0.77, -0.05), vec3(0.22, 0.06, 0.2), 0.02, hex(0x2d3038));
    m.capsule(vec3(0.68, 0.82, -0.05), vec3(0.84, 0.82, -0.05), 0.022, hex(0x2d3038));
    // Candy dish (iconic reception detail!)
    m.cylinder(vec3(-0.85, 0.99, 0.33), 0.065, 0.045, hex(0xe8eef2));
    for (x, color) in [(-0.87, 0xd6483c), (-0.83, 0xf0c23c), (-0.85, 0xe884a4)] {
        m.ball(vec3(x, 1.045, 0.33), Vec3::splat(0.02), hex(color));
    }
    // Small flower vase
    m.cylinder(vec3(0.95, 0.99, 0.33), 0.05, 0.14, hex(0xf6f6f2));
    for (x, color) in [(0.91, 0xe884a4), (0.96, 0xf0c23c), (1.0, 0xffffff)] {
        m.capsule(vec3(0.95, 1.1, 0.33), vec3(x, 1.24, 0.33), 0.006, hex(0x5f9a52));
        m.ball(vec3(x, 1.26, 0.33), Vec3::splat(0.035), hex(color));
    }
}

fn paper_box(m: &mut Mesh, center: Vec3, size: Vec3, yaw: f32) {
    // Classic white-and-blue Dunder Mifflin paper box
    m.at(center, yaw, |m| {
        m.round_box(Vec3::ZERO, size, 0.012, hex(0xf2f0e8));
        m.block(vec3(0.0, size.y * 0.42, 0.0), vec3(size.x + 0.015, size.y * 0.18, size.z + 0.015), hex(0x284b8c));
        m.block(vec3(0.0, 0.0, size.z * 0.5 + 0.002), vec3(size.x * 0.58, size.y * 0.32, 0.004), hex(0x284b8c));
    });
}

fn packing_bench(m: &mut Mesh) {
    m.round_box(vec3(0.0, 0.79, 0.0), vec3(2.1, 0.07, 0.76), 0.025, hex(0xb89668));
    for x in [-0.95, 0.95] {
        for z in [-0.28, 0.28] {
            m.round_box(vec3(x, 0.38, z), vec3(0.08, 0.76, 0.08), 0.02, metal());
        }
    }
    m.round_box(vec3(0.0, 0.22, 0.0), vec3(1.9, 0.04, 0.6), 0.015, hex(0xb89668));
    paper_box(m, vec3(-0.48, 0.37, 0.0), vec3(0.48, 0.26, 0.38), 0.0);
    paper_box(m, vec3(0.68, 0.97, 0.06), vec3(0.42, 0.28, 0.34), 0.15);
    m.round_box(vec3(0.12, 0.86, 0.08), vec3(0.28, 0.06, 0.18), 0.02, hex(0xd6483c));
    m.cylinder(vec3(0.12, 0.87, 0.08), 0.065, 0.065, hex(0xe8d8b0));
}

fn michael_office(m: &mut Mesh) {
    plant(m, vec3(0.75, 0.0, 0.75), 1.0);
    // Two guest chairs facing Michael's desk (keeping doorway x: 3.6..5.0 clear!)
    for x in [1.55, 2.65] {
        m.at(vec3(x, 0.0, 3.65), PI, |m| {
            m.round_box(vec3(0.0, 0.36, 0.0), vec3(0.5, 0.12, 0.48), 0.045, hex(0x6e4e3a));
            m.round_box(vec3(0.0, 0.66, -0.22), vec3(0.5, 0.5, 0.09), 0.04, hex(0x6e4e3a));
            m.cylinder(vec3(0.0, 0.0, 0.0), 0.16, 0.3, hex(0x3a3430));
        });
    }
    // Small Dundie trophy shelf on left wall inside Michael's office
    m.round_box(vec3(0.25, 1.35, 1.4), vec3(0.28, 0.06, 0.9), 0.01, hex(0x72462e));
    for z in [1.15, 1.4, 1.65] {
        m.cylinder(vec3(0.25, 1.4, z), 0.032, 0.14, hex(0xf0c552).glow(0.3));
    }
    // Nameplate plaque above Michael's door ("MICHAEL SCOTT — REGIONAL MANAGER")
    m.round_box(vec3(4.3, 2.02, 5.09), vec3(1.1, 0.22, 0.04), 0.01, hex(0x523420));
    m.block(vec3(4.3, 2.02, 5.115), vec3(0.96, 0.14, 0.008), hex(0xe8c456).glow(0.25));
}

fn conference_room(m: &mut Mesh) {
    // Long wooden conference table
    m.round_box(vec3(9.0, 0.72, 2.6), vec3(3.0, 0.07, 1.1), 0.03, hex(0x8a5d3b));
    for x in [8.0, 10.0] {
        m.cylinder(vec3(x, 0.0, 2.6), 0.28, 0.04, metal());
        m.cylinder(vec3(x, 0.02, 2.6), 0.06, 0.68, metal());
    }
    for x in [8.0, 9.0, 10.0] {
        m.at(vec3(x, 0.0, 1.75), 0.0, |m| chair(m, hex(0x3b4856)));
        m.at(vec3(x, 0.0, 3.45), PI, |m| chair(m, hex(0x3b4856)));
    }
    papers(m, vec3(8.3, 0.755, 2.4), 0.25);
    mug(m, vec3(9.2, 0.755, 2.55), hex(0x284b8c));

    // Iconic Whiteboard / Live Task Board ("To Do | In Progress | Done") on back wall
    m.round_box(vec3(9.9, 1.65, 0.16), vec3(2.4, 1.25, 0.06), 0.02, metal());
    m.block(vec3(9.9, 1.65, 0.195), vec3(2.26, 1.12, 0.01), hex(0xfbfaf6));
    // Column headers & divider lines
    for dx in [-0.74, 0.0, 0.74] {
        m.block(vec3(9.9 + dx, 2.08, 0.203), vec3(0.54, 0.06, 0.006), hex(0x284b8c));
    }
    for dx in [-0.37, 0.37] {
        m.block(vec3(9.9 + dx, 1.62, 0.203), vec3(0.02, 0.96, 0.006), hex(0x9aa4ab));
    }
    // Colorful sticky notes
    for (x, y, color) in [
        (9.05, 1.84, 0xf0d66a),
        (9.28, 1.62, 0xe89ab0),
        (9.9, 1.84, 0x9fc0e0),
        (9.9, 1.56, 0xf0a23c),
        (10.62, 1.84, 0x8ecf92),
        (10.62, 1.58, 0x8ecf92),
    ] {
        m.block(vec3(x, y, 0.205), vec3(0.18, 0.18, 0.008), hex(color));
    }
    m.round_box(vec3(9.9, 1.0, 0.23), vec3(1.5, 0.04, 0.12), 0.015, metal());
}

fn kitchen(m: &mut Mesh) {
    let cabinet = hex(0x6e8596);
    m.round_box(vec3(14.7, 0.43, 0.48), vec3(3.85, 0.86, 0.64), 0.02, cabinet);
    m.round_box(vec3(14.7, 0.89, 0.5), vec3(3.92, 0.06, 0.72), 0.02, hex(0xefe4d0));
    for step in 0..6 {
        let x = 13.08 + step as f32 * 0.64;
        m.round_box(vec3(x, 0.46, 0.81), vec3(0.58, 0.7, 0.025), 0.01, cabinet.shade(1.12));
        m.round_box(vec3(x + 0.2, 0.7, 0.83), vec3(0.025, 0.14, 0.025), 0.01, hex(0xf0c552));
    }
    // Coffee maker
    m.at(vec3(13.5, 0.92, 0.44), 0.0, |m| {
        m.round_box(vec3(0.0, 0.24, -0.06), vec3(0.4, 0.46, 0.26), 0.04, hex(0x3a3d46));
        m.round_box(vec3(0.0, 0.42, 0.1), vec3(0.4, 0.12, 0.2), 0.04, hex(0x3a3d46));
        m.cylinder(vec3(0.0, 0.05, 0.12), 0.055, 0.1, hex(0xffffff));
        m.ball(vec3(0.13, 0.42, 0.205), Vec3::splat(0.016), hex(0x7eff9a).glow(1.0));
    });
    // Sink
    m.round_box(vec3(14.6, 0.925, 0.48), vec3(0.58, 0.015, 0.4), 0.006, hex(0x9aa4ab));
    m.capsule(vec3(14.6, 0.92, 0.25), vec3(14.6, 1.16, 0.25), 0.018, hex(0xc3cbd0));
    m.capsule(vec3(14.6, 1.16, 0.25), vec3(14.6, 1.13, 0.42), 0.018, hex(0xc3cbd0));
    // Infamous microwave (cheese pita / popcorn!)
    m.round_box(vec3(15.65, 1.06, 0.44), vec3(0.56, 0.3, 0.36), 0.03, hex(0xf0ece2));
    m.block(vec3(15.58, 1.06, 0.623), vec3(0.36, 0.2, 0.01), hex(0x282a30));
    // Fridge
    m.round_box(vec3(17.35, 0.95, 0.55), vec3(0.84, 1.9, 0.74), 0.06, hex(0xdbe0e4));
    m.round_box(vec3(17.35, 1.32, 0.925), vec3(0.82, 0.02, 0.02), 0.004, hex(0x9ca4aa));
    for (y, h) in [(1.55, 0.24), (0.95, 0.4)] {
        m.capsule(vec3(17.05, y - h * 0.5, 0.945), vec3(17.05, y + h * 0.5, 0.945), 0.018, hex(0x5d6570));
    }
    // Small round kitchen table
    m.cylinder(vec3(15.2, 0.0, 3.0), 0.26, 0.04, metal());
    m.cylinder(vec3(15.2, 0.0, 3.0), 0.05, 0.7, metal());
    m.cylinder(vec3(15.2, 0.69, 3.0), 0.54, 0.05, hex(0xece4d4));
    mug(m, vec3(15.05, 0.74, 2.95), hex(0x284b8c));
    mug(m, vec3(15.35, 0.74, 3.1), hex(0xd6483c));
}

fn annex(m: &mut Mesh) {
    // Classic break-room snack & soda vending machines on the Annex wall
    for (z, body, accent) in [(3.95, 0xa8423a, 0xe8b84a), (4.95, 0x355c9c, 0x8ee2f2)] {
        m.at(vec3(27.3, 0.0, z), -FRAC_PI_2, |m| {
            m.round_box(vec3(0.0, 0.95, 0.0), vec3(0.84, 1.9, 0.68), 0.03, hex(body));
            m.round_box(vec3(0.0, 1.88, 0.0), vec3(0.86, 0.08, 0.7), 0.02, hex(0x3a3e46));
            m.block(vec3(0.0, 1.15, 0.345), vec3(0.68, 0.92, 0.01), hex(0x282d38));
            for row in 0..3 {
                for col in 0..4 {
                    let color = [0xf0c23c, 0x9fc0e0, 0xe884a4, 0x8ecf92][(row + col) % 4];
                    m.block(vec3(-0.2 + col as f32 * 0.135, 0.88 + row as f32 * 0.25, 0.355), vec3(0.09, 0.14, 0.008), hex(color).glow(0.6));
                }
            }
            m.round_box(vec3(0.0, 0.35, 0.35), vec3(0.58, 0.26, 0.02), 0.01, hex(0x1f2228));
            // Subtle side branding stripe & vents visible from isometric angle
            m.block(vec3(0.0, 1.55, -0.345), vec3(0.68, 0.18, 0.01), hex(accent).glow(0.25));
            for vy in [0.35, 0.5, 0.65] {
                m.block(vec3(0.0, vy, -0.345), vec3(0.5, 0.04, 0.01), hex(0x2d3038));
            }
        });
    }
}

fn warehouse_bay(m: &mut Mesh) {
    // Industrial orange racks filled with white-and-blue Dunder Mifflin paper boxes
    for z in [13.7, 15.2, 16.7] {
        for x in [26.8, 27.4] {
            m.round_box(vec3(x, 1.2, z), vec3(0.07, 2.4, 0.07), 0.015, hex(0xd9772f));
        }
    }
    let mut rng = Rng::new(2005);
    for level in 0..3 {
        let y = 0.18 + level as f32 * 0.72;
        m.round_box(vec3(27.1, y, 15.2), vec3(0.76, 0.05, 3.0), 0.015, hex(0x5d6570));
        let mut z = 14.0;
        while z < 16.45 {
            let depth = rng.range(0.42, 0.56);
            let height = rng.range(0.32, 0.44);
            paper_box(m, vec3(27.1, y + 0.025 + height * 0.5, z), vec3(0.56, height, depth), 0.0);
            z += depth + 0.1;
        }
    }
    // Two pallets of stacked Dunder Mifflin paper boxes
    for px in [21.2, 23.8] {
        for step in 0..4 {
            m.round_box(vec3(px - 0.45 + step as f32 * 0.3, 0.1, 16.4), vec3(0.18, 0.04, 1.15), 0.01, hex(0xb08a5a));
        }
        for dx in [-0.32, 0.32] {
            for dz in [-0.28, 0.28] {
                paper_box(m, vec3(px + dx, 0.34, 16.4 + dz), vec3(0.52, 0.44, 0.44), 0.0);
            }
        }
        paper_box(m, vec3(px - 0.05, 0.78, 16.4), vec3(0.52, 0.44, 0.44), 0.12);
    }
    // Orange pallet jack
    m.at(vec3(19.4, 0.0, 15.3), 0.12, |m| {
        let orange = hex(0xe08a2e);
        for side in [-1.0, 1.0] {
            m.round_box(vec3(side * 0.16, 0.09, 0.15), vec3(0.14, 0.06, 0.9), 0.02, orange);
        }
        m.round_box(vec3(0.0, 0.18, -0.36), vec3(0.46, 0.26, 0.2), 0.04, orange);
        m.capsule(vec3(0.0, 0.25, -0.4), vec3(0.0, 1.0, -0.56), 0.025, hex(0x3a3d46));
        m.capsule(vec3(-0.16, 1.02, -0.56), vec3(0.16, 1.02, -0.56), 0.028, hex(0x3a3d46));
    });
}

fn plant(m: &mut Mesh, pos: Vec3, scale: f32) {
    m.within(Mat4::from_translation(pos) * Mat4::from_scale(Vec3::splat(scale)), |m| {
        m.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.17, 0.0), (0.24, 0.34), (0.26, 0.4), (0.21, 0.4), (0.2, 0.36), (0.0, 0.36)], 18, false, hex(0xb8764c));
        for leaf in 0..13 {
            let angle = leaf as f32 * 2.4;
            let reach = 0.2 + 0.2 * ((leaf * 7 % 5) as f32 / 4.0);
            let height = 1.25 - reach * 0.9 + 0.1 * (leaf % 3) as f32;
            let tip = vec3(angle.cos() * reach, height, angle.sin() * reach);
            m.capsule(vec3(0.0, 0.35, 0.0), tip * vec3(0.8, 0.85, 0.8), 0.011, hex(0x527a44));
            let tilt = Mat4::from_translation(tip) * Mat4::from_rotation_y(-angle) * Mat4::from_rotation_z(-0.65);
            m.within(tilt, |m| m.ball(Vec3::ZERO, vec3(0.19, 0.022, 0.095), hex([0x5a964e, 0x6ea658, 0x4b854a][leaf % 3])));
        }
    });
}

fn open_floor(m: &mut Mesh) {
    // Filing cabinets beside Accounting nook
    for step in 0..3 {
        m.at(vec3(0.45, 0.0, 6.0 + step as f32 * 0.6), FRAC_PI_2, |m| {
            let tone = hex(0x88949c);
            m.round_box(vec3(0.0, 0.5, 0.0), vec3(0.54, 1.0, 0.54), 0.02, tone);
            for drawer in 0..3 {
                let y = 0.2 + drawer as f32 * 0.31;
                m.round_box(vec3(0.0, y, 0.275), vec3(0.45, 0.27, 0.02), 0.008, tone.shade(1.08));
                m.round_box(vec3(0.0, y + 0.05, 0.292), vec3(0.14, 0.025, 0.02), 0.008, metal());
            }
        });
    }
    papers(m, vec3(0.45, 1.0, 6.4), 0.22);

    // Cork notice board
    m.round_box(vec3(0.15, 1.65, 8.95), vec3(0.07, 0.95, 1.45), 0.02, hex(0x7c5a3c));
    m.block(vec3(0.19, 1.65, 8.95), vec3(0.01, 0.84, 1.32), hex(0xc89e68));
    for (z, y, color) in [(8.5, 1.9, 0xfffaf0), (8.9, 1.8, 0xf0d66a), (9.3, 1.9, 0x9fc0e0), (8.6, 1.5, 0xe89ab0), (9.1, 1.45, 0xfffaf0)] {
        m.block(vec3(0.2, y, z), vec3(0.01, 0.2, 0.22), hex(color));
        m.ball(vec3(0.21, y + 0.08, z), Vec3::splat(0.014), hex(0xc8453b));
    }

    // Iconic water cooler right next to Michael's office door (matching dunder-mifflin-day.png)
    m.at(vec3(6.25, 0.0, 5.45), 0.0, |m| {
        m.round_box(vec3(0.0, 0.45, 0.0), vec3(0.38, 0.9, 0.38), 0.04, hex(0xeeeae0));
        m.lathe(vec3(0.0, 0.9, 0.0), &[(0.06, 0.0), (0.17, 0.1), (0.175, 0.42), (0.125, 0.49), (0.0, 0.49)], 18, true, hex(0x6eb8ea).glow(0.2));
        m.round_box(vec3(0.0, 0.66, 0.2), vec3(0.18, 0.06, 0.05), 0.015, hex(0x284b8c));
        // Side paper cup dispenser
        m.cylinder(vec3(0.24, 0.65, 0.0), 0.042, 0.28, hex(0xf6f6f2));
    });

    // Shared copier / printer station (Sabre printer!)
    m.at(vec3(16.6, 0.0, 12.2), 0.0, |m| {
        m.round_box(vec3(0.0, 0.38, 0.0), vec3(0.96, 0.72, 0.68), 0.04, hex(0xe6e2d8));
        for drawer in 0..2 {
            m.round_box(vec3(0.0, 0.22 + drawer as f32 * 0.24, 0.35), vec3(0.84, 0.19, 0.02), 0.008, hex(0xd0cac0));
        }
        m.round_box(vec3(0.0, 0.87, -0.04), vec3(1.02, 0.24, 0.62), 0.05, hex(0x5d6570));
        m.round_box(vec3(0.0, 1.03, -0.06), vec3(0.96, 0.07, 0.56), 0.025, hex(0xe6e2d8));
        m.block(vec3(0.1, 0.8, 0.33), vec3(0.4, 0.02, 0.26), hex(0xffffff));
        m.round_box(vec3(-0.32, 1.08, 0.2), vec3(0.22, 0.03, 0.12), 0.01, hex(0x7fe0d0).glow(0.7));
    });

    plant(m, vec3(6.2, 0.0, 17.15), 1.15);
}

fn sofa(m: &mut Mesh, width: f32, paint: Paint) {
    m.round_box(vec3(0.0, 0.16, 0.05), vec3(width, 0.24, 0.75), 0.06, paint.shade(0.85));
    m.round_box(vec3(0.0, 0.55, -0.28), vec3(width, 0.62, 0.2), 0.09, paint);
    for side in [-1.0, 1.0] {
        m.round_box(vec3(side * (width * 0.5 - 0.08), 0.4, 0.05), vec3(0.18, 0.42, 0.74), 0.08, paint);
    }
    let cushions = ((width - 0.3) / 0.65).round().max(1.0);
    let each = (width - 0.34) / cushions;
    for step in 0..cushions as u32 {
        let x = -(width - 0.34) * 0.5 + each * (step as f32 + 0.5);
        m.round_box(vec3(x, 0.285, 0.1), vec3(each - 0.02, 0.15, 0.6), 0.055, paint.shade(1.08));
    }
}

fn reception(m: &mut Mesh) {
    // Front entrance door into Suite 200
    m.at(vec3(0.12, 0.0, 15.6), FRAC_PI_2, |m| {
        m.round_box(vec3(0.0, 1.05, 0.0), vec3(1.2, 2.14, 0.12), 0.03, hex(0x8a6444));
        m.round_box(vec3(0.0, 1.02, 0.04), vec3(0.98, 2.0, 0.08), 0.02, hex(0x704e34));
        m.block(vec3(0.0, 1.45, 0.085), vec3(0.6, 0.68, 0.01), hex(0xa9d2e8).glow(0.65));
        m.ball(vec3(0.38, 0.95, 0.11), Vec3::splat(0.04), hex(0xe8c456));
    });
    // Classic muted teal-grey waiting sofa & plant
    m.at(vec3(2.9, 0.0, 16.9), PI, |m| sofa(m, 2.1, hex(0x6e7e88)));
    plant(m, vec3(0.75, 0.0, 17.1), 0.95);
}

fn glass(m: &mut Mesh) {
    let pane = hex(0xc6e2ee).alpha(58);
    let post = hex(0x9a846c);
    let mut partition = |from: Vec2, to: Vec2| {
        let along_x = (to.x - from.x).abs() > 0.01;
        let length = from.distance(to);
        let middle = (from + to) * 0.5;
        let size = |thick: f32, height: f32| if along_x { vec3(length, height, thick) } else { vec3(thick, height, length) };
        m.round_box(vec3(middle.x, 0.32, middle.y), size(0.09, 0.64), 0.02, hex(0xe6dac2));
        m.round_box(vec3(middle.x, 2.15, middle.y), size(0.09, 0.08), 0.02, post);
        m.round_box(vec3(middle.x, 0.66, middle.y), size(0.1, 0.05), 0.02, post);
        for end in [from, to] {
            m.round_box(vec3(end.x, 1.1, end.y), vec3(0.1, 2.2, 0.1), 0.02, post);
        }
    };
    let spans = [
        // Michael's office (door gap x: 3.6..5.0)
        (Vec2::new(0.1, 5.0), Vec2::new(3.6, 5.0)),
        (Vec2::new(5.0, 5.0), Vec2::new(5.8, 5.0)),
        (Vec2::new(5.8, 0.15), Vec2::new(5.8, 5.0)),
        // Conference room (door gap x: 10.4..11.7)
        (Vec2::new(5.8, 5.0), Vec2::new(10.4, 5.0)),
        (Vec2::new(11.7, 5.0), Vec2::new(12.4, 5.0)),
        (Vec2::new(12.4, 0.15), Vec2::new(12.4, 5.0)),
    ];
    for (from, to) in spans {
        partition(from, to);
    }
    for (from, to) in spans {
        let middle = (from + to) * 0.5;
        let delta = (to - from).abs();
        m.block(vec3(middle.x, 1.4, middle.y), vec3(delta.x.max(0.02), 1.45, delta.y.max(0.02)), pane);
    }
}
