use crate::cast::Look;
use crate::mesh::{Mesh, Paint, hex, parse_color};
use crate::pose::{Arm, Leg, Pose, Prop};
use glam::{Mat4, Vec2, Vec3, vec3};
use std::ops::Range;

const HIP: f32 = 0.56;
const NECK: f32 = 0.44;
const SHOULDER: f32 = 0.37;
const UPPER_ARM: f32 = 0.185;
const THIGH: f32 = 0.255;

pub struct Figure {
    body: Range<u32>,
    head: Range<u32>,
    upper_arm: Range<u32>,
    lower_arm: Range<u32>,
    thigh: Range<u32>,
    shin: Range<u32>,
    scale: Vec3,
}

pub type Draw = (Range<u32>, Mat4);

impl Figure {
    pub fn build(mesh: &mut Mesh, look: &Look) -> Self {
        let colors = Colors::new(look);
        let mut part = |build: &dyn Fn(&mut Mesh)| {
            let start = mesh.mark();
            build(mesh);
            mesh.since(start)
        };
        Self {
            body: part(&|m| body(m, look, &colors)),
            head: part(&|m| head(m, look, &colors)),
            upper_arm: part(&|m| m.capsule(vec3(0.0, -0.01, 0.0), vec3(0.0, -UPPER_ARM, 0.0), 0.064, colors.sleeve)),
            lower_arm: part(&|m| {
                let cuff = if look.outfit == "apron" || look.outfit == "stripes" { colors.skin } else { colors.sleeve };
                m.capsule(Vec3::ZERO, vec3(0.0, -0.115, 0.0), 0.056, cuff);
                if matches!(look.outfit.as_str(), "suit" | "suit_open" | "blazer" | "shirt_tie") {
                    m.cylinder(vec3(0.0, -0.125, 0.0), 0.057, 0.025, hex(0xf6f6f2));
                }
                m.ball(vec3(0.0, -0.185, 0.0), vec3(0.058, 0.062, 0.058), colors.skin);
            }),
            thigh: part(&|m| m.capsule(vec3(0.0, -0.02, 0.0), vec3(0.0, -THIGH, 0.0), 0.082, colors.bottom)),
            shin: part(&|m| {
                let leg = if matches!(look.outfit.as_str(), "dress" | "skirt_cardigan") { colors.skin } else { colors.bottom };
                m.capsule(Vec3::ZERO, vec3(0.0, -0.19, 0.0), 0.067, leg);
                let shoe = if look.extras.iter().any(|e| e == "brown_shoes") {
                    hex(0x6b4528)
                } else if look.outfit == "skirt_cardigan" {
                    parse_color(&look.top).shade(0.8)
                } else {
                    hex(0x282424)
                };
                m.round_box(vec3(0.0, -0.258, 0.04), vec3(0.13, 0.088, 0.22), 0.04, shoe);
            }),
            scale: vec3(look.width, look.height, look.width),
        }
    }

    pub fn place(&self, pos: Vec2, yaw: f32, pose: &Pose, prop: Option<Range<u32>>, out: &mut Vec<Draw>) -> Vec3 {
        let root = Mat4::from_translation(vec3(pos.x, 0.0, pos.y)) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(self.scale);
        let hips = root * Mat4::from_translation(vec3(0.0, HIP + pose.lift, 0.0));
        let body = hips
            * Mat4::from_rotation_y(pose.twist)
            * Mat4::from_rotation_z(pose.sway)
            * Mat4::from_rotation_x(pose.lean);
        // Slightly larger chibi-style head proportions matching Claude-Office/docs/images
        let head = body
            * Mat4::from_translation(vec3(0.0, NECK, 0.0))
            * Mat4::from_rotation_y(pose.turn)
            * Mat4::from_rotation_z(pose.tilt)
            * Mat4::from_rotation_x(pose.nod)
            * Mat4::from_scale(Vec3::splat(1.16));
        out.push((self.body.clone(), body));
        out.push((self.head.clone(), head));
        for (side, arm) in [(1.0, &pose.left), (-1.0, &pose.right)] {
            let (upper, lower) = arm_matrices(body, side, arm);
            out.push((self.upper_arm.clone(), upper));
            out.push((self.lower_arm.clone(), lower));
            if let (true, Some(range)) = (side < 0.0, &prop) {
                out.push((range.clone(), lower * Mat4::from_translation(vec3(0.0, -0.2, 0.0))));
            }
        }
        for (side, leg) in [(1.0, &pose.left_leg), (-1.0, &pose.right_leg)] {
            let (thigh, shin) = leg_matrices(hips, side, leg);
            out.push((self.thigh.clone(), thigh));
            out.push((self.shin.clone(), shin));
        }
        head.transform_point3(vec3(0.0, 0.62, 0.0))
    }
}

