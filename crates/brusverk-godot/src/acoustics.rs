//! Rooms, reverb and occlusion in Godot.
//!
//! * [`BrusverkRoom3D`] / [`BrusverkRoom2D`]: a box-shaped zone with a room preset. While the
//!   listener (the current `AudioListener3D`/`2D`, else the current camera, else a node you
//!   name) is inside, it is the **listener room**: every `SoundGenerator` with a `room_send`
//!   above 0 and every bus with an [`AudioEffectBrusverkRoom`] that follows the listener sounds
//!   in it. Nested zones: the higher `priority` wins, then the smaller one.
//! * [`BrusverkOcclusion3D`] / [`BrusverkOcclusion2D`]: put one under a player. Each physics
//!   frame it casts rays from the listener to the player, reads the walls it crosses (their
//!   `brusverk_wall` metadata or a `brusverk_wall_<name>` group, measured thickness, an optional
//!   `brusverk_open` fraction for doors) and sets the player's occlusion, obstruction, portal and
//!   distance. Players with other streams get Godot's own low-pass and volume instead.
//! * [`BrusverkAcoustics`]: static helpers to set the listener room by hand and to list
//!   presets, materials and walls.
//! * [`AudioEffectBrusverkRoom`]: the same room (and wall) as a bus effect, so recorded sounds
//!   can share the rooms.

use std::ffi::c_void;
use std::sync::{Arc, Mutex, OnceLock};

use brusverk_core::acoustics::{Acoustics, Material, OcclusionParams, Occluder, Room, RoomPreset, RoomSettings, SourceParams, Wall};
use godot::classes::native::AudioFrame;
use godot::classes::{
    AudioEffect, AudioEffectInstance, AudioServer, AudioStreamPlayer3D, Engine, IAudioEffect, IAudioEffectInstance, INode2D, INode3D, Node, Node2D, Node3D, Object,
    PhysicsRayQueryParameters2D, PhysicsRayQueryParameters3D,
};
use godot::prelude::*;
use godot::register::info::{PropertyHint, PropertyInfo};
use godot_core::meta::RawPtr;

use crate::generator::SoundGeneratorPlayback;
use crate::props;
use crate::shared::Shared;

// ---- the listener room ----------------------------------------------------------------------

/// The room the listener is in, shared with every playback and bus effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListenerRoom {
    pub active: bool,
    pub settings: RoomSettings,
    pub transition: f32,
}

pub fn listener_room() -> &'static Arc<Shared<ListenerRoom>> {
    static L: OnceLock<Arc<Shared<ListenerRoom>>> = OnceLock::new();
    L.get_or_init(|| Shared::new(ListenerRoom { active: false, settings: RoomSettings::default(), transition: 0.6 }))
}

#[derive(Clone, Copy)]
struct Zone {
    id: i64,
    priority: i32,
    volume: f32,
    room: ListenerRoom,
}

/// Zones the listener is inside, by node instance id (main thread only). A manual room
/// ([`BrusverkAcoustics::set_listener_room`]) is the zone with id 0.
static ZONES: Mutex<Vec<Zone>> = Mutex::new(Vec::new());
const MANUAL: i64 = 0;

fn zones_update(id: i64, zone: Option<Zone>) {
    let mut zones = ZONES.lock().unwrap_or_else(|e| e.into_inner());
    let before = zones.iter().find(|z| z.id == id).copied();
    match (zone, before) {
        (None, None) => return,
        (Some(z), Some(b)) if z.priority == b.priority && z.room == b.room => return,
        _ => {}
    }
    zones.retain(|z| z.id != id);
    if let Some(z) = zone {
        zones.push(z);
    }
    let best = zones.iter().max_by(|a, b| a.priority.cmp(&b.priority).then(b.volume.total_cmp(&a.volume))).map(|z| z.room);
    let next = best.unwrap_or(ListenerRoom { active: false, ..listener_room().snapshot().0 });
    if listener_room().snapshot().0 != next {
        listener_room().publish(next);
    }
}

fn parse_preset(name: &str) -> RoomPreset {
    RoomPreset::from_name(name).unwrap_or_else(|| {
        godot_warn!("Brusverk: unknown room preset '{name}', using Small room. Presets: {}", RoomPreset::NAMES.join(", "));
        RoomPreset::SmallRoom
    })
}

fn parse_material(name: &str) -> Option<Material> {
    if name.is_empty() || name.eq_ignore_ascii_case(FROM_PRESET) {
        return None;
    }
    let m = Material::from_name(name);
    if m.is_none() {
        godot_warn!("Brusverk: unknown material '{name}'. Materials: {}", Material::NAMES.join(", "));
    }
    m
}

pub fn parse_wall(name: &str) -> Option<Wall> {
    let w = Wall::from_name(name);
    if w.is_none() && !name.is_empty() {
        godot_warn!("Brusverk: unknown wall '{name}'. Walls: {}", Wall::NAMES.join(", "));
    }
    w
}

const FROM_PRESET: &str = "from preset";

fn preset_hint() -> String {
    RoomPreset::NAMES.join(",")
}

fn material_hint() -> String {
    std::iter::once(FROM_PRESET).chain(Material::NAMES.iter().copied()).collect::<Vec<_>>().join(",")
}

fn wall_hint() -> String {
    Wall::NAMES.join(",")
}

/// A room from a preset with optional overrides (negative furnishing/openness keep the preset's).
fn compose_room(preset: &str, material: &str, size: Option<[f32; 3]>, furnishing: f32, openness: f32) -> RoomSettings {
    let mut s = parse_preset(preset).settings();
    if let Some(m) = parse_material(material) {
        s.material = m;
    }
    if let Some(sz) = size {
        s.size = sz;
    }
    if furnishing >= 0.0 {
        s.furnishing = furnishing;
    }
    if openness >= 0.0 {
        s.openness = openness;
    }
    s.sanitized()
}

fn room_dictionary(s: &RoomSettings) -> VarDictionary {
    let a = s.acoustics();
    let mut d = VarDictionary::new();
    d.set("size", Vector3::new(s.size[0], s.size[1], s.size[2]));
    d.set("material", &GString::from(s.material.name()));
    d.set("furnishing", s.furnishing);
    d.set("openness", s.openness);
    d.set("volume", a.volume);
    d.set("rt60", a.rt60_mid());
    d.set("rt60_bands", &PackedFloat32Array::from(&a.rt60[..]));
    d.set("critical_distance", a.critical_distance);
    d.set("mean_free_path", a.mean_free_path);
    d
}

/// Static helpers for rooms and walls.
///
/// ```gdscript
/// BrusverkAcoustics.set_listener_room("Cathedral")   # by hand, without a BrusverkRoom3D
/// print(BrusverkAcoustics.describe_room("Cave"))      # {rt60 = 5.2, critical_distance = 1.8, ...}
/// ```
#[derive(GodotClass)]
#[class(base=Object, init)]
pub struct BrusverkAcoustics {
    base: Base<Object>,
}

