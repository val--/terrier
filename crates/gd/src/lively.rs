//! The 2D map's lively look: motion and light over the glyph grid, which stays as it is. Engine
//! free: `Lively` keeps the effects' state and says where and how each dwarf's `☺` is drawn, and
//! which short-lived signs (dig sparks, dust, chat signs) and reveal covers to draw;
//! `TerrierSlice` (view2d.rs) paints them and adds the glow and the scanlines. View-side only:
//! it reads what the sim shows (moves, chats, dig hits, a found cavern), draws with its own
//! randomness and never touches the sim. Nothing moves without a cause: a dwarf standing alone
//! is drawn exactly in his cell, every frame the same.
//! Units: map units (`CELL` a cell), x to the right, y downward (the world's z).

use std::f32::consts::{PI, TAU};

use crate::slice::{self, CELL_PX, Rgb};

const CELL: f32 = CELL_PX as f32;

// --- Below the shown level --------------------------------------------------------------------
// A dwarf seen below the shown level is drawn smaller (`slice::DEPTH_SIZE`, as on the plain
// map), centred in his cell, and gives no glow: glow says "on this level". He is dimmed as on the
// plain map (`slice::dwarf_share`); his chat signs, sparks and dust follow the same rule.

// --- Glow -------------------------------------------------------------------------------------
/// Soft sprites of added light: radius in cells, and strength (opacity of the added light at the
/// centre) for a dwarf on the shown level, a queued order and the hover. A small radius keeps a
/// group of dwarves from merging into a fog: a neighbour's halo ends at the next cell's centre.
pub const GLOW_RADIUS: f32 = 1.0;
pub const DWARF_GLOW: f32 = 0.26;
pub const ORDER_GLOW: f32 = 0.2;
pub const HOVER_GLOW: f32 = 0.22;

// --- Glide, squash and stretch, bounce --------------------------------------------------------
/// Share of a smoothstep mixed into each move's progress: the glide slows a little into and out
/// of each cell (speed from half to 1.25 times the sim's).
const EASE: f32 = 0.5;
/// Hop at mid-move, in map units (a cell is 8): about 1.5 px at the default zoom.
const BOB: f32 = 0.8;
/// Stretch along the move at the glide's top speed (0.14 = 14 %); across, thinner by as much.
const STRETCH: f32 = 0.14;
/// Stopping: height lost at first, then a damped wobble (Hz, decay seconds) over SETTLE_TIME.
const SETTLE: f32 = 0.12;
const SETTLE_HZ: f32 = 4.0;
const SETTLE_DECAY: f32 = 0.08;
const SETTLE_TIME: f32 = 0.35;
/// A dig hit: a lunge towards the block (map units) and a squash, gone after JOLT_TIME.
const JOLT: f32 = 1.2;
const JOLT_SQUASH: f32 = 0.12;
const JOLT_TIME: f32 = 0.14;
/// The background of the cell he reaches hides its glyph over the first 1 / TILE_FADE of the
/// move, the one he leaves shows its glyph again over the last: his glyph covers neither.
const TILE_FADE: f32 = 3.0;
/// Leaving or reaching the shown level (a ramp, a climb): faded out, this much smaller.
const FADE_SHRINK: f32 = 0.3;

// --- Sharing a cell -----------------------------------------------------------------------------
/// Size lost at the smallest, when two dwarves overlap fully: each glyph shrinks, both ways, so the
/// two pushed aside sit side by side, whole.
const SHARE_SHRINK: f32 = 0.4;
/// The side offset (map units) where the glyph is smallest: `side_offsets`' full push.
const EDGE_FULL: f32 = 0.25 * CELL;

/// A dwarf's size drawn aside by `side` (map units, `DwarfNow::side`) as he shares a cell: 1 alone,
/// down to `1 - SHARE_SHRINK` at the full push. The plain look draws two in a cell at the least.
pub fn share_size(side: [f32; 2]) -> f32 {
    1.0 - SHARE_SHRINK * (length(side) / EDGE_FULL).min(1.0)
}

/// Where the plain look draws dwarf `k` of the `n` sharing one cell, (offset from the cell's
/// centre in map units, size): alone in the middle, whole; two side by side across the cell as the
/// lively look's full push draws them (`EDGE_FULL` aside, `share_size` at the full push), more in
/// a row as wide, smaller each.
pub fn shared_layout(n: usize, k: usize) -> ([f32; 2], f32) {
    if n <= 1 {
        return ([0.0, 0.0], 1.0);
    }
    let step = 2.0 * EDGE_FULL / (n - 1) as f32;
    let size = (1.0 - SHARE_SHRINK) * 2.0 / n as f32;
    ([(k as f32 - (n - 1) as f32 / 2.0) * step, 0.0], size)
}

// --- Chat -------------------------------------------------------------------------------------
/// Lean towards the way he looks: slant (skew, radians: the top goes that way, for a look along
/// x), stretch (for a look along z: this much longer, so a north–south pair reaches for each
/// other) and shift (map units), eased in and out at LEAN_RATE per second.
const LEAN_SKEW: f32 = 0.3;
const LEAN_STRETCH: f32 = 0.18;
const LEAN_SHIFT: f32 = 0.7;
const LEAN_RATE: f32 = 6.0;
/// One sign per chatting pair, a `…` or `♪` (SIGN_GLYPHS), so it shows who talks to whom. An
/// east–west pair's sits on the border between the two, halfway between where both are drawn, at
/// SIGN_SIZE. Drawn over the dwarves, the first this many seconds into the chat, then every
/// SIGN_EVERY (min, max), fading in and out over SIGN_LIFE seconds.
const SIGN_FIRST: (f32, f32) = (0.3, 1.2);
const SIGN_EVERY: (f32, f32) = (2.2, 4.5);
const SIGN_LIFE: f32 = 1.3;
const SIGN_SIZE: f32 = 0.5;
/// A north–south pair stretch towards each other and their rims nearly touch between them. Their
/// sign goes, from the cells the map shows a dwarf in: above the northern one,
/// SIGN_ABOVE (map units) north of his cell's centre, when the cell north of him
/// is on the map, no dwarf outside the pair is within SIGN_CLEAR cells of the sign and it is wholly
/// on screen; else beside the pair at the height of the border between them, SIGN_BESIDE east
/// (or west) of their column, when neither cell on that side is off the map, no outsider is
/// within SIGN_CLEAR cells and the sign is wholly on screen, east first; both at SIGN_ROOM_SIZE,
/// clear of the rims. Else halfway between the two moved SIGN_NS_SHIFT east, into the notch
/// between the rims, at SIGN_SIZE. While the chat is live the sign keeps its place as long as that
/// place is free; only when it is taken is a new one chosen, in the order above. The notch, a last
/// resort, is not kept: a roomy place is taken as soon as one is free. Outsiders count by the centres of the cells they are drawn in
/// (start and end of a move), so the sign never reads as theirs.
const SIGN_ABOVE: f32 = 7.5;
const SIGN_BESIDE: f32 = 8.0;
/// How far (cells) a sign keeps from the centre of any cell a dwarf outside the pair is drawn in.
const SIGN_CLEAR: f32 = 1.2;
const SIGN_ROOM_SIZE: f32 = 0.75;
const SIGN_NS_SHIFT: f32 = 1.3;
pub const SIGN_GLYPHS: [char; 2] = ['…', '♪'];
const SIGN_COLOR: Rgb = [240, 232, 200];
/// The `…` is drawn as three round dots (the font's are square): their spacing and radius in map
/// units at full size, scaled with the sign.
pub const DOTS_GAP: f32 = 2.4;
pub const DOTS_RADIUS: f32 = 0.75;

// --- Dig --------------------------------------------------------------------------------------
/// Glyph sparks from the struck face (`·`, `'`, `*`): how many, speed across the map and up
/// (map units per second), gravity, size, how long they lie once landed.
const SPARKS_HIT: usize = 4;
const SPARKS_BREAK: usize = 7;
/// Their way: this far (radians) from straight back at the digger, either side, give or take
/// half of SPARK_FAN.
const SPARK_SIDE: f32 = 1.2;
const SPARK_FAN: f32 = 0.8;
const SPARK_SPEED: (f32, f32) = (10.0, 22.0);
const SPARK_UP: (f32, f32) = (8.0, 14.0);
const SPARK_GRAVITY: f32 = 90.0;
const SPARK_SIZE: f32 = 0.75;
const SPARK_REST: f32 = 0.12;
const SPARK_GLYPHS: [char; 3] = ['·', '\'', '*'];
/// A break's `░` puff: puffs, delay (seconds: it shows as the cell's break flash fades, which
/// would hide it; dig_feel.gd's MAP_FLASH_BREAK_TIME is 0.3 s), seconds, size, start opacity,
/// growth, spread (cells), drift (map units per second), and how far the block's colour is
/// whitened.
const DUST: usize = 5;
const DUST_DELAY: f32 = 0.2;
const DUST_LIFE: f32 = 0.45;
const DUST_SIZE: f32 = 0.6;
const DUST_ALPHA: f32 = 0.4;
const DUST_GROW: f32 = 1.6;
const DUST_SPREAD: f32 = 0.55;
const DUST_DRIFT: f32 = 6.0;
const DUST_WHITEN: f32 = 0.55;
/// The oldest bit is dropped beyond this many.
const MAX_BITS: usize = 200;

