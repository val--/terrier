//! `Debris`: the chips and the puffs of dust a dwarf's pickaxe throws (dig_feel.gd, which makes them and holds every tuning value). Their
//! flight and what is drawn of them are worked out here, as every digger has some in the air.

use godot::classes::MultiMesh;
use godot::prelude::*;

/// Numbers a multimesh takes for an instance: three rows of its transform, then its colour.
const STRIDE: usize = 16;

#[derive(Clone, Copy)]
struct Bit {
    pos: Vector3,
    vel: Vector3,
    axis: Vector3,
    spin: f64,
    angle: f64,
    size: f64,
    /// The smallest of its kind, for `grown`.
    least: f64,
    /// Under 0: not loose yet.
    age: f64,
    life: f64,
    /// Where it lands.
    floor: f64,
    color: Color,
}

/// How much bigger than its own size a bit is drawn, for the smallest of its kind, `least` metres, to show as big as `shown` metres.
fn grown(least: f64, shown: f64) -> f64 {
    (shown / least).max(1.0)
}

/// Goes on by `dt`, falling at `gravity`, landing with `bounce` of its speed kept.
fn fly(p: &mut Bit, dt: f64, gravity: f64, bounce: f64, shown: f64) {
    p.vel.y = (f64::from(p.vel.y) - gravity * dt) as f32;
    p.pos += p.vel * dt as f32;
    let bottom = p.floor + p.size * grown(p.least, shown) * 0.5;
    if f64::from(p.pos.y) < bottom && p.vel.y < 0.0 {
        p.pos.y = bottom as f32;
        let up = (-f64::from(p.vel.y) * bounce) as f32;
        p.vel = Vector3::new(p.vel.x * 0.5, up, p.vel.z * 0.5);
        p.spin *= 0.5;
    }
    p.angle += p.spin * dt;
}

/// Ages all of `bits` by `dt`; those at the end of their life go.
fn age(bits: &mut Vec<Bit>, dt: f64) {
    bits.retain_mut(|p| {
        p.age += dt;
        p.age < p.life
    });
}

/// Adds `p`, the oldest making room beyond `most`.
fn add(bits: &mut Vec<Bit>, p: Bit, most: i64) {
    if bits.len() as i64 >= most {
        bits.remove(0);
    }
    bits.push(p);
}