#[godot_api]
impl BrusverkAcoustics {
    /// Put the listener in a room by hand (wins over `BrusverkRoom` zones of a lower
    /// `priority`; default 0, zones default 0 too and the smaller room wins a tie).
    #[func]
    fn set_listener_room(preset: GString) {
        Self::set_listener_room_ex(preset, GString::new(), Vector3::ZERO, -1.0, -1.0, 0, 0.6);
    }

    /// Full form: a preset with overrides. Empty `material`, a zero `size` and negative
    /// `furnishing`/`openness` keep the preset's.
    #[func]
    fn set_listener_room_ex(preset: GString, material: GString, size: Vector3, furnishing: f64, openness: f64, priority: i64, transition_time: f64) {
        let size = (size.x > 0.0 && size.y > 0.0 && size.z > 0.0).then_some([size.x, size.y, size.z]);
        let s = compose_room(&preset.to_string(), &material.to_string(), size, furnishing as f32, openness as f32);
        let a = s.acoustics();
        zones_update(MANUAL, Some(Zone { id: MANUAL, priority: priority as i32, volume: a.volume, room: ListenerRoom { active: true, settings: s, transition: transition_time as f32 } }));
    }

    /// Remove the room set with `set_listener_room` (zones still apply).
    #[func]
    fn clear_listener_room() {
        zones_update(MANUAL, None);
    }

    /// The listener's room now: `{}` when outside every room, else size, material, rt60...
    #[func]
    fn get_listener_room() -> VarDictionary {
        let r = listener_room().snapshot().0;
        if r.active {
            room_dictionary(&r.settings)
        } else {
            VarDictionary::new()
        }
    }

    /// Size, material, reverberation time (s), critical distance (m) of a preset.
    #[func]
    fn describe_room(preset: GString) -> VarDictionary {
        room_dictionary(&parse_preset(&preset.to_string()).settings())
    }

    #[func]
    fn get_room_preset_names() -> PackedStringArray {
        RoomPreset::NAMES.iter().map(|n| GString::from(*n)).collect()
    }

    #[func]
    fn get_material_names() -> PackedStringArray {
        Material::NAMES.iter().map(|n| GString::from(*n)).collect()
    }

    #[func]
    fn get_wall_names() -> PackedStringArray {
        Wall::NAMES.iter().map(|n| GString::from(*n)).collect()
    }

    /// Transmission loss (dB) of a wall at 125, 250, 500, 1000, 2000 and 4000 Hz.
    #[func]
    fn get_wall_loss(wall: GString, thickness: f64) -> PackedFloat32Array {
        let w = parse_wall(&wall.to_string()).unwrap_or_default();
        PackedFloat32Array::from(&w.loss(thickness as f32)[..])
    }
}

// ---- room zones -------------------------------------------------------------------------------

const PROP_PRESET: &str = "preset";
const PROP_MATERIAL: &str = "material";

/// What both room nodes share.
struct ZoneCore {
    preset: GString,
    material: GString,
    inside: bool,
}

impl ZoneCore {
    fn new() -> ZoneCore {
        ZoneCore { preset: GString::from("Stone hall"), material: GString::from(FROM_PRESET), inside: false }
    }

    fn properties() -> Vec<PropertyInfo> {
        vec![props::string_property(PROP_PRESET, PropertyHint::ENUM, &preset_hint()), props::string_property(PROP_MATERIAL, PropertyHint::ENUM, &material_hint())]
    }

    fn get(&self, name: &str) -> Option<Variant> {
        match name {
            PROP_PRESET => Some(self.preset.to_variant()),
            PROP_MATERIAL => Some(self.material.to_variant()),
            _ => None,
        }
    }

    fn set(&mut self, name: &str, value: &Variant) -> bool {
        let text = value.try_to::<GString>().unwrap_or_default();
        match name {
            PROP_PRESET => self.preset = text,
            PROP_MATERIAL => self.material = if text.is_empty() { GString::from(FROM_PRESET) } else { text },
            _ => return false,
        }
        true
    }

    fn revert(name: &str) -> Option<Variant> {
        match name {
            PROP_PRESET => Some(GString::from("Stone hall").to_variant()),
            PROP_MATERIAL => Some(GString::from(FROM_PRESET).to_variant()),
            _ => None,
        }
    }

    /// Report whether the listener is inside (and with what room).
    #[allow(clippy::too_many_arguments)]
    fn report(&mut self, id: i64, inside: bool, enabled: bool, size: Option<[f32; 3]>, furnishing: f32, openness: f32, priority: i32, transition: f32) -> RoomSettings {
        let s = compose_room(&self.preset.to_string(), &self.material.to_string(), size, furnishing, openness);
        self.inside = inside && enabled;
        if self.inside {
            let volume = s.size[0] * s.size[1] * s.size[2];
            zones_update(id, Some(Zone { id, priority, volume, room: ListenerRoom { active: true, settings: s, transition } }));
        } else {
            zones_update(id, None);
        }
        s
    }
}

fn in_editor() -> bool {
    Engine::singleton().is_editor_hint()
}

fn listener_position_3d(node: &Gd<Node3D>, path: &NodePath) -> Option<Vector3> {
    if !path.is_empty() {
        return node.get_node_or_null(path).and_then(|n| n.try_cast::<Node3D>().ok()).map(|n| n.get_global_position());
    }
    let vp = node.get_viewport()?;
    if let Some(l) = vp.get_audio_listener_3d() {
        return Some(l.get_global_position());
    }
    vp.get_camera_3d().map(|c| c.get_global_position())
}

fn listener_position_2d(node: &Gd<Node2D>, path: &NodePath) -> Option<Vector2> {
    if !path.is_empty() {
        return node.get_node_or_null(path).and_then(|n| n.try_cast::<Node2D>().ok()).map(|n| n.get_global_position());
    }
    let vp = node.get_viewport()?;
    if let Some(l) = vp.get_audio_listener_2d() {
        return Some(l.get_global_position());
    }
    vp.get_camera_2d().map(|c| c.get_global_position())
}

