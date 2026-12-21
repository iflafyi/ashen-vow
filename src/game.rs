// Game simulation: player, foes, bosses, projectiles, hazards, progression.
use crate::audio::Sfx;
use crate::gfx::{burst, Particle};
use crate::level::{FoeKind, Level, Models, AREAS, CELL};
use crate::save::Save;
use macroquad::prelude::*;

#[derive(Default, Clone)]
pub struct Input {
    pub mv: Vec2,
    pub atk: bool,
    pub heavy: bool,
    pub roll: bool,
    pub heal: bool,
    pub lock: bool,
    pub act: bool,
    /// First-person view: direction the camera looks (world xz). Zero = face the move direction.
    pub aim: Vec2,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Act {
    None,
    Light(u8),
    Heavy,
    Roll,
    Heal,
    Stagger,
}

pub struct Player {
    pub pos: Vec2,
    pub face: Vec2,
    pub hp: f32,
    pub sta: f32,
    pub flasks: u32,
    pub act: Act,
    pub t: f32,   // elapsed in current action
    pub dur: f32, // duration of current action
    pub queued: bool,
    pub roll_dir: Vec2,
    pub regen: f32,
    pub swing: u32,
    pub hit_done: bool,
    pub walk: f32,
    pub moving: f32,
    pub lock: Option<usize>,
    pub hurt_flash: f32,
    pub knock: Vec2,
    pub healed: bool,
    pub lava_t: f32,
}

impl Player {
    pub fn iframe(&self) -> bool {
        self.act == Act::Roll && self.t > 0.03 && self.t < 0.36
    }
}

#[derive(Clone)]
pub struct Foe {
    pub kind: FoeKind,
    pub pos: Vec2,
    pub home: Vec2,
    pub hp: f32,
    pub max: f32,
    pub st: u8, // 0 idle 1 chase 2 windup 3 active 4 recover 5 stagger
    pub t: f32,
    pub tt: f32, // elapsed in state
    pub dir: Vec2,
    pub yaw_dir: Vec2,
    pub atk: u8,
    pub hits: u8,
    pub hit_swing: u32,
    pub dead: bool,
    pub death_t: f32,
    pub flash: f32,
    pub walk: f32,
    pub cd: f32,
    pub cd2: f32,
    pub poise: f32,
    pub target: Vec2,
    pub phase2: bool,
    pub summoned: bool,
    pub hop: f32,
}

pub fn is_boss(k: FoeKind) -> bool {
    matches!(k, FoeKind::Warden | FoeKind::Abbot | FoeKind::King)
}

pub fn radius(k: FoeKind) -> f32 {
    match k {
        FoeKind::Husk | FoeKind::Archer => 18.,
        FoeKind::Brute => 26.,
        FoeKind::Warden => 42.,
        FoeKind::Abbot => 34.,
        FoeKind::King => 40.,
    }
}

pub fn boss_name(k: FoeKind) -> &'static str {
    match k {
        FoeKind::Warden => "Cinder Warden",
        FoeKind::Abbot => "The Rotted Abbot",
        FoeKind::King => "The Ashen King",
        _ => "",
    }
}

fn base_hp(k: FoeKind) -> f32 {
    match k {
        FoeKind::Husk => 60.,
        FoeKind::Archer => 45.,
        FoeKind::Brute => 230.,
        FoeKind::Warden => 800.,
        FoeKind::Abbot => 900.,
        FoeKind::King => 1400.,
    }
}

fn ash_of(k: FoeKind) -> u32 {
    match k {
        FoeKind::Husk => 45,
        FoeKind::Archer => 65,
        FoeKind::Brute => 170,
        FoeKind::Warden => 1600,
        FoeKind::Abbot => 3000,
        FoeKind::King => 6000,
    }
}

pub fn new_foe(k: FoeKind, p: Vec2, area: usize) -> Foe {
    let hp = base_hp(k) * if is_boss(k) { 1.0 } else { 1.0 + 0.4 * area as f32 };
    Foe {
        kind: k,
        pos: p,
        home: p,
        hp,
        max: hp,
        st: 0,
        t: 0.,
        tt: 0.,
        dir: vec2(0., 1.),
        yaw_dir: vec2(0., 1.),
        atk: 0,
        hits: 0,
        hit_swing: 0,
        dead: false,
        death_t: 0.,
        flash: 0.,
        walk: 0.,
        cd: 1.5,
        cd2: 6.,
        poise: 0.,
        target: p,
        phase2: false,
        summoned: false,
        hop: 0.,
    }
}

pub struct Proj {
    pub pos: Vec2,
    pub vel: Vec2,
    pub dmg: f32,
    pub life: f32,
    pub orb: bool,
}

pub struct Hazard {
    pub pos: Vec2,
    pub r: f32,
    pub warn: f32,
    pub active: f32,
    pub dmg: f32,
    pub hit: bool,
    pub ring: bool, // expanding ring (pos=centre, r=current radius)
    pub max_r: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Title,
    Play,
    Rest,
    Dead,
    Fade, // to next area
    Victory,
}

pub struct Game {
    pub save: Save,
    pub lv: Level,
    pub p: Player,
    pub foes: Vec<Foe>,
    pub projs: Vec<Proj>,
    pub hazards: Vec<Hazard>,
    pub parts: Vec<Particle>,
    pub boss_fight: bool,
    pub mode: Mode,
    pub mode_t: f32,
    pub msg: (String, f32),
    pub banner: (String, String, f32),
    pub shake: f32,
    pub clock: f32,
    pub sfx: Vec<(Sfx, f32)>,
    pub has_save: bool,
}

