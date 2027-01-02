//! A dwarf as the sim has him: where he is, what he is at and why, his step, his dig.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use super::berries::BerryJob;
use super::free_time::{ChatPose, Doing, Pastime};
use super::haul::HaulJob;
use super::items::ItemKind;
use super::needs::{NeedJob, Needs};
use super::tasks::{OrderKind, Priority};
use super::{DwarfId, OrderId, pace};
use crate::path::{MoveKind, Pace, feet_position};
use crate::world::{Dir, Pos, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    Idle,
    Walking,
    Digging,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Step {
    pub(super) to: Pos,
    pub(super) kind: MoveKind,
    pub(super) elapsed: u32,
    /// Chosen as the step starts (`Sim::start_step`). Written only when hurrying.
    #[serde(default, skip_serializing_if = "Pace::unsaved")]
    pub(super) pace: Pace,
    /// Ticks he waits first, for the one before him on the stairs to be ahead (`Sim::headway`).
    #[serde(default, skip_serializing_if = "pace::no_wait")]
    pub(super) wait: u32,
}

/// A move in progress: from the dwarf's cell to the next, `elapsed` of `ticks()` ticks done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Movement {
    pub kind: MoveKind,
    pub from: Pos,
    pub to: Pos,
    pub elapsed: u32,
    pub pace: Pace,
    /// He stands in `from` still, for so many ticks.
    pub wait: u32,
}

impl Movement {
    /// How long the whole move takes, in ticks.
    pub fn ticks(&self) -> u32 {
        self.kind.ticks(self.pace)
    }

    /// Fraction done, 0 when it starts, 1 when it ends.
    pub fn progress(&self) -> f32 {
        self.elapsed as f32 / self.ticks() as f32
    }

    /// Feet position `extra_ticks` (fractional) after now, clamped to the move's end.
    pub fn feet_at(&self, world: &World, extra_ticks: f32) -> [f32; 3] {
        let extra = if self.wait > 0 { 0.0 } else { extra_ticks };
        let t = (self.elapsed as f32 + extra) / self.ticks() as f32;
        feet_position(world, self.from, self.to, self.kind, t)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum DigStage {
    Walking {
        path: VecDeque<Pos>,
    },
    /// To the stone he is to lay (`OrderKind::builds`), lying loose or stacked in `from`: it is his from the start.
    Fetching {
        from: Pos,
        path: VecDeque<Pos>,
    },
    /// `waiting`: the last hit is held because a dwarf stands on the block (see `update_dwarf`).
    Digging {
        hits: u32,
        until_next: u32,
        waiting: bool,
    },
}

/// The task a dwarf has reserved and his progress on it. `target` and `kind` are the task's;
/// `priority` and `distance` are why he took it (the task's priority then, and how far it was).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct DigJob {
    pub(super) order: OrderId,
    pub(super) target: Pos,
    pub(super) kind: OrderKind,
    pub(super) priority: Priority,
    pub(super) distance: u32,
    pub(super) stage: DigStage,
    /// He has the stone to lay with him. Not written when he has none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) stone: bool,
}

impl DigJob {
    /// The block the pickaxe works on now: a ramp order first clears the block above its target
    /// (headroom), then carves the target.
    pub(super) fn worked_block(&self, world: &World) -> Pos {
        if self.kind.needs_headroom() && world.get(self.target.up()).is_solid() {
            self.target.up()
        } else {
            self.target
        }
    }
}

/// What a dwarf with a job does: a task of the list, hauling an item to the stockpile (a job
/// of its own, not a task), serving a need (eating, sleeping) or gathering berries. Saved as the job itself, so a
/// dig job reads as it always has; a need's is `{"Eat": ...}` or `{"Sleep": ...}`, a gatherer's `{"Pick": ...}` or `{"Bring": ...}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub(super) enum Job {
    Dig(DigJob),
    Haul(HaulJob),
    Need(NeedJob),
    Berries(BerryJob),
}

impl Job {
    pub(super) fn dig(&self) -> Option<&DigJob> {
        match self {
            Job::Dig(job) => Some(job),
            Job::Haul(_) | Job::Need(_) | Job::Berries(_) => None,
        }
    }

    fn haul(&self) -> Option<&HaulJob> {
        match self {
            Job::Haul(job) => Some(job),
            Job::Dig(_) | Job::Need(_) | Job::Berries(_) => None,
        }
    }
}

