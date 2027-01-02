//! `FootPlacement`: puts the dwarf's feet on the ground under them, after the clip has posed the skeleton. The
//! clips are made on flat ground; on a ramp's slope, or one foot on a slope and one on a floor
//! (every ramp move crosses from one to the other), each ankle moves up or down by the height of
//! the ground under its foot relative to the ground under the body, the legs bend to reach
//! (a two-bone solve, knees keeping their bend plane) and the feet tilt with the slope. When a
//! foot is lower than the body's ground the hips come down a little first, so the back leg
//! reaches without locking straight. Off during climbs, whose clips place the feet on the step
//! themselves (`influence` is faded by dwarf_view.gd).
//!
//! On his way (`holds`), a foot that is down stays where it came down, whatever the body does over it: the
//! clips keep it still only straight ahead at an even speed, and he skated as he set off, turned a
//! corner or changed gait. His toes are held, the heel is free to roll off; as soon as the clip brings them
//! forward he lets go, or the leg would trail behind him. Held too far from the clip's place (he runs round a
//! corner), it takes a quick step there instead of being dragged; and whatever foot goes over the ground is lifted
//! clear of it (`steps`): the clips skim it, and their blends, as he sets off or stops, slid along it.
//!
//! In Rust as every dwarf in sight goes through it each frame.

use godot::classes::{ISkeletonModifier3D, Skeleton3D, SkeletonModifier3D};
use godot::prelude::*;
use std::f32::consts::{PI, TAU};

use crate::turns::{arc, get, leg, orthonormal, slerp, smoothstep, turned_from_rest, unit};
use crate::view3d::{Drawn, TerrierView};

/// How much wider what lies low is for a foot on its way: it goes up before it is there; and for one that is down: half his boot.
const LOW_AHEAD: f32 = 0.17;
const LOW_UNDER: f32 = 0.03;
/// How high a log is over the floor, and half its width.
const RAIL_TOP: f32 = 0.082;
const RAIL_HALF: f32 = 0.05;

/// How fast a foot goes up where he rests it, or down again, per second, and how high it passes over the way (metres).
const PERCH_RATE: f32 = 1.8;
const PERCH_OVER: f32 = 0.05;
/// That knee and foot are turned out this much (degrees): the leg opens to his side, clear of his
/// belly, the boot under the knee and the way it points, or the leg looks twisted.
const PERCH_OUT: f32 = 52.0;

/// Most a foot is moved up or down, and most the hips come down, in metres.
const MAX_LIFT: f32 = 0.5;
/// The slope lifts an ankle to this far under its hip at most (model units): over it, the knee had nowhere to go.
const UNDER_HIP: f32 = 0.09;
const MAX_HIP_DROP: f32 = 0.14;
/// Where the slope lifts it over that, the foot comes in towards the middle of him, where the slope is lower, in steps of
/// this share of the way: his legs are short, and going down the back one trailed inside the slope.
const COMES_IN: f32 = 0.125;
/// Under this (metres) it is where it was again, and the ground there is not looked for twice; the hips' drop (MAX_HIP_DROP) too.
const COME_BACK: f32 = 1e-5;
/// A foot is down when the clip has its toes this near their height standing (model units); it is held at
/// most HOLD_REACH from where the clip has it (metres), then steps there, down again STEPPED from it; off the ground, that is forgotten at
/// HOLD_EASE per second.
const DOWN: f32 = 0.007;
const HOLD_REACH: f32 = 0.2;
const HOLD_EASE: f32 = 20.0;
/// How high the toes are when nothing is left of that (model units).
const LET_GO: f32 = 0.08;
/// Once its toes were this high in the clip (model units), a foot that is down again made a step (`landed`).
const ALOFT: f32 = 0.021;
/// The toes come forward in the clip when they go this far ahead from a frame to the next (model units).
const FORWARD: f32 = 0.0005;
const STEPPED: f32 = 0.03;
/// A foot going over the ground at these speeds (metres a second: from none of it to all) is at least CLEAR over its height
/// standing (metres), up at CLEAR_UP and down at CLEAR_DOWN (metres a second).
const GOES: [f32; 2] = [0.25, 0.9];
const CLEAR: f32 = 0.04;
const CLEAR_UP: f32 = 1.8;
const CLEAR_DOWN: f32 = 0.6;
/// The higher it was, over a log, the faster it comes down: this share of it per second.
const LOW_DOWN: f32 = 12.0;
/// Approach rate, per second, of the ground's height under a foot, so a step onto a slope does not pop. Its height in the
/// world, not over the body's: that goes down with him, and a foot down on a slope sank into it, late by 0.2 m.
const RATE: f32 = 18.0;
/// The same of his steps' length (`stride`).
const STRIDE_RATE: f32 = 12.0;
/// The most an ankle turns from the shin, unless the clip has it turned more (degrees).
const ANKLE_TURNS: f32 = 80.0;
/// How far round the middle of a foot the slope under it is told from, in metres.
const ROUND: f32 = 0.12;