fn arm_matrices(body: Mat4, side: f32, arm: &Arm) -> (Mat4, Mat4) {
    let upper = body
        * Mat4::from_translation(vec3(side * 0.205, SHOULDER, 0.0))
        * Mat4::from_rotation_x(-arm.forward)
        * Mat4::from_rotation_z(side * arm.out);
    let lower = upper * Mat4::from_translation(vec3(0.0, -UPPER_ARM, 0.0)) * Mat4::from_rotation_x(-arm.elbow);
    (upper, lower)
}

fn leg_matrices(hips: Mat4, side: f32, leg: &Leg) -> (Mat4, Mat4) {
    let thigh = hips * Mat4::from_translation(vec3(side * 0.092, 0.0, 0.0)) * Mat4::from_rotation_x(-leg.forward);
    let shin = thigh * Mat4::from_translation(vec3(0.0, -THIGH, 0.0)) * Mat4::from_rotation_x(leg.knee);
    (thigh, shin)
}

struct Colors {
    skin: Paint,
    hair: Paint,
    top: Paint,
    accent: Paint,
    bottom: Paint,
    sleeve: Paint,
    shirt: Paint,
}

impl Colors {
    fn new(look: &Look) -> Self {
        let top = parse_color(&look.top);
        let accent = parse_color(&look.accent);
        let sleeve = if matches!(look.outfit.as_str(), "vest" | "stripes") {
            accent
        } else {
            top
        };
        let sleeve = if look.outfit == "vest" { hex(0xf3efe6) } else { sleeve };
        let shirt = if look.outfit == "suit" {
            // Subtle warm/yellow shirt for Dwight, crisp white/pale blue for others
            if look.accent.eq_ignore_ascii_case("#8b5a2b") { hex(0xe8c448) } else { hex(0xf4f5f8) }
        } else if look.outfit == "suit_open" {
            hex(0x23252c)
        } else {
            hex(0xfaf8f2)
        };
        Self {
            skin: parse_color(&look.skin),
            hair: parse_color(&look.hair),
            top,
            accent,
            bottom: parse_color(&look.bottom),
            sleeve,
            shirt,
        }
    }
}