/// Why an idle dwarf is idle (last assignment), or that he steps aside: off a block to be dug,
/// or off a cell another dwarf holds (`stops`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Idle {
    #[default]
    NoTask,
    NoneReachable,
    StepAside,
}

/// What a dwarf does and why, for a "why" panel: plain data; `Sim::why_text` gives the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// No free task.
    NoTask,
    /// Free tasks wait, but he has no free spot to work any of them from.
    NoneReachable,
    /// Steps off a block a task changes, so its digger does not wait on him, or off a cell
    /// another dwarf holds (one stopped dwarf per cell, see `stops`).
    StepAside,
    /// Hauls an item of `kind` to the stockpile: walks to it, or `carrying` it, to the stockpile.
    Haul { kind: ItemKind, carrying: bool },
    /// Walks to or works on the task he took: the most urgent he could, then the nearest.
    /// `digging`: he works on it (swings at it); `felling`: it is a tree to fell.
    Task {
        order: OrderId,
        priority: Priority,
        distance: u32,
        digging: bool,
        felling: bool,
        /// The task is to smooth a wall or a floor (`OrderKind::is_smoothing`).
        smoothing: bool,
        /// It is a floor (`OrderKind::SmoothFloor`).
        floor: bool,
        /// The task is to lay a stone (`OrderKind::builds`).
        building: bool,
        /// He goes to fetch the stone.
        fetching: bool,
    },
    /// The block's last hit is held: a dwarf stands on it.
    Waiting { order: OrderId },
    /// Walks to a ration to eat it, or eats it (`eating`).
    Eat { eating: bool },
    /// Walks to where he sleeps, or sleeps (`asleep`).
    Sleep { asleep: bool },
    /// Walks to a bush to pick its berries, or picks them (`picking`).
    Berries { picking: bool },
    /// Brings them to the food.
    BringBerries,
    /// No task for him: free time (see `free_time`). `out_of_reach`: free tasks wait, but he has
    /// no free spot to work any of them from.
    FreeTime {
        pastime: Pastime,
        out_of_reach: bool,
    },
}

/// One dwarf: everything about him lives here, so he can later leave one game for another (his
/// job is the one part tied to this colony). Mood and thoughts will be fields next to `needs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dwarf {
    pub id: DwarfId,
    pub name: String,
    /// Cell the dwarf stands in (feet in this cell, on the block below).
    pub pos: Pos,
    pub(super) step: Option<Step>,
    pub(super) job: Option<Job>,
    pub(super) idle: Idle,
    /// What he does with no job, if anything; never set with a job. Not written when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) doing: Option<Doing>,
    /// His hunger and sleep. Not written when both are full (a save before needs reads so).
    #[serde(default, skip_serializing_if = "Needs::is_full")]
    pub(super) needs: Needs,
}

impl Dwarf {
    /// The block of the task he has taken, which his pickaxe works on or will: from when he sets out for it.
    pub fn target_block(&self, world: &World) -> Option<Pos> {
        self.dig_job().map(|job| job.worked_block(world))
    }

    pub fn activity(&self) -> Activity {
        match &self.job {
            // For the one before him on the stairs.
            _ if self.step.as_ref().is_some_and(|s| s.wait > 0) => Activity::Idle,
            None if self.step.is_some() => Activity::Walking,
            None => Activity::Idle,
            Some(Job::Dig(DigJob {
                stage: DigStage::Digging { .. },
                ..
            })) => Activity::Digging,
            // A hauler never stands still with his job: he picks up and puts down on arrival.
            Some(Job::Dig(_) | Job::Haul(_)) => Activity::Walking,
            // Eating, asleep or picking berries, he stands still.
            Some(Job::Need(_) | Job::Berries(_)) if self.step.is_none() => Activity::Idle,
            Some(Job::Need(_) | Job::Berries(_)) => Activity::Walking,
        }
    }

    /// Ticks until the next pickaxe hit lands, from 1 to `DIG_HIT_TICKS`, while digging; the view
    /// times its swing on it.
    pub fn ticks_to_next_hit(&self) -> Option<u32> {
        match &self.job {
            Some(Job::Dig(DigJob {
                stage: DigStage::Digging { until_next, .. },
                ..
            })) => Some(*until_next),
            _ => None,
        }
    }

