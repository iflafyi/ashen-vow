// Procedurally synthesised sound effects and music loops (no audio files needed).
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};

const SR: u32 = 22050;

fn wav(samples: &[f32]) -> Vec<u8> {
    let mut b = Vec::with_capacity(44 + samples.len() * 2);
    let data_len = (samples.len() * 2) as u32;
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&SR.to_le_bytes());
    b.extend_from_slice(&(SR * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&((s.clamp(-1., 1.) * 32000.) as i16).to_le_bytes());
    }
    b
}

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2. - 1.
    }
}

fn synth(secs: f32, mut f: impl FnMut(f32, f32) -> f32) -> Vec<f32> {
    let n = (secs * SR as f32) as usize;
    (0..n).map(|i| f(i as f32 / SR as f32, i as f32 / n as f32)).collect()
}

fn tau() -> f32 {
    std::f32::consts::TAU
}

fn whoosh(secs: f32, bright: f32, seed: u32) -> Vec<f32> {
    let mut r = Rng(seed);
    let mut lp = 0.0;
    synth(secs, |_, k| {
        let env = (k * std::f32::consts::PI).sin().powf(1.5);
        let a = 0.08 + bright * env;
        lp += (r.f() - lp) * a;
        lp * env * 1.6
    })
}

fn thud(secs: f32, f0: f32, f1: f32, noise: f32, seed: u32) -> Vec<f32> {
    let mut r = Rng(seed);
    let mut ph = 0.0;
    let mut lp = 0.0;
    synth(secs, |_, k| {
        let fr = f0 + (f1 - f0) * k;
        ph += fr / SR as f32;
        let env = (1. - k).powf(2.5);
        lp += (r.f() - lp) * 0.3;
        ((ph * tau()).sin() * 0.8 + lp * noise) * env
    })
}

fn chime(secs: f32, notes: &[f32], rise: bool) -> Vec<f32> {
    synth(secs, |t, k| {
        let mut s = 0.;
        for (i, n) in notes.iter().enumerate() {
            let start = if rise { i as f32 * 0.08 } else { 0. };
            if t >= start {
                let tt = t - start;
                s += (tt * n * tau()).sin() * (-tt * 3.0).exp() * 0.3;
                s += (tt * n * 2. * tau()).sin() * (-tt * 5.0).exp() * 0.1;
            }
        }
        s * (1. - k).min(1.0) * 1.3
    })
}

/// Dark drone with slow pulse; seamless loop.
fn drone(secs: f32, root: f32, drum: bool, seed: u32) -> Vec<f32> {
    let mut r = Rng(seed);
    let mut lp = 0.0;
    let beat = secs / 8.;
    synth(secs, |t, _| {
        let w = (t / secs * tau()).sin() * 0.5 + 0.5;
        let mut s = (t * root * tau()).sin() * 0.22
            + (t * root * 1.498 * tau()).sin() * 0.12 * w
            + (t * root * 0.5 * tau()).sin() * 0.18
            + (t * root * 2.01 * tau()).sin() * 0.05 * (1. - w);
        lp += (r.f() - lp) * 0.02;
        s += lp * 0.25;
        if drum {
            let bt = t % beat;
            let e = (-bt * 9.).exp();
            s += (bt * (55. - 25. * bt) * tau()).sin() * e * 0.7;
            let bt2 = (t + beat * 0.5) % beat;
            if (t / beat) as i32 % 2 == 1 {
                s += (bt2 * 70. * tau()).sin() * (-bt2 * 14.).exp() * 0.35;
            }
        }
        s * 0.7
    })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sfx {
    Swing,
    Heavy,
    Hit,
    Hurt,
    Roll,
    Heal,
    Rest,
    Death,
    Slam,
    Shoot,
    Cast,
    LevelUp,
    Pickup,
    Victory,
    Door,
    Kill,
}

pub struct Audio {
    sfx: Vec<(Sfx, Sound)>,
    ambient: Sound,
    boss: Sound,
    pub music: u8, // 0 none, 1 ambient, 2 boss
    pub enabled: bool,
}

impl Audio {
    pub async fn new() -> Audio {
        let list: Vec<(Sfx, Vec<f32>)> = vec![
            (Sfx::Swing, whoosh(0.22, 0.35, 7)),
            (Sfx::Heavy, whoosh(0.4, 0.2, 9)),
            (Sfx::Hit, thud(0.18, 220., 70., 0.9, 3)),
            (Sfx::Hurt, thud(0.3, 140., 50., 0.7, 5)),
            (Sfx::Roll, whoosh(0.3, 0.12, 11)),
            (Sfx::Heal, chime(0.9, &[523., 659., 784.], true)),
            (Sfx::Rest, chime(1.6, &[196., 247., 294., 392.], true)),
            (Sfx::Death, thud(1.4, 110., 30., 0.5, 13)),
            (Sfx::Slam, thud(0.6, 80., 25., 1.0, 17)),
            (Sfx::Shoot, whoosh(0.15, 0.6, 19)),
            (Sfx::Cast, chime(0.5, &[330., 466.], false)),
            (Sfx::LevelUp, chime(1.0, &[392., 523., 659., 1046.], true)),
            (Sfx::Pickup, chime(0.6, &[784., 1175.], true)),
            (Sfx::Victory, chime(2.5, &[262., 330., 392., 523., 659.], true)),
            (Sfx::Door, thud(0.9, 60., 40., 0.8, 23)),
            (Sfx::Kill, thud(0.5, 160., 40., 1.0, 29)),
        ];
        let mut sfx = vec![];
        for (k, s) in list {
            if let Ok(snd) = load_sound_from_bytes(&wav(&s)).await {
                sfx.push((k, snd));
            }
        }
        let ambient = load_sound_from_bytes(&wav(&drone(16., 55., false, 31))).await.expect("ambient");
        let boss = load_sound_from_bytes(&wav(&drone(8., 49., true, 37))).await.expect("boss");
        Audio { sfx, ambient, boss, music: 0, enabled: true }
    }

    pub fn play(&self, k: Sfx, vol: f32) {
        if !self.enabled {
            return;
        }
        if let Some((_, s)) = self.sfx.iter().find(|(x, _)| *x == k) {
            play_sound(s, PlaySoundParams { looped: false, volume: vol });
        }
    }

    pub fn set_music(&mut self, m: u8) {
        if self.music == m {
            return;
        }
        stop_sound(&self.ambient);
        stop_sound(&self.boss);
        self.music = m;
        if !self.enabled {
            return;
        }
        match m {
            1 => play_sound(&self.ambient, PlaySoundParams { looped: true, volume: 0.35 }),
            2 => play_sound(&self.boss, PlaySoundParams { looped: true, volume: 0.45 }),
            _ => {}
        }
    }

    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
        let m = self.music;
        self.music = 255;
        if self.enabled {
            self.set_music(m);
        } else {
            stop_sound(&self.ambient);
            stop_sound(&self.boss);
            self.music = m;
        }
        let _ = set_sound_volume;
    }
}
