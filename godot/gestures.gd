extends Posture
## What a dwarf's body says over whatever clip plays (docs/dwarves.md "Gestures"): arms that go with his
## words when he chats and a head that nods when he listens, a wave, a hand up or a nod to greet (greetings.gd), the bent back and the yawn of a tired
## one, and, with nothing to do, his weight on one leg or the
## other, a hand in his beard, a stretch, his eyes on who goes by; and how he holds what he carries. Made of a few poses, not clips: each hand has a point to reach
## and the back and head a bend, all eased, so any of them goes over standing or walking and one passes into the next. What he does is
## chosen and eased here; Posture (posture.rs), which this extends, turns his bones by it, as `_tell` says. dwarf_view.gd tells it what he does; the face follows (creator/face_layer.gd).
## It moves with game time (`advance`): a pause holds it.

## What he does, as `mood` takes it.

enum Mood { NONE, SPEAK, LISTEN, TIRED, EAT, REST }

## Hand points, for the right hand (the left's are mirrored), in the skeleton's axes: X ahead, Y up,
## Z to his right, model units (he is 0.95 tall), from the middle of the chest (the bone Spine02).
const REST_HAND := Vector3(0.20, -0.13, 0.11)
const POSES := {
	"open": Vector3(0.21, -0.07, 0.235), "wide": Vector3(0.15, -0.01, 0.31), "point": Vector3(0.27, 0.01, 0.20),
	"raise": Vector3(0.13, 0.17, 0.27), "belt": Vector3(0.165, -0.17, 0.205), "hip": Vector3(-0.005, -0.145, 0.235),
	"eye": Vector3(0.215, 0.188, 0.156), "yawn": Vector3(0.285, 0.074, 0.052),
	"shield": Vector3(0.28, 0.20, 0.17), "wave": Vector3(0.15, 0.20, 0.31), "beard": Vector3(0.205, 0.035, 0.153), "stretch": Vector3(0.0, 0.24, 0.36),
	"pick": Vector3(0.34, -0.27, 0.10), "hug": Vector3(0.165, -0.100, 0.145), "log": Vector3(0.137, 0.054, 0.332), "shoulder": Vector3(0.085, 0.085, 0.285),
	"visor": Vector3(0.225, 0.285, 0.185),
	"knee": Vector3(0.13, -0.19, 0.235), "hang": Vector3(0.0, -0.185, 0.255),
	"hat": Vector3(0.05, 0.25, 0.25),  # or wherever it is (`fetch`)
}
## "beard" is the side of his jaw: his arms are short, and one that reaches his chin lies right across his
## chest, its forearm folded back over it: it looked like two arms crossed.
## Nor do his hands meet on his belly: his arms sank into his waistcoat; "belt" is a thumb in it, each on its side.
## He points straight ahead of his shoulder: across his chest, the sleeve came up over the waistcoat's shoulder in tatters;
## nor does he shield his eyes from across it, for the same reason.
## These go with his head, not his chest: they touch his face.
const ON_HEAD := ["eye", "yawn", "beard", "visor"]
## His head turns at most this far (degrees) away from such a hand: farther, it took the arm across his chest and
## wrung its sleeve. So he takes the hand on the side he looks to (`_near_hand`).
const HEAD_AWAY := 10.0
## What he carries: held in both arms against his belly, or on his right shoulder (`on_shoulder`; a log
## always), that hand on it: [right, left] poses, where its middle is (from the chest, as POSES), how
## much its fore end is raised and how far it is turned round (degrees).
const CARRIES := {
	"stone": [["hug", "hug"], Vector3(0.258, -0.040, 0.0), 0.0, 0.0],
	"ration": [["hug", "hug"], Vector3(0.232, -0.055, 0.0), 0.0, 0.0],
	"log": [["log", ""], Vector3(0.077, 0.144, 0.267), -4.0, 0.0],
}
## Climbing, or going up a stair, on his shoulder, the log farther back, clear of the ladder, the loaf along it.
const SHOULDERED := {
	"stone": [["shoulder", ""], Vector3(-0.01, 0.145, 0.24), 0.0, 0.0],
	"ration": [["shoulder", ""], Vector3(-0.01, 0.125, 0.235), 0.0, 90.0],
	"log": [["log", ""], Vector3(-0.045, 0.144, 0.267), -4.0, 0.0],
}
## The bones the items hang on (dwarf_view.gd `hold_on`), put there by Posture.
const ITEM_BONES := {"stone": "Carry_Stone", "ration": "Carry_Stone", "log": "Carry_Log"}
## Which way his (right) elbow goes: out, down and back; wider where his arm would sink into his chest.
const ELBOW := Vector3(-0.3, -0.8, 0.75)
const ELBOWS := {"point": Vector3(-0.2, -0.7, 0.9), "open": Vector3(-0.4, -0.5, 1.1), "shield": Vector3(-0.2, -0.8, 0.9), "eye": Vector3(0.1, -0.5, 1.0), "visor": Vector3(0.1, -0.1, 1.2), "knee": Vector3(-0.5, -0.2, 1.1), "belt": Vector3(-0.5, -0.2, 1.1), "beard": Vector3(-0.3, -1.0, 1.3),
	"shoulder": Vector3(0.45, -0.8, 0.5), "hug": Vector3(-0.5, -0.6, 0.85)}
