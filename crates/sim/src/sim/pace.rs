//! Two walking paces. A dwarf hurries (`Pace::Hurry`, `FAST_STEP_TICKS` a flat cell) on his way
//! to carry out an order (to the work spot of a dig, dig down, ramp or felling), to pick up an
//! item to haul, or to eat with his hunger urgent. He ambles (`Pace::Walk`, `STEP_TICKS`)
//! carrying an item, on his way to sleep, to eat when only hungry, in his free time (wandering,
//! going to chat or to rest, stepping aside), and whenever he is tired (sleep below its low
//! mark). Slopes and climbs take as long at both paces (`MoveKind::ticks`), and routes do not
//! change with the pace (`MoveKind::cost`): a hurry only shortens flat steps.
//!
//! The pace is chosen as each step starts, from why he walks and how he is then, and kept to the
//! step's end: a hauler who picks up his item ambles from his next step on, and a dwarf who gets
//! tired on the way slows down at the next step.

use super::{Need, NeedLevel, Needs, Sim, Step};
use crate::path::{MoveKind, Pace};
use crate::world::Pos;

/// Why a dwarf takes a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Errand {
    /// To the work spot of his task.
    Order,
    /// To an item he hauls, empty-handed.
    Fetch,
    /// Carrying it to the stockpile.
    Carry,
    /// To a ration, to eat it.
    Eat,
    /// To where he sleeps.
    Sleep,
    /// Free time: wandering, going to chat or to rest, stepping aside.
    Free,
}

/// The pace of a step walked for `errand` by a dwarf whose gauges are `needs`.
pub(super) fn pace(errand: Errand, needs: &Needs) -> Pace {
    let hurry = match errand {
        Errand::Order | Errand::Fetch => true,
        Errand::Eat => needs.level(Need::Hunger) >= NeedLevel::Urgent,
        Errand::Carry | Errand::Sleep | Errand::Free => false,
    };
    let tired = needs.level(Need::Sleep) >= NeedLevel::Low;
    if hurry && !tired {
        Pace::Hurry
    } else {
        Pace::Walk
    }
}

/// How far apart two who take stairs the same way are, in cells, as a fraction.
const HEADWAY: (u32, u32) = (4, 5);
/// The longest one waits for it, in ticks.
pub(super) const MOST_WAIT: u32 = 240;

pub(super) fn no_wait(wait: &u32) -> bool {
    *wait == 0
}

impl Sim {
    /// Turns two paces on (the default) or off: a switch for the recorded games of
    /// `tests/tasks.rs`; the game keeps them on. Off, every step starts at `Pace::Plain` (flat
    /// steps in `STEP_TICKS`, ramps down in `PLAIN_RAMP_DOWN_TICKS`): the same orders give the
    /// same game as before there were two paces. Not saved: a loaded game has them on.
    pub fn set_fast_walk(&mut self, on: bool) {
        self.one_pace = !on;
    }

    /// Starts dwarf `i`'s move to `to`, of `kind`, walked for `errand`, at the pace that gives.
    pub(super) fn start_step(&mut self, i: usize, to: Pos, kind: MoveKind, errand: Errand) {
        let pace = if self.one_pace {
            Pace::Plain
        } else {
            pace(errand, &self.dwarves[i].needs)
        };
        let wait = if self.one_pace {
            0
        } else {
            self.headway(i, to, kind, pace)
        };
        self.dwarves[i].step = Some(Step {
            to,
            kind,
            elapsed: 0,
            pace,
            wait,
        });
    }

