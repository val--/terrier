//! `Posture`: turns a dwarf's bones as his gestures have them, over whatever clip plays. gestures.gd, which extends it, chooses what
//! he does and eases it; each `advance` tells it here (`set_body`, `set_hand`, ...), and each frame's pose is bent by it: each hand has a
//! point to reach (a two-bone solve from the shoulder) and the back and head a bend. Runs before the feet.
//!
//! In the skeleton's axes: X ahead, Y up, Z to his right, in model units (he is 0.95 tall). Arms and legs are the right one, then the left.
//!
//! In Rust as every dwarf in sight goes through it each frame.

use godot::classes::{ISkeletonModifier3D, Skeleton3D, SkeletonModifier3D};
use godot::prelude::*;
use std::f32::consts::PI;

use crate::turns::{
    about, aim, arm, get, leg, orthonormal, rotation, slerp, smoothstep, turned_from_rest, unit,
};

const AHEAD: Vector3 = Vector3::new(0.0, 0.0, -1.0);
const BACK: Vector3 = Vector3::new(0.0, 0.0, 1.0);
/// A turn about it takes his head to his right shoulder, or what is on his right down.
const SIDE: Vector3 = Vector3::new(1.0, 0.0, 0.0);

/// Just taken, what he carries is where his hands are, on their way up from his sides, this much farther out, clear of his hips.
const TAKEN_OUT: f32 = 0.06;
/// His head stands this far back of where the clips have it, over his shoulders: it hung ahead of them.
const HEAD_BACK: f32 = 0.03;
/// A whole curl turns each joint of a finger, and of the thumb, by this (degrees).
const CURL: f32 = 75.0;
const CURL_THUMB: f32 = 28.0;
/// A fist on his way: how far the thumb's root turns before the palm, and its two other joints over the fingers.
const FIST_THUMB: [f32; 2] = [38.0, 42.0];
/// How far the elbow opens at most for what touches or holds something (degrees; `Posture::OPEN_HOLD`).
const OPEN_HOLD: f32 = 169.0;
/// His weight on one leg: how far his hips go over it and down, how much they tilt, the free
/// side lower, and how much the chest leans back over them (degrees).
const STANCE_SHIFT: f32 = 0.034;
const STANCE_DROP: f32 = 0.010;
const STANCE_TILT: f32 = 6.0;
const STANCE_CHEST: f32 = 9.0;
/// A foot up on something: the other leg straight, its hip this far from over its ankle (ahead of it and out from it).
const PROP_OVER: [f32; 2] = [0.02, 0.03];
/// His pelvis tucked under him (degrees): a thigh up, his seat stuck out behind.
const PROP_TUCK: f32 = 10.0;
/// His back on a wall or a tree: how far he leans back (degrees), his waist and his neck coming back up, and how much
/// lower his hips are.
const REST_BACK: f32 = 17.0;
const REST_WAIST: f32 = 4.0;
const REST_NECK: f32 = 15.0;
const REST_SINK: f32 = 0.028;
/// Where his feet are then (their ankles: ahead, up, to the side of the leg that bears him), how far they turn to
/// that side and their toes point down (degrees): the leg that bears him, then the other one, crossed over it
/// or out ahead. (A sole on the wall behind: his legs are too short, he seemed to kneel.)
const REST_FEET: [[(Vector3, f32, f32); 2]; 2] = [
    [
        (Vector3::new(0.10, 0.043, 0.055), 12.0, 0.0),
        (Vector3::new(0.13, 0.060, 0.030), 38.0, 8.0),
    ],
    [
        (Vector3::new(0.10, 0.043, 0.070), 14.0, 0.0),
        (Vector3::new(0.17, 0.043, -0.075), -16.0, 0.0),
    ],
];
/// That foot goes there over the floor, by this much.
const REST_OVER: f32 = 0.035;
/// An elbow is a hinge: how far round the upper arm the forearm bends in the clips, from the rest pose's way (degrees, the
/// right arm's; the left's are mirrored; `Posture::HINGE_LEAST`, `HINGE_MOST`). Beyond, the upper arm turns in its shoulder; not when it is nearly straight.
const HINGE: [f32; 2] = [-48.0, 12.0];
const HINGE_BENT: [f32; 2] = [8.0, 30.0];
// A class's constants are whole: these are told to the scripts so.
const _: () = assert!(
    HINGE[0] as i32 as f32 == HINGE[0]
        && HINGE[1] as i32 as f32 == HINGE[1]
        && OPEN_HOLD as i32 as f32 == OPEN_HOLD
);
/// The most a hand bends from its forearm, and turns about it (degrees).
const WRIST_BENDS: f32 = 60.0;
const WRIST_TURNS: f32 = 95.0;
/// Walking tired, he drags his feet: a foot off the ground rises DRAG_LOW less (of 1), flatter as much, his
/// knees stay bent (DRAG_SINK) and he sways over the planted foot (DRAG_SWAY, and degrees).
const DRAG_LOW: f32 = 0.6;
const DRAG_SINK: f32 = 0.014;
const DRAG_SWAY: f32 = 0.016;
const DRAG_ROLL: f32 = 5.0;
/// His back bent, his arms hang from it, down and a little ahead: they turn back by this much of its bend.
const HANG: f32 = 1.35;
/// Under a load of 1 on his right shoulder: leaning away from it (degrees), his hips under it and low on bent knees.
const LOAD_TILT: f32 = 10.0;
const LOAD_SHIFT: f32 = 0.022;
const LOAD_SINK: f32 = 0.026;
/// How high the walk lifts an ankle, about: then all his weight is on the other foot.
const STEP_HEIGHT: f32 = 0.06;
/// His head goes down as far as HEAD_DOWN with his back, then only by the rest of it less HEAD_KEEPS: his face
/// stays in sight (degrees).
const HEAD_DOWN: f32 = 24.0;
const HEAD_KEEPS: f32 = 0.65;
/// For a block over him he strikes higher: his arms go up by this much (degrees), from the pickaxe drawn back to it landing, its
/// handle `OVER_SWING` degrees from the way he faces, landing first. He looks up at it,
/// bends back and stretches (metres in his own size).
const OVER_ARMS: [f32; 2] = [6.0, 74.0];
const OVER_SWING: [f32; 2] = [33.0, 145.0];
const OVER_LOOK: [f32; 2] = [25.0, 45.0];
const OVER_BACK: [f32; 2] = [6.0, 24.0];
const OVER_REACH: Vector3 = Vector3::new(0.05, 0.13, 0.0);