/// A room in a 3D level: a box (`size`, centred on the node, rotated and moved with it). While
/// the listener is inside, sounds with a `room_send` are heard in this room.
///
/// ```gdscript
/// var hall := BrusverkRoom3D.new()
/// hall.preset = "Stone hall"
/// hall.size = Vector3(18, 9, 28)      # the zone, and (with size_is_room) the room's size
/// add_child(hall)
/// ```
#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct BrusverkRoom3D {
    /// The zone: a box this big, centred on the node, in metres.
    #[export]
    size: Vector3,
    /// Use the zone's size as the room's size (else the preset's).
    #[export]
    size_is_room: bool,
    /// 0..1 furniture and people (absorption); -1 keeps the preset's.
    #[export(range = (-1.0, 1.0, 0.01))]
    furnishing: f32,
    /// 0..1 open to the sky (a ruin, a courtyard); -1 keeps the preset's.
    #[export(range = (-1.0, 1.0, 0.01))]
    openness: f32,
    /// Nested rooms: the higher priority wins, then the smaller room.
    #[export]
    priority: i32,
    /// Seconds to cross into this room from another.
    #[export(range = (0.02, 5.0, 0.01))]
    transition_time: f32,
    /// The listener; empty means the current AudioListener3D, else the current camera.
    #[export]
    listener: NodePath,
    #[export]
    enabled: bool,
    core: ZoneCore,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for BrusverkRoom3D {
    fn init(base: Base<Node3D>) -> Self {
        BrusverkRoom3D {
            size: Vector3::new(10.0, 4.0, 10.0),
            size_is_room: true,
            furnishing: -1.0,
            openness: -1.0,
            priority: 0,
            transition_time: 0.6,
            listener: NodePath::default(),
            enabled: true,
            core: ZoneCore::new(),
            base,
        }
    }

    fn process(&mut self, _delta: f64) {
        if in_editor() {
            return;
        }
        let node = self.base().clone().upcast::<Node3D>();
        let inside = listener_position_3d(&node, &self.listener).is_some_and(|p| {
            let l = node.to_local(p);
            let h = self.size * 0.5;
            l.x.abs() <= h.x && l.y.abs() <= h.y && l.z.abs() <= h.z
        });
        let size = self.size_is_room.then_some([self.size.x, self.size.y, self.size.z]);
        let id = node.instance_id().to_i64();
        self.core.report(id, inside, self.enabled, size, self.furnishing, self.openness, self.priority, self.transition_time);
    }

    fn exit_tree(&mut self) {
        let id = self.base().instance_id().to_i64();
        self.core.inside = false;
        zones_update(id, None);
    }

    fn on_get_property_list(&mut self) -> Vec<PropertyInfo> {
        ZoneCore::properties()
    }

    fn on_get(&self, property: StringName) -> Option<Variant> {
        self.core.get(&property.to_string())
    }

    fn on_set(&mut self, property: StringName, value: Variant) -> bool {
        self.core.set(&property.to_string(), &value)
    }

    fn on_property_get_revert(&self, property: StringName) -> Option<Variant> {
        ZoneCore::revert(&property.to_string())
    }
}

#[godot_api]
impl BrusverkRoom3D {
    /// True while the listener is inside (and the room is enabled).
    #[func]
    fn is_listener_inside(&self) -> bool {
        self.core.inside
    }

    /// The room this zone stands for: size, material, rt60, critical_distance...
    #[func]
    fn get_room(&self) -> VarDictionary {
        let size = self.size_is_room.then_some([self.size.x, self.size.y, self.size.z]);
        room_dictionary(&compose_room(&self.core.preset.to_string(), &self.core.material.to_string(), size, self.furnishing, self.openness))
    }
}

/// A room in a 2D level: a rectangle (`size` in pixels, centred on the node). `pixels_per_meter`
/// and `height` (metres) turn it into a room.
#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct BrusverkRoom2D {
    /// The zone in pixels, centred on the node.
    #[export]
    size: Vector2,
    #[export(range = (1.0, 1000.0, 0.1))]
    pixels_per_meter: f32,
    /// The room's height in metres (2D levels have none).
    #[export(range = (1.0, 100.0, 0.1))]
    height: f32,
    #[export]
    size_is_room: bool,
    #[export(range = (-1.0, 1.0, 0.01))]
    furnishing: f32,
    #[export(range = (-1.0, 1.0, 0.01))]
    openness: f32,
    #[export]
    priority: i32,
    #[export(range = (0.02, 5.0, 0.01))]
    transition_time: f32,
    #[export]
    listener: NodePath,
    #[export]
    enabled: bool,
    core: ZoneCore,
    base: Base<Node2D>,
}

#[godot_api]
impl INode2D for BrusverkRoom2D {
    fn init(base: Base<Node2D>) -> Self {
        BrusverkRoom2D {
            size: Vector2::new(640.0, 320.0),
            pixels_per_meter: 32.0,
            height: 3.0,
            size_is_room: true,
            furnishing: -1.0,
            openness: -1.0,
            priority: 0,
            transition_time: 0.6,
            listener: NodePath::default(),
            enabled: true,
            core: ZoneCore::new(),
            base,
        }
    }

    fn process(&mut self, _delta: f64) {
        if in_editor() {
            return;
        }
        let node = self.base().clone().upcast::<Node2D>();
        let inside = listener_position_2d(&node, &self.listener).is_some_and(|p| {
            let l = node.to_local(p);
            l.x.abs() <= self.size.x * 0.5 && l.y.abs() <= self.size.y * 0.5
        });
        let ppm = self.pixels_per_meter.max(0.001);
        let size = self.size_is_room.then_some([self.size.x / ppm, self.height, self.size.y / ppm]);
        let id = node.instance_id().to_i64();
        self.core.report(id, inside, self.enabled, size, self.furnishing, self.openness, self.priority, self.transition_time);
    }

    fn exit_tree(&mut self) {
        let id = self.base().instance_id().to_i64();
        self.core.inside = false;
        zones_update(id, None);
    }

    fn on_get_property_list(&mut self) -> Vec<PropertyInfo> {
        ZoneCore::properties()
    }

    fn on_get(&self, property: StringName) -> Option<Variant> {
        self.core.get(&property.to_string())
    }

    fn on_set(&mut self, property: StringName, value: Variant) -> bool {
        self.core.set(&property.to_string(), &value)
    }

    fn on_property_get_revert(&self, property: StringName) -> Option<Variant> {
        ZoneCore::revert(&property.to_string())
    }
}

#[godot_api]
impl BrusverkRoom2D {
    #[func]
    fn is_listener_inside(&self) -> bool {
        self.core.inside
    }

    #[func]
    fn get_room(&self) -> VarDictionary {
        let ppm = self.pixels_per_meter.max(0.001);
        let size = self.size_is_room.then_some([self.size.x / ppm, self.height, self.size.y / ppm]);
        room_dictionary(&compose_room(&self.core.preset.to_string(), &self.core.material.to_string(), size, self.furnishing, self.openness))
    }
}

// ---- occlusion by raycasts --------------------------------------------------------------------

/// One surface a ray entered: the collider, and how far along the ray.
struct Hit {
    rid: Rid,
    collider: Option<Gd<Object>>,
    t: f32,
}

const MAX_HITS: usize = 8;

