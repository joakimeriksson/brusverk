//! Rooms described the way a level designer thinks of them (size, what the surfaces are made
//! of, how open it is), and the acoustics that follow from that physically: reverberation time
//! per octave band (Eyring's formula with air absorption), critical distance, mean free path and
//! the early reflections of a shoebox room (image sources).

use super::material::Material;
use super::{BANDS, SPEED_OF_SOUND};

/// A room. Plain `Copy` data: safe to send to the audio thread and to set every frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomSettings {
    /// Width, height and depth in metres (a shoebox of the same volume and proportions works for
    /// any shape). Clamped to 1..200 m.
    pub size: [f32; 3],
    /// What the walls, floor and ceiling are made of.
    pub material: Material,
    /// 0..1: furniture, people, soft furnishing. Adds absorption (up to the floor area of
    /// upholstery), which shortens the tail, mostly in the mids and highs.
    pub furnishing: f32,
    /// 0..1: how much of the boundary is open air (0 a closed room, 0.5 a courtyard or a ruin
    /// without a roof, 1 an open field). Open area absorbs everything, and an open ceiling and
    /// walls give no early reflections; the ground always reflects.
    pub openness: f32,
}

impl Default for RoomSettings {
    fn default() -> Self {
        RoomPreset::SmallRoom.settings()
    }
}

/// Named starting points. Each is a [`RoomSettings`]; their reverberation times were checked
/// against measured impulse responses of similar spaces (see `docs/rooms.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RoomPreset {
    /// A furnished bedroom or office, 4 x 2.5 x 3.5 m. RT60 about 0.4 s.
    #[default]
    SmallRoom = 0,
    /// A log cabin, 5 x 2.6 x 6 m of timber. About 0.6 s, warm.
    WoodenCabin,
    /// A stone hall, 18 x 9 x 28 m. About 2.3 s.
    StoneHall,
    /// A stone cathedral, 28 x 26 x 75 m with pews. About 4 s.
    Cathedral,
    /// A rock cave, 14 x 7 x 35 m. About 4 s, dark and diffuse.
    Cave,
    /// A forest: trees scatter sound into a soft tail of about 1.5 s with no distinct echoes.
    Forest,
    /// An open field: only the ground reflects.
    OpenField,
    /// A long plastered corridor, 2.2 x 2.8 x 25 m. About 1.1 s with flutter between the walls.
    Corridor,
    /// A tiled bathroom, 2.5 x 2.4 x 3 m. About 0.6 s and bright.
    Bathroom,
    /// A steel tank, 3.5 x 3.5 x 8 m. About 3.5 s, metallic.
    MetalTank,
}

impl RoomPreset {
    pub const ALL: [RoomPreset; 10] = [
        RoomPreset::SmallRoom,
        RoomPreset::WoodenCabin,
        RoomPreset::StoneHall,
        RoomPreset::Cathedral,
        RoomPreset::Cave,
        RoomPreset::Forest,
        RoomPreset::OpenField,
        RoomPreset::Corridor,
        RoomPreset::Bathroom,
        RoomPreset::MetalTank,
    ];
    pub const NAMES: [&'static str; 10] =
        ["Small room", "Wooden cabin", "Stone hall", "Cathedral", "Cave", "Forest", "Open field", "Corridor", "Bathroom", "Metal tank"];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    pub fn from_index(i: usize) -> RoomPreset {
        Self::ALL[i.min(Self::ALL.len() - 1)]
    }

    /// Case-insensitive; spaces, dashes and underscores are interchangeable (`stone_hall`,
    /// `Stone hall`). `tiled`, `tank`, `outdoors`, `hall`, `church` and `cabin` also work.
    pub fn from_name(name: &str) -> Option<RoomPreset> {
        let norm = |s: &str| -> String { s.trim().to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect() };
        let n = norm(name);
        let alias = match n.as_str() {
            "room" | "small" | "bedroom" | "office" => "smallroom",
            "cabin" | "wood" | "wooden" => "woodencabin",
            "hall" | "stone" => "stonehall",
            "church" => "cathedral",
            "field" | "outdoors" | "outside" | "open" => "openfield",
            "tiled" | "tiles" | "bathroomtiled" | "shower" => "bathroom",
            "tank" | "metal" => "metaltank",
            other => other,
        };
        Self::NAMES.iter().position(|p| norm(p) == alias).map(Self::from_index)
    }

    pub fn settings(self) -> RoomSettings {
        let r = |size: [f32; 3], material, furnishing, openness| RoomSettings { size, material, furnishing, openness };
        match self {
            RoomPreset::SmallRoom => r([4.0, 2.5, 3.5], Material::Plaster, 1.0, 0.0),
            RoomPreset::WoodenCabin => r([5.0, 2.6, 6.0], Material::Wood, 0.5, 0.0),
            RoomPreset::StoneHall => r([18.0, 9.0, 28.0], Material::Stone, 0.9, 0.0),
            RoomPreset::Cathedral => r([26.0, 24.0, 65.0], Material::Stone, 1.0, 0.0),
            RoomPreset::Cave => r([16.0, 8.0, 40.0], Material::Rock, 0.0, 0.01),
            RoomPreset::Forest => r([60.0, 20.0, 60.0], Material::Foliage, 0.0, 0.3),
            RoomPreset::OpenField => r([100.0, 50.0, 100.0], Material::Grass, 0.0, 1.0),
            RoomPreset::Corridor => r([2.2, 2.8, 25.0], Material::Plaster, 0.3, 0.0),
            RoomPreset::Bathroom => r([2.5, 2.4, 3.0], Material::Tile, 1.0, 0.0),
            RoomPreset::MetalTank => r([3.5, 3.5, 8.0], Material::Metal, 0.0, 0.02),
        }
    }
}

/// Energy attenuation of air, 1/m, at [`BANDS`] (20 C, 50 % relative humidity; ISO 9613-1).
/// Matters only in large rooms, where it is what makes the highs of a cathedral die first.
pub const AIR_ABSORPTION: [f32; 6] = [0.0001, 0.0003, 0.0006, 0.001, 0.0019, 0.0068];

/// Absorption of furnishing and people per square metre of floor at `furnishing` 1.
const FURNISHING: [f32; 6] = [0.15, 0.30, 0.45, 0.55, 0.60, 0.60];

/// Acoustic quantities of a [`RoomSettings`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomAcoustics {
    pub size: [f32; 3],
    pub volume: f32,
    pub surface: f32,
    /// Reverberation time (60 dB decay) in seconds at [`BANDS`].
    pub rt60: [f32; 6],
    /// Mean absorption coefficient of the boundary at [`BANDS`], open area included.
    pub alpha: [f32; 6],
    /// Mean free path 4V/S in metres: the average distance between reflections.
    pub mean_free_path: f32,
    /// Distance at which direct and reverberant sound are equally loud (500 Hz-1 kHz), metres.
    pub critical_distance: f32,
}