## How the (right) hand is held there: where its fingers point, where its palm looks, and how far its fingers
## and its index curl (0 flat, 1 a fist).
const HANDS := {
	"open": [Vector3(0.9, 0.15, 0.3), Vector3(0.1, 0.8, -0.6), 0.25, 0.2],
	"wide": [Vector3(0.6, 0.2, 0.8), Vector3(0.2, 0.95, -0.2), 0.2, 0.15],
	"point": [Vector3(1.0, 0.1, 0.0), Vector3(0.0, -0.5, -0.85), 0.9, 0.05],
	"raise": [Vector3(0.35, 1.0, 0.1), Vector3(1.0, -0.3, -0.35), 0.2, 0.1],
	"belt": [Vector3(0.7, -0.6, -0.45), Vector3(-0.6, 0.0, -0.8), 0.5, 0.5],
	"hip": [Vector3(0.75, -0.6, -0.25), Vector3(-0.2, -0.2, -1.0), 0.45, 0.4],
	"beard": [Vector3(0.25, 0.9, -0.35), Vector3(-0.5, 0.1, -0.85), 0.45, 0.35],
	"eye": [Vector3(0.1, 0.25, -1.0), Vector3(-0.9, 0.0, -0.1), 0.85, 0.75],
	"hug": [Vector3(0.9, -0.15, -0.5), Vector3(0.1, 0.9, -0.45), 0.2, 0.15],
	"pick": [Vector3(0.75, -0.6, -0.15), Vector3(-0.5, -0.75, -0.3), 0.45, 0.3],
	"log": [Vector3(0.45, 0.7, -0.35), Vector3(-0.1, 0.35, -0.9), 0.35, 0.3],
	"shoulder": [Vector3(-0.35, 0.85, -0.2), Vector3(-0.75, -0.2, -0.6), 0.35, 0.3],
	"yawn": [Vector3(0.0, 0.5, -0.85), Vector3(-1.0, 0.0, 0.0), 0.25, 0.25],
	"wave": [Vector3(0.0, 1.0, 0.0), Vector3(1.0, 0.0, 0.0), 0.0, 0.0],
	"shield": [Vector3(0.1, 0.75, -0.65), Vector3(1.0, 0.0, 0.1), 0.15, 0.1],
	"knee": [Vector3(0.7, -0.7, -0.1), Vector3(-0.5, -0.4, -0.75), 0.35, 0.3],
	"visor": [Vector3(0.45, 0.2, -0.9), Vector3(-0.1, -1.0, -0.2), 0.05, 0.0],
	"hang": [Vector3(0.33, -0.92, 0.23), Vector3(-0.1, 0.0, -1.0), 0.4, 0.3],
	"hat": [Vector3(0.1, 0.9, -0.35), Vector3(-0.9, 0.0, -0.35), 0.4, 0.3],
	"stretch": [Vector3(0.0, 1.0, 0.3), Vector3(1.0, 0.0, 0.0), 0.9, 0.9],
}
## How far the elbow opens at most (degrees; 180 a straight arm): his arms are short, and one that reaches for a point too
## far was held out stiff as a stick. The hand stops short instead. What touches or holds something may stretch: Posture.OPEN_HOLD.
const OPEN := 122.0
const OPENS := {"belt": 138.0, "knee": 145.0, "hang": 160.0, "raise": 112.0, "wave": 118.0, "stretch": 150.0, "shield": 132.0, "hip": 130.0}
const HOLDS := ["hug", "pick", "log", "shoulder", "hat", "eye", "yawn", "beard", "visor"]
## How far his fingers close (0 flat, 1 a fist) walking, and running.
const STRIDE_CURL := [0.5, 0.95]
## Approach rate, per second, once he stops: his hands are for what he does next, the pickaxe say.
const STOP_EASE := 18.0
## What a speaker does with his hands: [right, left] ("" hangs).
const WORDS := [["open", "open"], ["point", "hip"], ["wide", "wide"], ["raise", ""], ["open", ""], ["", "raise"],
	["hip", "point"], ["raise", "open"]]
