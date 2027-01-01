//! The engine-neutral half of the bridge, shared by both views: owns the simulation, turns
//! frame time into fixed ticks, takes orders, answers dig checks, interpolates dwarf poses and
//! keeps what changed until a view asks. It also holds the view state both views share: the
//! shown level (the 2D map's level, the 3D cutaway's) and the order tool. Knows nothing about
//! meshes, rays or the 2D map.
//!
//! Everything the views read is the sim one clock fraction (`FixedClock::alpha`) after its latest
//! tick: the hit timer, the activity, and the move under way carried that far along (a move always
//! runs to its end, so that is exactly where the next tick puts it). One moment for all of them, so
//! the dig clip never starts while the walk to the dig is still shown.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use godot::prelude::*;
use terrier_sim::level::Level;
use terrier_sim::path::{Reach, ladder_mouth, standing_position};
use terrier_sim::worldgen::{DEFAULT_SIZE, Land, SMALLEST, check_size};
use terrier_sim::{
    Access, Activity, Block, BlockKind, ChunkPos, DIG_HIT_TICKS, DigError, Dir, DugRoom, Dwarf,
    DwarfId, Event, FixedClock, HUNGER_FULL, ItemKind, MORE_WAYS, MoreWay, MoveKind, Movement,
    ObjectKind, OrderId, OrderKind, Outlet, OutletOf, Pace, Pastime, Place, Pos, ROOM_HEIGHTS,
    RoomAccess, RoomError, RoomPlan, RoomState, RoomWish, RoomWork, SLEEP_FULL, START_DWARVES,
    STEP_TICKS, Sim, StockpileError, TICKS_PER_SECOND, TREE_LEVELS, TickReport, WELL_HEIGHTS,
    WayKind, Why, World, in_sight, is_floor, is_well, ladder_steps, ladder_stop_reason,
    tree_height, tree_variant, wall_column,
};

use crate::blocked::{self, Obstacle};
use crate::buried;
use crate::dig_check::DigCheckCache;
use crate::hit;
use crate::mesher::{self, RAMP_HIGH, RAMP_LOW, SIDE_SHADE};
use crate::palette::{TREE_BARK, TREE_LEAVES, block_color, jitter, wall_color};
use crate::pit;
use crate::save_file::{self, Header};
use crate::side::{Depths, Facing};
use crate::sites::{Shown, beside, room_site, sites};
use crate::slice;
use crate::stairs::{Stairs, to_surface, ways};
use crate::tiles::{Area, TileStamps};
use crate::tool::{
    Ramp, RampChoice, RampFit, Tool, flight_order, flights, ladder_levels, links, ramp_fit,
    stairs_start,
};
use crate::{dict, dir_vector, floor_centre, ramp_vector, to_pos, to_v3i};

/// At most this many ticks per frame; a longer stall drops time instead of bursting.
const MAX_TICKS_PER_FRAME: u32 = 8;

/// The world until `new_game` or `load_game`: nobody plays it, and the whole of a larger one would be thrown away. It is still there as the
/// game quits on an argument refused.
const FIRST: Pos = SMALLEST;

#[derive(GodotClass)]
#[class(base=Node)]
pub struct TerrierSim {
    /// World seed; setting it generates a new world, with as many dwarves.
    #[export]
    #[var(set)]
    seed: i64,
    sim: Sim,
    clock: FixedClock,
    facing: Vec<Vector3>,
    /// Hover feedback asks every frame; this keeps its dig check from re-running the path search.
    dig_check: DigCheckCache,
    /// Chunks changed since the 3D view last took them (all of them for a new world).
    changed_chunks: BTreeSet<ChunkPos>,
    /// The ground over each column (`slice::roof`), row by row, as the game began.
    grounds: Vec<i32>,
    /// Bumped on every block change, every reveal (a found cavern changes no block), every tree
    /// felled and every stockpile change.
    world_version: u64,
    /// The surface level of every column at a `world_version` (`view_depths`).
    tops: Option<(u64, Vec<i32>)>,
    /// What the side view shows, whichever row it is at (`side_view`).
    side_depths: Option<Depths>,
    /// The orders' marks as main.gd was last told of them (`changed_marks`).
    marks: BTreeMap<Pos, Mark>,
    /// Per tile of map columns, the `world_version` of the last change that can show in it: the
    /// 2D map and the 3D level cut redraw the tiles whose stamp moved (`tiles`).
    tiles: TileStamps,
    /// Bumped whenever items appear, move or go, for the 3D view's pebbles (`item_pebbles`).
    items_version: u64,
    /// The level both views show: what a dwarf standing at this height sees (see `slice`). The
    /// 2D map always shows it; the 3D view cuts the world there in level mode.
    view_level: i32,
    /// The order a click gives, in both views.
    tool: Tool,
    /// Needs on (the game's default), or off for this game and every new one (`set_needs`).
    needs: bool,
    /// Hidden caverns in this game's world and every new one's (`set_caverns`); none by default.
    caverns: bool,
    /// How the lowland of every new game's world lies (`new_game`), this one's too but for a game loaded: a save does not say.
    land: Land,
    /// For the stairs tool: the cell last asked about (`tool_order`), up or down, and the ramp
    /// proposed there (`stairs::ways`). Kept while the cursor stays on that cell and the sim accepts it, so the
    /// preview does not turn under a still cursor as dwarves walk; R turns it (`turn_ramp`).
    ramp_choice: Option<(Pos, Ramp, RampChoice)>,
    base: Base<Node>,
}

/// What the mark of an order shows (`TerrierSim::order_marks`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mark {
    rise: Vector3i,
    carve: bool,
    ladder: Vector3i,
    lay: bool,
    wall: bool,
    smooth: bool,
    wind: i32,
    cleared: i32,
}

impl Mark {
    fn dict(&self, block: Pos) -> VarDictionary {
        dict(&[
            ("block", to_v3i(block).to_variant()),
            ("rise", self.rise.to_variant()),
            ("carve", self.carve.to_variant()),
            ("ladder", self.ladder.to_variant()),
            ("lay", self.lay.to_variant()),
            ("wall", self.wall.to_variant()),
            ("smooth", self.smooth.to_variant()),
            ("wind", self.wind.to_variant()),
            ("cleared", self.cleared.to_variant()),
        ])
    }
}

impl TerrierSim {
    fn marks_now(&self) -> BTreeMap<Pos, Mark> {
        let world = self.sim.world();
        let mut marks: BTreeMap<Pos, Mark> = (self.sim.designations())
            .map(|(p, carve)| {
                let mark = Mark {
                    rise: carve.map_or_else(|| ramp_vector(world, p), dir_vector),
                    carve: carve.is_some(),
                    ladder: Vector3i::ZERO,
                    lay: false,
                    wall: false,
                    smooth: false,
                    wind: 0,
                    cleared: 1,
                };
                (p, mark)
            })
            .collect();
        for task in self.sim.tasks() {
            let Some(mark) = marks.get_mut(&task.target) else {
                continue;
            };
            if let Some(wall) = task.kind.ladder_wall() {
                mark.ladder = dir_vector(wall);
            }
            if let Some(wind) = task.kind.winding() {
                mark.rise = dir_vector(wind.way);
                mark.wind = 1 + i32::from(wind.high);
            }
            mark.lay |= task.kind.builds();
            mark.smooth |= task.kind == OrderKind::Smooth;
            mark.wall |= matches!(task.kind, OrderKind::Smooth | OrderKind::Dig)
                && world.is_full(task.target);
        }
        marks
    }
}

#[godot_api]
impl INode for TerrierSim {
    fn init(base: Base<Node>) -> Self {
        let mut this = Self {
            seed: 42,
            sim: Sim::with_size(42, FIRST, START_DWARVES, false),
            clock: FixedClock::default(),
            facing: Vec::new(),
            dig_check: DigCheckCache::default(),
            changed_chunks: BTreeSet::new(),
            grounds: Vec::new(),
            world_version: 0,
            tops: None,
            side_depths: None,
            marks: BTreeMap::new(),
            tiles: TileStamps::new(Pos::new(0, 0, 0), 0), // reset_view_state sizes it
            items_version: 0,
            view_level: 0,
            tool: Tool::Dig,
            needs: true,
            caverns: false,
            land: Land::Broken,
            ramp_choice: None,
            base,
        };
        this.reset_view_state();
        this
    }
}

#[godot_api]
impl TerrierSim {
    #[func]
    fn set_seed(&mut self, seed: i64) {
        if seed != self.seed {
            self.seed = seed;
            self.restart(self.sim.world().size(), self.sim.dwarves().len());
        }
    }

    /// Starts a new game on the same seed and world size with `count` dwarves (at least one;
    /// otherwise an error, and nothing changes).
    #[func]
    fn set_dwarf_count(&mut self, count: i64) {
        match usize::try_from(count) {
            Ok(count) if count > 0 => {
                self.restart(self.sim.world().size(), count);
            }
            _ => godot_error!("a game needs 1 dwarf or more, not {count}"),
        }
    }

