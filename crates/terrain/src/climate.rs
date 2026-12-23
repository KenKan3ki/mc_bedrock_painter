//! Biomes from a climate, the way Minecraft picks them: two smooth maps over the land, one
//! for temperature and one for wetness, and each mix of the two gives a biome. Hot and dry
//! is desert or badlands, hot and wet jungle, mild and wet forest or swamp, cold taiga or
//! snowy plains. High ground is colder, so mountains get snowy slopes and peaks.
//!
//! Each biome also says how to paint the ground and what grows there, so one pass paints
//! biomes, ground types, trees and plants that belong together.

use crate::landscape::patches;
use crate::paint::Feature;

/// How the climate is laid out over a map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climate {
    /// Picks the pattern: another number gives other places the same kinds of climate.
    pub seed: u32,
    /// 0 (cold everywhere) to 1 (hot everywhere); 0.5 is a mix, mostly mild.
    pub temperature: f32,
    /// 0 (dry everywhere) to 1 (wet everywhere).
    pub wetness: f32,
    /// How big each climate area is, 0 (small, a few hundred blocks) to 1 (huge, a few
    /// thousand).
    pub size: f32,
    /// How much colder high ground is, 0 (not at all) to 1 (snow well below the peaks).
    pub cooling: f32,
}

impl Default for Climate {
    fn default() -> Self {
        Climate {
            seed: 1,
            temperature: 0.5,
            wetness: 0.5,
            size: 0.5,
            cooling: 0.5,
        }
    }
}

/// What a biome paints: its name in [`crate::paint::BIOMES`], the ground, and what grows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipe {
    pub biome: &'static str,
    /// The ground type by name in [`crate::paint::TERRAINS`], or `None` for the export's
    /// own (grass, and stone and snow up high).
    pub ground: Option<&'static str>,
    /// A second ground type in patches, and how much of the ground it covers, 0 to 1.
    pub patches: Option<(&'static str, f32)>,
    /// Up to two kinds of tree and their density, 0 to 255.
    pub trees: [(Feature, u8); 2],
    /// Grass and flowers, 0 to 255.
    pub plants: u8,
}