pub fn max_hp(s: &Save) -> f32 {
    100. + 14. * (s.vig as f32 - 1.)
}
pub fn max_sta(s: &Save) -> f32 {
    100. + 10. * (s.end as f32 - 1.)
}
pub fn power(s: &Save) -> f32 {
    24. + 4. * (s.str_ as f32 - 1.) + 7. * s.weapon as f32
}
pub fn level_cost(s: &Save) -> u32 {
    let l = s.level_no();
    150 + 80 * l + 15 * l * l
}

impl Game {
    pub fn new(models: &Models) -> Game {
        let save = Save::load();
        let has_save = save.is_some();
        let save = save.unwrap_or_else(Save::new_game);
        let lv = Level::build(save.level, models);
        let mut g = Game {
            p: Player {
                pos: lv.start,
                face: vec2(1., 0.),
                hp: 100.,
                sta: 100.,
                flasks: 3,
                act: Act::None,
                t: 0.,
                dur: 0.,
                queued: false,
                roll_dir: Vec2::X,
                regen: 0.,
                swing: 0,
                hit_done: false,
                walk: 0.,
                moving: 0.,
                lock: None,
                hurt_flash: 0.,
                knock: Vec2::ZERO,
                healed: false,
                lava_t: 0.,
            },
            save,
            lv,
            foes: vec![],
            projs: vec![],
            hazards: vec![],
            parts: vec![],
            boss_fight: false,
            mode: Mode::Title,
            mode_t: 0.,
            msg: (String::new(), 0.),
            banner: (String::new(), String::new(), 0.),
            shake: 0.,
            clock: 0.,
            sfx: vec![],
            has_save,
        };
        g.respawn(models, false);
        g
    }

    pub fn say(&mut self, s: &str, t: f32) {
        self.msg = (s.to_string(), t);
    }

    pub fn snd(&mut self, s: Sfx, v: f32) {
        self.sfx.push((s, v));
    }

    pub fn spawn_point(&self) -> Vec2 {
        if self.lv.shrines.is_empty() {
            return self.lv.start;
        }
        let i = self.save.shrine.min(self.lv.shrines.len() - 1);
        self.lv.shrines[i] + vec2(0., 55.)
    }

    pub fn reset_foes(&mut self) {
        let area = self.lv.idx;
        let beaten = self.save.bosses & (1 << area) != 0;
        self.foes = self
            .lv
            .spawns
            .iter()
            .filter(|(k, _)| !(is_boss(*k) && beaten))
            .map(|(k, p)| new_foe(*k, *p, area))
            .collect();
        self.projs.clear();
        self.hazards.clear();
        self.boss_fight = false;
        self.p.lock = None;
    }

    /// Put the player at the current checkpoint with full resources.
    pub fn respawn(&mut self, _models: &Models, at_start: bool) {
        self.p.pos = if at_start { self.lv.start } else { self.spawn_point() };
        self.p.hp = max_hp(&self.save);
        self.p.sta = max_sta(&self.save);
        self.p.flasks = self.save.flasks_max;
        self.p.act = Act::None;
        self.p.knock = Vec2::ZERO;
        self.reset_foes();
    }

    pub fn new_game(&mut self, models: &Models) {
        Save::wipe();
        self.save = Save::new_game();
        self.lv = Level::build(0, models);
        self.respawn(models, true);
        self.enter_area_banner();
        self.save.store();
        self.has_save = true;
    }

    pub fn enter_area_banner(&mut self) {
        self.banner = (AREAS[self.lv.idx].name.to_uppercase(), format!("Area {} of 3", self.lv.idx + 1), 3.5);
    }

    pub fn near_shrine(&self) -> Option<usize> {
        if self.boss_fight {
            return None;
        }
        self.lv.shrines.iter().position(|s| s.distance(self.p.pos) < 95.)
    }

    pub fn exit_pos(&self) -> Option<Vec2> {
        if self.save.bosses & (1 << self.lv.idx) != 0 {
            Some(self.lv.arena_center)
        } else {
            None
        }
    }

    pub fn rest(&mut self, models: &Models, idx: usize) {
        self.save.shrine = idx;
        let sp = self.spawn_point();
        self.respawn(models, false);
        self.p.pos = sp;
        self.save.store();
        self.snd(Sfx::Rest, 0.7);
        self.mode = Mode::Rest;
        self.mode_t = 0.;
    }

    pub fn level_up(&mut self, stat: u8) -> bool {
        let c = level_cost(&self.save);
        if self.save.ash < c {
            return false;
        }
        self.save.ash -= c;
        match stat {
            0 => self.save.vig += 1,
            1 => self.save.end += 1,
            _ => self.save.str_ += 1,
        }
        self.p.hp = max_hp(&self.save);
        self.p.sta = max_sta(&self.save);
        self.save.store();
        self.snd(Sfx::LevelUp, 0.7);
        true
    }

    fn hurt_player(&mut self, dmg: f32, from: Vec2) -> bool {
        if self.p.iframe() || self.mode != Mode::Play || self.p.hp <= 0. {
            return false;
        }
        let scale = 1.0 + 0.18 * self.lv.idx as f32;
        self.p.hp -= dmg * scale;
        self.p.act = Act::Stagger;
        self.p.t = 0.;
        self.p.dur = 0.3;
        self.p.queued = false;
        self.p.hurt_flash = 0.35;
        self.p.knock = (self.p.pos - from).normalize_or_zero() * 260.;
        self.shake = self.shake.max(0.35);
        let at = vec3(self.p.pos.x, 30., self.p.pos.y);
        burst(&mut self.parts, at, 14, Color::new(0.7, 0.05, 0.05, 1.), 160., 3., 400., 0.6);
        self.snd(Sfx::Hurt, 0.8);
        if self.p.hp <= 0. {
            self.p.hp = 0.;
            self.die();
        }
        true
    }