const LEGS: [[&str; 4]; 2] = [
    ["L_Thigh", "L_Calf", "L_Foot", "L_ToeBase"],
    ["R_Thigh", "R_Calf", "R_Foot", "R_ToeBase"],
];

/// The ground under a foot: the way it faces, and the height the ankle has to go by for all of the foot, tilted with the
/// ground about its ankle, to be over it.
#[derive(Clone, Copy)]
struct Under {
    faces: Vector3,
    height: f32,
}

/// The ground he walks, for a frame: the world's, or the script's where there is none.
struct Ground<'a> {
    world: Option<Drawn<'a>>,
    script: &'a Callable,
    /// `FootPlacement::body_y`.
    body_y: f32,
    rails: &'a [Vector2],
}

struct Foot {
    thigh: i32,
    calf: i32,
    ankle: i32,
    toe: i32,
    /// His toes at rest, and from his ankle.
    rest: Vector3,
    rest_from_ankle: Vector3,
    /// The way it points, standing.
    ahead: Vector3,
    held: bool,
    /// Its toes in the clip, last frame, and in the world.
    toes: Vector3,
    was: Option<Vector3>,
    /// Where its toes are in the world, held, and how far from the clip's place that is.
    spot: Vector3,
    slip: Vector3,
    /// On its way back to the clip's place.
    stepping: bool,
    /// It has left the ground (ALOFT) and is not down yet; it came down in this frame.
    aloft: bool,
    lands: bool,
    /// How far it is lifted over the ground on its way.
    clear: f32,
    /// The ground's height under it, eased (none yet: INF), and that over the body's.
    floor: f32,
    lift: f32,
    /// How far it comes in on a slope (COMES_IN).
    comes_in: Vector3,
    tilt: Quaternion,
    /// How far this frame's stride is from the clip's, in the skeleton's axes.
    short: Vector3,
}

#[derive(GodotClass)]
#[class(base=SkeletonModifier3D)]
pub struct FootPlacement {
    base: Base<SkeletonModifier3D>,
    /// Ground height at a world point: `func(x: float, z: float, near: float) -> float`, the
    /// highest walking surface at (x, z) not far above `near`. For where there is no `world`: the wardrobe, a portrait.
    #[var]
    ground: Callable,
    /// The world he walks, as it is drawn: its ground (TerrierSim.ground_height) and its treads. A foot is flat on a tread, its heel out over the
    /// step under it where the boot is longer than the tread; without them, he went up the slope through the treads' middles.
    #[var]
    world: Option<Gd<TerrierView>>,
    /// What lies low across his way, logs: their two ends, one after the other. He steps over them, or on them.
    #[var]
    rails: PackedVector2Array,
    /// World height of the ground the clip's feet stand on: the dwarf node's y.
    #[var]
    body_y: f32,
    /// A foot he rests on something: which leg (LEGS), and the point under the middle of its sole, in the world; INF: none.
    #[var]
    perch: Vector3,
    #[var]
    perch_leg: i32,
    /// Whether he is on his way through the world (dwarf_view.gd; not in the wardrobe, where he walks on the spot).
    #[var]
    holds: bool,
    /// Whether he is on his feet: they are lifted to go from place to place.
    #[var]
    steps: bool,
    /// How long his steps are, of the clip's (dwarf_view.gd plays it that much faster): short on a slope, where his legs do
    /// not reach far. Eased to, at STRIDE_RATE per second.
    #[var]
    stride: f32,
    /// Where his feet are in the world, as last placed: left ankle and toes, right ankle and toes. Empty before.
    #[var(no_set)]
    soles: PackedVector3Array,
    feet: Vec<Foot>,
    hip: i32,
    drop: f32,
    /// How far his foot is on its way to `perched`, 0 to 1.
    up: f32,
    perched: Vector3,
    perched_leg: i32,
    stride_now: f32,
}

