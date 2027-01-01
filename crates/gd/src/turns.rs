//! Turning a skeleton's bones, for what poses the dwarves after their clips (`FootPlacement`, `Posture`, clearance.gd): limbs that reach
//! for a point. Godot's own sums, but a bone of no length or turned to nowhere stays as it is instead of stopping the game.

use godot::classes::Skeleton3D;
use godot::prelude::*;

/// The most a knee folds (degrees).
const KNEE_FOLDS: f32 = 142.0;

/// What the scripts call of it.
#[derive(GodotClass)]
#[class(no_init, base=Object)]
pub struct Limbs {}

#[godot_api]
impl Limbs {
    /// How far bone `b` is turned from its rest, in the skeleton's axes.
    #[func]
    fn turned_from_rest(skel: Gd<Skeleton3D>, b: i32) -> Quaternion {
        turned_from_rest(&skel, b)
    }

    /// How far round the upper arm its forearm bends (`posture::hinge_off`).
    #[func]
    fn hinge_off(skel: Gd<Skeleton3D>, ids: VarArray, to: Vector3, side: f32) -> f32 {
        let ids = [0, 1, 2].map(|i| ids.at(i).to::<i32>());
        crate::posture::hinge_off(&skel, ids, to, side)
    }

    /// Arm `ids` (shoulder, elbow, hand) reaches `to`, its elbow on the side it is on, folded no closer than `folds` and straight but for `slack`.
    #[func]
    fn bend_arm(mut skel: Gd<Skeleton3D>, ids: VarArray, to: Vector3, folds: f32, slack: f32) {
        let ids = [0, 1, 2].map(|i| ids.at(i).to::<i32>());
        arm(&mut skel, ids, to, folds, slack);
    }
}

pub fn get(skel: &Gd<Skeleton3D>, bone: i32) -> Transform3D {
    skel.get_bone_global_pose(bone)
}

pub fn turned_from_rest(skel: &Gd<Skeleton3D>, b: i32) -> Quaternion {
    let rest = orthonormal(skel.get_bone_global_rest(b).basis);
    (orthonormal(get(skel, b).basis) * rest.transposed()).get_quaternion()
}

/// How far `b` is turned, whatever its scale.
pub fn rotation(b: Basis) -> Quaternion {
    orthonormal(b).get_quaternion()
}

/// A turn of `degrees` about `axis`, one long.
pub fn about(axis: Vector3, degrees: f32) -> Basis {
    Basis::from_axis_angle(axis, degrees.to_radians())
}

pub fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Turns thigh and calf so the ankle reaches `target` (as near as the leg allows), the knee
/// a hinge: it bends about the thigh's own axis only, turned out by `out` (degrees), and forwards. Not in the
/// plane the leg is in: standing, it is so straight that its knee is a little behind.
pub fn leg(skel: &mut Gd<Skeleton3D>, [thigh, calf, foot]: [i32; 3], target: Vector3, out: f32) {
    if out != 0.0 {
        // turned in the hip, with all the leg
        let mut pose = get(skel, thigh);
        pose.basis = Basis::from_axis_angle(Vector3::UP, out.to_radians()) * pose.basis;
        skel.set_bone_global_pose(thigh, pose);
    }
    let [a, b, c] = [thigh, calf, foot].map(|bone| get(skel, bone).origin);
    let (l1, l2) = (a.distance_to(b), b.distance_to(c));
    let to = target - a;
    let folded = (l1 * l1 + l2 * l2 + 2.0 * l1 * l2 * KNEE_FOLDS.to_radians().cos()).sqrt();
    let d = to.length().min(l1 + l2 - 1e-4).max(folded);
    let dir = unit(to);
    let hinge = Basis::from_quaternion(turned_from_rest(skel, thigh)) * Vector3::BACK; // Z: to his right
    let mut bend = hinge.cross(dir);
    if bend.length() < 1e-5 {
        bend = (b - a).cross(Vector3::RIGHT);
    }
    let along = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let knee = a + dir * along + unit(bend) * (l1 * l1 - along * along).max(0.0).sqrt();
    aim(skel, thigh, b - a, knee - a);
    let [b, c] = [calf, foot].map(|bone| get(skel, bone).origin);
    aim(skel, calf, c - b, a + dir * d - b);
}

pub fn arm(skel: &mut Gd<Skeleton3D>, ids: [i32; 3], to: Vector3, folds: f32, slack: f32) {
    let at = ids.map(|bone| get(skel, bone).origin);
    let (upper, fore) = (at[0].distance_to(at[1]), at[1].distance_to(at[2]));
    let way = to - at[0];
    let far = way
        .length()
        .min(upper + fore - slack)
        .max((upper - fore).abs() + folds);
    let way = unit(way);
    let elbow = at[1] - at[0];
    let pole = unit(elbow - way * elbow.dot(way));
    let along = (upper * upper - fore * fore + far * far) / (2.0 * far);
    let bends = (upper * upper - along * along).max(0.0).sqrt();
    aim(skel, ids[0], elbow, way * along + pole * bends);
    let [bent, hand] = [ids[1], ids[2]].map(|bone| get(skel, bone).origin);
    aim(skel, ids[1], hand - bent, at[0] + way * far - bent);
}

