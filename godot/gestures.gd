extends SkeletonModifier3D
## What a dwarf's body says over whatever clip plays (README "Gestures"): arms that go with his
## words when he chats and a head that nods when he listens, a wave, a hand up or a nod to greet (greetings.gd), the bent back and the yawn of a tired
## one, and, with nothing to do, his weight on one leg or the
## other, a hand in his beard, a stretch, his eyes on who goes by; and how he holds what he carries. Made of a few poses, not clips: each hand has a point to reach
## (a two-bone solve from the shoulder) and the back and head a bend, all eased, so any of them
## goes over standing or walking and one passes into the next. Runs before the feet (dwarf_view.gd), which tells it what he does; the face follows (creator/face_layer.gd).
## It moves with game time (`advance`): a pause holds it.

## What he does, as `mood` takes it.
const FootPlacement := preload("res://foot_placement.gd")

enum Mood { NONE, SPEAK, LISTEN, TIRED, EAT, REST }

## Hand points, for the right hand (the left's are mirrored), in the skeleton's axes: X ahead, Y up,
## Z to his right, model units (he is 0.95 tall), from the middle of the chest (CHEST).
const REST_HAND := Vector3(0.20, -0.13, 0.11)
const POSES := {
	"open": Vector3(0.21, -0.07, 0.235), "wide": Vector3(0.15, -0.01, 0.31), "point": Vector3(0.27, 0.01, 0.20),
	"raise": Vector3(0.13, 0.17, 0.27), "belt": Vector3(0.165, -0.17, 0.205), "hip": Vector3(-0.005, -0.145, 0.235),
	"eye": Vector3(0.215, 0.188, 0.156), "yawn": Vector3(0.285, 0.074, 0.052),
	"shield": Vector3(0.28, 0.20, 0.17), "wave": Vector3(0.15, 0.20, 0.31), "beard": Vector3(0.205, 0.035, 0.153), "stretch": Vector3(0.0, 0.24, 0.36),
	"hug": Vector3(0.165, -0.100, 0.145), "log": Vector3(0.137, 0.054, 0.332), "shoulder": Vector3(0.085, 0.085, 0.285),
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
## Just taken, it is where his hands are, on their way up from his sides, this much farther out, clear of his hips.
const TAKEN_OUT := 0.06
## The bones the items hang on (dwarf_view.gd `hold_on`), put there by `_place_item`.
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
## far was held out stiff as a stick. The hand stops short instead. What touches or holds something may stretch: OPEN_HOLD.
const OPEN := 122.0
const OPENS := {"belt": 138.0, "knee": 145.0, "hang": 160.0, "raise": 112.0, "wave": 118.0, "stretch": 150.0, "shield": 132.0, "hip": 130.0}
const OPEN_HOLD := 169.0
const HOLDS := ["hug", "log", "shoulder", "hat", "eye", "yawn", "beard", "visor"]
## His head stands this far back of where the clips have it (model units), over his shoulders: it hung ahead of them.
const HEAD_BACK := 0.03
## A whole curl turns each joint of a finger, and of the thumb, by this (degrees).
const CURL := 75.0
const CURL_THUMB := 28.0
## A fist on his way: how far the thumb's root turns before the palm, and its two other joints over the fingers.
const FIST_THUMB := [38.0, 42.0]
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
## His weight on one leg: how far his hips go over it (model units) and down, how much they tilt, the free
## side lower, and how much the chest leans back over them (degrees). Kept STANCE_LASTS seconds.
const STANCE_SHIFT := 0.034
const STANCE_DROP := 0.010
const STANCE_TILT := 6.0
const STANCE_CHEST := 9.0
## A foot up on something (`on_leg`): the other leg straight, its hip this far from over its ankle (ahead of it and
## out from it, model units), and his body leaning over the knee that is up (his back and head, degrees, as STOOP).
const PROP_OVER := Vector2(0.02, 0.03)
const PROP_LEAN := Vector2(3.0, -2.0)
## His pelvis tucked under him (degrees): a thigh up, his seat stuck out behind.
const PROP_TUCK := 10.0
## What the hand over that knee does then, by mood; the other stays on his hip.
const PROP_HANDS := {Mood.REST: ["knee", "knee", "beard"], Mood.LISTEN: ["knee", "knee", "beard"],
	Mood.SPEAK: ["open", "open", "wide", "knee"]}
const PROP_EASE := 4.0
## His back on a wall or a tree (`leans`): how far he leans back (degrees), his waist and his neck coming back up, how much
## lower his hips are, and at which rate he goes to it (a second).
const REST_BACK := 17.0
const REST_WAIST := 4.0
const REST_NECK := 15.0
const REST_SINK := 0.028
const REST_EASE := 3.2
## Where his feet are then (their ankles, model units: ahead, up, to the side of the leg that bears him), how far they turn to
## that side and their toes point down (degrees): the leg that bears him, then the other one, crossed over it
## or out ahead. (A sole on the wall behind: his legs are too short, he seemed to kneel.)
const REST_FEET := [
	[[Vector3(0.10, 0.043, 0.055), 12.0, 0.0], [Vector3(0.13, 0.060, 0.030), 38.0, 8.0]],
	[[Vector3(0.10, 0.043, 0.070), 14.0, 0.0], [Vector3(0.17, 0.043, -0.075), -16.0, 0.0]]]
## That foot goes there over the floor, by this much.
const REST_OVER := 0.035
## What his hands do then, [right, left].
const REST_HANDS := {Mood.REST: [["belt", "belt"], ["belt", "belt"], ["hip", "belt"], ["beard", "belt"]],
	Mood.LISTEN: [["belt", "belt"], ["hip", "belt"], ["belt", "hip"], ["beard", "belt"]],
	Mood.SPEAK: [["open", "belt"], ["belt", "open"], ["open", "open"], ["belt", "point"]]}
## An elbow is a hinge: how far round the upper arm the forearm bends in the clips, from the rest pose's way (degrees, the
## right arm's; the left's are mirrored). Beyond, the upper arm turns in its shoulder; not when it is nearly straight.
const HINGE := Vector2(-48.0, 12.0)
const HINGE_BENT := Vector2(8.0, 30.0)
## The most a hand bends from its forearm, and turns about it (degrees).
const WRIST_BENDS := 60.0
const WRIST_TURNS := 95.0
const STANCE_LASTS := [5.0, 12.0]
const LEGS := [["R_Thigh", "R_Calf", "R_Foot"], ["L_Thigh", "L_Calf", "L_Foot"]]
## Where he looks, in degrees to his right and up: as far as his head turns, then his eyes; each eased at
## its rate (HEAD_GLIDE, EYES_EASE), the eyes first. Looking about, he holds a direction GLANCE_LASTS seconds.
const HEAD_MOST := Vector2(52.0, 20.0)
const EYES_MOST := Vector2(20.0, 10.0)
const EYES_EASE := 14.0
const GLANCE_LASTS := [1.5, 4.5]
## Walking tired, he drags his feet: a foot off the ground rises DRAG_LOW less (of 1), flatter as much, his
## knees stay bent (DRAG_SINK, model units) and he sways over the planted foot (model units, degrees).
const DRAG_LOW := 0.6
const DRAG_SINK := 0.014
const DRAG_SWAY := 0.016
const DRAG_ROLL := 5.0
## His back bent, his arms hang from it, down and a little ahead: they turn back by this much of its bend.
const HANG := 1.35
## Under a load of 1 on his right shoulder: bent ahead, his head up again, leaning away from it (degrees),
## his hips under it and low on bent knees (model units). In his arms: leaning back from it.
const LOAD_BEND := 9.0
const LOAD_BACK := -3.0
const LOAD_TILT := 10.0
const LOAD_SHIFT := 0.022
const LOAD_SINK := 0.026
## How high the walk lifts an ankle, about (model units): then all his weight is on the other foot.
const STEP_HEIGHT := 0.06
const CHEST := "Spine02"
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
## His head goes down as far as HEAD_DOWN with his back, then only by the rest of it less HEAD_KEEPS: his face
## stays in sight (degrees).
const HEAD_DOWN := 24.0
const HEAD_KEEPS := 0.65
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
const FINGERS := ["Thumb", "Index", "Mid", "Ring", "Pinky"]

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
var _tool := -1
## For a block over him he strikes higher: his arms go up by this much (degrees) as the pickaxe lands, and by less the further back it is, its
## handle `x` to `y` degrees from the way he faces. He looks up at it,
## bends back and stretches (metres in his own size), `x` as he draws it back, `y` as it lands.
const OVER_ARMS := Vector2(74.0, 6.0)
const OVER_SWING := Vector2(33.0, 145.0)
const OVER_LOOK := Vector2(25.0, 45.0)
const OVER_BACK := Vector2(6.0, 24.0)
const OVER_REACH := Vector3(0.05, 0.13, 0.0)
const OVER_EASE := 9.0
## He goes past one who sleeps.
var sneaks := false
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
## His back is on something, and how he stands then: which of REST_FEET, and the leg that bears him (1 right, -1 left).
var leans := false:
	set(value):
		if value != leans:
			_left = 0.0
			if value:
				_rest_feet = _rng.randi() % REST_FEET.size()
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
## Where his waist, head, hands and feet are, in his skeleton, once posed: his shadow (dwarf_view.gd `figure`).
var figure := PackedVector3Array()
var _greeting := ""  # the greeting to come, in _greet_in seconds
var _greet_in := 0.0
var _rock := 0.0  # how much his right hand rocks, for a wave
var _grip := [Quaternion.IDENTITY, Quaternion.IDENTITY]  # each hand's way (HANDS), eased, as for the right
var _curl := [Vector2.ZERO, Vector2.ZERO]  # and its fingers' curl, its index's
var _closed := 0.0  # how far his fingers close on his way
var _hand := [REST_HAND, REST_HAND]  # eased points, each arm
var _hand_speed := [Vector3.ZERO, Vector3.ZERO]
var _elbow := [ELBOW, ELBOW]
var _open := [OPEN_HOLD, OPEN_HOLD]  # how far each elbow may open now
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
var _legs := []
var _hip := -1
var _prop := 0.0  # how far he stands on one leg, the other foot up
var _prop_leg := 0
var _rest := 0.0  # how far his back is on it
var _rest_feet := 0
var _rest_leg := 1.0
var _neck := -1
var _eyeballs := []
var _arms := []
var _chest := -1
var _back := []
var _head := -1
var _item_bones := {}  # ITEM_BONES' indices, by the same kinds
var _fingers := [[], []]  # each hand's, three joints per finger, FINGERS' order
var _upper_twists := []  # each upper arm's
var _twists := []  # each forearm's twist bones
var _knuckles := []  # each hand's middle finger's root, index's, little finger's


func _init(who: int) -> void:
	_rng.seed = hash(["gestures", who])
	_t = _rng.randf_range(0.0, 10.0)


func _ready() -> void:
	var skel := get_skeleton()
	for arm in ARMS:
		_arms.append(arm.map(func(b): return skel.find_bone(b)))
	_chest = skel.find_bone(CHEST)
	_back = [skel.find_bone("Waist"), skel.find_bone("Spine01")]
	_head = skel.find_bone("Head")
	_tool = skel.find_bone("R_Tool")
	for kind: String in ITEM_BONES:
		_item_bones[kind] = skel.find_bone(ITEM_BONES[kind])
	_legs = LEGS.map(func(leg): return leg.map(func(b): return skel.find_bone(b)))
	_hip = skel.find_bone("Hip")
	_neck = skel.find_bone("NeckTwist01")
	_eyeballs = [skel.find_bone("R_Eyeball"), skel.find_bone("L_Eyeball")].filter(func(b): return b >= 0)
	for i in 2:
		var side: String = ["R_", "L_"][i]
		for finger in FINGERS:
			for k in ["1", "2", "3"]:
				_fingers[i].append(skel.find_bone(side + finger + k))
		_upper_twists.append(["UpperarmTwist01", "UpperarmTwist02"].map(func(b): return skel.find_bone(side + b)))
		_twists.append(["ForearmTwist01", "ForearmTwist02"].map(func(b): return skel.find_bone(side + b)))
		_knuckles.append(["Mid1", "Index1", "Pinky1"].map(func(b): return skel.find_bone(side + b)))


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


## At once as he would be in a while: he was not shown before. A greeting is still to be seen.
func settle() -> void:
	var left := _left
	var greets := [_wave, _nod, _greeting, _greet_in, _dazzled]
	for k in 20:
		_left = 1.0
		advance(0.1)
	_left = left
	_wave = greets[0]
	_nod = greets[1]
	_greeting = greets[2]
	_greet_in = greets[3]
	_dazzled = greets[4]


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


func _process_modification() -> void:
	var skel := get_skeleton()
	if skel == null or _head < 0:
		return
	if not curled:
		for part in [[_neck, 0.4], [_head, 0.6]]:
			var pose := skel.get_bone_global_pose(part[0])
			pose.origin.x -= HEAD_BACK * part[1]
			skel.set_bone_global_pose(part[0], pose)
	if _closed > 0.01:  # on his way
		for i in 2:
			_curl_fingers(skel, i, Vector2(_closed, _closed), 1.0)
			_fold_thumb(skel, i, _closed)
	if absf(_stance) > 0.01 or _prop > 0.01:
		_shift_weight(skel)
	if _rest > 0.001:
		_lean_back(skel)
	if maxf(_laden, _drag) > 0.01:
		_tread(skel)
	var bend := _bend + STOOP * stoop + PROP_LEAN * _prop
	if rise > 0.0:
		bend.y -= RISE_HEAD * stoop
	if bend.length() > 0.05:
		for b in _back:
			_lean(skel, b, Vector3(0, 0, -1), bend.x / _back.size())
		for arm in _arms:
			_lean(skel, arm[0], Vector3(0, 0, -1), -HANG * maxf(bend.x, 0.0))
		_lean(skel, _head, Vector3(0, 0, -1), bend.y)
	if _over > 0.01 and _tool >= 0:
		_strike_over(skel)
	if not curled:
		var ahead := (skel.get_bone_global_pose(_head).basis * skel.get_bone_global_rest(_head).basis.inverse()) * Vector3.RIGHT
		var down := rad_to_deg(atan2(-ahead.y, Vector2(ahead.x, ahead.z).length()))
		if down > HEAD_DOWN:
			_lean(skel, _head, Vector3(0, 0, -1), -HEAD_KEEPS * (down - HEAD_DOWN))
	if _nod > 0.0:
		_lean(skel, _head, Vector3(0, 0, -1), NOD * sin(PI * _nod / NOD_LASTS))
	if _flinch > 0.0:
		var much := smoothstep(0.0, 1.0, _flinch)
		_lean(skel, _head, Vector3(0, 0, -1), FLINCH.x * much)
		_lean(skel, _head, Vector3.UP, FLINCH.y * much)
	if absf(_turn) > 0.05:
		_lean(skel, _head, Vector3(1, 0, 0), _turn)
	if _look.length() > 0.05 or _eyes.length() > 0.05:
		_lean(skel, _chest, Vector3.UP, -_look.x * 0.2)  # the shoulders go a little too
		for part in [[_neck, 0.25], [_head, 0.55]]:
			_lean(skel, part[0], Vector3.UP, -_look.x * part[1])
			_lean(skel, part[0], Vector3(0, 0, 1).rotated(Vector3.UP, deg_to_rad(-_look.x * part[1])), _look.y * part[1])
		for eye in _eyeballs:
			_lean(skel, eye, Vector3.UP, -_eyes.x)
			_lean(skel, eye, Vector3(0, 0, 1).rotated(Vector3.UP, deg_to_rad(-_look.x)), _eyes.y)
	var chest := skel.get_bone_global_pose(_chest) * skel.get_bone_global_rest(_chest).affine_inverse()
	var head := skel.get_bone_global_pose(_head) * skel.get_bone_global_rest(_head).affine_inverse()
	for i in 2:
		if _hold[i] > 0.0:
			_reach(skel, i, chest, head)
			_hold_hand(skel, i)
	if not carries.is_empty():
		_place_item(skel, chest)
	figure = PackedVector3Array([_back[0], _head, _arms[0][2], _arms[1][2], _legs[0][2], _legs[1][2]].map(
		func(b): return skel.get_bone_global_pose(b).origin))


## How far what he carries is on its way from where it lay to his hands' place, 0 to 1.
func held() -> float:
	return smoothstep(0.0, 1.0, _hold[0])


## What he carries goes with his chest, level.
func _place_item(skel: Skeleton3D, chest: Transform3D) -> void:
	var at := chest * (skel.get_bone_global_rest(_chest).origin + _item)
	var yet := 1.0 - smoothstep(0.75, 1.0, _hold[0])
	if yet > 0.0:
		var by: Array = (SHOULDERED if on_shoulder else CARRIES)[carries][0]
		var hands := 1 if by[1] == "" else 2
		for i in hands:
			var side := 1.0 if i == 0 else -1.0
			var to: Vector3 = chest * (skel.get_bone_global_rest(_chest).origin + (POSES[by[i]] as Vector3) * Vector3(1, 1, side))
			at += yet * (skel.get_bone_global_pose(_arms[i][2]).origin - to) / hands
		if hands == 1:
			at.z += TAKEN_OUT * yet
	var raised := Basis(Vector3(0, 0, 1), deg_to_rad(_item_up)) * Basis(Vector3.UP, deg_to_rad(_item_round))
	skel.set_bone_global_pose(_item_bones[carries], Transform3D(raised, at))


## His hips over one leg, the free side lower, the chest back over them; his feet stay where they are.
func _shift_weight(skel: Skeleton3D) -> void:
	var feet := _legs.map(func(leg): return skel.get_bone_global_pose(leg[2]))
	var hip := skel.get_bone_global_pose(_hip)
	hip.origin += Vector3(0.0, -STANCE_DROP * absf(_stance), STANCE_SHIFT * _stance)
	skel.set_bone_global_pose(_hip, hip)
	var lean := _stance * (1.0 - _prop)
	_lean(skel, _hip, Vector3(1, 0, 0), -STANCE_TILT * lean)
	_lean(skel, _chest, Vector3(1, 0, 0), STANCE_CHEST * lean)
	_lean(skel, _head, Vector3(1, 0, 0), -(STANCE_CHEST - STANCE_TILT) * lean)
	if _prop > 0.01:
		_lean(skel, _hip, Vector3(0, 0, -1), -PROP_TUCK * _prop)
		_lean(skel, _back[0], Vector3(0, 0, -1), PROP_TUCK * _prop)
		var leg: Array = _legs[_prop_leg]
		var joints := leg.map(func(b): return skel.get_bone_global_pose(b).origin)
		var long: float = 0.997 * (joints[0].distance_to(joints[1]) + joints[1].distance_to(joints[2]))
		var over := Vector3(PROP_OVER.x, 0.0, PROP_OVER.y * (1.0 if _prop_leg == 1 else -1.0))
		over.y = sqrt(long * long - over.length_squared())
		hip = skel.get_bone_global_pose(_hip)
		hip.origin += _prop * (feet[_prop_leg].origin + over - joints[0])
		skel.set_bone_global_pose(_hip, hip)
	for i in 2:
		FootPlacement.solve(skel, _legs[i][0], _legs[i][1], _legs[i][2], feet[i].origin)
		var foot := skel.get_bone_global_pose(_legs[i][2])
		foot.basis = feet[i].basis
		skel.set_bone_global_pose(_legs[i][2], foot)


## His back on a wall or a tree: he leans back over his feet, which come out ahead.
func _lean_back(skel: Skeleton3D) -> void:
	var much := smoothstep(0.0, 1.0, _rest)
	var feet := _legs.map(func(leg): return skel.get_bone_global_pose(leg[2]))
	var hip := skel.get_bone_global_pose(_hip)
	var at := skel.get_bone_global_rest(_hip).origin - Vector3(0.0, REST_SINK, 0.0)
	hip.origin = hip.origin.lerp(at, much)
	skel.set_bone_global_pose(_hip, hip)
	for part in [[_hip, -REST_BACK], [_back[0], REST_WAIST], [_neck, REST_NECK]]:
		_lean(skel, part[0], Vector3(0, 0, -1), part[1] * much)
	for i in 2:  # right, left
		var bears := (i == 0) == (_rest_leg > 0.0)
		var spec: Array = REST_FEET[_rest_feet][0 if bears else 1]
		var to: Vector3 = spec[0] * Vector3(1.0, 1.0, _rest_leg)
		var way := Basis(Vector3.UP, deg_to_rad(-spec[1] * _rest_leg)) * Basis(Vector3(0, 0, -1), deg_to_rad(spec[2]))
		var rest := skel.get_bone_global_rest(_legs[i][2])
		var foot: Transform3D = feet[i]
		foot.origin = foot.origin.lerp(to, much) + Vector3.UP * REST_OVER * sin(PI * much)
		var turned := Quaternion((way * rest.basis).orthonormalized())
		foot.basis = Basis(Quaternion(foot.basis.orthonormalized()).slerp(turned, much)).scaled_local(foot.basis.get_scale())
		FootPlacement.solve(skel, _legs[i][0], _legs[i][1], _legs[i][2], foot.origin)
		foot.origin = skel.get_bone_global_pose(_legs[i][2]).origin
		skel.set_bone_global_pose(_legs[i][2], foot)


## The heavy step, tired or laden, over the clip's: hips low, swaying to the planted foot or set under the
## load, the lifted foot low and flat. A planted foot stays where the clip has it, so it does not slide.
func _tread(skel: Skeleton3D) -> void:
	var feet := _legs.map(func(leg): return skel.get_bone_global_pose(leg[2]))
	var up := [0.0, 0.0]
	for i in 2:
		up[i] = maxf(feet[i].origin.y - skel.get_bone_global_rest(_legs[i][2]).origin.y, 0.0)
	var over := clampf((up[1] - up[0]) / STEP_HEIGHT, -1.0, 1.0) * _drag  # 1: all on the right foot
	var hip := skel.get_bone_global_pose(_hip)
	hip.origin += Vector3(0.0, -DRAG_SINK * _drag - LOAD_SINK * _laden, DRAG_SWAY * over + LOAD_SHIFT * _laden * _aside)
	skel.set_bone_global_pose(_hip, hip)
	var roll := DRAG_ROLL * over - LOAD_TILT * _laden * _aside
	_lean(skel, _chest, Vector3(1, 0, 0), roll)
	_lean(skel, _head, Vector3(1, 0, 0), -0.7 * roll)
	for i in 2:
		var foot: Transform3D = feet[i]
		var low := DRAG_LOW * _drag * smoothstep(0.0, 0.2 * STEP_HEIGHT, up[i])
		foot.origin.y -= low * up[i]
		var flat := skel.get_bone_global_rest(_legs[i][2]).basis.get_rotation_quaternion()
		foot.basis = Basis(foot.basis.get_rotation_quaternion().slerp(flat, low))
		FootPlacement.solve(skel, _legs[i][0], _legs[i][1], _legs[i][2], foot.origin)
		foot.origin = skel.get_bone_global_pose(_legs[i][2]).origin
		skel.set_bone_global_pose(_legs[i][2], foot)


## Turns hand `i` as its gesture holds it (HANDS), its fingers curled as much, `_hold` of the way; rocking
## when it waves. The forearm's twist bones take their share, as in the clips (build_dwarf.spread_twist).
func _hold_hand(skel: Skeleton3D, i: int) -> void:
	var on := smoothstep(0.0, 1.0, _hold[i])
	var hand: int = _arms[i][2]
	var rest := skel.get_bone_global_rest(hand)
	var at := func(bone: int) -> Vector3: return skel.get_bone_global_rest(bone).origin
	var across: Vector3 = at.call(_knuckles[i][1]) - at.call(_knuckles[i][2])  # to the thumb's side
	var from := _frame(at.call(_knuckles[i][0]) - rest.origin, across)
	var way := Basis(_grip[i])
	if i == 0 and _rock > 0.0:
		way = Basis(Vector3(1, 0, 0), deg_to_rad((8.0 + WAVE_ROCK * sin(_t * WAVE_RATE)) * _rock)) * way
	var mirror := Vector3(1, 1, 1 if i == 0 else -1)
	var to := _frame(way.y * mirror, way.x * mirror) * from.transposed() * rest.basis
	var pose := skel.get_bone_global_pose(hand)
	pose.basis = Basis(pose.basis.get_rotation_quaternion().slerp(to.get_rotation_quaternion(), on))
	skel.set_bone_global_pose(hand, pose)
	_keep_wrist(skel, i)
	_curl_fingers(skel, i, _curl[i], on)
	var along: Vector3 = (rest.origin - at.call(_arms[i][1])).normalized()
	var q := skel.get_bone_rest(hand).basis.get_rotation_quaternion().inverse() * skel.get_bone_pose_rotation(hand)
	var turn := wrapf(2.0 * atan2(Vector3(q.x, q.y, q.z).dot(rest.basis.inverse() * along), q.w), -PI, PI)
	for bone in _twists[i]:
		var own := (skel.get_bone_global_rest(bone).basis.inverse() * along).normalized()
		skel.set_bone_pose_rotation(bone, skel.get_bone_rest(bone).basis.get_rotation_quaternion() * Quaternion(own, turn / 3.0))


## Brings hand `i` back to what a wrist can do.
func _keep_wrist(skel: Skeleton3D, i: int) -> void:
	var hand: int = _arms[i][2]
	var fore := FootPlacement.turned_from_rest(skel, _arms[i][1])
	var q := fore.inverse() * FootPlacement.turned_from_rest(skel, hand)
	var axis := (skel.get_bone_global_rest(hand).origin - skel.get_bone_global_rest(_arms[i][1]).origin).normalized()
	var turn := wrapf(2.0 * atan2(Vector3(q.x, q.y, q.z).dot(axis), q.w), -PI, PI)
	var bend := q * Quaternion(axis, turn).inverse()
	var angle := Quaternion.IDENTITY.angle_to(bend)
	var least := minf(1.0, deg_to_rad(WRIST_BENDS) / maxf(angle, 0.001))
	var most := deg_to_rad(WRIST_TURNS)
	if least == 1.0 and absf(turn) <= most:
		return
	var kept := fore * Quaternion.IDENTITY.slerp(bend, least) * Quaternion(axis, clampf(turn, -most, most))
	var pose := skel.get_bone_global_pose(hand)
	pose.basis = Basis(kept) * skel.get_bone_global_rest(hand).basis
	skel.set_bone_global_pose(hand, pose)


## Curls hand `i`'s fingers by `curl` (x, its index by y; 0 flat, 1 a fist), `on` of the way.
func _curl_fingers(skel: Skeleton3D, i: int, curl: Vector2, on: float) -> void:
	var across: Vector3 = skel.get_bone_global_rest(_knuckles[i][1]).origin - skel.get_bone_global_rest(_knuckles[i][2]).origin
	for k in _fingers[i].size():
		var bone: int = _fingers[i][k]
		var angle := deg_to_rad(CURL_THUMB if k < 3 else CURL) * (curl.y if k / 3 == 1 else curl.x) * (1.0 if i == 0 else -1.0)
		var own := (skel.get_bone_global_rest(bone).basis.inverse() * across).normalized()
		var bent := skel.get_bone_rest(bone).basis.get_rotation_quaternion() * Quaternion(own, angle)
		skel.set_bone_pose_rotation(bone, skel.get_bone_pose_rotation(bone).slerp(bent, on))


## Lays hand `i`'s thumb over its closed fingers, `on` of the way.
func _fold_thumb(skel: Skeleton3D, i: int, on: float) -> void:
	var at := func(bone: int) -> Vector3: return skel.get_bone_global_rest(bone).origin
	var ahead: Vector3 = (at.call(_knuckles[i][0]) - at.call(_arms[i][2])).normalized()
	var across: Vector3 = at.call(_knuckles[i][1]) - at.call(_knuckles[i][2])
	across = (across - ahead * across.dot(ahead)).normalized()
	var palm := across.cross(ahead) * (1.0 if i == 0 else -1.0)
	for k in 3:
		var bone: int = _fingers[i][k]
		var axis := across.cross(palm) if k == 0 else ahead.cross(-across)
		var own := (skel.get_bone_global_rest(bone).basis.inverse() * axis).normalized()
		var folded := skel.get_bone_rest(bone).basis.get_rotation_quaternion() * Quaternion(own, deg_to_rad(FIST_THUMB[mini(k, 1)]))
		skel.set_bone_pose_rotation(bone, skel.get_bone_pose_rotation(bone).slerp(folded, on))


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


## Turns `bone`, with all it carries, by `degrees` about `axis` (the skeleton's).
func _lean(skel: Skeleton3D, bone: int, axis: Vector3, degrees: float) -> void:
	var pose := skel.get_bone_global_pose(bone)
	pose.basis = Basis(axis, deg_to_rad(degrees)) * pose.basis
	skel.set_bone_global_pose(bone, pose)


func over() -> float:
	return _over


## The swing of the pickaxe taken up to a block over him: both arms about his shoulders, then stretched as it lands, the left hand back on the
## handle where it was.
func _strike_over(skel: Skeleton3D) -> void:
	var up := Vector3(0, 0, 1)
	var handle := skel.get_bone_global_pose(_tool).basis.y
	var at := rad_to_deg(atan2(handle.y, handle.x))
	var lands := 1.0 - clampf(inverse_lerp(OVER_SWING.x, OVER_SWING.y, at), 0.0, 1.0)
	var on := skel.get_bone_global_pose(_tool).affine_inverse() * skel.get_bone_global_pose(_arms[1][2])
	for b in _back:
		_lean(skel, b, up, lerpf(OVER_BACK.x, OVER_BACK.y, lands) * _over / _back.size())
	_lean(skel, _head, up, lerpf(OVER_LOOK.x, OVER_LOOK.y, lands) * _over)
	for arm in _arms:
		_lean(skel, arm[0], up, lerpf(OVER_ARMS.y, OVER_ARMS.x, lands) * _over)
	var right := skel.get_bone_global_pose(_arms[0][2])
	right.origin += OVER_REACH * lands * _over
	_put_hand(skel, _arms[0], right)
	_put_hand(skel, _arms[1], skel.get_bone_global_pose(_tool) * on)


## The hand of arm `ids` where `to` has it, turned as it is there, as near as the arm is long.
func _put_hand(skel: Skeleton3D, ids: Array, to: Transform3D) -> void:
	_bend_to(skel, ids, to.origin)
	to.origin = skel.get_bone_global_pose(ids[2]).origin
	skel.set_bone_global_pose(ids[2], to)


## Arm `ids` (shoulder, elbow, hand) reaches `to`, its elbow on the side it is on.
func _bend_to(skel: Skeleton3D, ids: Array, to: Vector3) -> void:
	var p: Array = ids.map(func(b: int) -> Vector3: return skel.get_bone_global_pose(b).origin)
	var upper: float = p[0].distance_to(p[1])
	var lower: float = p[1].distance_to(p[2])
	var way: Vector3 = to - p[0]
	var far := clampf(way.length(), absf(upper - lower) + 0.001, upper + lower - 0.001)
	way = way.normalized()
	var out: Vector3 = (p[1] - p[0]).slide(way).normalized()
	var along := (upper * upper - lower * lower + far * far) / (2.0 * far)
	var elbow: Vector3 = p[0] + way * along + out * sqrt(maxf(upper * upper - along * along, 0.0))
	for turn in [[ids[0], ids[1], elbow], [ids[1], ids[2], p[0] + way * far]]:
		var pose := skel.get_bone_global_pose(turn[0])
		var from := (skel.get_bone_global_pose(turn[1]).origin - pose.origin).normalized()
		var goal: Vector3 = (turn[2] - pose.origin).normalized()
		pose.basis = Basis(Quaternion(from, goal)) * pose.basis
		skel.set_bone_global_pose(turn[0], pose)


## Brings hand `i` to its point, `_hold` of the way: the elbow out and down.
func _reach(skel: Skeleton3D, i: int, chest: Transform3D, head: Transform3D) -> void:
	var side := 1.0 if i == 0 else -1.0
	var ids: Array = _arms[i]
	var shoulder := skel.get_bone_global_pose(ids[0]).origin
	var elbow := skel.get_bone_global_pose(ids[1]).origin
	var hand := skel.get_bone_global_pose(ids[2]).origin
	var point: Vector3 = _hand[i]
	var at := skel.get_bone_global_rest(_chest).origin + Vector3(point.x, point.y, point.z * side)
	var goal := (chest * at).lerp(head * at, _with_head[i])
	if i == 0 and fetch.is_finite():
		goal = skel.global_transform.affine_inverse() * fetch
	goal = hand.lerp(goal, smoothstep(0.0, 1.0, _hold[i]))
	var upper := shoulder.distance_to(elbow)
	var fore := elbow.distance_to(hand)
	var way := goal - shoulder
	var most := lerpf(OPEN_HOLD, _open[i], smoothstep(0.0, 1.0, _hold[i]))
	var far := clampf(way.length(), absf(upper - fore) + 0.001,
		sqrt(upper * upper + fore * fore - 2.0 * upper * fore * cos(deg_to_rad(most))))
	var along := way.normalized()
	# Where the elbow is now, passing to where the gesture has it.
	var bent: Vector3 = _elbow[i]
	var pole := (elbow - shoulder).lerp(Vector3(bent.x, bent.y, bent.z * side) * upper, _hold[i])
	pole = (pole - along * pole.dot(along)).normalized()
	var ahead := (upper * upper - fore * fore + far * far) / (2.0 * far)
	var joint := shoulder + along * ahead + pole * sqrt(maxf(upper * upper - ahead * ahead, 0.0))
	_aim(skel, ids[0], elbow - shoulder, joint - shoulder)
	elbow = skel.get_bone_global_pose(ids[1]).origin
	var to := shoulder + along * far - elbow
	var round_ := hinge_off(skel, ids, to, side)
	round_ -= clampf(round_, HINGE.x, HINGE.y)
	round_ *= smoothstep(HINGE_BENT.x, HINGE_BENT.y, rad_to_deg((elbow - shoulder).angle_to(to))) * smoothstep(0.0, 1.0, _hold[i])
	var turn := deg_to_rad(round_ * side)
	if absf(turn) > 0.001:
		var axis := (elbow - shoulder).normalized()
		var pose := skel.get_bone_global_pose(ids[0])
		pose.basis = Basis(axis, turn) * pose.basis
		skel.set_bone_global_pose(ids[0], pose)
		# The sleeve follows little by little from the shoulder.
		for k in 2:
			var twist := skel.get_bone_global_pose(_upper_twists[i][k])
			twist.basis = Basis(axis, turn * [-2.0, 1.0][k] / 3.0) * twist.basis
			skel.set_bone_global_pose(_upper_twists[i][k], twist)
	_aim(skel, ids[1], skel.get_bone_global_pose(ids[2]).origin - elbow, to)


## How far round the upper arm of `ids` (upper arm, forearm, hand) its forearm pointing `to` bends, from the rest pose's way
## (degrees; `side`: 1 the right arm, -1 the left, mirrored).
static func hinge_off(skel: Skeleton3D, ids: Array, to: Vector3, side: float) -> float:
	var at := ids.map(func(b): return skel.get_bone_global_rest(b).origin)
	var axis: Vector3 = (at[1] - at[0]).normalized()
	var rest: Vector3 = at[2] - at[1]
	var now := FootPlacement.turned_from_rest(skel, ids[0]).inverse() * to
	return side * rad_to_deg((rest - axis * rest.dot(axis)).signed_angle_to(now - axis * now.dot(axis), axis))


func _aim(skel: Skeleton3D, bone: int, from: Vector3, to: Vector3) -> void:
	var pose := skel.get_bone_global_pose(bone)
	pose.basis = Basis(Quaternion(from.normalized(), to.normalized())) * pose.basis
	skel.set_bone_global_pose(bone, pose)
