// OBJ+MTL loader (Blender export) with named parts for simple skeletal-style posing.
use crate::gfx::{vtx, EMIS};
use macroquad::models::Vertex;
use macroquad::prelude::*;
use std::collections::HashMap;

#[derive(Clone)]
struct Tri {
    p: [Vec3; 3],
    n: Vec3,
    col: Color,
    emis: bool,
}

#[derive(Clone)]
struct Part {
    tris: Vec<Tri>,
    pivot: Vec3,
    tip: Vec3, // bottom centre (hand / foot)
    slot: Slot,
}

#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Body,
    Head,
    ArmL,
    ArmR,
    LegL,
    LegR,
    Weapon,
}

pub struct Model {
    parts: Vec<Part>,
    pub hip: f32,
    pub height: f32,
}

/// Rotations of each limb (model space, Y up, forward -Z). Positive X-rotation swings a limb forward.
#[derive(Clone, Copy)]
pub struct Pose {
    pub arm_l: Quat,
    pub arm_r: Quat,
    pub leg_l: Quat,
    pub leg_r: Quat,
    pub head: Quat,
    pub body: Quat, // upper body around the hips
    pub spin: Quat, // whole model around its centre (rolls, falls)
    pub spin_about_feet: bool,
}

impl Default for Pose {
    fn default() -> Self {
        Pose {
            arm_l: Quat::IDENTITY,
            arm_r: Quat::IDENTITY,
            leg_l: Quat::IDENTITY,
            leg_r: Quat::IDENTITY,
            head: Quat::IDENTITY,
            body: Quat::IDENTITY,
            spin: Quat::IDENTITY,
            spin_about_feet: false,
        }
    }
}