#[godot_api]
impl ISkeletonModifier3D for FootPlacement {
    fn init(base: Base<SkeletonModifier3D>) -> Self {
        Self {
            base,
            ground: Callable::invalid(),
            world: None,
            rails: PackedVector2Array::new(),
            body_y: 0.0,
            perch: Vector3::INF,
            perch_leg: 0,
            holds: false,
            steps: false,
            stride: 1.0,
            soles: PackedVector3Array::new(),
            feet: Vec::new(),
            hip: -1,
            drop: 0.0,
            up: 0.0,
            perched: Vector3::ZERO,
            perched_leg: 0,
            stride_now: 1.0,
        }
    }

    fn ready(&mut self) {
        let Some(skel) = self.base().get_skeleton() else {
            return;
        };
        let bone = |name: &str| {
            let i = skel.find_bone(name);
            assert!(i >= 0, "foot placement: no bone {name}");
            i
        };
        self.feet = LEGS
            .iter()
            .map(|names| {
                let [thigh, calf, ankle, toe] = names.map(&bone);
                let rest = skel.get_bone_global_rest(toe).origin;
                let from = rest - skel.get_bone_global_rest(ankle).origin;
                Foot {
                    thigh,
                    calf,
                    ankle,
                    toe,
                    rest,
                    rest_from_ankle: from,
                    ahead: unit(Vector3::new(from.x, 0.0, from.z)),
                    held: false,
                    toes: Vector3::ZERO,
                    was: None,
                    spot: Vector3::ZERO,
                    slip: Vector3::ZERO,
                    stepping: false,
                    aloft: false,
                    lands: false,
                    clear: 0.0,
                    floor: f32::INFINITY,
                    lift: 0.0,
                    comes_in: Vector3::ZERO,
                    tilt: Quaternion::IDENTITY,
                    short: Vector3::ZERO,
                }
            })
            .collect();
        self.hip = bone("Hip");
    }

    fn process_modification_with_delta(&mut self, delta: f64) {
        let Some(mut skel) = self.base().get_skeleton() else {
            return;
        };
        if self.feet.len() != 2 || self.world.is_none() && !self.ground.is_valid() {
            return;
        }
        let delta = delta as f32;
        let to_world = skel.get_global_transform();
        let to_skel = to_world.affine_inverse();
        let k = (RATE * delta).min(1.0);
        self.stride_now += (self.stride - self.stride_now) * (1.0 - (-STRIDE_RATE * delta).exp());
        let mut feet = std::mem::take(&mut self.feet);
        let (world, script, rails) = (self.world.clone(), self.ground.clone(), self.rails.clone());
        let view = world.as_ref().map(|world| world.bind());
        let ground = Ground {
            world: view.as_ref().map(|view| view.drawn()),
            script: &script,
            body_y: self.body_y,
            rails: rails.as_slice(),
        };
        // The ground under each foot, against the ground under the body.
        let wants =
            [0, 1].map(|i| self.find_ground(&mut feet[i], &ground, &skel, to_world, k, delta));
        let drop = wants[0].min(wants[1]).clamp(-MAX_HIP_DROP, 0.0);
        self.drop += (drop - self.drop) * k;
        if drop == 0.0 && self.drop.abs() < COME_BACK {
            self.drop = 0.0; // all his bones stay as they are
        }
        self.reach_perch(delta);

        // World vectors in skeleton space (the model is scaled and turned).
        let up = to_skel.basis * Vector3::UP;
        let clip = [0, 1].map(|i: usize| skel.get_bone_global_pose(feet[i].ankle));
        if self.drop != 0.0 {
            let mut hip = skel.get_bone_global_pose(self.hip);
            hip.origin += up * self.drop;
            skel.set_bone_global_pose(self.hip, hip);
        }
        let mut soles = [Vector3::ZERO; 4];
        for i in 0..2 {
            let ends = self.place(i, &feet[i], &ground, clip[i], &mut skel, to_world);
            soles[2 * i..2 * i + 2].copy_from_slice(&ends);
        }
        self.soles = PackedVector3Array::from(soles);
        let landed = [0, 1].map(|i| feet[i].lands.then_some(soles[2 * i + 1]));
        self.feet = feet;
        for at in landed.into_iter().flatten() {
            self.signals().landed().emit(at);
        }
    }
}