## How a listener stands.
const HEARD := [["belt", "belt"], ["hip", "hip"], ["", "hip"], ["", ""]]
## What he does with nothing to do: [right, left], and the seconds it lasts, at least and at most.
const IDLES := [[["", ""], 4.0, 9.0], [["", ""], 4.0, 9.0], [["hip", "hip"], 4.0, 9.0], [["", "hip"], 4.0, 8.0],
	[["hip", ""], 4.0, 8.0], [["belt", "belt"], 4.0, 9.0], [["beard", ""], 3.0, 5.0], [["stretch", "stretch"], 1.6, 2.2]]
## The same on a height, his eyes on the horizon (`looks_out`): a hand over his eyes, one in his beard, or at ease; and where he
## looks (degrees, to a side and up), a while each time: slowly from end to end.
const LOOKOUTS := [[["visor", ""], 4.0, 7.0], [["visor", "hip"], 4.0, 7.0], [["beard", "hip"], 5.0, 9.0], [["beard", ""], 5.0, 9.0],
	[["hip", "hip"], 4.0, 7.0]]
const HORIZON := [Vector2(28.0, 0.0), Vector2(28.0, 7.0)]
const HORIZON_LASTS := [2.5, 5.5]
## A foot up on something (`on_leg`), his body leans over the knee that is up (his back and head, degrees, as STOOP).
const PROP_LEAN := Vector2(3.0, -2.0)
## What the hand over that knee does then, by mood; the other stays on his hip.
const PROP_HANDS := {Mood.REST: ["knee", "knee", "beard"], Mood.LISTEN: ["knee", "knee", "beard"],
	Mood.SPEAK: ["open", "open", "wide", "knee"]}
const PROP_EASE := 4.0
## His back on a wall or a tree (`leans`): at which rate he goes to it (a second).
const REST_EASE := 3.2
## What his hands do then, [right, left].
const REST_HANDS := {Mood.REST: [["belt", "belt"], ["belt", "belt"], ["hip", "belt"], ["beard", "belt"]],
	Mood.LISTEN: [["belt", "belt"], ["hip", "belt"], ["belt", "hip"], ["beard", "belt"]],
	Mood.SPEAK: [["open", "belt"], ["belt", "open"], ["open", "open"], ["belt", "point"]]}
## How long he keeps his weight on a leg, in seconds.
const STANCE_LASTS := [5.0, 12.0]
## Where he looks, in degrees to his right and up: as far as his head turns, then his eyes; each eased at
## its rate (HEAD_GLIDE, EYES_EASE), the eyes first. Looking about, he holds a direction GLANCE_LASTS seconds.
const HEAD_MOST := Vector2(52.0, 20.0)
const EYES_MOST := Vector2(20.0, 10.0)
const EYES_EASE := 14.0
const GLANCE_LASTS := [1.5, 4.5]
## Under a load of 1 on his right shoulder: bent ahead, his head up again (degrees). In his arms: leaning back from it.
const LOAD_BEND := 9.0
const LOAD_BACK := -3.0
const ARMS := [["R_Upperarm", "R_Forearm", "R_Hand"], ["L_Upperarm", "L_Forearm", "L_Hand"]]
## Approach rates, per second.
const HAND_EASE := 7.0
const BODY_EASE := 3.0
## As much, for what starts and stops slowly (`_glide`): his hands, his back and head, where he looks.
const HAND_GLIDE := 11.0
const BODY_GLIDE := 5.5
const HEAD_GLIDE := 7.5
## How fast an arm leaves the clip, or comes back to it, per second; at once for his work.
const TAKE := 2.2
const TAKE_WORK := 5.0
## Standing, his clip leans him back on his heels, and going down a slope: brought up by this much (degrees).
const UPRIGHT := 4.0
## Sitting down and getting up, his weight goes ahead over his feet: back and head (degrees).
const STOOP := Vector2(18.0, -8.0)
const UPRIGHT_DOWN := 5.0
## Getting up (`rise`), his head comes up before his back, by this much of its bend (degrees); his hands push on his knees up
## to RISE_PUSH of the way, then hang: with the clip's still at the loaf, he stood bent double, a fist before him.
const RISE_HEAD := 20.0
const RISE_PUSH := 0.4
## Then his arms stay down this long, at least (seconds).
const RISE_AFTER := 1.2
## Seconds between a tired dwarf's yawns or rubs of an eye, and how long one lasts.
const WEARY_EVERY := [5.0, 10.0]
const WEARY_LASTS := 1.9
## A wave: how long, how far the hand rocks to each side (degrees) and how fast (radians per second).
const WAVE_LASTS := 2.0
## A hand just raised, open, and a nod: how long; how far down the nod goes (degrees).
const HAIL_LASTS := 1.1
const NOD_LASTS := 0.75
const NOD := 15.0
## Dazzled: how long he holds his hand before his eyes; how far his head goes down and aside (degrees); how
## far his eyes shut.
const DAZZLE_LASTS := 1.6
## How long his hand is at his lamp.
const LIGHT_LASTS := 0.8
## One goes past him as he sleeps: he curls up more, back and head (degrees), and rubs his nose, for that long.
const STIR_LASTS := 2.6
const STIR := Vector2(16.0, 12.0)
## Past one who sleeps he goes bent, on tiptoe.
const SNEAK := Vector2(13.0, -4.0)
const FLINCH := Vector2(12.0, 24.0)
const SHUT := 0.85
const WAVE_ROCK := 20.0
const WAVE_RATE := 13.0
var mood := Mood.NONE
## What he carries, of CARRIES ("": nothing), and whether on his shoulder: he needs the other hand to climb.
var carries := ""
var on_shoulder := false
## Going up a stair (dwarf_view.gd).
var upstairs := false
## His beard is so big (dwarf_looks.gd BUSHY) that a hand at his mouth or chin would be lost in it.
var bushy := false
## How much it weighs on him: 0 nothing, 1 a stone. And whether he walks (dwarf_view.gd).
var load := 0.0
var walking := false
## Whether he runs (the `run` clip), his fists closed.
var running := false
## Whether he goes down a slope, lies curled up, or works or climbs: his face, and how he holds his head, say so.
var downhill := false
var curled := false
var toils := false
## How far over his feet the block he strikes is, in blocks: none for one before him, 1 for the one over it, more for a ceiling.
var strikes_over := 0.0
var _over := 0.0  # eased
const OVER_EASE := 9.0
## He goes past one who sleeps.
var sneaks := false
## He picks berries from a bush before him: bent over it (his back and head, degrees), one hand after the other in it, the other holding what he has.
var picks := false
const PICKING := Vector2(38.0, -10.0)
const PICK_EVERY := 1.3
## How much he bends ahead to sit down or get up, 0 to 1.
var stoop := 0.0
## How far he has got up, 0 to 1; 0 too when he is not getting up.
var rise := 0.0
## The leg he stands on while the other foot rests on a stone (dwarf_view.gd `_use_stone`): -1 left, 1 right, 0 both.
var on_leg := 0.0:
	set(value):
		if value != on_leg:
			_left = 0.0
		on_leg = value
