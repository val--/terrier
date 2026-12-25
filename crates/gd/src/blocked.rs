//! What an area order leaves out because something stands on the block: the player is told where and
//! why (the marks `TerrierSim::check_area` gives, the texts), as the level cut may hide the
//! thing itself. Blocks left out for another reason (already dug, already ordered) are not told.

use terrier_sim::sim::DigError;

/// A thing that keeps a block from being dug.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    Tree,
    Boulder,
    Ramp,
    Ladder,
}

impl Obstacle {
    pub const ALL: [Obstacle; 4] = [
        Obstacle::Tree,
        Obstacle::Boulder,
        Obstacle::Ramp,
        Obstacle::Ladder,
    ];

    /// The thing that made the sim refuse the block, if it is one.
    pub fn of(reason: DigError) -> Option<Obstacle> {
        match reason {
            DigError::UnderTree => Some(Obstacle::Tree),
            DigError::SupportsObject => Some(Obstacle::Boulder),
            DigError::SupportsRamp => Some(Obstacle::Ramp),
            DigError::SupportsLadder | DigError::OnLadder => Some(Obstacle::Ladder),
            _ => None,
        }
    }

    /// Its name, and its icon's in the 3D view (`godot/ui/blocked/<name>.svg`; main.gd
    /// `BLOCKED_ICONS`).
    pub fn name(self) -> &'static str {
        match self {
            Obstacle::Tree => "tree",
            Obstacle::Boulder => "boulder",
            Obstacle::Ramp => "ramp",
            Obstacle::Ladder => "ladder",
        }
    }

    /// Its sign on the map.
    pub fn sign(self) -> char {
        match self {
            Obstacle::Tree => '♣',
            Obstacle::Boulder => '•',
            Obstacle::Ramp => '▲',
            Obstacle::Ladder => '↕',
        }
    }

    /// `n` blocks it keeps, in a drag's readout: "1 under a tree".
    fn count(self, n: usize) -> String {
        let place = if self == Obstacle::Ladder {
            "at"
        } else {
            "under"
        };
        match n {
            1 => format!("1 {place} a {}", self.name()),
            _ => format!("{n} {place} {}s", self.name()),
        }
    }

    /// The same as the reason in the order's message: "a tree stands on 1".
    fn reason(self, n: usize) -> String {
        let (one, many) = match self {
            Obstacle::Tree => ("stands on", "stand on"),
            Obstacle::Boulder | Obstacle::Ramp => ("rests on", "rest on"),
            Obstacle::Ladder => ("passes at", "pass at"),
        };
        match n {
            1 => format!("a {} {one} 1", self.name()),
            _ => format!("{}s {many} {n}", self.name()),
        }
    }
}

/// Each obstacle among `found` with how many blocks it keeps, in `text`'s words, split by commas;
/// empty when there is none.
fn list(found: &[Obstacle], text: fn(Obstacle, usize) -> String) -> String {
    let parts: Vec<String> = (Obstacle::ALL.into_iter())
        .map(|o| (o, found.iter().filter(|&&f| f == o).count()))
        .filter(|&(_, n)| n > 0)
        .map(|(o, n)| text(o, n))
        .collect();
    parts.join(", ")
}

/// What a drag's readout adds: ", 1 under a tree, 2 under boulders".
pub fn readout(found: &[Obstacle]) -> String {
    match list(found, Obstacle::count) {
        s if s.is_empty() => s,
        s => format!(", {s}"),
    }
}

/// What the order's message adds: ": a tree stands on 1, boulders rest on 2".
pub fn reasons(found: &[Obstacle]) -> String {
    match list(found, Obstacle::reason) {
        s if s.is_empty() => s,
        s => format!(": {s}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_things_in_the_way_are_told() {
        assert_eq!(Obstacle::of(DigError::UnderTree), Some(Obstacle::Tree));
        assert_eq!(Obstacle::of(DigError::OnLadder), Some(Obstacle::Ladder));
        for other in [
            DigError::AlreadyOrdered,
            DigError::NotSolid,
            DigError::Undiggable,
            DigError::WouldTrap,
        ] {
            assert_eq!(Obstacle::of(other), None, "{other}");
        }
        assert_eq!((readout(&[]), reasons(&[])), Default::default());
    }

    #[test]
    fn the_texts_count_each_kind() {
        use Obstacle::*;
        assert_eq!(readout(&[Tree]), ", 1 under a tree");
        assert_eq!(reasons(&[Tree]), ": a tree stands on 1");
        let some = [Boulder, Tree, Boulder, Ladder];
        assert_eq!(
            readout(&some),
            ", 1 under a tree, 2 under boulders, 1 at a ladder"
        );
        assert_eq!(
            reasons(&some),
            ": a tree stands on 1, boulders rest on 2, a ladder passes at 1"
        );
    }
}