const SIDES: [&str; 2] = ["R_", "L_"];
const FINGERS: [&str; 5] = ["Thumb", "Index", "Mid", "Ring", "Pinky"];

/// A finger's joint: at rest in its parent, and the axis it curls about, its own.
struct Joint {
    bone: i32,
    rest: Quaternion,
    curls: Vector3,
    /// The thumb's: how it is laid over a fist.
    folded: Option<Quaternion>,
}

struct Arm {
    /// Upper arm, forearm, hand.
    bones: [i32; 3],
    upper_twists: [i32; 2],
    /// The forearm's twist bones: at rest in their parent, and the forearm's way in their axes.
    twists: [(i32, Quaternion, Vector3); 2],
    /// Three joints a finger, FINGERS' order.
    joints: Vec<Joint>,
    /// The hand at rest in the skeleton and in the forearm, the way its middle finger points and its thumb's side (`frame`), and the forearm's way.
    rest: Basis,
    rest_own: Quaternion,
    frame: Basis,
    along: Vector3,
}

struct Bones {
    arms: [Arm; 2],
    /// Thigh, calf, foot.
    legs: [[i32; 3]; 2],
    /// Each foot at rest.
    feet: [Transform3D; 2],
    hip: i32,
    hip_rest: Vector3,
    back: [i32; 2],
    chest: i32,
    chest_rest: Transform3D,
    neck: i32,
    head: i32,
    head_rest: Transform3D,
    eyeballs: Vec<i32>,
    tool: i32,
}

/// What a hand does: how much it leaves the clip, the point it goes to from the chest (the right one's; the left's is mirrored), where its elbow goes, how far
/// that opens (degrees), how much the point goes with his head; the way it is held and its fingers' curl, its index's.
#[derive(Clone, Copy)]
struct Hand {
    hold: f32,
    point: Vector3,
    elbow: Vector3,
    open: f32,
    with_head: f32,
    grip: Quaternion,
    curl: Vector2,
}

#[derive(GodotClass)]
#[class(base=SkeletonModifier3D)]
pub struct Posture {
    base: Base<SkeletonModifier3D>,
    /// Where his waist, head, hands and feet are, in his skeleton, once posed: his shadow (dwarf_view.gd `figure`).
    #[var(no_set)]
    figure: PackedVector3Array,
    bones: Option<Bones>,
    curled: bool,
    fists: f32,
    /// Degrees ahead: his back, his head.
    bend: Vector2,
    /// Degrees: how far his head goes down, aside and to a shoulder besides.
    head: Vector3,
    over: f32,
    /// His weight: -1 on the left leg, 1 on the right; how far he stands on `prop_leg`, the other foot up.
    stance: f32,
    prop: f32,
    prop_leg: usize,
    /// How far his back is on something, which of REST_FEET, and the leg that bears him (1 right, -1 left).
    rest: f32,
    rest_feet: usize,
    rest_leg: f32,
    /// How much a load weighs on him, how far it is on his shoulder, and how much he drags his feet.
    laden: f32,
    aside: f32,
    drag: f32,
    look: Vector2,
    eyes: Vector2,
    hands: [Hand; 2],
    /// How far his right hand is rocked, for a wave (degrees).
    rock: f32,
    /// The point his right hand goes to, in the world; INF: none.
    fetch: Vector3,
    /// What he carries: the bone it hangs on (-1: nothing), the points of the hands on it, where its middle is from his chest, and how
    /// it is turned.
    item: i32,
    item_hands: PackedVector3Array,
    item_at: Vector3,
    item_turn: Basis,
}