    /// Starts a new game on the same seed with as many dwarves, on a world `x` cells wide (east)
    /// and `z` deep (south), as many levels as before. Returns an empty string, or why the size
    /// is refused (`worldgen::check_size`), and then nothing changes.
    #[func]
    fn set_world_size(&mut self, x: i64, z: i64) -> GString {
        let levels = self.sim.world().size().y;
        match size_of(x, levels, z) {
            Ok(size) => {
                self.restart(size, self.sim.dwarves().len());
                GString::new()
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    /// Why a new game cannot have a world of `x` by `z` cells (`new_game`), empty when it can.
    #[func]
    fn size_refused(x: i64, z: i64) -> GString {
        size_of(x, DEFAULT_SIZE.y, z).map_or_else(|e| GString::from(e.as_str()), |_| GString::new())
    }

    /// Starts a new game, its world generated once, where each of the setters generates it again:
    /// `side.x` (east) by `side.y` (south) cells (`size_refused`), with so many `dwarves`, hidden
    /// caverns or not (`set_caverns`), on a calm lowland (`Land::Calm`) or the broken one the shots were made for.
    /// Zero, for the size or the dwarves, is the sim's own default. A call it cannot follow is an error, and nothing changes.
    #[func]
    fn new_game(&mut self, seed: i64, side: Vector2i, dwarves: i64, caverns: bool, calm: bool) {
        let side = if side == Vector2i::ZERO {
            Vector2i::new(DEFAULT_SIZE.x, DEFAULT_SIZE.z)
        } else {
            side
        };
        let size = size_of(side.x.into(), DEFAULT_SIZE.y, side.y.into());
        let (Ok(size), Ok(count)) = (size, usize::try_from(dwarves)) else {
            godot_error!("no new game with {dwarves} dwarves on {side}");
            return;
        };
        self.seed = seed;
        self.caverns = caverns;
        self.land = if calm { Land::Calm } else { Land::Broken };
        self.restart(size, if count == 0 { START_DWARVES } else { count });
    }

    /// Runs the ticks due for `delta` seconds and returns their events as dictionaries with a
    /// `type` key: `dig_hit`, `order_failed`, `cavern_found` (`at`, `blocks`),
    /// `chat_started` (dwarves `a` and `b`, `a_name`, `b_name`), `tree_felled` (`at`, its cell,
    /// and `position`, its floor centre, where the 3D view placed it). A `dig_hit` also says how
    /// to show it: the struck `face` (outward normal), the block's `kind` and its side and top
    /// `color` / `top_color` (sRGB), known even when that hit broke the block; on a tree (`tree`
    /// true), its `kind` is "Tree" and its colours the bark's and the leaves'.
    #[func]
    fn advance(&mut self, delta: f64) -> Array<VarDictionary> {
        let mut out = Array::new();
        for _ in 0..self.clock.advance(delta, MAX_TICKS_PER_FRAME) {
            let report = self.sim.tick();
            self.dig_check.note_tick(&report, &self.sim);
            if !report.changed_blocks.is_empty()
                || !report.revealed.is_empty()
                || !report.felled.is_empty()
            {
                self.world_version += 1;
                self.tiles.mark_report(&report, self.world_version);
            }
            if report.items_changed {
                self.items_version += 1;
            }
            self.changed_chunks
                .extend(report.changed_chunks.iter().copied());
            for event in &report.events {
                if let Some(d) = event_dict(event, &self.sim, &report) {
                    out.push(&d);
                }
            }
            for &at in &report.felled {
                out.push(&dict(&[
                    ("type", "tree_felled".to_variant()),
                    ("at", to_v3i(at).to_variant()),
                    ("position", floor_centre(at).to_variant()),
                ]));
            }
            // Every tick, so a move that starts and ends within one frame still turns the dwarf.
            self.update_facing();
        }
        out
    }

    /// Free time on (the game's default) or off: off, dwarves with no task stand still (the
    /// scripted shots of work).
    #[func]
    fn set_free_time(&mut self, on: bool) {
        self.sim.set_free_time(on);
    }

    /// Hidden caverns (off by default) in a new game started now on the same seed, world size and
    /// dwarf count, and in every new game after it: on, the world has sealed caverns underground
    /// and the colony knows only what it has seen (`Known`); off, it knows the whole world.
    /// Nothing happens when it is already so.
    #[func]
    fn set_caverns(&mut self, on: bool) {
        if on != self.caverns {
            self.caverns = on;
            self.restart(self.sim.world().size(), self.sim.dwarves().len());
        }
    }

    /// Whether this game's world has hidden caverns (`set_caverns`).
    #[func]
    pub fn caverns(&self) -> bool {
        self.caverns
    }

    /// Whether the colony knows every block of the world (`Sim::known`): from the start in a
    /// world without caverns, never in one with.
    #[func]
    fn knows_all(&self) -> bool {
        self.sim.known().is_complete()
    }

    /// Needs on (the game's default) or off, for this game and every new game after it (seed,
    /// dwarf count, world size): off, nobody eats or sleeps and no food lies anywhere
    /// (`Sim::set_needs`), so the debug shots of anything else run in the world they were made
    /// for. Turned back on, the next new game has its starting food again.
    #[func]
    fn set_needs(&mut self, on: bool) {
        self.needs = on;
        self.sim.set_needs(on);
        self.items_version += 1;
    }

    /// Gives a dig order. Returns an empty string on success, else the reason it was refused.
    #[func]
    fn order_dig(&mut self, block: Vector3i) -> GString {
        self.give(to_pos(block), OrderKind::Dig)
    }

    /// Gives the current tool's order on `block` (felling: on the tree in the cell over it,
    /// `Tool::target`); `rise`, for the ramp tools, is the direction the ramp rises towards (a
    /// pick's `order_rise`). Empty on success, else the reason it was refused.
    #[func]
    fn order(&mut self, block: Vector3i, rise: Vector3i) -> GString {
        let kind = match (self.tool, vector_dir(rise)) {
            (Tool::Dig, _) => OrderKind::Dig,
            (Tool::DigDown, _) => OrderKind::DigDown,
            (Tool::Fell, _) => OrderKind::Fell,
            (Tool::Smooth, _) => {
                let kind = self.smoothing(to_pos(block));
                let raw = self.raw_wall(to_pos(block));
                if kind == OrderKind::Smooth && raw.len() > 1 {
                    let given = self.sim.order_area(&raw, kind);
                    self.dig_check.invalidate();
                    let refused = given.iter().all(Result::is_err);
                    return (given[0].err().filter(|_| refused))
                        .map_or_else(GString::new, |e| (&e.to_string()).into());
                }
                let block = raw.first().copied().unwrap_or(to_pos(block));
                return self.give(block, kind);
            }
            (Tool::Fill, _) => {
                let given = self.sim.order_fill(&[to_pos(block)]);
                self.dig_check.invalidate();
                return (given[0].err()).map_or_else(GString::new, |e| (&e.to_string()).into());
            }
            // Down when there is a floor to come down it from, else up.
            (Tool::Stairs, Some(d)) => {
                let world = self.sim.world();
                if world.is_air(to_pos(block)) && links(world, (to_pos(block), d)) {
                    return self.give(to_pos(block), OrderKind::Build(d));
                }
                let from = Ramp::Down.entrance(to_pos(block), d);
                let ramp = if world.is_full(from) {
                    Ramp::Up
                } else {
                    Ramp::Down
                };
                ramp.order(d)
            }
            (Tool::Stockpile, _) => return GString::from("drag to lay out a stockpile"),
            (Tool::Ladder, _) => {
                return GString::from("click to place it, PgDn / PgUp to set its depth");
            }
            (Tool::Room, _) => return GString::from("drag over its floor"),
            (Tool::Cancel, _) => return GString::from("click or drag over orders to cancel them"),
            (_, None) => return GString::from("no direction for the ramp"),
        };
        self.give(self.tool.target(to_pos(block)), kind)
    }

    /// A dig tool's drag (or the felling tool's), from the block picked at its start to the one
    /// picked at its end: the tool's order on every block of the rectangle between them, on the
    /// start's level (felling: on every tree the map shows in it, `area`), that the sim accepts
    /// as an area (`Sim::order_area`: a click's rules, with the trap rule checked too on a block out
    /// of reach now once digging the rest makes it reachable; one no digging of it reaches waits);
    /// the others are skipped. `{ok, text, blocked}`: whether any
    /// order was given, the HUD's line, "Dig ordered on 8 of 9 blocks: a tree stands on 1" (when none
    /// was, "Can't ..." and why not on the start block, as a click there would say, or that there is
    /// nothing to fell), and the blocks something stands on (`check_area`).
    /// The cancel tool's drag, or click (`from` and `to` the same), cancels instead
    /// (`cancel_area`).
    #[func]
    fn order_area(&mut self, from: Vector3i, to: Vector3i) -> VarDictionary {
        if self.tool == Tool::Cancel {
            return self.cancel_area(from, to, true);
        }
        let Some(areas) = self.area(from, to) else {
            return dict(&[("ok", false.to_variant()), ("text", "".to_variant())]);
        };
        let start = match self.tool {
            Tool::Fill => Tool::filled(self.sim.world(), to_pos(from), self.view_level),
            tool => tool.target(to_pos(from)),
        };
        let wrong = self.wrong_tool(start);
        let mut results = Vec::new();
        for (kind, targets) in &areas {
            if *kind == OrderKind::Fill {
                results.extend(
                    (self.sim.order_fill(targets).into_iter()).map(|r| r.map(|()| OrderId(0))),
                );
            } else {
                results.extend(self.sim.order_area(targets, *kind));
            }
        }
        let targets: Vec<Pos> = areas.iter().flat_map(|(_, t)| t).copied().collect();
        let blocks = targets.len();
        let given = results.iter().filter(|r| r.is_ok()).count();
        let why_not = (targets.iter().zip(&results))
            .find(|&(&p, _)| p == start)
            .and_then(|(_, r)| r.err());
        let (name, verb) = (self.tool.name(), self.tool.verb());
        let all = self.counted(&areas, |_| true);
        let blocked = blocked_among(&targets, results.iter().map(|r| r.err()));
        let reasons = blocked::reasons(&obstacles(&blocked));
        let text = match (given, why_not) {
            (0, _) if wrong.is_some() => format!("Can't {verb}: {}", wrong.unwrap_or_default()),
            (0, Some(e)) if !blocked.is_empty() && Obstacle::of(e).is_none() => {
                format!("Can't {verb}{reasons}")
            }
            (0, Some(e)) => format!("Can't {verb}: {e}"),
            (0, None) if blocks == 0 => format!("Can't {verb}: nothing to {verb} here"),
            _ if self.tool == Tool::Fill => {
                format!(
                    "{name} ordered on {}{all}{}",
                    if given == blocks {
                        String::new()
                    } else {
                        format!("{given} of ")
                    },
                    stones_for(&self.sim, given)
                )
            }
            _ if given == blocks => format!("{name} ordered on {all}"),
            _ => format!("{name} ordered on {given} of {all}{reasons}"),
        };
        if given > 0 {
            self.dig_check.invalidate();
        }
        dict(&[
            ("ok", (given > 0).to_variant()),
            ("text", text.to_variant()),
            ("blocked", blocked_marks(&blocked).to_variant()),
        ])
    }

    /// A dig tool's drag under way: what `order_area` would give over the same rectangle
    /// (`Sim::check_area`, the same rule ordering nothing). For the drag's preview, `{given, low,
    /// high, text, blocked}`: how many blocks would take the order, the corners of the box around them
    /// (both the start block when none would), and the HUD's line, "Dig: 1 × 4, 4 blocks to dig"
    /// or "Dig: 2 × 3, nothing to dig here" (x by z); felling counts trees, "Fell: 4 × 3, 5 trees
    /// to fell". Like the release's count, it reads the unknown as the rock it looks like, so it
    /// tells nothing a click does not. `blocked`: the blocks left out because something stands on them,
    /// as `{block, what}` (`blocked::Obstacle`), which the line counts too (", 1 under a tree").
    /// The cancel tool's: what it would cancel (`cancel_area`).
    #[func]
    fn check_area(&mut self, from: Vector3i, to: Vector3i) -> VarDictionary {
        if self.tool == Tool::Cancel {
            return self.cancel_area(from, to, false);
        }
        let Some(areas) = self.area(from, to) else {
            return dict(&[("given", 0.to_variant()), ("text", "".to_variant())]);
        };
        let mut results = Vec::new();
        for (kind, targets) in &areas {
            let reaches = self.dig_check.reaches(&self.sim);
            results.extend(if *kind == OrderKind::Fill {
                self.sim.check_fill(targets, reaches)
            } else {
                self.sim.check_area(targets, *kind, reaches)
            });
        }
        let targets: Vec<Pos> = areas.iter().flat_map(|(_, t)| t).copied().collect();
        let taken: Vec<Pos> = (targets.iter().zip(&results))
            .filter(|(_, r)| r.is_ok())
            .map(|(&p, _)| p)
            .collect();
        let (mut low, mut high) = (from, from);
        if let Some(&first) = taken.first() {
            (low, high) = (to_v3i(first), to_v3i(first));
            for p in &taken {
                low = Vector3i::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
                high = Vector3i::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
            }
        }
        let size = format!("{}: {}", self.tool.name(), drag_size(from, to));
        let verb = self.tool.verb();
        // Refused together: one reason for all.
        let trapping = self.tool == Tool::Fill && results.contains(&Err(DigError::WouldTrap));
        let text = match taken.len() {
            0 if trapping => format!("{size}: {}", DigError::WouldTrap),
            n if self.tool == Tool::Fill && n > 0 => {
                format!(
                    "{size}, {} to fill{}",
                    self.counted(&areas, |p| taken.contains(&p)),
                    stones_for(&self.sim, n)
                )
            }
            0 => match self.wrong_tool(to_pos(from)) {
                Some(why) => format!("{size}, {why}"),
                None => format!("{size}, nothing to {verb} here"),
            },
            _ => format!(
                "{size}, {} to {verb}",
                self.counted(&areas, |p| taken.contains(&p))
            ),
        };
        let blocked = blocked_among(&targets, results.iter().map(|r| r.err()));
        let text = text + &blocked::readout(&obstacles(&blocked));
        dict(&[
            ("given", (taken.len() as i64).to_variant()),
            ("low", low.to_variant()),
            ("high", high.to_variant()),
            ("text", text.to_variant()),
            ("blocked", blocked_marks(&blocked).to_variant()),
        ])
    }

    /// The ladder tool armed on the map cell `cell` (at the level it was armed on), the map shown
    /// at `level`: what a click would order (`Sim::check_ladder` of `ladder_steps`, linking the two
    /// levels, `tool::ladder_levels`). For the preview and the readout, `{given, steps, low, high,
    /// stop, text}`: how many steps would be ordered (levels and the dig at one end) and their
    /// blocks (the 3D preview draws a box over each), the lowest and highest ladder block it would
    /// have (`low` over `high` when none), the block where it stops (only when it stops) and the
    /// HUD's line (`ladder_text`).
    #[func]
    fn check_ladder(&mut self, cell: Vector3i, level: i32) -> VarDictionary {
        let (steps, tried) = self.ladder(cell, level, false);
        let carved = || {
            (tried.iter())
                .filter(|(p, r)| r.is_ok() && steps.iter().any(|(q, k)| q == p && k.is_ladder()))
                .map(|(p, _)| p.y)
        };
        let given: Array<Vector3i> = (tried.iter())
            .filter(|(_, r)| r.is_ok())
            .map(|&(p, _)| to_v3i(p))
            .collect();
        let mut d = dict(&[
            ("given", (given.len() as i64).to_variant()),
            ("steps", given.to_variant()),
            ("low", carved().min().unwrap_or(1).to_variant()),
            ("high", carved().max().unwrap_or(0).to_variant()),
            (
                "text",
                ladder_text(self.sim.world(), cell.y, level, &steps, &tried).to_variant(),
            ),
        ]);
        if let Some(&(p, Err(_))) = tried.last() {
            d.set("stop", to_v3i(p));
        }
        d
    }

    /// The ladder tool's click once armed (see `check_ladder`): orders the ladder
    /// (`Sim::order_ladder`: nothing when not one level passes). `{ok, text}`: whether any step
    /// was ordered, and the HUD's line: "Ordered: " and the preview's readout, or the preview's
    /// refusal as it is.
    #[func]
    fn order_ladder(&mut self, cell: Vector3i, level: i32) -> VarDictionary {
        let (steps, tried) = self.ladder(cell, level, true);
        let ok = ladder_levels_given(&steps, &tried) > 0;
        let text = ladder_text(self.sim.world(), cell.y, level, &steps, &tried);
        let text = if ok { format!("Ordered: {text}") } else { text };
        if ok {
            self.dig_check.invalidate();
        }
        dict(&[("ok", ok.to_variant()), ("text", text.to_variant())])
    }

    /// The least and the most levels of the room whose floor is the rectangle from `from` to `to` (`ROOM_HEIGHTS`), or of
    /// the stairwell it is with a "spiral" for its `access` and 2 by 2 cells (`WELL_HEIGHTS`).
    #[func]
    fn room_heights(from: Vector3i, to: Vector3i, access: GString) -> Vector2i {
        let (low, high) = room_corners(from, to, 1);
        let (least, most) = if access == "spiral" && is_well(low, high) {
            WELL_HEIGHTS
        } else {
            ROOM_HEIGHTS
        };
        Vector2i::new(least, most)
    }

    /// The room tool: a room of `height` levels whose floor is the rectangle from `from` to `to`, on
    /// `from`'s level (`Sim::check_room`), ordering nothing. `access`: "stairs", "spiral" (2 by 2 cells: a stairwell alone), or "" for a ladder where it needs
    /// one; `at`: the cell round it, on its floor's level, nearest which the ladder or the stairs' door is to be, or the one of least x and z of a spiral's four
    /// (under the world: anywhere). `{ok, low, high, access, foot, wall, way, rises, landings, well, over, text}`: its
    /// lowest and highest corner blocks, the access it gets ("ladder", "stairs", "spiral" or ""), the cell of its wall on the
    /// floor's level (a spiral's of least x and z), the way to that wall (zero for a spiral), the blocks of the ladder or of the flights and their
    /// door (a spiral's last landing) from the lowest up, the way each flight rises, a spiral's landings, whether it is a stairwell, how many levels of ground are left over it, and the HUD's line, "Room: 5 × 4, 3 high, 5 levels over it, a ladder in its east wall", or why not.
    /// `up`: how many levels over its top one its ladder goes on, or its spiral comes out (0: as it does best). `more`: its other ways out, each
    /// `(x, z, kind, levels)`, the cell of its wall, 0 a ladder or 1 stairs, and how many levels up; `entry`: the cell round it nearest which its way in
    /// is to start when it needs one (under the world: anywhere). They are answered as `more`, `{foot, wall, way, rises}` each.
    /// `ordered`: the room ordered it takes the place of, -1 for none. `verdict` and `tone` ("good", "wait", "bad") say whether it can be; `down` and
    /// `tall`, for one too high, how many levels lower and how high it could be (`too_high`).
    #[func]
    #[allow(clippy::too_many_arguments)] // called from GDScript, one value each
    fn check_room(
        &mut self,
        from: Vector3i,
        to: Vector3i,
        height: i32,
        access: GString,
        at: Vector3i,
        ordered: i64,
        up: i32,
        more: Array<Vector4i>,
        entry: Vector3i,
    ) -> VarDictionary {
        let (low, high) = room_corners(from, to, height);
        let wish = room_wish(&self.sim, low, high, &access, at, (up, &more, entry));
        let reaches = self.dig_check.reaches(&self.sim);
        let Some(work) = room_work(&self.sim, reaches, ordered, low) else {
            let plan = (self.sim).check_room_with(low, high, wish, reaches);
            let mut answer = room_answer(&self.sim, low, high, &plan);
            if matches!(plan, Err(RoomError::NoRoof(_))) && !is_well(low, high) {
                let stays = self.sim.room_at(low).is_some();
                let fit = (self.sim).room_that_fits(low, high, wish, stays, reaches);
                too_high(&mut answer, low, high, fit);
            }
            return answer;
        };
        let plan = (self.sim).check_room_change(work.id, low, high, wish, reaches);
        let mut answer = room_answer(&self.sim, low, high, &plan);
        answer.set("ordered", work.id.0 as i64);
        // Laid out as it was ordered, and getting on: nothing to order again.
        let lost = matches!(work.state, RoomState::NoWayIn | RoomState::Stuck(_));
        let same = (work.low, work.high, work.wish.access) == (low, high, wish.access)
            && (wish.at.is_none() || wish.at == work.wish.at)
            && (wish.up, wish.more) == (work.wish.up, work.wish.more)
            && (wish.entry.is_none() || wish.entry == work.wish.entry);
        if same && (!lost || plan.is_err()) {
            let (text, tone) = work_text(&work);
            answer.set("as_is", true);
            answer.set("tone", tone);
            answer.set("verdict", text.clone());
            answer.set("text", format!("Room: {}. {text}", room_size(low, high)));
        } else if let (true, Ok(plan)) = (same, &plan) {
            answer.set("mends", true);
            let (why, _) = work_text(&work);
            answer.set(
                "verdict",
                format!(
                    "{why}{}",
                    way_in_text(plan).replace("Way in", "To be added")
                ),
            );
            answer.set("tone", "wait");
        }
        answer
    }

    /// The rooms ordered and not finished: `{id, low, high, access, at, left, total, tone, text}`: `access` and `at` as
    /// `check_room` takes them, `text` how it gets on ("Being dug by 2 dwarves"), `tone` "good", "wait" or "bad".
    #[func]
    fn rooms_ordered(&mut self) -> Array<VarDictionary> {
        let reaches = self.dig_check.reaches(&self.sim);
        let world = self.sim.world();
        (self.sim.rooms_ordered(reaches).iter())
            .map(|work| {
                let (text, tone) = work_text(work);
                let access = match work.wish.access {
                    Some(Access::Stairs) => "stairs",
                    Some(Access::Spiral) => "spiral",
                    _ => "",
                };
                let at = work.wish.at.map_or(Vector3i::new(0, -1, 0), to_v3i);
                dict(&[
                    ("id", (work.id.0 as i64).to_variant()),
                    ("low", to_v3i(work.low).to_variant()),
                    ("high", to_v3i(work.high).to_variant()),
                    ("access", access.to_variant()),
                    ("at", at.to_variant()),
                    ("up", work.wish.up.to_variant()),
                    ("stairs", stairs_of(world, work, reaches).to_variant()),
                    (
                        "entry",
                        (work.wish.entry)
                            .map_or(Vector3i::new(0, -1, 0), to_v3i)
                            .to_variant(),
                    ),
                    ("more", more_asked(&work.wish).to_variant()),
                    ("left", work.left.to_variant()),
                    ("total", work.total.to_variant()),
                    ("done", work.done.to_variant()),
                    ("begun", work.begun.to_variant()),
                    ("tone", tone.to_variant()),
                    ("text", text.to_variant()),
                ])
            })
            .collect()
    }

    /// The room ordered, not finished, that has `cell` in it or on its way in; -1: none.
    #[func]
    fn ordered_room_at(&self, cell: Vector3i) -> i64 {
        (self.sim.ordered_room_at(to_pos(cell))).map_or(-1, |id| id.0 as i64)
    }

    /// The rooms begun, a block of them dug or struck, that the cancel tool from `from` to `to` (`order_area`) would leave unfinished:
    /// `{stairs, done, left}` each.
    #[func]
    fn cancel_stops(&mut self, from: Vector3i, to: Vector3i) -> Array<VarDictionary> {
        let (picked, _) = self.shown_orders(from, to);
        let reaches = self.dig_check.reaches(&self.sim);
        (self.sim.begun_with(&picked, reaches).iter())
            .map(|work| {
                let stairs =
                    work.wish.access == Some(Access::Spiral) && is_well(work.low, work.high);
                dict(&[
                    ("stairs", stairs.to_variant()),
                    ("done", work.done.to_variant()),
                    ("left", work.left.to_variant()),
                ])
            })
            .collect()
    }

    /// Cancels what is left of the room `ordered`: what to say of it.
    #[func]
    fn cancel_room(&mut self, ordered: i64) -> GString {
        let of_it = |t: &&terrier_sim::Task| t.room.is_some_and(|r| r.room.0 as i64 == ordered);
        let one = self.sim.tasks().iter().find(of_it).map(|t| t.id);
        let gone = one.map_or(0, |id| self.sim.cancel(&[id]).len());
        self.orders_dropped();
        (&format!("Room cancelled: {gone} orders dropped, what is dug stays")).into()
    }

    /// All the rooms dug, each as `room_at` tells it, the lowest first.
    #[func]
    fn dug_rooms(&self) -> Array<VarDictionary> {
        self.sim.dug_rooms().iter().map(room_dict).collect()
    }

    /// The room dug round `cell`, to be changed (`Sim::room_at`): `{low, high, access, text}`, `access` as `check_room`
    /// takes it, `text` "6 × 5, 4 high, a ladder in its east wall"; empty for none.
    #[func]
    fn room_at(&self, cell: Vector3i) -> VarDictionary {
        (self.sim.room_at(to_pos(cell))).map_or_else(|| dict(&[]), |room| room_dict(&room))
    }

    /// Orders that room, whole (`Sim::order_room`): the same answer, `text` saying so.
    #[func]
    #[allow(clippy::too_many_arguments)] // called from GDScript, one value each
    fn order_room(
        &mut self,
        from: Vector3i,
        to: Vector3i,
        height: i32,
        access: GString,
        at: Vector3i,
        ordered: i64,
        up: i32,
        more: Array<Vector4i>,
        entry: Vector3i,
    ) -> VarDictionary {
        let (low, high) = room_corners(from, to, height);
        let wish = room_wish(&self.sim, low, high, &access, at, (up, &more, entry));
        let reaches = self.dig_check.reaches(&self.sim);
        let work = room_work(&self.sim, reaches, ordered, low);
        let plan = match &work {
            Some(work) => (self.sim).change_room(work.id, low, high, wish),
            None => (self.sim).order_room(low, high, wish),
        };
        let mut answer = room_answer(&self.sim, low, high, &plan);
        if let Ok(plan) = &plan {
            self.orders_dropped(); // those of the room changed
            let (laid, gone) = (stones_to_lay(plan), ladder_gone(plan));
            let blocks = plan.steps.len() - laid - if walls_up(plan) { 0 } else { gone };
            let digs = match blocks {
                0 => String::new(),
                n => format!(", {n} block{} to dig", if n == 1 { "" } else { "s" }),
            };
            let stones = match laid {
                0 => String::new(),
                n => format!(", {n} stone{} to lay", if n == 1 { "" } else { "s" }),
            };
            let text = if well(low, high, plan) {
                format!("Stairwell ordered: {height} levels{digs}")
            } else {
                let what = if work.is_some() { "changed" } else { "ordered" };
                format!("Room {what}: {}{digs}{stones}", room_size(low, high))
            } + &way_in_text(plan);
            answer.set("text", text);
        }
        answer
    }

    /// The ground cut upright, as the colony knows it: `size.x` columns from `from` on, along x or z,
    /// by `size.y` levels up from its own, level by level. Per cell: 0 open sky, 1 open under a roof, 2
    /// outside the world, 3 to 5 a block of grass, dirt or rock, 6 to 8 a ramp in them seen from its end, 9 a
    /// ladder, 10 or 11 a ramp or a flight of stairs that rises along the cut, or back along it, 12 a spiral's treads; 16
    /// more with an order on it.
    #[func]
    fn section(&self, from: Vector3i, along_x: bool, size: Vector2i) -> PackedByteArray {
        let world = self.sim.world();
        let ordered: BTreeSet<Pos> = self.sim.designated_blocks().collect();
        let cell = |p: Pos| -> u8 {
            if !world.in_bounds(p) {
                return 2;
            }
            let order = if ordered.contains(&p) { 16 } else { 0 };
            let kind = match world.get(p) {
                BlockKind::Air if world.is_roofed(p) => return 1 + order,
                BlockKind::Air => return order,
                BlockKind::Grass => 0,
                BlockKind::Dirt => 1,
                BlockKind::Rock => 2,
            };
            let shape = if world.is_ladder(p) {
                9
            } else if world.wind(p).is_some() {
                12
            } else if let Some(rise) = world.ramp(p) {
                match (rise, along_x) {
                    (Dir::PlusX, true) | (Dir::PlusZ, false) => 10,
                    (Dir::MinusX, true) | (Dir::MinusZ, false) => 11,
                    _ => 6 + kind,
                }
            } else {
                3 + kind
            };
            shape + order
        };
        (0..size.y)
            .flat_map(|up| (0..size.x).map(move |k| (up, k)))
            .map(|(up, k)| {
                let (dx, dz) = if along_x { (k, 0) } else { (0, k) };
                cell(to_pos(from).offset(dx, up, dz))
            })
            .collect()
    }

    /// What is dug before or behind a section (`section`), per cell of it: how many `step`s off the plane of `from` the nearest is, plus one, over
    /// `rows` of them; 0 for none (`aside::dug_aside`).
    #[func]
    fn dug_aside(
        &self,
        from: Vector3i,
        along_x: bool,
        size: Vector2i,
        step: Vector3i,
        rows: i32,
    ) -> PackedByteArray {
        let along = if along_x { (1, 0) } else { (0, 1) };
        crate::aside::dug_aside(
            self.sim.world(),
            self.sim.known(),
            to_pos(from),
            along,
            (size.x, size.y),
            (step.x, step.z),
            rows,
        )
        .into()
    }

    /// The whole colony seen from the side, looking to the north turned by `turn` quarters clockwise, with the ground of the row through the cell
    /// `at` (x, z) (`side::side_view`): RGB pixels, a column of the world each and the highest level first, coloured by `palette` (`side::Seen`,
    /// in order).
    #[func]
    fn side_view(&mut self, turn: i32, at: Vector2i, palette: PackedColorArray) -> PackedByteArray {
        let world = self.sim.world();
        let size = world.size();
        let facing = Facing::of_turn(turn);
        let ground = |p: Pos| self.grounds[(p.z * size.x + p.x) as usize];
        let mut depths = (self.side_depths.take())
            .filter(|depths| depths.facing == facing)
            .unwrap_or_else(|| Depths::new(size, ground, facing));
        depths.sync(world, self.sim.known(), ground, &self.tiles);
        let at = Pos::new(at.x, 0, at.y);
        let seen = depths.view(world, ground, at, self.blocks_to_dig());
        self.side_depths = Some(depths);
        let colors: Vec<[u8; 3]> = (palette.as_slice().iter())
            .map(|c| [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8))
            .collect();
        (seen.chunks(facing.extent(size).0 as usize).rev().flatten())
            .flat_map(|&s| colors.get(s as usize).copied().unwrap_or_default())
            .collect()
    }

    /// The cell x, z dug or to dig nearest the row through `at` (x, z), at `cell` (column, level) of that side view; (-1, -1) for none.
    #[func]
    fn side_place(&self, turn: i32, cell: Vector2i, at: Vector2i) -> Vector2i {
        let world = self.sim.world();
        crate::side::place_of(
            world,
            self.sim.known(),
            |p| self.grounds[(p.z * world.size().x + p.x) as usize],
            Facing::of_turn(turn),
            (cell.x, cell.y),
            Pos::new(at.x, 0, at.y),
            self.blocks_to_dig(),
        )
        .map_or(Vector2i::new(-1, -1), |p| Vector2i::new(p.x, p.z))
    }

    /// Blocks with an order, queued or in progress.
    #[func]
    fn designated_blocks(&self) -> Array<Vector3i> {
        self.sim.designated_blocks().map(to_v3i).collect()
    }

    /// The same as `{block, rise, carve, ladder, lay}`: `rise` is the direction of the ramp the block
    /// becomes (`carve` true), or of the ramp it is if it is dug out, zero for a cube dug out;
    /// `ladder`, for a ladder level to carve, the wall its ladder will stand against (a unit
    /// vector), else zero; `lay`: a stone is to be laid there, for a flight of stairs when `carve` is true too. For a quarter of a spiral
    /// staircase, `wind` is 1 or, for the upper half of a level, 2 (else 0), and `rise` the way one leaves it.
    /// `wall`: a wall to smooth (`smooth` too) or to dig.
    #[func]
    fn order_marks(&self) -> Array<VarDictionary> {
        (self.marks_now().iter())
            .map(|(&p, mark)| mark.dict(p))
            .collect()
    }

    /// What changed in them since the last call, or with `all`, all of them: `{gone, new}`, the blocks whose mark is another or is no more, and
    /// the marks of those that have one now, as `order_marks` tells them, with `cleared`, how many cells a ramp to carve opens (2: the block
    /// over it is to dig).
    #[func]
    fn changed_marks(&mut self, all: bool) -> VarDictionary {
        let mut now = self.marks_now();
        let over: Vec<Pos> = (now.iter())
            .filter(|(p, mark)| mark.carve && now.contains_key(&p.up()))
            .map(|(&p, _)| p)
            .collect();
        for p in over {
            now.get_mut(&p).expect("just seen").cleared = 2;
        }
        let was = std::mem::take(&mut self.marks);
        let was = if all { BTreeMap::new() } else { was };
        let gone: Array<Vector3i> = (was.iter())
            .filter(|&(p, mark)| now.get(p) != Some(mark))
            .map(|(&p, _)| to_v3i(p))
            .collect();
        let new: Array<VarDictionary> = (now.iter())
            .filter(|&(p, mark)| was.get(p) != Some(mark))
            .map(|(&p, mark)| mark.dict(p))
            .collect();
        self.marks = now;
        dict(&[("gone", gone.to_variant()), ("new", new.to_variant())])
    }

    /// The shown level (see the field).
    #[func]
    pub fn view_level(&self) -> i32 {
        self.view_level
    }

    /// Shows another level in both views, clamped to the world's height.
    #[func]
    pub fn set_view_level(&mut self, level: i32) {
        self.view_level = level.clamp(0, self.sim.world().size().y - 1);
    }

    /// The surface level around world `(x, z)`: the highest `World::surface_level` (the level
    /// just above a column's highest block) of the column there and the eight around it, so a
    /// dug hole, shaft or stair one or two blocks wide does not read as the surface. -1 outside
    /// the world.
    #[func]
    fn surface_level(&self, x: f32, z: f32) -> i32 {
        let world = self.sim.world();
        let (cx, cz) = (x.floor() as i32, z.floor() as i32);
        if world.surface_level(cx, cz).is_none() {
            return -1;
        }
        (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| (cx + dx, cz + dz)))
            .filter_map(|(x, z)| world.surface_level(x, z))
            .max()
            .unwrap_or(-1)
    }

    /// The level `y` as the player reads it: 0 the meadow, "+4" in the hills, "−3" under it.
    #[func]
    fn level_name(&self, y: i32) -> GString {
        GString::from(&Level(y).to_string())
    }

    /// The level named 0.
    #[func]
    fn level_zero(&self) -> i32 {
        terrier_sim::level_zero()
    }

    /// The level just over the highest block of the column (x, z) alone, and that of the ground there before anything was dug; 0 outside.
    #[func]
    fn column_tops(&self, x: i32, z: i32) -> Vector2i {
        let world = self.sim.world();
        world.surface_level(x, z).map_or(Vector2i::ZERO, |top| {
            Vector2i::new(top, self.grounds()[(z * world.size().x + x) as usize])
        })
    }

    /// The level just over the lowest ground of the columns from `from` up to `to`, left out (x, z).
    #[func]
    fn lowest_ground(&self, from: Vector2i, to: Vector2i) -> i32 {
        pit::lowest_ground(self.sim.world(), (from.x, from.y), (to.x, to.y))
    }

    /// Another number when a block changed that the walls of a pit over these columns are drawn from (`pit::rim_print`).
    #[func]
    fn rim_print(&self, from: Vector2i, to: Vector2i) -> i64 {
        pit::rim_print(self.sim.world(), (from.x, from.y), (to.x, to.y)) as i64
    }

    /// The stockpile tool's drag, from the block picked at its start to the one picked at its
    /// end, on the cells on those blocks: the rectangle between them, on the start's level. A drag
    /// that starts on a stockpile cell takes the rectangle's stockpile cells out of it; any other
    /// lays its known flat floor out as stockpile and skips the rest (`Sim::designate_stockpile`).
    /// `{ok, text}`: whether the stockpile changed, and the HUD's line.
    #[func]
    fn stockpile(&mut self, from: Vector3i, to: Vector3i) -> VarDictionary {
        let cell = |b: Vector3i| to_pos(b).up();
        let (a, b) = (cell(from), cell(to));
        let cells = |n: usize| format!("{n} cell{}", if n == 1 { "" } else { "s" });
        let (ok, text) = if self.sim.in_stockpile(a) {
            let n = self.sim.remove_stockpile(a, b);
            (true, format!("Stockpile: {} taken out", cells(n)))
        } else {
            match self.sim.designate_stockpile(a, b) {
                Ok(n) => (true, format!("Stockpile: {} laid out", cells(n))),
                Err(e) => (false, format!("Stockpile dropped: {e}")),
            }
        };
        if ok {
            // The map draws the stockpile with the ground; the 3D view with the items.
            self.world_version += 1;
            let columns = Area {
                x0: a.x.min(b.x),
                z0: a.z.min(b.z),
                x1: a.x.max(b.x) + 1,
                z1: a.z.max(b.z) + 1,
            };
            self.tiles.mark(columns.columns(), self.world_version);
            self.items_version += 1;
        }
        dict(&[("ok", ok.to_variant()), ("text", text.to_variant())])
    }

    /// True when the cell on `block` is a stockpile cell: a drag from there takes cells out.
    #[func]
    fn stockpile_at(&self, block: Vector3i) -> bool {
        self.sim.in_stockpile(to_pos(block).up())
    }

    /// The stockpile's cells: where the 3D view lays a tile (each cell's floor centre).
    #[func]
    fn stockpile_tiles(&self) -> PackedVector3Array {
        self.sim
            .stockpile()
            .map(|(cell, _)| floor_centre(cell))
            .collect()
    }

    /// The tool: its index in `tool_info` (the bar's order, `Tool::ALL`; its key is index + 1).
    #[func]
    fn tool(&self) -> i64 {
        Tool::ALL.iter().position(|&t| t == self.tool).unwrap_or(0) as i64
    }

    #[func]
    fn set_tool(&mut self, index: i64) {
        match usize::try_from(index).ok().and_then(|i| Tool::ALL.get(i)) {
            Some(&t) => self.tool = t,
            None => godot_error!("no tool {index}: there are {}", Tool::ALL.len()),
        }
    }

    /// R: turns the ramp proposed on the hovered block (the last `tool_order`) to the next
    /// direction the sim accepts there, a quarter turn clockwise or more. False, and nothing
    /// changes, when there is no other one or the tool carves no ramp.
    #[func]
    fn turn_ramp(&mut self) -> bool {
        let Some((cell, ramp, now)) = self.ramp_choice.filter(|_| self.tool == Tool::Stairs) else {
            return false;
        };
        let ways = self.stairs_ways(cell, ramp);
        let at = ways.iter().position(|&w| w == now).map_or(0, |i| i + 1);
        match ways.get(at % ways.len().max(1)) {
            Some(&next) if next != now => {
                self.ramp_choice = Some((cell, ramp, next));
                true
            }
            _ => false,
        }
    }

    /// The stairs tool's click on `block`: where its stairs start and how they are laid out at first, `{cell, levels, turn}` as `check_stairs`
    /// takes them: the ramp the hover shows.
    #[func]
    fn stairs_from(&mut self, block: Vector3i) -> VarDictionary {
        let cell = stairs_start(to_pos(block), self.view_level);
        let (ramp, choice) = self.stairs_proposed(cell);
        let turn = (self.stairs_ways(cell, ramp).iter()).position(|&w| w == choice);
        dict(&[
            ("cell", to_v3i(cell).to_variant()),
            (
                "levels",
                (if ramp == Ramp::Up { 1i32 } else { -1 }).to_variant(),
            ),
            ("turn", (turn.unwrap_or(0) as i64).to_variant()),
        ])
    }

    /// Stairs from `cell` or the nearest cell they can go up from, up to the open air (`to_surface`): `{cell, levels, turn}`, or empty when there are
    /// none near.
    #[func]
    fn stairs_to_surface(&mut self, cell: Vector3i, ordered: i64) -> VarDictionary {
        let reaches: Vec<_> = self.dig_check.reaches(&self.sim).to_vec();
        let own = room_ordered(&self.sim, &reaches, ordered).map(|w| (w.id, w.low));
        let ramps = self.ramps_and_ordered();
        let up = |p| {
            let refused = |p, kind| self.sim.check_order(p, kind).is_err_and(|e| e.refuses());
            let at = |p| ramps(p).map(|(d, _)| d);
            ways(&self.sim, p, Ramp::Up, at, |p, kind| !refused(p, kind))
        };
        match to_surface(&self.sim, to_pos(cell), up, own, &reaches) {
            None => VarDictionary::new(),
            Some(stairs) => dict(&[
                ("cell", to_v3i(stairs.cell).to_variant()),
                ("levels", stairs.levels.to_variant()),
                ("turn", (stairs.turn as i64).to_variant()),
            ]),
        }
    }

    /// Stairs from the open air down to `cell`, which lies in ground nothing is dug in: `{cell, levels, turn}`, or empty when something is dug beside it,
    /// or over it, or they cannot be.
    #[func]
    fn stairs_down_to(&mut self, cell: Vector3i) -> VarDictionary {
        let to = to_pos(cell);
        let world = self.sim.world();
        let full = |p: Pos| !world.in_bounds(p) || world.is_full(p);
        let top = world.surface_level(to.x, to.z).unwrap_or(0);
        let solid = (to.y..top).all(|y| full(Pos::new(to.x, y, to.z)));
        if to.y >= top || !solid || !Dir::ALL.iter().all(|d| full(d.step(to, 0))) {
            return VarDictionary::new();
        }
        let (from, levels) = (Pos::new(to.x, top, to.z), to.y - top);
        let (stairs, _) = self.lay_stairs(to_v3i(from), levels, 0, -1);
        if stairs.stop.is_some() {
            return VarDictionary::new();
        }
        dict(&[
            ("cell", to_v3i(from).to_variant()),
            ("levels", stairs.levels.to_variant()),
            ("turn", (stairs.turn as i64).to_variant()),
        ])
    }

    /// Stairs from `cell` (`stairs_from`), `levels` up, or down when under 0, in the place `turn` or the next that takes them, ordering nothing;
    /// `ordered`: the spiral ordered they take the place of, -1 for none (`Stairs`). What `check_room` answers, and `{stairs, start, levels, turn,
    /// label, takes, arrival}`: as they are laid out (within the world), "Down 8 levels: 12 → 4", "15 blocks to dig" or why not, and the cell
    /// they lead to, only when they can be. When they cannot, `tall` is how many levels they could go, 0 for none, `stop_low` and `stop_high` the blocks
    /// that stop them, and the spiral answered is as far as it could go.
    #[func]
    fn check_stairs(
        &mut self,
        cell: Vector3i,
        levels: i32,
        turn: i32,
        ordered: i64,
    ) -> VarDictionary {
        let (stairs, work) = self.lay_stairs(cell, levels, turn, ordered);
        let (low, high) = (stairs.low, stairs.high);
        let plan = stairs.plan.clone().ok_or(RoomError::NoSpiral);
        let mut answer = room_answer(&self.sim, low, high, &plan);
        let (label, takes) = (stairs.name(), stairs.takes(&self.sim));
        let ok = stairs.stop.is_none();
        let way_in = plan.as_ref().map_or_else(|_| String::new(), way_in_text);
        let laid = stairs.ramp.is_some_and(|r| r.1.builds());
        let none = laid && ok && self.sim.stones() == 0;
        let mut verdict = format!(
            "{takes}{}{}",
            if none {
                ": none left, dig rock first, or R to carve the step"
            } else {
                ""
            },
            if ok { &way_in } else { "" }
        );
        let mut tone = if !ok {
            "bad"
        } else if none || plan.as_ref().is_ok_and(|p| p.shut) {
            "wait"
        } else {
            "good"
        };
        if let Some(d) = stairs.ramp.and_then(|r| r.1.ramp()) {
            answer.set("wall", dir_vector(d));
        }
        let same = |w: &RoomWork| (w.low, w.high) == (low, high);
        let as_is = work.as_ref().is_some_and(same);
        if let Some((_, most, from, to)) = stairs.stop.as_ref().filter(|_| !as_is) {
            answer.set("tall", *most);
            answer.set("stop_low", to_v3i(*from));
            answer.set("stop_high", to_v3i(*to));
        }
        if let Some(at) = stairs.arrival() {
            answer.set("arrival", to_v3i(at));
            let outlet = outlet_answer(&Outlet {
                of: OutletOf::Access,
                at,
                towards: None,
                place: self.sim.place(at),
            });
            answer.set("outlets", &Array::from(&[outlet]));
        }
        if let Some(work) = work {
            answer.set("ordered", work.id.0 as i64);
            if as_is {
                let (text, how) = work_text(&work);
                (verdict, tone) = (text, how);
                answer.set("as_is", true);
            }
        }
        answer.set("ok", ok);
        answer.set("well", true);
        answer.set("stairs", true);
        answer.set("start", to_v3i(stairs.cell));
        // Under ground, and they do not lead out yet: `stairs_to_surface` is worth asking.
        let world = self.sim.world();
        let under = |p: Pos| world.in_bounds(p) && !world.is_full(p) && world.is_roofed(p);
        let out = (stairs.arrival())
            .is_some_and(|at| matches!(self.sim.place(at), Place::Outside(_)) && stairs.levels > 0);
        let buried = under(stairs.cell)
            || world.is_full(stairs.cell) && Dir::ALL.iter().any(|d| under(d.step(stairs.cell, 0)));
        answer.set("buried", buried && !out);
        answer.set("levels", stairs.levels);
        answer.set("turn", stairs.turn as i64);
        answer.set("text", format!("Stairs: {label}, {verdict}"));
        answer.set("label", label);
        answer.set("takes", verdict.clone());
        answer.set("verdict", verdict);
        answer.set("tone", tone);
        answer
    }

    /// Orders those stairs (`check_stairs`): `{ok, text}`.
    #[func]
    fn order_stairs(
        &mut self,
        cell: Vector3i,
        levels: i32,
        turn: i32,
        ordered: i64,
    ) -> VarDictionary {
        let (stairs, work) = self.lay_stairs(cell, levels, turn, ordered);
        let (label, takes) = (stairs.name(), stairs.takes(&self.sim));
        let laid = stairs.ramp.is_some_and(|r| r.1.builds());
        let done = stairs.order(&mut self.sim, work.map(|w| w.id));
        self.orders_dropped(); // those of the stairs changed
        let text = match &done {
            Ok(()) if laid && self.sim.stones() == 0 => {
                format!("Stairs ordered: {label}, once there is a stone: dig rock")
            }
            Ok(()) => format!("Stairs ordered: {label}, {takes}"),
            Err(_) => format!("Stairs: {label}, {takes}"),
        };
        dict(&[
            ("ok", done.is_ok().to_variant()),
            ("text", text.to_variant()),
        ])
    }

    /// "; 1 stone to lay", and whether there is one, after a click of the fill tool.
    #[func]
    fn stone_note(&self) -> GString {
        (&stones_for(&self.sim, 1)).into()
    }

    /// Per tool, in the tool bar's order (`Tool::ALL`): `{id, name, key, verb, group,
    /// drag}`; `id` names its icon and the shots pick it by it (`Tool::id`), the verb
    /// completes "Can't ...", `group` is its group on the bar (`Tool::group`); `drag` is what a drag does (`Tool::drag`):
    /// "orders" (`order_area`), "stockpile" (`stockpile`), "ladder" (no drag: a click arms it,
    /// `check_ladder`, `order_ladder`), "stairs" (the same, `check_stairs`, `order_stairs`), "room" (`check_room`, `order_room`) or "cancel".
    #[func]
    fn tool_info() -> Array<VarDictionary> {
        Tool::ALL
            .iter()
            .map(|&t| {
                dict(&[
                    ("id", t.id().to_variant()),
                    ("name", t.name().to_variant()),
                    ("key", t.key().to_string().to_variant()),
                    ("verb", t.verb().to_variant()),
                    ("group", i64::from(t.group()).to_variant()),
                    ("drag", t.drag().to_variant()),
                ])
            })
            .collect()
    }

    /// Lights the torch on the wall `block`, or puts it out if it burns: whether one hangs there.
    #[func]
    fn light_torch(&mut self, block: Vector3i) -> bool {
        let Some(report) = self.sim.light_torch(to_pos(block)) else {
            return false;
        };
        self.world_version += 1;
        self.tiles.mark_report(&report, self.world_version);
        self.changed_chunks.extend(report.changed_chunks);
        true
    }

    /// How the wall `block` is finished: "smooth" (`Shape::Smooth`), "torch" when one burns on it too, "torch out" when it does not,
    /// else "".
    #[func]
    fn wall_finish(&self, block: Vector3i) -> GString {
        let block = self.sim.world().block(to_pos(block));
        GString::from(match (block.is_smooth(), block.hung_torch()) {
            (true, Some(t)) if t.lit => "torch",
            (true, Some(_)) => "torch out",
            (true, None) => "smooth",
            (false, _) => "",
        })
    }

    /// Changes whenever a block changes.
    #[func]
    fn terrain_version(&self) -> i64 {
        self.world_version as i64
    }

    /// Which of the stockpile's cells (`stockpile_tiles`, in its order) have a wall beside them: a bit for each
    /// side, 1 towards -x, 2 +x, 4 -z, 8 +z.
    #[func]
    fn stockpile_walls(&self) -> PackedInt32Array {
        let world = self.sim.world();
        let wall = |p: Pos| world.in_bounds(p) && world.is_full(p);
        (self.stockpile_tiles().as_slice().iter())
            .map(|at| {
                let p = Pos::new(
                    at.x.floor() as i32,
                    at.y.floor() as i32,
                    at.z.floor() as i32,
                );
                [(-1, 0), (1, 0), (0, -1), (0, 1)]
                    .iter()
                    .enumerate()
                    .map(|(i, &(x, z))| i32::from(wall(p.offset(x, 0, z))) << i)
                    .sum()
            })
            .collect()
    }

    /// How far from `camera`, along its view, the nearest and the farthest of what it shows of the ground and the trees on it are
    /// (0, 0 if nothing). `half`: half its view's width and height, in
    /// metres, `distance` from it. `cut`: the world cut at the level shown.
    #[func]
    fn view_depths(
        &mut self,
        camera: Transform3D,
        half: Vector2,
        distance: f32,
        cut: bool,
        deep: bool,
    ) -> Vector2 {
        let world = self.sim.world();
        let size = world.size();
        if self.tops.as_ref().is_none_or(|t| t.0 != self.world_version) {
            let tops = (0..size.z)
                .flat_map(|z| (0..size.x).map(move |x| (x, z)))
                .map(|(x, z)| world.surface_level(x, z).unwrap_or(0))
                .collect();
            self.tops = Some((self.world_version, tops));
        }
        let tops = &self.tops.as_ref().unwrap().1;
        let level = cut.then_some(self.view_level);
        let [right, up, back] = [
            camera.basis.col_a(),
            camera.basis.col_b(),
            camera.basis.col_c(),
        ];
        let (mut near, mut far) = (f32::INFINITY, f32::NEG_INFINITY);
        for (i, &top) in tops.iter().enumerate() {
            let (x, z) = (i as i32 % size.x, i as i32 / size.x);
            let foot = Vector3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) - camera.origin;
            // Of what stands on the column, the heights in view.
            let (low, high) = match level {
                Some(level) => (
                    top.min(level) - CUT_DEPTH,
                    top.min(level + TREE_ROOM) + TREE_ROOM,
                ),
                None if deep => (0, top + TREE_ROOM),
                None => (top, top + TREE_ROOM),
            };
            // The world's sides show down to its foot.
            let side = x == 0 || z == 0 || x == size.x - 1 || z == size.z - 1;
            let low = if side { low.min(0) } else { low };
            // Within each edge of the view, wider the farther: `rate * height <= room`.
            let (mut low, mut high) = (low as f32, high as f32);
            let mut within = |rate: f32, room: f32| {
                if rate > 1e-4 {
                    high = high.min(room / rate);
                } else if rate < -1e-4 {
                    low = low.max(room / rate);
                } else if room < 0.0 {
                    high = f32::NEG_INFINITY;
                }
            };
            for (axis, half) in [(right, half.x), (up, half.y)] {
                let wider = back * (half / distance);
                for side in [axis, -axis] {
                    within((side + wider).y, VIEW_MARGIN - foot.dot(side + wider));
                }
            }
            if low <= high {
                near = near.min(-(foot.dot(back) + high * back.y));
                far = far.max(-(foot.dot(back) + low * back.y));
            }
        }
        if near > far {
            return Vector2::ZERO;
        }
        Vector2::new(near, far)
    }

    /// Whether the floor `block` is grass.
    #[func]
    fn is_grass_floor(&self, block: Vector3i) -> bool {
        mesher::is_turf(self.sim.world(), to_pos(block))
    }

    /// Whether the floor `block` is worked smooth.
    #[func]
    fn is_smooth_floor(&self, block: Vector3i) -> bool {
        self.sim.world().is_smooth_floor(to_pos(block))
    }

    /// Every ramp block: `{block: Vector3i, rise: Vector3i}` (`rise`: the unit direction it
    /// rises towards).
    #[func]
    fn ramps(&self) -> Array<VarDictionary> {
        let world = self.sim.world();
        world
            .ramps()
            .map(|(p, _)| {
                dict(&[
                    ("block", to_v3i(p).to_variant()),
                    ("rise", ramp_vector(world, p).to_variant()),
                ])
            })
            .collect()
    }

    /// The direction the ramp at `block` rises towards as a unit vector, zero if it is not a
    /// ramp.
    #[func]
    fn ramp_at(&self, block: Vector3i) -> Vector3i {
        ramp_vector(self.sim.world(), to_pos(block))
    }

    /// Height of the walking surface (a floor, or a ramp's slope) at world `(x, z)`: the
    /// highest one in that column no more than 0.6 above `near`, looking two levels down;
    /// `near` itself if there is none. Where a foot near that height would rest (the 3D view's
    /// foot placement).
    #[func]
    fn ground_height(&self, x: f32, z: f32, near: f32) -> f32 {
        let world = self.sim.world();
        let (cx, cz) = (x.floor() as i32, z.floor() as i32);
        let base = near.floor() as i32;
        for y in (base - 2..=base + 1).rev() {
            let cell = Pos::new(cx, y, cz);
            if world.ramp(cell).is_some() || world.wind(cell).is_some() || world.is_floor(cell) {
                let h = world.feet_height(cell, x - cx as f32, z - cz as f32);
                if h <= near + 0.6 {
                    return h;
                }
            }
        }
        near
    }

    /// The height of the tread at world `(x, z)`, of the flight or the winding stair `ground_height` finds there; NAN where it finds none.
    #[func]
    fn tread_height(&self, x: f32, z: f32, near: f32) -> f32 {
        let world = self.sim.world();
        let (cx, cz) = (x.floor() as i32, z.floor() as i32);
        let base = near.floor() as i32;
        for y in (base - 2..=base + 1).rev() {
            let cell = Pos::new(cx, y, cz);
            let (fx, fz) = (x - cx as f32, z - cz as f32);
            let stands =
                world.ramp(cell).is_some() || world.wind(cell).is_some() || world.is_floor(cell);
            if !stands || world.feet_height(cell, fx, fz) > near + 0.6 {
                continue;
            }
            let middle = |share: f32, n: i32| {
                ((share * n as f32).floor().clamp(0.0, (n - 1) as f32) + 0.5) / n as f32
            };
            return if let Some(wind) = world.wind(cell) {
                y as f32 + wind.rise(middle(wind.turn(fx, fz), crate::mesher::TREADS))
            } else if world.is_step(cell) {
                y as f32
                    + middle(
                        world.feet_height(cell, fx, fz) - y as f32,
                        crate::mesher::STEPS,
                    )
            } else {
                f32::NAN
            };
        }
        f32::NAN
    }

    /// The shortest way out of the block the point `at` is in, to `room` past its side; zero out of any, and for one with no open side. In a flight of
    /// stairs, up over its treads.
    #[func]
    fn way_out(&self, at: Vector3, room: f32) -> Vector3 {
        let world = self.sim.world();
        let cell = Pos::new(
            at.x.floor() as i32,
            at.y.floor() as i32,
            at.z.floor() as i32,
        );
        let deep = self.depth_in(at);
        if deep <= 0.0 {
            return Vector3::ZERO;
        }
        if !world.is_full(cell) {
            return Vector3::UP * (deep + room);
        }
        let local = [
            at.x - cell.x as f32,
            at.y - cell.y as f32,
            at.z - cell.z as f32,
        ];
        let sides = (0..3).flat_map(|k| [(k, -1, local[k]), (k, 1, 1.0 - local[k])]);
        sides
            .filter(|&(k, way, _)| {
                let next = [0, 1, 2].map(|i| if i == k { way } else { 0 });
                let next = cell.offset(next[0], next[1], next[2]);
                world.in_bounds(next) && !world.is_full(next)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map_or(Vector3::ZERO, |(k, way, far)| {
                let mut out = [0.0; 3];
                out[k] = way as f32 * (far + room);
                Vector3::from_array(out)
            })
    }

    /// How deep in the ground as it is drawn the point `at` is: in a block, how far from its nearest open side (1 when it has none), in a flight
    /// of stairs under its treads, else 0. For what must not go through it: a load, a hand.
    #[func]
    fn depth_in(&self, at: Vector3) -> f32 {
        let world = self.sim.world();
        let cell = Pos::new(
            at.x.floor() as i32,
            at.y.floor() as i32,
            at.z.floor() as i32,
        );
        let (x, y, z) = (
            at.x - cell.x as f32,
            at.y - cell.y as f32,
            at.z - cell.z as f32,
        );
        if !world.in_bounds(cell) {
            return 0.0;
        }
        if world.is_full(cell) {
            let sides = [
                (cell.offset(-1, 0, 0), x),
                (cell.offset(1, 0, 0), 1.0 - x),
                (cell.offset(0, 0, -1), z),
                (cell.offset(0, 0, 1), 1.0 - z),
                (cell.offset(0, 1, 0), 1.0 - y),
                (cell.offset(0, -1, 0), y),
            ];
            return (sides.into_iter())
                .filter(|&(p, _)| world.in_bounds(p) && !world.is_full(p))
                .map(|(_, far)| far)
                .fold(1.0, f32::min);
        }
        if let Some(d) = world.ramp(cell).filter(|_| world.is_step(cell)) {
            let (dx, dz) = d.delta();
            let along = 0.5 + (x - 0.5) * dx as f32 + (z - 0.5) * dz as f32;
            let n = crate::mesher::STEPS as f32;
            let top = ((along * n).floor().clamp(0.0, n - 1.0) + 0.5) / n;
            // Up out of it, or back past the riser of the first tread over `y`.
            let riser = (y * n - 0.5).floor().max(-1.0) + 1.0;
            return (top - y).min(along - riser / n).max(0.0);
        }
        if world.ramp(cell).is_some() || world.wind(cell).is_some() {
            return (world.feet_height(cell, x, z) - at.y).max(0.0);
        }
        0.0
    }

    /// Trees and boulders: `{kind: "tree"|"boulder", position: Vector3, height, variant}`
    /// (position: the floor centre; height: a tree's in levels, `tree_height`, 1 for a boulder;
    /// variant: a number by its position, which the views pick its look and turn from,
    /// `tree_variant`).
    #[func]
    fn objects(&self) -> Array<VarDictionary> {
        self.sim
            .world()
            .objects()
            .iter()
            .map(|o| {
                let (kind, height) = match o.kind {
                    ObjectKind::Tree => ("tree", tree_height(o.pos)),
                    ObjectKind::Boulder => ("boulder", 1),
                };
                dict(&[
                    ("kind", kind.to_variant()),
                    ("position", floor_centre(o.pos).to_variant()),
                    ("height", height.to_variant()),
                    ("variant", i64::from(tree_variant(o.pos)).to_variant()),
                ])
            })
            .collect()
    }

    /// The way a felled tree on `base`, `height` levels tall, falls in 3D (`fall_direction`)
    /// from `away` (away from the dwarf who felled it): a unit horizontal Vector3i, zero when no
    /// way is open.
    #[func]
    fn tree_fall(&self, base: Vector3i, height: i32, away: Vector3) -> Vector3i {
        let base = to_pos(base);
        fall_direction(self.sim.world(), base, height, [away.x, away.z])
            .map_or(Vector3i::ZERO, dir_vector)
    }

    /// What the colony has, for the top row (supplies.gd): how many each of `ration`, `log` and `stone`, the `days` the food lasts, its
    /// `eaters`, and whether they eat at all (`eats`).
    #[func]
    fn supplies(&self) -> VarDictionary {
        let mut told = dict(&[
            ("days", self.sim.food_days().to_variant()),
            ("eaters", (self.sim.dwarves().len() as i64).to_variant()),
            ("eats", self.sim.needs_on().to_variant()),
        ]);
        for kind in ItemKind::ALL {
            told.set(kind.name(), self.sim.supply(kind) as i64);
        }
        told
    }

    /// Changes whenever items appear, move or go, or the stockpile changes.
    #[func]
    fn items_version(&self) -> i64 {
        self.items_version as i64
    }

    /// How many items there are: `{loose, stacked}`, those lying loose and those in the
    /// stockpile's stacks.
    #[func]
    fn item_counts(&self) -> VarDictionary {
        let loose: u32 = self.sim.loose_items().map(|(_, _, n)| n).sum();
        let stacked: u32 = (self.sim.stockpile())
            .filter_map(|(_, stack)| stack.map(|(_, n)| n))
            .sum();
        dict(&[
            ("loose", (loose as i64).to_variant()),
            ("stacked", (stacked as i64).to_variant()),
        ])
    }

    /// Where the 3D view draws the pebbles of `kind` ("stone", "log" or "ration"): one per item on the
    /// ground in a cell (loose or stacked), `PEBBLES_MAX` a cell at most whatever their kinds,
    /// around its centre on its floor or slope (`pebbles`). An unknown kind gives none, and an
    /// error.
    #[func]
    fn item_pebbles(&self, kind: GString) -> PackedVector3Array {
        let name = kind.to_string();
        let Some(kind) = ItemKind::ALL.into_iter().find(|k| k.name() == name) else {
            godot_error!("no item kind '{name}'");
            return PackedVector3Array::new();
        };
        let world = self.sim.world();
        let mut per_cell: BTreeMap<Pos, Vec<ItemKind>> = BTreeMap::new();
        for (cell, k, n) in self.sim.items_on_ground() {
            per_cell.entry(cell).or_default().extend((0..n).map(|_| k));
        }
        (per_cell.into_iter())
            .flat_map(|(cell, kinds)| {
                let n = kinds.len() as u32;
                (pebbles(world, cell, n).zip(kinds))
                    .filter_map(move |(at, k)| (k == kind).then_some(at))
            })
            .collect()
    }

    #[func]
    fn dwarf_count(&self) -> i64 {
        self.sim.dwarves().len() as i64
    }

    /// Feet position at the shown moment (see the module doc): on the floor, on a ramp's slope,
    /// or (during a climb) straight from floor to floor; the 3D view draws a climb along the
    /// clip's own path.
    #[func]
    pub fn dwarf_position(&self, index: i64) -> Vector3 {
        let Some(d) = self.dwarf(index) else {
            return Vector3::ZERO;
        };
        let p = shown_feet(self.sim.world(), d, self.clock.alpha());
        Vector3::new(p[0], p[1], p[2])
    }

    /// The move the dwarf is shown in, at the same moment as `dwarf_position`: `{kind, progress,
    /// seconds, hurry, from, to, normal}`. `kind` is "walk", "ramp_up", "ramp_down", "climb_up",
    /// "climb_down", or "" when standing; `progress` runs from 0 to 1 over `seconds`, the move's
    /// own length (a flat step is shorter hurrying, `hurry`, see `Pace`); `from` and
    /// `to` are the feet positions standing in the two cells; `normal` is the ground's under the
    /// shown position (up, or a ramp's slope); `ladder`, on a ladder ("ladder_up",
    /// "ladder_down", or standing in a ladder block's cell), the way to the wall its ladder stands
    /// against, as long as how far on the ladder he is (`ladder_hold`), else zero; `mouth`, on his way
    /// between the floor by a ladder's top and its top level, the way from the ladder to that floor, else zero.
    #[func]
    fn dwarf_move(&self, index: i64) -> VarDictionary {
        let world = self.sim.world();
        let v3 = |p: [f32; 3]| Vector3::new(p[0], p[1], p[2]);
        let up = Vector3::UP;
        let Some(d) = self.dwarf(index) else {
            return VarDictionary::new();
        };
        let cell = d.pos;
        let Some((m, progress)) = shown_move(d, self.clock.alpha()) else {
            return dict(&[
                ("kind", "".to_variant()),
                ("progress", 0.0.to_variant()),
                ("seconds", 0.0.to_variant()),
                ("hurry", false.to_variant()),
                ("from", v3(standing_position(world, cell)).to_variant()),
                ("to", v3(standing_position(world, cell)).to_variant()),
                ("normal", ground_normal(world, cell).to_variant()),
                (
                    "ladder",
                    ladder_hold(world, cell, cell.y as f32).to_variant(),
                ),
                ("mouth", Vector3::ZERO.to_variant()),
            ]);
        };
        let under = if progress < 0.5 { m.from } else { m.to };
        let kind = match m.kind {
            MoveKind::Walk => "walk",
            MoveKind::RampUp => "ramp_up",
            MoveKind::RampDown => "ramp_down",
            MoveKind::ClimbUp => "climb_up",
            MoveKind::ClimbDown => "climb_down",
            MoveKind::LadderUp => "ladder_up",
            MoveKind::LadderDown => "ladder_down",
        };
        dict(&[
            ("kind", kind.to_variant()),
            ("progress", progress.to_variant()),
            (
                "seconds",
                (m.ticks() as f64 * FixedClock::TICK_SECONDS).to_variant(),
            ),
            ("hurry", (m.pace == Pace::Hurry).to_variant()),
            ("from", v3(standing_position(world, m.from)).to_variant()),
            ("to", v3(standing_position(world, m.to)).to_variant()),
            (
                "normal",
                if m.kind.is_climb() || m.kind.is_ladder() {
                    up
                } else {
                    ground_normal(world, under)
                }
                .to_variant(),
            ),
            (
                "mouth",
                mouth(world, d)
                    .map_or(Vector3::ZERO, |d| dir_vector(d).to_vector3())
                    .to_variant(),
            ),
            (
                "ladder",
                ladder_move(&m)
                    .map_or(Vector3::ZERO, |column| {
                        ladder_hold(world, column, shown_feet(world, d, self.clock.alpha())[1])
                    })
                    .to_variant(),
            ),
        ])
    }

    /// The cell the dwarf stands in (feet in it, on the block below).
    #[func]
    fn dwarf_cell(&self, index: i64) -> Vector3i {
        self.dwarf(index).map_or(Vector3i::ZERO, |d| to_v3i(d.pos))
    }

    /// Horizontal unit direction the dwarf looks at (walking direction, dig target, or the way
    /// the sim has him look in a chat).
    #[func]
    pub fn dwarf_facing(&self, index: i64) -> Vector3 {
        self.dwarf(index)
            .map_or(Vector3::ZERO, |_| self.facing[index as usize])
    }

    /// The hover line for the dwarves standing on `block` (in the cell above it, or in it when it
    /// is a ramp), "" when there are none: `who_line`.
    #[func]
    fn who_on(&self, block: Vector3i) -> GString {
        let block = to_pos(block);
        let on: Vec<(&str, String, Activity)> = (self.sim.dwarves().iter())
            .filter(|d| d.pos == block.up() || d.pos == block)
            .map(|d| (d.name.as_str(), self.dwarf_line(d), d.activity()))
            .collect();
        GString::from(who_line(&on).as_str())
    }

    /// Whether the ground hides the dwarf from a camera far off `towards`, 1 long (`buried::hidden`), where the blocks from level `top` on are not drawn.
    #[func]
    fn dwarf_buried(&self, index: i64, towards: Vector3, top: i64) -> bool {
        let world = self.sim.world();
        let to = [towards.x, towards.y, towards.z];
        let top = (top as i32).min(world.size().y) as f32;
        let full = |p: Pos| world.in_bounds(p) && world.is_full(p);
        self.dwarf(index).is_some_and(|d| {
            buried::hidden(full, shown_feet(world, d, self.clock.alpha()), to, top)
        })
    }

    /// How far each dwarf is drawn aside from his feet in the 3D view (`side_offsets`), by
    /// index, at the same moment as `dwarf_position`: horizontal, in blocks. `drawn`: how far each is drawn aside now, so that two that go
    /// together keep each his side; empty for nowhere yet.
    #[func]
    pub fn dwarf_offsets(&self, drawn: PackedVector3Array) -> PackedVector3Array {
        let world = self.sim.world();
        let alpha = self.clock.alpha();
        let dwarves = self.sim.dwarves();
        let feet: Vec<[f32; 3]> = dwarves
            .iter()
            .map(|d| shown_feet(world, d, alpha))
            .collect();
        let going: Vec<[f32; 2]> = (dwarves.iter())
            .map(|d| match d.movement() {
                Some(m) => [(m.to.x - m.from.x) as f32, (m.to.z - m.from.z) as f32],
                None => [0.0, 0.0],
            })
            .collect();
        // On stairs, which way, and the way he goes where he is: round a spiral's post it is not that of the next cell.
        let stairs: Vec<Option<Climb>> = (dwarves.iter())
            .map(|d| {
                let m = d.movement()?;
                let up = match m.kind {
                    MoveKind::RampUp => true,
                    MoveKind::RampDown => false,
                    _ => return None,
                };
                // The way he is to go too, while he waits.
                let m = Movement { wait: 0, ..m };
                let (a, b) = (m.feet_at(world, alpha - 0.5), m.feet_at(world, alpha + 0.5));
                let way = [b[0] - a[0], b[2] - a[2]];
                let long = way[0].hypot(way[1]);
                let way = if long > 1e-3 {
                    way.map(|v| v / long)
                } else {
                    [(m.to.x - m.from.x) as f32, (m.to.z - m.from.z) as f32]
                };
                let winds = world.wind(m.from).is_some() && world.wind(m.to).is_some();
                Some(Climb { up, way, winds })
            })
            .collect();
        let lanes = stair_lanes(&feet, &stairs);
        let full = |p: Pos| world.in_bounds(p) && world.is_full(p);
        let drawn: Vec<[f32; 2]> = (0..dwarves.len())
            .map(|i| drawn.get(i).map_or([0.0; 2], |v| [v.x, v.z]))
            .collect();
        let down: Vec<bool> = (dwarves.iter())
            .map(|d| {
                matches!(
                    d.why(),
                    Why::Eat { eating: true } | Why::Sleep { asleep: true }
                )
            })
            .collect();
        (side_offsets(&feet, &going, &drawn, &down, &stairs)
            .into_iter()
            .zip(lanes)
            .map(|(aside, lane)| lane.unwrap_or(aside))
            .zip(&feet))
        .zip(&going)
        .map(|((aside, &at), way)| {
            // By the walls he comes to and those he leaves too, or he cut their corners.
            let [x, z] = [0.0, 0.35, -0.35].into_iter().fold(aside, |aside, by| {
                let at = [at[0] + by * way[0], at[1], at[2] + by * way[1]];
                off_the_walls(full, at, aside)
            });
            Vector3::new(x, 0.0, z)
        })
        .collect()
    }

    /// The dwarf he chats with, -1 when he does not chat.
    #[func]
    fn dwarf_chat_partner(&self, index: i64) -> i64 {
        (self.dwarf(index).and_then(Dwarf::chatting_with)).map_or(-1, |id| self.told_index(id))
    }

    /// The dwarf he walks to, to chat with him, -1 when he does not.
    #[func]
    fn dwarf_joining(&self, index: i64) -> i64 {
        match self.dwarf(index).and_then(Dwarf::pastime) {
            Some(Pastime::Join(with)) => self.told_index(with),
            _ => -1,
        }
    }

    /// The way he looks out, a unit vector along the ground, standing on a height with a view (`lookout`) with nothing to
    /// do; zero elsewhere.
    #[func]
    fn dwarf_lookout(&self, index: i64) -> Vector3 {
        let way = (self.dwarf(index))
            .filter(|d| matches!(d.pastime(), Some(Pastime::Wander | Pastime::Rest) | None))
            .filter(|d| d.movement().is_none())
            .and_then(|d| terrier_sim::lookout(self.sim.world(), d.pos));
        way.map_or(Vector3::ZERO, |((x, z), _)| {
            Vector3::new(x as f32, 0.0, z as f32).normalized()
        })
    }

    /// Whether dwarves `a` and `b` see each other, on one level (`in_sight`).
    #[func]
    fn dwarves_in_sight(&self, a: i64, b: i64) -> bool {
        match (self.dwarf(a), self.dwarf(b)) {
            (Some(a), Some(b)) => a.pos.y == b.pos.y && in_sight(self.sim.world(), a.pos, b.pos),
            _ => false,
        }
    }

    /// Whether dwarf `a` can see dwarf `b`, on his level or one off it (`sees`).
    #[func]
    fn dwarf_sees(&self, a: i64, b: i64) -> bool {
        match (self.dwarf(a), self.dwarf(b)) {
            (Some(a), Some(b)) => sees(self.sim.world(), a.pos, b.pos),
            _ => false,
        }
    }

    /// Ticks until the dwarf no longer chats with his partner, at most `most` (`chat_ticks_left`);
    /// 0 when he does not chat. For the scripted shots: they film a chat that lasts.
    #[func]
    fn dwarf_chat_ticks_left(&self, index: i64, most: i64) -> i64 {
        if self.dwarf(index).is_none() {
            return 0;
        }
        i64::from(chat_ticks_left(
            &self.sim,
            index as usize,
            most.max(0) as u32,
        ))
    }

    /// What the dwarf does for a need, standing: "eating", "sleeping", or "" (walking to eat or
    /// to sleep is "": he walks).
    #[func]
    fn dwarf_need(&self, index: i64) -> GString {
        match self.dwarf(index).map(Dwarf::why) {
            Some(Why::Eat { eating: true }) => "eating".into(),
            Some(Why::Sleep { asleep: true }) => "sleeping".into(),
            _ => GString::new(),
        }
    }

    /// Seconds left of his meal or his sleep (`Dwarf::rest_left`), 0 in neither: the view has him up
    /// again by its end, when he may walk off at once.
    #[func]
    fn dwarf_rest_left(&self, index: i64) -> f64 {
        let ticks = self.dwarf(index).and_then(Dwarf::rest_left).unwrap_or(0);
        f64::from(ticks) / f64::from(TICKS_PER_SECOND)
    }

    /// The dwarf's gauges for the HUD: `{name, hunger, sleep, text}`, the gauges from 0 (empty)
    /// to 1 (full), `text` his line (`dwarf_line`); empty for no such dwarf.
    #[func]
    fn dwarf_needs(&self, index: i64) -> VarDictionary {
        let Some(d) = self.dwarf(index) else {
            return VarDictionary::new();
        };
        let n = d.needs();
        dict(&[
            ("name", d.name.to_variant()),
            (
                "hunger",
                (n.hunger as f32 / HUNGER_FULL as f32).to_variant(),
            ),
            ("sleep", (n.sleep as f32 / SLEEP_FULL as f32).to_variant()),
            ("text", self.dwarf_line(d).to_variant()),
        ])
    }

    /// Sets the dwarf's gauges, from 0 (empty) to 1 (full): for the debug shots (`Sim::set_gauges`).
    #[func]
    fn set_dwarf_needs(&mut self, index: i64, hunger: f64, sleep: f64) {
        let Some(id) = self.dwarf(index).map(|d| d.id) else {
            return;
        };
        let gauge = |f: f64, full: u32| (f.clamp(0.0, 1.0) * full as f64).round() as u32;
        (self.sim).set_gauges(id, gauge(hunger, HUNGER_FULL), gauge(sleep, SLEEP_FULL));
    }

    /// The item the dwarf carries, by name ("stone", "log", "ration"), or "" when his hands are free.
    #[func]
    fn dwarf_carrying(&self, index: i64) -> GString {
        (self.dwarf(index).and_then(Dwarf::carrying)).map_or(GString::new(), |k| k.name().into())
    }

    /// The openings on the ground that lead to work out of sight under it (`mouths`), each as its lowest cell, then its highest.
    #[func]
    fn work_mouths(&mut self) -> Array<Vector3i> {
        let reaches = self.dig_check.reaches(&self.sim);
        let wide = self.sim.world().size().x;
        let ground = |p: Pos| self.grounds[(p.z * wide + p.x) as usize];
        let targets = self.sim.tasks().iter().map(|t| t.target);
        (crate::mouths::mouths(self.sim.world(), reaches, ground, targets).into_iter())
            .flat_map(|(low, high)| [to_v3i(low), to_v3i(high)])
            .collect()
    }

    /// Looking only, the signs of the work going on (`sites.rs`), `{cell}` each: `shown` is the level the world is cut at, -1 outdoors, where
    /// work under the ground has its sign by the opening one gets to it by, -2 the model; those that stood in `kept` stay while they can. A room's has more: `low`, `high`, how many of its orders are `done` of its
    /// `total`, and `left`, its blocks to do on that level.
    #[func]
    fn work_sites(&mut self, kept: Array<Vector3i>, shown: i32) -> Array<VarDictionary> {
        let what = match shown {
            -1 => Shown::World,
            -2 => Shown::Model,
            level => Shown::Level(level),
        };
        let kept: Vec<Pos> = kept.iter_shared().map(to_pos).collect();
        let mut orders: BTreeSet<Pos> = self.sim.designations().map(|(p, _)| p).collect();
        let mut signs = Vec::new();
        let mut told = Vec::new();
        for room in self.sim.rooms_left() {
            let left: BTreeSet<Pos> = room.left.iter().copied().collect();
            orders.retain(|p| !left.contains(p));
            let site = room_site(self.sim.world(), (room.low, room.high), &left, what, &kept);
            let Some(p) = site else { continue };
            let here: Array<Vector3i> = (left.iter())
                .filter(|p| p.y == shown)
                .map(|&p| to_v3i(p))
                .collect();
            signs.push(p);
            told.push(dict(&[
                ("cell", to_v3i(p).to_variant()),
                ("low", to_v3i(room.low).to_variant()),
                ("high", to_v3i(room.high).to_variant()),
                ("done", (room.total - left.len() as u32).to_variant()),
                ("total", room.total.to_variant()),
                ("left", here.to_variant()),
            ]));
        }
        let rooms = signs.len();
        signs.extend(sites(self.sim.world(), &orders, what, &kept));
        if what == Shown::World {
            let mouths = self.work_mouths();
            for i in (0..mouths.len()).step_by(2) {
                let (low, high) = (to_pos(mouths.at(i)), to_pos(mouths.at(i + 1)));
                let p = beside(self.sim.world(), low, high);
                // One is enough where the opening itself is being worked at.
                let far = |q: &Pos| (p.x - q.x).abs().max((p.z - q.z).abs()) > 3;
                if signs.iter().all(far) {
                    signs.push(p);
                }
            }
        }
        let others = signs.drain(rooms..);
        told.extend(others.map(|p| dict(&[("cell", to_v3i(p).to_variant())])));
        told.into_iter().collect()
    }

    /// The blocks to do on the level `shown` that are ordered one by one or dragged, in no room: those of a room are its sign's (`work_sites`).
    #[func]
    fn loose_orders(&self, shown: i32) -> Array<Vector3i> {
        let rooms = self.sim.rooms_left();
        let in_room: BTreeSet<Pos> = (rooms.iter())
            .flat_map(|r| r.left.iter().copied())
            .collect();
        (self.sim.designations())
            .filter(|(p, _)| p.y == shown && !in_room.contains(p))
            .map(|(p, _)| to_v3i(p))
            .collect()
    }

    #[func]
    fn has_tree(&self, cell: Vector3i) -> bool {
        (self.sim.world().object_at(to_pos(cell))).is_some_and(|o| o.kind == ObjectKind::Tree)
    }

    /// The block he works on or has taken to (`Dwarf::target_block`), as `[block]`; empty for none.
    #[func]
    fn dwarf_target(&self, index: i64) -> Array<Vector3i> {
        (self.dwarf(index))
            .and_then(|d| d.target_block(self.sim.world()))
            .map(to_v3i)
            .into_iter()
            .collect()
    }

    #[func]
    fn dwarf_activity(&self, index: i64) -> GString {
        let Some(d) = self.dwarf(index) else {
            return GString::new();
        };
        let name = match d.activity() {
            Activity::Idle => "idle",
            Activity::Walking => "walking",
            Activity::Digging => "digging",
        };
        GString::from(name)
    }

    /// Seconds until the dwarf's next pickaxe hit lands, interpolated within the current tick;
    /// -1 when it is not digging. The 3D view times its swing on this.
    #[func]
    fn dwarf_next_hit_in(&self, index: i64) -> f64 {
        let Some(d) = self.dwarf(index) else {
            return -1.0;
        };
        match d.ticks_to_next_hit() {
            Some(ticks) => (ticks as f64 - self.clock.alpha() as f64) * FixedClock::TICK_SECONDS,
            None => -1.0,
        }
    }

    /// Seconds between two pickaxe hits.
    #[func]
    fn dig_hit_interval() -> f64 {
        DIG_HIT_TICKS as f64 * FixedClock::TICK_SECONDS
    }

    /// Walking speed in blocks per second, at the amble (`Pace::Walk`).
    #[func]
    fn walk_speed() -> f64 {
        1.0 / (STEP_TICKS as f64 * FixedClock::TICK_SECONDS)
    }

    /// The game's block colours and face shading, for scenes that draw blocks themselves (the
    /// character creator): `grass`, `dirt` and `rock`, each `{top, side}` (sRGB), and the chunk
    /// mesher's factors: `side_shade` on side faces, `ramp_low` / `ramp_high` at a ramp's ends.
    #[func]
    fn block_palette() -> VarDictionary {
        let srgb = |c: [f32; 3]| Color::from_rgba(c[0], c[1], c[2], 1.0);
        let faces = |kind| {
            dict(&[
                ("top", srgb(block_color(kind, true)).to_variant()),
                ("side", srgb(block_color(kind, false)).to_variant()),
            ])
        };
        dict(&[
            ("grass", faces(BlockKind::Grass).to_variant()),
            ("dirt", faces(BlockKind::Dirt).to_variant()),
            ("rock", faces(BlockKind::Rock).to_variant()),
            ("side_shade", SIDE_SHADE.to_variant()),
            ("ramp_low", RAMP_LOW.to_variant()),
            ("ramp_high", RAMP_HIGH.to_variant()),
        ])
    }

    /// The per-block brightness factor the chunk mesher gives the block at `cell`.
    #[func]
    fn block_jitter(cell: Vector3i) -> f32 {
        jitter(to_pos(cell))
    }

    /// How many logs a felled tree leaves.
    #[func]
    fn logs_per_tree(&self) -> i32 {
        terrier_sim::LOGS_PER_TREE as i32
    }

    #[func]
    fn world_size(&self) -> Vector3i {
        to_v3i(self.sim.world().size())
    }

    /// The hour of the day, 0 to 24 (`terrier_sim::day`).
    #[func]
    fn hour(&self) -> f64 {
        terrier_sim::day::hour(self.sim.tick_count())
    }

    /// The day, from 1.
    #[func]
    fn day(&self) -> i64 {
        terrier_sim::day::day(self.sim.tick_count()) as i64
    }

    #[func]
    fn tick_count(&self) -> i64 {
        self.sim.tick_count() as i64
    }

    /// The game's whole state as save text (`Sim::save_json`): the shots compare two runs by it.
    #[func]
    fn save_text(&self) -> GString {
        GString::from(self.sim.save_json().as_str())
    }

    /// Saves the game to the file `path` (`save_file::write`), with the cell the camera looks at.
    /// Returns an empty string, or why it could not be written.
    #[func]
    fn save_game(&self, path: GString, look: Vector3i) -> GString {
        let header = Header {
            look: to_pos(look),
            grounds: self.grounds.clone(),
        };
        match save_file::write(Path::new(&path.to_string()), &header, &self.sim) {
            Ok(()) => GString::new(),
            Err(e) => GString::from(e.to_string().as_str()),
        }
    }

    /// Plays the game saved in the file `path` from now on, on the level it was left at. Returns
    /// `error`, empty or why it cannot be read (then nothing changes), and `look`, the cell the
    /// camera looked at.
    #[func]
    fn load_game(&mut self, path: GString) -> VarDictionary {
        let (header, sim) = match save_file::read(Path::new(&path.to_string())) {
            Ok(game) => game,
            Err(e) => return dict(&[("error", e.to_variant())]),
        };
        // Only a world with hidden caverns is ever not known whole (`Sim::known`).
        self.caverns = !sim.known().is_complete();
        self.seed = sim.seed() as i64;
        self.start(sim);
        self.grounds = header.grounds;
        self.name_levels();
        self.set_view_level(header.look.y);
        dict(&[
            ("error", GString::new().to_variant()),
            ("look", to_v3i(header.look).to_variant()),
        ])
    }

    /// More rock under the world, a new one or one loaded, until it has `levels` levels or a few more (by `TREE_LEVELS` at a time):
    /// all there is, the level shown too, goes up by as many, which it returns; 0 for a world that has them.
    #[func]
    fn deepen(&mut self, levels: i32) -> i32 {
        let short = levels - self.sim.world().size().y;
        if short <= 0 {
            return 0;
        }
        let more = (short + TREE_LEVELS - 1) / TREE_LEVELS * TREE_LEVELS;
        let (level, grounds) = (self.view_level, std::mem::take(&mut self.grounds));
        self.start(self.sim.clone().deepened(more));
        self.grounds = grounds.into_iter().map(|g| g + more).collect();
        self.name_levels();
        self.set_view_level(level + more);
        more
    }

    /// "release" or "debug": which cargo profile built the loaded extension.
    #[func]
    fn build_profile() -> GString {
        GString::from(if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        })
    }
}

/// Rust-side access for the views.
impl TerrierSim {
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    /// The tool is the felling one, which points at trees, not at the ground.
    pub fn fells(&self) -> bool {
        self.tool == Tool::Fell
    }

    /// Whether the current tool is the fill tool, which points at holes (`slice::pointed_hole`).
    pub fn fills(&self) -> bool {
        self.tool == Tool::Fill
    }

    /// Whether the current tool is the smooth tool, which points at walls by their side (`Tall::pointed_wall`).
    pub fn smooths(&self) -> bool {
        self.tool == Tool::Smooth
    }

    /// Whether the tool's work starts in a wall: it takes the block pointed at over a tall room's floor, not the floor.
    pub fn goes_in_walls(&self) -> bool {
        matches!(self.tool, Tool::Stairs | Tool::Ladder)
    }

    /// Whether the tool takes any block of a tall room's wall, whatever its level: it digs walls, or cancels orders on them.
    pub fn takes_walls(&self) -> bool {
        matches!(self.tool, Tool::Dig | Tool::Cancel)
    }

    /// Whether `Sim::order` would give the order, and then whether it would wait for a way in
    /// (no dwarf can reach it now, `DigError::refuses`), or why not: `Sim::check_order`'s answer,
    /// cheap enough for hover feedback every frame.
    pub fn check_order(&mut self, block: Pos, kind: OrderKind) -> Result<bool, DigError> {
        match self.dig_check.check(&self.sim, block, kind) {
            Ok(()) => Ok(false),
            Err(e) if e.refuses() => Err(e),
            Err(_) => Ok(true),
        }
    }

    /// True when an order on `block`, or on the cell over it for the felling tool (`Tool::target`:
    /// a tree on it), waits for a way in (`Sim::waits_for_way_in`), for the hover line. For the
    /// cancel tool, one of the orders the map shows in `block`'s cell (`shown_orders`).
    pub fn order_waits(&mut self, block: Pos) -> bool {
        let blocks = if self.tool == Tool::Cancel {
            self.shown_orders(to_v3i(block), to_v3i(block)).1
        } else {
            match self.tool {
                Tool::Fill => vec![self.ramp_target(block)],
                tool => vec![block, tool.target(block)],
            }
        };
        let reaches = self.dig_check.reaches(&self.sim);
        (blocks.into_iter()).any(|p| self.sim.waits_for_way_in(p, reaches))
    }

    /// The orders the map shows on the shown level in the columns of the rectangle from `from`
    /// to `to` (its orange cells: `slice::shown_order`, a tree to fell on every level its sign
    /// shows), and the blocks it shows them on: what the cancel tool picks.
    fn shown_orders(&self, from: Vector3i, to: Vector3i) -> (Vec<OrderId>, Vec<Pos>) {
        let (world, level) = (self.sim.world(), self.view_level);
        let (xs, zs) = (
            from.x.min(to.x)..=from.x.max(to.x),
            from.z.min(to.z)..=from.z.max(to.z),
        );
        // On the wall of a tall room too, over the shown level.
        let over = from.y.min(to.y).max(level + 1)..=from.y.max(to.y);
        let shown = |p: Pos| {
            (xs.contains(&p.x) && zs.contains(&p.z))
                && (over.contains(&p.y)
                    || from.y.min(to.y) <= level && slice::shown_order(world, level, p))
        };
        let blocks = self.sim.designated_blocks().filter(|&p| shown(p)).collect();
        (self.sim.orders_on(shown), blocks)
    }

    /// The cancel tool over the rectangle from `from` to `to` (a click: both the same block): the
    /// orders the map shows there (`shown_orders`), with what is left of a ladder one of them
    /// belongs to (`Sim::cancelled_with`). `give`: cancels them (`Sim::cancel`), `{ok, text}` as
    /// `order_area` ("Cancelled 16 orders", or "Can't cancel: no order here"); else what it would
    /// cancel, `{given, low, high, text}` as `check_area` ("Cancel: 4 × 4, 16 orders to cancel",
    /// the box around the cells showing them).
    fn cancel_area(&mut self, from: Vector3i, to: Vector3i, give: bool) -> VarDictionary {
        let (picked, blocks) = self.shown_orders(from, to);
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        if give {
            let n = self.sim.cancel(&picked).len();
            if n > 0 {
                self.orders_dropped();
            }
            let text = match n {
                0 => "Can't cancel: no order here".to_owned(),
                n => format!("Cancelled {n} order{}", plural(n)),
            };
            return dict(&[("ok", (n > 0).to_variant()), ("text", text.to_variant())]);
        }
        let n = self.sim.cancelled_with(&picked).len();
        let (mut low, mut high) = (from, from);
        if let Some(&first) = blocks.first() {
            (low, high) = (to_v3i(first), to_v3i(first));
            for p in &blocks {
                low = Vector3i::new(low.x.min(p.x), from.y.min(to.y), low.z.min(p.z));
                high = Vector3i::new(high.x.max(p.x), from.y.max(to.y), high.z.max(p.z));
            }
        }
        let size = format!("Cancel: {}", drag_size(from, to));
        let text = match n {
            0 => format!("{size}, nothing to cancel here"),
            n => format!("{size}, {n} order{} to cancel", plural(n)),
        };
        dict(&[
            ("given", (n as i64).to_variant()),
            ("low", low.to_variant()),
            ("high", high.to_variant()),
            ("text", text.to_variant()),
        ])
    }

    /// A dig tool's order over an area and the blocks of the rectangle from `from` to `to`, on
    /// `from`'s level; for felling, the cells of the trees the map shows in the rectangle's
    /// columns at the shown level (`slice::visible_depth`: on the level or on lower ground seen
    /// from it, whatever its height), row by row; for smoothing, the walls of the shown level
    /// in it not smooth yet, then its floors, wherever the drag began (a drag over a room dresses
    /// it): the one tool that gives two orders. `None`, with an error, for a tool that orders no area.
    fn area(&self, from: Vector3i, to: Vector3i) -> Option<Vec<(OrderKind, Vec<Pos>)>> {
        let Some(kind) = self.tool.order() else {
            godot_error!("{} orders no area", self.tool.name());
            return None;
        };
        let (xs, zs) = (
            from.x.min(to.x)..=from.x.max(to.x),
            from.z.min(to.z)..=from.z.max(to.z),
        );
        if kind == OrderKind::Fell {
            let world = self.sim.world();
            let mut trees: Vec<Pos> = (world.objects().iter())
                .filter(|o| o.kind == ObjectKind::Tree)
                .map(|o| o.pos)
                .filter(|p| xs.contains(&p.x) && zs.contains(&p.z))
                .filter(|&p| slice::visible_depth(world, self.view_level, p).is_some())
                .collect();
            trees.sort_by_key(|p| (p.z, p.x));
            return Some(vec![(kind, trees)]);
        }
        if kind == OrderKind::Smooth {
            let world = self.sim.world();
            let cells: Vec<Pos> = zs
                .flat_map(|z| xs.clone().map(move |x| Pos::new(x, self.view_level, z)))
                .collect();
            let walls = (cells.iter().copied())
                .flat_map(|p| wall_column(world, p))
                .filter(|&p| !world.is_smooth(p))
                .collect();
            let floors = (cells.into_iter().map(Pos::down))
                .filter(|&p| is_floor(world, p) && !world.is_smooth_floor(p))
                .collect();
            return Some(vec![(kind, walls), (OrderKind::SmoothFloor, floors)]);
        }
        if kind == OrderKind::Fill {
            // Begun over a hole, the holes of the floor; begun on a floor, a block on each cell of it.
            let world = self.sim.world();
            let filled = |x, z| Tool::filled(world, Pos::new(x, from.y, z), self.view_level);
            let y = filled(from.x, from.z).y;
            let cells = zs
                .flat_map(|z| xs.clone().map(move |x| (x, z)))
                .map(|(x, z)| filled(x, z))
                .filter(|p| p.y == y && !world.is_full(*p))
                .collect();
            return Some(vec![(kind, cells)]);
        }
        let y = self.tool.drag_level(from.y, self.view_level);
        // Over the wall of a tall room, all the levels between its ends.
        let ys = match self.tool {
            Tool::Dig if from.y >= self.view_level && to.y >= self.view_level => {
                y.min(to.y)..=y.max(to.y)
            }
            _ => y..=y,
        };
        let targets = ys
            .rev()
            .flat_map(|y| zs.clone().map(move |z| (y, z)))
            .flat_map(|(y, z)| xs.clone().map(move |x| Pos::new(x, y, z)))
            .collect();
        Some(vec![(kind, targets)])
    }

    /// What the smooth tool's click on `block` works: the floor it is under the shown level, else the wall.
    fn smoothing(&self, block: Pos) -> OrderKind {
        if block.y != self.view_level && is_floor(self.sim.world(), block) {
            OrderKind::SmoothFloor
        } else {
            OrderKind::Smooth
        }
    }

    /// The wall `block` up to its room's ceiling, but what is smooth already (`wall_column`).
    fn raw_wall(&self, block: Pos) -> Vec<Pos> {
        let world = self.sim.world();
        if self.smoothing(block) == OrderKind::SmoothFloor {
            return Vec::new();
        }
        let mut raw = wall_column(world, block);
        raw.retain(|&p| !world.is_smooth(p));
        raw
    }

    /// How many blocks of `areas` (`area`) pass `keep`, in the tool's words: "9 blocks", "1 tree", "16
    /// walls and 36 floors".
    fn counted(&self, areas: &[(OrderKind, Vec<Pos>)], keep: impl Fn(Pos) -> bool) -> String {
        let of = |(kind, targets): &(OrderKind, Vec<Pos>)| {
            let unit = match kind {
                OrderKind::SmoothFloor => "floor",
                _ => self.tool.unit(),
            };
            // A wall is one from floor to ceiling.
            let mut kept: Vec<Pos> = targets.iter().copied().filter(|&p| keep(p)).collect();
            if *kind == OrderKind::Smooth {
                kept.sort_by_key(|p| (p.x, p.z));
                kept.dedup_by_key(|p| (p.x, p.z));
            }
            let n = kept.len();
            (n > 0).then(|| format!("{n} {unit}{}", if n == 1 { "" } else { "s" }))
        };
        let parts: Vec<String> = areas.iter().filter_map(of).collect();
        parts.join(" and ")
    }

    /// The ladder on map cell `cell` linking its level to `level` (`check_ladder`): its steps,
    /// and each one tried (`Sim::check_ladder`, or `Sim::order_ladder` when `order`; nothing tried
    /// for 0 levels).
    #[allow(clippy::type_complexity)]
    fn ladder(
        &mut self,
        cell: Vector3i,
        level: i32,
        order: bool,
    ) -> (Vec<(Pos, OrderKind)>, Vec<(Pos, Result<(), DigError>)>) {
        let (levels, up) = ladder_levels(cell.y, level);
        if levels == 0 {
            return (Vec::new(), Vec::new());
        }
        let steps = ladder_steps(self.sim.world(), to_pos(cell), levels, up);
        let tried = if order {
            (self.sim.order_ladder(&steps).into_iter())
                .map(|(p, r)| (p, r.map(|_| ())))
                .collect()
        } else {
            (self.sim).check_ladder(&steps, self.dig_check.reaches(&self.sim))
        };
        (steps, tried)
    }

    /// The ladder `block` is part of, for the hover (`Sim::ladder_at`): its blocks, and the HUD's
    /// line naming the levels it links (its foot's, and the one over its top) and how many it
    /// climbs, as the ladder tool counts them when placing it: "Ladder · levels 3 ↔ 7 · 4 levels".
    pub fn ladder_hover(&self, block: Pos) -> Option<(Vec<Pos>, String)> {
        let cells = self.sim.ladder_at(block)?;
        let (low, high) = (cells[0].y, cells[cells.len() - 1].y + 1);
        let s = if high - low == 1 { "" } else { "s" };
        let (foot, top) = (Level(low), Level(high));
        let text = format!("Ladder · levels {foot} ↔ {top} · {} level{s}", high - low);
        Some((cells, text))
    }

    /// What the current tool would do on `block`: the direction of the ramp the stairs tool would
    /// carve (`None` for the other tools), and whether it can (`true` when its order would wait
    /// for a way in; the cancel tool can where the map shows an order), or why not. An order is checked
    /// by the sim (`check_order`); the stockpile tool on the cell on `block`, where a drag would
    /// start (`stockpile_check`). The stairs tool's is the one proposed there
    /// (`stairs_proposed`), kept
    /// while the cursor stays on the block (see `ramp_choice`). The block its order goes on is `ramp_target`.
    pub fn tool_order(&mut self, block: Pos) -> (Option<Dir>, Result<bool, String>) {
        let tool = self.tool;
        if tool == Tool::Cancel {
            // A click cancels the orders the map shows in the cell.
            let cell = to_v3i(block);
            let none = self.shown_orders(cell, cell).0.is_empty();
            return (
                None,
                if none {
                    Err("no order there".to_owned())
                } else {
                    Ok(false)
                },
            );
        }
        if tool == Tool::Ladder {
            // Where a ladder can be placed: one level down or up from the cell on the shown level.
            let cell = Pos::new(block.x, self.view_level, block.z);
            // Refused, the reason down, in the ladder's words (`ladder_stop_reason`).
            let reaches = self.dig_check.reaches(&self.sim).to_vec();
            let world = self.sim.world();
            let check = |up| {
                let steps = ladder_steps(world, cell, 1, up);
                let tried = self.sim.check_ladder(&steps, &reaches);
                match tried.last() {
                    Some(&(p, Err(e))) => Err(ladder_stop_reason(world, p, e)),
                    _ => Ok(()),
                }
            };
            let check = check(false).or_else(|e| check(true).map_err(|_| e));
            return (None, check.map(|()| false));
        }
        if tool == Tool::Room {
            return (None, Ok(false)); // its floor is dragged first: `check_room` answers for it
        }
        if tool == Tool::Stairs {
            let cell = stairs_start(block, self.view_level);
            let (ramp, (target, rise)) = self.stairs_proposed(cell);
            self.ramp_choice = Some((cell, ramp, (target, rise)));
            let kind = flight_order(self.sim.world(), ramp, (target, rise));
            let check = self.check_order(target, kind);
            return (Some(rise), check.map_err(|e| e.to_string()));
        }
        let Some(kind) = tool.order() else {
            let check = self.stockpile_check(block.up());
            return (None, check.map(|()| false).map_err(|e| e.to_string()));
        };
        let target = match tool {
            Tool::Fill => self.ramp_target(block),
            Tool::Smooth => self.raw_wall(block).first().copied().unwrap_or(block),
            _ => tool.target(block),
        };
        (
            None,
            self.check_order(target, kind).map_err(|e| e.to_string()),
        )
    }

    /// What the stairs tool can carve one level up or down from `cell` (`stairs::ways`).
    fn stairs_ways(&mut self, cell: Pos, ramp: Ramp) -> Vec<RampChoice> {
        let mut dig_check = std::mem::take(&mut self.dig_check);
        let sim = &self.sim;
        let ramps = self.ramps_and_ordered();
        let found = ways(
            sim,
            cell,
            ramp,
            |p| ramps(p).map(|(d, _)| d),
            |p, kind| !matches!(dig_check.check(sim, p, kind), Err(e) if e.refuses()),
        );
        drop(ramps);
        self.dig_check = dig_check;
        found
    }

    /// The ramp the stairs tool proposes from `cell`: the last one there while it can be; else down from a floor, up in a wall, but at the foot of a ramp,
    /// in a block of its level, where the staircase goes on down, and at the foot of a step up to another floor, where it goes up; the other way when
    /// that one cannot be.
    fn stairs_proposed(&mut self, cell: Pos) -> (Ramp, RampChoice) {
        let laid = (self.sim.world().is_air(cell))
            .then(|| self.ramps_and_ordered()(cell))
            .flatten();
        if let Some((d, _)) = laid {
            return (Ramp::Up, (cell, d)); // ordered on it already: refused
        }
        let (down, up) = (
            self.stairs_ways(cell, Ramp::Down),
            self.stairs_ways(cell, Ramp::Up),
        );
        if let Some((_, ramp, choice)) = self.ramp_choice.filter(|c| c.0 == cell) {
            let ways = if ramp == Ramp::Down { &down } else { &up };
            if ways.contains(&choice) {
                return (ramp, choice);
            }
        }
        let goes_on = down.first().is_some_and(|&(p, d)| {
            let ramps = self.ramps_and_ordered();
            ramp_fit(p, d, |q| ramps(q).map(|(d, _)| d)) == RampFit::Stairs
        });
        let wall = self.sim.world().is_full(cell);
        let first = |ways: &[RampChoice], ramp| Some((ramp, *ways.first()?));
        // At the foot of a step, up it to the floor over it.
        let step = up.first().is_some_and(|&c| links(self.sim.world(), c));
        let (one, other) = if goes_on || !(wall || step) {
            (first(&down, Ramp::Down), first(&up, Ramp::Up))
        } else {
            (first(&up, Ramp::Up), first(&down, Ramp::Down))
        };
        let refused = if wall { Ramp::Up } else { Ramp::Down };
        one.or(other)
            .unwrap_or_else(|| (refused, flights(self.sim.world(), cell, refused)[0]))
    }

    /// The stairs `check_stairs` answers for, and the spiral ordered they take the place of.
    fn lay_stairs(
        &mut self,
        cell: Vector3i,
        levels: i32,
        turn: i32,
        ordered: i64,
    ) -> (Stairs, Option<RoomWork>) {
        let cell = to_pos(cell);
        let ramp = if levels > 0 { Ramp::Up } else { Ramp::Down };
        let ramps = self.stairs_ways(cell, ramp);
        let reaches = self.dig_check.reaches(&self.sim);
        let work = room_ordered(&self.sim, reaches, ordered);
        let own = work.as_ref().map(|w| (w.id, w.low));
        let turn = turn.max(0) as usize;
        let stairs = Stairs::lay(&self.sim, cell, levels, turn, &ramps, own, reaches);
        (stairs, work)
    }

    /// Why the current dig tool is not the one for `block`, pointed at on the shown level
    /// (`Tool::wrong_level`); `None` too on a ladder, which neither takes.
    pub fn wrong_tool(&self, block: Pos) -> Option<String> {
        (self.tool.wrong_level(block.y, self.view_level))
            .filter(|_| !self.sim.world().is_ladder(block))
    }

    /// The block the order proposed on `block` goes on (the last `tool_order`): `block` itself,
    /// or for the stairs tool where its ramp goes (`stairs_proposed`).
    pub fn ramp_target(&self, block: Pos) -> Pos {
        match self.ramp_choice {
            _ if self.tool == Tool::Fill => Tool::filled(self.sim.world(), block, self.view_level),
            Some((cell, _, (target, _)))
                if self.tool == Tool::Stairs && cell == stairs_start(block, self.view_level) =>
            {
                target
            }
            _ => block,
        }
    }

    /// What is worth saying of the ramp proposed on `block` (the last `tool_order`) before it is
    /// ordered: that it joins none of the ramps beside it, or that the staircase it stands at the
    /// foot of goes on once its last ramp is dug. "" when there is nothing.
    pub fn ramp_note(&self, block: Pos) -> &'static str {
        let cell = stairs_start(block, self.view_level);
        let Some((_, ramp, (target, rise))) =
            (self.ramp_choice).filter(|c| c.0 == cell && self.tool == Tool::Stairs)
        else {
            return "";
        };
        let ramps = self.ramps_and_ordered();
        if ramp_fit(target, rise, |p| ramps(p).map(|(d, _)| d)) != RampFit::Apart {
            return "";
        }
        let waiting = ramp == Ramp::Down
            && (Dir::ALL.into_iter()).any(|d| ramps(d.step(target, 0)) == Some((d, false)));
        if waiting {
            "To go on down, wait until the ramp beside it is dug"
        } else {
            "This ramp does not join the one beside it (R turns it)"
        }
    }

    /// The way the ramp in a block rises and whether it is there (else a ramp ordered there).
    fn ramps_and_ordered(&self) -> impl Fn(Pos) -> Option<(Dir, bool)> + '_ {
        let ordered: BTreeMap<Pos, Dir> = (self.sim.designations())
            .filter_map(|(p, rise)| Some((p, rise?)))
            .collect();
        move |p| {
            let there = self.sim.world().ramp(p).map(|d| (d, true));
            there.or_else(|| ordered.get(&p).map(|&d| (d, false)))
        }
    }

