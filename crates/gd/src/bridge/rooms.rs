//! What the room and stairs tools are answered: the plan as a dictionary, and the lines the HUD says.

use godot::prelude::*;
use terrier_sim::level::Level;
use terrier_sim::path::Reach;
use terrier_sim::{
    Access, BlockKind, DigError, Dir, DugRoom, MORE_WAYS, MoreWay, OrderId, OrderKind, Outlet,
    OutletOf, Place, Pos, RoomAccess, RoomError, RoomPlan, RoomState, RoomWish, RoomWork, Sim,
    WayKind, World, is_well, ladder_stop_reason,
};

use crate::tool::{Tool, ladder_levels};
use crate::{dict, dir_vector, to_pos, to_v3i};

/// The lowest and highest corner blocks of a room of `height` levels, its floor the rectangle from
/// `from` to `to` on `from`'s level.
pub(super) fn room_corners(from: Vector3i, to: Vector3i, height: i32) -> (Pos, Pos) {
    (
        Pos::new(from.x.min(to.x), from.y, from.z.min(to.z)),
        Pos::new(from.x.max(to.x), from.y + height - 1, from.z.max(to.z)),
    )
}

/// The access asked for a room (`TerrierSim::check_room`).
/// `up` and `more` as `TerrierSim::check_room` takes them.
pub(super) fn room_wish(
    sim: &Sim,
    low: Pos,
    high: Pos,
    access: &GString,
    at: Vector3i,
    (up, more, entry): (i32, &Array<Vector4i>, Vector3i),
) -> RoomWish {
    let mut ways = [None; MORE_WAYS];
    for (way, asked) in ways.iter_mut().zip(more.iter_shared()) {
        *way = Some(MoreWay {
            kind: if asked.z == 1 {
                Access::Stairs
            } else {
                Access::Ladder
            },
            at: Pos::new(asked.x, low.y, asked.y),
            levels: asked.w,
        });
    }
    let stairs = (sim.room_access(low, high))
        .is_some_and(|a| matches!(a.kind, Access::Stairs | Access::Spiral));
    RoomWish {
        access: match access.to_string().as_str() {
            "stairs" => Some(Access::Stairs),
            "spiral" => Some(Access::Spiral),
            // Said of a room that has stairs, a ladder is one more way.
            _ if stairs => Some(Access::Ladder),
            _ => None,
        },
        at: (at.y >= 0).then_some(to_pos(at)),
        up,
        entry: (entry.y >= 0).then_some(to_pos(entry)),
        more: ways,
    }
}

/// The ways out `wish` asks for besides its access, as `TerrierSim::check_room` takes them.
pub(super) fn more_asked(wish: &RoomWish) -> Array<Vector4i> {
    let ways = wish.more.iter().flatten();
    ways.map(|w| {
        let kind = i32::from(w.kind == Access::Stairs);
        Vector4i::new(w.at.x, w.at.z, kind, w.levels)
    })
    .collect()
}

/// The room `ordered`, as GDScript names it (-1: none), while it is not finished.
pub(super) fn room_ordered(sim: &Sim, reaches: &[Reach], ordered: i64) -> Option<RoomWork> {
    sim.room_ordered(OrderId(u64::try_from(ordered).ok()?), reaches)
}

/// The room `ordered` (-1: none), or the one planned in its place since, that has `low` in it.
pub(super) fn room_work(sim: &Sim, reaches: &[Reach], ordered: i64, low: Pos) -> Option<RoomWork> {
    if ordered < 0 {
        return None;
    }
    room_ordered(sim, reaches, ordered)
        .or_else(|| sim.room_ordered(sim.ordered_room_at(low)?, reaches))
}

/// The stairs a spiral alone was ordered as, `{cell, levels}` as `check_stairs` takes them, from the end dwarves walk to, else the one in the
/// open, else its foot; empty for a room.
pub(super) fn stairs_of(world: &World, work: &RoomWork, reaches: &[Reach]) -> VarDictionary {
    let (low, high) = (work.low, work.high);
    if work.wish.access != Some(Access::Spiral) || !is_well(low, high) {
        return dict(&[]);
    }
    let walked = |y: i32| {
        (low.x - 1..=high.x + 1)
            .flat_map(|x| (low.z - 1..=high.z + 1).map(move |z| Pos::new(x, y, z)))
            .any(|p| reaches.iter().any(|r| r.contains(p)))
    };
    let (at_top, at_foot) = (walked(high.y), walked(low.y));
    let opens = |y: i32| {
        (low.x..=high.x)
            .flat_map(|x| (low.z..=high.z).map(move |z| Pos::new(x, y, z)))
            .any(|p| !world.is_full(p))
    };
    let open = opens(high.y) && !opens(low.y);
    let down = !at_foot && (at_top || open);
    let levels = high.y - low.y;
    let cell = Pos::new(low.x, if down { high.y } else { low.y }, low.z);
    dict(&[
        ("cell", to_v3i(cell).to_variant()),
        ("levels", (if down { -levels } else { levels }).to_variant()),
    ])
}