pub fn rx(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
pub fn ry(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}
pub fn rz(a: f32) -> Quat {
    Quat::from_rotation_z(a)
}

impl Model {
    pub fn load(obj: &str, mtl: &str) -> Model {
        let mut cols: HashMap<&str, (Color, bool)> = HashMap::new();
        let mut cur = "";
        for l in mtl.lines() {
            let p: Vec<&str> = l.split_whitespace().collect();
            match p.first() {
                Some(&"newmtl") if p.len() > 1 => cur = p[1],
                Some(&"Kd") if p.len() > 3 => {
                    let f = |i: usize| p[i].parse::<f32>().unwrap_or(1.0);
                    let emis = cur.starts_with("ember") || cur.starts_with("eye") || cur.starts_with("glow");
                    // slight lift: Blender colours read a bit dark under the fogged lighting
                    let g = |x: f32| x.max(0.0).powf(1.0 / 1.25);
                    cols.insert(cur, (Color::new(g(f(1)), g(f(2)), g(f(3)), 1.0), emis));
                }
                _ => {}
            }
        }
        let mut vs: Vec<Vec3> = vec![];
        let mut groups: Vec<(String, Vec<Tri>)> = vec![("body".into(), vec![])];
        let mut col = (WHITE, false);
        for l in obj.lines() {
            let p: Vec<&str> = l.split_whitespace().collect();
            match p.first() {
                Some(&"v") if p.len() > 3 => vs.push(vec3(
                    p[1].parse().unwrap_or(0.),
                    p[2].parse().unwrap_or(0.),
                    p[3].parse().unwrap_or(0.),
                )),
                Some(&"o") | Some(&"g") if p.len() > 1 => groups.push((p[1].to_string(), vec![])),
                Some(&"usemtl") if p.len() > 1 => col = *cols.get(p[1]).unwrap_or(&(WHITE, false)),
                Some(&"f") => {
                    let idx: Vec<usize> = p[1..]
                        .iter()
                        .filter_map(|s| s.split('/').next()?.parse::<i64>().ok())
                        .map(|i| if i < 0 { (vs.len() as i64 + i) as usize } else { (i - 1) as usize })
                        .collect();
                    if idx.len() < 3 || idx.iter().any(|&i| i >= vs.len()) {
                        continue;
                    }
                    for i in 1..idx.len() - 1 {
                        let t = [vs[idx[0]], vs[idx[i]], vs[idx[i + 1]]];
                        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                        groups.last_mut().unwrap().1.push(Tri { p: t, n, col: col.0, emis: col.1 });
                    }
                }
                _ => {}
            }
        }
        let mut parts = vec![];
        let (mut hip, mut height) = (0.0f32, 0.0f32);
        for (name, tris) in groups.into_iter().filter(|g| !g.1.is_empty()) {
            let n = name.to_lowercase();
            let slot = if n.starts_with("arm_l") {
                Slot::ArmL
            } else if n.starts_with("arm_r") {
                Slot::ArmR
            } else if n.starts_with("leg_l") {
                Slot::LegL
            } else if n.starts_with("leg_r") {
                Slot::LegR
            } else if n.starts_with("head") {
                Slot::Head
            } else if n.starts_with("weapon") {
                Slot::Weapon
            } else {
                Slot::Body
            };
            let mut mn = Vec3::splat(f32::MAX);
            let mut mx = Vec3::splat(f32::MIN);
            for t in &tris {
                for v in t.p {
                    mn = mn.min(v);
                    mx = mx.max(v);
                }
            }
            let c = (mn + mx) * 0.5;
            let pivot = match slot {
                Slot::Head => vec3(c.x, mn.y, c.z),
                _ => vec3(c.x, mx.y, c.z),
            };
            if matches!(slot, Slot::LegL | Slot::LegR) {
                hip = hip.max(mx.y);
            }
            height = height.max(mx.y);
            parts.push(Part { tris, pivot, tip: vec3(c.x, mn.y, c.z), slot });
        }
        // the weapon swings with the right arm
        if let Some(ar) = parts.iter().find(|p| p.slot == Slot::ArmR).map(|p| p.pivot) {
            for p in parts.iter_mut().filter(|p| p.slot == Slot::Weapon) {
                p.pivot = ar;
            }
        }
        if hip == 0.0 {
            hip = height * 0.5;
        }
        Model { parts, hip, height }
    }

    fn part_mat(&self, part: &Part, pose: &Pose) -> Mat4 {
        let about = |q: Quat, p: Vec3| Mat4::from_translation(p) * Mat4::from_quat(q) * Mat4::from_translation(-p);
        let local = match part.slot {
            Slot::ArmL => pose.arm_l,
            Slot::ArmR | Slot::Weapon => pose.arm_r,
            Slot::LegL => pose.leg_l,
            Slot::LegR => pose.leg_r,
            Slot::Head => pose.head,
            Slot::Body => Quat::IDENTITY,
        };
        let mut m = about(local, part.pivot);
        if !matches!(part.slot, Slot::LegL | Slot::LegR) {
            m = about(pose.body, vec3(0., self.hip, 0.)) * m;
        }
        let sc = if pose.spin_about_feet { Vec3::ZERO } else { vec3(0., self.height * 0.5, 0.) };
        about(pose.spin, sc) * m
    }

    /// Append the posed, transformed model. `m` maps model space to world.
    pub fn emit(&self, out: &mut Vec<Vertex>, m: Mat4, pose: Option<&Pose>, tint: Option<Color>, flag: f32) {
        let def = Pose::default();
        let pose = pose.unwrap_or(&def);
        for part in &self.parts {
            let pm = m * self.part_mat(part, pose);
            for t in &part.tris {
                let n = pm.transform_vector3(t.n).normalize_or_zero();
                let (c, f) = match tint {
                    Some(tc) => (Color::new(tc.r, tc.g, tc.b, tc.a), if tc.a < 0.99 { EMIS } else { flag }),
                    None => (t.col, if t.emis { EMIS } else { flag }),
                };
                let f = if tint.map_or(false, |t| t.r > 0.98 && t.g > 0.98) { EMIS } else { f };
                for v in t.p {
                    out.push(vtx(pm.transform_point3(v), c, n, f));
                }
            }
        }
    }

    /// Append only the arms (and the weapon slot): first-person view model.
    pub fn emit_arms(&self, out: &mut Vec<Vertex>, m: Mat4, pose: &Pose, flag: f32, shade: f32) {
        for part in self.parts.iter().filter(|p| matches!(p.slot, Slot::ArmL | Slot::ArmR | Slot::Weapon)) {
            let pm = m * self.part_mat(part, pose);
            for t in &part.tris {
                let n = pm.transform_vector3(t.n).normalize_or_zero();
                let f = if t.emis { EMIS } else { flag };
                let c = if t.emis { t.col } else { Color::new(t.col.r * shade, t.col.g * shade, t.col.b * shade, t.col.a) };
                for v in t.p {
                    out.push(vtx(pm.transform_point3(v), c, n, f));
                }
            }
        }
    }

    /// World transform of the right (or left) hand: matrix you can attach an item to.
    pub fn hand(&self, m: Mat4, pose: &Pose, right: bool) -> Mat4 {
        let slot = if right { Slot::ArmR } else { Slot::ArmL };
        if let Some(p) = self.parts.iter().find(|p| p.slot == slot) {
            let pm = m * self.part_mat(p, pose);
            let q = match slot {
                Slot::ArmR => pose.arm_r,
                _ => pose.arm_l,
            };
            let rot = pose.spin * pose.body * q;
            let at = pm.transform_point3(p.tip);
            let (s, r, _) = m.to_scale_rotation_translation();
            Mat4::from_scale_rotation_translation(s, r * rot, at)
        } else {
            m
        }
    }

}

pub fn xf(pos: Vec3, yaw: f32, scale: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(Vec3::splat(scale), ry(yaw), pos)
}