/// Turns `bone` by what takes `from` to `to`.
pub fn aim(skel: &mut Gd<Skeleton3D>, bone: i32, from: Vector3, to: Vector3) {
    if from.length() < 1e-6 || to.length() < 1e-6 {
        return;
    }
    let mut pose = get(skel, bone);
    pose.basis = Basis::from_quaternion(arc(unit(from), unit(to))) * pose.basis;
    skel.set_bone_global_pose(bone, pose);
}

/// `v` one long; zero stays zero.
pub fn unit(v: Vector3) -> Vector3 {
    let length = v.length();
    if length > 0.0 { v / length } else { v }
}

pub fn orthonormal(b: Basis) -> Basis {
    let x = unit(b.col_a());
    let y = b.col_b();
    let y = unit(y - x * x.dot(y));
    let z = b.col_c();
    let z = unit(z - x * x.dot(z) - y * y.dot(z));
    Basis::from_cols(x, y, z)
}

/// The shortest turn from `a` to `b`, both one long.
pub fn arc(a: Vector3, b: Vector3) -> Quaternion {
    let d = a.dot(b);
    if d < -1.0 + 1e-5 {
        // half a turn, about anything across it
        let side = if a.x.abs() < 0.9 {
            Vector3::RIGHT
        } else {
            Vector3::UP
        };
        let axis = unit(a.cross(side));
        return Quaternion::new(axis.x, axis.y, axis.z, 0.0);
    }
    let c = a.cross(b);
    let s = ((1.0 + d) * 2.0).sqrt();
    whole(Quaternion::new(c.x / s, c.y / s, c.z / s, s * 0.5))
}

/// From `a` to `b`, the short way, by `share`.
pub fn slerp(a: Quaternion, b: Quaternion, share: f32) -> Quaternion {
    let dot = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
    let (dot, side) = if dot < 0.0 { (-dot, -1.0) } else { (dot, 1.0) };
    let (of_a, of_b) = if 1.0 - dot > 1e-5 {
        let turn = dot.acos();
        let sin = turn.sin();
        (
            ((1.0 - share) * turn).sin() / sin,
            (share * turn).sin() / sin,
        )
    } else {
        (1.0 - share, share)
    };
    let of_b = of_b * side;
    whole(Quaternion::new(
        of_a * a.x + of_b * b.x,
        of_a * a.y + of_b * b.y,
        of_a * a.z + of_b * b.z,
        of_a * a.w + of_b * b.w,
    ))
}

fn whole(q: Quaternion) -> Quaternion {
    let length = (q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w).sqrt();
    Quaternion::new(q.x / length, q.y / length, q.z / length, q.w / length)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Vector3, b: Vector3) -> bool {
        a.distance_to(b) < 1e-4
    }

    #[test]
    fn an_arc_takes_one_way_to_the_other() {
        let ways = [
            Vector3::UP,
            Vector3::DOWN,
            Vector3::RIGHT,
            unit(Vector3::new(1.0, 2.0, -3.0)),
            unit(Vector3::new(-1.0, -2.0, 3.0)),
        ];
        for a in ways {
            for b in ways {
                let turned = Basis::from_quaternion(arc(a, b)) * a;
                assert!(near(turned, b), "{a} to {b}: {turned}");
            }
        }
    }

    #[test]
    fn half_an_arc_is_half_way() {
        let whole = arc(Vector3::RIGHT, Vector3::UP);
        let half = Basis::from_quaternion(slerp(Quaternion::IDENTITY, whole, 0.5));
        assert!(near(
            half * Vector3::RIGHT,
            unit(Vector3::new(1.0, 1.0, 0.0))
        ));
        // The same turn told the other way round.
        let other = Quaternion::new(-whole.x, -whole.y, -whole.z, -whole.w);
        let same = Basis::from_quaternion(slerp(Quaternion::IDENTITY, other, 0.5));
        assert!(near(same * Vector3::RIGHT, half * Vector3::RIGHT));
    }

    #[test]
    fn nothing_has_no_way() {
        assert_eq!(unit(Vector3::ZERO), Vector3::ZERO);
    }
    #[test]
    fn a_scaled_basis_keeps_its_turn() {
        let turned = about(Vector3::UP, 30.0);
        let scaled = Basis::from_cols(
            turned.col_a() * 2.0,
            turned.col_b() * 0.01,
            turned.col_c() * 5.0,
        );
        let b = orthonormal(scaled);
        assert!(near(b.col_a(), turned.col_a()));
        assert!(near(b.col_b(), turned.col_b()));
        assert!(near(b.col_c(), turned.col_c()));
        let flat = Basis::from_cols(Vector3::ZERO, Vector3::UP, Vector3::BACK);
        assert!(orthonormal(flat).col_a().is_finite(), "nothing wide");
    }
}