/// How a room ordered gets on, and its tone.
pub(super) fn work_text(work: &RoomWork) -> (String, &'static str) {
    match work.state {
        RoomState::Dug(1) => ("Being dug by a dwarf".into(), "good"),
        RoomState::Dug(n) => (format!("Being dug by {n} dwarves"), "good"),
        RoomState::Waits => ("Waiting for a free dwarf".into(), "wait"),
        RoomState::NoStone => ("Needs stones, none left: dig rock".into(), "wait"),
        RoomState::WayOrdered => ("Waiting for its way in to be dug".into(), "wait"),
        RoomState::NoWayIn => ("No way in: nobody can get there".into(), "bad"),
        RoomState::Stuck(why) => (format!("Stuck: {why}"), "bad"),
    }
}

/// ". Way in: a ladder, 2 levels up", when the plan digs one; or that it has none.
pub(super) fn way_in_text(plan: &RoomPlan) -> String {
    if plan.shut {
        return ". No way in found: dig one to it".into();
    }
    let Some(way) = &plan.way_in else {
        return String::new();
    };
    // Stairs that go on from the room's own are told as one, from its floor up.
    let own = if plan.stairs_go_on() {
        (plan.access.as_ref()).map_or(0, |a| a.rises.len())
    } else {
        0
    };
    let n = way.blocks.len() + own;
    let many = if n == 1 { "" } else { "s" };
    match way.kind {
        WayKind::Gallery => format!(". Way in: a gallery, {n} block{many} long"),
        WayKind::Ladder => format!(". Way in: a ladder, {n} level{many} up"),
        WayKind::Stairs => format!(". Way in: stairs, {n} level{many} up"),
    }
}

/// What the section says first of a room laid out, and its tone: "good", "wait" or "bad".
pub(super) fn verdict(plan: &Result<RoomPlan, RoomError>) -> (String, &'static str) {
    let plan = match plan {
        Ok(plan) => plan,
        Err(RoomError::Open) => return ("Dug. Pull its edges to change it".into(), "good"),
        Err(why) => return (format!("Cannot be: {why}"), "bad"),
    };
    let n = plan.steps.len();
    let tone = if plan.shut { "wait" } else { "good" };
    let text = format!("Ready: {n} order{}", if n == 1 { "" } else { "s" });
    (text + &way_in_text(plan), tone)
}

/// Whether what is planned from `low` to `high` is a stairwell, no room.
pub(super) fn well(low: Pos, high: Pos, plan: &RoomPlan) -> bool {
    is_well(low, high)
        && plan
            .access
            .as_ref()
            .is_some_and(|a| a.kind == Access::Spiral)
}

/// The side of the room from `low` to `high` its access' `foot` is on.
fn wall_of(low: Pos, high: Pos, foot: Pos) -> Dir {
    match () {
        () if foot.x > high.x => Dir::PlusX,
        () if foot.x < low.x => Dir::MinusX,
        () if foot.z > high.z => Dir::PlusZ,
        () => Dir::MinusZ,
    }
}

