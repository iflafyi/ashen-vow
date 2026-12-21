// Ashen Vow - original top-down soulslike for phones (macroquad)
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;
mod model;
use model::{disc, Model};

const SHRINE: Vec2 = Vec2::new(220.0, 700.0);
const DOOR: Rect = Rect { x: 1680.0, y: 600.0, w: 40.0, h: 200.0 };

#[derive(Clone)]
struct Foe {
    pos: Vec2, home: Vec2, hp: f32, max: f32, boss: bool,
    st: u8, // 0 idle, 1 chase, 2 windup, 3 strike, 4 recover
    t: f32, dir: Vec2, hit_swing: u32, dead: bool, flash: f32, charge: bool, landed: bool,
}

fn foe(x: f32, y: f32, boss: bool) -> Foe {
    let hp = if boss { 600. } else { 60. };
    Foe { pos: vec2(x, y), home: vec2(x, y), hp, max: hp, boss, st: 0, t: 0., dir: -Vec2::X,
          hit_swing: 0, dead: false, flash: 0., charge: false, landed: false }
}

fn spawn_foes() -> Vec<Foe> {
    let mut v: Vec<Foe> = [(600., 400.), (700., 1000.), (950., 650.), (1200., 300.), (1250., 1150.), (1500., 700.)]
        .iter().map(|&(x, y)| foe(x, y, false)).collect();
    v.push(foe(2100., 700., true));
    v
}

fn walls(door: bool) -> Vec<Rect> {
    let mut w = vec![
        Rect::new(0., 0., 2400., 40.), Rect::new(0., 1360., 2400., 40.),
        Rect::new(0., 0., 40., 1400.), Rect::new(2360., 0., 40., 1400.),
        Rect::new(1680., 0., 40., 600.), Rect::new(1680., 800., 40., 600.),
        Rect::new(800., 200., 60., 260.), Rect::new(1000., 900., 260., 60.),
        Rect::new(450., 1000., 60., 200.), Rect::new(1300., 480., 60., 120.),
        Rect::new(1950., 350., 70., 70.), Rect::new(1950., 980., 70., 70.),
    ];
    if door { w.push(DOOR); }
    w
}

fn push_out(p: &mut Vec2, r: f32, ws: &[Rect]) {
    for w in ws {
        let c = vec2(p.x.clamp(w.x, w.x + w.w), p.y.clamp(w.y, w.y + w.h));
        let d = *p - c;
        let l = d.length();
        if l < r {
            if l > 0.001 { *p = c + d / l * r; } else { p.y = w.y - r; }
        }
    }
}

fn bar(x: f32, y: f32, w: f32, h: f32, f: f32, col: Color) {
    draw_rectangle(x, y, w, h, Color::new(0., 0., 0., 0.6));
    draw_rectangle(x, y, w * f.clamp(0., 1.), h, col);
    draw_rectangle_lines(x, y, w, h, 2., Color::new(1., 1., 1., 0.3));
}

fn centered(text: &str, y: f32, size: f32, col: Color) {
    let d = measure_text(text, None, size as u16, 1.0);
    draw_text(text, (screen_width() - d.width) / 2.0, y, size, col);
}

fn conf() -> Conf { Conf { window_title: "Ashen Vow".into(), high_dpi: false, ..Default::default() } }

