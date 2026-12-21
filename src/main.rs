// Ashen Vow - original 3D soulslike for phones (Rust + macroquad, models made in Blender)
use macroquad::models::Vertex;
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod audio;
mod game;
mod gfx;
mod level;
mod model;
mod save;

use audio::Audio;
use game::*;
use gfx::*;
use level::{FoeKind, Models, Prop, AREAS, CELL, MS};
use model::{rx, ry, rz, xf, Model, Pose};

macro_rules! mdl {
    ($n:literal) => {
        Model::load(include_str!(concat!("../assets/", $n, ".obj")), include_str!(concat!("../assets/", $n, ".mtl")))
    };
}

struct Chars {
    knight: Model,
    sword: Model,
    husk: Model,
    archer: Model,
    brute: Model,
    warden: Model,
    abbot: Model,
    king: Model,
}

impl Chars {
    fn of(&self, k: FoeKind) -> &Model {
        match k {
            FoeKind::Husk => &self.husk,
            FoeKind::Archer => &self.archer,
            FoeKind::Brute => &self.brute,
            FoeKind::Warden => &self.warden,
            FoeKind::Abbot => &self.abbot,
            FoeKind::King => &self.king,
        }
    }
}

fn conf() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: macroquad::miniquad::conf::Conf {
            window_title: "Ashen Vow".into(),
            high_dpi: true,
            sample_count: 1,
            window_width: 1280,
            window_height: 720,
            ..Default::default()
        },
        draw_call_vertex_capacity: 30000,
        draw_call_index_capacity: 30000,
        ..Default::default()
    }
}

fn ease(k: f32) -> f32 {
    let k = k.clamp(0., 1.);
    k * k * (3. - 2. * k)
}
fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
fn p3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}
fn yaw_of(d: Vec2) -> f32 {
    (-d.x).atan2(-d.y)
}

const EYE: f32 = 50.; // first-person eye height (world units, 30 = 1 m)
const VIEW_KEY: &str = "ashen_vow_view";