/// What the room tool says of the room from `low` to `high`, `plan` as the sim answers
/// (`TerrierSim::check_room`).
pub(super) fn room_answer(
    sim: &Sim,
    low: Pos,
    high: Pos,
    plan: &Result<RoomPlan, RoomError>,
) -> VarDictionary {
    let over = levels_over(sim.world(), low, high);
    let as_is = *plan == Err(RoomError::Open);
    let there = as_is.then(|| sim.room_access(low, high)).flatten();
    let access = (plan.as_ref().ok().and_then(|p| p.access.as_ref())).or(there.as_ref());
    // A spiral of before stays as it is: nothing of it is laid out.
    let access = access.filter(|a| a.kind != Access::OldSpiral);
    let blocks = |wanted: fn(OrderKind) -> bool| -> Array<Vector3i> {
        (plan.iter().flat_map(|p| &p.steps))
            .filter(|s| wanted(s.1))
            .map(|s| to_v3i(s.0))
            .collect()
    };
    let way: Array<Vector3i> = (access.iter().flat_map(|a| &a.blocks))
        .map(|&p| to_v3i(p))
        .collect();
    let kind = access.map_or("", |a| match a.kind {
        Access::Ladder => "ladder",
        Access::Stairs => "stairs",
        Access::Spiral => "spiral",
        Access::OldSpiral => "",
    });
    let foot = access.map_or(Vector3i::ZERO, |a| to_v3i(a.foot));
    let wall = (access.filter(|a| a.kind != Access::Spiral))
        .map_or(Vector3i::ZERO, |a| dir_vector(wall_of(low, high, a.foot)));
    let rises: Array<Vector3i> = (access.iter().flat_map(|a| &a.rises))
        .map(|&d| dir_vector(d))
        .collect();
    let landings: Array<Vector3i> = (access.iter().flat_map(|a| &a.landings))
        .map(|&p| to_v3i(p))
        .collect();
    let well = plan.as_ref().is_ok_and(|p| well(low, high, p));
    let way_in = plan.as_ref().ok().and_then(|p| p.way_in.as_ref());
    let entry: Array<Vector3i> = (way_in.iter().flat_map(|w| &w.blocks))
        .map(|&p| to_v3i(p))
        .collect();
    let entry_kind = way_in.map_or("", |w| match w.kind {
        WayKind::Gallery => "gallery",
        WayKind::Ladder => "ladder",
        WayKind::Stairs => "stairs",
    });
    let entry_rise = way_in
        .and_then(|w| w.rise)
        .map_or(Vector3i::ZERO, dir_vector);
    let more: Array<VarDictionary> = (plan.iter().flat_map(|p| &p.more))
        .map(|w| {
            let way: Array<Vector3i> = w.blocks.iter().map(|&p| to_v3i(p)).collect();
            let rises: Array<Vector3i> = w.rises.iter().map(|&d| dir_vector(d)).collect();
            dict(&[
                ("foot", to_v3i(w.foot).to_variant()),
                ("wall", dir_vector(wall_of(low, high, w.foot)).to_variant()),
                ("way", way.to_variant()),
                ("rises", rises.to_variant()),
            ])
        })
        .collect();
    let outlets: Array<VarDictionary> = (plan.iter())
        .flat_map(|p| sim.outlets(low, high, p))
        .map(|o| outlet_answer(&o))
        .collect();
    let (verdict, tone) = verdict(plan);
    dict(&[
        ("outlets", outlets.to_variant()),
        ("more", more.to_variant()),
        ("ordered", (-1i64).to_variant()),
        ("mends", false.to_variant()),
        ("down", 0i32.to_variant()),
        ("tall", 0i32.to_variant()),
        ("entry", entry.to_variant()),
        ("entry_kind", entry_kind.to_variant()),
        ("entry_rise", entry_rise.to_variant()),
        (
            "goes_on",
            (plan.as_ref().is_ok_and(RoomPlan::stairs_go_on)).to_variant(),
        ),
        ("verdict", verdict.to_variant()),
        ("tone", tone.to_variant()),
        ("ok", plan.is_ok().to_variant()),
        ("low", to_v3i(low).to_variant()),
        ("high", to_v3i(high).to_variant()),
        ("access", kind.to_variant()),
        ("foot", foot.to_variant()),
        ("wall", wall.to_variant()),
        ("way", way.to_variant()),
        ("rises", rises.to_variant()),
        ("landings", landings.to_variant()),
        ("well", well.to_variant()),
        ("over", over.to_variant()),
        ("as_is", as_is.to_variant()),
        ("laid", blocks(OrderKind::builds).to_variant()),
        (
            "text",
            room_text(sim, low, high, over, plan, access).to_variant(),
        ),
    ])
}

/// Where a way out comes out: `{part, at, towards, place, leads}`, `part` as the section names it ("access", "entry", "way:i").
pub(super) fn outlet_answer(outlet: &Outlet) -> VarDictionary {
    let part = match outlet.of {
        OutletOf::Access => "access".to_string(),
        OutletOf::WayIn => "entry".to_string(),
        OutletOf::More(i) => format!("way:{i}"),
    };
    let towards = outlet.towards.map_or(Vector3i::ZERO, dir_vector);
    dict(&[
        ("part", part.to_variant()),
        ("at", to_v3i(outlet.at).to_variant()),
        ("towards", towards.to_variant()),
        ("place", place_text(outlet.place, outlet.at.y).to_variant()),
        ("leads", (outlet.place != Place::Nowhere).to_variant()),
    ])
}