#[godot_api]
impl ISkeletonModifier3D for Posture {
    fn init(base: Base<SkeletonModifier3D>) -> Self {
        let hand = Hand {
            hold: 0.0,
            point: Vector3::ZERO,
            elbow: Vector3::ZERO,
            open: OPEN_HOLD,
            with_head: 0.0,
            grip: Quaternion::IDENTITY,
            curl: Vector2::ZERO,
        };
        Self {
            base,
            figure: PackedVector3Array::new(),
            bones: None,
            curled: false,
            fists: 0.0,
            bend: Vector2::ZERO,
            head: Vector3::ZERO,
            over: 0.0,
            stance: 0.0,
            prop: 0.0,
            prop_leg: 0,
            rest: 0.0,
            rest_feet: 0,
            rest_leg: 1.0,
            laden: 0.0,
            aside: 0.0,
            drag: 0.0,
            look: Vector2::ZERO,
            eyes: Vector2::ZERO,
            hands: [hand; 2],
            rock: 0.0,
            fetch: Vector3::INF,
            item: -1,
            item_hands: PackedVector3Array::new(),
            item_at: Vector3::ZERO,
            item_turn: Basis::IDENTITY,
        }
    }

    fn process_modification_with_delta(&mut self, _delta: f64) {
        let Some(mut skel) = self.base().get_skeleton() else {
            return;
        };
        // Not in `ready`: a script's `_ready` takes its place.
        let Some(bones) = self.bones.take().or_else(|| Bones::find(&skel)) else {
            return;
        };
        self.pose(&bones, &mut skel);
        self.bones = Some(bones);
    }
}

#[godot_api]
impl Posture {
    #[constant]
    const HINGE_LEAST: i32 = HINGE[0] as i32;
    #[constant]
    const HINGE_MOST: i32 = HINGE[1] as i32;
    #[constant]
    const OPEN_HOLD: i32 = OPEN_HOLD as i32;
    /// How many ways he has to stand with his back on something.
    #[constant]
    const REST_WAYS: i32 = REST_FEET.len() as i32;

    /// His back's and his head's `bend` ahead (degrees); how far his head goes down, aside and to a shoulder besides (`head`, degrees); how far
    /// he strikes `over` him; how far his fists are closed on his way; and whether he lies curled up.
    #[func]
    fn set_body(&mut self, bend: Vector2, head: Vector3, over: f32, fists: f32, curled: bool) {
        self.bend = bend;
        self.head = head;
        self.over = over;
        self.fists = fists;
        self.curled = curled;
    }

    /// His weight, -1 on the left leg, 1 on the right; and how far he stands on `prop_leg` (0 right), the other foot up.
    #[func]
    fn set_stance(&mut self, stance: f32, prop: f32, prop_leg: i32) {
        self.stance = stance;
        self.prop = prop;
        self.prop_leg = prop_leg.clamp(0, 1) as usize;
    }

    /// How far his back is on something, which way he stands then (of REST_WAYS), and the leg that bears him (1 right, -1 left).
    #[func]
    fn set_rest(&mut self, rest: f32, way: i32, leg: f32) {
        self.rest = rest;
        self.rest_feet = way.rem_euclid(Self::REST_WAYS) as usize;
        self.rest_leg = leg;
    }

    /// How much a load weighs on him, how far it is on his shoulder, and how much he drags his feet.
    #[func]
    fn set_load(&mut self, laden: f32, aside: f32, drag: f32) {
        self.laden = laden;
        self.aside = aside;
        self.drag = drag;
    }

    /// Where he looks: his head's turn to his right and up, and his eyes' on top (degrees).
    #[func]
    fn set_look(&mut self, look: Vector2, eyes: Vector2) {
        self.look = look;
        self.eyes = eyes;
    }

    /// Hand `i` (0 right) goes `hold` of the way to `point`, from the chest or as much as `with_head` from the head, its elbow to `elbow`, open `open` degrees at most.
    #[func]
    fn set_hand(
        &mut self,
        i: i32,
        hold: f32,
        point: Vector3,
        elbow: Vector3,
        open: f32,
        with_head: f32,
    ) {
        let hand = &mut self.hands[i.clamp(0, 1) as usize];
        hand.hold = hold;
        hand.point = point;
        hand.elbow = elbow;
        hand.open = open;
        hand.with_head = with_head;
    }

    /// The way hand `i` is held there, as for the right one, and how far its fingers (x) and its index (y) curl.
    #[func]
    fn set_grip(&mut self, i: i32, grip: Quaternion, curl: Vector2) {
        let hand = &mut self.hands[i.clamp(0, 1) as usize];
        hand.grip = grip;
        hand.curl = curl;
    }

    /// His right hand's own: how far it is rocked (degrees), and the point in the world it goes to (INF: none).
    #[func]
    fn set_right(&mut self, rock: f32, fetch: Vector3) {
        self.rock = rock;
        self.fetch = fetch;
    }

    /// What he carries hangs on `bone` (-1: nothing), its middle `at` from his chest, its fore end `up` and turned `round` (degrees);
    /// `hands`: the points of those on it, as `set_hand`'s.
    #[func]
    fn set_item(&mut self, bone: i32, hands: PackedVector3Array, at: Vector3, up: f32, round: f32) {
        self.item = bone;
        self.item_hands = hands;
        self.item_at = at;
        self.item_turn = about(BACK, up) * about(Vector3::UP, round);
    }