    /// The stockpile tool on `cell`: a drag from there takes stockpile cells out when it is one,
    /// lays one out when it can be one.
    fn stockpile_check(&self, cell: Pos) -> Result<(), StockpileError> {
        if self.sim.in_stockpile(cell) {
            return Ok(());
        }
        self.sim.check_stockpile(cell)
    }

    fn give(&mut self, block: Pos, kind: OrderKind) -> GString {
        match self.sim.order(block, kind) {
            Ok(_) => {
                self.dig_check.invalidate();
                GString::new()
            }
            Err(e) => GString::from(e.to_string().as_str()),
        }
    }

    /// Chunks changed since the last call (every chunk after a new world).
    pub fn take_changed_chunks(&mut self) -> BTreeSet<ChunkPos> {
        std::mem::take(&mut self.changed_chunks)
    }

    /// What a dwarf does and why, then how his needs stand when one is low: `digging (priority
    /// 4, the nearest: 3 blocks); very hungry, no food he can reach`.
    fn dwarf_line(&self, d: &Dwarf) -> String {
        let why = self.sim.why_text(d.why());
        match self.sim.needs_text(d) {
            Some(needs) => format!("{why}; {needs}"),
            None => why,
        }
    }

    /// `index_of`, as the scripts are told it: -1 for none.
    fn told_index(&self, id: DwarfId) -> i64 {
        index_of(self.sim.dwarves(), id).map_or(-1, |i| i as i64)
    }

