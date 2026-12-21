// Minimal OBJ+MTL loader (Blender export) with flat per-face lighting.
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;
use std::collections::HashMap;

pub struct Model {
    tris: Vec<([Vec3; 3], Vec3, Color)>,
}

const LIGHT: Vec3 = Vec3::new(0.45, 0.85, 0.3);

impl Model {
    pub fn load(obj: &str, mtl: &str) -> Model {
        let mut cols: HashMap<&str, Color> = HashMap::new();
        let mut cur = "";
        for l in mtl.lines() {
            let p: Vec<&str> = l.split_whitespace().collect();
            match p.first() {
                Some(&"newmtl") => cur = p[1],
                Some(&"Kd") => {
                    let f = |i: usize| p[i].parse::<f32>().unwrap_or(1.0);
                    cols.insert(cur, Color::new(f(1), f(2), f(3), 1.0));
                }
                _ => {}
            }
        }
        let mut vs: Vec<Vec3> = vec![];
        let mut tris = vec![];
        let mut col = WHITE;
        for l in obj.lines() {
            let p: Vec<&str> = l.split_whitespace().collect();
            match p.first() {
                Some(&"v") => vs.push(vec3(p[1].parse().unwrap(), p[2].parse().unwrap(), p[3].parse().unwrap())),
                Some(&"usemtl") => col = *cols.get(p[1]).unwrap_or(&WHITE),
                Some(&"f") => {
                    let idx: Vec<usize> = p[1..].iter()
                        .map(|s| s.split('/').next().unwrap().parse::<usize>().unwrap() - 1).collect();
                    for i in 1..idx.len() - 1 {
                        let t = [vs[idx[0]], vs[idx[i]], vs[idx[i + 1]]];
                        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                        tris.push((t, n, col));
                    }
                }
                _ => {}
            }
        }
        Model { tris }
    }

    /// yaw: rotation around Y; model forward is -Z.
    pub fn draw(&self, pos: Vec3, yaw: f32, scale: f32, tint: Option<Color>) {
        let (s, c) = yaw.sin_cos();
        let rot = |v: Vec3| vec3(v.x * c + v.z * s, v.y, -v.x * s + v.z * c);
        let l = LIGHT.normalize();
        let mut vertices = Vec::with_capacity(self.tris.len() * 3);
        let mut indices = Vec::with_capacity(self.tris.len() * 3);
        for (t, n, col) in &self.tris {
            let k = 0.42 + 0.68 * rot(*n).dot(l).max(0.0);
            let base = tint.unwrap_or(*col);
            let cc = Color::new((base.r * k).min(1.), (base.g * k).min(1.), (base.b * k).min(1.), base.a);
            for v in t {
                let w = rot(*v) * scale + pos;
                indices.push(vertices.len() as u16);
                vertices.push(Vertex::new(w.x, w.y, w.z, 0., 0., cc));
            }
        }
        draw_mesh(&Mesh { vertices, indices, texture: None });
    }
}

/// Flat disc on the ground (telegraphs, glows).
pub fn disc(center: Vec3, r: f32, col: Color) {
    let n = 28;
    let mut vertices = vec![Vertex::new(center.x, center.y, center.z, 0., 0., col)];
    let mut indices = vec![];
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        vertices.push(Vertex::new(center.x + a.cos() * r, center.y, center.z + a.sin() * r, 0., 0., col));
        if i > 0 { indices.extend_from_slice(&[0, i as u16, i as u16 + 1]); }
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}
