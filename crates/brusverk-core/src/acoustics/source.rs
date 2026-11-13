//! One source's acoustics: the wall/portal filter, the obstruction filter and the room, in the
//! order sound meets them.
//!
//! ```text
//!   source ──> wall + portal ──┬──> obstruction ──> direct ──┐
//!                              └──> room (send) ──> reverb ──┴──> out
//! ```
//!
//! The wall is between the source and the listener's room, so the room hears the sound after
//! the wall. An obstruction stands inside the room: it shadows only the direct path, and the
//! room's reflections still arrive (this is why a voice behind a pillar sounds dull but not
//! distant).

use super::material::Wall;
use super::on;
use super::occlusion::{OcclusionParams, Occluder};
use super::reverb::Room;
use super::room::{RoomPreset, RoomSettings};
use crate::model::{Model, ModelDesc};

/// Everything a game sets per source. Plain `Copy` data; set it every frame if you like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceParams {
    /// 0..1: behind a wall (see [`OcclusionParams::occlusion`]).
    pub occlusion: f32,
    pub wall: Wall,
    /// Metres; 0 = the wall's reference thickness.
    pub thickness: f32,
    /// 0..1: open share of the path through the wall.
    pub portal: f32,
    /// 0..1: an obstacle in the same room.
    pub obstruction: f32,
    /// 0..1: extra bass through the wall when the sound is loud.
    pub bass_leak: f32,
    /// Level of the room's sound: 0 dry (no room), 1 physical, up to 4.
    pub room_send: f32,
    /// Source-to-listener distance in metres, for the early reflections and the
    /// direct-to-reverberant balance. The direct sound is not attenuated here (a game engine's
    /// 3D player already does that); see the docs.
    pub distance: f32,
}

impl Default for SourceParams {
    fn default() -> Self {
        SourceParams { occlusion: 0.0, wall: Wall::WoodDoor, thickness: 0.0, portal: 0.0, obstruction: 0.0, bass_leak: 0.5, room_send: 0.0, distance: 3.0 }
    }
}

impl SourceParams {
    fn wall_params(&self) -> OcclusionParams {
        OcclusionParams { occlusion: self.occlusion, wall: self.wall, thickness: self.thickness, portal: self.portal, obstruction: 0.0, bass_leak: self.bass_leak }
    }

    fn obstruction_params(&self) -> OcclusionParams {
        OcclusionParams { occlusion: 0.0, obstruction: self.obstruction, bass_leak: 0.0, ..OcclusionParams::default() }
    }

    /// True when the source is dry and unoccluded: the processor then leaves samples untouched.
    pub fn is_off(&self) -> bool {
        !on(self.occlusion) && !on(self.obstruction) && !on(self.room_send)
    }
}

/// Per-source processor: occlusion, obstruction, portal and room. Allocation happens in
/// [`Acoustics::new`] (about 0.45 MB at 48 kHz for the room) or [`Acoustics::install_room`]
/// only; [`Acoustics::process`] never allocates, locks or blocks. With
/// [`SourceParams::is_off`] and nothing still ringing it returns the input bit for bit.
pub struct Acoustics {
    params: SourceParams,
    wall: Occluder,
    obstruct: Occluder,
    room: Option<Box<Room>>,
    /// The room to be in (kept for a room installed later).
    room_settings: RoomSettings,
    transition: f32,
    room_live: bool,
}

impl Acoustics {
    /// With a room.
    pub fn new(sample_rate: f32) -> Acoustics {
        let mut a = Acoustics::without_room(sample_rate);
        a.room = Some(Box::new(Room::new(sample_rate)));
        a
    }

    /// Occlusion only (a few hundred bytes); [`Acoustics::install_room`] adds the room later.
    /// Until then `room_send` does nothing.
    pub fn without_room(sample_rate: f32) -> Acoustics {
        Acoustics {
            params: SourceParams::default(),
            wall: Occluder::new(sample_rate),
            obstruct: Occluder::new(sample_rate),
            room: None,
            room_settings: RoomSettings::default(),
            transition: 0.6,
            room_live: false,
        }
    }

    /// Give a room to an occlusion-only processor (allocate it off the audio thread with
    /// `Box::new(Room::new(sr))`). It starts in the current room at once.
    pub fn install_room(&mut self, mut room: Box<Room>) {
        room.snap_to(&self.room_settings);
        room.set_transition(self.transition);
        room.set_send(self.params.room_send);
        room.set_distance(self.params.distance);
        self.room_live = self.params.room_send > 0.0;
        self.room = Some(room);
    }

    pub fn has_room(&self) -> bool {
        self.room.is_some()
    }

    pub fn params(&self) -> &SourceParams {
        &self.params
    }

    pub fn set_params(&mut self, p: &SourceParams) {
        self.params = *p;
        self.wall.set(&p.wall_params());
        self.obstruct.set(&p.obstruction_params());
        if let Some(room) = &mut self.room {
            room.set_send(p.room_send);
            room.set_distance(p.distance);
            if p.room_send > 0.0 {
                self.room_live = true;
            }
        }
    }

    /// The room the listener is in (the source's sound is heard in it).
    pub fn set_room(&mut self, room: &RoomSettings) {
        self.room_settings = room.sanitized();
        if let Some(r) = &mut self.room {
            r.set_room(room);
        }
    }

    pub fn set_room_preset(&mut self, preset: RoomPreset) {
        self.set_room(&preset.settings());
    }

    /// Seconds a change to a room of another size takes (default 0.6).
    pub fn set_transition(&mut self, secs: f32) {
        self.transition = secs;
        if let Some(r) = &mut self.room {
            r.set_transition(secs);
        }
    }