    fn die(&mut self) {
        self.mode = Mode::Dead;
        self.mode_t = 0.;
        self.save.deaths += 1;
        self.save.dropped = if self.save.ash > 0 { Some((self.lv.idx, self.p.pos.x, self.p.pos.y, self.save.ash)) } else { None };
        self.save.ash = 0;
        self.save.store();
        self.snd(Sfx::Death, 0.9);
    }

    pub fn update(&mut self, inp: &Input, dt: f32, models: &Models) {
        self.clock += dt;
        self.mode_t += dt;
        self.msg.1 -= dt;
        self.banner.2 -= dt;
        self.shake = (self.shake - dt * 1.5).max(0.);
        self.p.hurt_flash -= dt;
        crate::gfx::update_particles(&mut self.parts, dt);
        self.ambient_particles(dt);

        match self.mode {
            Mode::Dead => {
                if self.mode_t > 3.2 {
                    self.mode = Mode::Play;
                    self.respawn(models, false);
                }
                self.update_foes(dt, false);
                return;
            }
            Mode::Fade => {
                if self.mode_t > 1.2 {
                    let next = self.lv.idx + 1;
                    if next >= AREAS.len() {
                        self.mode = Mode::Victory;
                        self.mode_t = 0.;
                        self.snd(Sfx::Victory, 0.8);
                    } else {
                        self.save.level = next;
                        self.save.shrine = 0;
                        self.lv = Level::build(next, models);
                        self.respawn(models, true);
                        self.save.store();
                        self.enter_area_banner();
                        self.mode = Mode::Play;
                        self.mode_t = 0.;
                    }
                }
                return;
            }
            Mode::Play => {}
            _ => return,
        }

        self.update_player(inp, dt, models);
        self.update_foes(dt, true);
        self.update_projs(dt);
        self.update_hazards(dt);
    }

    fn ambient_particles(&mut self, dt: f32) {
        // embers drifting up from shrines, braziers and lava
        let n = (dt * 30.) as usize + if rand::gen_range(0., 1.) < (dt * 30.).fract() { 1 } else { 0 };
        for _ in 0..n {
            let c = self.p.pos + vec2(rand::gen_range(-700., 700.), rand::gen_range(-500., 400.));
            let src = if self.lv.is_lava(c) {
                Some(vec3(c.x, 0., c.y))
            } else {
                self.lv
                    .lights
                    .iter()
                    .filter(|l| vec2(l.x, l.z).distance(self.p.pos) < 700.)
                    .nth(rand::gen_range(0, 12))
                    .map(|l| vec3(l.x + rand::gen_range(-12., 12.), l.y - 10., l.z + rand::gen_range(-12., 12.)))
            };
            if let Some(s) = src {
                let life = rand::gen_range(1.2, 2.6);
                self.parts.push(Particle {
                    pos: s,
                    vel: vec3(rand::gen_range(-12., 12.), rand::gen_range(30., 70.), rand::gen_range(-12., 12.)),
                    life,
                    max: life,
                    size: rand::gen_range(1.2, 2.6),
                    col: Color::new(1., rand::gen_range(0.35, 0.7), 0.1, 1.),
                    grav: -6.,
                });
            }
        }
        // drifting ash flakes everywhere
        if rand::gen_range(0., 1.) < dt * 12. {
            let c = self.p.pos + vec2(rand::gen_range(-600., 600.), rand::gen_range(-450., 300.));
            let life = 4.;
            self.parts.push(Particle {
                pos: vec3(c.x, rand::gen_range(60., 160.), c.y),
                vel: vec3(rand::gen_range(10., 30.), -12., rand::gen_range(-6., 6.)),
                life,
                max: life,
                size: 1.4,
                col: Color::new(0.75, 0.72, 0.7, 0.8),
                grav: 0.,
            });
        }
    }

