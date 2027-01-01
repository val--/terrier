extends Node
## Scripted screenshot run for checks without a desktop (see README for the xvfb command):
##   godot --path godot --display-driver x11 -- --shots=<absolute dir>
## Drives the real input path (simulated clicks and keys) and saves PNGs. Runs the scenarios in
## shots/ in order, on one world (each starts where the last left the dwarf, camera and orders):
## the 3D view and its digs, ordered on the map (terrain.gd, 01-05), the 2D map (map.gd, 06-11), dwarf close-ups
## walking and digging (dwarf.gd, 12-15), the dig effects (feel.gd, 16-17), ramps on the terrain
## and the mountain (mountain.gd, 18-19), the marker and hits on a ramp (ramp_marker.gd,
## 25-26), walks over ramps and climbs (moves.gd, 20-23), follow mode (follow.gd, 27), the
## order tools carving a staircase and a tunnel (carve.gd, 28), then the level cut on them, with
## a refused trap order and the 2D map on the same level (levels.gd, 29). The
## scenarios give their orders on the map (kit.order_on_map); tools_3d.gd in the 3D view.
## Those scenarios film work with free time off (the dwarf stays where his work left him); last,
## a new game with 3 dwarves on free time, two of them chatting, close up in 3D face to
## face, then on the 2D map (free_time.gd, 30a, 30); then new games for one stopped
## dwarf per cell: two dwarves crossing in a one-cell corridor, and 12 dwarves just after the
## spawn in 3D and on the 2D map (cells.gd, 31a to 31c); then a new game where one dwarf hurries
## and one ambles, stepped at fixed game steps, failing if a planted foot slides at either pace
## (feet.gd, 65a to 65c); last the map's lively look, in strips of
## frames, and its cost with 50 dwarves (lively.gd, 32). Every map shot before it is in the plain
## look, comparable with the shots from before the lively look. Last the items (items.gd, 33 to
## 36): stones left by digs, a stockpile laid out, a stone hauled there and stacked. Last areas
## ordered by dragging the dig tool on the map, and 4 dwarves digging them (area.gd, 37 to 39). Then the blink of what a dwarf has taken (blink.gd, 42). Then the game's layout, the
## 3D view and its mini-map (layout.gd, 70). Last tree felling, logs hauled and stacked beside stones
## (felling.gd, 43 to 47). With `--lively-only`, only lively.gd; with `--items-only`, only
## items.gd; with `--felling-only`, only felling.gd; with `--area-only`, only area.gd; with `--blink-only`, only blink.gd; with
## `--big-world-only`, only big_world.gd (41), for a
## world started larger with `--world`; with `--trees-only`, only trees.gd (48, trees several
## levels tall; in no other run); with `--outdoor-only`, only outdoor.gd (50, the level cut at
## the surface: trees whole, the ghost terrain; in no other run); with `--carry-ring-only`, only carry_ring.gd (51, the
## dwarves' coloured rings and a stone carried on the shoulder; in no other run); with
## `--needs-only`, only needs.gd (52 to 56, food, a dwarf eating, one asleep and a ration
## carried; in no other run); with `--feet-only`, only feet.gd; with `--joints-only`, only joints.gd; with `--lean-only`, only lean.gd (97); with `--pace-only`, only pace.gd
## (57, a hurried walk beside an amble; in no other run); with `--ladder-only`, only ladder.gd (58
## to 61, ladders given with the ladder tool, dug and climbed; in no other run); with
## `--drag-guard-only`, only drag_guard.gd (64, a drag under way dropped by L, a level change,
## a tool change or a release over the HUD, the mini-map too; in no other run); with
## `--sealed-room-only`, only sealed_room.gd (66, a room drawn before its entrance waits, a click
## that would trap once in reach refused, the room cancelled and drawn again, then dug once the
## entrance is ordered; in no other run); with `--toolbar-only`, only toolbar.gd (67, the tool bar
## in each view, its tip, its greyed state over the whole world; in no other run); with
## `--blocked-only`, only blocked.gd (80, what an area order leaves out; in no other run); with
## `--looks-only`, only looks.gd (82, the dwarves' looks and the wardrobe; in no other run); with
## `--tools-3d-only`, only tools_3d.gd (74, every tool used in the 3D view; in no other run); with
## `--layout-only`, only layout.gd; with `--pause-only`, only pause.gd (71,
## the pause: what it freezes, orders given while paused, its mark; in no other run); with
## `--wild-only`, only wild.gd (85, what grows wild on the meadow, without and with, timed; in no other run);
## with `--matter-only`, only matter.gd (84, the matter of rock and earth, without and with, timed; in no other run);
## with `--lamps-only`, only lamps.gd (83, the hats' lamps underground, off and on, timed; in no other run);
## with `--greetings-only`, only greetings.gd (96, how dwarves greet; in no other run);
## with `--watching-only`, only watching.gd (98, what a dwarf with nothing to do looks at; in no other run);
## with `--rooms-only`, only rooms.gd (99, the room tool and a tall room's view; in no other run);
## with `--room-stairs-only`, only room_stairs.gd (100, a room shaped in its section, and its stairs; in no other run);
## with `--room-spiral-only`, only room_spiral.gd (101, a room with a spiral, and its stairs; in no other run);
## with `--stairs-only`, only stairs.gd (113, the stairs tool, how far they go up or down; in no other run);
## with `--room-change-only`, only room_change.gd (102, a dug room changed: stairs built in it, made larger; in no other run);
## with `--fill-only`, only fill.gd (103, a pit given its floor back and blocks laid on a floor; in no other run);
## with `--room-orders-only`, only room_orders.gd (104, a room nobody could get to, its tag, changed and cancelled; in no other run);
## with `--room-move-only`, only room_move.gd (106, a room laid out: the game paused, the room and its access dragged; in no other run);
## with `--room-deep-only`, only room_deep.gd (108, a room far under the ground and its section; in no other run);
## with `--meadow-only`, only meadow.gd (109, a new game's meadow: with `--world=128 --calm-land`; in no other run);
## with `--room-ways-only`, only room_ways.gd (107, ways out added to a room, slid, pulled up and dug; in no other run);
## with `--room-out-only`, only room_out.gd (118, where a room's ways out come out, seen and dragged there; in no other run);
## with `--planning-only`, only planning.gd (119, the room tool's planning view: gone round, drawn in, left; in no other run);
## with `--room-card-only`, only room_card.gd (124, its card and the ghost dwarf in it; in no other run);
## with `--room-grips-only`, only room_grips.gd (120, a room shaped by its grips in it; in no other run);
## with `--stairs-plan-only`, only stairs_plan.gd (123, stairs laid out by their grips in it; in no other run);
## with `--side-view-only`, only side_view.gd (121, the colony from the side: its clicks and its wheel; in no other run);
## with `--dwarf-eye-only`, only dwarf_eye.gd (122, what a clicked dwarf sees, whatever the level cut; in no other run);
## with `--speed-only`, only speed.gd (127, how fast time goes; in no other run);
## with `--hours-only`, only hours.gd (126, the day and the night; in no other run);
## with `--level-hold-only`, only level_hold.gd (105, the column under the pointer kept through the levels; in no other run);
## with `--smooth-only`, only smooth.gd (95, walls worked smooth and their torches; in no other run);
## with `--caps-only`, only caps.gd (no shot: the caps kept of the levels left; in no other run);
## with `--plants-only`, only plants.gd (no shot: nothing that grows is left out where it would show; in no other run);
## with `--stale-only`, only stale.gd (no shot: what is kept from one frame to the next is brought up to date; in no other run);
## with `--golden-only`, only golden.gd (g01 to g16, the set two builds are compared on, tools/golden-shots; in no other run);
## with `--underground-only`, only underground.gd (72, an underground level on the map alone,
## with hidden caverns and without) then fort.gd (73, the fort of the player's screenshot; in no
## other run). Every
## scenario but needs.gd runs with needs off (`set_needs`: no
## food, nobody eats or sleeps), the world it was made for, and with hidden caverns (main.gd starts
## the shots so; underground.gd turns them off for its second half). The shots start without
## the mini-map (main.gd `minimap_on`), as most measure the screen; layout.gd `open` gives the game's layout,
## and `main.set_view_2d` the map full screen.
## Before all of them, on the untouched world, the readability of the level cut (readability.gd,
## 00). With `--unknown-shots=<dir>`, only the hidden underground review shots (unknown.gd).
## Shared helpers are in shots/kit.gd.
## Quits with code 1 on failure. Refuses to run on a display other than X11, so it cannot open
## a window on a Wayland desktop by accident.

