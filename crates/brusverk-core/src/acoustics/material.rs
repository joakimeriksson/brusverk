//! Surface materials (how much sound a room's surfaces absorb) and walls (how much sound gets
//! through them), from published octave-band tables.
//!
//! Every table has six octave bands: 125, 250, 500, 1000, 2000 and 4000 Hz ([`super::BANDS`]).

use super::BANDS;

/// What a room's surfaces are made of. Sets the absorption coefficients that give the
/// reverberation time with the room's size (Sabine/Eyring), and how diffuse its reflections are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Material {
    /// Painted plaster or drywall: an ordinary room.
    #[default]
    Plaster = 0,
    /// Timber boards and panelling: absorbs some bass (the panels flex), warm.
    Wood,
    /// Dressed stone and marble: very hard, long and even.
    Stone,
    /// Painted concrete: hard, a little rough.
    Concrete,
    /// Unglazed brick.
    Brick,
    /// Glazed tiles: a bathroom, a pool hall. Bright.
    Tile,
    /// Large panes of glass: absorbs low frequencies by flexing.
    Glass,
    /// Steel plate: almost no absorption, metallic ring.
    Metal,
    /// Carpet on concrete: absorbs the highs.
    Carpet,
    /// Heavy curtains and soft furnishing: absorbs mids and highs strongly.
    Cloth,
    /// Rough natural rock: a cave.
    Rock,
    /// Leaves and branches: scatter more than they reflect.
    Foliage,
    /// Grass and soft earth: the ground outdoors.
    Grass,
}

impl Material {
    pub const ALL: [Material; 13] = [
        Material::Plaster,
        Material::Wood,
        Material::Stone,
        Material::Concrete,
        Material::Brick,
        Material::Tile,
        Material::Glass,
        Material::Metal,
        Material::Carpet,
        Material::Cloth,
        Material::Rock,
        Material::Foliage,
        Material::Grass,
    ];
    pub const NAMES: [&'static str; 13] =
        ["plaster", "wood", "stone", "concrete", "brick", "tile", "glass", "metal", "carpet", "cloth", "rock", "foliage", "grass"];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    pub fn from_index(i: usize) -> Material {
        Self::ALL[i.min(Self::ALL.len() - 1)]
    }

    /// Case-insensitive; also accepts a few everyday words (`cave`, `curtain`, `tiled`,
    /// `outdoors`, `drywall`, `steel`, `marble`).
    pub fn from_name(name: &str) -> Option<Material> {
        let n = name.trim().to_ascii_lowercase();
        let alias = match n.as_str() {
            "drywall" | "gypsum" | "painted" => "plaster",
            "timber" | "log" | "wooden" => "wood",
            "marble" | "masonry" => "stone",
            "tiles" | "tiled" | "ceramic" => "tile",
            "steel" | "iron" => "metal",
            "curtain" | "curtains" | "fabric" | "soft" => "cloth",
            "cave" | "rough rock" => "rock",
            "leaves" | "trees" | "forest" => "foliage",
            "ground" | "earth" | "outdoors" | "outdoor" | "field" => "grass",
            other => other,
        };
        Self::NAMES.iter().position(|m| *m == alias).map(Self::from_index)
    }

    /// Random-incidence absorption coefficients at [`BANDS`] (typical published values: Kuttruff,
    /// *Room Acoustics*; Long, *Architectural Acoustics*; the common Sabine tables). Stone, tile
    /// and rock carry a little extra bass absorption for the doors, windows and fixtures every
    /// real room has (fitted to measured impulse responses; without it halls boom for 6 s).
    /// Foliage is an effective value: trees scatter the mids and highs back, bass escapes.
    pub fn absorption(self) -> [f32; 6] {
        match self {
            Material::Plaster => [0.12, 0.09, 0.06, 0.05, 0.05, 0.05],
            Material::Wood => [0.19, 0.14, 0.10, 0.08, 0.08, 0.09],
            Material::Stone => [0.06, 0.05, 0.04, 0.05, 0.06, 0.07],
            Material::Concrete => [0.02, 0.03, 0.04, 0.05, 0.07, 0.08],
            Material::Brick => [0.03, 0.03, 0.03, 0.04, 0.05, 0.07],
            Material::Tile => [0.06, 0.04, 0.02, 0.02, 0.02, 0.03],
            Material::Glass => [0.18, 0.06, 0.04, 0.03, 0.02, 0.02],
            Material::Metal => [0.01, 0.01, 0.01, 0.01, 0.015, 0.02],
            Material::Carpet => [0.02, 0.06, 0.14, 0.37, 0.60, 0.65],
            Material::Cloth => [0.14, 0.35, 0.55, 0.72, 0.70, 0.65],
            Material::Rock => [0.05, 0.05, 0.05, 0.06, 0.07, 0.08],
            Material::Foliage => [0.40, 0.30, 0.20, 0.18, 0.22, 0.28],
            Material::Grass => [0.11, 0.26, 0.60, 0.69, 0.92, 0.99],
        }
    }

    /// Share of reflected sound scattered diffusely instead of mirrored (0 = a mirror). Scattering
    /// turns distinct early echoes into a smooth tail.
    pub fn scattering(self) -> f32 {
        match self {
            Material::Plaster | Material::Tile | Material::Glass | Material::Metal => 0.1,
            Material::Wood | Material::Concrete => 0.2,
            Material::Stone | Material::Brick => 0.3,
            Material::Carpet | Material::Cloth => 0.4,
            Material::Rock => 0.6,
            Material::Foliage => 0.9,
            Material::Grass => 0.3,
        }
    }
}

/// How the transmission loss of a wall grows with its thickness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scaling {
    /// Mass law: twice the thickness (mass) adds 6 dB.
    Mass,
    /// A volume that absorbs on the way through (a hedge): the loss in dB grows with the depth.
    Depth,
}