    fn update_player(&mut self, inp: &Input, dt: f32, models: &Models) {
        let msta = max_sta(&self.save);
        let p = &mut self.p;
        p.t += dt;
        p.regen -= dt;
        let mut events: Vec<(Sfx, f32)> = vec![];

        // lock-on
        if inp.lock {
            if p.lock.is_some() {
                p.lock = None;
            } else {
                let mut best: Option<(usize, f32)> = None;
                for (i, f) in self.foes.iter().enumerate() {
                    if f.dead || (is_boss(f.kind) && !self.boss_fight) {
                        continue;
                    }
                    let d = f.pos.distance(p.pos);
                    if d < 520. && best.map_or(true, |b| d < b.1) {
                        best = Some((i, d));
                    }
                }
                p.lock = best.map(|b| b.0);
            }
        }
        if let Some(i) = p.lock {
            if self.foes.get(i).map_or(true, |f| f.dead || f.pos.distance(p.pos) > 650.) {
                p.lock = None;
            }
        }
        let lock_dir = p.lock.map(|i| (self.foes[i].pos - p.pos).normalize_or_zero());

        let free = matches!(p.act, Act::None);
        let mv = inp.mv;
        if inp.aim != Vec2::ZERO {
            // first person: the body always faces where the camera looks (attacks commit early)
            let early = matches!(p.act, Act::Light(_) | Act::Heavy) && p.t < 0.12;
            if free || early || matches!(p.act, Act::Heal | Act::Stagger) {
                p.face = inp.aim.normalize();
            }
        } else if mv.length() > 0.1 && (free || p.act == Act::Heal) {
            p.face = mv.normalize();
        }
        if let Some(d) = lock_dir {
            if matches!(p.act, Act::None | Act::Heal) || (matches!(p.act, Act::Light(_) | Act::Heavy) && p.t < 0.1) {
                p.face = d;
            }
        }

        // finish current action
        if p.act != Act::None && p.t >= p.dur {
            let was = p.act;
            p.act = Act::None;
            if let Act::Light(n) = was {
                if p.queued && p.sta >= 8. {
                    let nn = (n + 1) % 3;
                    p.act = Act::Light(nn);
                    p.t = 0.;
                    p.dur = if nn == 2 { 0.5 } else { 0.4 };
                    p.sta -= 18.;
                    p.regen = 0.6;
                    p.swing += 1;
                    p.hit_done = false;
                    if inp.aim != Vec2::ZERO && lock_dir.is_none() {
                        p.face = inp.aim.normalize();
                    } else if mv.length() > 0.1 && lock_dir.is_none() {
                        p.face = mv.normalize();
                    }
                    events.push((Sfx::Swing, 0.6));
                }
            }
            p.queued = false;
        }
        if let Act::Light(_) = p.act {
            if inp.atk && p.t > 0.12 {
                p.queued = true;
            }
        }

        // start new actions
        if p.act == Act::None {
            if inp.roll && p.sta >= 10. {
                p.act = Act::Roll;
                p.t = 0.;
                p.dur = 0.45;
                p.sta -= 22.;
                p.regen = 0.55;
                p.roll_dir = if mv.length() > 0.1 { mv.normalize() } else { p.face };
                p.face = p.roll_dir;
                events.push((Sfx::Roll, 0.5));
            } else if inp.atk && p.sta >= 8. {
                p.act = Act::Light(0);
                p.t = 0.;
                p.dur = 0.4;
                p.sta -= 18.;
                p.regen = 0.6;
                p.swing += 1;
                p.hit_done = false;
                events.push((Sfx::Swing, 0.6));
            } else if inp.heavy && p.sta >= 12. {
                p.act = Act::Heavy;
                p.t = 0.;
                p.dur = 0.78;
                p.sta -= 32.;
                p.regen = 0.8;
                p.swing += 1;
                p.hit_done = false;
                events.push((Sfx::Heavy, 0.7));
            } else if inp.heal && p.flasks > 0 {
                p.act = Act::Heal;
                p.t = 0.;
                p.dur = 1.0;
                p.flasks -= 1;
                p.healed = false;
            }
        }

        // movement
        let spd = match p.act {
            Act::None => 215.,
            Act::Heal => 70.,
            _ => 0.,
        };
        let mut vel = mv * spd;
        match p.act {
            Act::Roll => {
                let k = 1. - (p.t / p.dur).min(1.);
                vel = p.roll_dir * (220. + 380. * k);
            }
            Act::Light(n) => {
                if p.t > 0.08 && p.t < 0.2 {
                    vel = p.face * if n == 2 { 260. } else { 140. };
                }
            }
            Act::Heavy => {
                if p.t > 0.32 && p.t < 0.45 {
                    vel = p.face * 220.;
                }
            }
            _ => {}
        }
        vel += p.knock;
        p.knock *= (1. - dt * 8.).max(0.);
        p.moving = if mv.length() > 0.1 && spd > 0. { mv.length() } else { 0. };
        p.walk += vel.length() * dt * 0.045;
        p.pos += vel * dt;
        for f in self.foes.iter().filter(|f| !f.dead) {
            let r = 18. + radius(f.kind) * 0.8;
            let d = p.pos - f.pos;
            if d.length() < r && d.length() > 0.01 && p.act != Act::Roll {
                p.pos = f.pos + d.normalize() * r;
            }
        }
        // walls last so bodies can never shove the player into them
        self.lv.push_out(&mut p.pos, 18., self.boss_fight);

        // heal
        if p.act == Act::Heal && !p.healed && p.t > 0.6 {
            p.healed = true;
            p.hp = (p.hp + max_hp(&self.save) * 0.5).min(max_hp(&self.save));
            events.push((Sfx::Heal, 0.6));
            burst(&mut self.parts, vec3(p.pos.x, 30., p.pos.y), 20, Color::new(1., 0.7, 0.25, 1.), 90., 2.5, -40., 1.0);
        }
        if p.regen <= 0. && !matches!(p.act, Act::Roll | Act::Light(_) | Act::Heavy) {
            p.sta = (p.sta + 62. * dt).min(msta);
        }

        // lava
        p.lava_t -= dt;
        if self.lv.is_lava(p.pos) && p.act != Act::Roll && p.lava_t <= 0. {
            p.lava_t = 0.5;
            p.hp -= 9.;
            p.hurt_flash = 0.2;
            burst(&mut self.parts, vec3(p.pos.x, 5., p.pos.y), 8, Color::new(1., 0.5, 0.1, 1.), 120., 2., 200., 0.5);
            if p.hp <= 0. {
                p.hp = 0.;
                self.sfx.extend(events);
                self.die();
                return;
            }
        }

        // sword hits
        let (win, reach, mult, arc) = match p.act {
            Act::Light(2) => ((0.16, 0.3), 58., 1.3, 0.55),
            Act::Light(_) => ((0.13, 0.26), 50., 1.0, 0.0),
            Act::Heavy => ((0.42, 0.56), 62., 2.1, 0.2),
            _ => ((9., 9.), 0., 0., 0.),
        };
        if p.t > win.0 && p.t < win.1 {
            let dmg = power(&self.save) * mult;
            let swing = p.swing;
            let (pp, face) = (p.pos, p.face);
            let heavy = p.act == Act::Heavy;
            let mut killed: Vec<usize> = vec![];
            let mut hit_any = false;
            for (i, f) in self.foes.iter_mut().enumerate().filter(|(_, f)| !f.dead && f.hit_swing != swing) {
                let r = radius(f.kind);
                let to = f.pos - pp;
                let d = to.length();
                let ok = d < reach + r + 22. && (d < r + 10. || to.normalize_or_zero().dot(face) > arc - 0.35);
                if !ok {
                    continue;
                }
                f.hit_swing = swing;
                f.hp -= dmg;
                f.flash = 0.12;
                hit_any = true;
                let at = vec3(f.pos.x, 35. + r * 0.4, f.pos.y);
                burst(&mut self.parts, at, 10, Color::new(1., 0.85, 0.5, 1.), 220., 2., 300., 0.35);
                burst(&mut self.parts, at, 6, Color::new(0.25, 0.22, 0.2, 1.), 120., 3., 200., 0.6);
                // stagger rules
                f.poise += if heavy { 2.0 } else { 1.0 };
                let thresh = match f.kind {
                    FoeKind::Husk | FoeKind::Archer => 0.5,
                    FoeKind::Brute => 3.5,
                    _ => 9.,
                };
                if f.poise >= thresh && f.hp > 0. {
                    f.poise = 0.;
                    f.st = 5;
                    f.t = if is_boss(f.kind) { 1.2 } else { 0.55 };
                    f.tt = 0.;
                    if !is_boss(f.kind) {
                        f.pos += face * 12.;
                    }
                }
                if f.hp <= 0. {
                    killed.push(i);
                }
            }
            if hit_any {
                events.push((Sfx::Hit, 0.8));
                self.shake = self.shake.max(if heavy { 0.3 } else { 0.15 });
            }
            for i in killed {
                self.kill(i, &mut events);
            }
        }

        // boss arena
        let boss_alive = self.foes.iter().any(|f| is_boss(f.kind) && !f.dead);
        if !self.boss_fight && boss_alive && self.p.pos.x > self.lv.arena_x + 26. {
            self.boss_fight = true;
            if let Some(b) = self.foes.iter().find(|f| is_boss(f.kind)) {
                self.banner = (boss_name(b.kind).to_uppercase(), "".into(), 3.0);
            }
            events.push((Sfx::Door, 0.9));
        }

        // dropped ash
        if let Some((l, x, y, a)) = self.save.dropped {
            if l == self.lv.idx && vec2(x, y).distance(self.p.pos) < 40. {
                self.save.ash += a;
                self.save.dropped = None;
                self.say("Ash recovered", 2.0);
                events.push((Sfx::Pickup, 0.7));
            }
        }
        // pickups
        let mut got: Option<(String, char)> = None;
        for pk in &self.lv.pickups {
            if !self.save.picked.contains(&pk.id) && pk.pos.distance(self.p.pos) < 38. {
                got = Some((pk.id.clone(), pk.kind));
            }
        }
        if let Some((id, k)) = got {
            self.save.picked.push(id);
            if k == 'f' {
                self.save.flasks_max = (self.save.flasks_max + 1).min(8);
                self.p.flasks += 1;
                self.say("Flask Shard: +1 flask", 3.0);
            } else {
                self.save.weapon += 1;
                self.say("Vow Ember: sword strengthened", 3.0);
            }
            self.save.store();
            events.push((Sfx::Pickup, 0.8));
        }
        // exit portal
        if let Some(e) = self.exit_pos() {
            if e.distance(self.p.pos) < 45. {
                self.mode = Mode::Fade;
                self.mode_t = 0.;
                events.push((Sfx::Rest, 0.6));
            }
        }
        // shrine interaction
        if inp.act {
            if let Some(i) = self.near_shrine() {
                self.sfx.extend(events);
                self.rest(models, i);
                return;
            }
        }
        self.sfx.extend(events);
    }