/// What the rays found, before smoothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathState {
    pub occlusion: f32,
    pub obstruction: f32,
    pub portal: f32,
    pub wall: Wall,
    pub thickness: f32,
    pub distance: f32,
}

impl Default for PathState {
    fn default() -> Self {
        PathState { occlusion: 0.0, obstruction: 0.0, portal: 0.0, wall: Wall::Drywall, thickness: 0.0, distance: 3.0 }
    }
}

/// Wall, thickness (if set) and open fraction a collider declares, from its metadata or groups
/// (or its parent's).
fn wall_of(collider: &Option<Gd<Object>>, default_wall: Wall) -> (Wall, Option<f32>, f32) {
    let Some(obj) = collider else { return (default_wall, None, 0.0) };
    let mut nodes: Vec<Gd<Object>> = vec![obj.clone()];
    if let Ok(n) = obj.clone().try_cast::<Node>() {
        if let Some(p) = n.get_parent() {
            nodes.push(p.upcast());
        }
    }
    let mut wall = None;
    let mut thickness = None;
    let mut open = 0.0;
    for o in &nodes {
        if wall.is_none() && o.has_meta("brusverk_wall") {
            wall = o.get_meta("brusverk_wall").try_to::<GString>().ok().and_then(|s| parse_wall(&s.to_string()));
        }
        if wall.is_none() {
            if let Ok(n) = o.clone().try_cast::<Node>() {
                wall = Wall::ALL.iter().copied().find(|w| n.is_in_group(&format!("brusverk_wall_{}", w.name())));
            }
        }
        if thickness.is_none() && o.has_meta("brusverk_thickness") {
            thickness = props::variant_to_f32(&o.get_meta("brusverk_thickness"));
        }
        if open == 0.0 && o.has_meta("brusverk_open") {
            open = props::variant_to_f32(&o.get_meta("brusverk_open")).unwrap_or(0.0).clamp(0.0, 1.0);
        }
    }
    (wall.unwrap_or(default_wall), thickness, open)
}

/// Combine the walls one ray crossed (entries `fwd`, exits from the other side `back`, path
/// `length`) into one equivalent wall: the loudest-blocking one, made thick enough that its
/// mid-band loss is the sum of all of them.
fn combine(fwd: &[Hit], back: &[Hit], length: f32, default_wall: Wall) -> Option<(Wall, f32, f32)> {
    if fwd.is_empty() {
        return None;
    }
    let mut total = 0.0;
    let mut best: Option<(f32, Wall, f32)> = None;
    let mut open = 1.0;
    for h in fwd {
        let (wall, meta_t, o) = wall_of(&h.collider, default_wall);
        let measured = back.iter().find(|b| b.rid == h.rid).map(|b| (length - b.t) - h.t).filter(|t| *t > 0.005);
        let t = meta_t.or(measured).unwrap_or(wall.reference_thickness());
        let loss = wall.loss(t);
        let mid = 0.5 * (loss[2] + loss[3]);
        total += mid;
        open *= o;
        if best.is_none_or(|(m, _, _)| mid > m) {
            best = Some((mid, wall, t));
        }
    }
    let (mid, wall, t) = best?;
    let extra = (total - mid).max(0.0);
    let t_eq = match wall {
        Wall::Foliage => t * total / mid.max(0.1),
        _ => t * 10f32.powf(extra / 20.0),
    };
    Some((wall, t_eq, if fwd.len() == 1 { open } else { open.min(1.0) }))
}

fn rays_3d(node: &Gd<Node3D>, from: Vector3, to: Vector3, mask: u32) -> Vec<Hit> {
    let mut hits = Vec::new();
    let Some(world) = node.get_world_3d() else { return hits };
    let Some(mut space) = world.get_direct_space_state() else { return hits };
    let mut exclude: Array<Rid> = Array::new();
    for _ in 0..MAX_HITS {
        let Some(mut q) = PhysicsRayQueryParameters3D::create(from, to) else { break };
        q.set_collision_mask(mask);
        q.set_exclude(&exclude);
        q.set_hit_back_faces(false);
        let r = space.intersect_ray(&q);
        let Some(pos) = r.get("position").and_then(|v| v.try_to::<Vector3>().ok()) else { break };
        let rid = r.get("rid").and_then(|v| v.try_to::<Rid>().ok()).unwrap_or(Rid::Invalid);
        let collider = r.get("collider").and_then(|v| v.try_to::<Gd<Object>>().ok());
        hits.push(Hit { rid, collider, t: (pos - from).length() });
        exclude.push(rid);
    }
    hits
}

fn rays_2d(node: &Gd<Node2D>, from: Vector2, to: Vector2, mask: u32) -> Vec<Hit> {
    let mut hits = Vec::new();
    let Some(world) = node.get_world_2d() else { return hits };
    let Some(mut space) = world.get_direct_space_state() else { return hits };
    let mut exclude: Array<Rid> = Array::new();
    for _ in 0..MAX_HITS {
        let Some(mut q) = PhysicsRayQueryParameters2D::create(from, to) else { break };
        q.set_collision_mask(mask);
        q.set_exclude(&exclude);
        let r = space.intersect_ray(&q);
        let Some(pos) = r.get("position").and_then(|v| v.try_to::<Vector2>().ok()) else { break };
        let rid = r.get("rid").and_then(|v| v.try_to::<Rid>().ok()).unwrap_or(Rid::Invalid);
        let collider = r.get("collider").and_then(|v| v.try_to::<Gd<Object>>().ok());
        hits.push(Hit { rid, collider, t: (pos - from).length() });
        exclude.push(rid);
    }
    hits
}

/// From the blocked share of the rays and the centre ray's walls to a target state.
fn path_state(blocked: usize, rays: usize, walls: Option<(Wall, f32, f32)>, distance: f32, default_wall: Wall) -> PathState {
    let f = blocked as f32 / rays.max(1) as f32;
    // All rays blocked: behind a wall. Some: around an obstacle.
    let x = ((f - 0.7) / 0.3).clamp(0.0, 1.0);
    let occlusion = x * x * (3.0 - 2.0 * x);
    let obstruction = f * (1.0 - occlusion);
    let (wall, thickness, portal) = walls.unwrap_or((default_wall, 0.0, 0.0));
    PathState { occlusion, obstruction, portal, wall, thickness, distance }
}

/// Shared by both occlusion nodes: smoothing and applying to the player.
struct OcclusionCore {
    default_wall: GString,
    state: PathState,
    started: bool,
    base_volume: Option<f32>,
    base_cutoff: Option<f32>,
}

const PROP_DEFAULT_WALL: &str = "default_wall";

impl OcclusionCore {
    fn new() -> OcclusionCore {
        OcclusionCore { default_wall: GString::from("drywall"), state: PathState::default(), started: false, base_volume: None, base_cutoff: None }
    }