fn body(m: &mut Mesh, look: &Look, c: &Colors) {
    let flat = Mat4::from_scale(vec3(1.0, 1.0, 0.82));
    let torso = [(0.0, -0.06), (0.155, -0.05), (0.2, 0.03), (0.195, 0.2), (0.19, 0.33), (0.135, 0.42), (0.055, 0.46), (0.0, 0.46)];
    m.within(flat, |m| {
        m.ball(vec3(0.0, -0.01, 0.0), vec3(0.19, 0.12, 0.19), c.bottom);
        m.lathe(Vec3::ZERO, &torso, 20, true, c.top);
    });
    m.cylinder(vec3(0.0, 0.41, 0.0), 0.066, 0.095, c.skin);
    let button = |m: &mut Mesh, y: f32, paint: Paint| m.ball(vec3(0.0, y, 0.16), Vec3::splat(0.014), paint);

    match look.outfit.as_str() {
        "suit" => {
            // Shirt V-front
            m.round_box(vec3(0.0, 0.29, 0.146), vec3(0.115, 0.26, 0.032), 0.012, c.shirt);
            // Tie
            m.round_box(vec3(0.0, 0.26, 0.165), vec3(0.048, 0.22, 0.018), 0.008, c.accent);
            m.ball(vec3(0.0, 0.37, 0.168), vec3(0.028, 0.024, 0.018), c.accent.shade(0.85));
            // Jacket lapels
            for side in [-1.0, 1.0] {
                m.within(Mat4::from_translation(vec3(side * 0.072, 0.29, 0.156)) * Mat4::from_rotation_z(side * -0.26), |m| {
                    m.round_box(Vec3::ZERO, vec3(0.056, 0.25, 0.032), 0.012, c.top.shade(0.82));
                });
            }
            // Suit button & belt
            button(m, 0.11, c.top.shade(0.65));
            m.round_box(vec3(0.0, 0.01, 0.0), vec3(0.39, 0.036, 0.32), 0.016, hex(0x2d2420));
            m.round_box(vec3(0.0, 0.01, 0.162), vec3(0.042, 0.038, 0.02), 0.006, hex(0xc7aa5a));
        }
        "suit_open" => {
            // Open-collar dark shirt (Robert California look)
            m.round_box(vec3(0.0, 0.28, 0.146), vec3(0.115, 0.28, 0.032), 0.012, c.accent);
            m.round_box(vec3(0.0, 0.39, 0.135), vec3(0.052, 0.08, 0.02), 0.008, c.skin);
            for side in [-1.0, 1.0] {
                m.within(Mat4::from_translation(vec3(side * 0.072, 0.29, 0.156)) * Mat4::from_rotation_z(side * -0.26), |m| {
                    m.round_box(Vec3::ZERO, vec3(0.056, 0.25, 0.032), 0.012, c.top.shade(0.8));
                });
            }
            m.round_box(vec3(0.0, 0.01, 0.0), vec3(0.39, 0.036, 0.32), 0.016, hex(0x232024));
            m.round_box(vec3(0.0, 0.01, 0.162), vec3(0.046, 0.038, 0.02), 0.006, hex(0xc9b46e));
        }
        "blazer" => {
            m.round_box(vec3(0.0, 0.27, 0.145), vec3(0.115, 0.24, 0.03), 0.012, c.accent);
            for side in [-1.0, 1.0] {
                m.within(Mat4::from_translation(vec3(side * 0.072, 0.29, 0.154)) * Mat4::from_rotation_z(side * -0.28), |m| {
                    m.round_box(Vec3::ZERO, vec3(0.056, 0.24, 0.03), 0.012, c.top.shade(0.82));
                });
            }
            button(m, 0.1, c.accent);
        }
        "skirt_cardigan" => {
            // Cardigan over inner blouse + pencil skirt (Pam, Angela, Kelly)
            m.round_box(vec3(0.0, 0.24, 0.146), vec3(0.12, 0.34, 0.032), 0.012, c.accent);
            m.round_box(vec3(0.0, 0.395, 0.12), vec3(0.16, 0.05, 0.06), 0.018, c.accent);
            for y in [0.09, 0.17, 0.25] {
                m.ball(vec3(0.066, y, 0.165), Vec3::splat(0.013), hex(0xe8c456));
            }
            m.lathe(Vec3::ZERO, &[(0.0, -0.22), (0.23, -0.22), (0.235, -0.06), (0.205, 0.04), (0.0, 0.04)], 20, true, c.bottom);
        }
        "dress" => {
            m.lathe(Vec3::ZERO, &[(0.0, -0.22), (0.265, -0.22), (0.25, -0.12), (0.2, 0.06), (0.0, 0.06)], 20, true, c.top);
            m.round_box(vec3(0.0, 0.07, 0.0), vec3(0.39, 0.045, 0.32), 0.02, c.accent);
        }
        "apron" => {
            m.round_box(vec3(0.0, 0.13, 0.145), vec3(0.27, 0.36, 0.045), 0.02, c.accent);
            m.round_box(vec3(0.0, 0.06, 0.172), vec3(0.16, 0.09, 0.015), 0.006, c.accent.shade(0.82));
            for side in [-1.0, 1.0] {
                m.capsule(vec3(side * 0.11, 0.3, 0.13), vec3(side * 0.09, 0.43, 0.03), 0.016, c.accent.shade(0.82));
            }
        }
        "hoodie" => {
            m.round_box(vec3(0.0, 0.07, 0.148), vec3(0.2, 0.1, 0.035), 0.015, c.top.shade(0.85));
            m.ball(vec3(0.0, 0.42, -0.07), vec3(0.14, 0.08, 0.1), c.top.shade(0.88));
            for side in [-1.0, 1.0] {
                m.capsule(vec3(side * 0.035, 0.39, 0.12), vec3(side * 0.04, 0.27, 0.158), 0.009, c.accent);
            }
        }
        "cardigan" => {
            m.round_box(vec3(0.0, 0.22, 0.145), vec3(0.095, 0.36, 0.032), 0.012, hex(0xf6f1e6));
            [0.06, 0.15, 0.24].into_iter().for_each(|y| m.ball(vec3(0.064, y, 0.162), Vec3::splat(0.013), c.accent));
        }
        "shirt_tie" => {
            m.round_box(vec3(0.0, 0.388, 0.118), vec3(0.155, 0.052, 0.06), 0.02, c.top.shade(1.06));
            m.round_box(vec3(0.0, 0.24, 0.164), vec3(0.052, 0.25, 0.022), 0.01, c.accent);
            m.ball(vec3(0.0, 0.365, 0.168), vec3(0.028, 0.024, 0.018), c.accent.shade(0.85));
            if look.extras.iter().any(|e| e == "tie_bar") {
                m.block(vec3(0.0, 0.22, 0.178), vec3(0.058, 0.014, 0.008), hex(0xe8c456));
            }
            m.round_box(vec3(0.0, 0.01, 0.0), vec3(0.39, 0.038, 0.32), 0.016, hex(0x3a2a20));
            m.round_box(vec3(0.0, 0.01, 0.162), vec3(0.044, 0.04, 0.02), 0.006, hex(0xc7aa5a));
        }
        "vest" => {
            m.round_box(vec3(0.0, 0.33, 0.14), vec3(0.095, 0.12, 0.03), 0.012, hex(0xf3efe6));
            [0.05, 0.13, 0.21].into_iter().for_each(|y| button(m, y, c.accent));
        }
        "stripes" => {
            for x in [-0.12, -0.04, 0.04, 0.12] {
                m.round_box(vec3(x, 0.17, 0.15 - x.abs() * 0.25), vec3(0.035, 0.33, 0.025), 0.01, c.accent);
            }
        }
        "scarf" => {
            m.lathe(vec3(0.0, 0.385, 0.0), &[(0.07, 0.0), (0.125, 0.01), (0.13, 0.05), (0.075, 0.08)], 16, true, c.accent);
            m.round_box(vec3(0.06, 0.26, 0.15), vec3(0.075, 0.25, 0.035), 0.015, c.accent);
        }
        _ => {}
    }

    for extra in &look.extras {
        match extra.as_str() {
            "whistle" => {
                m.capsule(vec3(-0.05, 0.42, 0.08), vec3(0.0, 0.27, 0.168), 0.007, hex(0xd14b3d));
                m.round_box(vec3(0.0, 0.25, 0.178), vec3(0.05, 0.035, 0.03), 0.012, hex(0xf0c23c));
            }
            "lanyard" => {
                for side in [-1.0, 1.0] {
                    m.capsule(vec3(side * 0.07, 0.41, 0.08), vec3(0.0, 0.2, 0.168), 0.008, c.accent);
                }
                m.round_box(vec3(0.0, 0.16, 0.174), vec3(0.07, 0.09, 0.012), 0.004, hex(0xffffff));
            }
            "necklace" => {
                for step in -2i32..=2 {
                    let t = step as f32 * 0.03;
                    m.ball(vec3(t, 0.365 - (2 - step.abs()) as f32 * 0.01, 0.165), Vec3::splat(0.011), hex(0xf0c552));
                }
            }
            "bowtie" => {
                for side in [-1.0, 1.0] {
                    m.ball(vec3(side * 0.035, 0.4, 0.12), vec3(0.036, 0.026, 0.02), c.accent);
                }
            }
            "striped_tie" => {
                for y in [0.18, 0.25, 0.32] {
                    m.block(vec3(0.0, y, 0.176), vec3(0.048, 0.016, 0.006), hex(0x1e355c));
                }
            }
            _ => {}
        }
    }
}