// --- Discovery --------------------------------------------------------------------------------
/// A found cavern's cells show in a wave from the breach: all of them within WAVE_TIME seconds,
/// at WAVE_MIN_SPEED cells per second at least; each cell flashes as it shows.
const WAVE_TIME: f32 = 1.0;
const WAVE_MIN_SPEED: f32 = 6.0;
const WAVE_FLASH: f32 = 0.25;
pub const WAVE_FLASH_ALPHA: f32 = 0.5;

// --- Taken targets ----------------------------------------------------------------------------
/// A target a dwarf has taken (`slice::taken`) blinks (how deep: `slice::TAKEN_DIM`). In the
/// lively look a smooth pulse, BLINK_PERIOD seconds a cycle; in the plain look on, then dim,
/// BLINK_PLAIN_PERIOD seconds a cycle. Every taken cell in phase, from the map's one clock: a
/// room being dug by several dwarves pulses as one, and reads as one signal, not a twinkle.
pub const BLINK_PERIOD: f64 = 1.0;
pub const BLINK_PLAIN_PERIOD: f64 = 1.4;

/// How far into its blink a taken target is at `t` seconds of the map's blink clock: 0 as drawn,
/// 1 the dimmest (`slice::blink`). Lively: a cosine from 0 at the start of each cycle to 1
/// halfway; plain: 0 for the first half of each cycle, 1 for the second.
pub fn blink(t: f64, lively: bool) -> f32 {
    if lively {
        let phase = (t / BLINK_PERIOD).rem_euclid(1.0) as f32;
        (1.0 - (TAU * phase).cos()) / 2.0
    } else if (t / BLINK_PLAIN_PERIOD).rem_euclid(1.0) < 0.5 {
        0.0
    } else {
        1.0
    }
}

/// What the map shows of one dwarf this frame, read from the sim.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DwarfNow {
    /// Centres of the cell he moves from and the one he moves to (both his cell when standing).
    pub from: [f32; 2],
    pub to: [f32; 2],
    /// The move's progress (0 to 1), `None` standing.
    pub progress: Option<f32>,
    /// Whether the map shows him in each of the two cells (on the level, or seen below it).
    pub seen: [bool; 2],
    /// How many levels below the shown level he stands in each of the two cells (where seen).
    pub below: [i32; 2],
    /// How far he is drawn aside (`TerrierSim::dwarf_offsets`), map units.
    pub side: [f32; 2],
    /// Chatting: the way he looks (a unit step), and the index of the one he chats with.
    pub look: Option<[f32; 2]>,
    pub partner: usize,
}

/// How to draw a dwarf: the background of the cell he leaves and of the one he reaches as tiles
/// at `tiles` opacity (they hide the floor's glyphs under him: the one he leaves shows again as
/// he leaves it, the other fades out as he comes), his glyph centred on `glyph`,
/// scaled by `scale` (x, y) and slanted by `skew` (radians, the top to the right when positive),
/// at `alpha`; his colours `mix` of the way from those of the cell he leaves to those of the one
/// he reaches; his glow at `glow` of its strength (none below the shown level).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub tiles: [f32; 2],
    pub glyph: [f32; 2],
    pub scale: [f32; 2],
    pub skew: f32,
    pub alpha: f32,
    pub mix: f32,
    pub glow: f32,
}

/// A short-lived sign to draw: `ch` centred on `at`, scaled by `scale`, at `alpha`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BitDraw {
    pub ch: char,
    pub at: [f32; 2],
    pub scale: f32,
    pub alpha: f32,
    pub color: Rgb,
}

/// A cell of a found cavern during its wave: still hidden, or showing with a flash this strong.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cover {
    Hidden,
    Flash(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Spark,
    Dust,
    /// Between this dwarf and the one he chats with.
    Sign(usize),
}

#[derive(Clone, Copy, Debug)]
struct Bit {
    kind: Kind,
    ch: char,
    at: [f32; 2],
    vel: [f32; 2],
    /// Height above the ground (drawn upward on the map) and its speed.
    h: f32,
    vh: f32,
    /// Negative: not shown yet.
    age: f32,
    life: f32,
    color: Rgb,
    /// Levels below the shown level of the dwarf it comes from (see slice::DEPTH_SIZE).
    below: i32,
    /// A north–south pair's sign: the centre of the northern one's cell (`at` is the notch).
    north: Option<[f32; 2]>,
    /// A north–south pair's sign: where `bits` last put it and its size, while the chat was live
    /// (kept for the fade after the chat ends).
    placed: Option<([f32; 2], f32)>,
}

/// One dwarf's effect state.
#[derive(Clone, Copy, Debug)]
struct Look {
    moving: bool,
    /// Seconds since he stopped, and since his last dig hit (`INFINITY`: long ago).
    settle: f32,
    jolt: f32,
    jolt_dir: [f32; 2],
    /// How far he leans (0 to 1), and which way (kept while the lean eases out).
    lean: f32,
    lean_dir: [f32; 2],
    chatting: bool,
    next_sign: f32,
    /// Where he was last drawn, for the chat sign between him and his partner.
    glyph: [f32; 2],
    /// Levels below the shown level where he was last drawn, for his signs and sparks.
    below: i32,
    /// Centres of the cells the map shows him in this frame (the one he leaves, the one he
    /// reaches), for where a north–south pair's sign has room.
    cells: [Option<[f32; 2]>; 2],
    /// The dwarf he chats with (kept while he does), whom a sign's clearance leaves out.
    partner: usize,
    /// The place (0 above, 1 east, 2 west, 3 notch) of the north–south pair's sign he owns, for the
    /// whole chat: tried first by every sign of it. Cleared when the chat ends.
    place: Option<usize>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            moving: false,
            settle: f32::INFINITY,
            jolt: f32::INFINITY,
            jolt_dir: [0.0, 0.0],
            lean: 0.0,
            lean_dir: [0.0, 0.0],
            chatting: false,
            next_sign: 0.0,
            glyph: [0.0, 0.0],
            below: 0,
            cells: [None, None],
            partner: 0,
            place: None,
        }
    }
}

struct Wave {
    /// Cells (x, z) and the seconds before each shows.
    cells: Vec<([i32; 2], f32)>,
    age: f32,
    end: f32,
}

/// The effects' state; see the module doc.
pub struct Lively {
    looks: Vec<Look>,
    bits: Vec<Bit>,
    waves: Vec<Wave>,
    /// The map's far edge (x, z) in map units, its first row and column starting at 0.
    map_end: [f32; 2],
    /// The part of the map on screen (min, max) in map units.
    view: ([f32; 2], [f32; 2]),
    rng: u32,
}

impl Default for Lively {
    fn default() -> Self {
        Self {
            looks: Vec::new(),
            bits: Vec::new(),
            waves: Vec::new(),
            map_end: [f32::INFINITY; 2],
            view: ([f32::NEG_INFINITY; 2], [f32::INFINITY; 2]),
            rng: 0x9E37_79B9,
        }
    }
}

impl Lively {
    /// Forgets every effect (the plain look is on, or a new game started).
    pub fn clear(&mut self) {
        self.looks.clear();
        self.bits.clear();
        self.waves.clear();
    }

    /// The map's size in cells (x, z); call once a frame. A north–south pair's sign never goes
    /// to a cell outside it. Unset, the map has no edge.
    pub fn set_map_size(&mut self, [x, z]: [i32; 2]) {
        self.map_end = [x, z].map(|n| n as f32 * CELL);
    }

    /// The part of the map on screen, (min, max) in map units; call once a frame. A north–south
    /// pair's sign never goes where it would be cut by the view's edge. Unset, the view has none.
    pub fn set_view(&mut self, min: [f32; 2], max: [f32; 2]) {
        self.view = (min, max);
    }

