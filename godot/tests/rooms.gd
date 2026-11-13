extends SceneTree
## Headless test of rooms, reverb and occlusion (docs/rooms.md):
##   godot --headless --path godot -s tests/rooms.gd
## * the static API and a SoundGeneratorPlayback in a room / behind a wall, through mix_audio();
## * the demo scene rooms_demo.tscn: zones set the listener room as the camera walks, the
##   BrusverkOcclusion3D helpers find the door, the pillar and an opened door;
## * 2D: BrusverkRoom2D and BrusverkOcclusion2D;
## * the AudioEffectBrusverkRoom bus effect, through the real (dummy) audio driver.

var _failures := 0


func _check(cond: bool, msg: String) -> void:
	if cond:
		print("  ok   ", msg)
	else:
		_failures += 1
		printerr("  FAIL ", msg)


func _initialize() -> void:
	_run.call_deferred()


func _energy(frames: PackedVector2Array) -> float:
	var e := 0.0
	for f in frames:
		e += f.x * f.x + f.y * f.y
	return e


func _db(x: float) -> float:
	return 10.0 * log(maxf(x, 1e-30)) / log(10.0)


## Seconds until a one-shot playback stops (mixing offline), at most `limit`.
func _length(pb: SoundGeneratorPlayback, limit: float) -> float:
	var total := 0
	while pb.is_playing() and total < 48000 * limit:
		pb.mix_audio(1.0, 4800)
		total += 4800
	return total / 48000.0


func _physics(n: int) -> void:
	for i in n:
		await physics_frame