fn write(out: &mut [f32], turned: Basis, pos: Vector3, color: Color) {
    let rows = turned.rows.iter().zip([pos.x, pos.y, pos.z]);
    for ((row, at), out) in rows.zip(out.as_chunks_mut::<4>().0) {
        out.copy_from_slice(&[row.x, row.y, row.z, at]);
    }
    out[12..16].copy_from_slice(&[color.r, color.g, color.b, color.a]);
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct Debris {
    chips: Vec<Bit>,
    puffs: Vec<Bit>,
}

#[godot_api]
impl Debris {
    /// One more chip, `most` at once: where it is, its speed, the axis it turns about, then `[spin, angle, size, least, age, life, floor]`.
    #[func]
    fn add_chip(
        &mut self,
        pos: Vector3,
        vel: Vector3,
        axis: Vector3,
        rest: PackedFloat64Array,
        color: Color,
        most: i64,
    ) {
        let &[spin, angle, size, least, age, life, floor] = rest.as_slice() else {
            return godot_error!("Debris.add_chip: 7 numbers wanted, not {}", rest.len());
        };
        let chip = Bit {
            pos,
            vel,
            axis,
            spin,
            angle,
            size,
            least,
            age,
            life,
            floor,
            color,
        };
        add(&mut self.chips, chip, most);
    }

    /// One more puff of dust, `most` at once, that lasts `life` seconds; `color`'s alpha is its own.
    #[func]
    fn add_puff(&mut self, pos: Vector3, vel: Vector3, life: f64, color: Color, most: i64) {
        let puff = Bit {
            pos,
            vel,
            axis: Vector3::UP,
            spin: 0.0,
            angle: 0.0,
            size: 1.0,
            least: 1.0,
            age: 0.0,
            life,
            floor: 0.0,
            color,
        };
        add(&mut self.puffs, puff, most);
    }

    #[func]
    fn chips(&self) -> i64 {
        self.chips.len() as i64
    }

    #[func]
    fn puffs(&self) -> i64 {
        self.puffs.len() as i64
    }

    /// `dt` seconds on. `shown`: how big the smallest chip is drawn at least, in metres.
    #[func]
    fn step(&mut self, dt: f64, gravity: f64, bounce: f64, shown: f64) {
        if dt <= 0.0 {
            return;
        }
        age(&mut self.chips, dt);
        for p in self.chips.iter_mut().filter(|p| p.age >= 0.0) {
            fly(p, dt, gravity, bounce, shown);
        }
        age(&mut self.puffs, dt);
        let slows = (-3.0 * dt).exp() as f32;
        for p in &mut self.puffs {
            p.pos += p.vel * dt as f32;
            p.vel *= slows;
        }
    }

    /// Writes the chips in `mesh`, which has room for them all: `shrink`, the last seconds of their life, in which they shrink to nothing.
    #[func]
    fn draw_chips(&self, mesh: Gd<MultiMesh>, shown: f64, shrink: f64) {
        fill(mesh, &self.chips, |p, out| {
            let left = ((p.life - p.age) / shrink).clamp(0.0, 1.0);
            let wide = if p.age < 0.0 {
                0.0
            } else {
                p.size * grown(p.least, shown) * left
            };
            let turned = Basis::from_axis_angle(p.axis, p.angle as f32);
            write(
                out,
                turned.scaled(Vector3::ONE * wide as f32),
                p.pos,
                p.color,
            );
        });
    }

    /// Writes the dust in `mesh`: `size`, metres across at its birth and at its end, drawn `shown` at least, and as `alpha` at its birth.
    #[func]
    fn draw_puffs(&self, mesh: Gd<MultiMesh>, shown: f64, size: Vector2, alpha: f64) {
        let (from, to) = (f64::from(size.x), f64::from(size.y));
        let grow = grown(from, shown);
        fill(mesh, &self.puffs, |p, out| {
            let left = 1.0 - p.age / p.life;
            let wide = (from + (to - from) * (1.0 - left.powi(2))) * grow;
            let faded = (alpha * f64::from(p.color.a) * left.powf(1.5)) as f32;
            let color = Color {
                a: faded,
                ..p.color
            };
            write(
                out,
                Basis::from_scale(Vector3::ONE * wide as f32),
                p.pos,
                color,
            );
        });
    }
}

/// Gives `mesh` all of `bits` at once, each as `put` writes it: an instance at a time, each is two calls of Godot.
fn fill(mut mesh: Gd<MultiMesh>, bits: &[Bit], put: impl Fn(&Bit, &mut [f32])) {
    let room = mesh.get_instance_count() as usize;
    let mut all = PackedFloat32Array::new();
    all.resize(room * STRIDE);
    for (p, out) in bits
        .iter()
        .zip(all.as_mut_slice().as_chunks_mut::<STRIDE>().0)
    {
        put(p, out);
    }
    mesh.set_buffer(&all);
    mesh.set_visible_instance_count(bits.len().min(room) as i32);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chip(vel: Vector3) -> Bit {
        Bit {
            pos: Vector3::new(0.0, 1.0, 0.0),
            vel,
            axis: Vector3::UP,
            spin: 8.0,
            angle: 0.0,
            size: 0.1,
            least: 0.1,
            age: 0.0,
            life: 0.5,
            floor: 0.0,
            color: Color::WHITE,
        }
    }

    #[test]
    fn a_chip_falls_lands_on_its_floor_and_bounces() {
        let mut p = chip(Vector3::new(1.0, 0.0, 0.0));
        let mut bounced = false;
        for _ in 0..60 {
            let falls = p.vel.y < 0.0;
            fly(&mut p, 1.0 / 60.0, 14.0, 0.35, 0.05);
            assert!(p.pos.y >= 0.05 - 1e-6, "under its floor: {}", p.pos.y);
            bounced |= falls && p.vel.y > 0.0;
        }
        assert!(bounced);
        assert!(p.vel.x < 1.0 && p.spin < 8.0, "landing slows it");
    }

    #[test]
    fn small_chips_are_drawn_bigger_from_far_and_none_smaller() {
        assert_eq!(grown(0.1, 0.05), 1.0);
        assert_eq!(grown(0.1, 0.2), 2.0);
    }

    #[test]
    fn the_oldest_makes_room_and_each_goes_at_its_time() {
        let mut bits = Vec::new();
        for i in 0..5 {
            let mut p = chip(Vector3::ZERO);
            p.life = 0.1 * f64::from(i + 1);
            add(&mut bits, p, 3);
        }
        let lives = |bits: &[Bit]| bits.iter().map(|p| p.life).collect::<Vec<_>>();
        assert_eq!(bits.len(), 3);
        assert!(lives(&bits)[0] > 0.25, "the first two went");
        age(&mut bits, 0.35);
        assert_eq!(bits.len(), 2);
    }
}