    /// Ages the signs and waves by `dt` seconds; call once a frame, before `pose`.
    pub fn step(&mut self, dwarves: usize, dt: f32) {
        if self.looks.len() != dwarves {
            self.clear();
            self.looks.resize(dwarves, Look::default());
        }
        for b in &mut self.bits {
            b.age += dt;
            if b.age < 0.0 {
                continue;
            }
            b.at = add(b.at, scale(b.vel, dt));
            match b.kind {
                Kind::Spark => {
                    b.vh -= SPARK_GRAVITY * dt;
                    b.h += b.vh * dt;
                    if b.h <= 0.0 && b.vh < 0.0 {
                        // Landed: lies still a moment, then goes.
                        b.h = 0.0;
                        b.vh = 0.0;
                        b.vel = [0.0, 0.0];
                        b.life = b.life.min(b.age + SPARK_REST);
                    }
                }
                Kind::Dust => b.vel = scale(b.vel, (-4.0 * dt).exp()),
                Kind::Sign(_) => {}
            }
        }
        self.bits.retain(|b| b.age < b.life);
        for w in &mut self.waves {
            w.age += dt;
        }
        self.waves.retain(|w| w.age < w.end);
    }

    /// Where and how dwarf `i` is drawn this frame, `dt` seconds after the last; starts his chat
    /// signs. Call once a frame for every dwarf (seen or not), after `step`.
    pub fn pose(&mut self, i: usize, now: &DwarfNow, dt: f32) -> Pose {
        let mut look = self.looks[i];
        let moving = now.progress.is_some();
        if look.moving && !moving {
            look.settle = 0.0;
        }
        look.moving = moving;

        let p = now.progress.unwrap_or(0.0);
        let eased = p + EASE * (smoothstep(p) - p);
        let mut glyph = add(lerp2(now.from, now.to, eased), now.side);
        let (mut sx, mut sy) = (1.0, 1.0);
        let along = sub(now.to, now.from);
        if moving {
            glyph[1] -= BOB * (PI * p).sin();
            // The glide's speed against the sim's: 1 - EASE at the ends, 1 + EASE / 2 midway.
            let speed = 1.0 + EASE * (6.0 * p * (1.0 - p) - 1.0);
            let s = 1.0 + STRETCH * ((speed - (1.0 - EASE)) / (1.5 * EASE)).clamp(0.0, 1.0);
            if along[0].abs() >= along[1].abs() {
                (sx, sy) = (s, 1.0 / s);
            } else {
                (sx, sy) = (1.0 / s, s);
            }
        }
        if look.settle < SETTLE_TIME {
            let t = look.settle;
            let k = SETTLE * (-t / SETTLE_DECAY).exp() * (TAU * SETTLE_HZ * t).cos();
            sy *= 1.0 - k;
            sx *= 1.0 + k;
            look.settle += dt;
        }
        if look.jolt < JOLT_TIME {
            let k = (1.0 - look.jolt / JOLT_TIME).powi(2);
            glyph = add(glyph, scale(look.jolt_dir, JOLT * k));
            sy *= 1.0 - JOLT_SQUASH * k;
            sx *= 1.0 + JOLT_SQUASH * k;
            look.jolt += dt;
        }
        // Sharing a cell: smaller, the most where the push aside is full.
        let k = share_size(now.side);
        (sx, sy) = (sx * k, sy * k);

        let target = if let Some(dir) = now.look {
            look.lean_dir = dir;
            1.0
        } else {
            0.0
        };
        look.lean += (target - look.lean) * (1.0 - (-LEAN_RATE * dt).exp());
        if look.lean < 1e-3 {
            look.lean = 0.0;
        }
        glyph = add(glyph, scale(look.lean_dir, LEAN_SHIFT * look.lean));
        let skew = LEAN_SKEW * look.lean_dir[0] * look.lean;
        sy *= 1.0 + LEAN_STRETCH * look.lean_dir[1].abs() * look.lean;

        let [from_seen, to_seen] = now.seen.map(f32::from);
        let alpha = from_seen + (to_seen - from_seen) * eased;
        let tiles = [
            from_seen * (TILE_FADE * (1.0 - eased)).min(1.0),
            to_seen * (TILE_FADE * eased).min(1.0) * f32::from(moving),
        ];
        let mix = match now.seen {
            [true, true] => eased,
            [false, true] => 1.0,
            _ => 0.0,
        };
        // Below the shown level: smaller, and no glow (blended like his colours on a ramp).
        let blend = |[a, b]: [f32; 2]| a + (b - a) * mix;
        let size = blend(now.below.map(slice::dwarf_size));
        let on_level = blend(now.below.map(|b| f32::from(b == 0)));
        look.below = now.below[usize::from(mix >= 0.5)];
        let shrink = (1.0 - FADE_SHRINK * (1.0 - alpha)) * size;
        (sx, sy) = (sx * shrink, sy * shrink);

        // A pair's sign is owned by the one posed second (the higher index), when his partner is
        // already drawn this frame.
        if now.look.is_some() && now.partner < i {
            if !look.chatting {
                look.next_sign = self.range(SIGN_FIRST);
            }
            look.next_sign -= dt;
            if look.next_sign <= 0.0 {
                look.next_sign = self.range(SIGN_EVERY);
                if alpha > 0.0 {
                    let ch = SIGN_GLYPHS[usize::from(self.unit() < 0.5)];
                    let other = self.looks[now.partner].glyph;
                    let mut at = lerp2(glyph, other, 0.5);
                    let mut north = None;
                    if (other[1] - glyph[1]).abs() > (other[0] - glyph[0]).abs() {
                        at[0] += SIGN_NS_SHIFT;
                        let top = if glyph[1] < other[1] { glyph } else { other };
                        north = Some(top.map(|v| ((v / CELL).floor() + 0.5) * CELL));
                    }
                    self.push(Bit {
                        kind: Kind::Sign(i),
                        ch,
                        at,
                        vel: [0.0, 0.0],
                        h: 0.0,
                        vh: 0.0,
                        age: 0.0,
                        life: SIGN_LIFE,
                        color: SIGN_COLOR,
                        below: look.below,
                        north,
                        placed: None,
                    });
                }
            }
        }
        look.chatting = now.look.is_some();
        if !look.chatting {
            look.place = None;
        }
        look.glyph = glyph;
        look.cells = [0, 1].map(|k| now.seen[k].then_some([now.from, now.to][k]));
        look.partner = now.partner;
        self.looks[i] = look;
        Pose {
            tiles,
            glyph,
            scale: [sx, sy],
            skew,
            alpha,
            mix,
            glow: alpha * on_level,
        }
    }

    /// A dig hit by dwarf `i` (standing centred on `at`) on the block whose cell is centred on
    /// `block`, of colour `color`: he jolts, sparks fly from the struck side, and on the breaking
    /// hit (`broke`) dust puffs.
    pub fn dig_hit(&mut self, i: usize, at: [f32; 2], block: [f32; 2], broke: bool, color: Rgb) {
        let towards = sub(block, at);
        let dir = if length(towards) > 1e-3 {
            scale(towards, 1.0 / length(towards))
        } else {
            [0.0, 0.0] // digging down: under his feet
        };
        let mut below = 0;
        if let Some(look) = self.looks.get_mut(i) {
            look.jolt = 0.0;
            look.jolt_dir = dir;
            below = look.below;
        }
        // Out to either side of the struck face, a little back towards the digger, so they
        // clear his glyph; all around when he digs under himself.
        let face = sub(block, scale(dir, 0.4 * CELL));
        let back = (-dir[1]).atan2(-dir[0]);
        for _ in 0..if broke { SPARKS_BREAK } else { SPARKS_HIT } {
            let a = if dir == [0.0, 0.0] {
                self.unit() * TAU
            } else {
                let side = if self.unit() < 0.5 { 1.0 } else { -1.0 };
                back + side * (SPARK_SIDE + (self.unit() - 0.5) * SPARK_FAN)
            };
            let speed = self.range(SPARK_SPEED);
            let ch = SPARK_GLYPHS[(self.unit() * 3.0) as usize % 3];
            let white = 0.3 + 0.4 * self.unit();
            let vh = self.range(SPARK_UP);
            self.push(Bit {
                kind: Kind::Spark,
                ch,
                at: face,
                vel: [a.cos() * speed, a.sin() * speed],
                h: 0.0,
                vh,
                age: 0.0,
                life: 2.0, // until it lands, see `step`
                color: whiten(color, white),
                below,
                north: None,
                placed: None,
            });
        }
        if broke {
            for k in 0..DUST {
                let a = TAU * (k as f32 + self.unit() * 0.5) / DUST as f32;
                let out = [a.cos(), a.sin()];
                let r = if k == 0 { 0.0 } else { DUST_SPREAD * CELL };
                let (spread, life) = (0.6 + 0.4 * self.unit(), 0.8 + 0.4 * self.unit());
                self.push(Bit {
                    kind: Kind::Dust,
                    ch: '░',
                    at: add(block, scale(out, r * spread)),
                    vel: scale(out, DUST_DRIFT),
                    h: 0.0,
                    vh: 0.0,
                    age: -DUST_DELAY,
                    life: DUST_LIFE * life,
                    color: whiten(color, DUST_WHITEN),
                    below,
                    north: None,
                    placed: None,
                });
            }
        }
    }

