//! Where the dwarves who share a cell or a flight of stairs are drawn: beside one another, and off the walls.

use terrier_sim::Pos;

/// How far, in blocks, each dwarf is drawn aside, so that two dwarves in one cell, passing
/// through one or swapping two, brush past each other instead of merging (the 3D view only: the
/// sim is unchanged). `feet`: each one's shown feet; `going`: the way he moves (x, z), zero when he stands.
/// Each pair on one level closer than a cell is pushed apart, one the opposite way of the other, across the way one
/// goes past the other, by what lacks for `ABREAST` between them as they pass: to the side each passes on, or, head on,
/// the lower index to his right; but those already `drawn` aside from each other stay so: at a corner two that walked together
/// changed sides, through each other. (Each across his own way, a turning or a standing one was walked through.) The push eases
/// in from a cell apart to full at `SIDE_FULL`, and out the same way; several add up to at most `SIDE_STEP`. One who is `down`, asleep or at
/// his meal, stays where he is: who passes him goes all the way round, `PAST_DOWN` at most.
pub(super) fn side_offsets(
    feet: &[[f32; 3]],
    going: &[[f32; 2]],
    drawn: &[[f32; 2]],
    down: &[bool],
    stairs: &[Option<Climb>],
) -> Vec<[f32; 2]> {
    /// Two dwarves side by side, their arms by them, in blocks.
    const ABREAST: f32 = 0.66;
    /// The most one is drawn aside: his shoulder is then at his cell's edge.
    const SIDE_STEP: f32 = ABREAST / 2.0;
    const PAST_DOWN: f32 = 0.5;
    /// Distances (horizontal, in blocks): no push from a cell apart, full push from here in.
    const SIDE_FULL: f32 = 0.5;
    const SIDE_NONE: f32 = 1.0;
    /// They pass on the side they are on from this far off each other's way.
    const OFF: f32 = 0.15;
    /// The same as they are drawn.
    const DRAWN_OFF: f32 = 0.1;
    /// Feet further apart than this in height are on different levels.
    const SAME_LEVEL: f32 = 0.75;
    let smoothstep = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mut aside = vec![[0.0_f32; 2]; feet.len()];
    let mut most = vec![SIDE_STEP; feet.len()];
    for i in 0..feet.len() {
        for j in i + 1..feet.len() {
            if let (Some(a), Some(b)) = (stairs[i], stairs[j])
                && a.up != b.up
            {
                continue; // `stair_lanes`
            }
            let away = [feet[i][0] - feet[j][0], feet[i][2] - feet[j][2]];
            let apart = away[0].hypot(away[1]);
            if (feet[j][1] - feet[i][1]).abs() >= SAME_LEVEL || apart >= SIDE_NONE {
                continue;
            }
            // The way one goes past the other; the same way both, or both standing: that way, or x.
            let mut past = [going[i][0] - going[j][0], going[i][1] - going[j][1]];
            if past == [0.0, 0.0] {
                past = going[i];
            }
            if past == [0.0, 0.0] {
                past = [1.0, 0.0];
            }
            let long = past[0].hypot(past[1]);
            let across = [-past[1] / long, past[0] / long];
            // How far apart they pass: the same all along two straight ways.
            let off = away[0] * across[0] + away[1] * across[1];
            // Together the same way, on the side of the world they are on, not of their way: turning back or round a corner, they went
            // through each other to change sides.
            let together = going[i] == going[j] && going[i] != [0.0, 0.0];
            let shown = off
                + (drawn[i][0] - drawn[j][0]) * across[0]
                + (drawn[i][1] - drawn[j][1]) * across[1];
            let side = if shown.abs() > DRAWN_OFF {
                shown.signum()
            } else if off.abs() > OFF {
                off.signum()
            } else if together && across[0] + 0.5 * across[1] < 0.0 {
                -1.0
            } else {
                1.0
            };
            let weight = 1.0 - smoothstep(SIDE_FULL, SIDE_NONE, apart);
            let push = side * weight * (ABREAST - side * off).clamp(0.0, 2.0 * SIDE_STEP) / 2.0;
            let (mine, his) = match (down[i], down[j]) {
                (true, false) => (0.0, 2.0),
                (false, true) => (2.0, 0.0),
                _ => (1.0, 1.0),
            };
            for (who, share) in [(i, mine), (j, his)] {
                if share > 1.0 {
                    most[who] = PAST_DOWN;
                }
            }
            for k in 0..2 {
                aside[i][k] += across[k] * push * mine;
                aside[j][k] -= across[k] * push * his;
            }
        }
    }
    for (a, most) in aside.iter_mut().zip(most) {
        let far = a[0].hypot(a[1]);
        if far > most {
            *a = a.map(|v| v * most / far);
        }
    }
    aside
}