    fn pose(&mut self, b: &Bones, skel: &mut Gd<Skeleton3D>) {
        if !self.curled {
            for (bone, share) in [(b.neck, 0.4), (b.head, 0.6)] {
                let mut pose = get(skel, bone);
                pose.origin.x -= HEAD_BACK * share;
                skel.set_bone_global_pose(bone, pose);
            }
        }
        if self.fists > 0.01 {
            // on his way
            for (i, arm) in b.arms.iter().enumerate() {
                curl_fingers(skel, arm, i, Vector2::new(self.fists, self.fists), 1.0);
                fold_thumb(skel, arm, self.fists);
            }
        }
        if self.stance.abs() > 0.01 || self.prop > 0.01 {
            self.shift_weight(b, skel);
        }
        if self.rest > 0.001 {
            self.lean_back(b, skel);
        }
        if self.laden.max(self.drag) > 0.01 {
            self.tread(b, skel);
        }
        if self.bend.length() > 0.05 {
            for bone in b.back {
                lean(skel, bone, AHEAD, self.bend.x / b.back.len() as f32);
            }
            for arm in &b.arms {
                lean(skel, arm.bones[0], AHEAD, -HANG * self.bend.x.max(0.0));
            }
            lean(skel, b.head, AHEAD, self.bend.y);
        }
        if self.over > 0.01 && b.tool >= 0 {
            self.strike_over(b, skel);
        }
        if !self.curled {
            let faces = (get(skel, b.head).basis * b.head_rest.basis.inverse()) * Vector3::RIGHT;
            let down = (-faces.y).atan2(faces.x.hypot(faces.z)).to_degrees();
            if down > HEAD_DOWN {
                lean(skel, b.head, AHEAD, -HEAD_KEEPS * (down - HEAD_DOWN));
            }
        }
        if self.head.x != 0.0 {
            lean(skel, b.head, AHEAD, self.head.x);
        }
        if self.head.y != 0.0 {
            lean(skel, b.head, Vector3::UP, self.head.y);
        }
        if self.head.z.abs() > 0.05 {
            lean(skel, b.head, SIDE, self.head.z);
        }
        if self.look.length() > 0.05 || self.eyes.length() > 0.05 {
            self.turn_eyes(b, skel);
        }
        let chest = get(skel, b.chest) * b.chest_rest.affine_inverse();
        let head = get(skel, b.head) * b.head_rest.affine_inverse();
        for i in 0..2 {
            if self.hands[i].hold > 0.0 {
                self.reach(b, skel, i, chest, head);
                self.hold_hand(b, skel, i);
            }
        }
        if self.item >= 0 {
            self.place_item(b, skel, chest);
        }
        let ends = [
            b.back[0],
            b.head,
            b.arms[0].bones[2],
            b.arms[1].bones[2],
            b.legs[0][2],
            b.legs[1][2],
        ];
        self.figure = PackedVector3Array::from(ends.map(|bone| get(skel, bone).origin));
    }

    /// His head, then his eyes, to where he looks; his shoulders go a little too.
    fn turn_eyes(&self, b: &Bones, skel: &mut Gd<Skeleton3D>) {
        let (look, eyes) = (self.look, self.eyes);
        lean(skel, b.chest, Vector3::UP, -look.x * 0.2);
        for (bone, share) in [(b.neck, 0.25), (b.head, 0.55)] {
            lean(skel, bone, Vector3::UP, -look.x * share);
            let up = about(Vector3::UP, -look.x * share) * BACK;
            lean(skel, bone, up, look.y * share);
        }
        for &eye in &b.eyeballs {
            lean(skel, eye, Vector3::UP, -eyes.x);
            lean(skel, eye, about(Vector3::UP, -look.x) * BACK, eyes.y);
        }
    }

    /// What he carries goes with his chest, level.
    fn place_item(&self, b: &Bones, skel: &mut Gd<Skeleton3D>, chest: Transform3D) {
        let mut at = chest * (b.chest_rest.origin + self.item_at);
        let yet = 1.0 - smoothstep(0.75, 1.0, self.hands[0].hold);
        let hands = self.item_hands.as_slice();
        if yet > 0.0 {
            for (i, point) in hands.iter().take(2).enumerate() {
                let to = chest * (b.chest_rest.origin + mirrored(*point, i));
                let hand = get(skel, b.arms[i].bones[2]).origin;
                at += (hand - to) * yet / hands.len() as f32;
            }
            if hands.len() == 1 {
                at.z += TAKEN_OUT * yet;
            }
        }
        skel.set_bone_global_pose(self.item, Transform3D::new(self.item_turn, at));
    }