fn load_fp_pref() -> bool {
    quad_storage::STORAGE.lock().ok().and_then(|s| s.get(VIEW_KEY)).map_or(true, |v| v != "top")
}
fn store_fp_pref(fp: bool) {
    if let Ok(mut s) = quad_storage::STORAGE.lock() {
        s.set(VIEW_KEY, if fp { "fp" } else { "top" });
    }
}
/// Forward direction (world xz) for a camera yaw; yaw 0 looks along -Z (north on the map).
fn yaw_dir(yaw: f32) -> Vec2 {
    vec2(yaw.sin(), -yaw.cos())
}
fn dir_yaw(d: Vec2) -> f32 {
    d.x.atan2(-d.y)
}
fn wrap_angle(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
/// Yaw that looks down the longest open line from `p` (used when the player (re)appears).
fn open_yaw(lv: &level::Level, p: Vec2) -> f32 {
    let mut best = (0f32, 0f32);
    for k in 0..16 {
        let a = k as f32 * TAU / 16.;
        let d = yaw_dir(a);
        let mut free = 0.;
        while free < 640. && lv.at(p + d * (free + 20.)) != b'#' {
            free += 20.;
        }
        if free > best.1 + 1. {
            best = (a, free);
        }
    }
    best.0
}

/// Arm pose for the first-person view model (knight's arms seen from the eyes).
fn fp_pose(p: &Player, clock: f32) -> Pose {
    let mut pose = Pose::default();
    let sway = (p.walk).sin() * p.moving.min(1.);
    let idle = (clock * 1.8).sin();
    // guard: sword arm forward and raised, shield hand low and out of the way
    pose.arm_r = rx(1.3 + 0.03 * idle + 0.06 * sway) * rz(0.1);
    pose.arm_l = rx(0.35 - 0.05 * sway) * rz(-0.25);
    let k = if p.dur > 0. { (p.t / p.dur).clamp(0., 1.) } else { 0. };
    match p.act {
        // slashes turn the shoulders (around the hips, i.e. under the eyes) so the arm keeps its size on screen
        Act::Light(0) => {
            let e = ease(k * 1.6);
            pose.arm_r = rx(1.45) * ry(SLASH_ROLL);
            pose.body = ry(lerp(-0.7, 0.9, e)) * rx(0.1);
        }
        Act::Light(1) => {
            let e = ease(k * 1.6);
            pose.arm_r = rx(1.35) * ry(-SLASH_ROLL);
            pose.body = ry(lerp(0.9, -0.7, e)) * rx(0.1);
        }
        Act::Light(_) => {
            let e = ease(k * 1.8);
            pose.arm_r = rx(lerp(2.4, 1.0, e));
            pose.body = rx(lerp(-0.1, 0.2, e));
        }
        Act::Heavy => {
            if k < 0.52 {
                let e = ease(k / 0.52);
                pose.arm_r = rx(lerp(1.3, 2.7, e));
            } else {
                let e = ease((k - 0.52) / 0.2);
                pose.arm_r = rx(lerp(2.7, 1.0, e));
                pose.body = rx(0.2 * e);
            }
        }
        Act::Roll => {
            pose.arm_r = rx(0.5);
            pose.arm_l = rx(0.4);
        }
        Act::Heal => {
            let e = ease((k * 3.).min(1.)) - ease(((k - 0.75) * 4.).max(0.));
            pose.arm_l = rx(lerp(0.35, 1.3, e)) * rz(lerp(-0.25, 0.1, e));
            pose.arm_r = rx(0.6);
        }
        Act::Stagger => {
            pose.arm_r = rx(0.4);
            pose.arm_l = rx(0.1);
        }
        Act::None => {}
    }
    pose
}

const SLASH_ROLL: f32 = 1.2;

fn walk_pose(pose: &mut Pose, phase: f32, amt: f32) {
    let s = phase.sin() * amt;
    pose.leg_l = rx(s * 0.65);
    pose.leg_r = rx(-s * 0.65);
    pose.arm_l = rx(-s * 0.5);
    pose.arm_r = rx(s * 0.5);
}

fn player_pose(p: &Player, clock: f32, dead_t: Option<f32>) -> Pose {
    let mut pose = Pose::default();
    walk_pose(&mut pose, p.walk, p.moving.min(1.));
    if p.moving < 0.1 {
        let b = (clock * 2.2).sin();
        pose.arm_l = rx(0.08 * b);
        pose.arm_r = rx(0.15 - 0.06 * b) * rz(0.1);
    }
    let k = if p.dur > 0. { (p.t / p.dur).clamp(0., 1.) } else { 0. };
    match p.act {
        Act::Light(0) => {
            let e = ease(k * 1.6);
            pose.arm_r = ry(lerp(-1.4, 1.3, e)) * rx(1.45);
            pose.body = ry(lerp(-0.45, 0.45, e));
            pose.arm_l = rx(0.4);
        }
        Act::Light(1) => {
            let e = ease(k * 1.6);
            pose.arm_r = ry(lerp(1.3, -1.4, e)) * rx(1.35);
            pose.body = ry(lerp(0.45, -0.45, e));
            pose.arm_l = rx(0.4);
        }
        Act::Light(_) => {
            let e = ease(k * 1.8);
            pose.arm_r = rx(lerp(0.6, 1.65, e));
            pose.body = rx(lerp(-0.1, 0.25, e));
            pose.leg_l = rx(0.5 * e);
            pose.leg_r = rx(-0.4 * e);
        }
        Act::Heavy => {
            if k < 0.52 {
                let e = ease(k / 0.52);
                pose.arm_r = rx(lerp(0.3, 2.9, e));
                pose.arm_l = rx(lerp(0.3, 2.6, e));
                pose.body = rx(lerp(0., -0.2, e));
            } else {
                let e = ease((k - 0.52) / 0.2);
                pose.arm_r = rx(lerp(2.9, 0.7, e));
                pose.arm_l = rx(lerp(2.6, 0.6, e));
                pose.body = rx(lerp(-0.2, 0.4, e));
                pose.leg_l = rx(0.5);
                pose.leg_r = rx(-0.3);
            }
        }
        Act::Roll => {
            pose.spin = rx(-k * TAU);
            pose.leg_l = rx(1.3);
            pose.leg_r = rx(1.1);
            pose.arm_l = rx(1.2);
            pose.arm_r = rx(1.0);
            pose.body = rx(0.5);
        }
        Act::Heal => {
            pose.arm_l = rx(2.0) * rz(-0.3);
            pose.head = rx(-0.2);
        }
        Act::Stagger => {
            pose.body = rx(-0.4);
            pose.arm_l = rx(-0.5);
            pose.arm_r = rx(-0.4);
        }
        Act::None => {}
    }
    if let Some(t) = dead_t {
        pose = Pose::default();
        pose.spin_about_feet = true;
        pose.spin = rx(FRAC_PI_2 * ease(t * 2.0));
        pose.arm_l = rx(-0.6);
        pose.arm_r = rx(-0.8);
    }
    pose
}

fn foe_pose(f: &Foe, clock: f32) -> Pose {
    let mut pose = Pose::default();
    let walking = f.st == 1 || (f.st == 0 && f.walk > 0.);
    walk_pose(&mut pose, f.walk, if walking { 1. } else { 0. });
    let w = (f.tt * 3.0).min(1.0);
    let sway = (clock * 1.7 + f.home.x).sin();
    match f.kind {
        FoeKind::Husk => {
            pose.head = rx(0.25 + 0.1 * sway);
            if f.st == 0 || f.st == 1 {
                pose.arm_l = pose.arm_l * rx(0.6);
                pose.arm_r = pose.arm_r * rx(0.6);
            }
        }
        FoeKind::Archer => {
            if f.st == 1 {
                pose.arm_l = rx(0.4);
            }
        }
        _ => {}
    }
    match f.st {
        2 => match (f.kind, f.atk) {
            (FoeKind::Archer, 0) => {
                pose.arm_l = rx(1.57) * ry(0.1);
                pose.arm_r = rx(1.45) * ry(-0.3 * w);
                pose.body = ry(0.3 * w);
            }
            (FoeKind::Abbot, _) => {
                pose.arm_r = rx(lerp(0.3, 2.6, ease(w)));
                pose.arm_l = rx(lerp(0., 1.8, ease(w))) * rz(-0.4);
                pose.head = rx(-0.3 * w);
            }
            (FoeKind::King, 0) | (FoeKind::Brute, 1) => {
                pose.arm_r = ry(-1.3 * ease(w)) * rx(1.2);
                pose.body = ry(-0.5 * ease(w));
            }
            (FoeKind::King, 1) | (FoeKind::Warden, 1) => {
                pose.body = rx(0.5 * ease(w));
                pose.leg_l = rx(0.7 * w);
                pose.leg_r = rx(0.7 * w);
                pose.arm_l = rx(-0.8 * w);
                pose.arm_r = rx(-0.8 * w);
            }
            (FoeKind::King, _) => {
                pose.arm_r = rx(lerp(0.3, 3.0, ease(w)));
                pose.arm_l = rx(lerp(0.0, 2.8, ease(w)));
            }
            _ => {
                pose.arm_r = rx(lerp(0.2, 2.7, ease(w)));
                pose.arm_l = rx(lerp(0.2, 2.5, ease(w)));
                pose.body = rx(-0.25 * ease(w));
            }
        },
        3 => match (f.kind, f.atk) {
            (FoeKind::Archer, 0) => {
                pose.arm_l = rx(1.57);
                pose.arm_r = rx(1.2) * ry(-0.6);
            }
            (FoeKind::King, 0) => {
                let ph = (f.tt / 0.37).fract();
                let dir = if f.hits % 2 == 1 { 1. } else { -1. };
                pose.arm_r = ry(dir * lerp(-1.3, 1.3, ease(ph * 2.))) * rx(1.3);
                pose.body = ry(dir * lerp(-0.4, 0.4, ease(ph * 2.)));
            }
            (FoeKind::King, 1) | (FoeKind::Warden, 1) => {
                pose.body = rx(0.55);
                pose.arm_r = rx(-0.7);
                pose.arm_l = rx(-0.7);
                if f.kind == FoeKind::King {
                    pose.arm_r = rx(2.6);
                    pose.arm_l = rx(2.4);
                    if f.hop < 0.3 {
                        pose.arm_r = rx(0.8);
                        pose.arm_l = rx(0.7);
                    }
                }
            }
            _ => {
                pose.arm_r = rx(0.8);
                pose.arm_l = rx(0.8);
                pose.body = rx(0.35);
            }
        },
        4 => {
            pose.arm_r = rx(0.5);
            pose.arm_l = rx(0.45);
            pose.body = rx(0.15);
        }
        5 => {
            pose.body = rx(-0.45);
            pose.head = rx(-0.4);
            pose.arm_l = rx(-0.4) * rz(-0.5);
            pose.arm_r = rx(-0.4) * rz(0.5);
        }
        _ => {}
    }
    if f.dead {
        pose = Pose::default();
        pose.spin_about_feet = true;
        pose.spin = rx(FRAC_PI_2 * ease(f.death_t * 1.8));
        pose.arm_l = rx(-0.8);
        pose.arm_r = rx(-0.8);
    }
    pose
}

struct Btn {
    pos: Vec2,
    r: f32,
}

struct Layout {
    atk: Btn,
    heavy: Btn,
    roll: Btn,
    heal: Btn,
    lock: Btn,
    act: Btn,
    pause: Btn,
    b: f32,
}

fn layout(sw: f32, sh: f32) -> Layout {
    let b = sw.min(sh) * 0.09;
    Layout {
        atk: Btn { pos: vec2(sw - b * 1.45, sh - b * 1.45), r: b * 1.05 },
        roll: Btn { pos: vec2(sw - b * 3.75, sh - b * 1.0), r: b * 0.78 },
        heavy: Btn { pos: vec2(sw - b * 1.05, sh - b * 3.75), r: b * 0.78 },
        heal: Btn { pos: vec2(sw - b * 3.3, sh - b * 3.3), r: b * 0.7 },
        lock: Btn { pos: vec2(sw - b * 5.7, sh - b * 0.85), r: b * 0.6 },
        act: Btn { pos: vec2(sw - b * 5.4, sh - b * 2.9), r: b * 0.8 },
        pause: Btn { pos: vec2(sw - b * 0.75, b * 0.75), r: b * 0.5 },
        b,
    }
}

struct Touch {
    stick: Option<(u64, Vec2, Vec2)>,
    seen: Vec<u64>,
}

struct Ui {
    font: Option<Font>,
}

impl Ui {
    fn text(&self, s: &str, x: f32, y: f32, size: f32, col: Color) {
        draw_text_ex(s, x, y, TextParams { font: self.font.as_ref(), font_size: size.max(1.) as u16, color: col, ..Default::default() });
    }
    fn measure(&self, s: &str, size: f32) -> TextDimensions {
        measure_text(s, self.font.as_ref(), size.max(1.) as u16, 1.0)
    }
    fn centered(&self, s: &str, cx: f32, y: f32, size: f32, col: Color) {
        let d = self.measure(s, size);
        // soft shadow for legibility over 3D
        self.text(s, cx - d.width / 2. + size * 0.05, y + size * 0.05, size, Color::new(0., 0., 0., col.a * 0.7));
        self.text(s, cx - d.width / 2., y, size, col);
    }
    fn button(&self, r: Rect, label: &str, size: f32, hot: bool) {
        draw_rectangle(r.x, r.y, r.w, r.h, if hot { Color::new(0.55, 0.28, 0.08, 0.9) } else { Color::new(0.08, 0.06, 0.06, 0.85) });
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2., Color::new(0.9, 0.6, 0.3, 0.8));
        let d = self.measure(label, size);
        self.text(label, r.x + (r.w - d.width) / 2., r.y + r.h / 2. + d.offset_y / 2.4, size, Color::new(0.96, 0.88, 0.72, 1.));
    }
}

fn tapped(taps: &[Vec2], r: Rect) -> bool {
    taps.iter().any(|t| r.contains(*t))
}

fn bar(x: f32, y: f32, w: f32, h: f32, f: f32, ghost: f32, col: Color) {
    draw_rectangle(x - 2., y - 2., w + 4., h + 4., Color::new(0., 0., 0., 0.65));
    draw_rectangle(x, y, w * ghost.clamp(0., 1.), h, Color::new(0.9, 0.8, 0.6, 0.35));
    draw_rectangle(x, y, w * f.clamp(0., 1.), h, col);
    draw_rectangle(x, y, w * f.clamp(0., 1.), h * 0.35, Color::new(1., 1., 1., 0.15));
    draw_rectangle_lines(x - 2., y - 2., w + 4., h + 4., 1.5, Color::new(0.85, 0.7, 0.45, 0.5));
}