#[godot_api]
impl FootPlacement {
    /// A foot of his comes down after a step, its toes at `at` in the world.
    #[signal]
    fn landed(at: Vector3);

    /// Not seen for a while, his feet are where the clip and the ground there have them, not on their way from where they were.
    #[func]
    fn forget(&mut self) {
        for foot in &mut self.feet {
            foot.held = false;
            foot.stepping = false;
            foot.aloft = false;
            foot.slip = Vector3::ZERO;
            foot.was = None;
            foot.clear = 0.0;
            foot.floor = f32::INFINITY;
        }
        self.stride_now = self.stride;
    }

    /// Holds, lifts and tilts `foot` for the ground under it. Gives how far that is over the body's.
    fn find_ground(
        &self,
        foot: &mut Foot,
        ground: &Ground,
        skel: &Gd<Skeleton3D>,
        to_world: Transform3D,
        k: f32,
        delta: f32,
    ) -> f32 {
        let toes = get(skel, foot.toe).origin;
        // X: ahead of him.
        foot.short = Vector3::RIGHT * (self.stride_now - 1.0) * (toes.x - foot.rest.x);
        self.hold(foot, toes + foot.short, to_world, delta);
        let ankle = to_world * (get(skel, foot.ankle).origin + foot.short) + foot.slip;
        let toes = to_world * (toes + foot.short) + foot.slip;
        let mut on = ground.under(ankle, toes);
        let mut comes_in = Vector3::ZERO;
        if on.height > self.body_y + 0.01 {
            let thigh = to_world * get(skel, foot.thigh).origin;
            let most = thigh.y + self.drop
                - UNDER_HIP * to_world.basis.get_scale().y
                - (ankle.y - self.body_y)
                - foot.clear;
            let down = unit(Vector3::new(on.faces.x, 0.0, on.faces.z));
            let way = down * down.dot(to_world.origin - ankle).max(0.0);
            let mut share = 0.0;
            while on.height > most && share < 1.0 {
                share += COMES_IN;
                comes_in = way * share;
                on = ground.under(ankle + comes_in, toes + comes_in);
            }
        }
        foot.comes_in += (comes_in - foot.comes_in) * k;
        if comes_in == Vector3::ZERO && foot.comes_in.length() < COME_BACK {
            foot.comes_in = Vector3::ZERO; // `on` is the ground there
        } else {
            on = ground.under(ankle + foot.comes_in, toes + foot.comes_in);
        }
        let want = (on.height - self.body_y).clamp(-MAX_LIFT, MAX_LIFT);
        let under = self.body_y + want;
        if (foot.floor - under).abs() < MAX_LIFT {
            foot.floor += (under - foot.floor) * k;
        } else {
            foot.floor = under;
        }
        foot.lift = (foot.floor - self.body_y).clamp(-MAX_LIFT, MAX_LIFT);
        foot.tilt = slerp(foot.tilt, arc(Vector3::UP, on.faces), k);
        self.clear_ground(foot, foot.lift - want, to_world, delta);
        want
    }

    /// His foot on its way up to `perch`, or down from it.
    fn reach_perch(&mut self, delta: f32) {
        if self.perch.is_finite() && (self.up == 0.0 || self.perch_leg == self.perched_leg) {
            self.perched = self.perch;
            self.perched_leg = self.perch_leg;
            self.up = (self.up + PERCH_RATE * delta).min(1.0);
        } else {
            let hurry = if self.holds { 3.0 } else { 1.0 };
            self.up = (self.up - hurry * PERCH_RATE * delta).max(0.0);
        }
    }