    /// The dwarf at `index` (his place in the sim's list, `index_of`), or `None` and an error in Godot's log when there is none:
    /// the dwarf getters then return a neutral value (zero, "", -1 or an empty dictionary).
    fn dwarf(&self, index: i64) -> Option<&Dwarf> {
        let dwarves = self.sim.dwarves();
        let d = usize::try_from(index).ok().and_then(|i| dwarves.get(i));
        if d.is_none() {
            godot_error!("no dwarf {index}: there are {}", dwarves.len());
        }
        d
    }

    /// The move dwarf `d` is shown in, with its progress (0 to 1), at the same moment as
    /// `dwarf_position`: for the map's lively look.
    pub fn shown_move_now(&self, d: &Dwarf) -> Option<(Movement, f32)> {
        shown_move(d, self.clock.alpha())
    }

    /// The levels are named from the meadow of this world (`Level`), as it was before anything was dug.
    fn name_levels(&self) {
        terrier_sim::count_levels_from(terrier_sim::meadow(&self.grounds));
    }

    /// The blocks ordered dug, or carved into a way: not the walls to smooth, the trees to fell nor the stones to lay.
    fn blocks_to_dig(&self) -> impl Iterator<Item = Pos> + '_ {
        let world = self.sim.world();
        (self.sim.tasks().iter())
            .filter(|t| !matches!(t.kind, OrderKind::Smooth | OrderKind::SmoothFloor))
            .map(|t| t.target)
            .filter(|&p| world.in_bounds(p) && !world.is_air(p))
    }

    /// See the field.
    pub fn grounds(&self) -> &[i32] {
        &self.grounds
    }

    /// Changes whenever a block changes.
    pub fn world_version(&self) -> u64 {
        self.world_version
    }

    /// See the field.
    pub fn tile_stamps(&self) -> &TileStamps {
        &self.tiles
    }

    /// A new game of `count` dwarves on a world of `size`, the rest as the fields say: seed, needs, caverns and land.
    fn restart(&mut self, size: Pos, count: usize) {
        self.start(new_sim(
            self.seed,
            size,
            count,
            self.needs,
            self.caverns,
            self.land,
        ));
    }

    /// Plays `sim` from now on, a new game.
    fn start(&mut self, sim: Sim) {
        self.sim = sim;
        self.reset_view_state();
    }

    fn reset_view_state(&mut self) {
        self.clock = FixedClock::default();
        let (world, size) = (self.sim.world(), self.sim.world().size());
        self.grounds = (0..size.z)
            .flat_map(|z| (0..size.x).map(move |x| slice::roof(world, x, z).unwrap_or(0)))
            .collect();
        self.name_levels();
        self.facing = vec![Vector3::new(0.0, 0.0, 1.0); self.sim.dwarves().len()];
        self.dig_check.invalidate();
        self.ramp_choice = None;
        self.changed_chunks = self.sim.world().all_chunks().into_iter().collect();
        self.world_version += 1;
        self.tiles = TileStamps::new(self.sim.world().size(), self.world_version);
        self.side_depths = None;
        self.items_version += 1;
        self.view_level = self.sim.dwarves().first().map_or(0, |d| d.pos.y);
    }

    /// Orders were taken off outside a tick (`Sim::cancel`, `Sim::change_room`), which reports it no other way: the dig check is of before
    /// them, and a stone a dwarf was bringing for one of them now lies where he is.
    fn orders_dropped(&mut self) {
        self.dig_check.invalidate();
        self.items_version += 1;
    }

    fn update_facing(&mut self) {
        let world = self.sim.world();
        let dwarves = self.sim.dwarves();
        for (i, d) in dwarves.iter().enumerate() {
            let cur = shown_feet(world, d, 0.0);
            let v3 = |p: [f32; 3]| Vector3::new(p[0], p[1], p[2]);
            let look = match (d.job_target(), d.movement(), d.chat_pose()) {
                (Some(t), _, _) if d.activity() == Activity::Digging => floor_centre(t) - v3(cur),
                // Stepping back over a ladder's hole to go down it: at it.
                (_, Some(m), _) if m.kind == MoveKind::Walk && mouth(world, d).is_some() => {
                    mouth(world, d).map_or(Vector3::ZERO, |d| dir_vector(d).to_vector3())
                }
                // On a ladder: at it.
                (_, Some(m), _) if m.kind.is_ladder() => (ladder_move(&m))
                    .and_then(|column| world.ladder_wall(column))
                    .map_or(Vector3::ZERO, |d| dir_vector(d).to_vector3()),
                // Along the move under way; standing, the last facing stays.
                (_, Some(m), _) => {
                    Vector3::new((m.to.x - m.from.x) as f32, 0.0, (m.to.z - m.from.z) as f32)
                }
                // Standing on a ladder, off its foot's floor: at it.
                (_, None, _) if ladder_hold(world, d.pos, cur[1]).length() > 0.0 => {
                    ladder_hold(world, d.pos, cur[1])
                }
                // Chatting: the way the sim has him look, at the other or beside him.
                (_, None, Some((_, look))) => {
                    let (dx, dz) = look.delta();
                    Vector3::new(dx as f32, 0.0, dz as f32)
                }
                // Eating: at the pile his ration came from (none when he stands on it).
                _ => (d.meal_from()).map_or(Vector3::ZERO, |food| floor_centre(food) - v3(cur)),
            };
            let flat = Vector3::new(look.x, 0.0, look.z);
            if flat.length() > 1e-3 {
                self.facing[i] = flat.normalized();
            }
        }
    }
}

