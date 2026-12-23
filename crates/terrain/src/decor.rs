//! Decorated caves, like the game's dripstone caves and lush caves.
//!
//! After a chunk's caves are carved, patches of the map (big blobs of 2D noise, so a cave
//! system changes as it runs from one patch into the next) dress the hollows under the
//! ground:
//!
//! - Dripstone caves: dripstone blocks on the floor and ceiling, pointed dripstone hanging
//!   down (stalactites) and standing up (stalagmites), tapering from base to tip.
//! - Lush caves: moss on the floor and ceiling, moss carpet, azalea bushes, cave vines with
//!   glow berries, the odd spore blossom, and clay under water.
//!
//! Only hollows under a column's own ground are dressed, never the open air above it, and
//! only stone-like blocks are replaced, so ores, structures and lakes stay as they are.

use bedrock::nbt::Tag;
use bedrock::world::{MAX_Y, MIN_Y};
use bedrock::{Block, Chunk, World};

use crate::caves::noise3;

/// The size of the patches, in blocks: about how wide one decorated area is.
const PATCH: f32 = 72.0;

/// Which decoration a column gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Dripstone,
    Lush,
}

/// The block ids decorated caves use, registered in one world.
#[derive(Clone, Debug)]
pub struct Ids {
    /// Blocks that may be turned into dripstone or moss.
    stone_like: Vec<u16>,
    water: u16,
    dripstone: u16,
    /// Pointed dripstone, hanging and standing, from the tip back to the base:
    /// tip, frustum, middle, base.
    hanging: [u16; 4],
    standing: [u16; 4],
    moss: u16,
    moss_carpet: u16,
    azalea: u16,
    flowering_azalea: u16,
    spore_blossom: u16,
    clay: u16,
    vines: u16,
    vines_berries_body: u16,
    vines_berries_head: u16,
}

impl Ids {
    pub fn register(world: &mut World) -> Ids {
        let mut id = |b: Block| world.id(&b);
        let pointed = |id: &mut dyn FnMut(Block) -> u16, hanging: bool| {
            ["tip", "frustum", "middle", "base"].map(|t| {
                id(Block::new("pointed_dripstone")
                    .with("dripstone_thickness", Tag::string(t))
                    .with("hanging", Tag::Byte(i8::from(hanging))))
            })
        };
        let hanging = pointed(&mut id, true);
        let standing = pointed(&mut id, false);
        let vine = |id: &mut dyn FnMut(Block) -> u16, name: &str| {
            id(Block::new(name).with("growing_age", Tag::Int(0)))
        };
        let vines = vine(&mut id, "cave_vines");
        let vines_berries_body = vine(&mut id, "cave_vines_body_with_berries");
        let vines_berries_head = vine(&mut id, "cave_vines_head_with_berries");
        let stone_like = [
            Block::new("stone"),
            Block::new("deepslate").with("pillar_axis", Tag::string("y")),
            Block::new("granite"),
            Block::new("diorite"),
            Block::new("andesite"),
            Block::new("tuff"),
            Block::new("dirt"),
            Block::new("gravel"),
        ]
        .into_iter()
        .map(&mut id)
        .collect();
        Ids {
            stone_like,
            water: id(bedrock::blocks::water()),
            dripstone: id(Block::new("dripstone_block")),
            hanging,
            standing,
            moss: id(Block::new("moss_block")),
            moss_carpet: id(Block::new("moss_carpet")),
            azalea: id(Block::new("azalea")),
            flowering_azalea: id(Block::new("flowering_azalea")),
            spore_blossom: id(Block::new("spore_blossom")),
            clay: id(Block::new("clay")),
            vines,
            vines_berries_body,
            vines_berries_head,
        }
    }

    fn stone_like(&self, b: u16) -> bool {
        self.stone_like.contains(&b)
    }

    /// Solid ground a decoration can stand on or hang from.
    fn solid(&self, b: u16) -> bool {
        self.stone_like(b) || b == self.dripstone || b == self.moss || b == self.clay
    }
}

/// How much of the map's caves each decoration covers, 0 to 100 (%).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shares {
    pub dripstone: u8,
    pub lush: u8,
}

