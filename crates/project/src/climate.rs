//! Painting a whole map's biomes from a climate (see [`terrain::climate`]): each land
//! column gets the biome its temperature and wetness pick, and with it the biome's ground,
//! trees and plants.

use terrain::climate::{Climate, Recipe, Spot};
use terrain::landscape::patches;
use terrain::paint::{BIOMES, Feature, TERRAINS};

use crate::paint::{BIOME_LAYER, LAKE_LAYER, TERRAIN_LAYER};
use crate::{LayerId, Project, Result};

/// A biome's layer value by name, 0 when it isn't in the list.
fn biome_value(name: &str) -> u8 {
    BIOMES
        .iter()
        .position(|b| b.name == name)
        .map_or(0, |i| i as u8 + 1)
}

/// A built-in ground type's layer value by name.
fn ground_value(name: &str) -> u8 {
    TERRAINS
        .iter()
        .position(|t| t.name == name)
        .map_or(0, |i| i as u8 + 1)
}

/// The ground a recipe gives a column, as a layer value (0 for the export's own).
fn ground_at(r: &Recipe, x: i32, z: i32, seed: u32, slope: i32) -> u8 {
    // Steep faces show their rock, except where the biome is all snow or sand.
    if slope >= 3 && !matches!(r.ground, Some("Snow") | Some("Sand")) {
        return match r.ground {
            Some("Terracotta") | Some("Red sand") => ground_value("Terracotta"),
            _ => ground_value("Stone"),
        };
    }
    if let Some((name, cover)) = r.patches {
        // `patches` is about -0.6 to 0.6; this covers about `cover` of the ground.
        if patches(x as f32, z as f32, 18.0, seed ^ 0x9a7) > 0.45 - 0.9 * cover {
            return ground_value(name);
        }
    }
    r.ground.map_or(0, ground_value)
}

/// The climate settings as a new map or the app keeps them.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Biomes {
    /// Paint biomes from the climate.
    pub on: bool,
    /// 0 cold to 1 hot.
    pub temperature: f32,
    /// 0 dry to 1 wet.
    pub wetness: f32,
    /// 0 small to 1 huge climate areas.
    pub size: f32,
    /// How much colder high ground is.
    pub cooling: f32,
    /// The climate's own pattern; 0 follows the map's seed.
    pub seed: u32,
}

impl Default for Biomes {
    fn default() -> Self {
        let c = Climate::default();
        Biomes {
            on: false,
            temperature: c.temperature,
            wetness: c.wetness,
            size: c.size,
            cooling: c.cooling,
            seed: 0,
        }
    }
}

impl Biomes {
    /// The climate, with `map_seed` for the pattern when the settings name none.
    pub fn climate(&self, map_seed: u32) -> Climate {
        Climate {
            seed: if self.seed == 0 { map_seed } else { self.seed },
            temperature: self.temperature,
            wetness: self.wetness,
            size: self.size,
            cooling: self.cooling,
        }
    }
}