    fn default_wall(&self) -> Wall {
        parse_wall(&self.default_wall.to_string()).unwrap_or(Wall::Drywall)
    }

    fn smooth(&mut self, target: PathState, dt: f32, secs: f32) {
        if !self.started {
            self.state = target;
            self.started = true;
            return;
        }
        let k = if secs <= 0.0 { 1.0 } else { 1.0 - (-dt / secs).exp() };
        let s = &mut self.state;
        s.occlusion += (target.occlusion - s.occlusion) * k;
        s.obstruction += (target.obstruction - s.obstruction) * k;
        s.portal += (target.portal - s.portal) * k;
        s.distance += (target.distance - s.distance) * k;
        // The wall itself switches when the path is clear enough not to hear the change.
        if target.occlusion > 0.0 && (s.occlusion < 0.05 || target.wall == s.wall) {
            s.wall = target.wall;
            s.thickness = target.thickness;
        }
    }

    /// Send the state to the player: a SoundGenerator playback takes it all; other 3D players
    /// get their own low-pass and volume.
    fn apply(&mut self, player: Option<Gd<Node>>, set_distance: bool, plain: bool) {
        let Some(mut player) = player else { return };
        let s = self.state;
        if player.has_method("get_stream_playback") && player.has_method("is_playing") && player.call("is_playing", &[]).try_to::<bool>().unwrap_or(false) {
            let pb = player.call("get_stream_playback", &[]);
            if let Ok(mut pb) = pb.try_to::<Gd<SoundGeneratorPlayback>>() {
                pb.bind_mut().apply_path(&s, set_distance);
                return;
            }
        }
        if !plain {
            return;
        }
        if let Ok(mut p3) = player.clone().try_cast::<AudioStreamPlayer3D>() {
            let base_v = *self.base_volume.get_or_insert(p3.get_volume_db());
            let base_c = *self.base_cutoff.get_or_insert(p3.get_attenuation_filter_cutoff_hz());
            let p = OcclusionParams { occlusion: s.occlusion, wall: s.wall, thickness: s.thickness, portal: s.portal, obstruction: s.obstruction, bass_leak: 0.0 };
            let low = p.loss_db(250.0);
            // Godot's filter: put its cutoff where the loss is 9 dB above the low band's.
            let mut cutoff = base_c;
            for k in 0..40 {
                let hz = 250.0 * 2f32.powf(k as f32 * 0.15);
                if p.loss_db(hz) > low + 9.0 {
                    cutoff = hz.min(base_c);
                    break;
                }
            }
            p3.set_attenuation_filter_cutoff_hz(cutoff);
            p3.set_volume_db(base_v - low);
        } else {
            let _ = player.get("volume_db");
        }
    }
}

/// Put it under an `AudioStreamPlayer3D`: it raycasts from the listener to the player against
/// `collision_mask` every physics frame and sets the player's occlusion (all rays blocked: a
/// wall), obstruction (some blocked: an obstacle), portal and distance.
///
/// Walls say what they are with metadata on the collider (or its parent):
/// `brusverk_wall = "brick"`, optionally `brusverk_thickness = 0.3` (else measured along the
/// ray) and `brusverk_open = 0.4` (a door 40 % open), or with a group `brusverk_wall_brick`.
#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct BrusverkOcclusion3D {
    #[export(flags_3d_physics)]
    collision_mask: u32,
    /// 1 (just the line of sight) or 5 (and four around it, which tells a pillar from a wall).
    #[export(range = (1.0, 5.0, 4.0))]
    rays: i32,
    /// How far apart the side rays end, metres (about the size of a doorway's edge).
    #[export(range = (0.0, 5.0, 0.01))]
    spread: f32,
    /// Seconds to glide to a new state.
    #[export(range = (0.0, 2.0, 0.01))]
    smoothing: f32,
    /// The listener; empty means the current AudioListener3D, else the current camera.
    #[export]
    listener: NodePath,
    /// The player to control; empty means the parent.
    #[export]
    target: NodePath,
    /// Also tell the player its distance (for the room's direct-to-reverberant balance).
    #[export]
    set_distance: bool,
    /// Players with other streams get Godot's attenuation filter and volume instead.
    #[export]
    affect_other_streams: bool,
    core: OcclusionCore,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for BrusverkOcclusion3D {
    fn init(base: Base<Node3D>) -> Self {
        BrusverkOcclusion3D {
            collision_mask: 1,
            rays: 5,
            spread: 0.5,
            smoothing: 0.08,
            listener: NodePath::default(),
            target: NodePath::default(),
            set_distance: true,
            affect_other_streams: true,
            core: OcclusionCore::new(),
            base,
        }
    }

    fn physics_process(&mut self, delta: f64) {
        if in_editor() {
            return;
        }
        let node = self.base().clone().upcast::<Node3D>();
        let Some(from) = listener_position_3d(&node, &self.listener) else { return };
        let to = node.get_global_position();
        let dir = to - from;
        let length = dir.length();
        let default_wall = self.core.default_wall();
        let mut targets = vec![to];
        if self.rays > 1 && length > 1e-3 {
            let d = dir / length;
            let up = if d.y.abs() > 0.9 { Vector3::RIGHT } else { Vector3::UP };
            let side = d.cross(up).normalized() * self.spread;
            let up2 = side.cross(d).normalized() * self.spread;
            targets.extend([to + side, to - side, to + up2, to - up2]);
        }
        let mut blocked = 0;
        let mut walls = None;
        for (i, t) in targets.iter().enumerate() {
            let fwd = rays_3d(&node, from, *t, self.collision_mask);
            if !fwd.is_empty() {
                blocked += 1;
                if walls.is_none() || i == 0 {
                    let back = rays_3d(&node, *t, from, self.collision_mask);
                    let len = (*t - from).length();
                    walls = combine(&fwd, &back, len, default_wall).or(walls);
                }
            }
        }
        let target = path_state(blocked, targets.len(), walls, length, default_wall);
        self.core.smooth(target, delta as f32, self.smoothing);
        let player = if self.target.is_empty() { node.get_parent() } else { node.get_node_or_null(&self.target) };
        let (sd, plain) = (self.set_distance, self.affect_other_streams);
        self.core.apply(player, sd, plain);
    }

    fn on_get_property_list(&mut self) -> Vec<PropertyInfo> {
        vec![props::string_property(PROP_DEFAULT_WALL, PropertyHint::ENUM, &wall_hint())]
    }

    fn on_get(&self, property: StringName) -> Option<Variant> {
        (property == PROP_DEFAULT_WALL).then(|| self.core.default_wall.to_variant())
    }

    fn on_set(&mut self, property: StringName, value: Variant) -> bool {
        if property != PROP_DEFAULT_WALL {
            return false;
        }
        self.core.default_wall = value.try_to::<GString>().unwrap_or_default();
        true
    }

    fn on_property_get_revert(&self, property: StringName) -> Option<Variant> {
        (property == PROP_DEFAULT_WALL).then(|| GString::from("drywall").to_variant())
    }
}