    fn kill(&mut self, i: usize, events: &mut Vec<(Sfx, f32)>) {
        let f = &mut self.foes[i];
        f.dead = true;
        f.death_t = 0.;
        let k = f.kind;
        let at = vec3(f.pos.x, 30., f.pos.y);
        if !f.summoned {
            self.save.ash += ash_of(k);
        }
        burst(&mut self.parts, at, if is_boss(k) { 120 } else { 30 }, Color::new(0.35, 0.32, 0.3, 1.), 180., 3., 120., 1.2);
        burst(&mut self.parts, at, if is_boss(k) { 80 } else { 12 }, Color::new(1., 0.55, 0.15, 1.), 240., 2., 80., 1.0);
        events.push((Sfx::Kill, 0.8));
        if is_boss(k) {
            self.boss_fight = false;
            self.save.bosses |= 1 << self.lv.idx;
            self.hazards.clear();
            self.projs.clear();
            for f in self.foes.iter_mut().filter(|f| f.summoned) {
                f.dead = true;
            }
            self.banner = ("VICTORY ACHIEVED".into(), format!("{} has fallen", boss_name(k)), 4.0);
            self.say("A path of embers opens...", 4.0);
            self.save.store();
            events.push((Sfx::Victory, 0.9));
            self.shake = 0.8;
        }
    }