fn head(m: &mut Mesh, look: &Look, c: &Colors) {
    m.ball(vec3(0.0, 0.225, 0.0), vec3(0.214, 0.224, 0.202), c.skin);
    m.ball(vec3(0.0, 0.198, 0.2), vec3(0.028, 0.025, 0.028), c.skin.shade(0.93));
    for side in [-1.0, 1.0] {
        m.ball(vec3(side * 0.078, 0.244, 0.182), vec3(0.022, 0.031, 0.015), hex(0x231d1f));
        m.ball(vec3(side * 0.085, 0.256, 0.195), Vec3::splat(0.0065), hex(0xffffff).glow(0.65));
        m.ball(vec3(side * 0.125, 0.178, 0.152), vec3(0.03, 0.019, 0.013), hex(0xe38a7c));
        m.ball(vec3(side * 0.212, 0.222, 0.0), vec3(0.028, 0.044, 0.036), c.skin.shade(0.95));
        m.within(Mat4::from_translation(vec3(side * 0.078, 0.3, 0.18)) * Mat4::from_rotation_z(side * -0.1), |m| {
            m.round_box(Vec3::ZERO, vec3(0.062, 0.015, 0.018), 0.006, c.hair.shade(0.75));
        });
    }
    m.round_box(vec3(0.0, 0.132, 0.179), vec3(0.062, 0.013, 0.014), 0.006, hex(0x9a4d45));
    hair(m, &look.hair_style, c);
    for extra in &look.extras {
        match extra.as_str() {
            "glasses" => {
                for side in [-1.0, 1.0] {
                    // Rectangular classic Dwight-style frames
                    m.round_box(vec3(side * 0.079, 0.244, 0.208), vec3(0.105, 0.012, 0.012), 0.003, hex(0x2c2a30));
                    m.round_box(vec3(side * 0.079, 0.208, 0.208), vec3(0.105, 0.01, 0.012), 0.003, hex(0x2c2a30));
                    m.round_box(vec3(side * 0.128, 0.226, 0.208), vec3(0.012, 0.048, 0.012), 0.003, hex(0x2c2a30));
                    m.round_box(vec3(side * 0.03, 0.226, 0.208), vec3(0.012, 0.048, 0.012), 0.003, hex(0x2c2a30));
                    m.round_box(vec3(side * 0.176, 0.242, 0.108), vec3(0.01, 0.012, 0.205), 0.004, hex(0x2c2a30));
                }
                m.round_box(vec3(0.0, 0.242, 0.212), vec3(0.055, 0.011, 0.011), 0.004, hex(0x2c2a30));
            }
            "beard" => {
                m.ball(vec3(0.0, 0.092, 0.075), vec3(0.165, 0.115, 0.13), c.hair);
                m.ball(vec3(0.0, 0.16, 0.192), vec3(0.07, 0.022, 0.025), c.hair.shade(0.92));
            }
            "moustache" => {
                for side in [-1.0, 1.0] {
                    m.ball(vec3(side * 0.042, 0.164, 0.198), vec3(0.048, 0.022, 0.02), c.hair.shade(0.68));
                    m.ball(vec3(side * 0.086, 0.172, 0.183), vec3(0.016, 0.02, 0.014), c.hair.shade(0.68));
                }
            }
            "headset" => {
                for step in 0..10 {
                    let angle = |s: i32| (s as f32 / 10.0) * std::f32::consts::PI;
                    let point = |a: f32| vec3(a.cos() * 0.238, 0.25 + a.sin() * 0.255, 0.0);
                    m.capsule(point(angle(step)), point(angle(step + 1)), 0.014, hex(0x34343c));
                }
                m.ball(vec3(-0.232, 0.225, 0.0), vec3(0.03, 0.05, 0.05), hex(0x34343c));
                m.ball(vec3(0.232, 0.225, 0.0), vec3(0.03, 0.05, 0.05), hex(0x34343c));
                m.capsule(vec3(0.225, 0.19, 0.03), vec3(0.09, 0.11, 0.2), 0.009, hex(0x34343c));
                m.ball(vec3(0.085, 0.108, 0.205), Vec3::splat(0.02), hex(0xd85a4a));
            }
            "earrings" => {
                for side in [-1.0, 1.0] {
                    m.ball(vec3(side * 0.224, 0.165, 0.005), Vec3::splat(0.02), hex(0xf0c552));
                }
            }
            _ => {}
        }
    }
}