const ShotKit := preload("res://shots/kit.gd")
const SCENARIOS: Array[GDScript] = [
	preload("res://shots/readability.gd"),
	preload("res://shots/terrain.gd"),
	preload("res://shots/map.gd"),
	preload("res://shots/dwarf.gd"),
	preload("res://shots/feel.gd"),
	preload("res://shots/mountain.gd"),
	preload("res://shots/ramp_marker.gd"),
	preload("res://shots/moves.gd"),
	preload("res://shots/follow.gd"),
	preload("res://shots/carve.gd"),
	preload("res://shots/levels.gd"),
]

var out_dir := ""
## `--unknown-shots=<dir>`: shoot only the hidden underground review shots there.
var unknown_dir := ""
## The kit and every scenario run so far, kept alive until the run quits: signal handlers they
## connected (impact tracking) must not outlive them.
var _kept := []

@onready var main = get_parent()


func _ready() -> void:
	print("shots: display %s, renderer %s on %s" % [DisplayServer.get_name(),
		RenderingServer.get_current_rendering_method(), RenderingServer.get_video_adapter_name()])
	if DisplayServer.get_name() != "X11":
		printerr("shots: FAILED: ", "run under xvfb with --display-driver x11 (see README), not on the desktop")
		get_tree().quit(1)
		return
	DirAccess.make_dir_recursive_absolute(out_dir)
	_run()