    fn update_foes(&mut self, dt: f32, active: bool) {
        let pp = self.p.pos;
        let area = self.lv.idx;
        let mut dmg_events: Vec<(f32, Vec2)> = vec![];
        let mut new_projs: Vec<Proj> = vec![];
        let mut new_haz: Vec<Hazard> = vec![];
        let mut sounds: Vec<(Sfx, f32)> = vec![];
        let mut summon: Vec<Vec2> = vec![];
        let mut shake = 0.0f32;
        let adds = self.foes.iter().filter(|f| f.summoned && !f.dead).count();
        let arena_x = self.lv.arena_x;
        let boss_fight = self.boss_fight;
        let iframe = self.p.iframe();
        for idx in 0..self.foes.len() {
            let f = &mut self.foes[idx];
            if f.dead {
                f.death_t += dt;
                continue;
            }
            f.flash -= dt;
            f.poise = (f.poise - dt * 0.4).max(0.);
            f.cd -= dt;
            f.cd2 -= dt;
            f.hop = (f.hop - dt * 3.).max(0.);
            if !active {
                continue;
            }
            let boss = is_boss(f.kind);
            if boss && !boss_fight {
                // bosses wait at home
                f.st = 0;
                f.pos = f.home;
                continue;
            }
            if !boss && pp.x > arena_x && boss_fight {
                // regular foes do not follow into the arena
                if f.st == 1 {
                    f.st = 0;
                }
            }
            if boss && !f.phase2 && f.hp < f.max * 0.5 {
                f.phase2 = true;
                sounds.push((Sfx::Slam, 0.9));
                shake = shake.max(0.6);
            }
            let rage = if f.phase2 { 1.3 } else { 1.0 };
            let to = pp - f.pos;
            let d = to.length().max(0.1);
            f.t -= dt * rage;
            f.tt += dt * rage;
            let r = radius(f.kind);
            let speed = match f.kind {
                FoeKind::Husk => 118.,
                FoeKind::Archer => 100.,
                FoeKind::Brute => 80.,
                FoeKind::Warden => 100.,
                FoeKind::Abbot => 70.,
                FoeKind::King => 115.,
            } * rage;
            let mut moving = false;
            match f.st {
                0 => {
                    let aggro = match f.kind {
                        FoeKind::Archer => 420.,
                        _ => 330.,
                    };
                    if boss || (d < aggro && self.lv.sight(f.pos, pp) && !(pp.x > arena_x && boss_fight)) {
                        f.st = 1;
                        f.t = 0.;
                        f.tt = 0.;
                    } else if f.pos.distance(f.home) > 10. {
                        let h = (f.home - f.pos).normalize_or_zero();
                        f.pos += h * speed * 0.5 * dt;
                        f.dir = h;
                        moving = true;
                    }
                }
                1 => {
                    f.dir = to / d;
                    if !boss && (d > 700. || (pp.x > arena_x && boss_fight)) {
                        f.st = 0;
                    }
                    // choose attack
                    let mut pick: Option<(u8, f32)> = None; // (atk, windup)
                    match f.kind {
                        FoeKind::Husk => {
                            if d < 58. {
                                pick = Some((0, 0.55));
                            }
                        }
                        FoeKind::Archer => {
                            if d < 55. {
                                pick = Some((1, 0.45));
                            } else if d < 480. && f.cd <= 0. && self.lv.sight(f.pos, pp) {
                                pick = Some((0, 0.75));
                            }
                        }
                        FoeKind::Brute => {
                            if d < 85. {
                                pick = Some(if rand::gen_range(0, 3) == 0 { (1, 0.6) } else { (0, 0.95) });
                            }
                        }
                        FoeKind::Warden => {
                            if f.phase2 && f.cd2 <= 0. && d < 380. {
                                pick = Some((2, 1.0));
                            } else if d < 125. {
                                pick = Some((0, 0.8));
                            } else if d > 230. && f.cd <= 0. {
                                pick = Some((1, 0.6));
                            }
                        }
                        FoeKind::Abbot => {
                            if f.cd2 <= 0. && adds < 3 {
                                pick = Some((1, 1.2));
                            } else if d < 90. {
                                pick = Some(if f.tt > 1.2 { (2, 0.5) } else { (3, 0.5) });
                            } else if f.cd <= 0. {
                                pick = Some(if f.phase2 && rand::gen_range(0, 3) == 0 { (4, 1.0) } else { (0, 0.8) });
                            }
                        }
                        FoeKind::King => {
                            if f.phase2 && f.cd2 <= 0. {
                                pick = Some(if rand::gen_range(0, 2) == 0 { (2, 0.9) } else { (3, 1.0) });
                            } else if d < 120. {
                                pick = Some((0, 0.6));
                            } else if d > 200. && f.cd <= 0. {
                                pick = Some((1, 0.55));
                            }
                        }
                    }
                    if let Some((a, w)) = pick {
                        f.st = 2;
                        f.atk = a;
                        f.t = w;
                        f.tt = 0.;
                        f.hits = 0;
                        f.target = pp;
                        if f.kind == FoeKind::Abbot && a == 2 {
                            // blink target: far side of the arena from the player
                            let c = self.lv.arena_center;
                            let side = (c - pp).normalize_or_zero();
                            f.target = c + side * 160. + vec2(rand::gen_range(-90., 90.), rand::gen_range(-90., 90.));
                        }
                    } else {
                        // movement styles
                        let want = match f.kind {
                            FoeKind::Archer => {
                                if d < 220. {
                                    -f.dir
                                } else if d > 380. {
                                    f.dir
                                } else {
                                    f.dir.perp() * (f.home.x.sin().signum())
                                }
                            }
                            FoeKind::Abbot => {
                                if d < 200. {
                                    -f.dir
                                } else if d > 330. {
                                    f.dir
                                } else {
                                    f.dir.perp()
                                }
                            }
                            _ => f.dir,
                        };
                        let s = if matches!(f.kind, FoeKind::Archer | FoeKind::Abbot) && d < 380. && d > 220. { 0.5 } else { 1.0 };
                        f.pos += want * speed * s * dt;
                        moving = true;
                    }
                }
                2 => {
                    // windup: track the player a little
                    let track = match f.kind {
                        FoeKind::King | FoeKind::Warden => 0.8,
                        FoeKind::Archer => 1.0,
                        _ => 0.5,
                    };
                    f.dir = (f.dir + (to / d - f.dir) * (track * dt * 6.).min(1.)).normalize_or_zero();
                    if (f.kind == FoeKind::King && f.atk == 1) || (f.kind == FoeKind::Warden && f.atk == 1) {
                        f.target = pp;
                    }
                    if f.t <= 0. {
                        f.st = 3;
                        f.tt = 0.;
                        f.hits = 0;
                        let (act_t, s) = match (f.kind, f.atk) {
                            (FoeKind::Husk, _) => (0.15, Sfx::Swing),
                            (FoeKind::Archer, 0) => (0.1, Sfx::Shoot),
                            (FoeKind::Archer, _) => (0.15, Sfx::Swing),
                            (FoeKind::Brute, _) => (0.2, Sfx::Slam),
                            (FoeKind::Warden, 0) => (0.2, Sfx::Slam),
                            (FoeKind::Warden, 1) => (0.65, Sfx::Heavy),
                            (FoeKind::Warden, _) => (0.3, Sfx::Slam),
                            (FoeKind::Abbot, 1) => (0.3, Sfx::Cast),
                            (FoeKind::Abbot, 2) => (0.1, Sfx::Cast),
                            (FoeKind::Abbot, 3) => (0.2, Sfx::Swing),
                            (FoeKind::Abbot, _) => (0.2, Sfx::Cast),
                            (FoeKind::King, 0) => (1.1, Sfx::Heavy),
                            (FoeKind::King, 1) => (0.7, Sfx::Heavy),
                            (FoeKind::King, _) => (0.4, Sfx::Cast),
                        };
                        f.t = act_t;
                        sounds.push((s, 0.7));
                        // instant effects at the start of the active phase
                        match (f.kind, f.atk) {
                            (FoeKind::Husk, _) => dmg_events.push(melee(f, 35., 42., 18., pp, iframe)),
                            (FoeKind::Archer, 0) => {
                                f.cd = rand::gen_range(1.8, 2.8);
                                new_projs.push(Proj { pos: f.pos + f.dir * 20., vel: f.dir * 430., dmg: 15., life: 2.0, orb: false });
                            }
                            (FoeKind::Archer, _) => dmg_events.push(melee(f, 30., 38., 12., pp, iframe)),
                            (FoeKind::Brute, 0) => {
                                dmg_events.push(melee(f, 52., 62., 34., pp, iframe));
                                shake = shake.max(0.3);
                            }
                            (FoeKind::Brute, _) => dmg_events.push(melee(f, 40., 46., 22., pp, iframe)),
                            (FoeKind::Warden, 0) => {
                                dmg_events.push(melee(f, 60., 120., 36., pp, iframe));
                                shake = shake.max(0.55);
                            }
                            (FoeKind::Warden, 2) => {
                                f.cd2 = 9.;
                                new_haz.push(Hazard { pos: f.pos, r: 30., warn: 0., active: 2.0, dmg: 28., hit: false, ring: true, max_r: 460. });
                                shake = shake.max(0.6);
                            }
                            (FoeKind::Abbot, 0) => {
                                f.cd = if f.phase2 { 1.4 } else { 2.2 };
                                let n = if f.phase2 { 5 } else { 3 };
                                for i in 0..n {
                                    let a = (i as f32 - (n - 1) as f32 * 0.5) * 0.28;
                                    let v = Vec2::from_angle(a).rotate(f.dir) * 250.;
                                    new_projs.push(Proj { pos: f.pos + f.dir * 30., vel: v, dmg: 22., life: 3.5, orb: true });
                                }
                            }
                            (FoeKind::Abbot, 1) => {
                                f.cd2 = 14.;
                                for i in 0..2 {
                                    let off = f.dir.perp() * if i == 0 { 70. } else { -70. };
                                    summon.push(f.pos + off);
                                }
                            }
                            (FoeKind::Abbot, 2) => {
                                f.pos = f.target;
                                f.tt = 0.;
                            }
                            (FoeKind::Abbot, 3) => dmg_events.push(melee(f, 50., 70., 26., pp, iframe)),
                            (FoeKind::Abbot, _) => {
                                f.cd = 2.5;
                                for i in 0..12 {
                                    let v = Vec2::from_angle(i as f32 / 12. * std::f32::consts::TAU) * 200.;
                                    new_projs.push(Proj { pos: f.pos, vel: v, dmg: 22., life: 3.5, orb: true });
                                }
                            }
                            (FoeKind::King, 2) => {
                                f.cd2 = 7.;
                                for k in -1..=1 {
                                    let dir = Vec2::from_angle(k as f32 * 0.4).rotate(f.dir);
                                    for s in 1..8 {
                                        new_haz.push(Hazard {
                                            pos: f.pos + dir * (s as f32 * 62.),
                                            r: 40.,
                                            warn: 0.7 + s as f32 * 0.09,
                                            active: 0.3,
                                            dmg: 30.,
                                            hit: false,
                                            ring: false,
                                            max_r: 0.,
                                        });
                                    }
                                }
                            }
                            (FoeKind::King, 3) => {
                                f.cd2 = 7.;
                                new_haz.push(Hazard { pos: f.pos, r: 30., warn: 0., active: 2.0, dmg: 30., hit: false, ring: true, max_r: 480. });
                                shake = shake.max(0.6);
                            }
                            _ => {}
                        }
                    }
                }
                3 => {
                    match (f.kind, f.atk) {
                        (FoeKind::Warden, 1) => {
                            f.pos += f.dir * 560. * dt;
                            moving = true;
                            if f.hits == 0 && d < r + 22. {
                                f.hits = 1;
                                dmg_events.push((if iframe { 0. } else { 30. }, f.pos));
                            }
                        }
                        (FoeKind::King, 0) => {
                            // three sweeping cuts
                            let marks = [0.05, 0.42, 0.8];
                            if (f.hits as usize) < 3 && f.tt > marks[f.hits as usize] {
                                f.hits += 1;
                                f.dir = (pp - f.pos).normalize_or_zero();
                                f.pos += f.dir * 26.;
                                dmg_events.push(melee(f, 62., 88., 24., pp, iframe));
                                sounds.push((Sfx::Swing, 0.7));
                            }
                        }
                        (FoeKind::King, 1) => {
                            // leap toward target
                            let k = (f.tt / 0.7).min(1.);
                            let to_t = f.target - f.pos;
                            f.pos += to_t * (dt * 5.).min(1.);
                            f.hop = (k * std::f32::consts::PI).sin() * 1.0 + 0.0001;
                            if f.hits == 0 && k >= 0.95 {
                                f.hits = 1;
                                dmg_events.push(if pp.distance(f.pos) < 115. + 18. && !iframe { (34., f.pos) } else { (0., f.pos) });
                                sounds.push((Sfx::Slam, 0.9));
                                shake = shake.max(0.6);
                            }
                        }
                        _ => {}
                    }
                    if f.t <= 0. {
                        f.st = 4;
                        f.tt = 0.;
                        f.t = match f.kind {
                            FoeKind::Husk => 0.6,
                            FoeKind::Archer => 0.7,
                            FoeKind::Brute => 1.0,
                            FoeKind::Warden => 0.9,
                            FoeKind::Abbot => 0.6,
                            FoeKind::King => 0.8,
                        };
                        if matches!((f.kind, f.atk), (FoeKind::Warden, 1) | (FoeKind::King, 1)) {
                            f.cd = 3.5;
                        }
                    }
                }
                _ => {
                    if f.t <= 0. {
                        f.st = 1;
                        f.tt = 0.;
                    }
                }
            }
            if moving {
                f.walk += dt * speed * 0.05;
            }
            f.yaw_dir = (f.yaw_dir + (f.dir - f.yaw_dir) * (dt * 10.).min(1.)).normalize_or_zero();
            let doors = boss && boss_fight;
            let mut pos = f.pos;
            self.lv.push_out(&mut pos, r, doors || (!boss && boss_fight));
            if boss {
                // keep bosses inside their arena
                pos.x = pos.x.max(arena_x + r + 4.);
            }
            self.foes[idx].pos = pos;
        }
        // separation between foes
        for i in 0..self.foes.len() {
            for j in (i + 1)..self.foes.len() {
                if self.foes[i].dead || self.foes[j].dead {
                    continue;
                }
                let (ri, rj) = (radius(self.foes[i].kind), radius(self.foes[j].kind));
                let d = self.foes[i].pos - self.foes[j].pos;
                let l = d.length();
                if l < ri + rj && l > 0.01 {
                    let push = d / l * (ri + rj - l) * 0.5;
                    self.foes[i].pos += push;
                    self.foes[j].pos -= push;
                }
            }
        }
        for p in summon {
            let mut f = new_foe(FoeKind::Husk, p, area);
            f.summoned = true;
            f.st = 1;
            f.hp *= 0.7;
            burst(&mut self.parts, vec3(p.x, 10., p.y), 25, Color::new(0.4, 1., 0.5, 1.), 120., 2.5, -30., 0.8);
            self.foes.push(f);
        }
        self.projs.extend(new_projs);
        self.hazards.extend(new_haz);
        self.shake = self.shake.max(shake);
        self.sfx.extend(sounds);
        for (dm, from) in dmg_events {
            if dm > 0. {
                self.hurt_player(dm, from);
            }
        }
    }