    /// Jump every smoothed value to its target and the room to `room` at once (a source that
    /// spawns behind a wall or inside a room).
    pub fn snap(&mut self, room: Option<&RoomSettings>) {
        self.wall.snap();
        self.obstruct.snap();
        if let Some(s) = room {
            self.room_settings = s.sanitized();
            if let Some(r) = &mut self.room {
                r.snap_to(s);
            }
        }
    }

    pub fn room(&self) -> Option<&Room> {
        self.room.as_deref()
    }

    pub fn room_mut(&mut self) -> Option<&mut Room> {
        self.room.as_deref_mut()
    }

    /// The room this source is heard in (also before a room processor is installed).
    pub fn room_settings(&self) -> RoomSettings {
        self.room_settings
    }

    pub fn reset(&mut self) {
        self.wall.reset();
        self.obstruct.reset();
        if let Some(r) = &mut self.room {
            r.reset();
        }
    }

    /// True when processing would change nothing (all off, nothing ringing).
    pub fn is_bypassed(&self) -> bool {
        self.wall.is_bypassed() && self.obstruct.is_bypassed() && !self.room_live
    }

    /// True when the room still rings (keep rendering after the source has finished).
    pub fn is_ringing(&self) -> bool {
        self.room_live && self.room.as_ref().is_some_and(|r| !r.is_silent())
    }

    /// Process a stereo block in place. Never allocates, locks or blocks.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.is_bypassed() {
            return;
        }
        let n = left.len().min(right.len());
        self.wall.process(&mut left[..n], &mut right[..n]);
        let room = match &mut self.room {
            Some(r) if self.room_live => r,
            _ => {
                self.obstruct.process(&mut left[..n], &mut right[..n]);
                return;
            }
        };
        const CHUNK: usize = 256;
        let mut wl = [0.0f32; CHUNK];
        let mut wr = [0.0f32; CHUNK];
        let mut start = 0;
        while start < n {
            let end = (start + CHUNK).min(n);
            let m = end - start;
            wl[..m].iter_mut().for_each(|s| *s = 0.0);
            wr[..m].iter_mut().for_each(|s| *s = 0.0);
            room.process(&left[start..end], &right[start..end], &mut wl[..m], &mut wr[..m]);
            self.obstruct.process(&mut left[start..end], &mut right[start..end]);
            for i in 0..m {
                left[start + i] += wl[i];
                right[start + i] += wr[i];
            }
            start = end;
        }
        // Dry again and the room has faded out: drop it until the next send.
        if !on(self.params.room_send) && room.is_muted() {
            room.reset();
            self.room_live = false;
        }
    }
}

/// A [`Model`] heard through [`Acoustics`]: any generator in a room, behind a wall. Events keep
/// reporting `is_finished() == false` until the room's tail has died.
pub struct Placed {
    model: Box<dyn Model>,
    fx: Acoustics,
}

impl Placed {
    pub fn new(model: Box<dyn Model>) -> Placed {
        let sr = model.sample_rate();
        Placed { model, fx: Acoustics::new(sr) }
    }

    pub fn acoustics(&self) -> &Acoustics {
        &self.fx
    }

    pub fn acoustics_mut(&mut self) -> &mut Acoustics {
        &mut self.fx
    }

    pub fn model(&self) -> &dyn Model {
        self.model.as_ref()
    }

    pub fn into_inner(self) -> Box<dyn Model> {
        self.model
    }
}

impl Model for Placed {
    fn desc(&self) -> &ModelDesc {
        self.model.desc()
    }
    fn set_input(&mut self, index: usize, value: f32) {
        self.model.set_input(index, value)
    }
    fn input(&self, index: usize) -> f32 {
        self.model.input(index)
    }
    fn set_param(&mut self, index: usize, value: f32) {
        self.model.set_param(index, value)
    }
    fn param(&self, index: usize) -> f32 {
        self.model.param(index)
    }
    fn snap(&mut self) {
        self.model.snap()
    }
    fn trigger(&mut self) {
        self.model.trigger()
    }
    fn is_finished(&self) -> bool {
        self.model.is_finished() && !self.fx.is_ringing()
    }
    fn render_mono(&mut self, out: &mut [f32]) {
        self.model.render_mono(out);
        if self.fx.is_bypassed() {
            return;
        }
        let mut r = [0.0f32; 256];
        for chunk in out.chunks_mut(256) {
            let n = chunk.len();
            r[..n].copy_from_slice(chunk);
            self.fx.process(chunk, &mut r[..n]);
            for i in 0..n {
                chunk[i] = 0.5 * (chunk[i] + r[i]);
            }
        }
    }
    fn render_stereo(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.model.render_stereo(left, right);
        self.fx.process(left, right);
    }
    fn length_secs(&self) -> Option<f32> {
        let tail = if self.fx.params().room_send > 0.0 && self.fx.has_room() { self.fx.room_settings().acoustics().rt60.iter().fold(0.0f32, |a, &b| a.max(b)) * 1.2 } else { 0.0 };
        self.model.length_secs().map(|l| l + tail)
    }
    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.model.set_pitch_ratio(ratio)
    }
    fn transposes(&self) -> bool {
        self.model.transposes()
    }
    fn peak(&self) -> f32 {
        self.model.peak()
    }
    fn rpm(&self) -> Option<f32> {
        self.model.rpm()
    }
    fn sample_rate(&self) -> f32 {
        self.model.sample_rate()
    }
}