impl RoomAcoustics {
    /// Mid-frequency reverberation time (mean of 500 Hz and 1 kHz), the usual single figure.
    pub fn rt60_mid(&self) -> f32 {
        0.5 * (self.rt60[2] + self.rt60[3])
    }

    /// Sabine's estimate at band `b` (0.161 V / A), for comparison with Eyring's.
    pub fn sabine(&self, b: usize) -> f32 {
        let a = self.surface * self.alpha[b] + 4.0 * AIR_ABSORPTION[b] * self.volume;
        (0.161 * self.volume / a.max(1e-6)).min(30.0)
    }
}

impl RoomSettings {
    pub fn from_preset(p: RoomPreset) -> Self {
        p.settings()
    }

    /// The same room with every field clamped to its range (non-finite values fall back to the
    /// small room).
    pub fn sanitized(&self) -> RoomSettings {
        let d = RoomPreset::SmallRoom.settings();
        let f = |x: f32, lo: f32, hi: f32, def: f32| if x.is_finite() { x.clamp(lo, hi) } else { def };
        RoomSettings {
            size: [f(self.size[0], 1.0, 200.0, d.size[0]), f(self.size[1], 1.0, 200.0, d.size[1]), f(self.size[2], 1.0, 200.0, d.size[2])],
            material: self.material,
            furnishing: f(self.furnishing, 0.0, 1.0, 0.0),
            openness: f(self.openness, 0.0, 1.0, 0.0),
        }
    }

    /// A room of `volume` cubic metres with this room's proportions.
    pub fn with_volume(mut self, volume: f32) -> RoomSettings {
        let s = self.sanitized();
        let v = s.size[0] * s.size[1] * s.size[2];
        let k = (volume.max(1.0) / v).cbrt();
        self.size = [s.size[0] * k, s.size[1] * k, s.size[2] * k];
        self.sanitized()
    }

    /// Reverberation time, critical distance and friends (Eyring with air absorption).
    pub fn acoustics(&self) -> RoomAcoustics {
        let s = self.sanitized();
        let [w, h, d] = s.size;
        let volume = w * h * d;
        let surface = 2.0 * (w * h + w * d + h * d);
        let floor = w * d;
        let mat = s.material.absorption();
        let mut alpha = [0.0; 6];
        let mut rt60 = [0.0; 6];
        for b in 0..6 {
            let furnished = (surface * mat[b] + s.furnishing * floor * FURNISHING[b]) / surface;
            let a = (s.openness + (1.0 - s.openness) * furnished).clamp(0.0, 0.999);
            alpha[b] = a;
            let area = -surface * (1.0 - a).ln() + 4.0 * AIR_ABSORPTION[b] * volume;
            rt60[b] = (0.161 * volume / area.max(1e-6)).clamp(0.05, 20.0);
        }
        let t_mid = 0.5 * (rt60[2] + rt60[3]);
        RoomAcoustics {
            size: s.size,
            volume,
            surface,
            rt60,
            alpha,
            mean_free_path: 4.0 * volume / surface,
            critical_distance: 0.057 * (volume / t_mid).sqrt(),
        }
    }
}