#[macroquad::main(conf)]
async fn main() {
    let mut pos = SHRINE + vec2(60., 0.);
    let mut face = Vec2::X;
    let (mut hp, mut sta, mut flasks, mut ash) = (100.0f32, 100.0f32, 3, 0u32);
    let (mut atk, mut roll, mut heal, mut stag, mut regen) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut roll_dir = Vec2::X;
    let mut swing = 0u32;
    let mut foes = spawn_foes();
    let mut boss_fight = false;
    let mut dropped: Option<(Vec2, u32)> = None;
    let mut dead_t = 0.0f32;
    let mut won = false;
    let mut msg = (String::from("Rest at the shrine. Fulfil the vow."), 4.0f32);
    let mut stick: Option<(u64, Vec2, Vec2)> = None;
    let mut started = false;
    let mut hurt_flash = 0.0f32;
    let mut clock = 0.0f32;
    let mut seen: Vec<u64> = vec![];
    let knight = Model::load(include_str!("../assets/knight.obj"), include_str!("../assets/knight.mtl"));
    let sword = Model::load(include_str!("../assets/sword.obj"), include_str!("../assets/sword.mtl"));
    let husk = Model::load(include_str!("../assets/husk.obj"), include_str!("../assets/husk.mtl"));
    let warden = Model::load(include_str!("../assets/warden.obj"), include_str!("../assets/warden.mtl"));
    let shrine = Model::load(include_str!("../assets/shrine.obj"), include_str!("../assets/shrine.mtl"));

    loop {
        let (sw, sh) = (screen_width(), screen_height());
        let dt = get_frame_time().min(0.05);
        clock += dt;
        let scale = sw.min(sh) / 620.0;
        let b = sw.min(sh) * 0.085;
        let btn_atk = vec2(sw - b * 1.5, sh - b * 1.5);
        let btn_roll = vec2(sw - b * 3.8, sh - b * 1.1);
        let btn_heal = vec2(sw - b * 1.2, sh - b * 3.8);
        let btn_rest = vec2(sw - b * 3.6, sh - b * 3.6);
        let near_shrine = pos.distance(SHRINE) < 110.0 && !boss_fight;

        // ---------- input ----------
        let mut p_atk = is_key_pressed(KeyCode::J) || is_key_pressed(KeyCode::Space);
        let mut p_roll = is_key_pressed(KeyCode::K) || is_key_pressed(KeyCode::LeftShift);
        let mut p_heal = is_key_pressed(KeyCode::L);
        let mut p_rest = is_key_pressed(KeyCode::E);
        let mut mv = Vec2::ZERO;
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) { mv.y -= 1.; }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) { mv.y += 1.; }
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) { mv.x -= 1.; }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) { mv.x += 1.; }
        let mut any_tap = p_atk || is_mouse_button_pressed(MouseButton::Left);
        for t in touches() {
            let ended = matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
            if !seen.contains(&t.id) {
                any_tap = true;
                let p = t.position;
                if p.x < sw * 0.45 { if !ended { stick = Some((t.id, p, p)); } }
                else if p.distance(btn_atk) < b * 1.2 { p_atk = true; }
                else if p.distance(btn_roll) < b * 1.0 { p_roll = true; }
                else if p.distance(btn_heal) < b * 1.0 { p_heal = true; }
                else if near_shrine && p.distance(btn_rest) < b * 1.0 { p_rest = true; }
                if !ended { seen.push(t.id); }
            } else if ended {
                seen.retain(|&i| i != t.id);
                if stick.map_or(false, |s| s.0 == t.id) { stick = None; }
            } else if let Some(s) = stick.as_mut() {
                if s.0 == t.id { s.2 = t.position; }
            }
        }
        if touches().is_empty() { seen.clear(); stick = None; }
        if let Some((_, o, c)) = stick {
            let d = (c - o) / (b * 0.9);
            if d.length() > 0.15 { mv = d; }
        }
        mv = mv.clamp_length_max(1.0);

        if !started {
            if any_tap { started = true; }
        }
        let ws = walls(boss_fight);
        let alive = started && dead_t <= 0.0 && !won;

        // ---------- player ----------
        if alive {
            let busy = atk > 0. || roll > 0. || stag > 0. || heal > 0.;
            if mv.length() > 0.1 && atk <= 0. && roll <= 0. { face = mv.normalize(); }
            if !busy {
                if p_roll && sta >= 15. {
                    roll = 0.42; sta -= 25.; regen = 0.6;
                    roll_dir = if mv.length() > 0.1 { mv.normalize() } else { face };
                } else if p_atk && sta >= 10. {
                    atk = 0.4; swing += 1; sta -= 20.; regen = 0.6;
                } else if p_heal && flasks > 0 {
                    heal = 0.9; flasks -= 1;
                } else if p_rest && near_shrine {
                    hp = 100.; flasks = 3; sta = 100.;
                    for f in foes.iter_mut().filter(|f| !f.boss) { *f = foe(f.home.x, f.home.y, false); }
                    msg = ("Rested. The husks rise again.".into(), 2.5);
                }
            }
            let spd = if heal > 0. { 70. } else if atk > 0. { 40. } else { 210. };
            if roll > 0. { pos += roll_dir * 500. * dt; } else if stag <= 0. { pos += mv * spd * dt; }
            push_out(&mut pos, 18., &ws);

            if heal > 0. {
                heal -= dt;
                if heal <= 0. { hp = (hp + 50.).min(100.); }
            }
            atk -= dt; roll -= dt; stag -= dt; regen -= dt;
            if regen <= 0. { sta = (sta + 55. * dt).min(100.); }

            // sword hits
            if atk > 0.14 && atk < 0.26 {
                let hc = pos + face * 38.;
                for f in foes.iter_mut().filter(|f| !f.dead) {
                    let r = if f.boss { 40. } else { 18. };
                    if f.hit_swing != swing && f.pos.distance(hc) < 40. + r {
                        f.hit_swing = swing; f.hp -= 28.; f.flash = 0.12;
                        if !f.boss && f.st == 2 { f.st = 4; f.t = 0.5; }
                        if f.hp <= 0. {
                            f.dead = true;
                            ash += if f.boss { 2000 } else { 60 };
                            if f.boss { won = true; boss_fight = false; }
                        }
                    }
                }
            }
            if !boss_fight && !won && pos.x > DOOR.x + DOOR.w + 30. {
                boss_fight = true;
                msg = ("THE CINDER WARDEN".into(), 3.0);
            }
            if let Some((p, a)) = dropped {
                if pos.distance(p) < 35. { ash += a; dropped = None; msg = ("Ash recovered.".into(), 2.0); }
            }
        }

        // ---------- foes ----------
        let mut dmg = 0.0f32;
        if alive {
            for f in foes.iter_mut().filter(|f| !f.dead) {
                f.flash -= dt;
                if f.boss && !boss_fight { continue; }
                let to = pos - f.pos;
                let d = to.length().max(0.1);
                let rage = if f.boss && f.hp < f.max * 0.5 { 1.35 } else { 1.0 };
                f.t -= dt * rage;
                match f.st {
                    0 => if d < 330. || f.boss { f.st = 1; f.t = 0.; },
                    1 => {
                        f.dir = to / d;
                        let (spd, reach) = if f.boss { (95. * rage, 115.) } else { (115., 55.) };
                        if d <= reach {
                            f.st = 2; f.charge = false; f.t = if f.boss { 0.8 } else { 0.55 };
                        } else if f.boss && d > 250. && f.t < -1.5 {
                            f.st = 2; f.charge = true; f.t = 0.6;
                        } else {
                            f.pos += f.dir * spd * dt;
                        }
                    }
                    2 => if f.t <= 0. {
                        f.st = 3; f.landed = false;
                        if f.charge { f.t = 0.65; } else {
                            f.t = 0.15;
                            let (c, r, dm) = if f.boss { (f.pos + f.dir * 60., 120., 35.) } else { (f.pos + f.dir * 35., 42., 20.) };
                            if pos.distance(c) < r + 18. { dmg = dmg.max(dm); }
                        }
                    },
                    3 => {
                        if f.charge {
                            f.pos += f.dir * 540. * dt;
                            if !f.landed && d < 58. { f.landed = true; dmg = dmg.max(30.); }
                        }
                        if f.t <= 0. { f.st = 4; f.t = if f.boss { 0.9 } else { 0.6 }; }
                    }
                    _ => if f.t <= 0. { f.st = 1; f.t = 0.; },
                }
                push_out(&mut f.pos, if f.boss { 40. } else { 18. }, &ws);
            }
        }
        // apply damage (roll gives i-frames)
        if dmg > 0. && !(roll > 0.05 && roll < 0.38) {
            hp -= dmg; stag = 0.25; atk = 0.; heal = 0.; hurt_flash = 0.3;
            if hp <= 0. {
                dead_t = 3.0;
                dropped = if ash > 0 { Some((pos, ash)) } else { None };
                ash = 0;
            }
        }
        hurt_flash -= dt;
        if dead_t > 0. {
            dead_t -= dt;
            if dead_t <= 0. {
                pos = SHRINE + vec2(60., 0.); hp = 100.; sta = 100.; flasks = 3;
                atk = 0.; roll = 0.; heal = 0.; stag = 0.;
                foes = spawn_foes(); boss_fight = false;
            }
        }
        if won && any_tap && msg.1 < 0. {
            won = false; foes = spawn_foes(); pos = SHRINE + vec2(60., 0.);
            hp = 100.; flasks = 3; ash = 0; dropped = None;
        }
        msg.1 -= dt;

        // ---------- draw world (3D) ----------
        let _ = scale;
        clear_background(Color::from_rgba(14, 10, 14, 255));
        let p3 = |p: Vec2, y: f32| vec3(p.x, y, p.y);
        let yaw_of = |d: Vec2| (-d.x).atan2(-d.y);
        const MS: f32 = 30.0; // model scale (Blender units -> world)
        set_camera(&Camera3D {
            position: p3(pos, 0.) + vec3(0., 300., 215.),
            target: p3(pos, 20.),
            up: Vec3::Y,
            ..Default::default()
        });
        // floor tiles
        let mut tx = 0;
        while tx < 30 {
            let mut tz = 0;
            while tz < 17 {
                let c = vec2(tx as f32 * 80. + 40., tz as f32 * 80. + 40. + 20.);
                let arena = c.x > 1720.;
                let v = ((tx * 7 + tz * 13) % 5) as f32 * 0.012;
                let col = if arena { Color::new(0.24 + v, 0.13 + v, 0.11 + v, 1.) } else { Color::new(0.17 + v, 0.16 + v, 0.18 + v, 1.) };
                draw_cube(p3(c, -3.), vec3(78., 4., 78.), None, col);
                tz += 1;
            }
            tx += 1;
        }
        // walls & fog door
        for w in &ws {
            let c = vec2(w.x + w.w / 2., w.y + w.h / 2.);
            if *w == DOOR {
                draw_cube(p3(c, 45.), vec3(w.w, 90., w.h), None, Color::new(0.95, 0.9, 0.85, 0.35 + 0.12 * (clock * 3.).sin()));
            } else {
                draw_cube(p3(c, 35.), vec3(w.w, 70., w.h), None, Color::from_rgba(70, 64, 74, 255));
                draw_cube_wires(p3(c, 35.), vec3(w.w, 70., w.h), Color::from_rgba(40, 36, 44, 255));
            }
        }
        // shrine + flame
        disc(p3(SHRINE, 0.5), 95. + 6. * (clock * 4.).sin(), Color::new(1., 0.5, 0.1, 0.12));
        shrine.draw(p3(SHRINE, 0.), 0.3, MS, None);
        for i in 0..3 {
            let fl = (clock * 9. + i as f32 * 2.).sin();
            draw_sphere(p3(SHRINE, 28. + i as f32 * 9. + fl * 3.), 9. - i as f32 * 2.5, None,
                        if i == 0 { Color::from_rgba(255, 120, 20, 255) } else { Color::from_rgba(255, 190, 60, 255) });
        }
        // dropped ash
        if let Some((p, _)) = dropped {
            draw_sphere(p3(p, 12. + 4. * (clock * 4.).sin()), 9., None, Color::new(0.4, 1., 0.7, 0.85));
            disc(p3(p, 0.6), 22., Color::new(0.4, 1., 0.7, 0.25));
        }
        // foes
        for f in foes.iter().filter(|f| !f.dead) {
            if f.st == 2 {
                if f.charge {
                    let n = f.dir.perp() * 40.;
                    let e = f.pos + f.dir * 340.;
                    let col = Color::new(1., 0.1, 0.1, 0.25);
                    draw_mesh(&Mesh { vertices: vec![
                        Vertex::new(f.pos.x + n.x, 0.8, f.pos.y + n.y, 0., 0., col), Vertex::new(f.pos.x - n.x, 0.8, f.pos.y - n.y, 0., 0., col),
                        Vertex::new(e.x - n.x, 0.8, e.y - n.y, 0., 0., col), Vertex::new(e.x + n.x, 0.8, e.y + n.y, 0., 0., col)],
                        indices: vec![0, 1, 2, 0, 2, 3], texture: None });
                } else {
                    let (c, rr, tot) = if f.boss { (f.pos + f.dir * 60., 120., 0.8) } else { (f.pos + f.dir * 35., 42., 0.55) };
                    disc(p3(c, 0.8), rr, Color::new(1., 0.1, 0.1, 0.18));
                    disc(p3(c, 1.0), rr * (1. - f.t.max(0.) / tot), Color::new(1., 0.2, 0.1, 0.35));
                }
            }
            if f.st == 3 && !f.charge {
                let c = f.pos + f.dir * if f.boss { 60. } else { 35. };
                disc(p3(c, 1.2), if f.boss { 120. } else { 42. }, Color::new(1., 0.6, 0.2, 0.5));
            }
            let tint = if f.flash > 0. { Some(WHITE) } else { None };
            // windup: lean back; strike: lunge
            let lean = match f.st { 2 => -6., 3 => 8., _ => 0. };
            let at = p3(f.pos + f.dir * lean, 0.);
            if f.boss {
                warden.draw(at, yaw_of(f.dir), MS * 1.25, tint);
            } else {
                let bob = if f.st == 1 { (clock * 10.).sin().abs() * 3. } else { 0. };
                husk.draw(at + vec3(0., bob, 0.), yaw_of(f.dir), MS, tint);
                if f.hp < f.max {
                    let k = f.hp / f.max;
                    draw_cube(p3(f.pos, 52.), vec3(36., 3., 3.), None, Color::new(0., 0., 0., 0.7));
                    draw_cube(p3(f.pos - vec2(18. * (1. - k), 0.), 52.5), vec3(36. * k, 3.5, 3.5), None, RED);
                }
            }
        }
        // player
        if dead_t <= 0. {
            let iframe = roll > 0.05 && roll < 0.38;
            let yaw = yaw_of(face);
            let mut at = p3(pos, 0.);
            if roll > 0. { at.y = (roll / 0.42 * std::f32::consts::PI).sin() * 8.; }
            disc(p3(pos, 0.5), 16., Color::new(0., 0., 0., 0.35));
            knight.draw(at, yaw, MS, if iframe { Some(Color::new(0.75, 0.75, 0.9, 0.6)) } else { None });
            let off = if atk > 0. { 1.3 - (1. - atk / 0.4) * 2.6 } else { -0.5 };
            let sy = yaw + off;
            let (s, c) = sy.sin_cos();
            let (ys, yc) = yaw.sin_cos();
            let right = vec3(yc, 0., -ys) * 14.;
            let hand = at + vec3(0., 30., 0.) + if atk > 0. { vec3(-s, 0., -c) * 10. } else { right };
            sword.draw(hand, sy, MS, None);
            if heal > 0. { disc(at + vec3(0., 1., 0.), 26., Color::new(1., 0.65, 0.2, 0.35)); }
        }
        set_default_camera();
        // ---------- HUD ----------
        if hurt_flash > 0. { draw_rectangle(0., 0., sw, sh, Color::new(0.6, 0., 0., hurt_flash)); }
        let u = b * 0.5;
        bar(u, u, sw * 0.4, u * 0.45, hp / 100., Color::from_rgba(180, 30, 30, 255));
        bar(u, u * 1.6, sw * 0.3, u * 0.35, sta / 100., Color::from_rgba(60, 160, 70, 255));
        let fs = u * 0.75;
        draw_text(&format!("Flasks {}   Ash {}", flasks, ash), u, u * 2.9, fs, Color::from_rgba(230, 210, 170, 255));
        if let Some(bo) = foes.iter().find(|f| f.boss) {
            if boss_fight && !bo.dead {
                centered("Cinder Warden", sh - u * 2.3, fs, WHITE);
                bar(sw * 0.2, sh - u * 1.9, sw * 0.6, u * 0.4, bo.hp / bo.max, Color::from_rgba(200, 60, 20, 255));
            }
        }
        // touch controls
        let ghost = Color::new(1., 1., 1., 0.18);
        let txt = Color::new(1., 1., 1., 0.85);
        for (p, rad, label) in [(btn_atk, b, "ATK"), (btn_roll, b * 0.8, "ROLL"), (btn_heal, b * 0.8, "HEAL")] {
            draw_circle(p.x, p.y, rad, ghost);
            draw_circle_lines(p.x, p.y, rad, 2., Color::new(1., 1., 1., 0.4));
            let d = measure_text(label, None, (fs * 0.9) as u16, 1.0);
            draw_text(label, p.x - d.width / 2., p.y + d.height / 2., fs * 0.9, txt);
        }
        if near_shrine {
            draw_circle(btn_rest.x, btn_rest.y, b * 0.8, Color::new(1., 0.55, 0.1, 0.35));
            let d = measure_text("REST", None, (fs * 0.9) as u16, 1.0);
            draw_text("REST", btn_rest.x - d.width / 2., btn_rest.y + d.height / 2., fs * 0.9, txt);
        }
        if let Some((_, o, c)) = stick {
            draw_circle_lines(o.x, o.y, b * 0.9, 2., Color::new(1., 1., 1., 0.35));
            let k = o + (c - o).clamp_length_max(b * 0.9);
            draw_circle(k.x, k.y, b * 0.35, Color::new(1., 1., 1., 0.3));
        }
        // messages
        if msg.1 > 0. && started { centered(&msg.0, sh * 0.25, fs * 1.4, Color::new(0.95, 0.85, 0.6, msg.1.min(1.))); }
        if dead_t > 0. {
            draw_rectangle(0., sh * 0.4, sw, sh * 0.16, Color::new(0., 0., 0., 0.7));
            centered("THE ASH TAKES YOU", sh * 0.5, fs * 2.2, Color::from_rgba(170, 20, 20, 255));
        }
        if won {
            draw_rectangle(0., sh * 0.38, sw, sh * 0.22, Color::new(0., 0., 0., 0.7));
            centered("VOW FULFILLED", sh * 0.48, fs * 2.2, Color::from_rgba(240, 200, 90, 255));
            centered("Tap to begin anew", sh * 0.56, fs, WHITE);
        }
        if !started {
            draw_rectangle(0., 0., sw, sh, Color::new(0., 0., 0., 0.75));
            centered("ASHEN VOW", sh * 0.35, fs * 3., Color::from_rgba(240, 160, 60, 255));
            centered("Left side: move   ATK / ROLL / HEAL on the right", sh * 0.5, fs * 0.9, WHITE);
            centered("Rolling avoids damage. Rest at the flame.", sh * 0.57, fs * 0.9, WHITE);
            centered("Tap to begin", sh * 0.7, fs * 1.3, YELLOW);
        }
        next_frame().await
    }
}