macro_rules! occlusion_getters {
    ($t:ty) => {
        #[godot_api]
        impl $t {
            /// 0..1: behind a wall, as the rays see it now (smoothed).
            #[func]
            fn get_occlusion(&self) -> f64 {
                self.core.state.occlusion as f64
            }
            /// 0..1: an obstacle in the way.
            #[func]
            fn get_obstruction(&self) -> f64 {
                self.core.state.obstruction as f64
            }
            /// 0..1: open share of the path through the walls (doors with `brusverk_open`).
            #[func]
            fn get_portal(&self) -> f64 {
                self.core.state.portal as f64
            }
            /// The wall the sound comes through.
            #[func]
            fn get_wall(&self) -> GString {
                GString::from(self.core.state.wall.name())
            }
            /// Its equivalent thickness in metres (all walls on the path together).
            #[func]
            fn get_thickness(&self) -> f64 {
                self.core.state.thickness as f64
            }
            /// Listener-to-source distance (metres in 3D; metres via `pixels_per_meter` in 2D).
            #[func]
            fn get_distance(&self) -> f64 {
                self.core.state.distance as f64
            }
        }
    };
}

occlusion_getters!(BrusverkOcclusion3D);

/// The 2D version of [`BrusverkOcclusion3D`]: rays from the listener to this node against
/// `collision_mask`, walls read from metadata or groups, distance in metres via
/// `pixels_per_meter`. Put it under an `AudioStreamPlayer2D`.
#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct BrusverkOcclusion2D {
    #[export(flags_2d_physics)]
    collision_mask: u32,
    #[export(range = (1.0, 5.0, 2.0))]
    rays: i32,
    /// How far apart the side rays end, pixels.
    #[export(range = (0.0, 500.0, 0.1))]
    spread: f32,
    #[export(range = (0.0, 2.0, 0.01))]
    smoothing: f32,
    #[export(range = (1.0, 1000.0, 0.1))]
    pixels_per_meter: f32,
    #[export]
    listener: NodePath,
    #[export]
    target: NodePath,
    #[export]
    set_distance: bool,
    core: OcclusionCore,
    base: Base<Node2D>,
}

#[godot_api]
impl INode2D for BrusverkOcclusion2D {
    fn init(base: Base<Node2D>) -> Self {
        BrusverkOcclusion2D {
            collision_mask: 1,
            rays: 3,
            spread: 16.0,
            smoothing: 0.08,
            pixels_per_meter: 32.0,
            listener: NodePath::default(),
            target: NodePath::default(),
            set_distance: true,
            core: OcclusionCore::new(),
            base,
        }
    }

    fn physics_process(&mut self, delta: f64) {
        if in_editor() {
            return;
        }
        let node = self.base().clone().upcast::<Node2D>();
        let Some(from) = listener_position_2d(&node, &self.listener) else { return };
        let to = node.get_global_position();
        let dir = to - from;
        let length = dir.length();
        let ppm = self.pixels_per_meter.max(0.001);
        let default_wall = self.core.default_wall();
        let mut targets = vec![to];
        if self.rays > 1 && length > 1e-3 {
            let n = Vector2::new(-dir.y, dir.x) / length * self.spread;
            targets.extend([to + n, to - n]);
            if self.rays >= 5 {
                targets.extend([to + n * 2.0, to - n * 2.0]);
            }
        }
        let mut blocked = 0;
        let mut walls = None;
        for (i, t) in targets.iter().enumerate() {
            let fwd = rays_2d(&node, from, *t, self.collision_mask);
            if !fwd.is_empty() {
                blocked += 1;
                if walls.is_none() || i == 0 {
                    let back = rays_2d(&node, *t, from, self.collision_mask);
                    let len = (*t - from).length();
                    // Thickness in metres.
                    let to_m = |v: Vec<Hit>| v.into_iter().map(|h| Hit { t: h.t / ppm, ..h }).collect::<Vec<_>>();
                    walls = combine(&to_m(fwd), &to_m(back), len / ppm, default_wall).or(walls);
                }
            }
        }
        let target = path_state(blocked, targets.len(), walls, length / ppm, default_wall);
        self.core.smooth(target, delta as f32, self.smoothing);
        let player = if self.target.is_empty() { node.get_parent() } else { node.get_node_or_null(&self.target) };
        let sd = self.set_distance;
        self.core.apply(player, sd, false);
    }

    fn on_get_property_list(&mut self) -> Vec<PropertyInfo> {
        vec![props::string_property(PROP_DEFAULT_WALL, PropertyHint::ENUM, &wall_hint())]
    }

    fn on_get(&self, property: StringName) -> Option<Variant> {
        (property == PROP_DEFAULT_WALL).then(|| self.core.default_wall.to_variant())
    }

    fn on_set(&mut self, property: StringName, value: Variant) -> bool {
        if property != PROP_DEFAULT_WALL {
            return false;
        }
        self.core.default_wall = value.try_to::<GString>().unwrap_or_default();
        true
    }

    fn on_property_get_revert(&self, property: StringName) -> Option<Variant> {
        (property == PROP_DEFAULT_WALL).then(|| GString::from("drywall").to_variant())
    }
}

occlusion_getters!(BrusverkOcclusion2D);

// ---- a SoundGenerator playback's acoustics -------------------------------------------------

/// Main thread to audio thread: what a playback's acoustics need.
pub enum AcousticsCmd {
    Params(SourceParams),
    /// The processor, allocated on the main thread the first time a playback needs it.
    Install(Box<Acoustics>),
    /// Its room, allocated the first time `room_send` goes above 0.
    InstallRoom(Box<Room>),
    /// A room for this player alone; `None` follows the listener's room.
    Room(Option<RoomSettings>),
}

/// The acoustics of one `SoundGeneratorPlayback`. Nothing is allocated (and the playback renders
/// exactly as without acoustics) until the game first sets one of them.
pub struct PlaybackAcoustics {
    // Main thread side.
    pub params: SourceParams,
    pub room_override: Option<RoomSettings>,
    installed: bool,
    room_installed: bool,
    sample_rate: f32,
    // Audio thread side.
    fx: Option<Box<Acoustics>>,
    applied: SourceParams,
    applied_override: Option<RoomSettings>,
    listener: ListenerRoom,
    listener_seen: u32,
    room_started: bool,
    dirty: bool,
    /// Nothing rendered through the processor yet: a source set up before its first sound
    /// starts at its occlusion instead of gliding there.
    fresh: bool,
}