    /// Bends leg `i` so its foot, which the clip has at `clip`, is where it goes. Gives its ankle and toes in the world.
    fn place(
        &self,
        i: usize,
        foot: &Foot,
        ground: &Ground,
        mut clip: Transform3D,
        skel: &mut Gd<Skeleton3D>,
        to_world: Transform3D,
    ) -> [Vector3; 2] {
        let to_skel = to_world.affine_inverse();
        let up = to_skel.basis * Vector3::UP;
        let mut knee = 0.0;
        let own =
            angle(turned_from_rest(skel, foot.calf).inverse() * turned_from_rest(skel, foot.ankle));
        let toe = get(skel, foot.toe).origin - clip.origin;
        let mut target = clip.origin
            + foot.short
            + up * (foot.lift + foot.clear)
            + to_skel.basis * (foot.slip + foot.comes_in);
        // The clip may have it higher than that behind him, not where it was brought in under his hip.
        let top = get(skel, foot.thigh).origin.y - UNDER_HIP;
        let high = clip.origin.y.max(top);
        target.y = target
            .y
            .min(high + (top - high) * smoothstep(0.0, 0.04, foot.comes_in.length()));
        if i as i32 == self.perched_leg && self.up > 0.0 {
            let t = smoothstep(0.0, 1.0, self.up);
            knee = (if i == 0 { 1.0 } else { -1.0 }) * t * PERCH_OUT;
            let turned = Basis::from_axis_angle(Vector3::UP, knee.to_radians());
            clip.basis = turned * clip.basis;
            let ankle = to_world * target;
            let ahead = (to_world.basis * (turned * toe)) * Vector3::new(0.5, 0.0, 0.5);
            let there = self.perched - ahead + Vector3::UP * (ankle.y - self.body_y - foot.clear);
            target =
                to_skel * (ankle + (there - ankle) * t + Vector3::UP * PERCH_OVER * (PI * t).sin());
            target.y = target.y.min(top + UNDER_HIP / 2.0); // his knee has nowhere to go over that
        }
        leg(skel, [foot.thigh, foot.calf, foot.ankle], target, knee);
        // The foot keeps the clip's orientation in the world, tilted with the ground.
        let in_world = Basis::from_quaternion(foot.tilt)
            * (orthonormal(to_world.basis) * orthonormal(clip.basis));
        let mut placed = get(skel, foot.ankle);
        let by = orthonormal(to_skel.basis) * in_world;
        let scale = clip.basis.get_scale();
        placed.basis = Basis::from_cols(
            by.col_a() * scale.x,
            by.col_b() * scale.y,
            by.col_c() * scale.z,
        );
        skel.set_bone_global_pose(foot.ankle, placed);
        if angle(foot.tilt) > 0.02 {
            let toes = get(skel, foot.toe).origin;
            placed.basis = ground.toes_out(foot, placed, toes, to_world) * placed.basis;
            skel.set_bone_global_pose(foot.ankle, placed);
        }
        let shin = turned_from_rest(skel, foot.calf);
        let ankle = shin.inverse() * turned_from_rest(skel, foot.ankle);
        let most = ANKLE_TURNS.to_radians().max(own);
        let turned = angle(ankle);
        if turned > most {
            let back =
                shin * slerp(Quaternion::IDENTITY, ankle, most / turned) * (shin * ankle).inverse();
            placed.basis = Basis::from_quaternion(back) * placed.basis;
            skel.set_bone_global_pose(foot.ankle, placed);
        }
        [
            to_world * placed.origin,
            to_world * get(skel, foot.toe).origin,
        ]
    }