/// Where in a cell its pebbles lie, from its centre (x, z, in blocks) and in which layer: the
/// first `n` of them, a pile of three with two on top, kept well inside the cell whatever way
/// each pebble is turned (`pebbles_stay_inside_their_cell`).
const PEBBLE_SPOTS: [[f32; 3]; 5] = [
    [-0.1, -0.06, 0.0],
    [0.1, -0.06, 0.0],
    [0.0, 0.11, 0.0],
    [-0.05, 0.01, 1.0],
    [0.06, 0.03, 1.0],
];
/// A cell shows this many pebbles at most, whatever lies there.
const PEBBLES_MAX: u32 = PEBBLE_SPOTS.len() as u32;
/// How much higher a pebble on top lies than one under it: under a stone's height
/// (props.gd `STONE_HEIGHT`, 0.19 m), so the pile settles into itself.
const PEBBLE_LAYER: f32 = 0.11;

/// The pebbles of `n` items lying in `cell` (`PEBBLES_MAX` at most): their feet, on the cell's
/// floor or slope, or on the pebbles under them.
fn pebbles(world: &World, cell: Pos, n: u32) -> impl Iterator<Item = Vector3> + '_ {
    PEBBLE_SPOTS[..n.min(PEBBLES_MAX) as usize]
        .iter()
        .map(move |&[dx, dz, layer]| {
            let (fx, fz) = (0.5 + dx, 0.5 + dz);
            Vector3::new(
                cell.x as f32 + fx,
                world.feet_height(cell, fx, fz) + layer * PEBBLE_LAYER,
                cell.z as f32 + fz,
            )
        })
}

