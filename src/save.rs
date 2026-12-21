// Progress saved in browser localStorage (or a local file on desktop).
#[derive(Clone, Default)]
pub struct Save {
    pub level: usize,
    pub shrine: usize,
    pub vig: u32,
    pub end: u32,
    pub str_: u32,
    pub ash: u32,
    pub flasks_max: u32,
    pub weapon: u32,
    pub bosses: u32, // bitmask of defeated bosses (by level)
    pub picked: Vec<String>,
    pub dropped: Option<(usize, f32, f32, u32)>,
    pub deaths: u32,
}

const KEY: &str = "ashen_vow_save_v1";

impl Save {
    pub fn new_game() -> Save {
        Save { vig: 1, end: 1, str_: 1, flasks_max: 3, ..Default::default() }
    }
    pub fn level_no(&self) -> u32 {
        self.vig + self.end + self.str_ - 2
    }

    fn encode(&self) -> String {
        let d = self.dropped.map_or("-".to_string(), |(l, x, y, a)| format!("{}/{}/{}/{}", l, x, y, a));
        format!(
            "{};{};{};{};{};{};{};{};{};{};{};{}",
            self.level, self.shrine, self.vig, self.end, self.str_, self.ash, self.flasks_max, self.weapon, self.bosses, d, self.deaths,
            self.picked.join(",")
        )
    }

    fn decode(s: &str) -> Option<Save> {
        let p: Vec<&str> = s.split(';').collect();
        if p.len() < 12 {
            return None;
        }
        let n = |i: usize| p[i].parse::<u32>().ok();
        let dropped = if p[9] == "-" {
            None
        } else {
            let q: Vec<&str> = p[9].split('/').collect();
            if q.len() == 4 {
                Some((q[0].parse().ok()?, q[1].parse().ok()?, q[2].parse().ok()?, q[3].parse().ok()?))
            } else {
                None
            }
        };
        Some(Save {
            level: (n(0)? as usize).min(2),
            shrine: n(1)? as usize,
            vig: n(2)?.max(1),
            end: n(3)?.max(1),
            str_: n(4)?.max(1),
            ash: n(5)?,
            flasks_max: n(6)?.clamp(3, 8),
            weapon: n(7)?,
            bosses: n(8)?,
            dropped,
            deaths: n(10)?,
            picked: p[11].split(',').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect(),
        })
    }

    pub fn load() -> Option<Save> {
        let st = quad_storage::STORAGE.lock().ok()?;
        st.get(KEY).and_then(|s| Save::decode(&s))
    }

    pub fn store(&self) {
        if let Ok(mut st) = quad_storage::STORAGE.lock() {
            st.set(KEY, &self.encode());
        }
    }

    pub fn wipe() {
        if let Ok(mut st) = quad_storage::STORAGE.lock() {
            st.remove(KEY);
        }
    }
}
