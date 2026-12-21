// Areas: ASCII maps, collision and baked static geometry.
use crate::gfx::{boxv, vtx, Atmos, LAVA, LIT, OCCL};
use crate::model::{ry, Model};
use macroquad::models::Vertex;
use macroquad::prelude::*;

pub const CELL: f32 = 80.0;
pub const MS: f32 = 30.0; // Blender metre -> world units

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FoeKind {
    Husk,
    Archer,
    Brute,
    Warden,
    Abbot,
    King,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Prop {
    Pillar,
    PillarBroken,
    Tree,
    Grave,
    Brazier,
    Crate,
    Rocks,
    Statue,
    Bones,
    Banner,
    Lantern,
}

pub struct Area {
    pub name: &'static str,
    pub map: &'static [&'static str],
    pub atmos: Atmos,
    pub floor: [Color; 3], // main, variant, arena
    pub clear: Color,
}

/*
 Legend:  # wall   , floor variant   ~ lava   @ start   S shrine   D fog door (boss arena entrance)
          h husk  a archer  b brute   W warden  A abbot  K king
          P pillar  p broken pillar  T dead tree  G grave  F brazier  L lantern  x crate
          r rocks  Z statue  o bones  n banner   f flask shard  e ember (weapon upgrade)
*/
pub static AREAS: [Area; 3] = [
    Area {
        name: "Ashen Village",
        map: &[
            "#############################################",
            "#T ,,  ,,G   G ,, T#,,  ,,T  ,, ,G ##########",
            "#  @ S   ,      ,,     h      ,,   ##########",
            "#,     F   T   ,  ,  ,     a    ,, #F      F#",
            "#T  ,     ,    ###   ,   T    ,    #        #",
            "##      ,    ,   #  x      ,  h    #        #",
            "#  ,    r    ,   #     ######   ,  #        #",
            "#,  ###   h      ,,  a #    # ,  , D   W    #",
            "#   # #  ,  ,  ,       # f  #   ,  D        #",
            "# h   #  h  T     T    #    #  ,  ,#        #",
            "#  ,  ###  ,   ,    h  ##  ##   S  #        #",
            "#n       ,   G  G   ,    ,     ,F  #F      F#",
            "#,,  x  ,,,,,  ,,,, ,,  ,,,,  ,,   ##########",
            "#############################################",
        ],
        atmos: Atmos {
            fog: Color { r: 0.16, g: 0.12, b: 0.14, a: 1. },
            ambient: 0.45,
            sun_k: 0.78,
            light: Color { r: 1.0, g: 0.55, b: 0.22, a: 1. },
            fog_start: 330.,
        },
        floor: [
            Color { r: 0.30, g: 0.27, b: 0.25, a: 1. },
            Color { r: 0.33, g: 0.30, b: 0.22, a: 1. },
            Color { r: 0.36, g: 0.22, b: 0.18, a: 1. },
        ],
        clear: Color { r: 0.16, g: 0.12, b: 0.14, a: 1. },
    },
    Area {
        name: "Sunken Abbey",
        map: &[
            "##################################################",
            "#@ S  P   P   P   #  G  G  G  #       ############",
            "#     ,     ,     #  ,     ,  #  b    ############",
            "#  P  h P   P  a  #  G  h  G     ,  P #P        P#",
            "#        ,          ,     ,   #       #          #",
            "#  P    P b  P  P #  G     G  #  a    #          #",
            "######    ######### ,,  h  ,  ##   ####    A     #",
            "#  L     ,       h      ,          S  D          #",
            "#  ,  Z    p   ,      ,   o  ,   ,    D          #",
            "#  h     ,   b    ##  ##  ,   ###  ,  #          #",
            "#   f   ,  ,      #    #  a     #  L  #P        P#",
            "#  L  ,   o  p    #  e #  ,  h  #     ############",
            "##################################################",
        ],
        atmos: Atmos {
            fog: Color { r: 0.08, g: 0.12, b: 0.13, a: 1. },
            ambient: 0.4,
            sun_k: 0.62,
            light: Color { r: 0.95, g: 0.7, b: 0.4, a: 1. },
            fog_start: 260.,
        },
        floor: [
            Color { r: 0.25, g: 0.27, b: 0.28, a: 1. },
            Color { r: 0.21, g: 0.26, b: 0.22, a: 1. },
            Color { r: 0.20, g: 0.27, b: 0.24, a: 1. },
        ],
        clear: Color { r: 0.08, g: 0.12, b: 0.13, a: 1. },
    },
    Area {
        name: "Cinder Keep",
        map: &[
            "#####################################################",
            "#@ S  F   ~~~   n   F  #   ~~~~~    #  ##############",
            "#        ~~~  h     ,  #  b ~~~~  a #  ##############",
            "#     ,   ~~      ,       ,  ~~~     F #F   ~~     F#",
            "#   ,   F    ~~  a  ####     ,  h  ,   #            #",
            "#  h  ~~~    ~~      #  F  ~~~~      , D            #",
            "##   ~~~~  ,   b  ,  #    ~~~~  S    , D     K      #",
            "#  ,  ~~   h     ,   ##   ~~   n   a , #            #",
            "# f    F   ,   ~~~      ,   b    ,  F  #F   ~~     F#",
            "#  n  ,  a  ~~~~~  e  ,   ,   h        ##############",
            "#####################################################",
        ],
        atmos: Atmos {
            fog: Color { r: 0.20, g: 0.08, b: 0.05, a: 1. },
            ambient: 0.42,
            sun_k: 0.7,
            light: Color { r: 1.0, g: 0.45, b: 0.15, a: 1. },
            fog_start: 300.,
        },
        floor: [
            Color { r: 0.24, g: 0.21, b: 0.21, a: 1. },
            Color { r: 0.19, g: 0.16, b: 0.16, a: 1. },
            Color { r: 0.28, g: 0.18, b: 0.15, a: 1. },
        ],
        clear: Color { r: 0.20, g: 0.08, b: 0.05, a: 1. },
    },
];