/// "outside, on grass (level 6)".
fn place_text(place: Place, level: i32) -> String {
    let level = Level(level);
    match place {
        Place::Outside(BlockKind::Grass) => format!("outside, on grass (level {level})"),
        Place::Outside(BlockKind::Dirt) => format!("outside, on dirt (level {level})"),
        Place::Outside(_) => format!("outside, on rock (level {level})"),
        Place::Room => format!("in the room on level {level}"),
        Place::Gallery => format!("in a tunnel on level {level}"),
        Place::Nowhere => format!("stops in the ground at level {level}"),
    }
}

/// Has `answer` say that the room is too high for the ground it is in, and what could be instead (`Sim::room_that_fits`): `down`, how many
/// levels lower, and `tall`, how high; 0 for `tall` when nothing could.
pub(super) fn too_high(answer: &mut VarDictionary, low: Pos, high: Pos, fit: Option<(i32, i32)>) {
    let levels = |n: i32| format!("go down {n} level{}", if n == 1 { "" } else { "s" });
    let what = match fit {
        Some((down, tall)) if tall == high.y - low.y + 1 => levels(down),
        Some((0, tall)) => format!("{tall} high at most here"),
        Some((down, tall)) => format!("{}, {tall} high at most", levels(down)),
        None => "no ground left over it, nor room for it lower down".into(),
    };
    let (down, tall) = fit.unwrap_or_default();
    answer.set("down", down);
    answer.set("tall", tall);
    answer.set("verdict", format!("Too high: {what}"));
    answer.set(
        "text",
        format!("Room: {}, too high: {what}", room_size(low, high)),
    );
}

/// The fewest whole levels of ground over the blocks of a room's top level, up to open air.
fn levels_over(world: &World, low: Pos, high: Pos) -> i32 {
    (low.z..=high.z)
        .flat_map(|z| (low.x..=high.x).map(move |x| Pos::new(x, high.y + 1, z)))
        .map(|p| {
            (0..)
                .take_while(|&k| world.is_full(p.offset(0, k, 0)))
                .count() as i32
        })
        .min()
        .unwrap_or(0)
}

/// A room dug, as `room_at` tells it.
pub(super) fn room_dict(room: &DugRoom) -> VarDictionary {
    let access = match room.access.as_ref().map(|a| a.kind) {
        Some(Access::Stairs) => "stairs",
        Some(Access::Spiral) => "spiral",
        _ => "",
    };
    let text = room_size(room.low, room.high)
        + &room_access(room.low, room.high, room.access.as_ref(), "");
    dict(&[
        ("low", to_v3i(room.low).to_variant()),
        ("high", to_v3i(room.high).to_variant()),
        ("access", access.to_variant()),
        ("text", text.to_variant()),
    ])
}

/// "6 × 5, 4 high".
pub(super) fn room_size(low: Pos, high: Pos) -> String {
    format!(
        "{} × {}, {} high",
        high.x - low.x + 1,
        high.z - low.z + 1,
        high.y - low.y + 1
    )
}

/// Whether the plan walls the room's old ladder up.
pub(super) fn walls_up(plan: &RoomPlan) -> bool {
    (plan.steps.last()).is_some_and(|s| s.1 == OrderKind::Fill)
}

/// The stones the plan lays.
pub(super) fn stones_to_lay(plan: &RoomPlan) -> usize {
    plan.steps.iter().filter(|s| s.1.builds()).count()
}

/// "; 6 stones to lay", and whether the colony has them: rock dug meanwhile gives more.
pub(super) fn stones_for(sim: &Sim, laid: usize) -> String {
    match (laid, sim.stones() as usize) {
        (0, _) => String::new(),
        (1, 0) => "; 1 stone to lay, none there: dig rock".to_owned(),
        (n, there) if there < n => format!("; {n} stones to lay, only {there} there: dig rock"),
        (1, _) => "; 1 stone to lay".to_owned(),
        (n, _) => format!("; {n} stones to lay"),
    }
}

/// The levels of the room's old ladder the plan takes down.
pub(super) fn ladder_gone(plan: &RoomPlan) -> usize {
    (plan.steps.iter())
        .filter(|s| s.1 == OrderKind::TakeLadder)
        .count()
}