## His back is on something, and how he stands then: which of its ways (Posture.REST_WAYS), and the leg that bears him (1 right, -1 left).
var leans := false:
	set(value):
		if value != leans:
			_left = 0.0
			if value:
				_rest_feet = _rng.randi() % REST_WAYS
				_rest_leg = 1.0 if _rng.randf() < 0.5 else -1.0
		leans = value
## He stands on a height with a view (dwarf_view.gd `_look_out`), looking at it.
var looks_out := false:
	set(value):
		if value != looks_out:
			_left = 0.0
			_glance_left = 0.0
		looks_out = value
## The point his right hand goes to, in the world (his hat, dwarf_view.gd `_carry_hat`); INF: none.
var fetch := Vector3.INF
## Set by dwarf_view.gd: his face, or null.
var face: Node
## The point he looks at, in the world (dwarf_view.gd: the one he talks with, or who goes by); INF: none.
var gaze := Vector3.INF

var _rng := RandomNumberGenerator.new()
var _t := 0.0
var _left := 0.0  # seconds of the present gesture
var _pose := ["", ""]
var _weary := ""  # the tired gesture under way
var _wave := 0.0  # seconds of wave left
var _hails := false  # it is a hand raised, not waved
var _nod := 0.0  # seconds of nod left
var _dazzled := 0.0  # seconds of it left
var _lights := 0.0  # as much of `light_up`
var _stirs := 0.0  # and of `stir`
var _doze := 0.0  # how far his eyes shut for a yawn or a stretch
var _flinch := 0.0  # how much his head is turned from the light, 0 to 1
var _greeting := ""  # the greeting to come, in _greet_in seconds
var _greet_in := 0.0
var _rock := 0.0  # how much his right hand rocks, for a wave
var _grip := [Quaternion.IDENTITY, Quaternion.IDENTITY]  # each hand's way (HANDS), eased, as for the right
var _curl := [Vector2.ZERO, Vector2.ZERO]  # and its fingers' curl, its index's
var _closed := 0.0  # how far his fingers close on his way
var _hand := [REST_HAND, REST_HAND]  # eased points, each arm
var _hand_speed := [Vector3.ZERO, Vector3.ZERO]
var _elbow := [ELBOW, ELBOW]
var _open := [float(OPEN_HOLD), float(OPEN_HOLD)]  # how far each elbow may open now
var _with_head := [0.0, 0.0]  # how much its point goes with his head (ON_HEAD)
var _item := Vector3.ZERO  # where what he carries is, eased, and how much it is raised ahead
var _item_up := 0.0
var _item_round := 0.0
var _shown := ""  # what he carried last
var _aside := 0.0  # 1: his load is on his shoulder, 0: in his arms
var _hold := [0.0, 0.0]  # how much each arm leaves the clip
var _bend := Vector2.ZERO  # degrees ahead: back, head
var _bend_speed := Vector2.ZERO
var _turn := 0.0  # degrees: the head's tilt
var _stance := 0.0  # his weight, eased: -1 on the left leg, 1 on the right
var _lean_to := 0.0
var _stance_left := 0.0
var _glance := Vector2.ZERO  # where he looks when nothing holds his eye
var _glance_left := 0.0
var _look := Vector2.ZERO  # the head's turn now, and the eyes' on top
var _look_speed := Vector2.ZERO
var _said := "happy"  # his face as he talks or listens
var _eyes := Vector2.ZERO
var _laden := 0.0  # `load`, eased
var _drag := 0.0  # how much he drags his feet
var _prop := 0.0  # how far he stands on one leg, the other foot up
var _prop_leg := 0
var _rest := 0.0  # how far his back is on it
var _rest_feet := 0
var _rest_leg := 1.0
var _arms := []
var _head := -1
var _item_bones := {}  # ITEM_BONES' indices, by the same kinds