/// The noise value above which a share of the map is covered. Measured on the noise below:
/// value noise bunches up near 0, so a straight line would give far too little.
fn threshold(share: u8) -> f32 {
    // Quantiles of `patch` from 0% to 100% in steps of 10%.
    const Q: [f32; 11] = [
        1.0, 0.30, 0.20, 0.13, 0.065, 0.005, -0.056, -0.12, -0.196, -0.30, -1.0,
    ];
    let s = (share.min(100) as f32) / 10.0;
    let i = (s.floor() as usize).min(9);
    let t = s - i as f32;
    Q[i] + (Q[i + 1] - Q[i]) * t
}

/// A smooth patch pattern, about -1 to 1.
fn patch(x: i32, z: i32, seed: u32) -> f32 {
    let (fx, fz) = (x as f32 / PATCH, z as f32 / PATCH);
    0.7 * noise3(fx, 0.5, fz, seed) + 0.3 * noise3(fx * 2.3, 1.5, fz * 2.3, seed ^ 0x5A)
}

impl Shares {
    pub fn any(&self) -> bool {
        self.dripstone > 0 || self.lush > 0
    }

    /// The decoration at a column, if any.
    pub fn kind_at(&self, x: i32, z: i32, seed: u32) -> Option<Kind> {
        if self.dripstone > 0 && patch(x, z, seed ^ 0xD819) > threshold(self.dripstone) {
            return Some(Kind::Dripstone);
        }
        if self.lush > 0 && patch(x, z, seed ^ 0x1D5) > threshold(self.lush) {
            return Some(Kind::Lush);
        }
        None
    }
}