    fn update_projs(&mut self, dt: f32) {
        let pp = self.p.pos;
        let mut hits = vec![];
        for pr in self.projs.iter_mut() {
            pr.life -= dt;
            if pr.orb {
                // gentle homing
                let want = (pp - pr.pos).normalize_or_zero() * pr.vel.length();
                pr.vel += (want - pr.vel) * (dt * 0.6);
            }
            pr.pos += pr.vel * dt;
            if self.lv.at(pr.pos) == b'#' {
                pr.life = 0.;
            }
            if pr.pos.distance(pp) < 22. && pr.life > 0. && !self.p.iframe() {
                hits.push((pr.dmg, pr.pos - pr.vel.normalize_or_zero() * 10.));
                pr.life = 0.;
            }
            if pr.orb && rand::gen_range(0., 1.) < 0.5 {
                self.parts.push(Particle {
                    pos: vec3(pr.pos.x, 30., pr.pos.y),
                    vel: vec3(0., 10., 0.),
                    life: 0.4,
                    max: 0.4,
                    size: 3.,
                    col: Color::new(0.4, 1., 0.5, 1.),
                    grav: 0.,
                });
            }
        }
        self.projs.retain(|p| p.life > 0.);
        for (d, from) in hits {
            self.hurt_player(d, from);
        }
    }