    /// What he does now and why.
    pub fn why(&self) -> Why {
        let job = match &self.job {
            Some(Job::Dig(job)) => job,
            Some(Job::Haul(h)) => {
                return Why::Haul {
                    kind: h.kind,
                    carrying: h.carrying,
                };
            }
            Some(Job::Need(NeedJob::Eat { .. })) => {
                return Why::Eat {
                    eating: self.rest_left().is_some(),
                };
            }
            Some(Job::Need(NeedJob::Sleep { asleep, .. })) => {
                return Why::Sleep { asleep: *asleep };
            }
            Some(Job::Berries(BerryJob::Pick { .. })) => {
                return Why::Berries {
                    picking: self.picks().is_some(),
                };
            }
            Some(Job::Berries(BerryJob::Bring { .. })) => return Why::BringBerries,
            None => return self.why_idle(),
        };
        match job.stage {
            DigStage::Digging { waiting: true, .. } => Why::Waiting { order: job.order },
            ref stage => Why::Task {
                order: job.order,
                priority: job.priority,
                distance: job.distance,
                digging: matches!(stage, DigStage::Digging { .. }),
                felling: job.kind == OrderKind::Fell,
                smoothing: job.kind.is_smoothing(),
                floor: job.kind == OrderKind::SmoothFloor,
                building: job.kind.builds(),
                fetching: matches!(stage, DigStage::Fetching { .. }),
            },
        }
    }

    /// `why` with no job.
    fn why_idle(&self) -> Why {
        if let Some(doing) = &self.doing {
            return Why::FreeTime {
                pastime: doing.pastime(),
                out_of_reach: self.idle == Idle::NoneReachable,
            };
        }
        match self.idle {
            Idle::NoTask => Why::NoTask,
            Idle::NoneReachable => Why::NoneReachable,
            Idle::StepAside => Why::StepAside,
        }
    }

    /// What he does on free time, if he is on it.
    pub fn pastime(&self) -> Option<Pastime> {
        self.doing.as_ref().map(Doing::pastime)
    }

    /// The dwarf he chats with, if he does.
    pub fn chatting_with(&self) -> Option<DwarfId> {
        match self.pastime() {
            Some(Pastime::Chat(with)) => Some(with),
            _ => None,
        }
    }

    /// How he stands in his chat and the way he looks, if he chats.
    pub fn chat_pose(&self) -> Option<(ChatPose, Dir)> {
        self.doing.as_ref().and_then(Doing::chat_pose)
    }

    /// Block of the task he took (walked to or dug), if any.
    pub fn job_target(&self) -> Option<Pos> {
        self.dig_job().map(|j| j.target)
    }

    /// The task he took, as he does it, if any.
    pub(super) fn dig_job(&self) -> Option<&DigJob> {
        self.job.as_ref().and_then(Job::dig)
    }

    /// His haul, if he hauls an item to the stockpile.
    pub fn haul_job(&self) -> Option<&HaulJob> {
        self.job.as_ref().and_then(Job::haul)
    }

    /// The item he carries, if any; berries are a ration.
    pub fn carrying(&self) -> Option<ItemKind> {
        let to_lay = |j: &DigJob| j.stone && !matches!(j.stage, DigStage::Digging { .. });
        if self.dig_job().is_some_and(to_lay) {
            return Some(ItemKind::Stone);
        }
        if self.carries_berries() {
            return Some(ItemKind::Ration);
        }
        self.haul_job().filter(|h| h.carrying).map(|h| h.kind)
    }

    /// The cell he goes to after the move under way, if he walks on.
    pub fn next_cell(&self) -> Option<Pos> {
        self.way_on()?.front().copied()
    }

    /// The cells he goes to after the move under way, if he walks on.
    pub(super) fn way_on(&self) -> Option<&VecDeque<Pos>> {
        match (&self.job, &self.doing) {
            (Some(Job::Dig(job)), _) => match &job.stage {
                DigStage::Walking { path } | DigStage::Fetching { path, .. } => Some(path),
                DigStage::Digging { .. } => None,
            },
            (Some(Job::Haul(job)), _) => Some(job.path()),
            (Some(Job::Need(job)), _) => Some(job.path()),
            (Some(Job::Berries(job)), _) => Some(job.path()),
            (None, doing) => doing.as_ref().and_then(Doing::path),
        }
    }

    /// The move under way, if any.
    pub fn movement(&self) -> Option<Movement> {
        self.step.as_ref().map(|s| Movement {
            kind: s.kind,
            from: self.pos,
            to: s.to,
            elapsed: s.elapsed,
            wait: s.wait,
            pace: s.pace,
        })
    }
}