    /// His hips over one leg, the free side lower, the chest back over them; his feet stay where they are.
    fn shift_weight(&self, b: &Bones, skel: &mut Gd<Skeleton3D>) {
        let feet = b.legs.map(|leg| get(skel, leg[2]));
        let down = -STANCE_DROP * self.stance.abs();
        shift(
            skel,
            b.hip,
            Vector3::new(0.0, down, STANCE_SHIFT * self.stance),
        );
        let to = self.stance * (1.0 - self.prop);
        lean(skel, b.hip, SIDE, -STANCE_TILT * to);
        lean(skel, b.chest, SIDE, STANCE_CHEST * to);
        lean(skel, b.head, SIDE, -(STANCE_CHEST - STANCE_TILT) * to);
        if self.prop > 0.01 {
            lean(skel, b.hip, AHEAD, -PROP_TUCK * self.prop);
            lean(skel, b.back[0], AHEAD, PROP_TUCK * self.prop);
            let [thigh, knee, ankle] = b.legs[self.prop_leg].map(|bone| get(skel, bone).origin);
            let long = 0.997 * (thigh.distance_to(knee) + knee.distance_to(ankle));
            let side = if self.prop_leg == 1 { 1.0 } else { -1.0 };
            let mut over = Vector3::new(PROP_OVER[0], 0.0, PROP_OVER[1] * side);
            over.y = (long * long - over.length_squared()).sqrt();
            let by = (feet[self.prop_leg].origin + over - thigh) * self.prop;
            shift(skel, b.hip, by);
        }
        for i in 0..2 {
            leg(skel, b.legs[i], feet[i].origin, 0.0);
            let mut foot = get(skel, b.legs[i][2]);
            foot.basis = feet[i].basis;
            skel.set_bone_global_pose(b.legs[i][2], foot);
        }
    }

    /// His back on a wall or a tree: he leans back over his feet, which come out ahead.
    fn lean_back(&self, b: &Bones, skel: &mut Gd<Skeleton3D>) {
        let much = smoothstep(0.0, 1.0, self.rest);
        let feet = b.legs.map(|leg| get(skel, leg[2]));
        let at = b.hip_rest - Vector3::new(0.0, REST_SINK, 0.0);
        let hip = get(skel, b.hip).origin;
        shift(skel, b.hip, (at - hip) * much);
        for (bone, degrees) in [
            (b.hip, -REST_BACK),
            (b.back[0], REST_WAIST),
            (b.neck, REST_NECK),
        ] {
            lean(skel, bone, AHEAD, degrees * much);
        }
        for i in 0..2 {
            let bears = (i == 0) == (self.rest_leg > 0.0);
            let (to, aside, down) = REST_FEET[self.rest_feet][usize::from(!bears)];
            let to = to * Vector3::new(1.0, 1.0, self.rest_leg);
            let way = about(Vector3::UP, -aside * self.rest_leg) * about(AHEAD, down);
            let mut foot = feet[i];
            foot.origin += (to - foot.origin) * much + Vector3::UP * REST_OVER * (PI * much).sin();
            let turned = slerp(rotation(foot.basis), rotation(way * b.feet[i].basis), much);
            foot.basis = scaled(Basis::from_quaternion(turned), foot.basis.get_scale());
            put_foot(skel, b.legs[i], foot);
        }
    }

    /// The heavy step, tired or laden, over the clip's: hips low, swaying to the planted foot or set under the
    /// load, the lifted foot low and flat. A planted foot stays where the clip has it, so it does not slide.
    fn tread(&self, b: &Bones, skel: &mut Gd<Skeleton3D>) {
        let feet = b.legs.map(|leg| get(skel, leg[2]));
        let up = [0, 1].map(|i| (feet[i].origin.y - b.feet[i].origin.y).max(0.0));
        // 1: all on the right foot
        let over = ((up[1] - up[0]) / STEP_HEIGHT).clamp(-1.0, 1.0) * self.drag;
        let load = self.laden * self.aside;
        let by = Vector3::new(
            0.0,
            -DRAG_SINK * self.drag - LOAD_SINK * self.laden,
            DRAG_SWAY * over + LOAD_SHIFT * load,
        );
        shift(skel, b.hip, by);
        let roll = DRAG_ROLL * over - LOAD_TILT * load;
        lean(skel, b.chest, SIDE, roll);
        lean(skel, b.head, SIDE, -0.7 * roll);
        for i in 0..2 {
            let mut foot = feet[i];
            let low = DRAG_LOW * self.drag * smoothstep(0.0, 0.2 * STEP_HEIGHT, up[i]);
            foot.origin.y -= low * up[i];
            let flat = rotation(b.feet[i].basis);
            foot.basis = Basis::from_quaternion(slerp(rotation(foot.basis), flat, low));
            put_foot(skel, b.legs[i], foot);
        }
    }

    /// The swing of the pickaxe taken up to a block over him: both arms about his shoulders, then stretched as it lands, the left hand back on the
    /// handle where it was.
    fn strike_over(&self, b: &Bones, skel: &mut Gd<Skeleton3D>) {
        let tool = get(skel, b.tool);
        let handle = tool.basis.col_b();
        let at = handle.y.atan2(handle.x).to_degrees();
        let back = ((at - OVER_SWING[0]) / (OVER_SWING[1] - OVER_SWING[0])).clamp(0.0, 1.0);
        let by = |[drawn, lands]: [f32; 2]| (lands + (drawn - lands) * back) * self.over;
        let on = tool.affine_inverse() * get(skel, b.arms[1].bones[2]);
        for bone in b.back {
            lean(skel, bone, BACK, by(OVER_BACK) / b.back.len() as f32);
        }
        lean(skel, b.head, BACK, by(OVER_LOOK));
        for arm in &b.arms {
            lean(skel, arm.bones[0], BACK, by(OVER_ARMS));
        }
        let mut right = get(skel, b.arms[0].bones[2]);
        right.origin += OVER_REACH * (1.0 - back) * self.over;
        put_hand(skel, b.arms[0].bones, right);
        let left = get(skel, b.tool) * on;
        put_hand(skel, b.arms[1].bones, left);
    }