fn unit(seed: u32, x: i32, y: i32, z: i32) -> f32 {
    let mut h = (seed as u64)
        ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (z as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// How many blocks each decoration put in one chunk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Decorated {
    pub dripstone: usize,
    pub lush: usize,
}

/// Dresses the caves of the chunk at (`cx`, `cz`), already built and carved. `top(x, z)`
/// gives a column's ground top by world x and z, `None` off the map.
pub fn decorate(
    shares: &Shares,
    seed: u32,
    ids: &Ids,
    chunk: &mut Chunk,
    (cx, cz): (i32, i32),
    top: impl Fn(i32, i32) -> Option<i32>,
) -> Decorated {
    let mut out = Decorated::default();
    for lz in 0..16usize {
        for lx in 0..16usize {
            let (x, z) = (cx * 16 + lx as i32, cz * 16 + lz as i32);
            let Some(kind) = shares.kind_at(x, z, seed) else {
                continue;
            };
            let Some(top) = top(x, z) else { continue };
            // From high to low, so a hanging line is drawn from its root.
            let mut y = (top - 2).min(MAX_Y - 1);
            while y > MIN_Y + 1 {
                let here = chunk.get(lx, y, lz);
                if here != 0 && here != ids.water {
                    y -= 1;
                    continue;
                }
                let above = chunk.get(lx, y + 1, lz);
                let below = chunk.get(lx, y - 1, lz);
                let r = |n: u32| unit(seed ^ n, x, y, z);
                match kind {
                    Kind::Dripstone if here == 0 => {
                        if ids.stone_like(above) && r(1) < 0.7 {
                            chunk.set(lx, y + 1, lz, ids.dripstone);
                            out.dripstone += 1;
                        }
                        if ids.stone_like(below) && r(2) < 0.7 {
                            chunk.set(lx, y - 1, lz, ids.dripstone);
                            out.dripstone += 1;
                        }
                        let above = chunk.get(lx, y + 1, lz);
                        let below = chunk.get(lx, y - 1, lz);
                        if ids.solid(above) && r(3) < 0.09 {
                            // A stalactite, 1 to 4 long, as far as the hollow goes.
                            let want = 1 + (r(4) * 4.0) as i32;
                            let len = run_down(chunk, lx, y, lz, want);
                            chunk.set(lx, y + 1, lz, ids.dripstone);
                            draw_spike(chunk, lx, y, lz, len, -1, &ids.hanging);
                            out.dripstone += len as usize;
                            y -= len;
                            continue;
                        }
                        if ids.solid(below) && r(5) < 0.06 {
                            let want = 1 + (r(6) * 3.0) as i32;
                            let len = run_up(chunk, lx, y, lz, want);
                            chunk.set(lx, y - 1, lz, ids.dripstone);
                            draw_spike(chunk, lx, y, lz, len, 1, &ids.standing);
                            out.dripstone += len as usize;
                        }
                    }
                    Kind::Lush if here == ids.water => {
                        if ids.stone_like(below) && r(7) < 0.8 {
                            chunk.set(lx, y - 1, lz, ids.clay);
                            out.lush += 1;
                        }
                    }
                    Kind::Lush => {
                        if ids.stone_like(above) && r(8) < 0.55 {
                            chunk.set(lx, y + 1, lz, ids.moss);
                            out.lush += 1;
                        }
                        if ids.stone_like(below) && r(9) < 0.9 {
                            chunk.set(lx, y - 1, lz, ids.moss);
                            out.lush += 1;
                        }
                        let above = chunk.get(lx, y + 1, lz);
                        let below = chunk.get(lx, y - 1, lz);
                        if ids.solid(above) {
                            if r(10) < 0.012 {
                                chunk.set(lx, y, lz, ids.spore_blossom);
                                out.lush += 1;
                                y -= 1;
                                continue;
                            }
                            if r(11) < 0.13 {
                                // Cave vines, 1 to 5 long; a third carry glow berries.
                                let want = 1 + (r(12) * 5.0) as i32;
                                let len = run_down(chunk, lx, y, lz, want);
                                let berries = r(13) < 0.35;
                                for i in 0..len {
                                    let last = i == len - 1;
                                    let b = match (berries, last) {
                                        (true, true) => ids.vines_berries_head,
                                        (true, false) => ids.vines_berries_body,
                                        _ => ids.vines,
                                    };
                                    chunk.set(lx, y - i, lz, b);
                                }
                                out.lush += len as usize;
                                y -= len;
                                continue;
                            }
                        }
                        if below == ids.moss && chunk.get(lx, y, lz) == 0 {
                            let p = r(14);
                            let plant = if p < 0.03 {
                                Some(ids.azalea)
                            } else if p < 0.045 {
                                Some(ids.flowering_azalea)
                            } else if p < 0.3 {
                                Some(ids.moss_carpet)
                            } else {
                                None
                            };
                            if let Some(b) = plant {
                                chunk.set(lx, y, lz, b);
                                out.lush += 1;
                            }
                        }
                    }
                    _ => {}
                }
                y -= 1;
            }
        }
    }
    out
}

/// How many of up to `want` air blocks run down from `y` (y included), leaving one
/// block of air under the end, so a stalactite never touches the floor.
fn run_down(chunk: &Chunk, x: usize, y: i32, z: usize, want: i32) -> i32 {
    let mut n = 0;
    while n < want
        && y - n - 1 > MIN_Y
        && chunk.get(x, y - n, z) == 0
        && chunk.get(x, y - n - 1, z) == 0
    {
        n += 1;
    }
    n.max(1)
}

fn run_up(chunk: &Chunk, x: usize, y: i32, z: usize, want: i32) -> i32 {
    let mut n = 0;
    while n < want
        && y + n + 1 < MAX_Y
        && chunk.get(x, y + n, z) == 0
        && chunk.get(x, y + n + 1, z) == 0
    {
        n += 1;
    }
    n.max(1)
}

/// Draws pointed dripstone `len` long from `y` in direction `dir` (-1 down, 1 up), base
/// first and tip last.
fn draw_spike(chunk: &mut Chunk, x: usize, y: i32, z: usize, len: i32, dir: i32, ids: &[u16; 4]) {
    for i in 0..len {
        let from_tip = len - 1 - i;
        let b = match (from_tip, len) {
            (0, _) => ids[0],
            (1, _) => ids[1],
            (_, _) if i == 0 => ids[3],
            _ => ids[2],
        };
        chunk.set(x, y + i * dir, z, b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chunk of stone up to y 100 (stone id from `world`) with a room carved from y 20 to
    /// 29, plus water in the room's lowest block in one corner.
    fn room(world: &mut World) -> (Chunk, u16) {
        let stone = world.id(&Block::new("stone"));
        let water = world.id(&bedrock::blocks::water());
        let mut c = Chunk::new();
        for z in 0..16 {
            for x in 0..16 {
                c.fill_column(x, z, MIN_Y + 1, 100, stone);
                for y in 20..30 {
                    c.set(x, y, z, 0);
                }
            }
        }
        for z in 0..4 {
            for x in 0..4 {
                c.set(x, 20, z, water);
            }
        }
        (c, stone)
    }

    fn count(c: &Chunk, ids: &[u16]) -> usize {
        let mut n = 0;
        for z in 0..16 {
            for x in 0..16 {
                for y in 0..110 {
                    n += usize::from(ids.contains(&c.get(x, y, z)));
                }
            }
        }
        n
    }

    #[test]
    fn dripstone_caves_get_dripstone_and_spikes_that_taper() {
        let mut world = World::new("t");
        let ids = Ids::register(&mut world);
        let (mut c, _) = room(&mut world);
        let all = Shares {
            dripstone: 100,
            lush: 0,
        };
        let done = decorate(&all, 3, &ids, &mut c, (0, 0), |_, _| Some(100));
        assert!(done.dripstone > 200, "{done:?}");
        assert!(count(&c, &[ids.dripstone]) > 200);
        let tips = count(&c, &[ids.hanging[0]]) + count(&c, &[ids.standing[0]]);
        assert!(tips > 5, "spikes end in tips: {tips}");
        // Every hanging spike's lowest block is a tip, and nothing touches the floor.
        for z in 0..16 {
            for x in 0..16 {
                for y in 21..30 {
                    let b = c.get(x, y, z);
                    if ids.hanging.contains(&b) && !ids.hanging.contains(&c.get(x, y - 1, z)) {
                        assert_eq!(b, ids.hanging[0]);
                        assert_eq!(c.get(x, y - 1, z), 0, "a gap under each stalactite");
                    }
                }
            }
        }
        assert_eq!(count(&c, &[ids.moss]), 0);
    }

    #[test]
    fn lush_caves_get_moss_vines_and_clay_under_water() {
        let mut world = World::new("t");
        let ids = Ids::register(&mut world);
        let (mut c, _) = room(&mut world);
        let all = Shares {
            dripstone: 0,
            lush: 100,
        };
        let done = decorate(&all, 3, &ids, &mut c, (0, 0), |_, _| Some(100));
        assert!(done.lush > 200, "{done:?}");
        assert!(count(&c, &[ids.moss]) > 150);
        assert!(
            count(
                &c,
                &[ids.vines, ids.vines_berries_body, ids.vines_berries_head]
            ) > 5
        );
        assert!(count(&c, &[ids.clay]) > 5, "clay under the water");
        assert!(count(&c, &[ids.moss_carpet, ids.azalea, ids.flowering_azalea]) > 10);
        assert_eq!(count(&c, &[ids.dripstone]), 0);
    }

    #[test]
    fn nothing_is_decorated_with_no_share() {
        let mut world = World::new("t");
        let ids = Ids::register(&mut world);
        let (mut c, _) = room(&mut world);
        let none = Shares {
            dripstone: 0,
            lush: 0,
        };
        assert_eq!(
            decorate(&none, 3, &ids, &mut c, (0, 0), |_, _| Some(100)),
            Decorated::default()
        );
    }

    #[test]
    fn shares_cover_about_that_much_of_the_map() {
        // Measure the patch pattern's quantiles, so `threshold` matches it.
        let mut v: Vec<f32> = Vec::new();
        for z in (-3000..3000).step_by(13) {
            for x in (-3000..3000).step_by(13) {
                v.push(patch(x, z, 7));
            }
        }
        v.sort_by(f32::total_cmp);
        let q: Vec<f32> = (1..10).map(|i| v[v.len() * (10 - i) / 10]).collect();
        eprintln!("quantiles from 10% to 90% covered: {q:?}");
        for share in [10u8, 25, 50] {
            let t = threshold(share);
            let covered = v.iter().filter(|&&n| n > t).count() as f32 / v.len() as f32;
            assert!(
                (covered - share as f32 / 100.0).abs() < 0.06,
                "{share}% gives {covered}"
            );
        }
    }
}