/// A dwarf on his way up or down stairs.
#[derive(Clone, Copy)]
pub(super) struct Climb {
    pub(super) up: bool,
    /// The way he goes, level, 1 long.
    pub(super) way: [f32; 2],
    /// Round the post of a spiral.
    pub(super) winds: bool,
}

/// How far each dwarf who takes stairs is drawn aside for those who come the other way: each keeps to his right, from before they meet until
/// they are past, so that all who go up are on one side and all who go down on the other. `None` for one who meets nobody there. Those who go the
/// same way are one behind the other (`Sim::headway`).
pub(super) fn stair_lanes(feet: &[[f32; 3]], stairs: &[Option<Climb>]) -> Vec<Option<[f32; 2]>> {
    const LANE: f32 = 0.33;
    /// Up a spiral, the right is by its post, where there is more room than by the wall.
    const BY_POST: f32 = 0.36;
    /// Whole from this far, none from there, in blocks, the climb counted.
    const WHOLE: f32 = 1.0;
    const NONE: f32 = 1.9;
    (0..feet.len())
        .map(|i| {
            let me = stairs[i]?;
            let near = (0..feet.len())
                .filter(|&j| stairs[j].is_some_and(|other| other.up != me.up))
                .map(|j| {
                    let by = [0, 1, 2].map(|k| feet[i][k] - feet[j][k]);
                    (by[0] * by[0] + by[1] * by[1] + by[2] * by[2]).sqrt()
                })
                .fold(NONE, f32::min);
            let t = ((NONE - near) / (NONE - WHOLE)).clamp(0.0, 1.0);
            let far = if me.winds && me.up { BY_POST } else { LANE };
            let much = far * t * t * (3.0 - 2.0 * t);
            (much > 0.0).then_some([-me.way[1] * much, me.way[0] * much])
        })
        .collect()
}

/// What is left of `aside` for a dwarf whose feet are at `feet`, for the middle of him to stay `WALL_ROOM` off the blocks beside him that are
/// `full`: passing another in a winding stair or at a corner, he was pushed into the rock. Never more than `aside`, nor the other way.
pub(super) fn off_the_walls(
    full: impl Fn(Pos) -> bool,
    feet: [f32; 3],
    aside: [f32; 2],
) -> [f32; 2] {
    const WALL_ROOM: f32 = 0.22;
    let cell = [feet[0], feet[1] + 0.5, feet[2]].map(|v| v.floor() as i32);
    let ways = [aside[0], aside[1]].map(|v| if v < 0.0 { -1 } else { 1 });
    let shut = |x: i32, z: i32| full(Pos::new(cell[0] + x, cell[1], cell[2] + z));
    // How far he may go that way before the next cell's side.
    let room = [(feet[0], cell[0]), (feet[2], cell[2])].map(|(at, low)| at - low as f32);
    let most: [f32; 2] = std::array::from_fn(|k| {
        let left = if ways[k] < 0 { room[k] } else { 1.0 - room[k] };
        (left - WALL_ROOM).clamp(0.0, aside[k].abs())
    });
    let mut kept = aside.map(f32::abs);
    if shut(ways[0], 0) {
        kept[0] = most[0];
    }
    if shut(0, ways[1]) {
        kept[1] = most[1];
    }
    if shut(ways[0], ways[1]) && kept[0] > most[0] && kept[1] > most[1] {
        // Round its edge the way that takes the least off.
        let k = usize::from(kept[1] - most[1] < kept[0] - most[0]);
        kept[k] = most[k];
    }
    [kept[0] * ways[0] as f32, kept[1] * ways[1] as f32]
}