impl PlaybackAcoustics {
    /// `room_send` is the stream's default: above 0 the processor and room are allocated now.
    pub fn new(sample_rate: f32, room_send: f32) -> PlaybackAcoustics {
        let params = SourceParams { room_send, ..SourceParams::default() };
        let mut a = PlaybackAcoustics {
            params,
            room_override: None,
            installed: false,
            room_installed: false,
            sample_rate,
            fx: None,
            applied: params,
            applied_override: None,
            listener: ListenerRoom { active: false, settings: RoomSettings::default(), transition: 0.6 },
            listener_seen: 0,
            room_started: false,
            dirty: true,
            fresh: true,
        };
        if room_send > 0.0 {
            a.fx = Some(Box::new(Acoustics::new(sample_rate)));
            a.installed = true;
            a.room_installed = true;
        }
        a
    }

    /// Main thread: new parameters; returns the commands to queue (installing on first use).
    pub fn set_params(&mut self, p: SourceParams, mut send: impl FnMut(AcousticsCmd)) {
        self.params = p;
        if p.is_off() && !self.installed {
            return;
        }
        if !self.installed {
            self.installed = true;
            send(AcousticsCmd::Install(Box::new(Acoustics::without_room(self.sample_rate))));
        }
        if p.room_send > 0.0 && !self.room_installed {
            self.room_installed = true;
            send(AcousticsCmd::InstallRoom(Box::new(Room::new(self.sample_rate))));
        }
        send(AcousticsCmd::Params(p));
    }

    /// Main thread: this player's own room (`None` follows the listener).
    pub fn set_room(&mut self, room: Option<RoomSettings>, send: impl FnMut(AcousticsCmd)) {
        self.room_override = room;
        let mut send = send;
        if !self.installed {
            self.installed = true;
            send(AcousticsCmd::Install(Box::new(Acoustics::without_room(self.sample_rate))));
        }
        send(AcousticsCmd::Room(room));
    }

    /// Audio thread.
    pub fn handle(&mut self, cmd: AcousticsCmd) {
        match cmd {
            AcousticsCmd::Params(p) => self.applied = p,
            AcousticsCmd::Install(fx) => {
                if self.fx.is_none() {
                    self.fx = Some(fx);
                }
            }
            AcousticsCmd::InstallRoom(room) => {
                if let Some(fx) = &mut self.fx {
                    if !fx.has_room() {
                        fx.install_room(room);
                        self.room_started = false;
                    }
                }
            }
            AcousticsCmd::Room(r) => self.applied_override = r,
        }
        self.dirty = true;
    }

    /// Audio thread, once per mix: follow the listener's room and apply changes.
    pub fn update(&mut self) {
        let Some(fx) = &mut self.fx else { return };
        if let Some(l) = listener_room().poll(&mut self.listener_seen) {
            self.listener = l;
            self.dirty = true;
        }
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let room = self.applied_override.or(self.listener.active.then_some(self.listener.settings));
        let mut p = self.applied;
        if room.is_none() {
            p.room_send = 0.0;
        }
        if let Some(r) = room {
            if !self.room_started && fx.has_room() {
                fx.snap(Some(&r));
                self.room_started = true;
            } else {
                fx.set_transition(self.listener.transition);
                fx.set_room(&r);
            }
        }
        fx.set_params(&p);
        if self.fresh {
            fx.snap(None);
        }
    }

    /// Audio thread: process a block in place (nothing at all until installed).
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if let Some(fx) = &mut self.fx {
            self.fresh = false;
            fx.process(left, right);
        }
    }

    /// The room is still ringing: a finished one-shot keeps playing until it is quiet.
    pub fn is_ringing(&self) -> bool {
        self.fx.as_ref().is_some_and(|f| f.is_ringing())
    }
}

// ---- the bus effect ---------------------------------------------------------------------------

/// What the effect resource shares with its running instances.
#[derive(Clone, Copy, PartialEq)]
struct EffectSettings {
    follow_listener: bool,
    room: RoomSettings,
    distance: f32,
    wet: f32,
    dry: f32,
    transition: f32,
    occlusion: OcclusionParams,
}

/// A Brusverk room (and optionally a wall) as a bus effect, so samples and music share the
/// rooms. With `follow_listener` (the default) it is in whatever room the listener is in and dry
/// outside every room; otherwise it is always in its own `preset`.
///
/// ```gdscript
/// var fx := AudioEffectBrusverkRoom.new()     # follows BrusverkRoom3D zones
/// AudioServer.add_bus_effect(AudioServer.get_bus_index("World"), fx)
/// ```
#[derive(GodotClass)]
#[class(base=AudioEffect, tool)]
pub struct AudioEffectBrusverkRoom {
    /// Use the listener's room (BrusverkRoom zones, BrusverkAcoustics.set_listener_room).
    #[export]
    #[var(set = set_follow_listener)]
    follow_listener: bool,
    /// Typical distance of the bus's sounds, metres: sets the direct-to-reverberant balance.
    #[export(range = (0.25, 100.0, 0.01, or_greater))]
    #[var(set = set_distance)]
    distance: f32,
    /// Level of the room's sound (1 = physical).
    #[export(range = (0.0, 4.0, 0.01))]
    #[var(set = set_wet)]
    wet: f32,
    /// Level of the dry signal.
    #[export(range = (0.0, 1.0, 0.01))]
    #[var(set = set_dry)]
    dry: f32,
    #[export(range = (0.02, 5.0, 0.01))]
    #[var(set = set_transition_time)]
    transition_time: f32,
    /// 0..1: the whole bus behind `wall` (music from the next room).
    #[export(range = (0.0, 1.0, 0.01))]
    #[var(set = set_occlusion)]
    occlusion: f32,
    #[export(range = (0.0, 1.0, 0.01))]
    #[var(set = set_portal)]
    portal: f32,
    preset: GString,
    wall: GString,
    shared: Arc<Shared<EffectSettings>>,
    base: Base<AudioEffect>,
}

impl AudioEffectBrusverkRoom {
    fn settings(&self) -> EffectSettings {
        EffectSettings {
            follow_listener: self.follow_listener,
            room: parse_preset(&self.preset.to_string()).settings(),
            distance: self.distance,
            wet: self.wet,
            dry: self.dry,
            transition: self.transition_time,
            occlusion: OcclusionParams { occlusion: self.occlusion, wall: parse_wall(&self.wall.to_string()).unwrap_or_default(), portal: self.portal, ..OcclusionParams::default() },
        }
    }

    fn publish(&self) {
        self.shared.publish(self.settings());
    }
}