/// ", a ladder in its east wall": the access of the room from `low` to `high`, `new` before its name.
fn room_access(low: Pos, high: Pos, access: Option<&RoomAccess>, new: &str) -> String {
    let Some(access) = access else {
        return String::new();
    };
    let wall = match wall_of(low, high, access.foot) {
        Dir::PlusX => "east",
        Dir::MinusX => "west",
        Dir::PlusZ => "south",
        Dir::MinusZ => "north",
    };
    match access.kind {
        Access::Ladder => format!(", a {new}ladder in its {wall} wall"),
        Access::Stairs if access.rises.len() == access.blocks.len() => {
            format!(", {new}stairs straight out through its {wall} wall")
        }
        Access::Stairs => format!(", {new}stairs up to a door in its {wall} wall"),
        Access::Spiral => {
            let top = Level(access.landings.last().map_or(high.y, |p| p.y));
            format!(", a {new}spiral up to level {top}")
        }
        Access::OldSpiral => ", its old spiral".into(),
    }
}

/// The room tool's readout (`TerrierSim::check_room`).
fn room_text(
    sim: &Sim,
    low: Pos,
    high: Pos,
    over: i32,
    plan: &Result<RoomPlan, RoomError>,
    access: Option<&RoomAccess>,
) -> String {
    let size = format!("Room: {}", room_size(low, high));
    let plan = match plan {
        Ok(plan) => plan,
        Err(RoomError::Open) => {
            return format!("{size}, dug{}", room_access(low, high, access, ""));
        }
        Err(why) => return format!("{size}: {why}"),
    };
    if well(low, high, plan) {
        return format!(
            "Stairwell: from level {} up to level {}",
            Level(low.y),
            Level(high.y)
        );
    }
    let laid = stones_to_lay(plan);
    let stones = stones_for(sim, laid);
    let old = if ladder_gone(plan) > 0 {
        ", the old ladder taken down"
    } else if walls_up(plan) {
        ", the old ladder walled up"
    } else if (plan.steps.iter()).any(|s| s.1 == OrderKind::Dig && sim.world().is_step(s.0)) {
        ", the old stairs taken away"
    } else {
        ""
    };
    let access = room_access(low, high, access, if laid > 0 { "new " } else { "" });
    format!(
        "{size}, {over} level{} over it{access}{old}{stones}{}",
        if over == 1 { "" } else { "s" },
        way_in_text(plan)
    )
}

/// The ladder tool's readout, armed at level `armed` with the map at `shown` (`steps`, `tried`
/// as `Sim::check_ladder` gives them, on `world`): "Ladder · level 7 → 3 · 4 levels", or how many
/// of them and why it stops, "Ladder · level 7 → 5 · 2 of 4 levels; stops at level 5: open air
/// under level 4" (`ladder_stop_reason`); when not one level would be carved, the refusal a click
/// gives, "Can't carve a ladder: open air under level 6" (as a click placing it there would); at
/// its own level, how to set the depth. Levels are named as the HUD names them.
pub(super) fn ladder_text<T>(
    world: &World,
    armed: i32,
    shown: i32,
    steps: &[(Pos, OrderKind)],
    tried: &[(Pos, Result<T, DigError>)],
) -> String {
    let (levels, up) = ladder_levels(armed, shown);
    let start = Level(armed);
    if levels == 0 {
        return format!("Ladder · level {start}: PgDn / PgUp to set the depth");
    }
    let given = ladder_levels_given(steps, tried) as i32;
    let why = match tried.last() {
        Some(&(p, Err(e))) => Some(ladder_stop_reason(world, p, e)),
        _ => None,
    };
    if given == 0 {
        let why = why.unwrap_or_else(|| "no level to carve".to_owned());
        return format!("Can't {}: {why}", Tool::Ladder.verb());
    }
    let reach = Level(if up { armed + given } else { armed - given });
    let count = if given == levels {
        format!("{levels} level{}", if levels == 1 { "" } else { "s" })
    } else {
        format!("{given} of {levels} levels")
    };
    let mut text = format!("Ladder · level {start} → {reach} · {count}");
    if let Some(why) = why {
        text += &format!("; stops at level {reach}: {why}");
    }
    text
}

/// How many of `steps`, tried as `tried` says (`Sim::check_ladder`), are ladder levels taken.
pub(super) fn ladder_levels_given<T>(
    steps: &[(Pos, OrderKind)],
    tried: &[(Pos, Result<T, DigError>)],
) -> usize {
    (tried.iter())
        .filter(|(p, r)| r.is_ok() && steps.iter().any(|(q, k)| q == p && k.is_ladder()))
        .count()
}