    /// Cells (x, z) the map shows for the first time, a cavern's, found from `origin`: they show
    /// in a wave from there.
    pub fn reveal(&mut self, origin: [i32; 2], cells: &[[i32; 2]]) {
        let dist = |c: &[i32; 2]| ((c[0] - origin[0]) as f32).hypot((c[1] - origin[1]) as f32);
        let far = cells.iter().map(dist).fold(0.0, f32::max);
        let speed = (far / WAVE_TIME).max(WAVE_MIN_SPEED);
        let cells: Vec<_> = cells.iter().map(|c| (*c, dist(c) / speed)).collect();
        if !cells.is_empty() {
            self.waves.push(Wave {
                cells,
                age: 0.0,
                end: far / speed + WAVE_FLASH,
            });
        }
    }

    /// The signs to draw (sparks, dust, chat signs), smaller and dimmer when their dwarf is below
    /// the shown level. Call after this frame's `pose`s: a north–south pair's sign goes where the
    /// dwarves posed this frame leave room.
    pub fn bits(&mut self) -> impl Iterator<Item = BitDraw> + '_ {
        // A north–south pair's sign keeps its place (`Look::place`) while the chat is live and it is free (the notch is left as soon as a roomy place is),
        // else is placed by the usual order; once the chat has ended it fades where it last was.
        for n in 0..self.bits.len() {
            let b = self.bits[n];
            if let (Kind::Sign(i), Some(north), true) = (b.kind, b.north, b.age >= 0.0)
                && (self.looks[i].chatting || b.placed.is_none())
            {
                let (at, size, place) = self.north_south_sign(i, north, b.at, self.looks[i].place);
                self.bits[n].placed = Some((at, size));
                self.looks[i].place = Some(place);
            }
        }
        self.bits.iter().filter(|b| b.age >= 0.0).map(|b| {
            let k = b.age / b.life;
            let mut at = b.at;
            let (scale, alpha) = match b.kind {
                Kind::Spark => (SPARK_SIZE, ((b.life - b.age) / SPARK_REST).min(1.0)),
                Kind::Dust => (
                    DUST_SIZE * (1.0 + (DUST_GROW - 1.0) * (1.0 - (1.0 - k).powi(2))),
                    DUST_ALPHA * (1.0 - k),
                ),
                Kind::Sign(_) => {
                    let mut size = SIGN_SIZE;
                    if let Some(placed) = b.placed {
                        (at, size) = placed;
                    }
                    (size, (k / 0.15).min(1.0) * ((1.0 - k) / 0.35).min(1.0))
                }
            };
            BitDraw {
                ch: b.ch,
                at: [at[0], at[1] - b.h],
                scale: scale * slice::dwarf_size(b.below),
                alpha,
                color: b
                    .color
                    .map(|v| (v as f32 * slice::dwarf_share(b.below)).round() as u8),
            }
        })
    }

    /// The cells of found caverns still to show, or showing now.
    pub fn covers(&self) -> impl Iterator<Item = ([i32; 2], Cover)> + '_ {
        self.waves.iter().flat_map(|w| {
            w.cells.iter().filter_map(move |&(c, delay)| {
                if w.age < delay {
                    Some((c, Cover::Hidden))
                } else if w.age < delay + WAVE_FLASH {
                    Some((c, Cover::Flash(1.0 - (w.age - delay) / WAVE_FLASH)))
                } else {
                    None
                }
            })
        })
    }

    /// Counts for the scripted shots: (sparks, dust, chat signs, waves), and the dwarves with a
    /// chat sign up.
    pub fn counts(&self) -> ([usize; 4], Vec<usize>) {
        let count = |k: Kind| self.bits.iter().filter(|b| b.kind == k).count();
        let signs: Vec<usize> = (self.bits.iter())
            .filter_map(|b| match b.kind {
                Kind::Sign(i) => Some(i),
                _ => None,
            })
            .collect();
        (
            [
                count(Kind::Spark),
                count(Kind::Dust),
                signs.len(),
                self.waves.len(),
            ],
            signs,
        )
    }

    /// Where a north–south pair's sign goes this frame and its size (see SIGN_ABOVE): `north` is
    /// the centre of the northern one's cell, `notch` the place left when there is no room,
    /// `kept` the place (index in the order, returned with it) the chat's sign was in: tried first,
    /// unless it is the notch (a last resort, left for a roomy place as soon as one is free).
    fn north_south_sign(
        &self,
        owner: usize,
        north: [f32; 2],
        notch: [f32; 2],
        kept: Option<usize>,
    ) -> ([f32; 2], f32, usize) {
        // Whether the cell `dx`, `dz` cells from the northern one's is off the map.
        let off_map = |dx: f32, dz: f32| {
            let cell = add(north, [dx * CELL, dz * CELL]);
            (0..2).any(|k| cell[k] < 0.0 || cell[k] > self.map_end[k])
        };
        // Whether a dwarf outside the pair (`owner` and his partner) is drawn in a cell whose
        // centre is nearer than SIGN_CLEAR to a sign at `at`.
        let crowded = |at: [f32; 2]| {
            let pair = [owner, self.looks[owner].partner];
            let outsiders = (self.looks.iter().enumerate())
                .filter(|(i, _)| !pair.contains(i))
                .flat_map(|(_, l)| l.cells)
                .flatten();
            let mut near = outsiders.filter(|&c| length(sub(c, at)) < SIGN_CLEAR * CELL);
            near.next().is_some()
        };
        // Whether the sign drawn at `at` would reach past the view's edge.
        let cut = |at: [f32; 2]| {
            let half = SIGN_ROOM_SIZE * CELL / 2.0;
            (0..2).any(|k| at[k] - half < self.view.0[k] || at[k] + half > self.view.1[k])
        };
        let above = [north[0], north[1] - SIGN_ABOVE];
        let beside = |side: f32| [north[0] + side * SIGN_BESIDE, north[1] + CELL / 2.0];
        let free = |side: f32| {
            let at = beside(side);
            !off_map(side, 0.0) && !off_map(side, 1.0) && !crowded(at) && !cut(at)
        };
        // The places in order: above, east, west, the notch (never taken).
        let take = |place: usize| match place {
            0 => (!off_map(0.0, -1.0) && !crowded(above) && !cut(above))
                .then_some((above, SIGN_ROOM_SIZE)),
            1 => free(1.0).then(|| (beside(1.0), SIGN_ROOM_SIZE)),
            2 => free(-1.0).then(|| (beside(-1.0), SIGN_ROOM_SIZE)),
            _ => Some((notch, SIGN_SIZE)),
        };
        let mut order = kept.filter(|&p| p < 3).into_iter().chain(0..4);
        let (place, (at, size)) = order.find_map(|p| take(p).map(|t| (p, t))).unwrap();
        (at, size, place)
    }

    fn push(&mut self, b: Bit) {
        if self.bits.len() >= MAX_BITS {
            self.bits.remove(0);
        }
        self.bits.push(b);
    }

    /// The view's own random numbers, 0 to 1 (xorshift; the sim's are never drawn from).
    fn unit(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, (lo, hi): (f32, f32)) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

fn smoothstep(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn scale(a: [f32; 2], k: f32) -> [f32; 2] {
    [a[0] * k, a[1] * k]
}

fn length(a: [f32; 2]) -> f32 {
    a[0].hypot(a[1])
}

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    add(a, scale(sub(b, a), t))
}