func _init(who: int) -> void:
	_rng.seed = hash(["gestures", who])
	_t = _rng.randf_range(0.0, 10.0)


func _ready() -> void:
	var skel := get_skeleton()
	for arm in ARMS:
		_arms.append(arm.map(func(b): return skel.find_bone(b)))
	_head = skel.find_bone("Head")
	for kind: String in ITEM_BONES:
		_item_bones[kind] = skel.find_bone(ITEM_BONES[kind])


## `what`: a Mood, from now on.
func set_mood(what: Mood) -> void:
	if what == mood:
		return
	mood = what
	_left = 0.0
	_stance_left = 0.0
	_weary = ""
	if face != null:
		face.talk = what == Mood.SPEAK or what == Mood.EAT


## At once as he would be in a while: he was not shown before, for `unseen` seconds. A greeting is still to be seen, if it is not over.
func settle(unseen := 0.0) -> void:
	var left := _left
	var greets := [_wave, _nod, _greeting, _greet_in, _dazzled]
	for k in 20:
		_left = 1.0
		advance(0.1)
	_left = left
	_wave = maxf(greets[0] - unseen, 0.0)
	_nod = maxf(greets[1] - unseen, 0.0)
	_greet_in = greets[3] - unseen
	_greeting = greets[2] if unseen == 0.0 or _greet_in > 0.0 else ""
	_dazzled = maxf(greets[4] - unseen, 0.0)


## Waves his right hand, open, over what he does; not with his hands full.
func wave() -> void:
	_wave = WAVE_LASTS
	_hails = false


## Greets in `after` seconds: "wave", "hail" (a hand up) or "nod". With his hands full, a nod.
func greet(how: String, after: float) -> void:
	_greeting = how
	_greet_in = after


## A lamp in his eyes: a hand before them, his head down and aside; his hands full, his head alone.
func dazzle() -> void:
	_dazzled = DAZZLE_LASTS


## Lights the lamp of his hat: a hand to his brow. His hands full or at work, nothing.
func light_up() -> void:
	_lights = LIGHT_LASTS


## Stirs in his sleep.
func stir() -> void:
	_stirs = STIR_LASTS


## The face that goes with what he does.
func _feeling() -> String:
	if _dazzled > 0.0:
		return "effort"
	if _wave > 0.0 or _nod > 0.0 or not _greeting.is_empty():
		return "happy"
	if mood == Mood.TIRED:
		return "tired"
	if toils or load > 0.5:
		return "effort"
	match mood:
		Mood.SPEAK, Mood.LISTEN: return _said
		Mood.EAT: return "happy"
	return "calm"


func _greet(delta: float) -> void:
	_nod = maxf(_nod - delta, 0.0)
	if _greeting.is_empty():
		return
	_greet_in -= delta
	if _greet_in > 0.0:
		return
	if _greeting == "nod" or not carries.is_empty():
		_nod = NOD_LASTS
	else:
		_hails = _greeting == "hail"
		_wave = HAIL_LASTS if _hails else WAVE_LASTS
	_greeting = ""