func _run() -> void:
	await process_frame
	print("Classes and static API")
	for c in ["BrusverkRoom3D", "BrusverkRoom2D", "BrusverkOcclusion3D", "BrusverkOcclusion2D", "BrusverkAcoustics", "AudioEffectBrusverkRoom"]:
		_check(ClassDB.class_exists(c), "%s registered" % c)
	_check(BrusverkAcoustics.get_room_preset_names().size() == 10, "10 room presets")
	_check(BrusverkAcoustics.get_wall_names().has("wood_door"), "walls listed")
	_check(BrusverkAcoustics.get_material_names().has("stone"), "materials listed")
	var cave := BrusverkAcoustics.describe_room("Cave")
	_check(cave.rt60 > 4.0 and cave.rt60 < 6.0, "Cave RT60 %.2f s" % cave.rt60)
	var brick := BrusverkAcoustics.get_wall_loss("brick", 0.0)
	_check(brick.size() == 6 and brick[2] > 40.0, "brick loses %.0f dB at 500 Hz" % brick[2])
	_check(BrusverkAcoustics.get_listener_room().is_empty(), "no listener room to start with")

	print("A playback in a room (mix_audio)")
	var click := SoundGenerator.create("ui_click")
	var pb := click.instantiate_playback() as SoundGeneratorPlayback
	pb.start(0.0)
	var dry := _length(pb, 10.0)
	_check(dry < 1.0, "dry click ends after %.2f s" % dry)
	BrusverkAcoustics.set_listener_room("Stone hall")
	_check(not BrusverkAcoustics.get_listener_room().is_empty(), "set_listener_room")
	pb = click.instantiate_playback() as SoundGeneratorPlayback
	pb.start(0.0)
	_check(pb.get_room_send() == 0.0, "room_send defaults to the stream's (0)")
	_check(_length(pb, 10.0) < 1.0, "room_send 0: no room even with a listener room")
	pb = click.instantiate_playback() as SoundGeneratorPlayback
	pb.set_room_send(1.0)
	pb.start(0.0)
	var wet := _length(pb, 10.0)
	_check(wet > 1.5 and wet < 6.0, "the click rings out in the stone hall for %.2f s" % wet)
	click.set("room_send", 1.0)
	pb = click.instantiate_playback() as SoundGeneratorPlayback
	pb.start(0.0)
	_check(pb.get_room_send() == 1.0 and _length(pb, 10.0) > 1.5, "the stream's room_send reaches new playbacks")
	pb = click.instantiate_playback() as SoundGeneratorPlayback
	pb.set_room("Bathroom")
	pb.start(0.0)
	var bath := _length(pb, 10.0)
	_check(bath > 0.3 and bath < wet, "set_room gives one player its own room (bathroom: %.2f s)" % bath)
	BrusverkAcoustics.clear_listener_room()
	click.set("room_send", 0.0)

	print("A playback behind a wall (mix_audio)")
	var rain := SoundGenerator.create("rain")
	var open := rain.instantiate_playback() as SoundGeneratorPlayback
	open.start(0.0)
	var walled := rain.instantiate_playback() as SoundGeneratorPlayback
	walled.start(0.0)
	_check(walled.set_wall("concrete", 0.0), "set_wall concrete")
	_check(not walled.set_wall("cheese", 0.0), "set_wall rejects unknown walls")
	walled.set_occlusion(1.0)
	var e_open := 0.0
	var e_wall := 0.0
	for i in 10:
		e_open += _energy(open.mix_audio(1.0, 4800))
		e_wall += _energy(walled.mix_audio(1.0, 4800))
	var loss := _db(e_open) - _db(e_wall)
	_check(loss > 35.0, "rain behind concrete is %.1f dB quieter" % loss)
	walled.set_portal(0.5)
	for i in 4:
		walled.mix_audio(1.0, 4800)
	e_open = 0.0
	e_wall = 0.0
	for i in 10:
		e_open += _energy(open.mix_audio(1.0, 4800))
		e_wall += _energy(walled.mix_audio(1.0, 4800))
	loss = _db(e_open) - _db(e_wall)
	_check(loss > 1.5 and loss < 5.0, "a door half open: %.1f dB" % loss)

	print("Demo scene: rooms_demo.tscn")
	var scene: Node3D = load("res://rooms_demo.tscn").instantiate()
	scene.autoplay = false
	root.add_child(scene)
	var cam: Camera3D = scene.get_node("Listener")
	var hall: BrusverkRoom3D = scene.get_node("Hall")
	var field: BrusverkRoom3D = scene.get_node("Field")
	var music_occ: BrusverkOcclusion3D = scene.get_node("Music/Occlusion")
	var fire_occ: BrusverkOcclusion3D = scene.get_node("Fire/Occlusion")
	var door: StaticBody3D = scene.get_node("Door")
	cam.position = Vector3(0, 1.7, -40)
	await _physics(10)
	var room := BrusverkAcoustics.get_listener_room()
	_check(field.is_listener_inside() and not hall.is_listener_inside(), "outside: in the field")
	_check(not room.is_empty() and room.rt60 < 0.5, "outside: open field room (RT60 %.2f s)" % room.get("rt60", -1.0))
	cam.position = Vector3(0, 1.7, -2)
	await _physics(30)
	room = BrusverkAcoustics.get_listener_room()
	_check(hall.is_listener_inside(), "in the hall")
	_check(not room.is_empty() and absf(room.volume - 18 * 9 * 28) < 1.0, "the hall wins over the field (volume %.0f m3)" % room.get("volume", 0.0))
	_check(music_occ.get_occlusion() > 0.95 and music_occ.get_wall() == "wood_door", "music behind the door: occlusion %.2f, %s" % [music_occ.get_occlusion(), music_occ.get_wall()])
	_check(absf(music_occ.get_thickness() - 0.05) < 0.02, "door thickness measured along the ray: %.3f m" % music_occ.get_thickness())
	_check(absf(music_occ.get_distance() - 20.0) < 0.5, "distance %.1f m" % music_occ.get_distance())
	_check(fire_occ.get_obstruction() > 0.3 and fire_occ.get_occlusion() < 0.3, "fire behind the pillar: obstruction %.2f, occlusion %.2f" % [fire_occ.get_obstruction(), fire_occ.get_occlusion()])
	var music_pb := (scene.get_node("Music") as AudioStreamPlayer3D).get_stream_playback() as SoundGeneratorPlayback
	_check(music_pb != null and music_pb.get_occlusion() > 0.95, "the music player's playback got the occlusion")
	_check(music_pb != null and music_pb.get_wall() == "wood_door", "and the wall")
	door.set_meta("brusverk_open", 0.6)
	await _physics(30)
	_check(absf(music_occ.get_portal() - 0.6) < 0.05, "door opened: portal %.2f" % music_occ.get_portal())
	cam.position = Vector3(0, 1.7, 17)
	await _physics(30)
	_check(scene.get_node("Cabin").is_listener_inside(), "into the cabin")
	_check(music_occ.get_occlusion() < 0.05, "in the cabin the music is in plain view (occlusion %.2f)" % music_occ.get_occlusion())
	scene.queue_free()
	await _physics(3)
	_check(BrusverkAcoustics.get_listener_room().is_empty(), "rooms removed from the tree release the listener")

	print("2D")
	var world := Node2D.new()
	root.add_child(world)
	var cam2 := Camera2D.new()
	world.add_child(cam2)
	cam2.make_current()
	var zone := BrusverkRoom2D.new()
	zone.set("preset", "Cave")
	zone.size = Vector2(640, 320)
	zone.pixels_per_meter = 32.0
	world.add_child(zone)
	var wall := StaticBody2D.new()
	var shape := CollisionShape2D.new()
	var rect := RectangleShape2D.new()
	rect.size = Vector2(16, 400)
	shape.shape = rect
	wall.add_child(shape)
	wall.position = Vector2(150, 0)
	wall.add_to_group("brusverk_wall_brick")
	world.add_child(wall)
	var player2 := AudioStreamPlayer2D.new()
	player2.position = Vector2(300, 0)
	player2.stream = SoundGenerator.create("rain")
	world.add_child(player2)
	var occ2 := BrusverkOcclusion2D.new()
	player2.add_child(occ2)
	player2.play()
	await _physics(30)
	room = BrusverkAcoustics.get_listener_room()
	_check(zone.is_listener_inside() and not room.is_empty() and absf(room.size.x - 20.0) < 0.01, "BrusverkRoom2D: 640 px at 32 px/m is 20 m wide")
	_check(occ2.get_occlusion() > 0.95 and occ2.get_wall() == "brick", "BrusverkOcclusion2D: brick wall by group (occlusion %.2f, %s)" % [occ2.get_occlusion(), occ2.get_wall()])
	_check(absf(occ2.get_thickness() - 0.5) < 0.05, "measured 16 px = %.2f m thick" % occ2.get_thickness())
	world.queue_free()
	await _physics(3)

	print("Bus effect: AudioEffectBrusverkRoom (dummy audio driver)")
	var bus := AudioServer.bus_count
	AudioServer.add_bus()
	AudioServer.set_bus_name(bus, "RoomTest")
	var fx := AudioEffectBrusverkRoom.new()
	fx.follow_listener = false
	fx.set("preset", "Cathedral")
	fx.distance = 15.0
	AudioServer.add_bus_effect(bus, fx)
	var cap := AudioEffectCapture.new()
	cap.buffer_length = 6.0
	AudioServer.add_bus_effect(bus, cap)
	var tail_wet := await _bus_tail(bus, cap)
	fx.wet = 0.0
	await _physics(10)
	var tail_dry := await _bus_tail(bus, cap)
	_check(tail_wet > tail_dry + 1.5, "a click on the bus rings %.2f s in the cathedral, %.2f s dry" % [tail_wet, tail_dry])

	print("Every GDScript example in docs/rooms.md runs")
	await _docs_examples()

	print("Result: %d failure(s)" % _failures)
	quit(1 if _failures > 0 else 0)


