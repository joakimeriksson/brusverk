extends Node3D
## Rooms and occlusion: the listener (the camera) walks from an open field into a stone hall
## and up to a closed door. Music plays in a small wooden room behind the door, a fire crackles
## in the hall behind a pillar, and the walker's footsteps sound in whatever room they are in.
##   godot --path godot rooms_demo.tscn            (watch and listen)
##   godot --headless --path godot -s tests/rooms.gd  (the test drives the same scene)
##
## What makes it work, all in the scene:
## * BrusverkRoom3D zones: Field (Open field), Hall (Stone hall) and Cabin (Wooden cabin).
## * The SoundGenerator streams have `room_send = 1`, so they are heard in the listener's room.
## * Walls are StaticBody3Ds with `brusverk_wall` metadata ("stone", "wood_door"); the door also
##   has `brusverk_open` (0 closed .. 1 open), which the script animates.
## * Each source has a BrusverkOcclusion3D child that raycasts from the camera every physics
##   frame and sets the player's occlusion, obstruction, portal and distance.

## Walk automatically (off in the headless test, which places the camera itself).
@export var autoplay := true
## Seconds for one walk.
@export var walk_secs := 24.0

@onready var listener: Camera3D = $Listener
@onready var steps: AudioStreamPlayer3D = $Listener/Steps
@onready var door: StaticBody3D = $Door
@onready var status: Label3D = $Listener/Status

var _t := 0.0
var _next_step := 0.0

const PATH := [
	[0.0, Vector3(0, 1.7, -40)],    # outside, in the field
	[6.0, Vector3(0, 1.7, -16)],    # at the hall's entrance
	[12.0, Vector3(0, 1.7, -2)],    # in the hall, the fire behind the pillar to the right
	[18.0, Vector3(0, 1.7, 12.5)],  # at the door: the music is behind it
	[24.0, Vector3(0, 1.7, 12.5)],
]


func _ready() -> void:
	for p in [$Music, $Fire]:
		p.play()


## The camera position at time t of the walk.
static func walk_position(t: float) -> Vector3:
	for i in range(PATH.size() - 1):
		var a: Array = PATH[i]
		var b: Array = PATH[i + 1]
		if t <= b[0]:
			return (a[1] as Vector3).lerp(b[1], (t - a[0]) / (b[0] - a[0]))
	return PATH[-1][1]


func _process(delta: float) -> void:
	if not autoplay:
		return
	_t = fmod(_t + delta, walk_secs)
	var before := listener.position
	listener.position = walk_position(_t)
	var moving := before.distance_to(listener.position) > 0.0005
	# Footsteps while walking: grass outside, stone inside.
	if moving and _t >= _next_step:
		_next_step = _t + 0.55
		if not steps.playing:
			steps.play()
		var pb := steps.get_stream_playback() as SoundGeneratorPlayback
		var inside := listener.position.z > -14.0
		pb.set_inputs({"surface": 0.4 if inside else 0.1, "speed": 0.35})
		pb.trigger()
	if _t < 0.1:
		_next_step = 0.0
	# The door opens for a while at the end of the walk.
	door.set_meta("brusverk_open", clampf((_t - 20.0) / 1.5, 0.0, 1.0) * 0.6)
	var room := BrusverkAcoustics.get_listener_room()
	var occ := $Music/Occlusion as BrusverkOcclusion3D
	status.text = "%s\nmusic: occlusion %.2f  portal %.2f  (%s)" % [
		"outside" if room.is_empty() else "%s m3, RT60 %.1f s" % [int(room.volume), room.rt60],
		occ.get_occlusion(), occ.get_portal(), occ.get_wall()]