fn hair(m: &mut Mesh, style: &str, c: &Colors) {
    let h = c.hair;
    let cap = |m: &mut Mesh| {
        m.ball(vec3(0.0, 0.305, -0.035), vec3(0.228, 0.195, 0.21), h);
        m.ball(vec3(0.0, 0.205, -0.085), vec3(0.205, 0.168, 0.15), h);
    };
    match style {
        "slick" => {
            // Michael Scott / Robert California slicked-back look
            m.ball(vec3(0.0, 0.315, -0.045), vec3(0.224, 0.185, 0.215), h);
            m.ball(vec3(0.0, 0.215, -0.09), vec3(0.208, 0.165, 0.15), h);
            m.ball(vec3(0.0, 0.425, 0.02), vec3(0.18, 0.065, 0.15), h.shade(1.06));
            for side in [-1.0, 1.0] {
                m.ball(vec3(side * 0.198, 0.27, -0.02), vec3(0.034, 0.11, 0.12), h);
            }
        }
        "parted" => {
            // Dwight center-parted hair
            cap(m);
            for side in [-1.0, 1.0] {
                m.ball(vec3(side * 0.1, 0.39, 0.115), vec3(0.115, 0.07, 0.09), h);
                m.ball(vec3(side * 0.18, 0.29, 0.04), vec3(0.052, 0.11, 0.1), h);
            }
        }
        "messy" => {
            // Jim slightly tousled hair
            cap(m);
            for (x, y, z, r) in [
                (-0.1, 0.41, 0.12, 0.08),
                (0.02, 0.43, 0.11, 0.09),
                (0.12, 0.4, 0.1, 0.075),
                (-0.14, 0.35, -0.08, 0.08),
                (0.14, 0.35, -0.08, 0.08),
            ] {
                m.ball(vec3(x, y, z), Vec3::splat(r), h);
            }
        }
        "receding" => {
            // Kevin, Stanley, Creed side fringe + bare crown hugging the skull cleanly
            for side in [-1.0, 1.0] {
                m.ball(vec3(side * 0.168, 0.235, -0.045), vec3(0.056, 0.088, 0.145), h);
            }
            m.ball(vec3(0.0, 0.215, -0.085), vec3(0.205, 0.125, 0.14), h);
        }
        "bun" => {
            cap(m);
            m.ball(vec3(0.0, 0.33, -0.23), vec3(0.09, 0.085, 0.09), h);
            m.ball(vec3(0.0, 0.405, 0.095), vec3(0.16, 0.06, 0.09), h);
        }
        "bob" => {
            cap(m);
            m.ball(vec3(0.0, 0.4, 0.12), vec3(0.17, 0.055, 0.09), h);
            for side in [-1.0, 1.0] {
                m.ball(vec3(side * 0.19, 0.2, 0.0), vec3(0.065, 0.16, 0.12), h);
            }
        }
        "long" => {
            cap(m);
            m.ball(vec3(-0.07, 0.4, 0.11), vec3(0.15, 0.055, 0.09), h);
            m.ball(vec3(0.0, 0.07, -0.13), vec3(0.2, 0.26, 0.09), h);
            for side in [-1.0, 1.0] {
                m.ball(vec3(side * 0.195, 0.13, -0.02), vec3(0.05, 0.22, 0.09), h);
            }
        }
        "braid" => {
            cap(m);
            m.ball(vec3(0.07, 0.4, 0.115), vec3(0.14, 0.05, 0.08), h);
            for step in 0..5 {
                let step = step as f32;
                m.ball(vec3(0.16 + step * 0.008, 0.11 - step * 0.065, -0.06 + step * 0.03), Vec3::splat(0.055 - step * 0.004), h);
            }
            m.ball(vec3(0.195, -0.2, 0.07), Vec3::splat(0.03), c.accent);
        }
        "ponytail" => {
            cap(m);
            m.ball(vec3(0.0, 0.41, 0.1), vec3(0.16, 0.055, 0.09), h);
            m.ball(vec3(0.0, 0.29, -0.23), Vec3::splat(0.05), c.accent);
            m.capsule(vec3(0.0, 0.25, -0.26), vec3(0.0, 0.06, -0.29), 0.068, h);
        }
        "spiky" => {
            cap(m);
            for (x, z, lean) in [(-0.13, 0.06, 0.5), (0.0, 0.1, 0.0), (0.13, 0.06, -0.5), (-0.08, -0.08, 0.35), (0.08, -0.08, -0.35), (0.0, -0.16, 0.0)] {
                m.within(Mat4::from_translation(vec3(x, 0.43, z)) * Mat4::from_rotation_z(lean) * Mat4::from_rotation_x(0.3), |m| {
                    m.lathe(Vec3::ZERO, &[(0.075, -0.04), (0.055, 0.05), (0.0, 0.14)], 8, true, h);
                });
            }
        }
        "sidepart" => {
            cap(m);
            m.ball(vec3(0.06, 0.425, 0.08), vec3(0.17, 0.07, 0.13), h);
            m.ball(vec3(-0.12, 0.4, 0.07), vec3(0.08, 0.05, 0.1), h);
        }
        "curly" => {
            cap(m);
            for step in 0..14 {
                let angle = step as f32 * 2.4;
                let height = 0.34 + 0.16 * (step as f32 / 13.0);
                let radius = 0.2 - 0.14 * (step as f32 / 13.0);
                m.ball(vec3(angle.cos() * radius, height, angle.sin() * radius - 0.01), Vec3::splat(0.075), h);
            }
        }
        "beanie" => {
            m.ball(vec3(0.0, 0.2, -0.07), vec3(0.215, 0.17, 0.16), h);
            let knit = hex(0x9c4038);
            m.lathe(vec3(0.0, 0.3, -0.01), &[(0.222, 0.0), (0.238, 0.02), (0.238, 0.07), (0.22, 0.09), (0.2, 0.17), (0.12, 0.25), (0.0, 0.28)], 20, true, knit);
            m.ball(vec3(0.0, 0.6, -0.01), Vec3::splat(0.05), hex(0xf1e6d0));
        }
        "tufts" => {
            for side in [-1.0, 1.0] {
                m.ball(vec3(side * 0.2, 0.28, -0.03), vec3(0.06, 0.085, 0.11), h);
                m.ball(vec3(side * 0.225, 0.32, -0.06), vec3(0.05, 0.06, 0.06), h);
            }
            m.ball(vec3(0.0, 0.22, -0.11), vec3(0.19, 0.13, 0.12), h);
        }
        "bald" => {
            m.ball(vec3(0.0, 0.2, -0.06), vec3(0.22, 0.09, 0.165), h);
        }
        _ => {
            cap(m);
            m.ball(vec3(0.0, 0.41, 0.085), vec3(0.16, 0.06, 0.1), h);
        }
    }
}

