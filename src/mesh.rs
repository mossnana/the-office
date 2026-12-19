use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3};
use std::f32::consts::{FRAC_PI_4, TAU};
use std::ops::Range;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [i8; 4],
    pub color: [u8; 4],
}

#[derive(Clone, Copy)]
pub struct Paint {
    pub rgb: [u8; 3],
    pub alpha: u8,
    pub glow: f32,
}

pub fn hex(value: u32) -> Paint {
    Paint { rgb: [(value >> 16) as u8, (value >> 8) as u8, value as u8], alpha: 255, glow: 0.0 }
}

pub fn parse_color(value: &str) -> Paint {
    hex(u32::from_str_radix(value.trim_start_matches('#'), 16).unwrap_or(0x888888))
}

impl Paint {
    pub fn glow(self, glow: f32) -> Self {
        Self { glow, ..self }
    }

    pub fn alpha(self, alpha: u8) -> Self {
        Self { alpha, ..self }
    }

    pub fn shade(self, factor: f32) -> Self {
        Self { rgb: self.rgb.map(|c| (c as f32 * factor).clamp(0.0, 255.0) as u8), ..self }
    }
}

#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    transform: Vec<Mat4>,
}

impl Mesh {
    pub fn mark(&self) -> u32 {
        self.indices.len() as u32
    }

    pub fn since(&self, start: u32) -> Range<u32> {
        start..self.mark()
    }

    pub fn within(&mut self, transform: Mat4, build: impl FnOnce(&mut Self)) {
        let combined = self.current() * transform;
        self.transform.push(combined);
        build(self);
        self.transform.pop();
    }

    pub fn at(&mut self, pos: Vec3, yaw: f32, build: impl FnOnce(&mut Self)) {
        self.within(Mat4::from_translation(pos) * Mat4::from_rotation_y(yaw), build);
    }

    fn current(&self) -> Mat4 {
        self.transform.last().copied().unwrap_or(Mat4::IDENTITY)
    }

    fn vertex(&mut self, matrix: &Mat4, normal_matrix: &Mat3, pos: Vec3, normal: Vec3, paint: Paint) -> u32 {
        let n = (*normal_matrix * normal).normalize_or_zero() * 127.0;
        self.vertices.push(Vertex {
            pos: matrix.transform_point3(pos).to_array(),
            normal: [n.x as i8, n.y as i8, n.z as i8, (paint.glow.clamp(0.0, 1.0) * 127.0) as i8],
            color: [paint.rgb[0], paint.rgb[1], paint.rgb[2], paint.alpha],
        });
        self.vertices.len() as u32 - 1
    }

    fn matrices(&self) -> (Mat4, Mat3) {
        let matrix = self.current();
        (matrix, Mat3::from_mat4(matrix).inverse().transpose())
    }

    fn grid(&mut self, columns: u32, rows: u32, paint: Paint, point: impl Fn(u32, u32) -> (Vec3, Vec3)) {
        let (matrix, normals) = self.matrices();
        let base = self.vertices.len() as u32;
        for row in 0..rows {
            for column in 0..columns {
                let (pos, normal) = point(column, row);
                self.vertex(&matrix, &normals, pos, normal, paint);
            }
        }
        for row in 0..rows - 1 {
            for column in 0..columns - 1 {
                let a = base + row * columns + column;
                let (b, c, d) = (a + 1, a + columns, a + columns + 1);
                self.indices.extend_from_slice(&[a, b, d, a, d, c]);
            }
        }
    }

    pub fn round_box(&mut self, center: Vec3, size: Vec3, radius: f32, paint: Paint) {
        let half = size * 0.5;
        let radius = radius.min(half.min_element());
        let inner = half - Vec3::splat(radius);
        let steps: u32 = if radius < 0.001 { 0 } else if radius < 0.03 { 1 } else { 2 };
        let side = 2 * (steps + 1);
        let slope = move |index: u32| {
            if steps == 0 {
                return (if index == 0 { -1.0 } else { 1.0 }, 0.0);
            }
            if index <= steps {
                (-1.0, (-FRAC_PI_4 * (1.0 - index as f32 / steps as f32)).tan())
            } else {
                (1.0, (FRAC_PI_4 * (index - steps - 1) as f32 / steps as f32).tan())
            }
        };
        for (u, v, w) in [
            (Vec3::Z, Vec3::Y, Vec3::NEG_X),
            (Vec3::NEG_Z, Vec3::Y, Vec3::X),
            (Vec3::X, Vec3::Z, Vec3::NEG_Y),
            (Vec3::X, Vec3::NEG_Z, Vec3::Y),
            (Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z),
            (Vec3::X, Vec3::Y, Vec3::Z),
        ] {
            self.grid(side, side, paint, |column, row| {
                let (sign_u, tan_u) = slope(column);
                let (sign_v, tan_v) = slope(row);
                let normal = (w + u * tan_u + v * tan_v).normalize();
                let corner = (w + u * sign_u + v * sign_v) * inner;
                (center + corner + normal * radius, normal)
            });
        }
    }

