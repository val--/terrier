//! Leaving what one is at. The one place that says, for each activity, when it can be cut short, what it keeps and what it lets go of:
//!
//! | Activity | May stop | Keeps | Puts down |
//! |---|---|---|---|
//! | Task, on the way | at each cell | nothing yet | the stone he has to lay |
//! | Task, at work | between two swings, or as he holds the last hit | the hits landed, on the task (`Task::progress`) | that stone |
//! | Haul | at each cell | nothing | the item, once he has it |
//! | Meal, on the way to it | at each cell, to sleep | nothing | nothing: the ration is still where it lay |
//! | Meal, ration in hand | never: he ends it | | the ration, if the way to his seat is cut |
//! | Berries, on the way or picking | at any tick | nothing: the bush still bears them | nothing |
//! | Berries, bringing them | at each cell, to sleep: hungry, he brings them to the food and eats there | nothing | them, as a ration |
//! | Sleep | never: he ends it (or gets up off a block to be dug, `Sim::need`) | | |
//! | Free time | at each cell or any tick | nothing | nothing; who chatted with him is free too |
//!
//! What he had reserved (his task, an item, a place on a stack, a ration, the cell he would stop in) needs no letting go: it is always read
//! from the dwarves' jobs (`Sim::fetching`, `room`, `edible`, `stops`), and goes with his.
//!
//! A new activity is a new `Job`: the matches below do not compile until it says all this, and whatever takes a dwarf off it, a need, a cancel,
//! a way cut, is then right.

use super::berries::BerryJob;
use super::dwarf::{DigJob, DigStage, Dwarf, Job};
use super::haul::HaulJob;
use super::items::ItemKind;
use super::needs::{Need, NeedJob, NeedLevel};
use super::{Sim, TickReport};

impl Dwarf {
    /// How low the gauge of `need` is to be for it to take him off what he is at now, between two moves (`swing`: the ticks between two of
    /// his swings): low when he has nothing to do, urgent when he has. `None`: nothing takes him off it.
    pub(super) fn gives_way_to(&self, need: Need, swing: u32) -> Option<NeedLevel> {
        match &self.job {
            Some(job) => job.may_stop(need, swing).then_some(NeedLevel::Urgent),
            None if self.doing.is_some() => Some(NeedLevel::Urgent),
            None => Some(NeedLevel::Low),
        }
    }
}

impl Job {
    /// Whether he can leave it now for `need`.
    fn may_stop(&self, need: Need, swing: u32) -> bool {
        match self {
            Job::Dig(job) => match job.stage {
                DigStage::Walking { .. } | DigStage::Fetching { .. } => true,
                // Not with his pickaxe up; holding his last hit while a dwarf is on the block may last a meal.
                DigStage::Digging {
                    until_next,
                    waiting,
                    ..
                } => waiting || until_next >= swing,
            },
            Job::Haul(_) => true,
            Job::Berries(BerryJob::Pick { .. }) => true,
            Job::Berries(BerryJob::Bring { .. }) => need == Need::Sleep,
            // Hunger stops while he sleeps: a long walk to the food never empties his sleep.
            Job::Need(NeedJob::Eat { left: 0, .. }) => need == Need::Sleep,
            Job::Need(NeedJob::Eat { .. } | NeedJob::Sleep { .. }) => false,
        }
    }
}

impl DigJob {
    /// What he puts down if he leaves it: the stone to lay, until it is laid.
    fn in_hand(&self) -> Option<ItemKind> {
        self.stone.then_some(ItemKind::Stone)
    }
}

impl HaulJob {
    fn in_hand(&self) -> Option<ItemKind> {
        self.carrying.then_some(self.kind)
    }
}

impl NeedJob {
    /// The ration he carries to his seat. At his seat he eats it: it is gone.
    fn in_hand(&self) -> Option<ItemKind> {
        match self {
            NeedJob::Eat { left, path, .. } => {
                (*left > 0 && !path.is_empty()).then_some(ItemKind::Ration)
            }
            NeedJob::Sleep { .. } => None,
        }
    }
}

impl Sim {
    /// Dwarf `i` leaves all he is at, his job and his free time, for something else. The job he had.
    pub(super) fn leave_all(&mut self, i: usize, report: &mut TickReport) -> Option<Job> {
        let job = self.dwarves[i].job.take();
        if let Some(job) = &job {
            report.items_changed |= self.let_go(i, job);
        }
        self.end_free_time(i);
        job
    }

    /// Dwarf `i` leaves `job`, out of his record, undone. True when he put something down.
    pub(super) fn let_go(&mut self, i: usize, job: &Job) -> bool {
        match job {
            Job::Dig(job) => self.let_go_task(i, job),
            Job::Haul(job) => self.put_down(i, job.in_hand()),
            Job::Need(job) => self.let_go_need(i, job),
            Job::Berries(BerryJob::Pick { .. }) => false,
            Job::Berries(BerryJob::Bring { .. }) => self.put_down(i, Some(ItemKind::Ration)),
        }
    }

    /// `let_go` of a task, whether it stays in the list or not: the hits he landed on its block stay with it, for whoever takes it next.
    pub(super) fn let_go_task(&mut self, i: usize, job: &DigJob) -> bool {
        if let DigStage::Digging {
            hits: hits @ 1.., ..
        } = job.stage
        {
            let block = job.worked_block(&self.world);
            if let Some(task) = self.tasks.iter_mut().find(|t| t.id == job.order) {
                task.progress = Some((block, hits));
            }
        }
        self.put_down(i, job.in_hand())
    }

    /// `let_go` of a meal or a sleep.
    pub(super) fn let_go_need(&mut self, i: usize, job: &NeedJob) -> bool {
        self.put_down(i, job.in_hand())
    }

    /// What dwarf `i` has in hand now lies loose on his cell (the one he leaves, in the middle of a move), or where it fits near it. True when
    /// he had something.
    pub(super) fn put_down(&mut self, i: usize, item: Option<ItemKind>) -> bool {
        if let Some(kind) = item {
            self.items.drop_at(&self.world, self.dwarves[i].pos, kind);
        }
        item.is_some()
    }
}
