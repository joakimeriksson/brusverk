extends SceneTree
## Headless check of the adaptive music API as docs/music.md uses it:
##   godot --headless --path godot -s tests/music.gd
## Creates every style, drives its inputs, fires stings with set_param + trigger, and mixes
## audio through SoundGeneratorPlayback.mix_audio().

var _failures := 0
const STYLES := ["cozy_music", "explore_music", "action_music", "fantasy_music", "title_music", "chip_music"]
const INPUTS := ["intensity", "danger", "mood", "energy", "time_of_day", "underground", "variation"]


func _check(cond: bool, msg: String) -> void:
	if cond:
		print("  ok   ", msg)
	else:
		_failures += 1
		printerr("  FAIL ", msg)


func _peak(frames: PackedVector2Array) -> float:
	var m := 0.0
	for f in frames:
		m = maxf(m, maxf(absf(f.x), absf(f.y)))
	return m


func _init() -> void:
	var names := SoundGenerator.get_generator_names()
	for style in STYLES:
		print(style)
		_check(names.has(style), "registered")
		var gen := SoundGenerator.create(style)
		_check(gen.get_input_names() == PackedStringArray(INPUTS), "the shared inputs")
		_check(gen.get_preset_names().size() >= 5, "presets: %s" % ", ".join(gen.get_preset_names()))
		_check(not gen.is_one_shot(), "continuous")
		gen.set_param("music/key", 7)          # G, the same index as treasure / jungle_ui
		gen.set_param("music/seed", 11)
		var pb := gen.instantiate_playback() as SoundGeneratorPlayback
		pb.set_inputs({"intensity": 0.2, "time_of_day": 0.3, "mood": 0.7})
		var calm := _peak(pb.mix_audio(1.0, 48000 * 4))
		_check(calm > 0.02 and calm <= 1.0, "calm plays (peak %.2f)" % calm)
		pb.set_input("intensity", 0.9)
		pb.set_input("danger", 0.8)
		var busy := _peak(pb.mix_audio(1.0, 48000 * 4))
		_check(busy > 0.02 and busy <= 1.0, "intensity and danger (peak %.2f)" % busy)
		# A sting: choose it, then trigger; it starts on the next beat.
		_check(pb.set_param("sting/kind", 0), "sting/kind")
		pb.trigger()
		var sting := _peak(pb.mix_audio(1.0, 48000 * 3))
		_check(sting > 0.02 and sting <= 1.0, "victory sting (peak %.2f)" % sting)
		_check(pb.load_preset(gen.get_preset_names()[1]), "load_preset on the playback")
		_check(_peak(pb.mix_audio(1.0, 48000)) > 0.0, "still playing after a preset change")
	if _failures == 0:
		print("music: all ok")
	quit(1 if _failures > 0 else 0)