## `delta` game seconds on.
func advance(delta: float) -> void:
	_t += delta
	_over = lerpf(_over, clampf(strikes_over, 0.0, 1.4), 1.0 - exp(-OVER_EASE * delta))
	var strides := walking and carries.is_empty()
	var closed: float = STRIDE_CURL[1 if running else 0] if strides else 0.0
	_closed = lerpf(_closed, closed, 1.0 - exp(-(HAND_EASE if strides else STOP_EASE) * delta))
	_greet(delta)
	_left -= delta
	if _left <= 0.0:
		_next()
	var bend := Vector2.ZERO
	var tilt := 0.0
	var points := _pose
	match mood:
		Mood.SPEAK:
			bend = Vector2(2.0 + 1.5 * sin(_t * 1.7), 3.0 * sin(_t * 4.1))
			tilt = 4.0 * sin(_t * 1.3)
		Mood.LISTEN:  # nods now and then
			bend.y = 9.0 * maxf(sin(_t * 6.0), 0.0) * float(fmod(_t, 4.0) < 1.05)
			tilt = 5.0
		Mood.TIRED:
			bend = Vector2(8.0 + 1.5 * sin(_t * 1.5), 5.0 + 2.5 * sin(_t * 0.9))
			if _weary == "yawn":
				bend = Vector2(-3.0, -12.0)
		Mood.EAT:
			points = ["", ""]  # his arms are the clip's (`eat`); his mouth chews
		Mood.REST:
			if _pose[0] == "stretch":
				bend = Vector2(-9.0, -10.0)
	if mood in [Mood.SPEAK, Mood.LISTEN, Mood.REST]:
		bend += Vector2(UPRIGHT, -UPRIGHT)
	elif downhill:
		bend += Vector2(UPRIGHT_DOWN, -UPRIGHT_DOWN)
	var held: Array = [] if carries.is_empty() else SHOULDERED[carries] if on_shoulder else CARRIES[carries]
	if not held.is_empty():
		points = held[0]
		var shoulders: bool = held[0][1] == ""
		var shift := 1.0 if _shown != carries else 1.0 - exp(-HAND_EASE * delta)
		_item = _item.lerp(held[1], shift)
		_item_up = lerpf(_item_up, held[2], shift)
		_item_round = lerpf(_item_round, held[3], shift)
		_aside = lerpf(_aside, float(shoulders), shift)
		var over := LOAD_BEND if shoulders else LOAD_BACK
		if upstairs and shoulders:  # upright, or his beard was in the treads
			over = LOAD_BACK
		bend += Vector2(over, -0.6 * over) * load
	elif bushy:
		points = points.map(func(point): return "" if point in ON_HEAD and point != "visor" else point)
	if rise > 0.0:
		_pose = ["", ""]
		_left = maxf(_left, RISE_AFTER)
	if rise > RISE_PUSH:
		points = ["hang", "hang"]
	elif stoop > 0.1:  # his hands on his knees
		points = ["knee", "knee"]
	if fetch.is_finite():
		points = ["hat", ""]
	_shown = carries
	_laden = lerpf(_laden, load, 1.0 - exp(-BODY_EASE * delta))
	_drag = lerpf(_drag, float(walking and mood == Mood.TIRED), 1.0 - exp(-BODY_EASE * delta))
	_stand(delta)
	_look_about(delta)
	_wave = maxf(_wave - delta, 0.0)
	var waves := _wave > 0.0 and carries.is_empty()
	if waves:
		points = ["raise" if _hails else "wave", ""]
	_lights = maxf(_lights - delta, 0.0)
	if _lights > 0.0 and carries.is_empty() and not toils and rise <= 0.0:
		points = ["visor", ""]
		waves = false
	_stirs = maxf(_stirs - delta, 0.0) if curled else 0.0
	if _stirs > 0.0:
		bend += STIR * smoothstep(0.0, 0.5, _stirs)
		points = ["eye" if _stirs > 0.7 else "", ""]
	if sneaks:
		bend += SNEAK
	if picks:
		bend = PICKING
		tilt = 0.0
		points = ["pick" if fmod(_t, PICK_EVERY) < 0.5 * PICK_EVERY else "hug", "hug"]
		waves = false
	_dazzled = maxf(_dazzled - delta, 0.0)
	var dazzled := _dazzled > 0.0
	if dazzled and carries.is_empty():
		points = ["shield", ""]
		waves = false
	_flinch = move_toward(_flinch, float(dazzled), delta * 5.0)
	if face != null:
		var closes := 0.0 if _weary.is_empty() and _pose[0] != "stretch" else 0.8  # yawning, rubbing an eye, stretching
		_doze = move_toward(_doze, closes, delta * 3.0)
		face.squint = maxf(SHUT * _flinch, _doze)
		face.expression = _feeling()
		face.yawns = _weary == "yawn"
	_rock = move_toward(_rock, float(waves and not _hails), delta * 4.0)
	var ease := 1.0 - exp(-BODY_EASE * delta)
	var bent := _glide(_bend, _bend_speed, bend, BODY_GLIDE, delta)
	_bend = bent[0]
	_bend_speed = bent[1]
	_turn = lerpf(_turn, tilt, ease)
	for i in 2:
		var name: String = points[i]
		var on := 0.0 if name.is_empty() else 1.0
		_hold[i] = move_toward(_hold[i], on, delta * (TAKE_WORK if toils or stoop > 0.1 or rise > 0.0 else TAKE))
		if name.is_empty():
			continue
		var to: Vector3 = POSES[name]
		if mood == Mood.SPEAK and carries.is_empty() and name not in ["hip", "wave"]:  # the hands beat with the words
			to += Vector3(0.012 * sin(_t * 7.0 + i), 0.028 * sin(_t * 5.3 + 1.7 * i), 0.012 * sin(_t * 3.1 + i))
		elif name == "beard":  # strokes it
			to.y += 0.022 * sin(_t * 3.6)
		elif name == "eye":  # rubs it
			to += Vector3(0.0, 0.006 * sin(_t * 9.0), 0.008 * cos(_t * 9.0))
		_elbow[i] = _elbow[i].lerp(ELBOWS.get(name, ELBOW), 1.0 - exp(-HAND_EASE * delta))
		var open: float = OPEN_HOLD if name in HOLDS else OPENS.get(name, OPEN)
		_open[i] = lerpf(_open[i], open, 1.0 - exp(-HAND_EASE * delta))
		var hand: Array = HANDS[name]
		var way := Basis(_frame(hand[0], (hand[0] as Vector3).cross(hand[1]))).get_rotation_quaternion()
		# A hand that comes from hanging takes its way at once: `_hold` eases it in.
		var turn := 1.0 if _hold[i] < 0.1 else 1.0 - exp(-HAND_EASE * delta)
		_grip[i] = (_grip[i] as Quaternion).slerp(way, turn).normalized()
		_curl[i] = _curl[i].lerp(Vector2(hand[2], hand[3]), turn)
		_with_head[i] = lerpf(_with_head[i], float(name in ON_HEAD), turn)
		var moved := _glide(_hand[i], _hand_speed[i], to, HAND_GLIDE, delta)
		_hand[i] = moved[0]
		_hand_speed[i] = moved[1]
	_tell()


