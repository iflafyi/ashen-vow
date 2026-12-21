// Rendering helpers: lit/fogged world material, flags, immediate shapes, particles.
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams, UniformDesc, UniformType};
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;

/// Per-vertex flag stored in normal.w (read by the shader).
pub const LIT: f32 = 0.0;
pub const EMIS: f32 = 1.0;
pub const LAVA: f32 = 2.0;
pub const OCCL: f32 = 3.0; // lit, cut away when between camera and player

pub const MAX_LIGHTS: usize = 10;

const VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying lowp vec4 color;
varying highp vec3 wpos;
varying mediump vec4 nrm;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    vec4 w = Model * vec4(position, 1.0);
    wpos = w.xyz;
    gl_Position = Projection * w;
    color = color0 / 255.0;
    nrm = normal;
}"#;

const FS: &str = r#"#version 100
precision mediump float;
varying lowp vec4 color;
varying highp vec3 wpos;
varying mediump vec4 nrm;
uniform sampler2D Texture;
uniform vec4 lights[10];
uniform vec4 lightc;
uniform vec4 sun;
uniform vec4 fogc;
uniform vec4 cam;
uniform vec4 player;
void main() {
    vec3 c = color.rgb;
    float flag = nrm.w;
    vec3 outc;
    if (flag > 2.5) {
        // cutaway: hide tall geometry between player and camera (dithered)
        vec2 d = wpos.xz - player.xz;
        if (wpos.y > 26.0 && d.y > 6.0 && d.y < 260.0 && abs(d.x) < 70.0 + d.y * 0.45) {
            float k = mod(floor(gl_FragCoord.x) + floor(gl_FragCoord.y), 2.0);
            if (k < 0.5 || wpos.y > 40.0) discard;
        }
    }
    if (flag > 0.5 && flag < 2.5) {
        outc = c;
        if (flag > 1.5) {
            float p = 0.75 + 0.25 * sin(cam.w * 2.0 + wpos.x * 0.03 + wpos.z * 0.021);
            outc = c * p + vec3(0.25, 0.08, 0.0) * p * p;
        }
    } else {
        vec3 n = nrm.xyz;
        float nl = length(n);
        n = nl > 0.01 ? n / nl : vec3(0.0, 1.0, 0.0);
        float lit = sun.w + (1.0 - sun.w) * max(dot(n, sun.xyz), 0.0);
        vec3 acc = vec3(lit) * fogc.w;
        for (int i = 0; i < 10; i++) {
            vec4 L = lights[i];
            if (L.w > 0.0) {
                vec3 dl = L.xyz - wpos;
                float dist = length(dl);
                float a = clamp(1.0 - dist / L.w, 0.0, 1.0);
                acc += lightc.rgb * (a * a) * (0.35 + 0.65 * max(dot(n, dl / max(dist, 0.001)), 0.0));
            }
        }
        outc = c * acc;
    }
    float fd = length(cam.xyz - wpos);
    float f = clamp((fd - lightc.w) / 650.0, 0.0, 1.0);
    outc = mix(outc, fogc.rgb, f * f * 0.9);
    gl_FragColor = vec4(outc, color.a) * texture2D(Texture, vec2(0.5, 0.5));
}"#;

pub fn world_material() -> Material {
    let pipeline_params = PipelineParams {
        depth_test: Comparison::LessOrEqual,
        depth_write: true,
        color_blend: Some(BlendState::new(
            Equation::Add,
            BlendFactor::Value(BlendValue::SourceAlpha),
            BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
        )),
        ..Default::default()
    };
    load_material(
        ShaderSource::Glsl { vertex: VS, fragment: FS },
        MaterialParams {
            pipeline_params,
            uniforms: vec![
                UniformDesc::array(UniformDesc::new("lights", UniformType::Float4), MAX_LIGHTS),
                UniformDesc::new("lightc", UniformType::Float4),
                UniformDesc::new("sun", UniformType::Float4),
                UniformDesc::new("fogc", UniformType::Float4),
                UniformDesc::new("cam", UniformType::Float4),
                UniformDesc::new("player", UniformType::Float4),
            ],
            textures: vec![],
        },
    )
    .expect("world shader")
}

/// Look of an area.
#[derive(Clone, Copy)]
pub struct Atmos {
    pub fog: Color,
    pub ambient: f32,   // 0..1 minimum light from the sun term
    pub sun_k: f32,     // overall sun brightness
    pub light: Color,   // point light colour
    pub fog_start: f32, // distance where fog starts
}

pub fn set_frame_uniforms(m: &Material, a: &Atmos, lights: &[Vec4], cam: Vec3, player: Vec3, time: f32) {
    let mut arr = [Vec4::ZERO; MAX_LIGHTS];
    for (i, l) in lights.iter().take(MAX_LIGHTS).enumerate() {
        arr[i] = *l;
    }
    m.set_uniform_array("lights", &arr[..]);
    m.set_uniform("lightc", vec4(a.light.r, a.light.g, a.light.b, a.fog_start));
    let s = vec3(0.45, 0.85, 0.3).normalize();
    m.set_uniform("sun", vec4(s.x, s.y, s.z, a.ambient));
    m.set_uniform("fogc", vec4(a.fog.r, a.fog.g, a.fog.b, a.sun_k));
    m.set_uniform("cam", vec4(cam.x, cam.y, cam.z, time));
    m.set_uniform("player", vec4(player.x, player.y, player.z, 0.0));
}