pub struct Pickup {
    pub id: String,
    pub kind: char, // 'f' flask shard, 'e' ember
    pub pos: Vec2,
}

pub struct Chunk {
    pub center: Vec2,
    pub meshes: Vec<macroquad::models::Mesh>,
}

pub struct Level {
    pub idx: usize,
    pub w: i32,
    pub h: i32,
    pub grid: Vec<u8>,
    pub start: Vec2,
    pub shrines: Vec<Vec2>,
    pub spawns: Vec<(FoeKind, Vec2)>,
    pub props: Vec<(Prop, Vec2, f32)>,
    pub solids: Vec<(Vec2, f32)>,
    pub doors: Vec<Vec2>,
    pub arena_x: f32,
    pub arena_center: Vec2,
    pub lights: Vec<Vec3>,
    pub pickups: Vec<Pickup>,
    pub chunks: Vec<Chunk>,
}

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

pub struct Models {
    pub wall: Model,
    pub shrine: Model,
    pub props: Vec<(Prop, Model)>,
}

impl Level {
    pub fn cell(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            b'#'
        } else {
            self.grid[(y * self.w + x) as usize]
        }
    }
    pub fn at(&self, p: Vec2) -> u8 {
        self.cell((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
    }
    pub fn is_wall(&self, x: i32, y: i32) -> bool {
        self.cell(x, y) == b'#'
    }
    pub fn is_lava(&self, p: Vec2) -> bool {
        self.at(p) == b'~'
    }

    pub fn build(idx: usize, models: &Models) -> Level {
        let area = &AREAS[idx];
        let h = area.map.len() as i32;
        let w = area.map.iter().map(|r| r.len()).max().unwrap_or(1) as i32;
        let mut grid = vec![b'#'; (w * h) as usize];
        let mut lv = Level {
            idx,
            w,
            h,
            grid: vec![],
            start: Vec2::ZERO,
            shrines: vec![],
            spawns: vec![],
            props: vec![],
            solids: vec![],
            doors: vec![],
            arena_x: f32::MAX,
            arena_center: Vec2::ZERO,
            lights: vec![],
            pickups: vec![],
            chunks: vec![],
        };
        for (y, row) in area.map.iter().enumerate() {
            for (x, ch) in row.bytes().enumerate() {
                let c = vec2(x as f32 + 0.5, y as f32 + 0.5) * CELL;
                let yaw = (hash(x as i32, y as i32) % 628) as f32 / 100.;
                let mut g = b' ';
                match ch {
                    b'#' => g = b'#',
                    b',' => g = b',',
                    b'~' => g = b'~',
                    b'@' => lv.start = c,
                    b'S' => {
                        lv.shrines.push(c);
                        lv.lights.push(vec3(c.x, 45., c.y));
                    }
                    b'D' => {
                        lv.doors.push(c);
                        lv.arena_x = lv.arena_x.min(c.x + CELL * 0.5);
                    }
                    b'h' => lv.spawns.push((FoeKind::Husk, c)),
                    b'a' => lv.spawns.push((FoeKind::Archer, c)),
                    b'b' => lv.spawns.push((FoeKind::Brute, c)),
                    b'W' => lv.spawns.push((FoeKind::Warden, c)),
                    b'A' => lv.spawns.push((FoeKind::Abbot, c)),
                    b'K' => lv.spawns.push((FoeKind::King, c)),
                    b'f' | b'e' => lv.pickups.push(Pickup { id: format!("{}:{}:{}", idx, x, y), kind: ch as char, pos: c }),
                    _ => {
                        let prop = match ch {
                            b'P' => Some((Prop::Pillar, 26.)),
                            b'p' => Some((Prop::PillarBroken, 26.)),
                            b'T' => Some((Prop::Tree, 18.)),
                            b'G' => Some((Prop::Grave, 0.)),
                            b'F' => Some((Prop::Brazier, 16.)),
                            b'L' => Some((Prop::Lantern, 10.)),
                            b'x' => Some((Prop::Crate, 30.)),
                            b'r' => Some((Prop::Rocks, 24.)),
                            b'Z' => Some((Prop::Statue, 34.)),
                            b'o' => Some((Prop::Bones, 0.)),
                            b'n' => Some((Prop::Banner, 8.)),
                            _ => None,
                        };
                        if let Some((p, r)) = prop {
                            lv.props.push((p, c, yaw));
                            if r > 0. {
                                lv.solids.push((c, r));
                            }
                            match p {
                                Prop::Brazier => lv.lights.push(vec3(c.x, 45., c.y)),
                                Prop::Lantern => lv.lights.push(vec3(c.x, 70., c.y)),
                                _ => {}
                            }
                        }
                    }
                }
                grid[(y as i32 * w + x as i32) as usize] = g;
            }
        }
        lv.grid = grid;
        // boss arena centre = spawn of the boss
        if let Some((_, p)) = lv.spawns.iter().find(|s| matches!(s.0, FoeKind::Warden | FoeKind::Abbot | FoeKind::King)) {
            lv.arena_center = *p;
        }
        lv.bake(area, models);
        lv
    }

    fn bake(&mut self, area: &Area, models: &Models) {
        const CS: i32 = 8;
        let mut cy = 0;
        while cy < self.h {
            let mut cx = 0;
            while cx < self.w {
                let mut v: Vec<Vertex> = vec![];
                for y in cy..(cy + CS).min(self.h) {
                    for x in cx..(cx + CS).min(self.w) {
                        self.bake_cell(&mut v, x, y, area, models);
                    }
                }
                for (p, at, yaw) in &self.props {
                    let (gx, gy) = ((at.x / CELL) as i32, (at.y / CELL) as i32);
                    if gx >= cx && gx < cx + CS && gy >= cy && gy < cy + CS {
                        if let Some((_, m)) = models.props.iter().find(|(k, _)| k == p) {
                            let tall = matches!(p, Prop::Pillar | Prop::Tree | Prop::Statue | Prop::Banner | Prop::Lantern);
                            let mut yaw = *yaw;
                            if matches!(p, Prop::Statue | Prop::Banner) {
                                yaw = 0.;
                            }
                            let sc = match p {
                                Prop::Tree => MS * 1.1,
                                _ => MS,
                            };
                            let mat = Mat4::from_scale_rotation_translation(Vec3::splat(sc), ry(yaw), vec3(at.x, 0., at.y));
                            m.emit(&mut v, mat, None, None, if tall { OCCL } else { LIT });
                        }
                    }
                }
                for s in &self.shrines {
                    let (gx, gy) = ((s.x / CELL) as i32, (s.y / CELL) as i32);
                    if gx >= cx && gx < cx + CS && gy >= cy && gy < cy + CS {
                        let mat = Mat4::from_scale_rotation_translation(Vec3::splat(MS), ry(0.3), vec3(s.x, 0., s.y));
                        models.shrine.emit(&mut v, mat, None, None, LIT);
                    }
                }
                let center = vec2(cx as f32 + CS as f32 * 0.5, cy as f32 + CS as f32 * 0.5) * CELL;
                let meshes = v
                    .chunks(9000)
                    .map(|c| macroquad::models::Mesh { vertices: c.to_vec(), indices: (0..c.len() as u16).collect(), texture: None })
                    .collect();
                self.chunks.push(Chunk { center, meshes });
                cx += CS;
            }
            cy += CS;
        }
    }

    fn bake_cell(&self, v: &mut Vec<Vertex>, x: i32, y: i32, area: &Area, models: &Models) {
        let c = vec2(x as f32 + 0.5, y as f32 + 0.5) * CELL;
        let hsh = hash(x, y);
        let jit = ((hsh % 7) as f32 - 3.) * 0.012;
        let g = self.cell(x, y);
        let arena = c.x > self.arena_x;
        match g {
            b'#' => {
                // skip walls fully surrounded by walls (never seen)
                let open = (-1..=1).any(|dy| (-1..=1).any(|dx| !self.is_wall(x + dx, y + dy)));
                if !open {
                    return;
                }
                let horiz = self.is_wall(x - 1, y) || self.is_wall(x + 1, y);
                let vert = self.is_wall(x, y - 1) || self.is_wall(x, y + 1);
                let yaw = if vert && !horiz { std::f32::consts::FRAC_PI_2 } else if hsh % 2 == 0 { 0. } else { std::f32::consts::PI };
                let hs = 1.0 + (hsh % 5) as f32 * 0.06;
                let mat = Mat4::from_scale_rotation_translation(vec3(40., 40. * hs, 100.), ry(yaw), vec3(c.x, 0., c.y));
                models.wall.emit(v, mat, None, None, OCCL);
                // dark top cap so gaps read as solid mass
                boxv(v, vec3(c.x, 2., c.y), vec3(40., 2., 40.), Color::new(0.1, 0.09, 0.1, 1.), LIT, true);
            }
            b'~' => {
                let col = Color::new(1.0, 0.36 + jit * 4., 0.08, 1.);
                v.push(vtx(vec3(c.x - 40., -4., c.y - 40.), col, Vec3::Y, LAVA));
                v.push(vtx(vec3(c.x - 40., -4., c.y + 40.), col, Vec3::Y, LAVA));
                v.push(vtx(vec3(c.x + 40., -4., c.y + 40.), col, Vec3::Y, LAVA));
                v.push(vtx(vec3(c.x - 40., -4., c.y - 40.), col, Vec3::Y, LAVA));
                v.push(vtx(vec3(c.x + 40., -4., c.y + 40.), col, Vec3::Y, LAVA));
                v.push(vtx(vec3(c.x + 40., -4., c.y - 40.), col, Vec3::Y, LAVA));
                // dark crust rims where lava meets ground
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let n = self.cell(x + dx, y + dy);
                    if n != b'~' && n != b'#' {
                        let e = c + vec2(dx as f32, dy as f32) * 38.;
                        let hx = if dx != 0 { 4. } else { 40. };
                        let hz = if dy != 0 { 4. } else { 40. };
                        boxv(v, vec3(e.x, -1., e.y), vec3(hx, 3., hz), Color::new(0.12, 0.08, 0.07, 1.), LIT, false);
                    }
                }
            }
            _ => {
                let base = if arena { area.floor[2] } else if g == b',' { area.floor[1] } else { area.floor[0] };
                // 2x2 flagstones with slight height and tone variation
                for i in 0..4 {
                    let (ox, oz) = ((i % 2) as f32 - 0.5, (i / 2) as f32 - 0.5);
                    let hh = hash(x * 2 + (i % 2), y * 2 + i / 2);
                    let t = ((hh % 9) as f32 - 4.) * 0.012 + jit;
                    let col = Color::new(base.r + t, base.g + t, base.b + t * 0.8, 1.);
                    let lift = (hh % 3) as f32 * 0.6;
                    boxv(v, vec3(c.x + ox * 40., -2. + lift, c.y + oz * 40.), vec3(19.2, 2., 19.2), col, LIT, true);
                }
                // grout
                boxv(v, vec3(c.x, -2.6, c.y), vec3(40., 1., 40.), Color::new(base.r * 0.5, base.g * 0.5, base.b * 0.5, 1.), LIT, true);
                if g == b',' && hsh % 3 == 0 {
                    // scattered pebbles / ash clumps
                    for k in 0..3 {
                        let hk = hash(x * 7 + k, y * 5 - k);
                        let p = c + vec2((hk % 60) as f32 - 30., ((hk / 60) % 60) as f32 - 30.);
                        boxv(v, vec3(p.x, 1.5, p.y), vec3(3., 1.5, 2.5), Color::new(base.r * 0.7, base.g * 0.7, base.b * 0.7, 1.), LIT, false);
                    }
                }
            }
        }
    }

    /// Push a circle out of walls, solid props (and closed doors).
    pub fn push_out(&self, p: &mut Vec2, r: f32, doors_closed: bool) {
        let (gx, gy) = ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32);
        for _ in 0..2 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (x, y) = (gx + dx, gy + dy);
                    let c = self.cell(x, y);
                    let door = doors_closed && self.doors.iter().any(|d| (d.x / CELL) as i32 == x && (d.y / CELL) as i32 == y);
                    if c == b'#' || door {
                        let rect = Rect::new(x as f32 * CELL, y as f32 * CELL, CELL, CELL);
                        let q = vec2(p.x.clamp(rect.x, rect.x + rect.w), p.y.clamp(rect.y, rect.y + rect.h));
                        let d = *p - q;
                        let l = d.length();
                        if l < r {
                            if l > 0.001 {
                                *p = q + d / l * r;
                            } else {
                                // centre inside the block: leave through the nearest face
                                let (dl, dr) = (p.x - rect.x, rect.x + rect.w - p.x);
                                let (du, dd) = (p.y - rect.y, rect.y + rect.h - p.y);
                                let m = dl.min(dr).min(du).min(dd);
                                if m == dl {
                                    p.x = rect.x - r;
                                } else if m == dr {
                                    p.x = rect.x + rect.w + r;
                                } else if m == du {
                                    p.y = rect.y - r;
                                } else {
                                    p.y = rect.y + rect.h + r;
                                }
                            }
                        }
                    }
                }
            }
        }
        for (c, sr) in &self.solids {
            let d = *p - *c;
            let l = d.length();
            if l < r + sr && l > 0.001 {
                *p = *c + d / l * (r + sr);
            }
        }
    }

    /// True if the straight line a->b crosses no wall cell.
    pub fn sight(&self, a: Vec2, b: Vec2) -> bool {
        let d = b - a;
        let n = (d.length() / 20.).ceil() as i32;
        for i in 1..n {
            let p = a + d * (i as f32 / n as f32);
            if self.at(p) == b'#' {
                return false;
            }
        }
        true
    }

    pub fn draw_static(&self, focus: Vec2) {
        for ch in &self.chunks {
            if ch.center.distance(focus) < 1150. {
                for m in &ch.meshes {
                    macroquad::models::draw_mesh(m);
                }
            }
        }
    }
}