## All that as it is now, for his bones.
func _tell() -> void:
	var bend := _bend + STOOP * stoop + PROP_LEAN * _prop
	if rise > 0.0:
		bend.y -= RISE_HEAD * stoop
	var flinch := FLINCH * smoothstep(0.0, 1.0, _flinch)
	var nod := NOD * sin(PI * _nod / NOD_LASTS)
	set_body(bend, Vector3(nod + flinch.x, flinch.y, _turn), _over, _closed, curled)
	set_stance(_stance, _prop, _prop_leg)
	set_rest(_rest, _rest_feet, _rest_leg)
	set_load(_laden, _aside, _drag)
	set_look(_look, _eyes)
	for i in 2:
		set_hand(i, _hold[i], _hand[i], _elbow[i], _open[i], _with_head[i])
		set_grip(i, _grip[i], _curl[i])
	set_right((8.0 + WAVE_ROCK * sin(_t * WAVE_RATE)) * _rock, fetch)
	if carries.is_empty():
		set_item(-1, PackedVector3Array(), Vector3.ZERO, 0.0, 0.0)
		return
	var on := PackedVector3Array()
	for name: String in (SHOULDERED if on_shoulder else CARRIES)[carries][0]:
		if not name.is_empty():
			on.append(POSES[name])
	set_item(_item_bones[carries], on, _item, _item_up, _item_round)


## Shifts his weight from leg to leg while he stands.
func _stand(delta: float) -> void:
	if on_leg != 0.0:
		_prop_leg = 1 if on_leg > 0.0 else 0
	_prop = lerpf(_prop, absf(on_leg), 1.0 - exp(-PROP_EASE * delta))
	_rest = move_toward(lerpf(_rest, float(leans), 1.0 - exp(-REST_EASE * delta)), float(leans), 0.1 * delta)
	_stance_left -= delta
	if on_leg != 0.0:
		_lean_to = on_leg
	elif leans:
		_lean_to = 0.0
	elif mood not in [Mood.REST, Mood.LISTEN, Mood.SPEAK]:
		_lean_to = 0.0
	elif _stance_left <= 0.0:
		_lean_to = [-1.0, 1.0, 0.0][_rng.randi() % 3]
		_stance_left = _rng.randf_range(STANCE_LASTS[0], STANCE_LASTS[1])
	_stance = lerpf(_stance, _lean_to, 1.0 - exp(-(2.5 if mood != Mood.NONE else 9.0) * delta))


## Turns his eyes, then his head, to `gaze`, or about him.
func _look_about(delta: float) -> void:
	var to := _looks_to(delta)
	var least := -HEAD_MOST
	var most := HEAD_MOST
	for i in 2:
		var on := float(_pose[i] in ON_HEAD and carries.is_empty() and not bushy)
		var away := lerpf(HEAD_MOST.x, HEAD_AWAY, maxf(on, _with_head[i] * _hold[i]))
		if i == 0:
			least.x = -away
		else:
			most.x = away
	var turned := _glide(_look, _look_speed, to.clamp(least, most), HEAD_GLIDE, delta)
	_look = turned[0]
	_look_speed = turned[1]
	_eyes = _eyes.lerp((to - _look).clamp(-EYES_MOST, EYES_MOST), 1.0 - exp(-EYES_EASE * delta))


