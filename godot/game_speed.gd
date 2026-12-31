extends RefCounted
## The game's speed: game seconds per real second, one value for the whole game, the player's.
## Space pauses (0) and resumes at the speed it paused (`toggle_pause`, main.gd); the keys
## beside the hour (speed_keys.gd) and `,` and `.` set it to 1, 2 or 4 (`pick`). Not saved: a game starts at 1.
## It is applied as Engine.time_scale, the one switch of game time: every frame hands the sim
## (main.gd `_process`), the dwarves' clips and moves (dwarf_view.gd), the dig effects
## (dig_feel.gd), the map's lively look and blink (TerrierSlice) and the tweens of game events (a
## tree's fall, a pickaxe's swing) its delta times the speed. At 0 they all hold still where they
## are and go on from there: a paused frame adds no game time, so the sim's clock has nothing to
## catch up on resume.
## What belongs to the player runs on real time whatever the speed (`real`, `real_time`): the
## cameras' pan, glide and turn, the 3D view following the map, the HUD's fades, the F3 readout.
## With the shots' own time control (shots/kit.gd `stop_time`, `step`, slow motion), which sets
## Engine.time_scale directly: the speed the player picks sets Engine.time_scale when it changes,
## and the shots set it under the player's speed 1 only, where `real` is the frame's delta as
## before (stopped time stops the player's things too, as the shots expect). A step (kit.step) runs
## game time on purpose, the pause or not; a scenario that pauses (shots/pause.gd) gives the pause
## back with Space before it sets Engine.time_scale again.

## The longest real frame `real` reports while paused (a hitch is not a jump of the camera).
const MOST_REAL := 0.25

## The player's speed: 0 paused, 1 normal, 2 or 4.
static var speed := 1.0
## The speed Space resumes at.
static var _resume := 1.0
## The frame `real` last measured, when (usec) and how long it was (seconds).
static var _frame := -1
static var _usec := 0
static var _real := 0.0
## The shots' clock (`follow_frames`): a timer running down on the frames' real time; null in play.
const CLOCK_RUNS := 1e6
static var _frames_clock: SceneTreeTimer = null


## The clock of what moves on real time, in usec: the machine's, or the shots' (`follow_frames`).
static func usec() -> int:
	return Time.get_ticks_usec() if _frames_clock == null else roundi((CLOCK_RUNS - _frames_clock.time_left) * 1e6)


## The shots: `usec` counts the time of the frames drawn (Godot's --fixed-fps: always the same), whatever
## Engine.time_scale, so two runs show the same thing however fast the machine draws.
static func follow_frames(tree: SceneTree) -> void:
	_frames_clock = tree.create_timer(CLOCK_RUNS, true, false, true)


## The player's speed, applied to game time now. Fails loudly on a negative speed.
static func set_speed(value: float) -> void:
	if value < 0.0:
		push_error("game speed %s: a speed is 0 (paused) or more" % value)
		return
	speed = value
	Engine.time_scale = value


static func paused() -> bool:
	return speed == 0.0


## The speed the game goes at, or will after the pause.
static func going() -> float:
	return _resume if paused() else speed


## Time goes at `value` from now on, or, `waits`, only once the pause is over.
static func pick(value: float, waits := false) -> void:
	_resume = value
	if not waits:
		set_speed(value)


## Space: pauses, or resumes at the speed it paused at.
static func toggle_pause() -> void:
	if paused():
		set_speed(_resume)
	else:
		_resume = speed
		set_speed(0.0)


## The real seconds of the frame whose (game) delta is `delta`, for what belongs to the player:
## the delta over the speed; paused, the time since the last frame, measured (the first paused
## frame after a frame not measured counts 0).
static func real(delta: float) -> float:
	var frame := Engine.get_process_frames()
	if frame != _frame:
		var now := usec()
		_real = minf((now - _usec) / 1e6, MOST_REAL) if frame == _frame + 1 else 0.0
		_frame = frame
		_usec = now
	return delta / speed if speed > 0.0 else _real


## Runs `tween` on real time (see `real`), for what belongs to the player; returns it.
static func real_time(tween: Tween) -> Tween:
	if speed > 0.0:
		return tween.set_speed_scale(1.0 / speed)
	return tween.set_ignore_time_scale()
