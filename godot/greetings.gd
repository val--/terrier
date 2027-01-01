extends RefCounted
## Who greets whom, and how (docs/dwarves.md "Gestures"): a view only, the simulation knows nothing of it. One who
## comes to chat waves from a few steps away and the other answers a moment later, in another way (a
## hand up or a nod); two who pass by each other lift a hand or nod; two who start to chat side by side
## only nod. Two who greeted do not again for AGAIN seconds, however many chats they have.
## And who is dazzled: one who has the lamp of another's hat in his eyes puts a hand before them.

## Game seconds: between two looks round, before the same two greet again, and before one greets another.
const LOOK_EVERY := 0.2
const AGAIN := 150.0
const REST := 5.0
## How far one who comes to chat waves from, at least and at most, and how near those who pass greet (metres).
const COMING := [1.8, 6.5]
const PASSING := 2.6
## The one who answers takes this long to (seconds, at least and at most).
const ANSWER := [0.45, 0.9]
## He does not see one this far behind him (the cosine of the angle from where he faces).
const BEHIND := -0.35
## A hat's lamp dazzles from this near (metres), both facing each other this much (the cosine), and not the same
## one again for DAZZLED seconds.
const DAZZLES := 2.8
const FACING := 0.8
const DAZZLED := 30.0

## Those dazzled so far, for the shots: {who, by, at}.
var dazzled := []
## Greetings so far, for the shots: {a, b, how, answer, why, at} (`a` greets first; "" no answer).
var told := []

var _sim: Node  # TerrierSim
var _t := 0.0
var _look_in := 0.0
var _pairs := {}  # Vector2i(lower, higher number) -> when they greeted
var _shaded := {}  # a dwarf's number -> when he was last dazzled
var _last := {}  # a dwarf's number -> when he last greeted anyone


func _init(sim: Node) -> void:
	_sim = sim


## `delta` game seconds on; `views`: the dwarves (dwarf_view.gd), in the order of their numbers.
func advance(views: Array, delta: float) -> void:
	_t += delta
	_look_in -= delta
	if _look_in > 0.0:
		return
	_look_in = LOOK_EVERY
	_dazzle(views)
	var free := views.filter(func(v): return _can(v.index))
	for i in free.size():
		for j in range(i + 1, free.size()):
			var way: Vector3 = free[j].position - free[i].position
			if way.length_squared() < COMING[1] * COMING[1] and absf(way.y) < 0.6:
				_meet(free[i], free[j], way)


func _dazzle(views: Array) -> void:
	for by in views:
		if not by.lamp_lit():
			continue
		for who in views:
			var way: Vector3 = by.position - who.position
			if who == by or way.length_squared() > DAZZLES * DAZZLES or absf(way.y) > 0.4 \
					or _t - _shaded.get(who.index, -INF) < DAZZLED \
					or _sim.dwarf_activity(who.index) not in ["idle", "walking", "hurrying"] \
					or not _sim.dwarf_need(who.index).is_empty():
				continue
			way = way.normalized()
			if who.global_basis.z.normalized().dot(way) > FACING and -by.global_basis.z.normalized().dot(way) > FACING \
					and _sim.dwarves_in_sight(who.index, by.index):
				_shaded[who.index] = _t
				_last[who.index] = _t  # no greeting on top
				who.dazzle()
				dazzled.append({"who": who.index, "by": by.index, "at": _t})


## Whether he may greet: up, not at work.
func _can(i: int) -> bool:
	return _sim.dwarf_activity(i) in ["idle", "walking"] and _sim.dwarf_need(i).is_empty() \
		and _t - _last.get(i, -INF) > REST


func _meet(a: Node3D, b: Node3D, way: Vector3) -> void:
	var pair := Vector2i(mini(a.index, b.index), maxi(a.index, b.index))
	if _t - _pairs.get(pair, -INF) < AGAIN:
		return
	var far := way.length()
	way /= maxf(far, 0.01)
	var chance := hash([pair, int(_t)])
	if _sim.dwarf_chat_partner(a.index) == b.index:
		if chance % 2 == 0:
			_greet(a, b, "nod", "", "chat")
		else:
			_greet(b, a, "nod", "", "chat")
		return
	# From a to b, how much each faces the other.
	var ahead := a.global_basis.z.dot(way)
	var back := -b.global_basis.z.dot(way)
	for side in [[a, b, ahead, back], [b, a, back, ahead]]:
		var comes: bool = _sim.dwarf_joining(side[0].index) == side[1].index
		if comes and far > COMING[0] and side[2] > 0.3 and _sim.dwarves_in_sight(a.index, b.index):
			var answer: String = "" if side[3] < BEHIND else ["hail", "nod"][chance % 2]
			_greet(side[0], side[1], "wave", answer, "coming")
			return
	var both_walk: bool = _sim.dwarf_activity(a.index) == "walking" and _sim.dwarf_activity(b.index) == "walking"
	if both_walk and far < PASSING and ahead > 0.4 and back > 0.4 and _sim.dwarves_in_sight(a.index, b.index):
		var first := [a, b] if chance % 2 == 0 else [b, a]
		_greet(first[0], first[1], "hail" if chance % 3 > 0 else "nod", "nod", "passing")


func _greet(a: Node3D, b: Node3D, how: String, answer: String, why: String) -> void:
	_pairs[Vector2i(mini(a.index, b.index), maxi(a.index, b.index))] = _t
	_last[a.index] = _t
	a.greet(how, 0.0, b.index)
	if not answer.is_empty():
		_last[b.index] = _t
		b.greet(answer, randf_range(ANSWER[0], ANSWER[1]) * (1.0 if why == "coming" else 0.6), a.index)
	told.append({"a": a.index, "b": b.index, "how": how, "answer": answer, "why": why, "at": _t})