    /// `foot`, its toes at `toes` in the clip: held where they came down, or let go.
    fn hold(&self, foot: &mut Foot, toes: Vector3, to_world: Transform3D, delta: f32) {
        let forward = (toes - foot.toes).dot(foot.ahead);
        foot.toes = toes;
        let down = toes.y <= foot.rest.y + DOWN;
        foot.lands = foot.aloft && down && self.steps;
        foot.aloft = !down && (foot.aloft || toes.y > foot.rest.y + ALOFT);
        foot.stepping = foot.stepping && foot.slip.length() > STEPPED;
        if foot.stepping || !self.holds || !down || forward > FORWARD {
            foot.held = false;
            // None left once the foot is up: under his hip, it would throw the leg out sideways.
            let left = (1.0 - (toes.y - foot.rest.y) / LET_GO).max(0.0);
            foot.slip = limit(foot.slip * (-HOLD_EASE * delta).exp(), HOLD_REACH * left);
            return;
        }
        let at = to_world * toes;
        if !foot.held {
            foot.held = true;
            foot.spot = at + foot.slip;
        }
        let off = Vector3::new(foot.spot.x - at.x, 0.0, foot.spot.z - at.z);
        foot.slip = limit(off, HOLD_REACH);
        foot.spot = at + foot.slip;
        if off.length() >= HOLD_REACH {
            foot.stepping = true;
            foot.held = false;
        }
    }

    /// Lifts `foot` while it goes over the ground, which it is `over` already (its offset lags on a slope; metres).
    fn clear_ground(&self, foot: &mut Foot, over: f32, to_world: Transform3D, delta: f32) {
        let at = to_world * foot.toes + foot.slip + foot.comes_in;
        let went = foot
            .was
            .map_or(0.0, |was| (at.x - was.x).hypot(at.z - was.z));
        foot.was = Some(at);
        if delta <= 0.0 {
            return;
        }
        let mut want = 0.0;
        if self.steps {
            let up = (foot.toes.y - foot.rest.y) * to_world.basis.get_scale().y;
            let clear = CLEAR
                + (low(self.rails.as_slice(), at, LOW_AHEAD)
                    - low(self.rails.as_slice(), at, LOW_UNDER))
                .max(0.0);
            want =
                (clear * smoothstep(GOES[0], GOES[1], went / delta) - up.max(0.0) - over).max(0.0);
        }
        foot.clear = if want > foot.clear {
            want.min(foot.clear + CLEAR_UP * delta)
        } else {
            want.max(foot.clear - CLEAR_DOWN.max(LOW_DOWN * foot.clear) * delta)
        };
    }
}

impl Ground<'_> {
    /// The ground under a foot, its ankle and toes there in the clip. No walking surface found (over a wall or a drop)
    /// gives back the height near which it is looked for: no change there.
    fn under(&self, ankle: Vector3, toes: Vector3) -> Under {
        let back = self.tread_at(ankle.x, ankle.z);
        let fore = self.tread_at(toes.x, toes.z);
        let heel = || self.ground_at(ankle.x, ankle.z, self.body_y);
        let tip = || self.ground_at(toes.x, toes.z, self.body_y);
        if back.is_some() || fore.is_some() {
            return Under {
                faces: Vector3::UP,
                height: back.unwrap_or_else(heel).max(fore.unwrap_or_else(tip)),
            };
        }
        let mid = (ankle + toes) / 2.0;
        let h = self.ground_at(mid.x, mid.z, self.body_y);
        let slope = |x: f32, z: f32| {
            let far = self.ground_at(mid.x + x, mid.z + z, h);
            let near = self.ground_at(mid.x - x, mid.z - z, h);
            ((far - near) / (2.0 * ROUND)).clamp(-1.0, 1.0)
        };
        let (gx, gz) = (slope(ROUND, 0.0), slope(0.0, ROUND));
        let n = unit(Vector3::new(-gx, 1.0, -gz));
        let tip = tip() - gx * (toes.x - ankle.x) - gz * (toes.z - ankle.z);
        let low = [ankle, mid, toes].map(|at| low(self.rails, at, LOW_UNDER));
        // As far from a slope as from the flat, across it: higher over it.
        Under {
            faces: n,
            height: heel().max(tip)
                + (ankle.y - self.body_y) * (1.0 / n.y - 1.0)
                + low.into_iter().fold(0.0, f32::max),
        }
    }

    /// What turns `foot`, as it is `placed`, up about its ankle until its toes at `toes` are out of the slope, flat on it
    /// at most: the clip points them down as it lifts the heel, and the slope tilts that further.
    fn toes_out(
        &self,
        foot: &Foot,
        placed: Transform3D,
        toes: Vector3,
        to_world: Transform3D,
    ) -> Basis {
        let points = toes - placed.origin;
        let n = unit(to_world.basis.inverse() * (Basis::from_quaternion(foot.tilt) * Vector3::UP));
        let rest = foot.rest_from_ankle;
        let ahead = unit(foot.ahead - n * foot.ahead.dot(n));
        let flat = ahead * rest.x.hypot(rest.z) + n * rest.y;
        let up = arc(unit(points), unit(flat));
        let part = |share: f32| Basis::from_quaternion(slerp(Quaternion::IDENTITY, up, share));
        let stands = foot.rest.y * to_world.basis.get_scale().y;
        let mut share: f32 = 0.0;
        while share < 1.0 {
            let at = to_world * (placed.origin + part(share) * points);
            let tread = self.tread_at(at.x, at.z);
            let on = tread.unwrap_or_else(|| self.ground_at(at.x, at.z, self.body_y));
            if at.y >= on + stands {
                break;
            }
            share += 0.2;
        }
        part(share.min(1.0))
    }

    fn ground_at(&self, x: f32, z: f32, near: f32) -> f32 {
        match &self.world {
            Some(world) => world.ground(x, z, near),
            None => self
                .script
                .call(&[x.to_variant(), z.to_variant(), near.to_variant()])
                .to(),
        }
    }

    fn tread_at(&self, x: f32, z: f32) -> Option<f32> {
        self.world.as_ref()?.tread(x, z, self.body_y)
    }
}