const fn r(
    biome: &'static str,
    ground: Option<&'static str>,
    patches: Option<(&'static str, f32)>,
    trees: [(Feature, u8); 2],
    plants: u8,
) -> Recipe {
    Recipe {
        biome,
        ground,
        patches,
        trees,
        plants,
    }
}

const NONE: (Feature, u8) = (Feature::Oak, 0);

pub const SNOWY_PLAINS: Recipe = r(
    "Snowy plains",
    Some("Snow"),
    None,
    [(Feature::Spruce, 6), NONE],
    0,
);
pub const SNOWY_TAIGA: Recipe = r(
    "Snowy taiga",
    Some("Snow"),
    None,
    [(Feature::Spruce, 150), NONE],
    0,
);
pub const ICE_SPIKES: Recipe = r(
    "Ice spikes",
    Some("Snow"),
    Some(("Packed ice", 0.35)),
    [NONE, NONE],
    0,
);
pub const FROZEN_PEAKS: Recipe = r(
    "Frozen peaks",
    Some("Snow"),
    Some(("Packed ice", 0.3)),
    [NONE, NONE],
    0,
);
pub const JAGGED_PEAKS: Recipe = r(
    "Jagged peaks",
    Some("Snow"),
    Some(("Stone", 0.35)),
    [NONE, NONE],
    0,
);
pub const STONY_PEAKS: Recipe = r(
    "Stony peaks",
    Some("Stone"),
    Some(("Andesite", 0.3)),
    [NONE, NONE],
    0,
);
pub const SNOWY_SLOPES: Recipe = r(
    "Snowy slopes",
    Some("Snow"),
    None,
    [(Feature::Spruce, 12), NONE],
    0,
);
pub const GROVE: Recipe = r(
    "Grove",
    Some("Snow"),
    None,
    [(Feature::Spruce, 110), NONE],
    0,
);
pub const TAIGA: Recipe = r(
    "Taiga",
    None,
    Some(("Podzol", 0.3)),
    [(Feature::Spruce, 170), NONE],
    60,
);
pub const OLD_TAIGA: Recipe = r(
    "Old growth spruce taiga",
    Some("Podzol"),
    Some(("Coarse dirt", 0.25)),
    [(Feature::Spruce, 220), NONE],
    40,
);
pub const WINDSWEPT: Recipe = r(
    "Windswept hills",
    None,
    Some(("Gravel", 0.25)),
    [(Feature::Spruce, 20), (Feature::Oak, 10)],
    40,
);
pub const MEADOW: Recipe = r("Meadow", None, None, [(Feature::Birch, 6), NONE], 200);
pub const PLAINS: Recipe = r("Plains", None, None, [(Feature::Oak, 8), NONE], 140);
pub const FLOWER_FOREST: Recipe = r(
    "Flower forest",
    None,
    None,
    [(Feature::Oak, 70), (Feature::Birch, 40)],
    230,
);
pub const FOREST: Recipe = r(
    "Forest",
    None,
    None,
    [(Feature::Oak, 150), (Feature::Birch, 60)],
    90,
);
pub const BIRCH_FOREST: Recipe = r(
    "Birch forest",
    None,
    None,
    [(Feature::Birch, 180), NONE],
    90,
);
pub const DARK_FOREST: Recipe = r(
    "Dark forest",
    None,
    Some(("Podzol", 0.15)),
    [(Feature::DarkOak, 230), (Feature::Oak, 30)],
    40,
);
pub const CHERRY: Recipe = r(
    "Cherry grove",
    None,
    None,
    [(Feature::Cherry, 110), NONE],
    200,
);
pub const SWAMP: Recipe = r(
    "Swamp",
    None,
    Some(("Mud", 0.3)),
    [(Feature::Oak, 90), NONE],
    60,
);
pub const MANGROVE: Recipe = r(
    "Mangrove swamp",
    Some("Mud"),
    None,
    [(Feature::Oak, 120), NONE],
    30,
);
pub const SAVANNA: Recipe = r(
    "Savanna",
    None,
    Some(("Coarse dirt", 0.15)),
    [(Feature::Acacia, 30), (Feature::Oak, 6)],
    150,
);
pub const SAVANNA_PLATEAU: Recipe = r(
    "Savanna plateau",
    None,
    Some(("Coarse dirt", 0.25)),
    [(Feature::Acacia, 45), NONE],
    130,
);
pub const SPARSE_JUNGLE: Recipe = r(
    "Sparse jungle",
    None,
    None,
    [(Feature::Jungle, 70), (Feature::Oak, 30)],
    180,
);
pub const JUNGLE: Recipe = r(
    "Jungle",
    None,
    Some(("Podzol", 0.1)),
    [(Feature::Jungle, 230), (Feature::Oak, 40)],
    200,
);
pub const BAMBOO_JUNGLE: Recipe = r(
    "Bamboo jungle",
    None,
    Some(("Podzol", 0.3)),
    [(Feature::Jungle, 160), NONE],
    220,
);
pub const DESERT: Recipe = r("Desert", Some("Sand"), None, [NONE, NONE], 0);
pub const BADLANDS: Recipe = r(
    "Badlands",
    Some("Terracotta"),
    Some(("Red sand", 0.45)),
    [NONE, NONE],
    0,
);
pub const WOODED_BADLANDS: Recipe = r(
    "Wooded badlands",
    Some("Red sand"),
    Some(("Coarse dirt", 0.4)),
    [(Feature::Oak, 35), NONE],
    20,
);
pub const BEACH: Recipe = r("Beach", Some("Sand"), None, [NONE, NONE], 0);
pub const COLD_SHORE: Recipe = r(
    "Snowy plains",
    Some("Gravel"),
    Some(("Snow", 0.4)),
    [NONE, NONE],
    0,
);

/// Every biome the climate can pick, for lists and tests.
pub const ALL: [Recipe; 32] = [
    SNOWY_PLAINS,
    SNOWY_TAIGA,
    ICE_SPIKES,
    FROZEN_PEAKS,
    JAGGED_PEAKS,
    STONY_PEAKS,
    SNOWY_SLOPES,
    GROVE,
    TAIGA,
    OLD_TAIGA,
    WINDSWEPT,
    MEADOW,
    PLAINS,
    FLOWER_FOREST,
    FOREST,
    BIRCH_FOREST,
    DARK_FOREST,
    CHERRY,
    SWAMP,
    MANGROVE,
    SAVANNA,
    SAVANNA_PLATEAU,
    SPARSE_JUNGLE,
    JUNGLE,
    BAMBOO_JUNGLE,
    DESERT,
    BADLANDS,
    WOODED_BADLANDS,
    BEACH,
    COLD_SHORE,
    SNOWY_PLAINS,
    PLAINS,
];

/// One column as the climate sees it.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub x: i32,
    pub z: i32,
    /// The top block's y.
    pub y: i32,
    /// The most the ground changes to a neighbour, in blocks.
    pub slope: i32,
    pub sea_level: i32,
    /// Where snow starts on this map.
    pub snow_line: i32,
}

