extends RefCounted
## Where the game is saved and which save it goes on from (the file itself: save_file.rs, through
## TerrierSim.save_game / load_game). One game at a time: saved every EVERY seconds and when the
## window closes (main.gd), gone on from at the next start. A new game puts the save aside as
## `<name>.previous`. A file that cannot be read is put aside too, never written over.

const FILE := "user://game.save"
## Seconds of the player's time between two saves.
const EVERY := 60.0
## On the root node, the seed of the new game asked for: what a scene hands to the one after it.
const NEW_SEED := &"terrier_new_seed"

## Empty: this game is neither read nor saved.
var path := ""
var _left := EVERY
## The game as last saved: [tick, orders stamp].
var _saved := []
## What is kept beside the save: called with the simulation at each save written.
var beside := func(_sim: TerrierSim): pass
## The last save failed (told once: tick).
var _failing := false


func _init(at: String) -> void:
	path = ProjectSettings.globalize_path(at) if not at.is_empty() else ""


func on() -> bool:
	return not path.is_empty()


## Loads the last save into `sim`, or the one before it when that one is gone or damaged. Returns
## {`loaded`, `look` (the cell the camera looked at), `lines` (what to tell the player)}.
func resume(sim: TerrierSim) -> Dictionary:
	var lines: Array[String] = []
	for file: String in [path, path + ".bak"]:
		if not on() or not FileAccess.file_exists(file):
			continue
		var got: Dictionary = sim.load_game(file)
		if got.error.is_empty():
			lines.append("Game resumed")
			return {"loaded": true, "look": got.look, "lines": lines}
		var aside := "%s.unreadable-%d" % [file, int(Time.get_unix_time_from_system())]
		printerr("save: %s cannot be read (%s), put aside as %s" % [file, got.error, aside])
		lines.append("A save could not be read: kept as %s" % aside.get_file())
		if DirAccess.rename_absolute(file, aside) != OK:
			lines.append("It could not be put aside: this game is not saved")
			path = ""
	return {"loaded": false, "lines": lines}


## Every frame, `real` seconds of the player's time after the last: saves when it is time to and
## something happened since. Returns what to tell the player: a failure, once.
func tick(real: float, sim: TerrierSim, look: Vector3i, orders: int) -> String:
	_left -= real
	if not on() or _left > 0.0:
		return ""
	_left = EVERY
	var told := _failing
	var error := save(sim, look, orders)
	return "" if error.is_empty() or told else "The game could not be saved: %s" % error


## Saves now, unless nothing happened since the last time. Returns an empty string, or why it
## could not be written.
func save(sim: TerrierSim, look: Vector3i, orders: int) -> String:
	var now := [sim.tick_count(), orders]
	if not on() or now == _saved:
		return ""
	var error: String = sim.save_game(path, look)
	if error.is_empty():
		_saved = now
		beside.call(sim)
		_failing = false
		return ""
	printerr("save: %s not written: %s" % [path, error])
	_failing = true
	return error


## The saves put aside for a new game: the last one as `<name>.previous`, replacing an older one.
## Returns why it could not be done.
func set_aside() -> String:
	if FileAccess.file_exists(path):
		var error := DirAccess.rename_absolute(path, path + ".previous")
		if error != OK:
			return error_string(error)
	if FileAccess.file_exists(path + ".bak"):
		var error := DirAccess.remove_absolute(path + ".bak")
		if error != OK:
			return error_string(error)
	return ""