    /// Brings hand `i` to its point, `hold` of the way: the elbow out and down.
    fn reach(
        &self,
        b: &Bones,
        skel: &mut Gd<Skeleton3D>,
        i: usize,
        chest: Transform3D,
        head: Transform3D,
    ) {
        let side = if i == 0 { 1.0 } else { -1.0 };
        let hand = &self.hands[i];
        let hold = smoothstep(0.0, 1.0, hand.hold);
        let ids = b.arms[i].bones;
        let [shoulder, elbow, now] = ids.map(|bone| get(skel, bone).origin);
        let at = b.chest_rest.origin + mirrored(hand.point, i);
        let mut goal = (chest * at).lerp(head * at, hand.with_head);
        if i == 0 && self.fetch.is_finite() {
            goal = skel.get_global_transform().affine_inverse() * self.fetch;
        }
        let way = now.lerp(goal, hold) - shoulder;
        let (upper, fore) = (shoulder.distance_to(elbow), elbow.distance_to(now));
        let most = OPEN_HOLD + (hand.open - OPEN_HOLD) * hold;
        let open = upper * upper + fore * fore - 2.0 * upper * fore * most.to_radians().cos();
        let far = way
            .length()
            .min(open.sqrt())
            .max((upper - fore).abs() + 0.001);
        let along = unit(way);
        // Where the elbow is now, passing to where the gesture has it.
        let pole = (elbow - shoulder).lerp(mirrored(hand.elbow, i) * upper, hand.hold);
        let pole = unit(pole - along * pole.dot(along));
        let ahead = (upper * upper - fore * fore + far * far) / (2.0 * far);
        let joint = along * ahead + pole * (upper * upper - ahead * ahead).max(0.0).sqrt();
        aim(skel, ids[0], elbow - shoulder, joint);
        let elbow = get(skel, ids[1]).origin;
        let to = shoulder + along * far - elbow;
        let off = hinge_off(skel, ids, to, side);
        let off = off - off.clamp(HINGE[0], HINGE[1]);
        let bent = angle_between(elbow - shoulder, to).to_degrees();
        let turn = off * smoothstep(HINGE_BENT[0], HINGE_BENT[1], bent) * hold * side;
        if turn.to_radians().abs() > 0.001 {
            let axis = unit(elbow - shoulder);
            lean(skel, ids[0], axis, turn);
            // The sleeve follows little by little from the shoulder.
            for (twist, share) in b.arms[i].upper_twists.into_iter().zip([-2.0, 1.0]) {
                lean(skel, twist, axis, turn * share / 3.0);
            }
        }
        let hand = get(skel, ids[2]).origin;
        aim(skel, ids[1], hand - elbow, to);
    }

    /// Turns hand `i` as its gesture holds it, its fingers curled as much, `hold` of the way; rocking
    /// when it waves. The forearm's twist bones take their share, as in the clips (build_dwarf.spread_twist).
    fn hold_hand(&self, b: &Bones, skel: &mut Gd<Skeleton3D>, i: usize) {
        let arm = &b.arms[i];
        let on = smoothstep(0.0, 1.0, self.hands[i].hold);
        let hand = arm.bones[2];
        let mut way = Basis::from_quaternion(self.hands[i].grip);
        if i == 0 && self.rock != 0.0 {
            way = about(SIDE, self.rock) * way;
        }
        let to = frame(mirrored(way.col_b(), i), mirrored(way.col_a(), i))
            * arm.frame.transposed()
            * arm.rest;
        let mut pose = get(skel, hand);
        pose.basis = Basis::from_quaternion(slerp(rotation(pose.basis), rotation(to), on));
        skel.set_bone_global_pose(hand, pose);
        keep_wrist(skel, arm);
        curl_fingers(skel, arm, i, self.hands[i].curl, on);
        let q = arm.rest_own.inverse() * skel.get_bone_pose_rotation(hand);
        let turn = turn_about(q, arm.rest.inverse() * arm.along);
        for (bone, rest, own) in arm.twists {
            let turned = rest * Quaternion::from_axis_angle(own, turn / 3.0);
            skel.set_bone_pose_rotation(bone, turned);
        }
    }
}