impl Climate {
    /// The size of a climate area, in blocks.
    fn scale(&self) -> f32 {
        300.0 * 10f32.powf(self.size.clamp(0.0, 1.0))
    }

    /// The temperature at a column before high ground cools it, about 0 to 1.
    pub fn heat(&self, x: i32, z: i32) -> f32 {
        let s = self.scale();
        let (fx, fz) = (x as f32, z as f32);
        // Big slow areas, with a little wobble so the edges between biomes wander.
        let n = patches(fx, fz, s, self.seed ^ 0x7e3)
            + 0.15 * patches(fx, fz, s / 8.0, self.seed ^ 0x7e4);
        (self.temperature.clamp(0.0, 1.0) + 0.6 * n).clamp(0.0, 1.0)
    }

    /// The wetness at a column, about 0 to 1.
    pub fn wet(&self, x: i32, z: i32) -> f32 {
        let s = self.scale() * 0.8;
        let (fx, fz) = (x as f32, z as f32);
        let n = patches(fx, fz, s, self.seed ^ 0x3e7)
            + 0.15 * patches(fx, fz, s / 8.0, self.seed ^ 0x3e8);
        (self.wetness.clamp(0.0, 1.0) + 0.6 * n).clamp(0.0, 1.0)
    }

    /// The biome and what to paint at a column.
    pub fn recipe(&self, s: Spot) -> Recipe {
        let heat = self.heat(s.x, s.z);
        let wet = self.wet(s.x, s.z);
        let range = (s.snow_line - s.sea_level).max(8) as f32;
        let up = ((s.y - s.sea_level) as f32 / range).max(0.0);
        // Up high it's colder: at the snow line, as much as the cooling says.
        let t = heat - self.cooling.clamp(0.0, 1.0) * 0.4 * up;
        let steep = s.slope >= 3;
        let (fx, fz) = (s.x as f32, s.z as f32);
        let pick = |salt: u32| patches(fx, fz, 140.0, self.seed ^ salt);

        // The shore: sand a few blocks up from the sea, gravel where it's cold.
        if s.y <= s.sea_level + 2 && s.slope <= 2 {
            return if t < 0.2 {
                COLD_SHORE
            } else if heat > 0.62 && wet > 0.7 {
                MANGROVE
            } else {
                BEACH
            };
        }
        // Mountain tops: peaks above the snow line, and steep high rock.
        if up >= 0.95 {
            return if t > 0.55 {
                STONY_PEAKS
            } else if steep {
                JAGGED_PEAKS
            } else {
                FROZEN_PEAKS
            };
        }
        if up >= 0.7 {
            return if t < 0.28 {
                if wet > 0.5 { GROVE } else { SNOWY_SLOPES }
            } else if t < 0.5 {
                if wet > 0.55 { OLD_TAIGA } else { WINDSWEPT }
            } else if steep {
                STONY_PEAKS
            } else if t < 0.66 {
                MEADOW
            } else {
                SAVANNA_PLATEAU
            };
        }
        if t < 0.18 {
            return if wet > 0.55 {
                SNOWY_TAIGA
            } else if pick(0x1ce) > 0.45 {
                ICE_SPIKES
            } else {
                SNOWY_PLAINS
            };
        }
        if t < 0.34 {
            return if up > 0.45 && wet < 0.45 {
                WINDSWEPT
            } else if wet > 0.65 {
                OLD_TAIGA
            } else {
                TAIGA
            };
        }
        if t < 0.66 {
            if up > 0.4 {
                return if pick(0xc4e) > 0.4 { CHERRY } else { MEADOW };
            }
            return if wet < 0.3 {
                if pick(0xf10) > 0.35 {
                    FLOWER_FOREST
                } else {
                    PLAINS
                }
            } else if wet < 0.55 {
                FOREST
            } else if wet < 0.72 {
                if pick(0xb12) > 0.0 {
                    BIRCH_FOREST
                } else {
                    DARK_FOREST
                }
            } else if s.y <= s.sea_level + 8 {
                SWAMP
            } else {
                DARK_FOREST
            };
        }
        if t < 0.82 {
            return if wet < 0.4 {
                if up > 0.3 { SAVANNA_PLATEAU } else { SAVANNA }
            } else if wet < 0.62 {
                SPARSE_JUNGLE
            } else if pick(0xba3) > 0.4 {
                BAMBOO_JUNGLE
            } else {
                JUNGLE
            };
        }
        if wet < 0.35 {
            DESERT
        } else if wet < 0.6 {
            if pick(0xbad) > 0.2 {
                WOODED_BADLANDS
            } else {
                BADLANDS
            }
        } else if pick(0xba4) > 0.4 {
            BAMBOO_JUNGLE
        } else {
            JUNGLE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::{BIOMES, TERRAINS};

    fn spot(x: i32, z: i32, y: i32) -> Spot {
        Spot {
            x,
            z,
            y,
            slope: 1,
            sea_level: 62,
            snow_line: 160,
        }
    }

    #[test]
    fn every_recipe_names_a_real_biome_and_ground() {
        for r in ALL {
            assert!(BIOMES.iter().any(|b| b.name == r.biome), "{}", r.biome);
            for g in r.ground.into_iter().chain(r.patches.map(|p| p.0)) {
                assert!(TERRAINS.iter().any(|t| t.name == g), "{g}");
            }
        }
    }

    #[test]
    fn hot_dry_is_desert_cold_is_snowy_and_mountains_are_colder() {
        let hot_dry = Climate {
            temperature: 1.0,
            wetness: 0.0,
            ..Climate::default()
        };
        let cold = Climate {
            temperature: 0.0,
            ..Climate::default()
        };
        let hot_wet = Climate {
            temperature: 1.0,
            wetness: 1.0,
            ..Climate::default()
        };
        let mut deserts = 0;
        let mut snowy = 0;
        let mut jungles = 0;
        for i in 0..200 {
            let (x, z) = (i * 37, i * 53);
            deserts += usize::from(hot_dry.recipe(spot(x, z, 80)).biome == "Desert");
            snowy += usize::from(cold.recipe(spot(x, z, 80)).ground == Some("Snow"));
            jungles += usize::from(hot_wet.recipe(spot(x, z, 80)).biome.contains("ungle"));
        }
        assert!(
            deserts > 150 && snowy > 150 && jungles > 150,
            "{deserts} {snowy} {jungles}"
        );
        // A mild climate keeps its peaks white.
        let mild = Climate::default();
        let peaks = (0..200)
            .filter(|&i| mild.recipe(spot(i * 37, i * 53, 165)).ground == Some("Snow"))
            .count();
        assert!(peaks > 120, "{peaks}");
    }

    #[test]
    fn a_mix_gives_many_biomes() {
        let c = Climate::default();
        let mut seen = std::collections::BTreeSet::new();
        for z in (-4000..4000).step_by(97) {
            for x in (-4000..4000).step_by(89) {
                seen.insert(c.recipe(spot(x, z, 75)).biome);
            }
        }
        assert!(seen.len() >= 10, "{seen:?}");
    }
}
