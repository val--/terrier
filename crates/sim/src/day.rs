//! The time of day: the ticks of the game told as days and hours. The game's rules know nothing of it;
//! only the food left is told in these days (`Sim::food_days`).

/// A day and its night: 15 minutes of play at `TICKS_PER_SECOND`.
pub const DAY_TICKS: u64 = 9000;
/// The hour a new game starts at: the morning before it.
const FIRST_HOUR: f64 = 8.0;

/// The hour at `tick`, 0 to 24.
pub fn hour(tick: u64) -> f64 {
    (tick % DAY_TICKS) as f64 / DAY_TICKS as f64 * 24.0 + FIRST_HOUR
        - 24.0 * f64::from(u8::from(past_midnight(tick)))
}

/// The day at `tick`, from 1: it changes at midnight.
pub fn day(tick: u64) -> u64 {
    tick / DAY_TICKS + 1 + u64::from(past_midnight(tick))
}

fn past_midnight(tick: u64) -> bool {
    (tick % DAY_TICKS) as f64 / DAY_TICKS as f64 * 24.0 + FIRST_HOUR >= 24.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hours_go_round_and_the_days_change_at_midnight() {
        assert_eq!((day(0), hour(0)), (1, FIRST_HOUR));
        assert_eq!((day(DAY_TICKS), hour(DAY_TICKS)), (2, FIRST_HOUR));
        let mut last = (day(0), hour(0));
        for tick in 1..3 * DAY_TICKS {
            let now = (day(tick), hour(tick));
            assert!((0.0..24.0).contains(&now.1), "{tick}: {now:?}");
            let gone = (now.0 - last.0) as f64 * 24.0 + now.1 - last.1;
            assert!((gone - 24.0 / DAY_TICKS as f64).abs() < 1e-9, "{tick}");
            last = now;
        }
    }
}