/// Most early reflections a room renders.
pub const MAX_TAPS: usize = 24;

/// One early reflection: delay after the direct sound, gain relative to the direct sound, and
/// where it comes from (-1 left .. 1 right).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reflection {
    pub delay: f32,
    pub gain: f32,
    pub pan: f32,
}

/// Early reflections of a shoebox room by the image-source method, first and second order,
/// for a listener at 40 % of the width and depth facing a source `distance` metres ahead (both
/// at head height). Returns the reflections sorted by delay and how many there are. Reflection
/// gains are relative to the direct sound: spreading (direct distance over path length) times
/// the specular reflection factor of each surface hit; an open ceiling or wall reflects nothing.
pub fn early_reflections(settings: &RoomSettings, distance: f32) -> ([Reflection; MAX_TAPS], usize) {
    let s = settings.sanitized();
    let [w, h, d] = s.size;
    let mat = s.material.absorption();
    let alpha_mid = 0.5 * (mat[2] + mat[3]);
    let specular = (1.0 - s.material.scattering()).sqrt();
    let refl = (1.0 - alpha_mid).sqrt() * specular;
    let ground = (1.0 - alpha_mid).sqrt() * specular;
    let open = s.openness;
    let wall_r = refl * (1.0 - open).max(0.0);
    let ceil_r = refl * (1.0 - (open * 2.0).min(1.0));
    // Listener and source, kept 0.3 m inside the walls.
    let head = (0.6 * h).min(1.7);
    let lx = 0.4 * w;
    let lz = 0.4 * d;
    let dist = if distance.is_finite() { distance.clamp(0.25, 1000.0) } else { 2.0 };
    let sx = (lx + 0.25 * dist).clamp(0.3, (w - 0.3).max(0.3));
    let sz = (lz + 0.97 * dist).clamp(0.3, (d - 0.3).max(0.3));
    let sy = head;
    let listener = [lx, head, lz];
    let source = [sx, sy, sz];
    // Relative to the direct path between where they actually stand (a small room cannot hold
    // a source further away than its walls).
    let direct = {
        let (dx, dy, dz) = (sx - lx, sy - head, sz - lz);
        (dx * dx + dy * dy + dz * dz).sqrt().max(0.25)
    };
    let dims = [w, h, d];
    let mut out = [Reflection::default(); MAX_TAPS];
    let mut n = 0usize;
    // Per axis an image is 2 n L + (1 - 2 p) x_s; it hits the low wall |n - p| times and the high
    // wall |n| times.
    let mut push = |r: Reflection| {
        if r.gain <= 1e-4 {
            return;
        }
        if n < MAX_TAPS {
            out[n] = r;
            n += 1;
        } else {
            // Keep the strongest.
            let (mut wi, mut wg) = (0, f32::MAX);
            for (i, t) in out.iter().enumerate() {
                if t.gain < wg {
                    (wi, wg) = (i, t.gain);
                }
            }
            if r.gain > wg {
                out[wi] = r;
            }
        }
    };
    for nx in -1i32..=1 {
        for px in 0..2i32 {
            for ny in -1i32..=1 {
                for py in 0..2i32 {
                    for nz in -1i32..=1 {
                        for pz in 0..2i32 {
                            let ns = [nx, ny, nz];
                            let ps = [px, py, pz];
                            let mut order = 0;
                            let mut gain = 1.0f32;
                            let mut img = [0.0f32; 3];
                            for a in 0..3 {
                                let lo = (ns[a] - ps[a]).unsigned_abs();
                                let hi = ns[a].unsigned_abs();
                                order += lo + hi;
                                let (rlo, rhi) = match a {
                                    1 => (ground, ceil_r),
                                    _ => (wall_r, wall_r),
                                };
                                gain *= rlo.powi(lo as i32) * rhi.powi(hi as i32);
                                img[a] = 2.0 * ns[a] as f32 * dims[a] + (1 - 2 * ps[a]) as f32 * source[a];
                            }
                            if order == 0 || order > 2 {
                                continue;
                            }
                            let dx = img[0] - listener[0];
                            let dy = img[1] - listener[1];
                            let dz = img[2] - listener[2];
                            let path = (dx * dx + dy * dy + dz * dz).sqrt().max(direct);
                            let horiz = (dx * dx + dz * dz).sqrt().max(1e-3);
                            push(Reflection {
                                delay: (path - direct) / SPEED_OF_SOUND,
                                gain: gain * direct / path,
                                pan: (dx / horiz).clamp(-1.0, 1.0),
                            });
                        }
                    }
                }
            }
        }
    }
    out[..n].sort_unstable_by(|a, b| a.delay.total_cmp(&b.delay)); // unstable: never allocates
    (out, n)
}

/// Octave band index nearest `hz`.
pub fn band_index(hz: f32) -> usize {
    BANDS.iter().enumerate().min_by(|a, b| (a.1 / hz).ln().abs().total_cmp(&(b.1 / hz).ln().abs())).map(|(i, _)| i).unwrap_or(0)
}