    fn update_hazards(&mut self, dt: f32) {
        let pp = self.p.pos;
        let mut hits = vec![];
        let mut sounds = vec![];
        for h in self.hazards.iter_mut() {
            if h.ring {
                h.r += 270. * dt;
                h.active -= dt;
                if !h.hit && (pp.distance(h.pos) - h.r).abs() < 26. && h.r > 40. {
                    h.hit = true;
                    hits.push((h.dmg, h.pos));
                }
                if h.r > h.max_r {
                    h.active = 0.;
                }
            } else if h.warn > 0. {
                h.warn -= dt;
                if h.warn <= 0. {
                    sounds.push((Sfx::Slam, 0.35));
                    burst(&mut self.parts, vec3(h.pos.x, 5., h.pos.y), 14, Color::new(1., 0.5, 0.1, 1.), 200., 3., 100., 0.6);
                }
            } else {
                h.active -= dt;
                if !h.hit && pp.distance(h.pos) < h.r + 16. {
                    h.hit = true;
                    hits.push((h.dmg, h.pos));
                }
            }
        }
        self.hazards.retain(|h| h.active > 0. || (!h.ring && h.warn > 0.));
        self.sfx.extend(sounds);
        for (d, from) in hits {
            self.hurt_player(d, from);
        }
    }
}

fn melee(f: &Foe, off: f32, r: f32, dmg: f32, pp: Vec2, iframe: bool) -> (f32, Vec2) {
    let c = f.pos + f.dir * off;
    if pp.distance(c) < r + 18. && !iframe {
        (dmg, f.pos)
    } else {
        (0., f.pos)
    }
}

#[allow(dead_code)]
pub fn cell_center(x: i32, y: i32) -> Vec2 {
    vec2(x as f32 + 0.5, y as f32 + 0.5) * CELL
}