#[inline]
pub fn vtx(p: Vec3, c: Color, n: Vec3, flag: f32) -> Vertex {
    Vertex { position: p, uv: vec2(0.5, 0.5), color: c.into(), normal: vec4(n.x, n.y, n.z, flag) }
}

/// Draw a big vertex soup (non-indexed triangles) in safe-size pieces.
pub fn draw_tris(v: &[Vertex]) {
    const CH: usize = 9000 * 3 / 3; // multiple of 3
    for chunk in v.chunks(CH - CH % 3) {
        let indices: Vec<u16> = (0..chunk.len() as u16).collect();
        draw_mesh(&Mesh { vertices: chunk.to_vec(), indices, texture: None });
    }
}

/// Flat disc on the ground (telegraphs, glows). Unlit.
pub fn disc(out: &mut Vec<Vertex>, center: Vec3, r: f32, col: Color) {
    let n = 24;
    for i in 0..n {
        let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
        out.push(vtx(center, col, Vec3::Y, EMIS));
        out.push(vtx(center + vec3(a0.cos() * r, 0., a0.sin() * r), col, Vec3::Y, EMIS));
        out.push(vtx(center + vec3(a1.cos() * r, 0., a1.sin() * r), col, Vec3::Y, EMIS));
    }
}

/// Ground ring between r0 and r1.
pub fn ring(out: &mut Vec<Vertex>, center: Vec3, r0: f32, r1: f32, col: Color) {
    let n = 40;
    for i in 0..n {
        let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let (c0, s0, c1, s1) = (a0.cos(), a0.sin(), a1.cos(), a1.sin());
        let p = |c: f32, s: f32, r: f32| center + vec3(c * r, 0., s * r);
        for q in [p(c0, s0, r0), p(c0, s0, r1), p(c1, s1, r1), p(c0, s0, r0), p(c1, s1, r1), p(c1, s1, r0)] {
            out.push(vtx(q, col, Vec3::Y, EMIS));
        }
    }
}

/// Ground quad from a to b with half-width w.
pub fn strip(out: &mut Vec<Vertex>, a: Vec3, b: Vec3, w: f32, col: Color) {
    let d = (b - a).normalize_or_zero();
    let n = vec3(-d.z, 0., d.x) * w;
    for q in [a + n, a - n, b - n, a + n, b - n, b + n] {
        out.push(vtx(q, col, Vec3::Y, EMIS));
    }
}

/// Camera-facing square (for particles).
pub fn billboard(out: &mut Vec<Vertex>, c: Vec3, s: f32, right: Vec3, up: Vec3, col: Color) {
    let r = right * s;
    let u = up * s;
    for q in [c - r - u, c + r - u, c + r + u, c - r - u, c + r + u, c - r + u] {
        out.push(vtx(q, col, Vec3::Y, EMIS));
    }
}

/// Lit axis-aligned box (used for floors and simple solids).
pub fn boxv(out: &mut Vec<Vertex>, c: Vec3, h: Vec3, col: Color, flag: f32, top_only: bool) {
    let corners = |sx: f32, sy: f32, sz: f32| c + vec3(h.x * sx, h.y * sy, h.z * sz);
    let faces: [(Vec3, [Vec3; 4]); 5] = [
        (Vec3::Y, [corners(-1., 1., -1.), corners(-1., 1., 1.), corners(1., 1., 1.), corners(1., 1., -1.)]),
        (Vec3::Z, [corners(-1., -1., 1.), corners(1., -1., 1.), corners(1., 1., 1.), corners(-1., 1., 1.)]),
        (-Vec3::Z, [corners(1., -1., -1.), corners(-1., -1., -1.), corners(-1., 1., -1.), corners(1., 1., -1.)]),
        (Vec3::X, [corners(1., -1., 1.), corners(1., -1., -1.), corners(1., 1., -1.), corners(1., 1., 1.)]),
        (-Vec3::X, [corners(-1., -1., -1.), corners(-1., -1., 1.), corners(-1., 1., 1.), corners(-1., 1., -1.)]),
    ];
    for (i, (n, q)) in faces.iter().enumerate() {
        if top_only && i > 0 {
            break;
        }
        let shade = if i == 0 { 1.0 } else { 0.85 };
        let cc = Color::new(col.r * shade, col.g * shade, col.b * shade, col.a);
        for idx in [0, 1, 2, 0, 2, 3] {
            out.push(vtx(q[idx], cc, *n, flag));
        }
    }
}

pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
    pub max: f32,
    pub size: f32,
    pub col: Color,
    pub grav: f32,
}

pub fn update_particles(ps: &mut Vec<Particle>, dt: f32) {
    for p in ps.iter_mut() {
        p.life -= dt;
        p.vel.y -= p.grav * dt;
        p.pos += p.vel * dt;
        if p.pos.y < 0.5 && p.grav > 0. {
            p.pos.y = 0.5;
            p.vel *= 0.4;
        }
    }
    ps.retain(|p| p.life > 0.);
    if ps.len() > 900 {
        let n = ps.len() - 900;
        ps.drain(0..n);
    }
}

pub fn burst(ps: &mut Vec<Particle>, at: Vec3, n: usize, col: Color, speed: f32, size: f32, grav: f32, life: f32) {
    for _ in 0..n {
        let d = vec3(rand::gen_range(-1., 1.), rand::gen_range(0.2, 1.2), rand::gen_range(-1., 1.)).normalize_or_zero();
        let l = rand::gen_range(0.5, 1.0) * life;
        ps.push(Particle { pos: at, vel: d * speed * rand::gen_range(0.4, 1.0), life: l, max: l, size, col, grav });
    }
}
