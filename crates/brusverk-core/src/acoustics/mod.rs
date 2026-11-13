//! Rooms, reverb and occlusion: any sound heard in a room and through walls, controlled from
//! game state with physical quantities.
//!
//! * [`RoomSettings`] / [`RoomPreset`]: a room as size, [`Material`], furnishing and openness.
//!   [`RoomSettings::acoustics`] gives its reverberation time per octave band (Eyring with air
//!   absorption), critical distance and mean free path.
//! * [`Room`]: the reverb for one source or one bus. Image-source early reflections and a
//!   feedback delay network that decays at the room's RT60 in each band. Moving between rooms
//!   cross-fades without clicks.
//! * [`Occluder`] / [`OcclusionParams`]: a [`Wall`]'s transmission loss (from its material and
//!   thickness), portals (an open door) and obstruction (a pillar), as a smoothed filter.
//! * [`Acoustics`]: one source's chain (wall, obstruction, room) driven by [`SourceParams`],
//!   and [`Placed`], which wraps any [`crate::Model`] in it.
//!
//! Everything allocates in its constructor only; processing never allocates, locks or blocks,
//! and every parameter is smoothed so it can change every frame. See `docs/rooms.md`.

pub mod material;
pub mod occlusion;
pub mod reverb;
pub mod room;
pub mod source;

pub use material::{Material, Wall};
pub use occlusion::{OcclusionParams, Occluder};
pub use reverb::{wet_energies, wet_ratio, Room};
pub use room::{RoomAcoustics, RoomPreset, RoomSettings};
pub use source::{Acoustics, Placed, SourceParams};

/// Octave band centres (Hz) of every table in this module.
pub const BANDS: [f32; 6] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];

/// Metres per second at 20 C.
pub const SPEED_OF_SOUND: f32 = 343.0;

/// A level that is switched on (NaN counts as off).
#[inline]
fn on(x: f32) -> bool {
    x > 0.0
}