## Play a click on `bus` and return how long the bus stays within 50 dB of its peak.
func _bus_tail(bus: int, cap: AudioEffectCapture) -> float:
	cap.clear_buffer()
	var player := AudioStreamPlayer.new()
	player.bus = AudioServer.get_bus_name(bus)
	player.stream = SoundGenerator.create("ui_click")
	root.add_child(player)
	player.play()
	var levels: Array[float] = []
	var start := Time.get_ticks_msec()
	while Time.get_ticks_msec() - start < 4500:
		await process_frame
		var n := cap.get_frames_available()
		if n > 0:
			var buf := cap.get_buffer(n)
			# 10 ms windows
			var i := 0
			while i + 480 <= buf.size():
				var e := 0.0
				for k in range(i, i + 480):
					e += buf[k].x * buf[k].x
				levels.append(e)
				i += 480
	player.queue_free()
	var peak := 0.0
	for e in levels:
		peak = maxf(peak, e)
	var last := 0
	for k in levels.size():
		if levels[k] > peak * 1e-5:
			last = k
	var first := 0
	for k in levels.size():
		if levels[k] > peak * 1e-5:
			first = k
			break
	return (last - first) * 0.01


## Each ```gdscript block of docs/rooms.md becomes the body of a function in a fresh script and
## runs inside a small scene that has what the examples refer to (a playing `player`, a `door`,
## a `$Waterfall`, a bus called World).
const DOC_PREAMBLE := """extends Node
var door := StaticBody3D.new()
var player := AudioStreamPlayer3D.new()

func setup() -> void:
    add_child(door)
    player.stream = SoundGenerator.create("rain")
    add_child(player)
    player.play()
    var w := AudioStreamPlayer2D.new()
    w.name = "Waterfall"
    add_child(w)

func run() -> void:
"""


func _docs_examples() -> void:
	var path := ProjectSettings.globalize_path("res://").path_join("../docs/rooms.md")
	var text := FileAccess.get_file_as_string(path)
	_check(not text.is_empty(), "read docs/rooms.md")
	if AudioServer.get_bus_index("World") < 0:
		AudioServer.add_bus()
		AudioServer.set_bus_name(AudioServer.bus_count - 1, "World")
	var blocks := text.split("```gdscript")
	for i in range(1, blocks.size()):
		var code: String = blocks[i].split("```")[0]
		var lines := PackedStringArray()
		for line in code.split("\n"):
			# Code blocks inside list items are indented by three spaces in the markdown.
			lines.append("    " + (line.substr(3) if line.begins_with("   ") else line))
		var script := GDScript.new()
		script.source_code = DOC_PREAMBLE + "\n".join(lines) + "\n    pass\n"
		var err := script.reload()
		var first: String = code.strip_edges().split("\n")[0]
		_check(err == OK, "example %d compiles: %s" % [i, first])
		if err != OK:
			continue
		var node: Node = script.new()
		root.add_child(node)
		node.setup()
		await _physics(2)
		node.run()
		await _physics(5)
		_check(is_instance_valid(node), "example %d runs" % i)
		node.queue_free()
		await _physics(2)
	BrusverkAcoustics.clear_listener_room()