#[godot_api]
impl AudioEffectBrusverkRoom {
    #[func]
    fn set_follow_listener(&mut self, v: bool) {
        self.follow_listener = v;
        self.publish();
    }
    #[func]
    fn set_distance(&mut self, v: f32) {
        self.distance = v;
        self.publish();
    }
    #[func]
    fn set_wet(&mut self, v: f32) {
        self.wet = v;
        self.publish();
    }
    #[func]
    fn set_dry(&mut self, v: f32) {
        self.dry = v;
        self.publish();
    }
    #[func]
    fn set_transition_time(&mut self, v: f32) {
        self.transition_time = v;
        self.publish();
    }
    #[func]
    fn set_occlusion(&mut self, v: f32) {
        self.occlusion = v;
        self.publish();
    }
    #[func]
    fn set_portal(&mut self, v: f32) {
        self.portal = v;
        self.publish();
    }
    /// The room when not following the listener (or as a fallback name).
    #[func]
    fn set_preset(&mut self, name: GString) {
        self.preset = name;
        self.publish();
    }
    #[func]
    fn get_preset(&self) -> GString {
        self.preset.clone()
    }
    #[func]
    fn set_wall(&mut self, name: GString) {
        self.wall = name;
        self.publish();
    }
    #[func]
    fn get_wall(&self) -> GString {
        self.wall.clone()
    }
}

#[godot_api]
impl IAudioEffect for AudioEffectBrusverkRoom {
    fn init(base: Base<AudioEffect>) -> Self {
        let mut s = AudioEffectBrusverkRoom {
            follow_listener: true,
            distance: 5.0,
            wet: 1.0,
            dry: 1.0,
            transition_time: 0.6,
            occlusion: 0.0,
            portal: 0.0,
            preset: GString::from("Stone hall"),
            wall: GString::from("wood_door"),
            shared: Shared::new(EffectSettings {
                follow_listener: true,
                room: RoomSettings::default(),
                distance: 5.0,
                wet: 1.0,
                dry: 1.0,
                transition: 0.6,
                occlusion: OcclusionParams::default(),
            }),
            base,
        };
        s.shared = Shared::new(s.settings());
        s
    }

    fn instantiate(&mut self) -> Option<Gd<AudioEffectInstance>> {
        let sr = AudioServer::singleton().get_mix_rate();
        let (settings, version) = self.shared.snapshot();
        let mut fx = EffectState { room: Box::new(Room::new(sr)), occluder: Occluder::new(sr), settings, listener: listener_room().snapshot().0, dry: settings.dry };
        let (lr, lv) = listener_room().snapshot();
        fx.listener = lr;
        fx.apply(true);
        let inst = Gd::from_init_fn(|base| AudioEffectBrusverkRoomInstance { fx, shared: self.shared.clone(), seen: version, listener_seen: lv, base });
        Some(inst.upcast())
    }

    fn on_get_property_list(&mut self) -> Vec<PropertyInfo> {
        vec![props::string_property(PROP_PRESET, PropertyHint::ENUM, &preset_hint()), props::string_property("wall", PropertyHint::ENUM, &wall_hint())]
    }

    fn on_get(&self, property: StringName) -> Option<Variant> {
        match property.to_string().as_str() {
            PROP_PRESET => Some(self.preset.to_variant()),
            "wall" => Some(self.wall.to_variant()),
            _ => None,
        }
    }

    fn on_set(&mut self, property: StringName, value: Variant) -> bool {
        let text = value.try_to::<GString>().unwrap_or_default();
        match property.to_string().as_str() {
            PROP_PRESET => self.set_preset(text),
            "wall" => self.set_wall(text),
            _ => return false,
        }
        true
    }
}

struct EffectState {
    room: Box<Room>,
    occluder: Occluder,
    settings: EffectSettings,
    listener: ListenerRoom,
    dry: f32,
}

impl EffectState {
    fn apply(&mut self, snap: bool) {
        let s = self.settings;
        let (active, room, transition) = if s.follow_listener { (self.listener.active, self.listener.settings, self.listener.transition) } else { (true, s.room, s.transition) };
        self.room.set_transition(transition);
        self.room.set_distance(s.distance);
        self.room.set_send(if active { s.wet } else { 0.0 });
        if snap {
            self.room.snap_to(&room);
        } else if active {
            self.room.set_room(&room);
        }
        self.occluder.set(&s.occlusion);
        if snap {
            self.occluder.snap();
        }
    }
}

/// Running instance of an [`AudioEffectBrusverkRoom`] on a bus.
#[derive(GodotClass)]
#[class(base=AudioEffectInstance, no_init)]
pub struct AudioEffectBrusverkRoomInstance {
    fx: EffectState,
    shared: Arc<Shared<EffectSettings>>,
    seen: u32,
    listener_seen: u32,
    base: Base<AudioEffectInstance>,
}

#[godot_api]
impl IAudioEffectInstance for AudioEffectBrusverkRoomInstance {
    unsafe fn process_rawptr(&mut self, src_buffer: RawPtr<*const c_void>, dst_buffer: RawPtr<*mut AudioFrame>, frame_count: i32) {
        let src = src_buffer.ptr() as *const AudioFrame;
        let dst = dst_buffer.ptr();
        if src.is_null() || dst.is_null() || frame_count <= 0 {
            return;
        }
        let mut changed = false;
        if let Some(s) = self.shared.poll(&mut self.seen) {
            self.fx.settings = s;
            changed = true;
        }
        if let Some(l) = listener_room().poll(&mut self.listener_seen) {
            self.fx.listener = l;
            changed = true;
        }
        if changed {
            self.fx.apply(false);
        }
        let frames = frame_count as usize;
        const CHUNK: usize = 256;
        let (mut l, mut r) = ([0.0f32; CHUNK], [0.0f32; CHUNK]);
        let (mut wl, mut wr) = ([0.0f32; CHUNK], [0.0f32; CHUNK]);
        let mut done = 0;
        let dry_target = self.fx.settings.dry;
        while done < frames {
            let n = (frames - done).min(CHUNK);
            for i in 0..n {
                // SAFETY: Godot passes `frame_count` readable source frames.
                let f = unsafe { src.add(done + i).read() };
                l[i] = f.left;
                r[i] = f.right;
            }
            self.fx.occluder.process(&mut l[..n], &mut r[..n]);
            wl[..n].iter_mut().for_each(|s| *s = 0.0);
            wr[..n].iter_mut().for_each(|s| *s = 0.0);
            self.fx.room.process(&l[..n], &r[..n], &mut wl[..n], &mut wr[..n]);
            for i in 0..n {
                self.fx.dry += (dry_target - self.fx.dry) * 0.002;
                let d = self.fx.dry;
                // SAFETY: Godot passes `frame_count` writable destination frames.
                unsafe { dst.add(done + i).write(AudioFrame { left: l[i] * d + wl[i], right: r[i] * d + wr[i] }) };
            }
            done += n;
        }
    }

    fn process_silence(&self) -> bool {
        // Keep running on a silent bus so tails ring out.
        true
    }
}