## Where he would look: how far to his right, and up (degrees).
func _looks_to(delta: float) -> Vector2:
	_glance_left -= delta
	if _glance_left <= 0.0 and looks_out:
		_glance = Vector2(_rng.randf_range(-HORIZON[0].x, HORIZON[0].x), _rng.randf_range(HORIZON[0].y, HORIZON[1].y))
		_glance_left = _rng.randf_range(HORIZON_LASTS[0], HORIZON_LASTS[1])
	elif _glance_left <= 0.0:
		_glance = Vector2(_rng.randf_range(-50.0, 50.0), _rng.randf_range(-14.0, 10.0)) if _rng.randf() < 0.65 else Vector2.ZERO
		_glance_left = _rng.randf_range(GLANCE_LASTS[0], GLANCE_LASTS[1])
	var to := Vector2.ZERO
	if gaze.is_finite() or mood in [Mood.REST, Mood.SPEAK, Mood.LISTEN]:
		var skel := get_skeleton()
		if gaze.is_finite() and skel != null:
			var way := skel.global_transform.affine_inverse() * gaze - skel.get_bone_global_rest(_head).origin
			to = Vector2(rad_to_deg(atan2(way.z, way.x)), rad_to_deg(atan2(way.y, Vector2(way.x, way.z).length())))
		elif mood == Mood.REST:
			to = _glance
	var most := HEAD_MOST + EYES_MOST
	return to.clamp(-most, most)


## The gesture, by the other hand if this one would touch his face from the side he looks away from.
func _near_hand(pose: Array) -> Array:
	var side := _looks_to(0.0).x
	if side < -HEAD_AWAY and pose[0] in ON_HEAD or side > HEAD_AWAY and pose[1] in ON_HEAD:
		return [pose[1], pose[0]]
	return pose


## Draws the next gesture of the mood.
func _next() -> void:
	match mood:
		Mood.SPEAK:
			_pose = WORDS[_rng.randi() % WORDS.size()]
			_left = _rng.randf_range(1.1, 2.2)
			_said = ["happy", "happy", "calm", "surprised"][_rng.randi() % 4]
		Mood.LISTEN:
			_pose = HEARD[_rng.randi() % HEARD.size()]
			_left = _rng.randf_range(3.0, 6.0)
			_said = ["happy", "happy", "calm", "surprised"][_rng.randi() % 4]
		Mood.TIRED:
			_weary = ["yawn", "eye"][_rng.randi() % 2] if _weary.is_empty() else ""
			_pose = [_weary, ""]
			_left = WEARY_LASTS if not _weary.is_empty() else _rng.randf_range(WEARY_EVERY[0], WEARY_EVERY[1])
		Mood.REST:
			var idles := LOOKOUTS if looks_out else IDLES
			var idle: Array = idles[_rng.randi() % idles.size()]
			_pose = idle[0]
			_left = _rng.randf_range(idle[1], idle[2])
			if on_leg != 0.0 or leans:
				_left = _rng.randf_range(4.0, 9.0)
		_:
			_pose = ["", ""]
			_left = 1.0
	if leans and mood in REST_HANDS:
		_pose = REST_HANDS[mood][_rng.randi() % REST_HANDS[mood].size()]
	_pose = _near_hand(_pose)
	if on_leg != 0.0 and mood in PROP_HANDS:
		_pose = ["hip", "hip"]
		_pose[1 if on_leg > 0.0 else 0] = PROP_HANDS[mood][_rng.randi() % PROP_HANDS[mood].size()]


## How far what he carries is on its way from where it lay to his hands' place, 0 to 1.
func held() -> float:
	return smoothstep(0.0, 1.0, _hold[0])


## Axes along `ahead`, `side` squared to it, and across both.
static func _frame(ahead: Vector3, side: Vector3) -> Basis:
	var y := ahead.normalized()
	var x := (side - y * side.dot(y)).normalized()
	return Basis(x, y, x.cross(y))


## `x` on its way to `to` for `delta` seconds: [where, how fast]. It starts and stops slowly, without passing it (`rate`
## per second; critically damped).
static func _glide(x: Variant, speed: Variant, to: Variant, rate: float, delta: float) -> Array:
	var off: Variant = x - to
	var pull: Variant = (speed + off * rate) * delta
	var fade := exp(-rate * delta)
	return [to + (off + pull) * fade, (speed - pull * rate) * fade]


func over() -> float:
	return _over