    /// How long dwarf `i` waits before a step on stairs, for those who go the same way to be `HEADWAY` of a cell ahead of him: stairs are too
    /// narrow for two abreast and those who come the other way. Those who wait at their foot do it in a line, each in his cell. Nobody waits for one who stands, nor for one who comes: no two wait for each other.
    pub(super) fn headway(&self, i: usize, to: Pos, kind: MoveKind, pace: Pace) -> u32 {
        let stairs = matches!(kind, MoveKind::RampUp | MoveKind::RampDown);
        let at = self.dwarves[i].pos;
        let long = kind.ticks(pace);
        (self.dwarves.iter().enumerate())
            .filter(|&(j, _)| j != i)
            .filter_map(|(_, d)| Some((d, d.step.as_ref()?)))
            .filter_map(|(d, step)| {
                let from = d.pos;
                let his = step.kind.ticks(step.pace);
                let ahead = (his * HEADWAY.0).div_ceil(HEADWAY.1);
                let left = |ticks: u32| (step.wait + ticks).saturating_sub(step.elapsed);
                // To where he may have to wait: the foot of the stairs he is to take, or the end of the line there.
                let foot = || {
                    d.next_cell().is_some_and(|next| {
                        self.world.ramp(next).is_some()
                            || self.world.wind(next).is_some()
                            || (self.dwarves.iter()).any(|d| {
                                d.pos == next && d.step.as_ref().is_some_and(|s| s.wait > 0)
                            })
                    })
                };
                if step.to == to && if stairs { step.kind == kind } else { foot() } {
                    // As he starts, and as he comes there, at his own pace.
                    Some(left(ahead).max(left(his + ahead).saturating_sub(long)))
                } else if from == to && step.to != at && (stairs || step.wait > 0) {
                    // Off it by the time he comes.
                    Some(left(ahead).saturating_sub(long))
                } else {
                    None
                }
            })
            .max()
            .map_or(0, |wait| wait.min(MOST_WAIT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::{FAST_STEP_TICKS, STEP_TICKS};
    use crate::sim::{HUNGER_FULL, HUNGER_LOW, HUNGER_URGENT, SLEEP_FULL, SLEEP_LOW};

    fn gauges(hunger: u32, sleep: u32) -> Needs {
        let mut n = Needs::default();
        n.hunger = hunger;
        n.sleep = sleep;
        n
    }

    const ALL: [Errand; 6] = [
        Errand::Order,
        Errand::Fetch,
        Errand::Carry,
        Errand::Eat,
        Errand::Sleep,
        Errand::Free,
    ];

    /// Fast to an order or to fetch an item; fast to eat only with hunger urgent.
    #[test]
    fn he_hurries_to_work_to_fetch_and_to_eat_when_very_hungry() {
        let fine = Needs::default();
        let very_hungry = gauges(HUNGER_URGENT - 1, SLEEP_FULL);
        let starving = gauges(0, SLEEP_FULL);
        assert_eq!(pace(Errand::Order, &fine), Pace::Hurry);
        assert_eq!(pace(Errand::Fetch, &fine), Pace::Hurry);
        assert_eq!(pace(Errand::Eat, &very_hungry), Pace::Hurry);
        assert_eq!(pace(Errand::Eat, &starving), Pace::Hurry);
        // Hungry, not yet urgent (`HUNGER_URGENT` itself is not below it): he walks to eat.
        assert_eq!(
            pace(Errand::Eat, &gauges(HUNGER_LOW - 1, SLEEP_FULL)),
            Pace::Walk
        );
        assert_eq!(
            pace(Errand::Eat, &gauges(HUNGER_URGENT, SLEEP_FULL)),
            Pace::Walk
        );
        // Hungry, he still hurries to work.
        assert_eq!(pace(Errand::Order, &very_hungry), Pace::Hurry);
    }

    /// Carrying, going to sleep and in free time he walks, however he is.
    #[test]
    fn he_walks_carrying_to_sleep_and_in_free_time() {
        for needs in [Needs::default(), gauges(HUNGER_URGENT - 1, SLEEP_FULL)] {
            for errand in [Errand::Carry, Errand::Sleep, Errand::Free] {
                assert_eq!(pace(errand, &needs), Pace::Walk, "{errand:?}");
            }
        }
    }

    /// Tired (sleep below its low mark), he walks whatever he walks for.
    #[test]
    fn tired_he_never_hurries() {
        assert_eq!(
            pace(Errand::Order, &gauges(HUNGER_FULL, SLEEP_LOW)),
            Pace::Hurry
        );
        for sleep in [SLEEP_LOW - 1, 1, 0] {
            for errand in ALL {
                let needs = gauges(HUNGER_URGENT - 1, sleep);
                assert_eq!(
                    pace(errand, &needs),
                    Pace::Walk,
                    "{errand:?} at sleep {sleep}"
                );
            }
        }
    }

    /// Only a flat step depends on the pace; a ramp down is as fast as a hurry, up slower than
    /// the amble.
    #[test]
    fn slopes_take_as_long_at_both_paces() {
        assert_eq!(MoveKind::Walk.ticks(Pace::Walk), STEP_TICKS);
        assert_eq!(MoveKind::Walk.ticks(Pace::Hurry), FAST_STEP_TICKS);
        for kind in [
            MoveKind::RampUp,
            MoveKind::RampDown,
            MoveKind::ClimbUp,
            MoveKind::ClimbDown,
            MoveKind::LadderUp,
            MoveKind::LadderDown,
        ] {
            assert_eq!(kind.ticks(Pace::Walk), kind.ticks(Pace::Hurry), "{kind:?}");
        }
        // A ladder: as long as a ramp up, both ways, at every pace.
        for kind in [MoveKind::LadderUp, MoveKind::LadderDown] {
            for pace in [Pace::Walk, Pace::Hurry, Pace::Plain] {
                assert_eq!(kind.ticks(pace), MoveKind::RampUp.ticks(pace), "{kind:?}");
            }
        }
        assert_eq!(MoveKind::RampDown.ticks(Pace::Walk), FAST_STEP_TICKS);
        assert!(MoveKind::RampUp.ticks(Pace::Hurry) > STEP_TICKS);
    }
}