/// How high a log lies at `at`, were it `wide` metres wider on each side; `rails`: each one's two ends.
fn low(rails: &[Vector2], at: Vector3, wide: f32) -> f32 {
    let here = Vector2::new(at.x, at.z);
    rails.as_chunks::<2>().0.iter().fold(0.0, |most, ends| {
        let along = ends[1] - ends[0];
        let share = (here - ends[0]).dot(along) / along.length_squared().max(1e-12);
        let off = here.distance_to(ends[0] + along * share.clamp(0.0, 1.0)) - RAIL_HALF - wide;
        most.max(RAIL_TOP * (1.0 - smoothstep(0.0, 0.05, off)))
    })
}

/// How far `q` turns, half a turn at most.
fn angle(q: Quaternion) -> f32 {
    let full = 2.0 * q.w.clamp(-1.0, 1.0).acos();
    full.min(TAU - full)
}

fn limit(v: Vector3, most: f32) -> Vector3 {
    let length = v.length();
    if length > most {
        v * (most / length)
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_is_high_over_it_and_nothing_beside_it() {
        let rails = [Vector2::new(0.0, 0.0), Vector2::new(2.0, 0.0)];
        let low = |x, z, wide| low(&rails, Vector3::new(x, 9.0, z), wide);
        assert_eq!(low(1.0, 0.0, 0.0), RAIL_TOP);
        assert_eq!(low(1.0, 0.5, 0.0), 0.0);
        assert_eq!(low(3.0, 0.0, 0.0), 0.0, "past its end");
        assert_eq!(low(1.0, 0.5, 0.5), RAIL_TOP, "a wide foot is on it");
    }

    #[test]
    fn no_log_or_one_of_no_length_is_no_trouble() {
        let at = Vector3::ZERO;
        assert_eq!(low(&[], at, 0.0), 0.0);
        assert_eq!(low(&[Vector2::ZERO; 2], at, 0.0), RAIL_TOP);
        assert_eq!(low(&[Vector2::ONE; 2], at, 0.0), 0.0);
    }

    #[test]
    fn a_turn_is_at_most_half_a_turn() {
        let q = Quaternion::from_axis_angle(Vector3::UP, 1.2);
        let other = Quaternion::new(-q.x, -q.y, -q.z, -q.w);
        assert!((angle(q) - 1.2).abs() < 1e-3);
        assert!((angle(other) - 1.2).abs() < 1e-3);
        assert_eq!(angle(Quaternion::IDENTITY), 0.0);
    }

    #[test]
    fn a_length_is_kept_to_its_most() {
        let v = Vector3::new(3.0, 0.0, 4.0);
        assert_eq!(limit(v, 6.0), v);
        assert!((limit(v, 1.0).length() - 1.0).abs() < 1e-5);
        assert_eq!(limit(Vector3::ZERO, 0.0), Vector3::ZERO);
    }
}