/// Biome colours for a small picture of land not made yet: `heights` and `water` as
/// [`terrain::landscape::Landscape::preview_with_water`] gives them, `pw` × `pl` cells over
/// a `width` × `length` block map centred on 0, 0. RGBA, see-through over water.
#[allow(clippy::too_many_arguments)]
pub fn preview_colours(
    climate: &Climate,
    (width, length): (usize, usize),
    (pw, pl): (usize, usize),
    heights: &[f32],
    water: &[f32],
    sea_level: i32,
    snow_line: i32,
) -> Vec<u8> {
    let (sx, sz) = (width as f32 / pw as f32, length as f32 / pl as f32);
    let y_at = |i: usize| heights[i].round() as i32;
    let mut rgba = vec![0u8; pw * pl * 4];
    for i in 0..pw * pl {
        let y = y_at(i);
        let lake = water.get(i).copied().unwrap_or(f32::NAN);
        if y < sea_level || (!lake.is_nan() && (y as f32) < lake) {
            continue;
        }
        let (px, pz) = (i % pw, i / pw);
        let mut diff = 0;
        if px + 1 < pw {
            diff = diff.max((y_at(i + 1) - y).abs());
        }
        if pz + 1 < pl {
            diff = diff.max((y_at(i + pw) - y).abs());
        }
        let r = climate.recipe(Spot {
            x: (px as f32 * sx) as i32 - width as i32 / 2,
            z: (pz as f32 * sz) as i32 - length as i32 / 2,
            y,
            slope: (diff as f32 / sx.max(1.0)).round() as i32,
            sea_level,
            snow_line,
        });
        let c = BIOMES
            .iter()
            .find(|b| b.name == r.biome)
            .map_or([128, 128, 128], |b| b.colour);
        rgba[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
    rgba
}

impl Project {
    /// The climate's columns over the map, row by row: `step` blocks apart, each with its
    /// recipe, or `None` for water and void. Gives the width and depth in samples too.
    fn climate_columns(
        &mut self,
        climate: &Climate,
        step: usize,
        mut each: impl FnMut(&mut Self, i32, i32, Option<(Recipe, i32)>) -> Result<()>,
    ) -> Result<()> {
        let area = self.export_area()?;
        let sea = self.settings.sea_level;
        let snow = self.snow_line();
        let lake = self.layer_id(LAKE_LAYER);
        let step = step.max(1);
        let (x0, w) = (area.x0, area.width as i32);
        // Heights of a row, one past each end; with `step` 1 each row is read once.
        let row = |p: &mut Self, z: i32| -> Result<Vec<Option<i32>>> {
            (x0 - 1..=x0 + w)
                .map(|x| {
                    Ok(p.height(x, z)?
                        .map(|h| terrain::generate::to_block(terrain::generate::to_steps(h))))
                })
                .collect()
        };
        let mut rows: Option<[Vec<Option<i32>>; 3]> = None;
        for z in (area.z0..area.z0 + area.height as i32).step_by(step) {
            let [above, here, below] = match rows.take() {
                Some([_, here, below]) if step == 1 => [here, below, row(self, z + 1)?],
                _ => [row(self, z - 1)?, row(self, z)?, row(self, z + 1)?],
            };
            // First the columns' heights and slopes, then their biomes all at once.
            let mut spots = Vec::with_capacity(area.width / step + 1);
            for x in (x0..x0 + w).step_by(step) {
                let i = (x - x0 + 1) as usize;
                let Some(y) = here[i] else {
                    spots.push((x, None));
                    continue;
                };
                let lake_level = match lake {
                    Some(id) => i32::from(self.layer(x, z, id)?),
                    None => 0,
                };
                let water = sea.max(if lake_level > 0 {
                    terrain::generate::LAKE_BASE + lake_level
                } else {
                    i32::MIN
                });
                if y < water {
                    spots.push((x, None));
                    continue;
                }
                let slope = [here[i - 1], here[i + 1], above[i], below[i]]
                    .into_iter()
                    .flatten()
                    .map(|n| (n - y).abs())
                    .max()
                    .unwrap_or(0);
                spots.push((
                    x,
                    Some(Spot {
                        x,
                        z,
                        y,
                        slope,
                        sea_level: sea,
                        snow_line: snow,
                    }),
                ));
            }
            use rayon::prelude::*;
            let found: Vec<_> = spots
                .par_iter()
                .map(|(x, spot)| (*x, spot.map(|s| (climate.recipe(s), s.slope))))
                .collect();
            for (x, f) in found {
                each(self, x, z, f)?;
            }
            rows = Some([above, here, below]);
        }
        Ok(())
    }

    /// Paints every land column's biome from `climate`, and with `ground_and_trees` its
    /// ground, trees and plants too (trees and plants of other kinds there are taken away;
    /// scattered objects, caves and the rest stay). One undo step. Returns the tiles changed.
    pub fn paint_climate(
        &mut self,
        climate: &Climate,
        ground_and_trees: bool,
    ) -> Result<Vec<(i32, i32)>> {
        self.begin_edit("Paint biomes from the climate");
        let biome = self.add_layer(BIOME_LAYER);
        let ground = ground_and_trees.then(|| self.add_layer(TERRAIN_LAYER));
        let mut tree_layers: Vec<(Feature, Option<LayerId>)> = Feature::ALL
            .into_iter()
            .filter(|f| f.is_tree() || *f == Feature::Plants)
            .map(|f| (f, self.layer_id(f.name())))
            .collect();
        let seed = climate.seed;
        let mut changed = std::collections::BTreeSet::new();
        let result = self.climate_columns(climate, 1, |p, x, z, found| {
            let Some((r, slope)) = found else {
                return Ok(());
            };
            p.set_layer(x, z, biome, biome_value(r.biome))?;
            changed.insert(crate::tile::split(x, z).0);
            let Some(ground) = ground else {
                return Ok(());
            };
            p.set_layer(x, z, ground, ground_at(&r, x, z, seed, slope))?;
            // What grows: thinner here and there, so forests have clearings and edges.
            let thick =
                (0.65 + 0.6 * patches(x as f32, z as f32, 60.0, seed ^ 0x7ee)).clamp(0.0, 1.0);
            let bare = slope >= 3 || r.ground == Some("Snow") && r.plants == 0 && r.trees[0].1 == 0;
            for (f, id) in &mut tree_layers {
                let want = if bare {
                    0
                } else if *f == Feature::Plants {
                    (f32::from(r.plants) * (0.5 + 0.5 * thick)) as u8
                } else {
                    r.trees
                        .iter()
                        .filter(|(k, d)| k == f && *d > 0)
                        .map(|&(_, d)| (f32::from(d) * thick) as u8)
                        .max()
                        .unwrap_or(0)
                };
                if want == 0 && id.is_none() {
                    continue;
                }
                let layer = *id.get_or_insert_with(|| p.add_layer(f.name()));
                p.set_layer(x, z, layer, want)?;
            }
            Ok(())
        });
        self.end_edit();
        result?;
        Ok(changed.into_iter().collect())
    }

    /// A picture of the biomes `climate` would paint, about `size` pixels across the
    /// longer side: width, depth and RGBA, see-through over water and void.
    pub fn climate_preview(
        &mut self,
        climate: &Climate,
        size: usize,
    ) -> Result<(usize, usize, Vec<u8>)> {
        let area = self.export_area()?;
        let step = (area.width.max(area.height) / size.max(16)).max(1);
        let (w, h) = (area.width.div_ceil(step), area.height.div_ceil(step));
        let mut rgba = Vec::with_capacity(w * h * 4);
        self.climate_columns(climate, step, |_, _, _, found| {
            match found {
                Some((r, _)) => {
                    let c = BIOMES
                        .iter()
                        .find(|b| b.name == r.biome)
                        .map_or([128, 128, 128], |b| b.colour);
                    rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
                }
                None => rgba.extend_from_slice(&[0, 0, 0, 0]),
            }
            Ok(())
        })?;
        Ok((w, h, rgba))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    fn hills() -> Project {
        let mut p = Project::new(Settings::default());
        for z in -150..150 {
            for x in -150..150 {
                let y = 66.0 + 30.0 * ((x as f32 / 40.0).sin() * (z as f32 / 50.0).cos()).abs();
                p.set_height(x, z, Some(y)).unwrap();
            }
        }
        p
    }

    #[test]
    fn a_hot_dry_climate_paints_desert_sand_and_no_trees() {
        let mut p = hills();
        let hot = Climate {
            temperature: 1.0,
            wetness: 0.0,
            ..Climate::default()
        };
        p.paint_climate(&hot, true).unwrap();
        let (mut desert, mut sand, mut oaks) = (0, 0, 0);
        for z in (-140..140).step_by(7) {
            for x in (-140..140).step_by(7) {
                desert +=
                    usize::from(p.paint_at(x, z, BIOME_LAYER).unwrap() == biome_value("Desert"));
                sand +=
                    usize::from(p.paint_at(x, z, TERRAIN_LAYER).unwrap() == ground_value("Sand"));
                oaks += usize::from(p.paint_at(x, z, Feature::Oak.name()).unwrap() > 0);
            }
        }
        assert!(desert > 800 && sand > 600, "{desert} {sand}");
        assert!(oaks < 200, "{oaks}");
        // One undo takes it all back.
        p.undo().unwrap();
        assert_eq!(p.paint_at(0, 0, BIOME_LAYER).unwrap(), 0);
    }

    #[test]
    fn a_cold_wet_climate_grows_spruce_on_snow_and_the_preview_has_colour() {
        let mut p = hills();
        let cold = Climate {
            temperature: 0.0,
            wetness: 1.0,
            ..Climate::default()
        };
        p.paint_climate(&cold, true).unwrap();
        let spruce = (-140..140)
            .step_by(5)
            .filter(|&x| p.paint_at(x, 10, Feature::Spruce.name()).unwrap() > 0)
            .count();
        assert!(spruce > 20, "{spruce}");
        let (w, h, rgba) = p.climate_preview(&cold, 64).unwrap();
        assert_eq!(rgba.len(), w * h * 4);
        assert!(rgba.chunks(4).any(|c| c[3] == 255));
    }
}