/// What stands between a sound and the listener. Each has a measured-style transmission loss
/// (dB per octave band) at a reference thickness.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Wall {
    /// A heavy curtain or tent canvas.
    Cloth = 0,
    /// A hedge or a stand of bushes, 1 m deep.
    Foliage,
    /// A single 4 mm pane of glass (a window).
    Glass,
    /// An interior hollow-core door, 40 mm, with the usual gaps.
    #[default]
    WoodDoor,
    /// A solid timber or log wall, 100 mm.
    Wood,
    /// A stud partition with one layer of 12.5 mm plasterboard each side.
    Drywall,
    /// Half-brick (110 mm), plastered.
    Brick,
    /// Dense concrete, 150 mm.
    Concrete,
    /// Thick masonry, 0.5 m: a castle or a church wall.
    Stone,
    /// 1.5 mm steel plate: a container or a ship's bulkhead.
    Metal,
}

impl Wall {
    pub const ALL: [Wall; 10] = [
        Wall::Cloth,
        Wall::Foliage,
        Wall::Glass,
        Wall::WoodDoor,
        Wall::Wood,
        Wall::Drywall,
        Wall::Brick,
        Wall::Concrete,
        Wall::Stone,
        Wall::Metal,
    ];
    pub const NAMES: [&'static str; 10] =
        ["cloth", "foliage", "glass", "wood_door", "wood", "drywall", "brick", "concrete", "stone", "metal"];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    pub fn from_index(i: usize) -> Wall {
        Self::ALL[i.min(Self::ALL.len() - 1)]
    }

    /// Case-insensitive; spaces and dashes count as underscores, and `door`, `window`,
    /// `hedge`, `curtain`, `plasterboard`, `steel` and `rock` are understood.
    pub fn from_name(name: &str) -> Option<Wall> {
        let n: String = name.trim().to_ascii_lowercase().chars().map(|c| if c == ' ' || c == '-' { '_' } else { c }).collect();
        let alias = match n.as_str() {
            "door" | "wooden_door" | "wooddoor" => "wood_door",
            "window" | "pane" => "glass",
            "hedge" | "bush" | "bushes" | "leaves" | "trees" => "foliage",
            "curtain" | "tent" | "canvas" | "fabric" => "cloth",
            "plasterboard" | "gypsum" | "plaster" | "partition" => "drywall",
            "timber" | "log" | "wooden" | "wooden_wall" => "wood",
            "steel" | "iron" => "metal",
            "rock" | "masonry" => "stone",
            other => other,
        };
        Self::NAMES.iter().position(|m| *m == alias).map(Self::from_index)
    }

    /// Transmission loss in dB at [`BANDS`] for [`Wall::reference_thickness`]. Typical laboratory
    /// values (single leaves follow the mass law with a coincidence dip; glass dips at 4 kHz).
    pub fn reference_loss(self) -> [f32; 6] {
        match self {
            Wall::Cloth => [1.0, 2.0, 3.0, 4.0, 6.0, 8.0],
            Wall::Foliage => [1.0, 1.5, 2.0, 3.0, 5.0, 7.0],
            Wall::Glass => [18.0, 21.0, 26.0, 31.0, 33.0, 26.0],
            Wall::WoodDoor => [12.0, 15.0, 18.0, 20.0, 22.0, 24.0],
            Wall::Wood => [24.0, 28.0, 32.0, 36.0, 40.0, 42.0],
            Wall::Drywall => [17.0, 28.0, 37.0, 44.0, 40.0, 42.0],
            Wall::Brick => [35.0, 38.0, 42.0, 48.0, 54.0, 58.0],
            Wall::Concrete => [38.0, 43.0, 50.0, 57.0, 62.0, 66.0],
            Wall::Stone => [45.0, 50.0, 56.0, 62.0, 68.0, 70.0],
            Wall::Metal => [16.0, 22.0, 28.0, 34.0, 40.0, 44.0],
        }
    }

    /// Thickness in metres that [`Wall::reference_loss`] was measured at.
    pub fn reference_thickness(self) -> f32 {
        match self {
            Wall::Cloth => 0.005,
            Wall::Foliage => 1.0,
            Wall::Glass => 0.004,
            Wall::WoodDoor => 0.04,
            Wall::Wood => 0.1,
            Wall::Drywall => 0.1,
            Wall::Brick => 0.11,
            Wall::Concrete => 0.15,
            Wall::Stone => 0.5,
            Wall::Metal => 0.0015,
        }
    }

    pub fn scaling(self) -> Scaling {
        match self {
            Wall::Foliage => Scaling::Depth,
            _ => Scaling::Mass,
        }
    }

    /// Transmission loss in dB at [`BANDS`] for a wall `thickness` metres thick (0 or less means
    /// the reference thickness). Mass-law walls gain 6 dB per doubling (thickness ratio clamped
    /// to 1/4..8); a hedge's loss grows with its depth. Never above 80 dB.
    pub fn loss(self, thickness: f32) -> [f32; 6] {
        let r = self.reference_thickness();
        let t = if thickness.is_finite() && thickness > 0.0 { thickness } else { r };
        let mut tl = self.reference_loss();
        match self.scaling() {
            Scaling::Mass => {
                let add = 20.0 * (t / r).clamp(0.25, 8.0).log10();
                tl.iter_mut().for_each(|x| *x = (*x + add).clamp(0.0, 80.0));
            }
            Scaling::Depth => {
                let k = (t / r).clamp(0.0, 20.0);
                tl.iter_mut().for_each(|x| *x = (*x * k).clamp(0.0, 80.0));
            }
        }
        tl
    }
}

/// Linear interpolation of an octave-band table at `hz` (in log frequency), extrapolated flat
/// below 125 Hz and with the last octave's slope (halved) above 4 kHz.
pub fn band_value(table: &[f32; 6], hz: f32) -> f32 {
    let o = (hz.max(1.0) / BANDS[0]).log2();
    if o <= 0.0 {
        return table[0];
    }
    if o >= 5.0 {
        return table[5] + 0.5 * (table[5] - table[4]) * (o - 5.0);
    }
    let i = o.floor() as usize;
    let f = o - i as f32;
    table[i] + (table[i + 1] - table[i]) * f
}