pub fn build_prop(m: &mut Mesh, prop: Prop) -> Range<u32> {
    let start = m.mark();
    match prop {
        Prop::None => {}
        Prop::Mug => m.within(Mat4::from_rotation_x(1.9), |m| {
            m.cylinder(vec3(0.0, -0.05, 0.05), 0.048, 0.105, hex(0xffffff));
            m.cylinder(vec3(0.0, 0.05, 0.05), 0.038, 0.006, hex(0x523420));
            m.block(vec3(0.0, 0.005, 0.099), vec3(0.055, 0.036, 0.006), hex(0x284b8c));
            m.round_box(vec3(0.05, 0.0, 0.05), vec3(0.025, 0.06, 0.018), 0.006, hex(0xffffff));
        }),
        Prop::Paper => m.within(Mat4::from_rotation_x(0.35), |m| {
            m.round_box(vec3(0.09, -0.07, 0.0), vec3(0.23, 0.17, 0.008), 0.002, hex(0xfffdf4));
            m.block(vec3(0.09, -0.04, 0.006), vec3(0.15, 0.012, 0.004), hex(0x8fa3b5));
            m.block(vec3(0.07, -0.075, 0.006), vec3(0.11, 0.012, 0.004), hex(0x8fa3b5));
        }),
        Prop::Phone => m.round_box(vec3(0.0, 0.0, 0.05), vec3(0.055, 0.19, 0.04), 0.018, hex(0x34343c)),
        Prop::Can => m.within(Mat4::from_rotation_x(1.5), |m| {
            m.cylinder(vec3(0.0, -0.15, 0.05), 0.08, 0.15, hex(0x58a08c));
            m.capsule(vec3(0.0, -0.1, 0.1), vec3(0.0, -0.01, 0.27), 0.018, hex(0x58a08c));
            m.capsule(vec3(0.0, 0.0, -0.02), vec3(0.0, 0.0, 0.1), 0.012, hex(0x3f7a6a));
        }),
        Prop::Cards => {
            for (index, color) in [0x8eb868, 0xffffff, 0xf0c23c].into_iter().enumerate() {
                let angle = (index as f32 - 1.0) * 0.35;
                m.within(Mat4::from_rotation_z(angle), |m| {
                    m.round_box(vec3(0.0, -0.08, index as f32 * 0.006), vec3(0.07, 0.11, 0.005), 0.002, hex(color));
                });
            }
        }
        Prop::Paddle => {
            m.capsule(vec3(0.0, 0.0, 0.0), vec3(0.0, -0.06, 0.0), 0.014, hex(0xc79a62));
            m.ball(vec3(0.0, -0.14, 0.0), vec3(0.08, 0.09, 0.014), hex(0xc8453b));
        }
        Prop::Box => m.within(Mat4::from_rotation_x(1.5), |m| {
            m.round_box(vec3(0.2, 0.06, 0.08), vec3(0.42, 0.26, 0.3), 0.015, hex(0xf6f6f2));
            m.block(vec3(0.2, 0.191, 0.08), vec3(0.07, 0.004, 0.3), hex(0x284b8c));
            m.block(vec3(0.2, 0.06, 0.233), vec3(0.24, 0.1, 0.006), hex(0x284b8c));
        }),
        Prop::Dundie => m.within(Mat4::from_rotation_x(1.5), |m| {
            m.round_box(vec3(0.0, -0.14, 0.04), vec3(0.09, 0.045, 0.09), 0.008, hex(0x5a3a22));
            m.cylinder(vec3(0.0, -0.115, 0.04), 0.025, 0.12, hex(0xf0c552).glow(0.3));
            m.ball(vec3(0.0, 0.03, 0.04), Vec3::splat(0.032), hex(0xf0c552).glow(0.35));
        }),
        Prop::Jello => m.within(Mat4::from_rotation_x(1.5), |m| {
            m.lathe(vec3(0.0, -0.08, 0.04), &[(0.11, 0.0), (0.09, 0.08), (0.0, 0.1)], 14, true, hex(0xf5c83c).glow(0.25));
            m.round_box(vec3(0.0, -0.04, 0.04), vec3(0.09, 0.03, 0.035), 0.005, hex(0x3a3d46));
        }),
        Prop::Pretzel => m.within(Mat4::from_rotation_x(0.8), |m| {
            for side in [-1.0, 1.0] {
                m.ball(vec3(side * 0.045, -0.04, 0.04), vec3(0.048, 0.055, 0.024), hex(0xa86428));
            }
            m.ball(vec3(0.0, -0.085, 0.04), vec3(0.06, 0.026, 0.024), hex(0xa86428));
        }),
        Prop::Chili => m.within(Mat4::from_rotation_x(1.5), |m| {
            m.cylinder(vec3(0.0, -0.14, 0.06), 0.14, 0.16, hex(0x3a3f46));
            m.cylinder(vec3(0.0, 0.012, 0.06), 0.125, 0.014, hex(0xa63a24));
            m.capsule(vec3(-0.14, -0.04, 0.06), vec3(-0.18, -0.04, 0.06), 0.016, hex(0x23252a));
            m.capsule(vec3(0.14, -0.04, 0.06), vec3(0.18, -0.04, 0.06), 0.016, hex(0x23252a));
        }),
        Prop::Cat => m.within(Mat4::from_rotation_x(1.5), |m| {
            let fur = hex(0xdfe2e6);
            m.ball(vec3(0.0, -0.06, 0.05), vec3(0.085, 0.07, 0.11), fur);
            m.ball(vec3(0.0, -0.01, 0.14), Vec3::splat(0.055), fur);
            for side in [-1.0, 1.0] {
                m.ball(vec3(side * 0.032, 0.04, 0.14), vec3(0.018, 0.025, 0.012), fur);
            }
            m.capsule(vec3(0.0, -0.04, -0.05), vec3(0.0, 0.04, -0.09), 0.016, fur);
        }),
        Prop::Candle => m.within(Mat4::from_rotation_x(1.5), |m| {
            m.cylinder(vec3(0.0, -0.09, 0.04), 0.048, 0.11, hex(0xf6eee0));
            m.ball(vec3(0.0, 0.04, 0.04), vec3(0.014, 0.028, 0.014), hex(0xffb83c).glow(1.0));
        }),
    }
    m.since(start)
}
