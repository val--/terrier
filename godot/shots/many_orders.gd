extends RefCounted
## With `--many-orders-only --world=128` (no shot; in no other run): the top of the ground ordered dug over ORDERS blocks, more than Godot's own
## room for what each marker, dwarf and garment is told apart (instance uniforms; project.godot `global_shader_variables/buffer_size`): past it,
## those that come next are drawn without, each with an error. Fails when Godot tells any error.

const ShotKit := preload("res://shots/kit.gd")
const ORDERS := 6000


class Errors:
	extends Logger
	var told: Array[String] = []
	var _lock := Mutex.new()

	func _log_error(_function: String, _file: String, _line: int, code: String, rationale: String, _editor: bool, type: int,
			_traces: Array[ScriptBacktrace]) -> void:
		if type != ERROR_TYPE_WARNING:
			_lock.lock()
			told.append(rationale if not rationale.is_empty() else code)
			_lock.unlock()


var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	var size: Vector3i = main.sim.world_size()
	var given := 0
	for x in size.x:
		for z in size.z:
			if given < ORDERS:
				given += int(main.sim.order_dig(Vector3i(x, main.sim.surface_level(x + 0.5, z + 0.5) - 1, z)).is_empty())
	if given < ORDERS:
		return kit.fail("many orders: only %d orders taken, a larger world is needed" % given)
	var errors := Errors.new()
	OS.add_logger(errors)
	main.markers._refresh_markers()
	await kit.frames(5)
	OS.remove_logger(errors)
	print("many orders: %d given, %d errors" % [given, errors.told.size()])
	return errors.told.is_empty() or kit.fail("many orders: %d errors, the first: %s" % [errors.told.size(), errors.told[0]])