/// How far into a ladder's levels a climber's feet go before he is drawn against it, from its
/// foot's floor up and from its top (the way out) down (`ladder_hold`), in levels.
const LADDER_STEP_ON: f32 = 0.4;

/// The ladder block a ladder move `m` climbs in: the lower of its two cells (the higher one may
/// be the way out over the ladder's top); `None` for any other move.
fn ladder_move(m: &Movement) -> Option<Pos> {
    let lower = if m.from.y < m.to.y { m.from } else { m.to };
    m.kind.is_ladder().then_some(lower)
}

/// Where the 3D view draws a dwarf whose feet are at height `feet` in the column of the ladder
/// block `column` (on a ladder move, `ladder_move`, or standing in its cell), against its ladder:
/// the horizontal unit vector from the column's middle to the ladder's wall
/// (`World::ladder_wall`), as long as how far on the ladder he is: 0 on its foot's floor and on
/// its top (the way out), 1 from `LADDER_STEP_ON` in, eased between, so he steps onto it and off
/// it with no jump; zero when `column` is no ladder block.
fn ladder_hold(world: &World, column: Pos, feet: f32) -> Vector3 {
    let (Some(wall), Some((low, high))) = (
        world.ladder_wall(column),
        mesher::ladder_span(world, column),
    ) else {
        return Vector3::ZERO;
    };
    let ease = |x: f32| {
        let t = (x / LADDER_STEP_ON).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let on = ease(feet - low as f32) * ease((high + 1) as f32 - feet);
    dir_vector(wall).to_vector3() * on
}

/// The way from a ladder to the floor by its top, facing its rungs (`path::ladder_mouth`), while `d` goes from that floor over the
/// hole to climb down, down or up the ladder's top level, or from there to that floor; else `None`.
fn mouth(world: &World, d: &Dwarf) -> Option<Dir> {
    let m = d.movement()?;
    let (hole, by_it) = match m.kind {
        MoveKind::Walk if world.is_ladder(m.to.down()) => {
            (m.to, d.next_cell() == Some(m.to.down()))
        }
        MoveKind::Walk => (m.from, true),
        MoveKind::LadderDown => (m.from, true),
        MoveKind::LadderUp => (m.to, true),
        _ => return None,
    };
    let floor = ladder_mouth(world, hole)?;
    let by_it = by_it
        && match m.kind {
            MoveKind::Walk => m.from == floor || m.to == floor,
            MoveKind::LadderUp => d.next_cell() == Some(floor),
            _ => true,
        };
    by_it.then(|| world.ladder_wall(hole.down())).flatten()
}

/// The dwarf's feet `alpha` of a tick after the sim's latest tick: along the move under way, or
/// standing in its cell.
fn shown_feet(world: &World, d: &Dwarf, alpha: f32) -> [f32; 3] {
    match d.movement() {
        Some(m) => m.feet_at(world, alpha),
        None => standing_position(world, d.pos),
    }
}

/// The move under way `alpha` of a tick after the sim's latest tick, with its progress (0 to 1).
fn shown_move(d: &Dwarf, alpha: f32) -> Option<(Movement, f32)> {
    d.movement().filter(|m| m.wait == 0).map(|m| {
        let progress = ((m.elapsed as f32 + alpha) / m.ticks() as f32).min(1.0);
        (m, progress)
    })
}

/// "Name: what he does and why" for one dwarf; for several on one cell, each "Name: activity",
/// joined by " · ". `on`: (name, why text, activity) of each.
fn who_line(on: &[(&str, String, Activity)]) -> String {
    match on {
        [(name, why, _)] => format!("{name}: {why}"),
        _ => (on.iter())
            .map(|(name, _, activity)| {
                let what = match activity {
                    Activity::Idle => "idle",
                    Activity::Walking => "walking",
                    Activity::Digging => "digging",
                };
                format!("{name}: {what}")
            })
            .collect::<Vec<_>>()
            .join(" · "),
    }
}

/// How far, in blocks, each dwarf is drawn aside, so that two dwarves in one cell, passing
/// through one or swapping two, brush past each other instead of merging (the 3D view only: the
/// sim is unchanged). `feet`: each one's shown feet; `going`: the way he moves (x, z), zero when he stands.
/// Each pair on one level closer than a cell is pushed apart, one the opposite way of the other, across the way one
/// goes past the other, by what lacks for `ABREAST` between them as they pass: to the side each passes on, or, head on,
/// the lower index to his right; but those already `drawn` aside from each other stay so: at a corner two that walked together
/// changed sides, through each other. (Each across his own way, a turning or a standing one was walked through.) The push eases
/// in from a cell apart to full at `SIDE_FULL`, and out the same way; several add up to at most `SIDE_STEP`. One who is `down`, asleep or at
/// his meal, stays where he is: who passes him goes all the way round, `PAST_DOWN` at most.
fn side_offsets(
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
struct Climb {
    up: bool,
    /// The way he goes, level, 1 long.
    way: [f32; 2],
    /// Round the post of a spiral.
    winds: bool,
}

/// How far each dwarf who takes stairs is drawn aside for those who come the other way: each keeps to his right, from before they meet until
/// they are past, so that all who go up are on one side and all who go down on the other. `None` for one who meets nobody there. Those who go the
/// same way are one behind the other (`Sim::headway`).
fn stair_lanes(feet: &[[f32; 3]], stairs: &[Option<Climb>]) -> Vec<Option<[f32; 2]>> {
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
fn off_the_walls(full: impl Fn(Pos) -> bool, feet: [f32; 3], aside: [f32; 2]) -> [f32; 2] {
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

/// Which way a felled tree on `base`, `height` levels tall, falls (main.gd tips its prop over that
/// way): the side `away` (x, z) points to most, else the two across it, the nearer to `away`
/// first; never back towards the dwarf who felled it. A side is open when no block stands where
/// the tree sweeps through and comes to rest: a band three cells wide, `k` = 1 to `height` - 1
/// cells out, from its base's level up `height` - 1 - `k` levels (at most). `None` when no side is
/// open: it sinks where it stands.
fn fall_direction(world: &World, base: Pos, height: i32, away: [f32; 2]) -> Option<Dir> {
    let along = |d: Dir| {
        let (dx, dz) = d.delta();
        dx as f32 * away[0] + dz as f32 * away[1]
    };
    let mut sides = Dir::ALL;
    sides.sort_by(|a, b| along(*b).total_cmp(&along(*a)));
    let open = |d: Dir| {
        let (dx, dz) = d.delta();
        (1..height).all(|k| {
            (-1..=1).all(|s| {
                (0..height - k)
                    .all(|j| world.is_air(base.offset(dx * k + dz * s, j, dz * k + dx * s)))
            })
        })
    };
    sides[..3].iter().copied().find(|&d| open(d))
}

/// The lowest and highest corner blocks of a room of `height` levels, its floor the rectangle from
/// `from` to `to` on `from`'s level.
fn room_corners(from: Vector3i, to: Vector3i, height: i32) -> (Pos, Pos) {
    (
        Pos::new(from.x.min(to.x), from.y, from.z.min(to.z)),
        Pos::new(from.x.max(to.x), from.y + height - 1, from.z.max(to.z)),
    )
}

/// The size of a drag, for the HUD: "3 × 1", and its height over a wall, "3 × 1, 2 high".
fn drag_size(from: Vector3i, to: Vector3i) -> String {
    let by = |a: i32, b: i32| (a - b).abs() + 1;
    let flat = format!("{} × {}", by(from.x, to.x), by(from.z, to.z));
    match by(from.y, to.y) {
        1 => flat,
        high => format!("{flat}, {high} high"),
    }
}

/// The access asked for a room (`TerrierSim::check_room`).
/// `up` and `more` as `TerrierSim::check_room` takes them.
fn room_wish(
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
fn more_asked(wish: &RoomWish) -> Array<Vector4i> {
    let ways = wish.more.iter().flatten();
    ways.map(|w| {
        let kind = i32::from(w.kind == Access::Stairs);
        Vector4i::new(w.at.x, w.at.z, kind, w.levels)
    })
    .collect()
}

/// The room `ordered`, as GDScript names it (-1: none), while it is not finished.
fn room_ordered(sim: &Sim, reaches: &[Reach], ordered: i64) -> Option<RoomWork> {
    sim.room_ordered(OrderId(u64::try_from(ordered).ok()?), reaches)
}

/// The room `ordered` (-1: none), or the one planned in its place since, that has `low` in it.
fn room_work(sim: &Sim, reaches: &[Reach], ordered: i64, low: Pos) -> Option<RoomWork> {
    if ordered < 0 {
        return None;
    }
    room_ordered(sim, reaches, ordered)
        .or_else(|| sim.room_ordered(sim.ordered_room_at(low)?, reaches))
}

/// The stairs a spiral alone was ordered as, `{cell, levels}` as `check_stairs` takes them, from the end dwarves walk to, else the one in the
/// open, else its foot; empty for a room.
fn stairs_of(world: &World, work: &RoomWork, reaches: &[Reach]) -> VarDictionary {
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
fn work_text(work: &RoomWork) -> (String, &'static str) {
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
fn way_in_text(plan: &RoomPlan) -> String {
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
fn verdict(plan: &Result<RoomPlan, RoomError>) -> (String, &'static str) {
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
fn well(low: Pos, high: Pos, plan: &RoomPlan) -> bool {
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
fn room_answer(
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
fn outlet_answer(outlet: &Outlet) -> VarDictionary {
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
fn too_high(answer: &mut VarDictionary, low: Pos, high: Pos, fit: Option<(i32, i32)>) {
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
fn room_dict(room: &DugRoom) -> VarDictionary {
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
fn room_size(low: Pos, high: Pos) -> String {
    format!(
        "{} × {}, {} high",
        high.x - low.x + 1,
        high.z - low.z + 1,
        high.y - low.y + 1
    )
}

/// Whether the plan walls the room's old ladder up.
fn walls_up(plan: &RoomPlan) -> bool {
    (plan.steps.last()).is_some_and(|s| s.1 == OrderKind::Fill)
}

/// The stones the plan lays.
fn stones_to_lay(plan: &RoomPlan) -> usize {
    plan.steps.iter().filter(|s| s.1.builds()).count()
}

/// "; 6 stones to lay", and whether the colony has them: rock dug meanwhile gives more.
fn stones_for(sim: &Sim, laid: usize) -> String {
    match (laid, sim.stones() as usize) {
        (0, _) => String::new(),
        (1, 0) => "; 1 stone to lay, none there: dig rock".to_owned(),
        (n, there) if there < n => format!("; {n} stones to lay, only {there} there: dig rock"),
        (1, _) => "; 1 stone to lay".to_owned(),
        (n, _) => format!("; {n} stones to lay"),
    }
}

/// The levels of the room's old ladder the plan takes down.
fn ladder_gone(plan: &RoomPlan) -> usize {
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
fn ladder_text<T>(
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
fn ladder_levels_given<T>(
    steps: &[(Pos, OrderKind)],
    tried: &[(Pos, Result<T, DigError>)],
) -> usize {
    (tried.iter())
        .filter(|(p, r)| r.is_ok() && steps.iter().any(|(q, k)| q == p && k.is_ladder()))
        .count()
}

/// The horizontal direction of a unit vector, if it is one.
pub(crate) fn vector_dir(v: Vector3i) -> Option<Dir> {
    Dir::ALL
        .into_iter()
        .find(|d| v.y == 0 && d.delta() == (v.x, v.z))
}

/// Up, or the outward normal of the slope when `cell` is a ramp.
fn ground_normal(world: &terrier_sim::World, cell: Pos) -> Vector3 {
    match world.ramp(cell) {
        Some(d) => {
            let (dx, dz) = d.delta();
            Vector3::new(-dx as f32, 1.0, -dz as f32).normalized()
        }
        None => Vector3::UP,
    }
}

/// Where the dwarf `id` is in the sim's list: what the views and the scripts know him by (`index`). None when he is not in it.
pub fn index_of(dwarves: &[Dwarf], id: DwarfId) -> Option<usize> {
    dwarves.iter().position(|d| d.id == id)
}

/// `sim` is the state right after the tick that reported it, `report` that tick's report (its
/// block changes and felled trees).
fn event_dict(event: &Event, sim: &Sim, report: &TickReport) -> Option<VarDictionary> {
    Some(match *event {
        Event::DigHit {
            dwarf,
            target,
            hit,
            hits_needed,
            order,
        } => {
            let world = sim.world();
            // A block smoothed stays, one being laid breaks no more; by its last hit the task is gone.
            let was = (report.changed_blocks.iter()).find(|c| c.pos == target);
            let laid = was.is_some_and(|c| c.from == Block::AIR && c.to != Block::AIR);
            let smoothing = match sim.tasks().iter().find(|t| t.id == order) {
                Some(task) => {
                    task.kind.is_smoothing() || (task.kind.builds() && !world.is_full(target))
                }
                None => laid || world.is_smooth(target) || world.is_smooth_floor(target),
            };
            let dwarf = index_of(sim.dwarves(), dwarf)?;
            let cell = sim.dwarves()[dwarf].pos;
            // A tree's cell is open air: the tree is what is struck, standing or felled by this hit.
            let tree = world.object_at(target).is_some() || report.felled.contains(&target);
            let (kind, color, top_color) = if tree {
                ("Tree".to_owned(), TREE_BARK, TREE_LEAVES)
            } else {
                let kind = match hit::struck_kind(world, &report.changed_blocks, target) {
                    BlockKind::Air => BlockKind::Rock, // the stone he lays
                    kind => kind,
                };
                (
                    format!("{kind:?}"),
                    wall_color(kind),
                    block_color(kind, true),
                )
            };
            let srgb = |c: [f32; 3]| Color::from_rgba(c[0], c[1], c[2], 1.0);
            dict(&[
                ("type", "dig_hit".to_variant()),
                ("dwarf", (dwarf as i64).to_variant()),
                ("target", to_v3i(target).to_variant()),
                ("hit", (hit as i64).to_variant()),
                ("hits_needed", (hits_needed as i64).to_variant()),
                (
                    "face",
                    to_v3i(hit::struck_face(world, cell, target)).to_variant(),
                ),
                ("kind", kind.to_variant()),
                ("tree", tree.to_variant()),
                ("smoothing", smoothing.to_variant()),
                ("color", srgb(color).to_variant()),
                ("top_color", srgb(top_color).to_variant()),
            ])
        }
        Event::OrderFailed { target, reason, .. } => dict(&[
            ("type", "order_failed".to_variant()),
            ("target", to_v3i(target).to_variant()),
            ("reason", reason.to_string().to_variant()),
        ]),
        // The sim's own line, and the order marks to redraw: a ladder's orders went with it, or a room's are others.
        Event::LadderStopped { target, .. } => dict(&[
            ("type", "ladder_stopped".to_variant()),
            ("target", to_v3i(target).to_variant()),
            ("text", sim.journal_line(event)?.to_variant()),
        ]),
        Event::RoomReplanned { low, .. } => dict(&[
            ("type", "ladder_stopped".to_variant()),
            ("target", to_v3i(low).to_variant()),
            ("text", sim.journal_line(event)?.to_variant()),
        ]),
        Event::CavernFound { at, blocks, .. } => dict(&[
            ("type", "cavern_found".to_variant()),
            ("at", to_v3i(at).to_variant()),
            ("blocks", (blocks as i64).to_variant()),
        ]),
        Event::ChatStarted { a, b } => {
            let [a, b] = [index_of(sim.dwarves(), a)?, index_of(sim.dwarves(), b)?];
            let name = |i: usize| sim.dwarves()[i].name.to_variant();
            dict(&[
                ("type", "chat_started".to_variant()),
                ("a", (a as i64).to_variant()),
                ("b", (b as i64).to_variant()),
                ("a_name", name(a)),
                ("b_name", name(b)),
            ])
        }
        Event::StockpileFull { loose, .. } => dict(&[
            ("type", "stockpile_full".to_variant()),
            ("loose", (loose as i64).to_variant()),
        ]),
        // Needs and food: the sim's own line (`Sim::journal_line`).
        Event::NeedUrgent { .. }
        | Event::NeedEmpty { .. }
        | Event::NoFood { .. }
        | Event::FoodLow { .. } => dict(&[
            ("type", "journal".to_variant()),
            ("text", sim.journal_line(event)?.to_variant()),
        ]),
        Event::OrderStarted { .. }
        | Event::OrderCompleted { .. }
        | Event::TaskReleased { .. }
        | Event::TaskLeft { .. }
        | Event::Eating { .. } => {
            return None;
        }
    })
}

/// Ticks until dwarf `i` no longer chats with his partner, at most `most`; 0 when he does not
/// chat. Looked ahead on a copy of `sim`, so true while no order changes its course. A new chat
/// with the same partner started in the same tick counts as the same: the map's lively look sees
/// no end either.
fn chat_ticks_left(sim: &Sim, i: usize, most: u32) -> u32 {
    let Some(partner) = sim.dwarves()[i].chatting_with() else {
        return 0;
    };
    let mut ahead = sim.clone();
    for t in 1..=most {
        ahead.tick();
        if ahead.dwarves()[i].chatting_with() != Some(partner) {
            return t;
        }
    }
    most
}

/// `view_depths`: how high a tree or anything else stands over its ground, how far under the level shown the cut lets see, and how far
/// round the view counts too, in metres.
const TREE_ROOM: i32 = 6;
const CUT_DEPTH: i32 = 4;
const VIEW_MARGIN: f32 = 1.5;

/// A new game: `count` dwarves on a world of `size` from `seed`, needs off unless `needs`, with
/// hidden caverns only with `caverns`, its lowland as `land` says.
fn new_sim(seed: i64, size: Pos, count: usize, needs: bool, caverns: bool, land: Land) -> Sim {
    let mut sim = Sim::with_land(seed as u64, size, count, caverns, land);
    if !needs {
        sim.set_needs(false);
    }
    sim
}

/// The size of a world of `x` by `z` cells and `levels` levels, or why it is refused, in the player's words.
fn size_of(x: i64, levels: i32, z: i64) -> Result<Pos, String> {
    let (Ok(x), Ok(z)) = (i32::try_from(x), i32::try_from(z)) else {
        return Err(format!("world {x} x {z} is out of range"));
    };
    let size = Pos::new(x, levels, z);
    check_size(size).map(|()| size)
}

/// The blocks among `targets` something stands on, by why each was refused.
fn blocked_among(
    targets: &[Pos],
    refused: impl Iterator<Item = Option<DigError>>,
) -> Vec<(Pos, Obstacle)> {
    (targets.iter().zip(refused))
        .filter_map(|(&p, e)| Some((p, Obstacle::of(e?)?)))
        .collect()
}

fn obstacles(blocked: &[(Pos, Obstacle)]) -> Vec<Obstacle> {
    blocked.iter().map(|&(_, o)| o).collect()
}

/// For GDScript: `{block: Vector3i, what: String}` each.
fn blocked_marks(blocked: &[(Pos, Obstacle)]) -> Array<VarDictionary> {
    (blocked.iter())
        .map(|&(p, o)| {
            dict(&[
                ("block", to_v3i(p).to_variant()),
                ("what", o.name().to_variant()),
            ])
        })
        .collect()
}

/// Whether one who stands in `a` sees one in `b` (`in_sight`): on one level, or one level apart with nothing over the
/// lower one, over whose edge they look.
fn sees(world: &World, a: Pos, b: Pos) -> bool {
    let (low, high) = if a.y <= b.y { (a, b) } else { (b, a) };
    match high.y - low.y {
        0 => in_sight(world, a, b),
        1 => !world.is_full(low.up()) && in_sight(world, low.up(), high),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::worldgen::DEFAULT_SIZE;

    /// A climber is drawn against the ladder (towards its wall) all along it but on its foot's
    /// floor and on its top, where he steps on and off, with no jump between.
    #[test]
    fn a_climber_is_held_against_the_ladder_between_its_foot_and_its_top() {
        // Ladder blocks 3 to 6 on a cube, against its east wall: its top (the way out) is 7.
        let mut w = World::new(Pos::new(16, 16, 16));
        w.set(Pos::new(3, 2, 3), BlockKind::Rock);
        for y in 3..=6 {
            w.set(Pos::new(4, y, 3), BlockKind::Rock);
            w.set_ladder(Pos::new(3, y, 3), BlockKind::Rock, Dir::PlusX);
        }
        let column = |y| Pos::new(3, y, 3);
        let on = |feet: f32| ladder_hold(&w, column(feet.floor().min(6.0) as i32), feet);
        assert_eq!(on(3.0), Vector3::ZERO, "on the foot's floor");
        assert_eq!(on(7.0), Vector3::ZERO, "on the top");
        for feet in [3.4, 4.0, 5.5, 6.6] {
            assert_eq!(on(feet), Vector3::new(1.0, 0.0, 0.0), "feet at {feet}");
        }
        // A hundredth of a level apart, never more apart than the eased step's steepest (1.5 /
        // LADDER_STEP_ON a level).
        let mut last = Vector3::ZERO;
        for k in 0..=400 {
            let now = on(3.0 + k as f32 / 100.0);
            assert!(now.distance_to(last) < 0.04, "a jump at {k}");
            last = now;
        }
        // Over its top, or off the ladder: none.
        assert_eq!(ladder_hold(&w, Pos::new(3, 7, 3), 7.0), Vector3::ZERO);
        assert_eq!(ladder_hold(&w, Pos::new(5, 3, 3), 3.5), Vector3::ZERO);
    }

    /// A dwarf is found by his id once one before him has gone.
    #[test]
    fn a_dwarf_is_found_whatever_his_place_in_the_list() {
        let mut dwarves = Sim::with_dwarves(42, 3, false).dwarves().to_vec();
        let ids: Vec<DwarfId> = dwarves.iter().map(|d| d.id).collect();
        let places = |dwarves: &[Dwarf]| [0, 1, 2].map(|i| index_of(dwarves, ids[i]));
        assert_eq!(places(&dwarves), [Some(0), Some(1), Some(2)]);
        dwarves.remove(0);
        assert_eq!(places(&dwarves), [None, Some(0), Some(1)]);
    }

    /// The ticks a chat has left, looked ahead, are the ticks it goes on for.
    #[test]
    fn a_chats_ticks_left_are_when_it_ends() {
        let mut sim = new_sim(42, DEFAULT_SIZE, 12, false, true, Land::Broken);
        let mut checked = 0;
        while checked < 5 {
            sim.tick();
            assert!(sim.tick_count() < 5000, "too few chats");
            let Some(i) = (0..12).find(|&i| sim.dwarves()[i].chatting_with().is_some()) else {
                continue;
            };
            let partner = sim.dwarves()[i].chatting_with();
            let left = chat_ticks_left(&sim, i, 1000);
            assert!(left > 0 && left < 1000);
            for _ in 1..left {
                sim.tick();
                assert_eq!(sim.dwarves()[i].chatting_with(), partner);
            }
            sim.tick();
            assert_ne!(sim.dwarves()[i].chatting_with(), partner);
            assert_eq!(
                chat_ticks_left(&sim, i, 1000) == 0,
                sim.dwarves()[i].chatting_with().is_none()
            );
            checked += 1;
        }
    }

    /// A new game started with needs off has them off and no food; with them on, its starting
    /// food and needs on.
    #[test]
    fn a_new_game_keeps_needs_off() {
        let off = new_sim(42, DEFAULT_SIZE, 3, false, true, Land::Broken);
        assert!(!off.needs_on());
        assert_eq!(off.rations(), 0);
        let on = new_sim(42, DEFAULT_SIZE, 3, true, true, Land::Broken);
        assert!(on.needs_on());
        assert!(on.rations() > 0);
    }

    /// Every pebble of a full cell, turned any way, stays inside the cell with a margin: its
    /// footprint reaches at most 0.16 m from its spot (tools/blender/build_rocks.py, a stone's
    /// `reach`).
    #[test]
    fn pebbles_stay_inside_their_cell() {
        let mut w = World::new(Pos::new(4, 4, 4));
        for z in 0..4 {
            for x in 0..4 {
                w.set(Pos::new(x, 0, z), BlockKind::Rock);
            }
        }
        let cell = Pos::new(1, 1, 2);
        let reach = 0.16;
        let spots: Vec<Vector3> = pebbles(&w, cell, PEBBLES_MAX).collect();
        assert_eq!(spots.len(), 5);
        for p in spots {
            let off = Vector2::new(p.x - 1.5, p.z - 2.5);
            assert!(off.length() + reach <= 0.3, "{p:?}");
            assert!((1.0..1.0 + 2.0 * PEBBLE_LAYER).contains(&p.y), "{p:?}");
        }
    }

    /// A felled tree falls away from the dwarf when nothing stands in its way; a block in its
    /// band (beside it too) turns it to a side across, the open one; with both sides across shut
    /// too it sinks in place, never falling back on the dwarf. A block over its sweep (k cells
    /// out, height - k levels up or higher) is no obstacle.
    #[test]
    fn a_felled_tree_falls_where_no_block_stands() {
        let base = Pos::new(8, 2, 8);
        let ground = || {
            let mut w = World::new(Pos::new(16, 10, 16));
            for z in 0..16 {
                for x in 0..16 {
                    w.set(Pos::new(x, 1, z), BlockKind::Dirt);
                }
            }
            w
        };
        let east = [1.0, 0.2];
        for h in terrier_sim::TREE_HEIGHTS {
            let mut w = ground();
            assert_eq!(fall_direction(&w, base, h, east), Some(Dir::PlusX));
            assert_eq!(fall_direction(&w, base, h, [-0.1, -1.0]), Some(Dir::MinusZ));
            w.set(base.offset(1, h - 1, 0), BlockKind::Rock);
            w.set(base.offset(h - 1, 1, 1), BlockKind::Rock);
            assert_eq!(
                fall_direction(&w, base, h, east),
                Some(Dir::PlusX),
                "over its sweep"
            );
            w.set(base.offset(h - 1, 0, -1), BlockKind::Rock);
            assert_eq!(
                fall_direction(&w, base, h, east),
                Some(Dir::PlusZ),
                "beside its band"
            );
            w.set(base.offset(0, h - 2, 1), BlockKind::Rock);
            assert_eq!(fall_direction(&w, base, h, east), Some(Dir::MinusZ));
            w.set(base.offset(-1, 0, -2), BlockKind::Rock);
            assert_eq!(
                fall_direction(&w, base, h, east),
                None,
                "never back on the dwarf"
            );
        }
    }

    #[test]
    fn the_hover_names_every_dwarf_on_the_cell() {
        let halvar = (
            "Halvar",
            "digging (priority 4, the nearest: 1 blocks)".to_owned(),
        );
        let dagna = ("Dagna", "wandering".to_owned());
        assert_eq!(who_line(&[]), "");
        assert_eq!(
            who_line(&[(halvar.0, halvar.1.clone(), Activity::Digging)]),
            "Halvar: digging (priority 4, the nearest: 1 blocks)"
        );
        assert_eq!(
            who_line(&[
                (halvar.0, halvar.1, Activity::Digging),
                (dagna.0, dagna.1, Activity::Walking)
            ]),
            "Halvar: digging · Dagna: walking"
        );
    }

    /// Pushed aside, he keeps off the rock beside him, never past where he was nor the other way.
    #[test]
    fn a_dwarf_pushed_aside_stays_out_of_the_walls() {
        let near = |a: [f32; 2], b: [f32; 2]| {
            assert!(
                (0..2).all(|k| (a[k] - b[k]).abs() < 1e-4),
                "{a:?}, not {b:?}"
            )
        };
        let corridor = |p: Pos| p.z != 5;
        near(
            off_the_walls(corridor, [5.5, 3.0, 5.5], [0.0, 0.33]),
            [0.0, 0.28],
        );
        near(
            off_the_walls(corridor, [5.5, 3.0, 5.5], [0.33, 0.0]),
            [0.33, 0.0],
        );
        // By the wall already, as round a winding stair: not towards it, but away from it.
        near(
            off_the_walls(corridor, [5.5, 3.0, 5.1], [0.0, -0.3]),
            [0.0, 0.0],
        );
        near(
            off_the_walls(corridor, [5.5, 3.0, 5.1], [0.0, 0.3]),
            [0.0, 0.3],
        );
        let corner = |p: Pos| p.x > 5 && p.z > 5;
        near(
            off_the_walls(corner, [5.7, 3.0, 5.8], [0.2, 0.2]),
            [0.08, 0.2],
        );
    }

    /// Two dwarves walking head on along x through one cell: aside along z, on opposite sides, shoulder to shoulder
    /// when their feet meet, easing in from a cell apart; none for a dwarf alone or two a cell apart (chatting, say).
    /// Three in one cell spread over both sides and the middle. Crossing at right angles, or one walking through
    /// another who stands, they are as far apart.
    #[test]
    fn dwarves_sharing_or_crossing_a_cell_are_drawn_apart() {
        let (east, west, south, still) = ([1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, 0.0]);
        let at = |x: f32, z: f32| [x, 3.0, z];
        let side = |a: f32, b: f32| {
            side_offsets(
                &[at(a, 0.5), at(b, 0.5)],
                &[east, west],
                &[[0.0; 2]; 2],
                &[false; 2],
                &[None; 2],
            )
        };
        assert_eq!(
            side_offsets(&[at(0.5, 0.5)], &[east], &[[0.0; 2]], &[false], &[None]),
            vec![[0.0, 0.0]]
        );
        assert_eq!(side(0.5, 1.5), vec![[0.0, 0.0], [0.0, 0.0]], "a cell apart");
        assert_eq!(
            side(1.0, 1.0),
            vec![[0.0, 0.33], [0.0, -0.33]],
            "opposite sides"
        );
        let mut last = 0.0;
        for k in 0..=20 {
            let gap = 1.0 - k as f32 / 20.0;
            let o = side(1.0 - gap / 2.0, 1.0 + gap / 2.0);
            assert_eq!(o[0][0], 0.0, "across the way only");
            assert!(
                o[0][1] >= last && o[0][1] <= 0.33,
                "eases in: {o:?} at {gap}"
            );
            assert_eq!(o[1][1], -o[0][1]);
            last = o[0][1];
        }
        let three = side_offsets(
            &[at(1.0, 1.0); 3],
            &[east, east, east],
            &[[0.0; 2]; 3],
            &[false; 3],
            &[None; 3],
        );
        assert_eq!(three, vec![[0.0, 0.33], [0.0, 0.0], [0.0, -0.33]]);
        let other_level = side_offsets(
            &[at(1.0, 1.0), [1.0, 4.0, 1.0]],
            &[east, east],
            &[[0.0; 2]; 2],
            &[false; 2],
            &[None; 2],
        );
        assert_eq!(other_level, vec![[0.0, 0.0], [0.0, 0.0]]);
        // All along the way past each other, at every offset between their ways.
        for ways in [[east, west], [east, south], [east, still], [still, south]] {
            for late in [-0.6, -0.3, 0.0, 0.3, 0.6] {
                for k in -20..=20 {
                    let t = k as f32 / 20.0;
                    let feet = [
                        at(1.0 + ways[0][0] * t, 1.0 + ways[0][1] * t),
                        at(1.0 + ways[1][0] * (t + late), 1.0 + ways[1][1] * (t + late)),
                    ];
                    let o = side_offsets(&feet, &ways, &[[0.0; 2]; 2], &[false; 2], &[None; 2]);
                    let apart = (feet[0][0] + o[0][0] - feet[1][0] - o[1][0])
                        .hypot(feet[0][2] + o[0][1] - feet[1][2] - o[1][1]);
                    assert!(apart > 0.5, "{ways:?} {late} at {t}: {apart} apart");
                }
            }
        }
    }

    #[test]
    fn who_lies_down_stays_there_and_is_passed_wider() {
        let feet = [[0.5, 1.0, 0.5], [0.6, 1.0, 0.5]];
        let ways = [[0.0, 0.0], [1.0, 0.0]];
        let o = side_offsets(&feet, &ways, &[[0.0; 2]; 2], &[true, false], &[None; 2]);
        assert_eq!(o[0], [0.0, 0.0]);
        assert!(o[1][1].abs() > 0.45, "{o:?}");
    }

    /// Two dwarves walk one behind the other round a corner, drawn aside a little later than told (dwarf_view.gd `SIDE_EASE`): whichever way
    /// they turn, neither goes through the other.
    #[test]
    fn dwarves_together_keep_their_sides_round_a_corner() {
        let (tick, ease) = (0.05_f32, 1.0 - (-10.0_f32 * 0.05).exp());
        for (first, then) in [
            ([1.0, 0.0], [0.0, 1.0]),
            ([1.0, 0.0], [0.0, -1.0]),
            ([-1.0, 0.0], [0.0, 1.0]),
            ([0.0, 1.0], [-1.0, 0.0]),
            ([0.0, -1.0], [-1.0, 0.0]),
        ] {
            for behind in [0.1, 0.2, 0.3] {
                let mut drawn = [[0.0_f32; 2]; 2];
                for k in 0..80 {
                    let gone = [k as f32 * tick * 2.0, k as f32 * tick * 2.0 - behind];
                    let way = gone.map(|g| if g < 3.0 { first } else { then });
                    let feet = gone.map(|g| {
                        let (a, b) = (g.min(3.0), (g - 3.0).max(0.0));
                        [first[0] * a + then[0] * b, 3.0, first[1] * a + then[1] * b]
                    });
                    let to = side_offsets(&feet, &way, &drawn, &[false; 2], &[None; 2]);
                    for i in 0..2 {
                        for c in 0..2 {
                            drawn[i][c] += (to[i][c] - drawn[i][c]) * ease;
                        }
                    }
                    let apart = (feet[0][0] + drawn[0][0] - feet[1][0] - drawn[1][0])
                        .hypot(feet[0][2] + drawn[0][1] - feet[1][2] - drawn[1][1]);
                    assert!(
                        k < 10 || apart > 0.4,
                        "{first:?} {then:?} {behind} at {k}: {apart} apart"
                    );
                }
            }
        }
    }

    #[test]
    fn a_dwarf_sees_into_an_open_pit_but_not_through_a_wall_or_a_floor() {
        let mut world = World::new(Pos::new(9, 8, 9));
        for x in 0..9 {
            for y in 0..3 {
                world.set(Pos::new(x, y, 4), BlockKind::Rock);
            }
        }
        let (me, pit) = (Pos::new(1, 3, 4), Pos::new(4, 2, 4));
        world.set(pit, BlockKind::Air);
        assert!(sees(&world, me, pit) && sees(&world, pit, me));
        assert!(sees(&world, me, Pos::new(6, 3, 4)));
        world.set(pit.up(), BlockKind::Rock); // a roof on the pit, a wall on the level above
        assert!(!sees(&world, me, pit));
        assert!(!sees(&world, me, Pos::new(6, 3, 4)));
        assert!(!sees(&world, me, Pos::new(1, 1, 4)));
    }

    /// The shown moment is one moment: the dig (activity and hit timer) never shows while the walk
    /// to it does, and the shown feet move continuously across ticks, onto the dig spot.
    #[test]
    fn dig_shows_only_after_the_walk_to_it_ends() {
        let mut world = World::new(Pos::new(16, 8, 16));
        for y in 0..3 {
            for z in 0..16 {
                for x in 0..16 {
                    world.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        let mut sim = Sim::with_world(7, world, &[Pos::new(2, 3, 2)]);
        let target = Pos::new(9, 2, 2); // dug from (8, 3, 2), six walks away
        sim.order_dig(target).unwrap();
        let alphas = [0.0, 0.25, 0.5, 0.75, 0.999];
        let (mut walked, mut dug) = (0, 0);
        let mut last: Option<[f32; 3]> = None;
        while sim.designated_blocks().next().is_some() {
            assert!(sim.tick_count() < 200, "the dig never ended");
            sim.tick();
            let d = &sim.dwarves()[0];
            for alpha in alphas {
                let feet = shown_feet(sim.world(), d, alpha);
                if let Some(prev) = last {
                    let jump = (0..3)
                        .map(|i| (feet[i] - prev[i]).abs())
                        .fold(0.0, f32::max);
                    // A quarter of a tick, hurrying to work: a quarter of a fifth of a block.
                    let most = 0.3 / terrier_sim::FAST_STEP_TICKS as f32;
                    assert!(jump < most, "tick {}: feet jump {jump}", sim.tick_count());
                }
                last = Some(feet);
                match (shown_move(d, alpha), d.activity()) {
                    (Some(_), Activity::Walking) => walked += 1,
                    (Some((m, _)), a) => panic!("tick {}: {a:?} during {m:?}", sim.tick_count()),
                    (None, Activity::Digging) => {
                        assert!(d.ticks_to_next_hit().is_some());
                        assert_eq!(feet, standing_position(sim.world(), Pos::new(8, 3, 2)));
                        dug += 1;
                    }
                    (None, _) => {}
                }
            }
        }
        assert!(walked > 0 && dug > 0, "walked {walked}, dug {dug}");
    }

    /// The ladder tool's readout: the levels it links, how many it would carve, where it stops
    /// and why, each level by its number; nothing to carve, the click's refusal.
    #[test]
    fn ladder_text_names_the_levels_it_links_and_where_it_stops() {
        let cell = Pos::new(4, 7, 4);
        let w = World::new(Pos::new(8, 12, 8));
        let steps = |up| ladder_steps(&w, cell, 4, up);
        let ok = |s: &[(Pos, OrderKind)]| -> Vec<(Pos, Result<(), DigError>)> {
            s.iter().map(|&(p, _)| (p, Ok(()))).collect()
        };
        let down = steps(false);
        assert_eq!(
            ladder_text(&w, 7, 3, &down, &ok(&down)),
            "Ladder · level 7 → 3 · 4 levels"
        );
        let mut stopped = ok(&down[..2]);
        stopped.push((down[2].0, Err(DigError::NoSupport)));
        assert_eq!(
            ladder_text(&w, 7, 3, &down, &stopped),
            "Ladder · level 7 → 5 · 2 of 4 levels; stops at level 5: open air under level 4"
        );
        assert_eq!(
            ladder_text::<()>(&w, 7, 3, &down, &[(down[0].0, Err(DigError::NoSupport))]),
            "Can't carve a ladder: open air under level 6"
        );
        assert_eq!(
            ladder_text::<()>(&w, 7, 3, &down, &[(down[1].0, Err(DigError::NotSolid))]),
            "Can't carve a ladder: open air at level 5"
        );
        let up = steps(true);
        assert_eq!(
            ladder_text(&w, 7, 8, &up[..1], &ok(&up[..1])),
            "Ladder · level 7 → 8 · 1 level"
        );
        assert_eq!(
            ladder_text::<()>(&w, 7, 7, &[], &[]),
            "Ladder · level 7: PgDn / PgUp to set the depth"
        );
    }
}
