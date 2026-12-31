//! More rock under a world, a new one or one played already: all there is stays as it lies, that many levels higher.

use serde_json::Value;

use super::{Kept, Sim};
use crate::known::Known;
use crate::world::{Pos, World};

impl Sim {
    /// This game with `levels` more levels of rock at the bottom of its world. Everything keeps its place over the ground:
    /// the level of each thing is `levels` more. Panics on a negative number.
    pub fn deepened(mut self, levels: i32) -> Sim {
        assert!(levels >= 0, "a world only gets deeper");
        if levels == 0 {
            return self;
        }
        let truth = std::mem::replace(&mut self.truth, World::new(Pos::new(1, 1, 1)));
        let known = std::mem::replace(&mut self.known, Known::all(self.truth.size()));
        // Whatever a save holds is all the state there is, and each place in it an x, a y and a z.
        let mut state = serde_json::to_value(&self).expect("sim state always serializes");
        raise(&mut state, levels);
        let mut sim: Sim = serde_json::from_value(state).expect("the same state, higher");
        sim.truth = truth.deepened(levels);
        sim.known = known.deepened(levels);
        sim.world = Kept::new(sim.known.masked(&sim.truth));
        // The switches, never saved.
        sim.plain_routes = self.plain_routes;
        sim.needs_off = self.needs_off;
        sim.one_pace = self.one_pace;
        sim
    }
}

/// Every `Pos` in `state`, `levels` higher.
fn raise(state: &mut Value, levels: i32) {
    match state {
        Value::Object(fields) => {
            let place =
                fields.len() == 3 && ["x", "y", "z"].iter().all(|k| fields.contains_key(*k));
            if place {
                let y = fields["y"].as_i64().expect("a level");
                fields["y"] = Value::from(y + i64::from(levels));
            } else {
                fields.values_mut().for_each(|v| raise(v, levels));
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| raise(v, levels)),
        _ => {}
    }
}
