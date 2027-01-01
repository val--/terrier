//! `FacePoses`: the poses of a face's bones (face_layer.gd), blended onto a skeleton. The script chooses how much of each
//! shows; the sums are done here, as every dwarf in sight has his face posed each frame.

use godot::classes::Skeleton3D;
use godot::prelude::*;
use std::collections::HashMap;

use crate::turns::{about, orthonormal, rotation, unit};

/// A turn (a rotation vector, degrees) about a bone's head and a move, in the skeleton's axes, from rest.
#[derive(Clone, Copy, Default)]
struct Delta {
    turn: Vector3,
    shift: Vector3,
}

struct FaceBone {
    bone: i32,
    /// At rest in the skeleton.
    rest: Transform3D,
    /// The eye that turns it, a lid, among `eyes`.
    eye: Option<usize>,
    jaw: bool,
}

struct Eye {
    bone: i32,
    rest: Basis,
}

/// Made by `set_up`.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct FacePoses {
    /// The head, which bears them all, at rest.
    head: Transform3D,
    head_back: Transform3D,
    bones: Vec<FaceBone>,
    eyes: Vec<Eye>,
    /// By its name, a pose's bones (of `bones`) and what it does to each.
    poses: HashMap<GString, Vec<(usize, Delta)>>,
    /// The most the jaw turns (degrees), and how much of an eye's turn its lids follow.
    jaw_most: f32,
    lid_follow: f32,
}

#[godot_api]
impl FacePoses {
    /// `bones`: the face's, name to index in `skel`, children of `head`; `poses`: name to {bone: [turn, move]} (`Delta`). The eyeballs stay the clip's.
    #[func]
    fn set_up(
        &mut self,
        skel: Gd<Skeleton3D>,
        head: i32,
        bones: VarDictionary,
        poses: VarDictionary,
        jaw_most: f32,
        lid_follow: f32,
    ) {
        self.head = skel.get_bone_global_rest(head);
        self.head_back = self.head.affine_inverse();
        self.jaw_most = jaw_most;
        self.lid_follow = lid_follow;
        let named: Vec<(String, i32)> = bones
            .iter_shared()
            .typed::<GString, i32>()
            .map(|(n, b)| (n.to_string(), b))
            .collect();
        let sides = ["L_", "R_"];
        let eye_of = |side: &str| named.iter().find(|(n, _)| *n == format!("{side}Eyeball"));
        let eyed: Vec<&str> = sides.into_iter().filter(|s| eye_of(s).is_some()).collect();
        self.eyes = eyed
            .iter()
            .filter_map(|s| eye_of(s))
            .map(|&(_, bone)| Eye {
                bone,
                rest: skel.get_bone_global_rest(bone).basis,
            })
            .collect();
        let posed: Vec<&(String, i32)> = named
            .iter()
            .filter(|(n, _)| !n.ends_with("_Eyeball"))
            .collect();
        self.bones = posed
            .iter()
            .map(|(name, bone)| FaceBone {
                bone: *bone,
                rest: skel.get_bone_global_rest(*bone),
                eye: eyed.iter().position(|side| {
                    *name == format!("{side}LidUpper") || *name == format!("{side}LidLower")
                }),
                jaw: name == "Jaw",
            })
            .collect();
        self.poses = poses
            .iter_shared()
            .typed::<GString, VarDictionary>()
            .map(|(pose, turns)| {
                let deltas = turns.iter_shared().typed::<GString, VarArray>();
                let deltas = deltas.filter_map(|(bone, e)| {
                    let at = posed.iter().position(|(n, _)| *n == bone.to_string())?;
                    let delta = Delta {
                        turn: e.at(0).to(),
                        shift: e.at(1).to(),
                    };
                    Some((at, delta))
                });
                (pose, deltas.collect())
            })
            .collect();
    }

    /// Poses the face of `skel`: each of `amounts`, a pose's name to how much of it shows, added up.
    #[func]
    fn lay(&self, mut skel: Gd<Skeleton3D>, amounts: VarDictionary) {
        let mut now = vec![Delta::default(); self.bones.len()];
        for (pose, much) in amounts.iter_shared() {
            let much = much.try_to_relaxed::<f32>().unwrap_or(0.0);
            let known = self.poses.get(&pose.stringify());
            for (i, delta) in known.into_iter().flatten() {
                now[*i].turn += delta.turn * much;
                now[*i].shift += delta.shift * much;
            }
        }
        // The eyes' turns on the head at rest, which their lids follow.
        let eyes: Vec<Vector3> = self
            .eyes
            .iter()
            .map(|eye| {
                let pose = Basis::from_quaternion(skel.get_bone_pose_rotation(eye.bone));
                turn_vector(rotation(self.head.basis * pose * eye.rest.inverse())) * self.lid_follow
            })
            .collect();
        for (b, mut delta) in self.bones.iter().zip(now) {
            if b.jaw && delta.turn.length() > self.jaw_most {
                delta.turn = unit(delta.turn) * self.jaw_most;
            }
            if let Some(eye) = b.eye {
                delta.turn += eyes[eye];
            }
            let angle = delta.turn.length();
            let turned = if angle > 1e-6 {
                about(unit(delta.turn), angle) * b.rest.basis
            } else {
                b.rest.basis
            };
            let at = self.head_back * (b.rest.origin + delta.shift);
            skel.set_bone_pose_position(b.bone, at);
            let own = orthonormal(self.head_back.basis * turned).get_quaternion();
            skel.set_bone_pose_rotation(b.bone, own);
        }
    }
}

/// `q` as a rotation vector, in degrees.
fn turn_vector(q: Quaternion) -> Vector3 {
    let axis = Vector3::new(q.x, q.y, q.z);
    let angle = 2.0 * axis.length().atan2(q.w);
    if angle > 1e-5 {
        unit(axis) * angle.to_degrees()
    } else {
        Vector3::ZERO
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rotation_vector_gives_its_turn_back() {
        let axis = unit(Vector3::new(1.0, 2.0, -0.5));
        let v = turn_vector(Quaternion::from_axis_angle(axis, 0.3));
        assert!((v - axis * 0.3_f32.to_degrees()).length() < 1e-3);
        assert_eq!(turn_vector(Quaternion::IDENTITY), Vector3::ZERO);
    }
}