#[macroquad::main(conf)]
async fn main() {
    simulate_mouse_with_touch(false);
    let models = Models {
        wall: mdl!("wall"),
        shrine: mdl!("shrine"),
        props: vec![
            (Prop::Pillar, mdl!("pillar")),
            (Prop::PillarBroken, mdl!("pillar_broken")),
            (Prop::Tree, mdl!("tree")),
            (Prop::Grave, mdl!("grave")),
            (Prop::Brazier, mdl!("brazier")),
            (Prop::Crate, mdl!("crate")),
            (Prop::Rocks, mdl!("rocks")),
            (Prop::Statue, mdl!("statue")),
            (Prop::Bones, mdl!("bones")),
            (Prop::Banner, mdl!("banner")),
            (Prop::Lantern, mdl!("lantern")),
        ],
    };
    let chars = Chars {
        knight: mdl!("knight"),
        sword: mdl!("sword"),
        husk: mdl!("husk"),
        archer: mdl!("archer"),
        brute: mdl!("brute"),
        warden: mdl!("warden"),
        abbot: mdl!("abbot"),
        king: mdl!("king"),
    };
    let title_tex = Texture2D::from_file_with_format(include_bytes!("../assets/title.png"), Some(ImageFormat::Png));
    title_tex.set_filter(FilterMode::Linear);
    let ui = Ui { font: load_ttf_font_from_bytes(include_bytes!("../assets/Cinzel.ttf")).ok() };
    let mat = world_material();
    let mut audio: Option<Audio> = Some(Audio::new().await);
    let mut g = Game::new(&models);
    let mut touch = Touch { stick: None, seen: vec![] };
    let mut cam_focus = g.p.pos;
    let mut hp_ghost = 1.0f32;
    let mut boss_ghost = 1.0f32;
    let mut paused = false;
    let mut dyn_v: Vec<Vertex> = Vec::with_capacity(60000);
    let mut fx_v: Vec<Vertex> = Vec::with_capacity(30000);
    let mut stat_sel: Option<u8> = None;
    // first-person view state
    let mut fp = load_fp_pref();
    let mut yaw = 0f32;
    let mut pitch = 0f32;
    let mut look_touch: Option<(u64, Vec2)> = None;
    let mut mouse_look: Option<Vec2> = None;
    let mut prev_mode = g.mode;
    let mut prev_pos = g.p.pos;
    let mut vm_v: Vec<Vertex> = Vec::with_capacity(4000);

    loop {
        let (sw, sh) = (screen_width(), screen_height());
        let dt = get_frame_time().min(1. / 20.);
        let lay = layout(sw, sh);
        let b = lay.b;

        // ---------- input ----------
        let mut inp = Input::default();
        let mut taps: Vec<Vec2> = vec![];
        let mut look_d = Vec2::ZERO; // look drag this frame, logical pixels
        if is_mouse_button_pressed(MouseButton::Left) {
            taps.push(mouse_position().into());
        }
        // touch positions arrive in physical pixels on high-dpi screens; UI works in logical pixels
        let dpi = screen_dpi_scale().max(1.0);
        let ts: Vec<macroquad::input::Touch> = touches()
            .into_iter()
            .map(|mut t| {
                t.position /= dpi;
                t
            })
            .collect();
        for t in &ts {
            let ended = matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
            if !touch.seen.contains(&t.id) {
                if !ended {
                    touch.seen.push(t.id);
                }
                let p = t.position;
                taps.push(p);
                if g.mode == Mode::Play && !paused {
                    let hit = |bt: &Btn, k: f32| p.distance(bt.pos) < bt.r * k;
                    if hit(&lay.pause, 1.3) {
                    } else if hit(&lay.atk, 1.25) {
                        inp.atk = true;
                    } else if hit(&lay.roll, 1.2) {
                        inp.roll = true;
                    } else if hit(&lay.heavy, 1.2) {
                        inp.heavy = true;
                    } else if hit(&lay.heal, 1.2) {
                        inp.heal = true;
                    } else if hit(&lay.lock, 1.25) {
                        inp.lock = true;
                    } else if g.near_shrine().is_some() && hit(&lay.act, 1.2) {
                        inp.act = true;
                    } else if p.x < sw * 0.5 && !ended {
                        touch.stick = Some((t.id, p, p));
                    } else if fp && !ended {
                        look_touch = Some((t.id, p));
                    }
                }
            } else if ended {
                touch.seen.retain(|&i| i != t.id);
                if touch.stick.map_or(false, |s| s.0 == t.id) {
                    touch.stick = None;
                }
                if look_touch.map_or(false, |l| l.0 == t.id) {
                    look_touch = None;
                }
            } else if let Some(l) = look_touch.as_mut().filter(|l| l.0 == t.id) {
                look_d += t.position - l.1;
                l.1 = t.position;
            } else if let Some(s) = touch.stick.as_mut() {
                if s.0 == t.id {
                    s.2 = t.position;
                    // floating stick: drag the origin along when pulled far
                    let d = s.2 - s.1;
                    if d.length() > b * 1.3 {
                        s.1 = s.2 - d.normalize() * b * 1.3;
                    }
                }
            }
        }
        if ts.is_empty() {
            touch.seen.clear();
            touch.stick = None;
            look_touch = None;
        }
        if let Some((_, o, c)) = touch.stick {
            let d = (c - o) / (b * 1.0);
            if d.length() > 0.18 {
                inp.mv = d;
            }
        }
        let mut kb = Vec2::ZERO;
        let arrows = !fp;
        if is_key_down(KeyCode::W) || arrows && is_key_down(KeyCode::Up) {
            kb.y -= 1.;
        }
        if is_key_down(KeyCode::S) || arrows && is_key_down(KeyCode::Down) {
            kb.y += 1.;
        }
        if is_key_down(KeyCode::A) || arrows && is_key_down(KeyCode::Left) {
            kb.x -= 1.;
        }
        if is_key_down(KeyCode::D) || arrows && is_key_down(KeyCode::Right) {
            kb.x += 1.;
        }
        let mut key_turn = Vec2::ZERO;
        if fp {
            key_turn.x = (is_key_down(KeyCode::Right) as i32 - is_key_down(KeyCode::Left) as i32) as f32;
            key_turn.y = (is_key_down(KeyCode::Down) as i32 - is_key_down(KeyCode::Up) as i32) as f32;
        }
        if kb != Vec2::ZERO {
            inp.mv = kb.normalize();
        }
        inp.mv = inp.mv.clamp_length_max(1.0);
        inp.atk |= is_key_pressed(KeyCode::J) || is_key_pressed(KeyCode::Space);
        inp.heavy |= is_key_pressed(KeyCode::I) || is_key_pressed(KeyCode::U);
        inp.roll |= is_key_pressed(KeyCode::K) || is_key_pressed(KeyCode::LeftShift);
        inp.heal |= is_key_pressed(KeyCode::L) || is_key_pressed(KeyCode::R);
        inp.lock |= is_key_pressed(KeyCode::Q) || is_key_pressed(KeyCode::Tab);
        inp.act |= is_key_pressed(KeyCode::E);
        // hidden test keys: 8 = jump to the boss gate, 9 = skip to the next area
        if g.mode == Mode::Play && is_key_pressed(KeyCode::Key8) {
            if let Some(d) = g.lv.doors.first() {
                g.p.pos = *d - vec2(70., 0.);
            }
        }
        if g.mode == Mode::Play && is_key_pressed(KeyCode::Key9) {
            g.save.bosses |= 1 << g.lv.idx;
            g.mode = Mode::Fade;
            g.mode_t = 0.;
        }
        if g.mode == Mode::Play && !paused {
            // mouse clicks on on-screen buttons (desktop testing)
            if is_mouse_button_pressed(MouseButton::Left) {
                let p: Vec2 = mouse_position().into();
                let hit = |bt: &Btn| p.distance(bt.pos) < bt.r * 1.2;
                inp.atk |= hit(&lay.atk);
                inp.roll |= hit(&lay.roll);
                inp.heavy |= hit(&lay.heavy);
                inp.heal |= hit(&lay.heal);
                inp.lock |= hit(&lay.lock);
                inp.act |= g.near_shrine().is_some() && hit(&lay.act);
                let on_btn = [&lay.atk, &lay.roll, &lay.heavy, &lay.heal, &lay.lock, &lay.pause, &lay.act].iter().any(|bt| hit(bt));
                if fp && !on_btn && p.x >= sw * 0.5 {
                    mouse_look = Some(p);
                }
            }
            if fp && is_mouse_button_pressed(MouseButton::Right) {
                mouse_look = Some(mouse_position().into());
            }
            if let Some(m) = mouse_look {
                let p: Vec2 = mouse_position().into();
                look_d += p - m;
                mouse_look = Some(p);
                if !is_mouse_button_down(MouseButton::Left) && !is_mouse_button_down(MouseButton::Right) {
                    mouse_look = None;
                }
            }
        } else {
            mouse_look = None;
        }
        // ---------- first-person look ----------
        if fp && g.mode == Mode::Play && !paused {
            let sens = 3.4 / sw.max(sh);
            yaw += look_d.x * sens + key_turn.x * 2.4 * dt;
            pitch = (pitch - look_d.y * sens * 0.8 - key_turn.y * 1.4 * dt).clamp(-1.05, 0.9);
            // lock-on steers the view toward the target
            if let Some(f) = g.p.lock.and_then(|i| g.foes.get(i)) {
                let d = f.pos - g.p.pos;
                let want = dir_yaw(d);
                yaw += wrap_angle(want - yaw) * (dt * 9.).min(1.);
                let h = chars.of(f.kind).height * MS * 0.55;
                let wp = ((h - EYE) / d.length().max(40.)).atan().clamp(-0.6, 0.5);
                pitch += (wp - pitch) * (dt * 6.).min(1.);
            }
            yaw = wrap_angle(yaw);
            let f2 = yaw_dir(yaw);
            let r2 = vec2(-f2.y, f2.x);
            inp.mv = r2 * inp.mv.x - f2 * inp.mv.y;
            inp.aim = f2;
        }
        let pause_rect = Rect::new(lay.pause.pos.x - lay.pause.r * 1.3, lay.pause.pos.y - lay.pause.r * 1.3, lay.pause.r * 2.6, lay.pause.r * 2.6);
        if g.mode == Mode::Play && (tapped(&taps, pause_rect) || is_key_pressed(KeyCode::Escape)) && !paused {
            paused = true;
            taps.clear();
        }

        // ---------- update ----------
        if !paused {
            g.update(&inp, dt, &models);
        }
        if g.mode == Mode::Play && (prev_mode != Mode::Play || g.p.pos.distance(prev_pos) > 120.) {
            // fresh spawn, respawn or teleport: look down the most open path
            yaw = open_yaw(&g.lv, g.p.pos);
            pitch = -0.05;
            cam_focus = g.p.pos;
        }
        prev_mode = g.mode;
        prev_pos = g.p.pos;
        if let Some(a) = audio.as_mut() {
            for (s, v) in g.sfx.drain(..) {
                a.play(s, v);
            }
            let m = match g.mode {
                Mode::Title | Mode::Victory => 1,
                _ if g.boss_fight => 2,
                _ => 1,
            };
            a.set_music(m);
        } else {
            g.sfx.clear();
        }

        // ---------- camera ----------
        let mut focus = g.p.pos;
        if let Some(i) = g.p.lock {
            if let Some(f) = g.foes.get(i) {
                focus = focus + (f.pos - focus) * 0.25;
            }
        }
        if g.mode == Mode::Title {
            focus = g.spawn_point() + vec2((g.clock * 0.15).sin() * 120., -40.);
        }
        cam_focus += (focus - cam_focus) * (dt * 6.).min(1.);
        let portrait = sh > sw;
        let zoom = if portrait { 1.0 + (sh / sw - 1.0) * 0.45 } else { 1.0 };
        let mut shake = Vec3::ZERO;
        if g.shake > 0. {
            let s = g.shake * g.shake * 14.;
            shake = vec3(rand::gen_range(-s, s), rand::gen_range(-s, s), rand::gen_range(-s, s));
        }
        let first = fp && g.mode != Mode::Title && g.mode != Mode::Victory;
        let (cam_pos, cam_tgt, cam_up, fovy, z_near, z_far);
        if first {
            cam_focus = g.p.pos;
            let p = &g.p;
            let k = if p.dur > 0. { (p.t / p.dur).clamp(0., 1.) } else { 0. };
            let mv = p.moving.min(1.);
            let mut eye = EYE - (p.walk * 2.).sin().abs() * 2.2 * mv;
            let mut side = p.walk.sin() * 1.1 * mv;
            let mut look_p = pitch;
            let mut tilt = 0.;
            match p.act {
                Act::Roll => {
                    let s = (k * PI).sin();
                    eye -= s * 24.;
                    look_p -= s * 0.35;
                }
                Act::Heavy => look_p -= if k > 0.5 { 0.12 * (1. - ((k - 0.5) * 3.).min(1.)) } else { -0.05 * k },
                Act::Light(n) => {
                    let s = (k * PI).sin();
                    tilt = s * if n == 0 { 0.05 } else if n == 1 { -0.05 } else { 0. };
                    look_p -= if n == 2 { s * 0.08 } else { 0. };
                }
                Act::Heal => eye -= 3.,
                Act::Stagger => {
                    look_p += (1. - k) * 0.15;
                    tilt = (1. - k) * 0.08;
                }
                Act::None => {}
            }
            if g.mode == Mode::Dead {
                let t = ease((g.mode_t * 1.4).min(1.));
                eye = lerp(EYE, 9., t);
                tilt = 1.25 * t;
                look_p = lerp(pitch, 0.25, t);
                side = 0.;
            }
            let dir = vec3(yaw.sin() * look_p.cos(), look_p.sin(), -yaw.cos() * look_p.cos());
            let r = dir.cross(Vec3::Y).normalize();
            cam_pos = p3(g.p.pos, eye) + r * side + shake * 0.35;
            cam_tgt = cam_pos + dir * 100.;
            cam_up = Quat::from_axis_angle(dir, -tilt) * Vec3::Y;
            let aspect = sw / sh;
            fovy = (2. * ((46f32).to_radians().tan() / aspect).atan()).clamp(52f32.to_radians(), 80f32.to_radians());
            z_near = 3.;
            z_far = 2000.;
        } else {
            cam_pos = p3(cam_focus, 0.) + vec3(0., 330., 245.) * zoom + shake;
            cam_tgt = p3(cam_focus, 18.) + shake;
            cam_up = Vec3::Y;
            fovy = 42f32.to_radians();
            z_near = 30.;
            z_far = 2600.;
        }
        let area = &AREAS[g.lv.idx];
        clear_background(area.clear);
        set_camera(&Camera3D { position: cam_pos, target: cam_tgt, up: cam_up, fovy, z_near, z_far, ..Default::default() });
        let fwd = (cam_tgt - cam_pos).normalize();
        let right = fwd.cross(cam_up).normalize();
        let up = right.cross(fwd).normalize();

        // lights: nearest static ones + dynamic
        let mut lights: Vec<Vec4> = vec![];
        let flick = |i: usize| 0.9 + 0.06 * (g.clock * 7. + i as f32 * 1.7).sin() + 0.04 * (g.clock * 13. + i as f32).sin();
        let mut stat: Vec<(f32, usize)> = g.lv.lights.iter().enumerate().map(|(i, l)| (vec2(l.x, l.z).distance(cam_focus), i)).collect();
        stat.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for (_, i) in stat.iter().take(7) {
            let l = g.lv.lights[*i];
            let shrine = g.lv.shrines.iter().any(|s| s.distance(vec2(l.x, l.z)) < 1.);
            lights.push(vec4(l.x, l.y, l.z, if shrine { 300. } else { 230. } * flick(*i)));
        }
        if g.p.act == Act::Heal {
            lights.push(vec4(g.p.pos.x, 40., g.p.pos.y, 160.));
        }
        if let Some(e) = g.exit_pos() {
            lights.push(vec4(e.x, 60., e.y, 320.));
        }
        for f in g.foes.iter().filter(|f| !f.dead && f.kind == FoeKind::Warden && g.boss_fight) {
            lights.push(vec4(f.pos.x, 70., f.pos.y, 200.));
        }
        for pr in g.projs.iter().filter(|p| p.orb).take(2) {
            lights.push(vec4(pr.pos.x, 30., pr.pos.y, 110.));
        }
        // a faint light that follows the player so they never stand in pitch black
        if first {
            lights.push(vec4(g.p.pos.x, 150., g.p.pos.y, 260.));
        } else {
            lights.push(vec4(g.p.pos.x, 120., g.p.pos.y + 60., 210.));
        }
        gl_use_material(&mat);
        // the wall cut-away is only for the top-down camera: park its centre far away in first person
        let cut = if first { vec3(1e6, 0., 1e6) } else { p3(g.p.pos, 0.) };
        set_frame_uniforms(&mat, &area.atmos, &lights, cam_pos, cut, g.clock);

        g.lv.draw_static(cam_focus);

        // ---------- dynamic geometry ----------
        dyn_v.clear();
        fx_v.clear();
        let clock = g.clock;
        // shrine flames
        for (i, s) in g.lv.shrines.iter().enumerate() {
            if s.distance(cam_focus) > 900. {
                continue;
            }
            disc(&mut fx_v, p3(*s, 0.6), 70. + 6. * (clock * 4. + i as f32).sin(), Color::new(1., 0.5, 0.1, 0.12));
            for k in 0..4 {
                let fl = (clock * 9. + k as f32 * 2.).sin();
                let c = if k == 0 { Color::new(1., 0.45, 0.08, 0.95) } else { Color::new(1., 0.75, 0.25, 0.85) };
                billboard(&mut fx_v, p3(*s, 26. + k as f32 * 8. + fl * 2.), 10. - k as f32 * 2., right, up, c);
            }
        }
        // braziers flames
        for (pk, at, _) in &g.lv.props {
            if matches!(pk, Prop::Brazier) && at.distance(cam_focus) < 900. {
                for k in 0..3 {
                    let fl = (clock * 10. + at.x + k as f32 * 2.).sin();
                    billboard(&mut fx_v, p3(*at, 40. + k as f32 * 7. + fl * 2.), 8. - k as f32 * 2., right, up, Color::new(1., 0.55 + k as f32 * 0.12, 0.1, 0.85));
                }
            }
        }
        // fog doors
        if g.foes.iter().any(|f| is_boss(f.kind) && !f.dead) {
            for d in &g.lv.doors {
                let a = if g.boss_fight { 0.32 } else { 0.16 } + 0.06 * (clock * 3. + d.y * 0.05).sin();
                boxv(&mut fx_v, p3(*d, 32.), vec3(8., 32., 40.), Color::new(0.95, 0.75, 0.5, a), EMIS, false);
                for k in 0..3 {
                    let y = ((clock * 25. + k as f32 * 22. + d.y) % 64.) + 2.;
                    let z = ((k as f32 * 37.) % 70.) - 35.;
                    billboard(&mut fx_v, p3(*d + vec2(0., z), y), 3., right, up, Color::new(1., 0.85, 0.6, 0.5 * (1. - y / 66.)));
                }
            }
        }
        // exit portal
        if let Some(e) = g.exit_pos() {
            ring(&mut fx_v, p3(e, 0.8), 30., 42. + 4. * (clock * 3.).sin(), Color::new(1., 0.7, 0.3, 0.8));
            disc(&mut fx_v, p3(e, 0.7), 30., Color::new(1., 0.55, 0.2, 0.35));
            for k in 0..6 {
                let y = ((clock * 40. + k as f32 * 30.) % 180.) + 5.;
                billboard(&mut fx_v, p3(e, y), 4. + (k % 3) as f32, right, up, Color::new(1., 0.8, 0.4, 1. - y / 185.));
            }
        }
        // pickups
        for pk in &g.lv.pickups {
            if g.save.picked.contains(&pk.id) {
                continue;
            }
            let col = if pk.kind == 'f' { Color::new(1., 0.65, 0.2, 1.) } else { Color::new(1., 0.3, 0.15, 1.) };
            let y = 22. + 5. * (clock * 3.).sin();
            billboard(&mut fx_v, p3(pk.pos, y), 6., right, up, col);
            billboard(&mut fx_v, p3(pk.pos, y), 11., right, up, Color::new(col.r, col.g, col.b, 0.3));
            disc(&mut fx_v, p3(pk.pos, 0.7), 20., Color::new(col.r, col.g, col.b, 0.2));
        }
        // dropped ash
        if let Some((l, x, y, _)) = g.save.dropped {
            if l == g.lv.idx {
                let p = vec2(x, y);
                billboard(&mut fx_v, p3(p, 16. + 4. * (clock * 4.).sin()), 7., right, up, Color::new(0.4, 1., 0.7, 0.95));
                disc(&mut fx_v, p3(p, 0.7), 24., Color::new(0.4, 1., 0.7, 0.25));
            }
        }
        // foes
        for (i, f) in g.foes.iter().enumerate() {
            if f.pos.distance(cam_focus) > 950. || (f.dead && f.death_t > 2.5) {
                continue;
            }
            let m = chars.of(f.kind);
            let r = radius(f.kind);
            if !f.dead {
                disc(&mut fx_v, p3(f.pos, 0.5), r * 1.0, Color::new(0., 0., 0., 0.35));
                // telegraphs
                if f.st == 2 {
                    let red = Color::new(1., 0.12, 0.08, 0.2);
                    let k = (f.tt * 1.4).min(1.);
                    match (f.kind, f.atk) {
                        (FoeKind::Archer, 0) => strip(&mut fx_v, p3(f.pos, 0.8), p3(f.pos + f.dir * 420., 0.8), 3., Color::new(1., 0.2, 0.1, 0.35)),
                        (FoeKind::Warden, 1) => strip(&mut fx_v, p3(f.pos, 0.8), p3(f.pos + f.dir * 360., 0.8), 42., red),
                        (FoeKind::King, 1) => {
                            disc(&mut fx_v, p3(f.target, 0.8), 115., red);
                            disc(&mut fx_v, p3(f.target, 1.0), 115. * k, Color::new(1., 0.2, 0.1, 0.3));
                        }
                        (FoeKind::Abbot, 2) => disc(&mut fx_v, p3(f.target, 0.8), 40., Color::new(0.4, 1., 0.5, 0.35)),
                        (FoeKind::Abbot, 0) | (FoeKind::Abbot, 1) | (FoeKind::Abbot, 4) => {
                            disc(&mut fx_v, p3(f.pos, 0.8), 50. + 10. * (clock * 8.).sin(), Color::new(0.4, 1., 0.5, 0.25))
                        }
                        (FoeKind::Warden, 2) | (FoeKind::King, 3) => ring(&mut fx_v, p3(f.pos, 0.8), 60., 70. + 30. * k, Color::new(1., 0.4, 0.1, 0.4)),
                        (FoeKind::King, 2) => disc(&mut fx_v, p3(f.pos, 0.8), 60., Color::new(1., 0.4, 0.1, 0.3)),
                        _ => {
                            let (off, rr) = match f.kind {
                                FoeKind::Husk => (35., 42.),
                                FoeKind::Archer => (30., 38.),
                                FoeKind::Brute => {
                                    if f.atk == 0 {
                                        (52., 62.)
                                    } else {
                                        (40., 46.)
                                    }
                                }
                                FoeKind::Warden => (60., 120.),
                                FoeKind::Abbot => (50., 70.),
                                FoeKind::King => (62., 88.),
                            };
                            let c = f.pos + f.dir * off;
                            disc(&mut fx_v, p3(c, 0.8), rr, red);
                            disc(&mut fx_v, p3(c, 1.0), rr * k, Color::new(1., 0.2, 0.1, 0.3));
                        }
                    }
                }
                if f.st == 3 && !matches!((f.kind, f.atk), (FoeKind::Archer, 0) | (FoeKind::Abbot, _) | (FoeKind::King, 2) | (FoeKind::King, 3) | (FoeKind::Warden, 2)) && f.tt < 0.15 {
                    disc(&mut fx_v, p3(f.pos + f.dir * r * 1.4, 1.2), r * 2.4, Color::new(1., 0.6, 0.2, 0.35));
                }
            }
            let tint = if f.flash > 0. { Some(WHITE) } else { None };
            let pose = foe_pose(f, clock);
            let sink = if f.dead { (f.death_t - 1.0).max(0.) * 30. } else { 0. };
            let lift = f.hop * 110.;
            let at = p3(f.pos, lift - sink);
            m.emit(&mut dyn_v, xf(at, yaw_of(f.yaw_dir), MS), Some(&pose), tint, LIT);
            if !f.dead && !is_boss(f.kind) && f.hp < f.max {
                let k = f.hp / f.max;
                let top = m.height * MS + 14.;
                let c = p3(f.pos, top);
                billboard_bar(&mut fx_v, c, 22., right, up, k);
            }
            if g.p.lock == Some(i) && !f.dead {
                let c = p3(f.pos, m.height * MS * 0.6);
                billboard(&mut fx_v, c, 4., right, up, Color::new(1., 0.95, 0.85, 1.));
                billboard(&mut fx_v, c, 7., right, up, Color::new(1., 0.3, 0.2, 0.5));
            }
            if is_boss(f.kind) && !f.dead && f.phase2 && rand::gen_range(0., 1.) < 0.3 {
                // phase 2 aura
                let c = p3(f.pos + vec2(rand::gen_range(-r, r), rand::gen_range(-r, r)), rand::gen_range(10., m.height * MS));
                let col = if f.kind == FoeKind::Abbot { Color::new(0.4, 1., 0.5, 0.8) } else { Color::new(1., 0.5, 0.1, 0.8) };
                billboard(&mut fx_v, c, 2.5, right, up, col);
            }
        }
        // hazards
        for h in &g.hazards {
            if h.ring {
                ring(&mut fx_v, p3(h.pos, 1.0), (h.r - 20.).max(0.), h.r + 20., Color::new(1., 0.45, 0.1, 0.75));
                ring(&mut fx_v, p3(h.pos, 1.1), (h.r - 6.).max(0.), h.r + 6., Color::new(1., 0.85, 0.5, 0.9));
            } else if h.warn > 0. {
                disc(&mut fx_v, p3(h.pos, 0.8), h.r, Color::new(1., 0.15, 0.05, 0.22));
                disc(&mut fx_v, p3(h.pos, 1.0), h.r * (1. - h.warn.min(1.)), Color::new(1., 0.3, 0.05, 0.3));
            } else {
                disc(&mut fx_v, p3(h.pos, 1.0), h.r, Color::new(1., 0.6, 0.15, 0.7));
                for k in 0..3 {
                    billboard(&mut fx_v, p3(h.pos, 15. + k as f32 * 18.), 14. - k as f32 * 4., right, up, Color::new(1., 0.5 + k as f32 * 0.15, 0.1, 0.8));
                }
            }
        }
        // projectiles
        for pr in &g.projs {
            if pr.orb {
                billboard(&mut fx_v, p3(pr.pos, 30.), 7., right, up, Color::new(0.6, 1., 0.6, 1.));
                billboard(&mut fx_v, p3(pr.pos, 30.), 12., right, up, Color::new(0.3, 0.9, 0.4, 0.35));
            } else {
                let d = pr.vel.normalize_or_zero();
                strip(&mut fx_v, p3(pr.pos - d * 16., 32.), p3(pr.pos + d * 8., 32.), 1.6, Color::new(0.85, 0.75, 0.55, 1.));
                strip(&mut fx_v, p3(pr.pos - d * 16., 32.2), p3(pr.pos - d * 9., 32.2), 3.2, Color::new(0.8, 0.2, 0.15, 1.));
            }
        }
        // player
        let show_player = g.mode != Mode::Title && !first;
        if show_player {
            let dead_t = if g.mode == Mode::Dead { Some(g.mode_t) } else { None };
            let pose = player_pose(&g.p, clock, dead_t);
            let at = p3(g.p.pos, 0.);
            disc(&mut fx_v, p3(g.p.pos, 0.5), 17., Color::new(0., 0., 0., 0.4));
            let iframe = g.p.iframe();
            let m = xf(at, yaw_of(g.p.face), MS);
            chars.knight.emit(&mut dyn_v, m, Some(&pose), if iframe { Some(Color::new(0.7, 0.72, 0.85, 1.)) } else { None }, LIT);
            let hand = chars.knight.hand(m, &pose, true);
            // sword blade runs along -Z from the grip; rest pose points it down and forward
            let sm = hand * Mat4::from_quat(rx(-1.05));
            let glow = g.save.weapon > 0;
            chars.sword.emit(&mut dyn_v, sm, None, None, LIT);
            if glow && matches!(g.p.act, Act::Light(_) | Act::Heavy) {
                let tip = sm.transform_point3(vec3(0., 0., -1.1));
                billboard(&mut fx_v, tip, 5., right, up, Color::new(1., 0.5, 0.15, 0.7));
            }
            if g.p.act == Act::Heal {
                disc(&mut fx_v, at + vec3(0., 1., 0.), 26., Color::new(1., 0.65, 0.2, 0.35));
            }
        }
        // particles
        for p in &g.parts {
            let a = (p.life / p.max).clamp(0., 1.);
            billboard(&mut fx_v, p.pos, p.size * (0.5 + 0.5 * a), right, up, Color::new(p.col.r, p.col.g, p.col.b, p.col.a * a));
        }
        draw_tris(&dyn_v);
        draw_tris(&fx_v);
        // first-person view model: the knight's own arms and sword, drawn over the world
        if first && g.mode != Mode::Dead {
            unsafe {
                let mut gl = get_internal_gl();
                gl.flush();
                gl.quad_context.begin_default_pass(miniquad::PassAction::Clear { color: None, depth: Some(1.), stencil: None });
                gl.quad_context.end_render_pass();
            }
            vm_v.clear();
            let basis = Mat4::from_cols(right.extend(0.), up.extend(0.), (-fwd).extend(0.), cam_pos.extend(1.));
            let pose = fp_pose(&g.p, clock);
            // feet below the eyes, shoulders a little behind them
            // narrow portrait screens: pull the sword arm toward the centre so it stays in view
            let vm_x = 1. - 6. * (1. - sw / sh).clamp(0., 0.6);
            let m = basis * Mat4::from_translation(vec3(vm_x, -EYE + 9., -2.)) * Mat4::from_scale(Vec3::splat(MS * 0.88));
            chars.knight.emit_arms(&mut vm_v, m, &pose, LIT, 0.72);
            let hand = chars.knight.hand(m, &pose, true);
            let sm = hand * Mat4::from_quat(rx(-1.05));
            chars.sword.emit(&mut vm_v, sm, None, None, LIT);
            if g.save.weapon > 0 {
                let tip = sm.transform_point3(vec3(0., 0., -1.1));
                let a = if matches!(g.p.act, Act::Light(_) | Act::Heavy) { 0.75 } else { 0.25 + 0.1 * (clock * 5.).sin() };
                billboard(&mut vm_v, tip, 2.5, right, up, Color::new(1., 0.5, 0.15, a));
            }
            if g.p.act == Act::Heal {
                let hl = chars.knight.hand(m, &pose, false);
                let at = hl.transform_point3(vec3(0., 0.05, -0.05));
                billboard(&mut vm_v, at, 1.1, right, up, Color::new(1., 0.6, 0.2, 0.95));
                billboard(&mut vm_v, at, 2.4, right, up, Color::new(1., 0.5, 0.1, 0.35));
            }
            draw_tris(&vm_v);
        }
        gl_use_default_material();
        set_default_camera();

        // ---------- HUD / screens ----------
        let fs = b * 0.42;
        if g.p.hurt_flash > 0. {
            draw_rectangle(0., 0., sw, sh, Color::new(0.5, 0., 0., g.p.hurt_flash * 0.8));
        }
        // vignette
        for i in 0..6 {
            let k = i as f32 / 6.;
            let a = 0.05 * (1. - k);
            draw_rectangle(0., 0., sw * 0.06 * (1. - k), sh, Color::new(0., 0., 0., a));
            draw_rectangle(sw - sw * 0.06 * (1. - k), 0., sw * 0.06 * (1. - k), sh, Color::new(0., 0., 0., a));
        }

        match g.mode {
            Mode::Play | Mode::Rest | Mode::Dead | Mode::Fade => {
                let u = b * 0.5;
                let mh = max_hp(&g.save);
                let ms = max_sta(&g.save);
                let wbase = (sw * 0.32).min(sh * 0.7);
                hp_ghost = if hp_ghost > g.p.hp / mh { hp_ghost - dt * 0.35 } else { g.p.hp / mh };
                bar(u, u, wbase * (mh / 100.).min(1.8), u * 0.42, g.p.hp / mh, hp_ghost, Color::new(0.62, 0.08, 0.07, 1.));
                bar(u, u * 1.72, wbase * 0.8 * (ms / 100.).min(1.8), u * 0.3, g.p.sta / ms, 0., Color::new(0.25, 0.55, 0.26, 1.));
                // flasks
                let fy = u * 2.5;
                for k in 0..g.save.flasks_max {
                    let x = u + k as f32 * u * 0.75;
                    let full = k < g.p.flasks;
                    let c = if full { Color::new(1., 0.6, 0.15, 1.) } else { Color::new(0.3, 0.25, 0.2, 0.7) };
                    draw_rectangle(x + u * 0.18, fy, u * 0.2, u * 0.16, c);
                    draw_circle(x + u * 0.28, fy + u * 0.42, u * 0.27, c);
                }
                // ash
                let ash = format!("{}", g.save.ash);
                let d = ui.measure(&ash, fs * 1.15);
                let ax = sw - b * 1.6 - d.width;
                draw_circle(ax - fs * 0.6, b * 0.75 - fs * 0.35, fs * 0.32, Color::new(0.8, 0.78, 0.72, 0.9));
                ui.text(&ash, ax, b * 0.75, fs * 1.15, Color::new(0.93, 0.88, 0.78, 1.));
                // boss bar
                if g.boss_fight {
                    if let Some(bo) = g.foes.iter().find(|f| is_boss(f.kind) && !f.dead) {
                        let k = bo.hp / bo.max;
                        boss_ghost = if boss_ghost > k { boss_ghost - dt * 0.25 } else { k };
                        let bw = sw * 0.56;
                        let by = sh - b * 0.55;
                        ui.centered(boss_name(bo.kind), sw / 2., by - u * 0.6, fs * 1.05, Color::new(0.95, 0.9, 0.8, 1.));
                        bar((sw - bw) / 2., by, bw, u * 0.32, k, boss_ghost, Color::new(0.75, 0.25, 0.08, 1.));
                    }
                } else {
                    boss_ghost = 1.;
                }
                // first-person crosshair: a small ember dot, red when an enemy is within reach ahead
                if first && g.mode == Mode::Play {
                    let f2 = yaw_dir(yaw);
                    let near = g.foes.iter().any(|f| {
                        let d = f.pos - g.p.pos;
                        !f.dead && d.length() < 70. + radius(f.kind) && d.normalize_or_zero().dot(f2) > 0.6
                    });
                    let c = if near { Color::new(1., 0.35, 0.2, 0.9) } else { Color::new(1., 0.9, 0.75, 0.55) };
                    draw_circle(sw / 2., sh / 2., (b * 0.045).max(2.), c);
                    draw_circle_lines(sw / 2., sh / 2., (b * 0.16).max(6.), 1.2, Color::new(c.r, c.g, c.b, c.a * 0.4));
                }
                // touch controls
                if g.mode == Mode::Play {
                    let ghost = Color::new(0.05, 0.04, 0.04, 0.38);
                    let ring_c = Color::new(0.95, 0.8, 0.6, 0.45);
                    let btns: [(&Btn, &str, bool); 5] = [
                        (&lay.atk, "ATTACK", true),
                        (&lay.roll, "ROLL", g.p.sta >= 10.),
                        (&lay.heavy, "HEAVY", g.p.sta >= 12.),
                        (&lay.heal, "FLASK", g.p.flasks > 0),
                        (&lay.lock, if g.p.lock.is_some() { "FREE" } else { "LOCK" }, true),
                    ];
                    for (bt, label, ok) in btns {
                        draw_circle(bt.pos.x, bt.pos.y, bt.r, ghost);
                        draw_circle_lines(bt.pos.x, bt.pos.y, bt.r, 2., if ok { ring_c } else { Color::new(0.5, 0.4, 0.35, 0.3) });
                        let s = fs * if bt.r > b { 0.85 } else { 0.7 };
                        let d = ui.measure(label, s);
                        ui.text(label, bt.pos.x - d.width / 2., bt.pos.y + d.offset_y / 2.4, s, Color::new(1., 0.95, 0.85, if ok { 0.9 } else { 0.4 }));
                    }
                    if g.p.flasks > 0 {
                        let s = format!("{}", g.p.flasks);
                        ui.text(&s, lay.heal.pos.x + lay.heal.r * 0.5, lay.heal.pos.y - lay.heal.r * 0.45, fs * 0.8, Color::new(1., 0.7, 0.3, 1.));
                    }
                    if g.near_shrine().is_some() {
                        let bt = &lay.act;
                        draw_circle(bt.pos.x, bt.pos.y, bt.r, Color::new(1., 0.5, 0.1, 0.4 + 0.1 * (clock * 4.).sin()));
                        draw_circle_lines(bt.pos.x, bt.pos.y, bt.r, 2., Color::new(1., 0.8, 0.5, 0.8));
                        let d = ui.measure("REST", fs * 0.85);
                        ui.text("REST", bt.pos.x - d.width / 2., bt.pos.y + d.offset_y / 2.4, fs * 0.85, WHITE);
                    }
                    // pause
                    let pb = &lay.pause;
                    draw_circle(pb.pos.x, pb.pos.y, pb.r, ghost);
                    draw_rectangle(pb.pos.x - pb.r * 0.35, pb.pos.y - pb.r * 0.4, pb.r * 0.22, pb.r * 0.8, Color::new(1., 0.95, 0.85, 0.8));
                    draw_rectangle(pb.pos.x + pb.r * 0.13, pb.pos.y - pb.r * 0.4, pb.r * 0.22, pb.r * 0.8, Color::new(1., 0.95, 0.85, 0.8));
                    if let Some((_, o, c)) = touch.stick {
                        draw_circle(o.x, o.y, b * 1.0, Color::new(0., 0., 0., 0.2));
                        draw_circle_lines(o.x, o.y, b * 1.0, 2., Color::new(1., 0.9, 0.8, 0.35));
                        let k = o + (c - o).clamp_length_max(b * 1.0);
                        draw_circle(k.x, k.y, b * 0.42, Color::new(1., 0.9, 0.8, 0.35));
                    } else if g.clock < 25. && touch.seen.is_empty() {
                        ui.centered("drag here to move", sw * 0.2, sh - b * 0.8, fs * 0.75, Color::new(1., 1., 1., 0.35));
                        if fp {
                            ui.centered("drag here to look", sw * 0.62, sh * 0.3, fs * 0.75, Color::new(1., 1., 1., 0.35));
                        }
                    }
                }
                // messages
                if g.msg.1 > 0. {
                    ui.centered(&g.msg.0, sw / 2., sh * 0.28, fs * 1.2, Color::new(0.95, 0.85, 0.6, g.msg.1.min(1.)));
                }
                if g.banner.2 > 0. {
                    let a = g.banner.2.min(1.) * (3.5 - g.banner.2 + 0.3).min(1.).max(0.);
                    let y = sh * 0.42;
                    draw_rectangle(0., y - fs * 2.6, sw, fs * 4.0, Color::new(0., 0., 0., 0.45 * a));
                    ui.centered(&g.banner.0, sw / 2., y, fs * 2.4, Color::new(0.98, 0.78, 0.4, a));
                    if !g.banner.1.is_empty() {
                        ui.centered(&g.banner.1, sw / 2., y + fs * 1.1, fs * 0.9, Color::new(0.9, 0.88, 0.82, a));
                    }
                }
            }
            _ => {}
        }

        match g.mode {
            Mode::Title => {
                // key art (cover fit)
                let (tw, th) = (title_tex.width(), title_tex.height());
                let s = (sw / tw).max(sh / th);
                draw_texture_ex(&title_tex, (sw - tw * s) / 2., (sh - th * s) / 2., Color::new(1., 1., 1., 1.), DrawTextureParams {
                    dest_size: Some(vec2(tw * s, th * s)),
                    ..Default::default()
                });
                draw_rectangle(0., 0., sw, sh, Color::new(0., 0., 0., 0.25));
                for i in 0..10 {
                    let k = i as f32 / 10.;
                    draw_rectangle(0., sh * (0.55 + k * 0.45), sw, sh * 0.05, Color::new(0., 0., 0., 0.08 + k * 0.06));
                }
                let big = (sw.min(sh) * 0.15).min(sw * 0.13);
                ui.centered("ASHEN VOW", sw / 2., sh * 0.25, big, Color::new(0.98, 0.72, 0.35, 1.));
                ui.centered("a vow sworn in embers", sw / 2., sh * 0.25 + big * 0.5, big * 0.25, Color::new(0.92, 0.88, 0.8, 0.85));
                let bw = (sw * 0.5).min(b * 6.);
                let bh = b * 0.95;
                let mut y = sh * 0.5;
                if g.has_save {
                    let r = Rect::new((sw - bw) / 2., y, bw, bh);
                    let lvl = format!("Continue  -  {}", AREAS[g.save.level].name);
                    ui.button(r, &lvl, fs * 1.0, true);
                    if tapped(&taps, r) || is_key_pressed(KeyCode::Enter) {
                        g.mode = Mode::Play;
                        g.respawn(&models, false);
                        cam_focus = g.p.pos;
                        g.enter_area_banner();
                    }
                    y += bh * 1.3;
                }
                let r = Rect::new((sw - bw) / 2., y, bw, bh);
                ui.button(r, "New Game", fs * 1.0, !g.has_save);
                if tapped(&taps, r) || (!g.has_save && is_key_pressed(KeyCode::Enter)) {
                    if g.has_save && stat_sel != Some(9) {
                        stat_sel = Some(9); // ask to confirm
                    } else {
                        stat_sel = None;
                        g.new_game(&models);
                        g.mode = Mode::Play;
                        cam_focus = g.p.pos;
                    }
                }
                if stat_sel == Some(9) {
                    ui.centered("Tap New Game again to erase your journey", sw / 2., y + bh * 1.55, fs * 0.85, Color::new(1., 0.6, 0.5, 1.));
                }
                ui.centered("Left side: move  -  right side: look, attack, heavy, roll, flask, lock-on", sw / 2., sh - b * 0.9, fs * 0.72, Color::new(1., 1., 1., 0.7));
                ui.centered("Rolling avoids all harm. Rest at shrines to grow stronger.", sw / 2., sh - b * 0.45, fs * 0.72, Color::new(1., 1., 1., 0.7));
            }
            Mode::Rest => {
                let pw = (sw * 0.8).min(b * 9.5);
                let ph = (sh * 0.84).min(b * 8.0);
                let (px, py) = ((sw - pw) / 2., (sh - ph) / 2.);
                draw_rectangle(0., 0., sw, sh, Color::new(0., 0., 0., 0.5));
                draw_rectangle(px, py, pw, ph, Color::new(0.06, 0.045, 0.04, 0.95));
                draw_rectangle_lines(px, py, pw, ph, 2., Color::new(0.9, 0.6, 0.3, 0.7));
                ui.centered("Shrine of Embers", sw / 2., py + fs * 2.0, fs * 1.6, Color::new(0.98, 0.75, 0.4, 1.));
                let cost = level_cost(&g.save);
                let info = format!("Level {}    Ash {}    Next level costs {}", g.save.level_no(), g.save.ash, cost);
                ui.centered(&info, sw / 2., py + fs * 3.4, fs * 0.85, Color::new(0.9, 0.86, 0.78, 1.));
                let rows = [
                    ("Vigor", format!("{}", g.save.vig), format!("HP {}", max_hp(&g.save) as i32)),
                    ("Endurance", format!("{}", g.save.end), format!("Stamina {}", max_sta(&g.save) as i32)),
                    ("Strength", format!("{}", g.save.str_), format!("Damage {}", power(&g.save) as i32)),
                ];
                let rh = ph * 0.14;
                let mut ry_ = py + fs * 4.4;
                let can = g.save.ash >= cost;
                for (i, (name, v, eff)) in rows.iter().enumerate() {
                    ui.text(name, px + pw * 0.07, ry_ + rh * 0.6, fs * 1.0, WHITE);
                    ui.text(v, px + pw * 0.42, ry_ + rh * 0.6, fs * 1.0, Color::new(0.98, 0.78, 0.4, 1.));
                    ui.text(eff, px + pw * 0.52, ry_ + rh * 0.6, fs * 0.8, Color::new(0.8, 0.78, 0.72, 1.));
                    let br = Rect::new(px + pw * 0.8, ry_ + rh * 0.1, pw * 0.13, rh * 0.8);
                    ui.button(br, "+", fs * 1.1, can);
                    let key = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3][i];
                    if (tapped(&taps, br) || is_key_pressed(key)) && !g.level_up(i as u8) {
                        g.msg = ("Not enough ash".into(), 1.5);
                    }
                    ry_ += rh;
                }
                ui.centered(&format!("Flasks {}    Sword +{}    Deaths {}", g.save.flasks_max, g.save.weapon, g.save.deaths), sw / 2., ry_ + fs * 0.9, fs * 0.8, Color::new(0.85, 0.8, 0.7, 1.));
                let lr = Rect::new(sw / 2. - pw * 0.2, py + ph - rh * 1.15, pw * 0.4, rh * 0.85);
                ui.button(lr, "Rise", fs * 1.0, true);
                if (tapped(&taps, lr) || is_key_pressed(KeyCode::E) || is_key_pressed(KeyCode::Escape)) && g.mode_t > 0.3 {
                    g.mode = Mode::Play;
                    g.say("The husks rise again.", 2.0);
                }
                if g.msg.1 > 0. {
                    ui.centered(&g.msg.0, sw / 2., py + ph + fs * 1.2, fs, Color::new(1., 0.6, 0.5, 1.));
                }
            }
            Mode::Dead => {
                let a = (g.mode_t * 0.8).min(1.);
                draw_rectangle(0., 0., sw, sh, Color::new(0., 0., 0., a * 0.55));
                ui.centered("THE ASH TAKES YOU", sw / 2., sh * 0.48, fs * 2.6, Color::new(0.7, 0.08, 0.06, a));
                if g.save.dropped.is_some() {
                    ui.centered("Your ash lies where you fell", sw / 2., sh * 0.48 + fs * 1.6, fs * 0.9, Color::new(0.8, 0.8, 0.75, a));
                }
            }
            Mode::Fade => {
                draw_rectangle(0., 0., sw, sh, Color::new(0., 0., 0., (g.mode_t / 1.1).min(1.)));
            }
            Mode::Victory => {
                draw_rectangle(0., 0., sw, sh, Color::new(0.02, 0.015, 0.01, 1.));
                for (i, p) in g.parts.iter().enumerate().take(0) {
                    let _ = (i, p);
                }
                let t = g.mode_t;
                for k in 0..40 {
                    let x = ((k as f32 * 97.3) % 1.0 + (k as f32 * 0.137).fract()) * sw;
                    let y = sh - ((t * (20. + k as f32 * 3.) + k as f32 * 53.) % (sh + 20.));
                    draw_circle(x % sw, y, 1.5 + (k % 3) as f32, Color::new(1., 0.55, 0.15, 0.6));
                }
                ui.centered("THE VOW IS FULFILLED", sw / 2., sh * 0.32, fs * 2.6, Color::new(0.98, 0.75, 0.35, (t * 0.6).min(1.)));
                ui.centered("The Ashen King falls, and the last embers are free to rest.", sw / 2., sh * 0.45, fs * 0.95, Color::new(0.9, 0.88, 0.8, (t * 0.5 - 0.5).clamp(0., 1.)));
                let st = format!("Level {}   -   Deaths {}", g.save.level_no(), g.save.deaths);
                ui.centered(&st, sw / 2., sh * 0.55, fs * 0.95, Color::new(0.9, 0.85, 0.75, (t * 0.5 - 1.).clamp(0., 1.)));
                if t > 3. {
                    let bw = (sw * 0.5).min(b * 6.);
                    let r = Rect::new((sw - bw) / 2., sh * 0.68, bw, b * 0.95);
                    ui.button(r, "Return to title", fs, true);
                    if tapped(&taps, r) || is_key_pressed(KeyCode::Enter) {
                        // keep stats; begin a new cycle from the first area (bosses return)
                        g.save.level = 0;
                        g.save.shrine = 0;
                        g.save.bosses = 0;
                        g.save.picked.clear();
                        g.save.dropped = None;
                        g.save.store();
                        g.lv = level::Level::build(0, &models);
                        g.respawn(&models, true);
                        g.mode = Mode::Title;
                    }
                }
            }
            Mode::Play => {}
        }

        if paused {
            draw_rectangle(0., 0., sw, sh, Color::new(0., 0., 0., 0.65));
            ui.centered("Paused", sw / 2., sh * 0.3, fs * 2.2, Color::new(0.98, 0.75, 0.4, 1.));
            let bw = (sw * 0.5).min(b * 6.);
            let bh = b * 0.9;
            let r1 = Rect::new((sw - bw) / 2., sh * 0.4, bw, bh);
            let r2 = Rect::new((sw - bw) / 2., sh * 0.4 + bh * 1.25, bw, bh);
            let r3 = Rect::new((sw - bw) / 2., sh * 0.4 + bh * 3.75, bw, bh);
            let r4 = Rect::new((sw - bw) / 2., sh * 0.4 + bh * 2.5, bw, bh);
            let snd_on = audio.as_ref().map_or(true, |a| a.enabled);
            ui.button(r1, "Resume", fs, true);
            ui.button(r2, if snd_on { "Sound: on" } else { "Sound: off" }, fs, false);
            ui.button(r3, "Quit to title", fs, false);
            ui.button(r4, if fp { "View: first person" } else { "View: top-down" }, fs, false);
            if tapped(&taps, r4) || is_key_pressed(KeyCode::V) {
                fp = !fp;
                store_fp_pref(fp);
                if fp {
                    yaw = dir_yaw(g.p.face);
                    pitch = -0.05;
                }
            }
            if tapped(&taps, r1) || is_key_pressed(KeyCode::Escape) && get_time() > 0.5 {
                paused = false;
            }
            if tapped(&taps, r2) {
                if let Some(a) = audio.as_mut() {
                    a.toggle();
                }
            }
            if tapped(&taps, r3) {
                paused = false;
                g.mode = Mode::Title;
                g.has_save = true;
            }
        }
        let _ = (PI, CELL, FRAC_PI_2);
        next_frame().await
    }
}

fn billboard_bar(out: &mut Vec<Vertex>, c: Vec3, w: f32, right: Vec3, up: Vec3, k: f32) {
    let quad = |out: &mut Vec<Vertex>, a: Vec3, wid: f32, h: f32, col: Color| {
        let r = right * wid;
        let u = up * h;
        for q in [a, a + r, a + r + u, a, a + r + u, a + u] {
            out.push(vtx(q, col, Vec3::Y, EMIS));
        }
    };
    let start = c - right * w * 0.5;
    quad(out, start - up * 0.5 - right * 0.5, w + 1., 4., Color::new(0., 0., 0., 0.75));
    quad(out, start + up * 0.1, w * k.clamp(0., 1.), 2.8, Color::new(0.75, 0.1, 0.08, 1.));
}