func _run() -> void:
	var kit := ShotKit.new(self, main, out_dir)
	_kept.append(kit)
	var scenarios := SCENARIOS.duplicate()
	kit.unknown_dir = unknown_dir
	if not unknown_dir.is_empty():
		DirAccess.make_dir_recursive_absolute(unknown_dir)
		scenarios = [load("res://shots/unknown.gd")]
	if unknown_dir.is_empty():
		scenarios.append(load("res://shots/free_time.gd"))  # a new game: after every other one
		scenarios.append(load("res://shots/cells.gd"))  # new games too, after free time
		scenarios.append(load("res://shots/feet.gd"))  # a new game: the foot-slide check
		scenarios.append(load("res://shots/joints.gd"))  # a new game: no knee, elbow or wrist out of joint
		scenarios.append(load("res://shots/lively.gd"))  # new games, the map's lively look
		scenarios.append(load("res://shots/items.gd"))  # a new game: stones
		scenarios.append(load("res://shots/area.gd"))  # 4 dwarves on a dragged area
		scenarios.append(load("res://shots/blink.gd"))  # 2 dwarves: what they took blinks
		scenarios.append(load("res://shots/layout.gd"))  # a new game: the game's layout
		scenarios.append(load("res://shots/felling.gd"))  # a new game: trees felled, last (props go)
	if "--lively-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/lively.gd")]
	if "--items-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/items.gd")]
	if "--felling-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/felling.gd")]
	if "--area-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/area.gd")]
	if "--big-world-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/big_world.gd")]
	if "--blink-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/blink.gd")]
	if "--trees-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/trees.gd")]
	if "--outdoor-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/outdoor.gd")]
	if "--carry-ring-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/carry_ring.gd")]
	if "--needs-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/needs.gd")]
	if "--pace-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/pace.gd")]
	if "--ladder-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/ladder.gd")]
	if "--feet-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/feet.gd")]
	if "--lean-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/lean.gd")]
	if "--joints-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/joints.gd")]
	if "--drag-guard-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/drag_guard.gd")]
	if "--sealed-room-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/sealed_room.gd")]
	if "--toolbar-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/toolbar.gd")]
	if "--blocked-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/blocked.gd")]
	if "--looks-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/looks.gd")]
	if "--saving-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/saving.gd")]
	if "--tools-3d-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/tools_3d.gd")]
	if "--layout-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/layout.gd")]
	if "--pause-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/pause.gd")]
	if "--wild-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/wild.gd")]
	if "--matter-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/matter.gd")]
	if "--greetings-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/greetings.gd")]
	if "--watching-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/watching.gd")]
	if "--smooth-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/smooth.gd")]
	if "--rooms-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/rooms.gd")]
	if "--room-stairs-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/room_stairs.gd")]
	if "--room-spiral-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/room_spiral.gd")]
	if "--stairs-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/stairs.gd")]
	if "--room-change-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/room_change.gd")]
	if "--fill-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/fill.gd")]
	if "--room-orders-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/room_orders.gd")]
	if "--room-move-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/room_move.gd")]
	if "--room-deep-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/room_deep.gd")]
	if "--tall-walls-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/tall_walls.gd")]
	if "--model-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/model.gd")]
	if "--meadow-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/meadow.gd")]
	if "--room-ways-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/room_ways.gd")]
	if "--room-out-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/room_out.gd")]
	if "--planning-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/planning.gd")]
	if "--room-grips-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/room_grips.gd")]
	elif "--room-card-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/room_card.gd")]
	if "--stairs-plan-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/stairs_plan.gd")]
	if "--side-view-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/side_view.gd")]
	if "--dwarf-eye-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/dwarf_eye.gd")]
	if "--level-hold-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/level_hold.gd")]
	if "--speed-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/speed.gd")]
	if "--hours-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/hours.gd")]
	if "--lamps-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/lamps.gd")]
	if "--caps-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/caps.gd")]
	if "--plants-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/plants.gd")]
	if "--stale-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/stale.gd")]
	if "--golden-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/golden.gd")]
	if "--underground-only" in OS.get_cmdline_user_args():
		scenarios = [load("res://shots/underground.gd"), load("res://shots/fort.gd")]
	main.sim.set_free_time(false)
	# Needs off, for this game and every new one: no food stock, nobody stops to eat or sleep,
	# the world every scenario but needs.gd (which turns them back on) was made for.
	main.sim.set_needs(false)
	main.slice.lively = false  # the plain map, until lively.gd
	for scenario in scenarios:
		var s: RefCounted = scenario.new(kit)
		_kept.append(s)
		if not await s.run():
			return  # it failed, and quit with code 1
	print("shots: done")
	get_tree().quit(0)