impl Bones {
    /// None without a head: not a dwarf.
    fn find(skel: &Gd<Skeleton3D>) -> Option<Self> {
        let bone = |name: &str| skel.find_bone(name);
        let rest = |bone: i32| skel.get_bone_global_rest(bone);
        let head = bone("Head");
        if head < 0 {
            return None;
        }
        let arms = [0, 1].map(|i| {
            let side = |name: &str| bone(&format!("{}{name}", SIDES[i]));
            let bones = [side("Upperarm"), side("Forearm"), side("Hand")];
            let hand = rest(bones[2]);
            let along = unit(hand.origin - rest(bones[1]).origin);
            let at = |name: &str| rest(side(name)).origin;
            let points = at("Mid1") - hand.origin;
            let across = at("Index1") - at("Pinky1"); // to the thumb's side
            let own = |bone: i32, axis: Vector3| unit(rest(bone).basis.inverse() * axis);
            let in_parent = |bone: i32| rotation(skel.get_bone_rest(bone).basis);
            let ahead = unit(points);
            let square = unit(across - ahead * across.dot(ahead));
            let palm = square.cross(ahead) * if i == 0 { 1.0 } else { -1.0 };
            let mut joints = Vec::new();
            for (f, finger) in FINGERS.iter().enumerate() {
                for k in 0..3 {
                    let bone = side(&format!("{finger}{}", k + 1));
                    let fold = if k == 0 {
                        square.cross(palm)
                    } else {
                        ahead.cross(-square)
                    };
                    let angle = FIST_THUMB[k.min(1)].to_radians();
                    joints.push(Joint {
                        bone,
                        rest: in_parent(bone),
                        curls: own(bone, across),
                        folded: (f == 0).then(|| {
                            in_parent(bone) * Quaternion::from_axis_angle(own(bone, fold), angle)
                        }),
                    });
                }
            }
            Arm {
                bones,
                upper_twists: [side("UpperarmTwist01"), side("UpperarmTwist02")],
                twists: ["ForearmTwist01", "ForearmTwist02"].map(|name| {
                    let bone = side(name);
                    (bone, in_parent(bone), own(bone, along))
                }),
                joints,
                rest: hand.basis,
                rest_own: in_parent(bones[2]),
                frame: frame(points, across),
                along,
            }
        });
        let legs =
            SIDES.map(|side| ["Thigh", "Calf", "Foot"].map(|name| bone(&format!("{side}{name}"))));
        let (hip, chest) = (bone("Hip"), bone("Spine02"));
        Some(Self {
            arms,
            legs,
            feet: legs.map(|leg| rest(leg[2])),
            hip,
            hip_rest: rest(hip).origin,
            back: [bone("Waist"), bone("Spine01")],
            chest,
            chest_rest: rest(chest),
            neck: bone("NeckTwist01"),
            head,
            head_rest: rest(head),
            eyeballs: ["R_Eyeball", "L_Eyeball"]
                .map(bone)
                .into_iter()
                .filter(|&b| b >= 0)
                .collect(),
            tool: bone("R_Tool"),
        })
    }
}

/// Brings the hand of `arm` back to what a wrist can do.
fn keep_wrist(skel: &mut Gd<Skeleton3D>, arm: &Arm) {
    let hand = arm.bones[2];
    let fore = turned_from_rest(skel, arm.bones[1]);
    let q = fore.inverse() * turned_from_rest(skel, hand);
    let turn = turn_about(q, arm.along);
    let bend = q * Quaternion::from_axis_angle(arm.along, turn).inverse();
    let angle = 2.0 * bend.w.abs().min(1.0).acos();
    let least = (WRIST_BENDS.to_radians() / angle.max(0.001)).min(1.0);
    let most = WRIST_TURNS.to_radians();
    if least == 1.0 && turn.abs() <= most {
        return;
    }
    let kept = fore
        * slerp(Quaternion::IDENTITY, bend, least)
        * Quaternion::from_axis_angle(arm.along, turn.clamp(-most, most));
    let mut pose = get(skel, hand);
    pose.basis = Basis::from_quaternion(kept) * arm.rest;
    skel.set_bone_global_pose(hand, pose);
}

/// Curls the fingers of `arm`, hand `i`, by `curl` (x, its index by y; 0 flat, 1 a fist), `on` of the way.
fn curl_fingers(skel: &mut Gd<Skeleton3D>, arm: &Arm, i: usize, curl: Vector2, on: f32) {
    let side = if i == 0 { 1.0 } else { -1.0 };
    for (k, joint) in arm.joints.iter().enumerate() {
        let most = if k < 3 { CURL_THUMB } else { CURL };
        let much = if k / 3 == 1 { curl.y } else { curl.x };
        let angle = most.to_radians() * much * side;
        let bent = joint.rest * Quaternion::from_axis_angle(joint.curls, angle);
        turn_joint(skel, joint.bone, bent, on);
    }
}

/// Lays the thumb of `arm` over its closed fingers, `on` of the way.
fn fold_thumb(skel: &mut Gd<Skeleton3D>, arm: &Arm, on: f32) {
    for joint in &arm.joints {
        if let Some(folded) = joint.folded {
            turn_joint(skel, joint.bone, folded, on);
        }
    }
}

fn turn_joint(skel: &mut Gd<Skeleton3D>, bone: i32, to: Quaternion, on: f32) {
    let to = if on < 1.0 {
        slerp(skel.get_bone_pose_rotation(bone), to, on)
    } else {
        to
    };
    skel.set_bone_pose_rotation(bone, to);
}