fn whiten(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (v as f32 + (255.0 - v as f32) * k).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_taken_target_pulses_smoothly_when_lively_and_blinks_on_and_off_when_plain() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let p = BLINK_PERIOD;
        assert!(
            close(blink(0.0, true), 0.0) && close(blink(p, true), 0.0),
            "as drawn"
        );
        assert!(close(blink(p / 2.0, true), 1.0), "dimmest halfway");
        assert!(close(blink(p / 4.0, true), 0.5) && close(blink(-p / 4.0, true), 0.5));
        assert!((0..100).all(|i| {
            let t = i as f64 * p / 100.0;
            (blink(t + p / 100.0, true) - blink(t, true)).abs() < 0.04
        }));
        let q = BLINK_PLAIN_PERIOD;
        assert!(q > p, "calmer than the pulse");
        for (t, k) in [
            (0.0, 0.0),
            (q * 0.49, 0.0),
            (q * 0.51, 1.0),
            (q * 0.99, 1.0),
            (q, 0.0),
        ] {
            assert_eq!(blink(t, false), k, "t = {t}");
        }
    }

    fn standing(at: [f32; 2]) -> DwarfNow {
        DwarfNow {
            from: at,
            to: at,
            seen: [true, true],
            ..DwarfNow::default()
        }
    }

    fn walking(p: f32) -> DwarfNow {
        DwarfNow {
            from: [4.0, 4.0],
            to: [12.0, 4.0],
            progress: Some(p),
            seen: [true, true],
            ..DwarfNow::default()
        }
    }

    fn still(pose: Pose, at: [f32; 2]) -> bool {
        pose == Pose {
            tiles: [1.0, 0.0],
            glyph: at,
            scale: [1.0, 1.0],
            skew: 0.0,
            alpha: 1.0,
            mix: 0.0,
            glow: 1.0,
        }
    }

    /// A dwarf standing alone is drawn exactly in his cell, the same every frame, and nothing
    /// else is drawn: the map can sit still.
    #[test]
    fn a_standing_dwarf_sits_still() {
        let mut fx = Lively::default();
        for _ in 0..120 {
            fx.step(1, DT);
            let pose = fx.pose(0, &standing([4.0, 4.0]), DT);
            assert!(still(pose, [4.0, 4.0]), "{pose:?}");
        }
        assert_eq!(fx.bits().count() + fx.covers().count(), 0);
    }

    /// The glide goes from cell to cell without a jump, slower at the ends than the sim's
    /// straight line, hops by at most BOB, and stretches along the move (x) while walking.
    #[test]
    fn the_glide_eases_hops_and_stretches_along_the_move() {
        let mut fx = Lively::default();
        fx.step(1, DT);
        assert_eq!(fx.pose(0, &walking(0.0), DT).glyph, [4.0, 4.0]);
        let mut last = 4.0;
        for k in 1..=20 {
            let p = k as f32 / 20.0;
            let pose = fx.pose(0, &walking(p), DT);
            let x = pose.glyph[0];
            assert!(x >= last && x - last < 0.8, "{p}: {pose:?}");
            assert!(pose.glyph[1] <= 4.0 && pose.glyph[1] >= 4.0 - BOB - 1e-4);
            assert!(
                pose.scale[0] >= 1.0 && pose.scale[1] <= 1.0,
                "stretched along x"
            );
            assert!(pose.scale[0] <= 1.0 + STRETCH + 1e-4);
            last = x;
            // The cell he reaches is hidden by mid-move, the one he leaves shows from then on.
            assert!(p > 0.5 || pose.tiles[0] == 1.0, "{p}: {pose:?}");
            assert!(p < 0.5 || pose.tiles[1] == 1.0, "{p}: {pose:?}");
            assert!(p < 1.0 || pose.tiles[0] == 0.0, "{p}: {pose:?}");
        }
        assert!((last - 12.0).abs() < 1e-4);
        let early = fx.pose(0, &walking(0.1), DT).glyph[0] - 4.0;
        assert!(early < 0.1 * 8.0, "eases in: {early}");
    }

    /// Stopping squashes the glyph a little, then it settles back to exactly its cell and size.
    #[test]
    fn stopping_squashes_then_settles() {
        let mut fx = Lively::default();
        fx.step(1, DT);
        fx.pose(0, &walking(0.99), DT);
        let stop = fx.pose(0, &standing([12.0, 4.0]), DT);
        assert!(
            stop.scale[1] < 1.0 - SETTLE / 2.0 && stop.scale[0] > 1.0,
            "{stop:?}"
        );
        let mut pose = stop;
        for _ in 0..30 {
            pose = fx.pose(0, &standing([12.0, 4.0]), DT);
        }
        assert!(still(pose, [12.0, 4.0]), "{pose:?}");
    }

    /// Two dwarves passing: each drawn aside by his side offset and shrunk both ways, the most at
    /// the full push; their size back once apart.
    #[test]
    fn passing_dwarves_shrink_side_by_side() {
        let mut fx = Lively::default();
        fx.step(1, DT);
        let mut now = walking(0.5);
        now.side = [0.0, EDGE_FULL];
        let pose = fx.pose(0, &now, DT);
        assert!((pose.glyph[1] - (4.0 - BOB + EDGE_FULL)).abs() < 1e-4);
        assert!((pose.scale[0] - (1.0 - SHARE_SHRINK) * (1.0 + STRETCH)).abs() < 1e-3);
        now.side = [0.0, EDGE_FULL / 2.0];
        assert!(fx.pose(0, &now, DT).scale[0] > pose.scale[0]);
        now.side = [0.0, 0.0];
        let alone = fx.pose(0, &now, DT);
        assert!((alone.scale[0] - (1.0 + STRETCH)).abs() < 1e-3);
        let shrunk = pose.scale[1] / alone.scale[1];
        assert!(
            (shrunk - (1.0 - SHARE_SHRINK)).abs() < 1e-3,
            "both ways: {shrunk}"
        );
    }

    /// Dwarves 0 at `a` and 1 at `b`, chatting with each other, looking `look_a` and `look_b`.
    fn chat(a: [f32; 2], b: [f32; 2], look_a: [f32; 2], look_b: [f32; 2]) -> [DwarfNow; 2] {
        let (mut na, mut nb) = (standing(a), standing(b));
        (na.look, na.partner) = (Some(look_a), 1);
        (nb.look, nb.partner) = (Some(look_b), 0);
        [na, nb]
    }

    /// Chatting, he leans the way he looks (eased in), a sign shows now and then, each gone after
    /// its life; the chat over, he stands straight again.
    #[test]
    fn chatting_dwarves_lean_and_signs_come_and_go() {
        let mut fx = Lively::default();
        let mut now = chat([4.0, 4.0], [12.0, 4.0], [1.0, 0.0], [-1.0, 0.0]);
        let mut signs = 0;
        let mut pose = fx.frame(&now, 0.0);
        for _ in 0..(10.0 / DT) as usize {
            let before = fx.counts().0[2];
            pose = fx.frame(&now, DT);
            signs += fx.counts().0[2].saturating_sub(before);
        }
        assert!(pose[0].skew > 0.9 * LEAN_SKEW && pose[0].glyph[0] > 4.0 + 0.9 * LEAN_SHIFT);
        assert!((2..=5).contains(&signs), "{signs} signs in 10 s");
        for n in &mut now {
            n.look = None;
        }
        for _ in 0..(3.0 / DT) as usize {
            pose = fx.frame(&now, DT);
        }
        assert!(still(pose[0], [4.0, 4.0]), "{pose:?}");
        assert!(still(pose[1], [12.0, 4.0]), "{pose:?}");
        assert_eq!(fx.bits().count(), 0);
    }

    /// An east–west chatting pair shows one sign (owned by dwarf 1, never two at once), halfway
    /// between where the two are drawn, face to face or side by side; it stays within the pair's
    /// two cells, so it never lies on a third dwarf's cell.
    #[test]
    fn a_pair_shows_one_sign_on_the_border_between_them() {
        let half = SIGN_SIZE * CELL / 2.0; // the font's em box at the sign's size
        let pairs = [
            ([4.0, 4.0], [12.0, 4.0], [1.0, 0.0], [-1.0, 0.0]),
            ([4.0, 4.0], [12.0, 4.0], [0.0, 1.0], [0.0, 1.0]),
        ];
        for (a, b, look_a, look_b) in pairs {
            let mut fx = Lively::default();
            let now = chat(a, b, look_a, look_b);
            // The two cells' union: they are next to each other.
            let min = [0, 1].map(|k| a[k].min(b[k]) - CELL / 2.0);
            let max = [0, 1].map(|k| a[k].max(b[k]) + CELL / 2.0);
            let mut shown = 0;
            for _ in 0..(60.0 / DT) as usize {
                let before = fx.counts().0[2];
                let pose = fx.frame(&now, DT);
                let (count, owners) = fx.counts();
                assert!(
                    count[2] <= 1 && owners.iter().all(|&i| i == 1),
                    "{owners:?}"
                );
                if count[2] > before {
                    shown += 1;
                    let mid = lerp2(pose[0].glyph, pose[1].glyph, 0.5);
                    let at = fx.bits().next().unwrap().at;
                    assert!(length(sub(at, mid)) < 1e-4, "{a:?} {b:?}: {at:?} {mid:?}");
                }
                for s in fx.bits() {
                    for k in 0..2 {
                        assert!(
                            s.at[k] - half >= min[k] && s.at[k] + half <= max[k],
                            "{s:?}"
                        );
                    }
                }
            }
            assert!(shown > 10, "{a:?} {b:?}: {shown} signs");
        }
    }

    /// A north–south pair (0 north, in the cell centred on [20, 20], and 1 south of him, looking
    /// `look_0` and `look_1`), and three dwarves standing at `others`: frames until the first sign
    /// shows, then that sign and the frame's poses.
    fn north_south_sign(
        fx: &mut Lively,
        look_0: [f32; 2],
        look_1: [f32; 2],
        others: [[f32; 2]; 3],
    ) -> (BitDraw, [Pose; 5]) {
        let [a, b] = chat([20.0, 20.0], [20.0, 28.0], look_0, look_1);
        let now = [
            a,
            b,
            standing(others[0]),
            standing(others[1]),
            standing(others[2]),
        ];
        loop {
            let pose = fx.frame(&now, DT);
            if let Some(sign) = fx.bits().next() {
                return (sign, pose);
            }
        }
    }

    /// The em box (min, max) of a glyph drawn on `at` at `scale` (x, y).
    fn em_box(at: [f32; 2], scale: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let half = [scale[0] * CELL / 2.0, scale[1] * CELL / 2.0];
        (sub(at, half), add(at, half))
    }

    fn overlap(a: ([f32; 2], [f32; 2]), b: ([f32; 2], [f32; 2])) -> bool {
        (0..2).all(|k| a.0[k] < b.1[k] && b.0[k] < a.1[k])
    }

    /// A north–south pair's sign goes, from the cells dwarves stand in: above
    /// the northern one if the cell north of him is free, else beside the pair at the height of
    /// the border between them where both cells on that side are free (east, then west), both at
    /// SIGN_ROOM_SIZE, clear of the pair's rims and off any other dwarf's cell; else into the
    /// notch, SIGN_NS_SHIFT east of halfway, at SIGN_SIZE.
    #[test]
    fn a_north_south_pairs_sign_goes_where_there_is_room() {
        let far = [[100.0, 100.0], [116.0, 100.0], [132.0, 100.0]];
        let (north, east, west) = ([20.0, 12.0], [28.0, 28.0], [12.0, 28.0]);
        let cases = [
            (far, [20.0, 20.0 - SIGN_ABOVE], SIGN_ROOM_SIZE),
            (
                [north, far[1], far[2]],
                [20.0 + SIGN_BESIDE, 24.0],
                SIGN_ROOM_SIZE,
            ),
            (
                [north, east, far[2]],
                [20.0 - SIGN_BESIDE, 24.0],
                SIGN_ROOM_SIZE,
            ),
            ([north, [28.0, 20.0], west], [f32::NAN; 2], SIGN_SIZE),
        ];
        for (look_0, look_1) in [([0.0, 1.0], [0.0, -1.0]), ([1.0, 0.0], [1.0, 0.0])] {
            for (others, want, size) in cases {
                let mut fx = Lively::default();
                let (sign, pose) = north_south_sign(&mut fx, look_0, look_1, others);
                let want = if want[0].is_nan() {
                    add(
                        lerp2(pose[0].glyph, pose[1].glyph, 0.5),
                        [SIGN_NS_SHIFT, 0.0],
                    )
                } else {
                    want
                };
                let case = format!("{look_0:?} {others:?}: {sign:?}");
                assert!(length(sub(sign.at, want)) < 1e-4, "{case}");
                assert_eq!(sign.scale, size, "{case}");
                if size == SIGN_SIZE {
                    continue;
                }
                let em = em_box(sign.at, [size; 2]);
                for p in &pose[..2] {
                    assert!(!overlap(em, em_box(p.glyph, p.scale)), "{case}: {p:?}");
                }
                for o in others {
                    assert!(!overlap(em, em_box(o, [1.0; 2])), "{case}: on {o:?}");
                }
                if others == far {
                    // In the cell north of him and the top half of his.
                    assert!(em.0[1] >= 20.0 - 1.5 * CELL && em.1[1] <= 20.0, "{case}");
                    assert!(em.0[0] >= 20.0 - CELL / 2.0 && em.1[0] <= 20.0 + CELL / 2.0);
                }
            }
        }

        // Every frame: a dwarf coming north of the pair once the sign is up moves it east.
        let mut fx = Lively::default();
        let (sign, _) = north_south_sign(&mut fx, [0.0, 1.0], [0.0, -1.0], far);
        assert_eq!(sign.at, [20.0, 20.0 - SIGN_ABOVE]);
        let [a, b] = chat([20.0, 20.0], [20.0, 28.0], [0.0, 1.0], [0.0, -1.0]);
        fx.frame(
            &[a, b, standing(north), standing(far[1]), standing(far[2])],
            DT,
        );
        let sign = fx.bits().next().unwrap();
        assert_eq!(fx.counts().0[2], 1);
        assert_eq!(sign.at, [20.0 + SIGN_BESIDE, 24.0]);
    }

    /// A place is taken when a dwarf outside the pair is nearer than SIGN_CLEAR cells to the sign.
    /// The pair is at [20, 20] / [20, 28]: the sign is above at [20, 12.5], beside at [28, 24]
    /// (east) or [12, 24] (west).
    #[test]
    fn a_north_south_pairs_sign_keeps_clear_of_outsiders() {
        let far = [100.0, 100.0];
        let place = |outsiders: [[f32; 2]; 2]| {
            let mut fx = Lively::default();
            let all = [outsiders[0], outsiders[1], far];
            let (sign, _) = north_south_sign(&mut fx, [0.0, 1.0], [0.0, -1.0], all);
            sign.at
        };
        let above = [20.0, 20.0 - SIGN_ABOVE];
        let east = [20.0 + SIGN_BESIDE, 24.0];
        let west = [20.0 - SIGN_BESIDE, 24.0];
        // Next to the "above" sign, NE or NW of the northern one (1.0 cell): above is taken. The
        // NE one is also 1.5 cells north of the east place, which stays free.
        assert_eq!(place([[28.0, 12.0], far]), east);
        assert_eq!(place([[12.0, 12.0], far]), east);
        // Directly east of the northern one (1.37 cells): above stays free.
        assert_eq!(place([[28.0, 20.0], far]), above);
        // With the cell north of the pair taken as well: an outsider beside the pair on the east
        // side, in either row (0.5), or two columns east in either row (1.12), takes that side.
        let north = [20.0, 12.0];
        for cell in [[28.0, 20.0], [28.0, 28.0], [36.0, 20.0], [36.0, 28.0]] {
            assert_eq!(place([north, cell]), west, "{cell:?}");
        }
        // The same on the west side.
        for cell in [[12.0, 28.0], [4.0, 20.0]] {
            assert_eq!(place([north, cell]), east, "{cell:?}");
        }
    }

    /// One frame of a north–south pair at [20, 20] / [20, 28] chatting with two dwarves standing
    /// at `others`: the first sign's place, if one shows.
    fn sign_frame(fx: &mut Lively, others: [[f32; 2]; 2]) -> Option<[f32; 2]> {
        let [a, b] = chat([20.0, 20.0], [20.0, 28.0], [0.0, 1.0], [0.0, -1.0]);
        fx.frame(&[a, b, standing(others[0]), standing(others[1])], DT);
        fx.bits().next().map(|sign| sign.at)
    }

    /// The sign keeps its place while it stays free and moves only when it is taken, by the usual
    /// order, never back to a better place that has become free.
    #[test]
    fn a_north_south_pairs_sign_moves_only_when_its_place_is_taken() {
        let (above, east, west) = (
            [20.0, 20.0 - SIGN_ABOVE],
            [20.0 + SIGN_BESIDE, 24.0],
            [20.0 - SIGN_BESIDE, 24.0],
        );
        let far = [100.0, 100.0];
        let first = |fx: &mut Lively, others| loop {
            if let Some(at) = sign_frame(fx, others) {
                break at;
            }
        };
        // Above; an outsider arrives next to it: east; he leaves: still east.
        let mut fx = Lively::default();
        assert_eq!(first(&mut fx, [far, far]), above);
        assert_eq!(sign_frame(&mut fx, [[12.0, 12.0], far]), Some(east));
        for _ in 0..5 {
            assert_eq!(sign_frame(&mut fx, [far, far]), Some(east));
        }
        // East; a dwarf arrives beside it on the east: the usual order, above first.
        assert_eq!(sign_frame(&mut fx, [[36.0, 20.0], far]), Some(above));
        // East with the north cell taken; a dwarf arrives beside it on the east: west.
        let mut fx = Lively::default();
        assert_eq!(first(&mut fx, [[20.0, 12.0], far]), east);
        assert_eq!(
            sign_frame(&mut fx, [[20.0, 12.0], [36.0, 20.0]]),
            Some(west)
        );
        // Nothing around changes: the place is the same frame after frame.
        for _ in 0..30 {
            assert_eq!(
                sign_frame(&mut fx, [[20.0, 12.0], [36.0, 20.0]]),
                Some(west)
            );
        }
    }

    /// The place is the chat's, not one sign's: a sign forced east expires, the outsider leaves,
    /// and the chat's next sign starts east.
    #[test]
    fn a_north_south_chats_next_sign_starts_where_the_last_one_was() {
        let far = [100.0, 100.0];
        let mut fx = Lively::default();
        let east = [20.0 + SIGN_BESIDE, 24.0];
        let mut others = [[12.0, 12.0], far];
        let mut signs = 0;
        let mut seen = 0;
        for _ in 0..4000 {
            let now = sign_frame(&mut fx, others);
            let n = fx.counts().0[2];
            if n > seen {
                // A new sign: the outsider has left since the first.
                signs += 1;
                others = [far, far];
            }
            seen = n;
            if let Some(at) = now {
                assert_eq!(at, east, "sign {signs}");
            }
            if signs == 2 && now.is_some() {
                return;
            }
        }
        panic!("no second sign: {signs}");
    }

    /// The notch is a last resort: the sign leaves it for the first free roomy place, then keeps
    /// that one.
    #[test]
    fn a_north_south_pairs_sign_leaves_the_notch_for_a_roomy_place() {
        let far = [100.0, 100.0];
        // One outsider takes above and west, the other east: nothing roomy is free.
        let (a, b) = ([12.0, 16.0], [28.0, 20.0]);
        let mut fx = Lively::default();
        let notch = loop {
            if let Some(at) = sign_frame(&mut fx, [a, b]) {
                break at;
            }
        };
        assert!(
            notch[0] > 20.0 && notch[0] < 20.0 + SIGN_BESIDE,
            "{notch:?}"
        );
        assert_eq!(sign_frame(&mut fx, [a, b]), Some(notch));
        // The east one leaves: east is free, the sign goes there.
        let east = [20.0 + SIGN_BESIDE, 24.0];
        assert_eq!(sign_frame(&mut fx, [a, far]), Some(east));
        // Then above frees up too: the sign stays east.
        for _ in 0..5 {
            assert_eq!(sign_frame(&mut fx, [far, far]), Some(east));
        }
    }

    /// Once the chat has ended a north–south pair's sign fades where it last was, however the
    /// dwarves move: here the north one's cell is taken so it is east, then the southern one
    /// walks east (his end cell takes the east place) and the chat is over.
    #[test]
    fn a_north_south_pairs_sign_stays_put_while_it_fades() {
        let mut fx = Lively::default();
        let [a, b] = chat([20.0, 20.0], [20.0, 28.0], [0.0, 1.0], [0.0, -1.0]);
        let now = [a, b, standing([20.0, 12.0])];
        let live = loop {
            fx.frame(&now, DT);
            if let Some(sign) = fx.bits().next() {
                break sign;
            }
        };
        assert_eq!(live.at, [20.0 + SIGN_BESIDE, 24.0]);
        let (mut a, mut b) = (standing([20.0, 20.0]), standing([20.0, 28.0]));
        (b.from, b.to, b.progress) = ([20.0, 28.0], [28.0, 28.0], Some(0.5));
        a.partner = 1;
        let now = [a, b, standing([20.0, 12.0])];
        for _ in 0..8 {
            fx.frame(&now, DT);
            let sign = fx.bits().next().unwrap();
            assert_eq!((sign.at, sign.scale), (live.at, live.scale));
        }
    }

    /// A north–south pair at `north` (cell centre) and 8 units south of it, on a map 5 cells wide
    /// and 5 tall, nobody else about: the first sign's place.
    fn sign_on_small_map(north: [f32; 2]) -> [f32; 2] {
        let mut fx = Lively::default();
        fx.set_map_size([5, 5]);
        let now = chat(north, add(north, [0.0, CELL]), [0.0, 1.0], [0.0, -1.0]);
        loop {
            fx.frame(&now, DT);
            if let Some(sign) = fx.bits().next() {
                return sign.at;
            }
        }
    }

    /// A north–south pair, the northern one in the cell centred on `north`, nobody else about, the
    /// view `view`: the first
    /// sign's place.
    fn sign_in_view(north: [f32; 2], view: ([f32; 2], [f32; 2])) -> [f32; 2] {
        let mut fx = Lively::default();
        fx.set_view(view.0, view.1);
        let now = chat(north, add(north, [0.0, CELL]), [0.0, 1.0], [0.0, -1.0]);
        loop {
            fx.frame(&now, DT);
            if let Some(sign) = fx.bits().next() {
                return sign.at;
            }
        }
    }

    /// A place where the sign would be cut by the view's edge counts as taken, like one off the
    /// map: with the northern one in the top visible row there is no room above, so the sign goes
    /// east; in the top-right corner, west; a view holding it all changes nothing.
    #[test]
    fn a_north_south_pairs_sign_stays_in_the_view() {
        let (c, top) = (CELL / 2.0, 3.5 * CELL);
        let view = ([0.0, 3.0 * CELL], [10.0 * CELL, 20.0 * CELL]);
        let at = sign_in_view([5.5 * CELL, top], view);
        assert_eq!(at, [5.5 * CELL + SIGN_BESIDE, top + c]);
        let at = sign_in_view([9.5 * CELL, top], view);
        assert_eq!(at, [9.5 * CELL - SIGN_BESIDE, top + c]);
        let all = ([-1e4; 2], [1e4; 2]);
        let at = sign_in_view([5.5 * CELL, top], all);
        assert_eq!(at, [5.5 * CELL, top - SIGN_ABOVE]);
    }

    /// A place outside the map counts as taken, like a cell holding a dwarf: on the first row
    /// there is no room above, so the sign goes east; in the north-east corner, west.
    #[test]
    fn a_north_south_pairs_sign_stays_on_the_map() {
        let (c, last) = (CELL / 2.0, 4.5 * CELL);
        // Row 0, column 2: above is off the map, east is free.
        let at = sign_on_small_map([2.5 * CELL, c]);
        assert_eq!(at, [2.5 * CELL + SIGN_BESIDE, c + CELL / 2.0]);
        // Row 0, last column: above and east are off the map, west is free.
        let at = sign_on_small_map([last, c]);
        assert_eq!(at, [last - SIGN_BESIDE, c + CELL / 2.0]);
        // Row 1: there is room above.
        let at = sign_on_small_map([2.5 * CELL, 1.5 * CELL]);
        assert_eq!(at, [2.5 * CELL, 1.5 * CELL - SIGN_ABOVE]);
        // A one-column map, pair on its first row: no side, so the notch.
        let mut fx = Lively::default();
        fx.set_map_size([1, 5]);
        let now = chat([c, c], [c, c + CELL], [0.0, 1.0], [0.0, -1.0]);
        let sign = loop {
            fx.frame(&now, DT);
            if let Some(sign) = fx.bits().next() {
                break sign;
            }
        };
        assert_eq!(sign.scale, SIGN_SIZE);
    }

    /// Chatting with one north or south of him, he stretches towards him (no slant): the pair
    /// does not look like two idle dwarves.
    #[test]
    fn a_north_south_chat_stretches_towards_the_other() {
        let mut fx = Lively::default();
        let mut now = standing([4.0, 4.0]);
        now.look = Some([0.0, 1.0]);
        let mut pose = fx.pose_after(&now, 0.0);
        for _ in 0..60 {
            pose = fx.pose_after(&now, DT);
        }
        assert_eq!(pose.skew, 0.0);
        assert!(pose.scale[1] > 1.0 + 0.9 * LEAN_STRETCH, "{pose:?}");
        assert!(pose.glyph[1] > 4.0 + 0.9 * LEAN_SHIFT, "{pose:?}");
    }

    /// Below the shown level a dwarf is drawn smaller, still centred in his cell, with no glow:
    /// 80 % one level down, 65 % two or more; on the level, full size and glow.
    #[test]
    fn dwarves_below_the_level_are_smaller_and_do_not_glow() {
        for (below, size, glow) in [(0, 1.0, 1.0), (1, 0.8, 0.0), (2, 0.65, 0.0), (6, 0.65, 0.0)] {
            let mut fx = Lively::default();
            let mut now = standing([4.0, 4.0]);
            now.below = [below; 2];
            let pose = fx.pose_after(&now, DT);
            assert_eq!(pose.glyph, [4.0, 4.0], "{below}");
            assert_eq!((pose.scale, pose.glow), ([size; 2], glow), "{below}");
        }
        // Walking down a ramp, seen in both cells: the size and the glow go with his colours.
        let mut fx = Lively::default();
        let mut now = walking(0.5);
        now.below = [0, 1];
        let pose = fx.pose_after(&now, DT);
        assert!(pose.glow > 0.0 && pose.glow < 1.0, "{pose:?}");
        assert!((pose.glow - (1.0 - pose.mix)).abs() < 1e-5, "{pose:?}");
    }

    /// The chat signs and dig sparks and dust of a dwarf below the level are as small and as dim
    /// as he is (`slice::dwarf_share`, the plain map's rule); a pair's sign, as its owner (dwarf 1).
    #[test]
    fn a_lower_dwarfs_signs_and_sparks_follow_him() {
        let dim = |c: Rgb, below| c.map(|v| (v as f32 * slice::dwarf_share(below)).round() as u8);
        let mut fx = Lively::default();
        let mut now = chat([4.0, 4.0], [12.0, 4.0], [1.0, 0.0], [-1.0, 0.0]);
        now[1].below = [2, 2];
        fx.frame(&now, DT);
        while fx.bits().count() == 0 {
            fx.frame(&now, DT);
        }
        let sign = fx.bits().next().unwrap();
        assert_eq!(sign.scale, SIGN_SIZE * slice::DEPTH_SIZE[2]);
        assert_eq!(sign.color, dim(SIGN_COLOR, 2));
        assert_ne!(sign.color, SIGN_COLOR);

        let mut fx = Lively::default();
        let mut now = standing([4.0, 4.0]);
        now.below = [1, 1];
        fx.pose_after(&now, DT);
        fx.dig_hit(0, [4.0, 4.0], [12.0, 4.0], false, [140, 140, 150]);
        for b in fx.bits() {
            assert_eq!(b.scale, SPARK_SIZE * slice::DEPTH_SIZE[1]);
            assert!(b.color.iter().all(|&v| v < 255), "dimmed: {b:?}");
        }
    }

    /// A hit jolts the digger towards the block and sends a few sparks that fall and go; the
    /// breaking hit adds a dust puff. All gone within a second.
    #[test]
    fn dig_hits_spark_and_a_break_puffs() {
        let mut fx = Lively::default();
        fx.step(1, DT);
        fx.dig_hit(0, [4.0, 4.0], [12.0, 4.0], false, [140, 140, 150]);
        assert_eq!(fx.counts().0, [SPARKS_HIT, 0, 0, 0]);
        let pose = fx.pose(0, &standing([4.0, 4.0]), DT);
        assert!(
            pose.glyph[0] > 4.0 && pose.scale[1] < 1.0,
            "jolts: {pose:?}"
        );
        for b in fx.bits() {
            assert!(b.at[0] < 12.0, "from the struck side: {b:?}");
        }
        for _ in 0..6 {
            fx.step(1, DT);
        }
        for b in fx.bits() {
            let off = [b.at[0] - 4.0, b.at[1] - 4.0];
            assert!(length(off) > 0.4 * CELL, "they clear the digger: {b:?}");
        }
        fx.dig_hit(0, [4.0, 4.0], [12.0, 4.0], true, [140, 140, 150]);
        assert_eq!(fx.counts().0, [SPARKS_HIT + SPARKS_BREAK, DUST, 0, 0]);
        // The dust shows only as the cell's flash fades.
        let dust = |fx: &mut Lively| fx.bits().filter(|b| b.ch == '░').count();
        assert_eq!(dust(&mut fx), 0);
        for _ in 0..(DUST_DELAY / DT) as usize + 1 {
            fx.pose_after(&standing([4.0, 4.0]), DT);
        }
        assert_eq!(dust(&mut fx), DUST);
        let mut pose = pose;
        for _ in 0..60 {
            pose = fx.pose_after(&standing([4.0, 4.0]), DT);
        }
        assert_eq!(fx.bits().count(), 0);
        assert!(still(pose, [4.0, 4.0]), "{pose:?}");
    }

    /// A found cavern shows in a wave from the breach: at first all hidden but the breach, the
    /// nearer cells first, all shown within WAVE_TIME and the flash over soon after.
    #[test]
    fn a_found_cavern_shows_in_a_wave() {
        let mut fx = Lively::default();
        let cells: Vec<[i32; 2]> = (0..30).map(|x| [x, 5]).collect();
        fx.reveal([0, 5], &cells);
        fx.step(0, DT / 10.0);
        let hidden = |fx: &Lively| {
            (fx.covers())
                .filter(|(_, c)| *c == Cover::Hidden)
                .map(|(c, _)| c[0])
                .collect::<Vec<_>>()
        };
        assert_eq!(hidden(&fx), (1..30).collect::<Vec<_>>());
        for _ in 0..(WAVE_TIME / 2.0 / DT) as usize {
            fx.step(0, DT);
        }
        let half = hidden(&fx);
        assert!(half.len() > 5 && half.len() < 25 && half[0] > 5, "{half:?}");
        for _ in 0..((WAVE_TIME / 2.0 + WAVE_FLASH) / DT) as usize + 2 {
            fx.step(0, DT);
        }
        assert_eq!(fx.covers().count(), 0);
    }

    /// Leaving the shown level (a climb up past it), he fades out and shrinks a little.
    #[test]
    fn leaving_the_level_fades_out() {
        let mut fx = Lively::default();
        fx.step(1, DT);
        let mut now = walking(0.25);
        now.seen = [true, false];
        let a = fx.pose(0, &now, DT);
        now.progress = Some(0.75);
        let b = fx.pose(0, &now, DT);
        assert!(a.alpha > b.alpha && b.alpha > 0.0 && b.scale[1] < a.scale[1]);
        assert_eq!(
            (a.mix, b.mix),
            (0.0, 0.0),
            "his colours stay those of the shown cell"
        );
    }

    /// 50 dwarves walking and chatting, with sparks flying, a frame of the effects' state (not
    /// their drawing): `cargo test --release -p terrier-gd lively_timing -- --ignored --nocapture`.
    #[test]
    #[ignore = "timing, run on demand"]
    fn lively_timing() {
        let mut fx = Lively::default();
        let frames = 2000;
        let start = std::time::Instant::now();
        for f in 0..frames {
            fx.step(50, DT);
            for i in 0..50 {
                let mut now = walking(((f + i) % 48) as f32 / 48.0);
                now.side = [0.0, (i % 3) as f32];
                now.look = (i % 5 == 0).then_some([0.0, 1.0]);
                std::hint::black_box(fx.pose(i, &now, DT));
            }
            if f % 6 == 0 {
                fx.dig_hit(
                    f % 50,
                    [4.0, 4.0],
                    [12.0, 4.0],
                    f % 36 == 0,
                    [140, 140, 150],
                );
            }
            std::hint::black_box(fx.bits().count());
        }
        println!(
            "{:?} per frame (50 dwarves, {} signs up at the end)",
            start.elapsed() / frames as u32,
            fx.bits().count()
        );
    }

    impl Lively {
        /// One frame for a lone dwarf 0.
        fn pose_after(&mut self, now: &DwarfNow, dt: f32) -> Pose {
            self.step(1, dt);
            self.pose(0, now, dt)
        }

        /// One frame for dwarves 0, 1, … posed in order.
        fn frame<const N: usize>(&mut self, now: &[DwarfNow; N], dt: f32) -> [Pose; N] {
            self.step(N, dt);
            std::array::from_fn(|i| self.pose(i, &now[i], dt))
        }
    }
}