    pub fn block(&mut self, center: Vec3, size: Vec3, paint: Paint) {
        self.round_box(center, size, 0.0, paint);
    }

    pub fn ball(&mut self, center: Vec3, radii: Vec3, paint: Paint) {
        let detail = if radii.max_element() < 0.05 { 8 } else { 16 };
        self.grid(detail + 1, detail / 2 + 1, paint, |column, row| {
            let around = column as f32 / detail as f32 * TAU;
            let down = row as f32 / (detail / 2) as f32 * std::f32::consts::PI;
            let unit = Vec3::new(around.cos() * down.sin(), down.cos(), around.sin() * down.sin());
            (center + unit * radii, (unit / radii).normalize())
        });
    }

    pub fn lathe(&mut self, base: Vec3, profile: &[(f32, f32)], segments: u32, smooth: bool, paint: Paint) {
        let slope = |a: (f32, f32), b: (f32, f32)| Vec3::new(b.1 - a.1, a.0 - b.0, 0.0).normalize_or_zero();
        for index in 0..profile.len() - 1 {
            let (low, high) = (profile[index], profile[index + 1]);
            let flat = slope(low, high);
            let before = if smooth && index > 0 { slope(profile[index - 1], low) } else { flat };
            let after = if smooth && index + 2 < profile.len() { slope(high, profile[index + 2]) } else { flat };
            let normals = [(flat + after).normalize_or_zero(), (flat + before).normalize_or_zero()];
            self.grid(segments + 1, 2, paint, |column, row| {
                let around = column as f32 / segments as f32 * TAU;
                let (radius, height) = if row == 0 { high } else { low };
                let normal = normals[row as usize];
                let direction = Vec3::new(around.cos(), 0.0, around.sin());
                (base + direction * radius + Vec3::Y * height, direction * normal.x + Vec3::Y * normal.y)
            });
        }
    }

    pub fn cylinder(&mut self, base: Vec3, radius: f32, height: f32, paint: Paint) {
        let bevel = (radius * 0.18).min(height * 0.25);
        let profile = [(0.0, 0.0), (radius, 0.0), (radius, height - bevel), (radius - bevel, height), (0.0, height)];
        self.lathe(base, &profile, if radius < 0.06 { 8 } else if radius < 1.0 { 20 } else { 72 }, false, paint);
    }

    pub fn capsule(&mut self, from: Vec3, to: Vec3, radius: f32, paint: Paint) {
        let axis = to - from;
        let length = axis.length();
        let rotation = glam::Quat::from_rotation_arc(Vec3::Y, axis.normalize_or(Vec3::Y));
        let mut profile = Vec::with_capacity(10);
        for step in 0..=4 {
            let angle = step as f32 / 4.0 * std::f32::consts::FRAC_PI_2;
            profile.push((radius * angle.sin(), -radius * angle.cos()));
        }
        for step in 0..=4 {
            let angle = step as f32 / 4.0 * std::f32::consts::FRAC_PI_2;
            profile.push((radius * angle.cos(), length + radius * angle.sin()));
        }
        self.within(Mat4::from_rotation_translation(rotation, from), |m| {
            m.lathe(Vec3::ZERO, &profile, 12, true, paint);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces_point_outwards(mesh: &Mesh) -> bool {
        mesh.indices.chunks(3).all(|t| {
            let p = [0, 1, 2].map(|i| Vec3::from(mesh.vertices[t[i] as usize].pos));
            let face = (p[1] - p[0]).cross(p[2] - p[0]);
            face.length() < 1e-7 || face.dot(p[0] + p[1] + p[2]) > 0.0
        })
    }

    #[test]
    fn shapes_have_outward_winding() {
        let mut shapes = [Mesh::default(), Mesh::default(), Mesh::default()];
        shapes[0].round_box(Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0), 0.1, hex(0));
        shapes[1].ball(Vec3::ZERO, Vec3::ONE, hex(0));
        shapes[2].cylinder(Vec3::new(0.0, -0.5, 0.0), 0.5, 1.0, hex(0));
        assert_eq!(shapes.each_ref().map(faces_point_outwards), [true; 3]);
    }
}