/// How far round the upper arm of `ids` (upper arm, forearm, hand) its forearm pointing `to` bends, from the rest pose's way
/// (degrees; `side`: 1 the right arm, -1 the left, mirrored).
pub fn hinge_off(skel: &Gd<Skeleton3D>, ids: [i32; 3], to: Vector3, side: f32) -> f32 {
    let at = ids.map(|bone| skel.get_bone_global_rest(bone).origin);
    let axis = unit(at[1] - at[0]);
    let flat = |v: Vector3| v - axis * v.dot(axis);
    let rest = flat(at[2] - at[1]);
    let now = flat(Basis::from_quaternion(turned_from_rest(skel, ids[0]).inverse()) * to);
    let angle = angle_between(rest, now);
    let way = if rest.cross(now).dot(axis) < 0.0 {
        -1.0
    } else {
        1.0
    };
    side * way * angle.to_degrees()
}

/// The hand of arm `ids` where `to` has it, turned as it is there, as near as the arm is long.
fn put_hand(skel: &mut Gd<Skeleton3D>, ids: [i32; 3], mut to: Transform3D) {
    arm(skel, ids, to.origin, 0.001, 0.001);
    to.origin = get(skel, ids[2]).origin;
    skel.set_bone_global_pose(ids[2], to);
}

/// The same of a foot.
fn put_foot(skel: &mut Gd<Skeleton3D>, ids: [i32; 3], mut to: Transform3D) {
    leg(skel, ids, to.origin, 0.0);
    to.origin = get(skel, ids[2]).origin;
    skel.set_bone_global_pose(ids[2], to);
}

/// Turns `bone`, with all it carries, by `degrees` about `axis` (the skeleton's).
fn lean(skel: &mut Gd<Skeleton3D>, bone: i32, axis: Vector3, degrees: f32) {
    let mut pose = get(skel, bone);
    pose.basis = about(axis, degrees) * pose.basis;
    skel.set_bone_global_pose(bone, pose);
}

fn shift(skel: &mut Gd<Skeleton3D>, bone: i32, by: Vector3) {
    let mut pose = get(skel, bone);
    pose.origin += by;
    skel.set_bone_global_pose(bone, pose);
}

/// What is told for the right hand, for hand `i`.
fn mirrored(v: Vector3, i: usize) -> Vector3 {
    Vector3::new(v.x, v.y, if i == 0 { v.z } else { -v.z })
}

/// Axes along `ahead` (y), `side` squared to it (x), and across both.
fn frame(ahead: Vector3, side: Vector3) -> Basis {
    let y = unit(ahead);
    let x = unit(side - y * side.dot(y));
    Basis::from_cols(x, y, x.cross(y))
}

fn scaled(b: Basis, by: Vector3) -> Basis {
    let b = orthonormal(b);
    Basis::from_cols(b.col_a() * by.x, b.col_b() * by.y, b.col_c() * by.z)
}

fn angle_between(a: Vector3, b: Vector3) -> f32 {
    a.cross(b).length().atan2(a.dot(b))
}

/// How far `q` turns about `axis`, from half a turn one way to half a turn the other.
fn turn_about(q: Quaternion, axis: Vector3) -> f32 {
    let turn = 2.0 * Vector3::new(q.x, q.y, q.z).dot(axis).atan2(q.w);
    (turn + PI).rem_euclid(2.0 * PI) - PI
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Vector3, b: Vector3) -> bool {
        a.distance_to(b) < 1e-4
    }

    #[test]
    fn a_turn_about_an_axis_is_found_whichever_way_it_is_told() {
        let axis = unit(Vector3::new(1.0, -2.0, 0.5));
        for turn in [-3.0, -1.0, 0.0, 0.4, 2.0, 3.1] {
            let q = Quaternion::from_axis_angle(axis, turn);
            let other = Quaternion::new(-q.x, -q.y, -q.z, -q.w);
            assert!((turn_about(q, axis) - turn).abs() < 1e-3, "{turn}");
            assert!((turn_about(other, axis) - turn).abs() < 1e-3, "{turn}");
        }
        let bend = Quaternion::from_axis_angle(Vector3::UP, 1.0);
        assert!(turn_about(bend, Vector3::RIGHT).abs() < 1e-5);
    }

    #[test]
    fn a_frame_is_square_even_when_its_side_leans() {
        let f = frame(Vector3::new(0.0, 2.0, 0.0), Vector3::new(3.0, 5.0, 0.0));
        assert!(near(f.col_a(), Vector3::RIGHT));
        assert!(near(f.col_b(), Vector3::UP));
        assert!(near(f.col_c(), Vector3::new(0.0, 0.0, 1.0)));
    }

    #[test]
    fn an_angle_is_measured_from_none_to_half_a_turn() {
        let x = Vector3::RIGHT;
        assert_eq!(angle_between(x, x * 3.0), 0.0);
        assert!((angle_between(x, Vector3::UP) - PI / 2.0).abs() < 1e-5);
        assert!((angle_between(x, -x) - PI).abs() < 1e-5);
    }

    #[test]
    fn the_left_hand_mirrors_the_right() {
        let v = Vector3::new(1.0, 2.0, 3.0);
        assert_eq!(mirrored(v, 0), v);
        assert_eq!(mirrored(v, 1), Vector3::new(1.0, 2.0, -3.0));
    }
}
