//! Your own trees and scattered objects: sets of imported structures painted like the
//! built-in trees and stones.
//!
//! A set holds one or more variants, each a structure in the project with a pick chance.
//! It is painted with a density on a layer of its own ("Objects N"). When the world is
//! exported, a column starts an object where the paint says so, the same way trees do;
//! which variant it gets, and how it is turned, comes from the column, so the same
//! project always gives the same world.

use std::collections::HashMap;

use bedrock::{Structure, World};
use serde::{Deserialize, Serialize};
use terrain::Grid;
use terrain::paint::hash01;

use crate::structures::is_left_out;
use crate::{Error, LayerId, Project, Result};

/// Whether a set is painted with the Trees tool or the Scatter tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ObjectKind {
    Tree,
    Scatter,
}

/// One structure a set can place, and how often it is picked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    /// The structure's name in the project.
    pub structure: String,
    /// How often this one is picked, 0 to 1, against the other variants' chances.
    pub chance: f32,
}

/// A set of your own trees or objects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectSet {
    /// Never reused, so the painted layer keeps its set.
    pub id: u32,
    pub name: String,
    pub kind: ObjectKind,
    pub variants: Vec<Variant>,
    /// How many there are where the set is painted at full density, 0 to 1: at 1, one
    /// column in [`ONE_IN`] starts one.
    pub amount: f32,
    /// Turn each one a random quarter turn, and mirror some.
    pub random_turn: bool,
    /// Blocks each one sinks into the ground.
    pub sink: i32,
    /// How far apart they stand, as a percent of their width (the blocks they really
    /// fill, not the air in the structure's box): 100 keeps them fully apart, less lets
    /// them tuck in, 0 lets them overlap. `None` is the kind's own: 65 for trees, whose
    /// crowns meet in a forest, and 100 for scattered objects.
    #[serde(default)]
    pub spacing: Option<u16>,
}

/// The most spacing, as a percent of an object's width.
pub const MOST_SPACING: u16 = 200;

/// At full amount and full density, one column in this many starts an object.
pub const ONE_IN: f32 = 12.0;

/// The most blocks a variant's bottom is stretched down to meet the ground on a slope.
const MOST_STRETCH: i32 = 8;

impl ObjectSet {
    pub fn layer_name(&self) -> String {
        layer_name(self.id)
    }

    /// The share of columns that start one where the set is painted at full density.
    pub fn chance(&self) -> f32 {
        self.amount.clamp(0.0, 1.0) / ONE_IN
    }

    /// How the set shows on the map.
    pub fn colour(&self) -> [u8; 3] {
        match self.kind {
            ObjectKind::Tree => [28, 92, 40],
            ObjectKind::Scatter => [150, 140, 125],
        }
    }

    /// How far apart they stand, as a percent of their width.
    pub fn spacing(&self) -> u16 {
        self.spacing
            .unwrap_or(match self.kind {
                ObjectKind::Tree => 65,
                ObjectKind::Scatter => 100,
            })
            .min(MOST_SPACING)
    }

    fn salt(&self) -> u64 {
        0x0b1e_c700 + u64::from(self.id) * 8
    }

    /// Whether one of the set starts at a column painted with `density`.
    pub fn starts_at(&self, x: i32, z: i32, density: u8) -> bool {
        density > 0 && hash01(x, z, self.salt()) < f32::from(density) / 255.0 * self.chance()
    }

    /// The variant an object at a column gets, by the variants' chances.
    pub fn variant_at(&self, x: i32, z: i32) -> Option<usize> {
        let total: f32 = self.variants.iter().map(|v| v.chance.max(0.0)).sum();
        if total <= 0.0 {
            return None;
        }
        let mut pick = hash01(x, z, self.salt() + 1) * total;
        for (i, v) in self.variants.iter().enumerate() {
            let c = v.chance.max(0.0);
            if c > 0.0 && pick < c {
                return Some(i);
            }
            pick -= c;
        }
        self.variants.iter().rposition(|v| v.chance > 0.0)
    }

    /// The quarter turns and mirroring of an object at a column.
    pub fn turn_at(&self, x: i32, z: i32) -> (u8, bool) {
        if !self.random_turn {
            return (0, false);
        }
        let turn = (hash01(x, z, self.salt() + 2) * 4.0) as u8 % 4;
        (turn, hash01(x, z, self.salt() + 3) < 0.5)
    }
}

/// The layer a set is painted on.
pub fn layer_name(id: u32) -> String {
    format!("Objects {id}")
}

/// One object an export places: the column it stands on and what it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Root {
    pub x: i32,
    pub z: i32,
    set: usize,
    variant: usize,
    turn: u8,
    mirror: bool,
}

impl Project {
    pub fn object_sets(&self) -> &[ObjectSet] {
        &self.objects
    }

    pub fn object_set(&self, id: u32) -> Option<&ObjectSet> {
        self.objects.iter().find(|s| s.id == id)
    }

    /// Makes a new, empty set and gives its id.
    pub fn add_object_set(&mut self, name: &str, kind: ObjectKind) -> Result<u32> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Format("give the set a name".into()));
        }
        let id = self.objects.iter().map(|s| s.id + 1).max().unwrap_or(1);
        // Ids of removed sets are not reused while their layer is still in the project.
        let id = (id..)
            .find(|&i| self.layer_id(&layer_name(i)).is_none())
            .expect("a free id");
        self.objects.push(ObjectSet {
            id,
            name: name.to_string(),
            kind,
            variants: Vec::new(),
            amount: match kind {
                ObjectKind::Tree => 0.4,
                ObjectKind::Scatter => 0.3,
            },
            random_turn: true,
            sink: 0,
            spacing: None,
        });
        self.unsaved = true;
        Ok(id)
    }

    /// Changes a set's name, amount, turning, sinking and variants (their chances, or
    /// dropping some). Every variant must be a structure in the project.
    pub fn update_object_set(&mut self, set: ObjectSet) -> Result<()> {
        if set.name.trim().is_empty() {
            return Err(Error::Format("give the set a name".into()));
        }
        if let Some(v) = set
            .variants
            .iter()
            .find(|v| self.structure(&v.structure).is_none())
        {
            return Err(Error::Format(format!(
                "there is no structure called {}",
                v.structure
            )));
        }
        let old = self
            .objects
            .iter_mut()
            .find(|s| s.id == set.id)
            .ok_or_else(|| Error::Format("that set is no longer in the project".into()))?;
        let kind = old.kind;
        *old = ObjectSet {
            name: set.name.trim().to_string(),
            kind,
            amount: set.amount.clamp(0.0, 1.0),
            sink: set.sink.clamp(-64, 64),
            variants: set
                .variants
                .into_iter()
                .map(|v| Variant {
                    chance: v.chance.clamp(0.0, 1.0),
                    ..v
                })
                .collect(),
            spacing: set.spacing.map(|s| s.min(MOST_SPACING)),
            ..set
        };
        self.unsaved = true;
        Ok(())
    }

    /// Imports structures and adds each to a set as a variant with full chance. Gives the
    /// names they got in the project.
    pub fn add_object_variants(
        &mut self,
        id: u32,
        files: Vec<(String, Vec<u8>)>,
    ) -> Result<Vec<String>> {
        if self.object_set(id).is_none() {
            return Err(Error::Format("that set is no longer in the project".into()));
        }
        // Read them all before adding any, so one bad file adds nothing.
        for (name, bytes) in &files {
            Structure::from_bytes(bytes).map_err(|e| Error::Format(format!("{name}: {e}")))?;
        }
        let mut names = Vec::new();
        for (name, bytes) in files {
            names.push(self.import_structure(&name, bytes)?);
        }
        let set = self
            .objects
            .iter_mut()
            .find(|s| s.id == id)
            .expect("checked above");
        set.variants.extend(names.iter().map(|n| Variant {
            structure: n.clone(),
            chance: 1.0,
        }));
        self.unsaved = true;
        Ok(names)
    }

    /// Takes a set out of the project. Its paint stays on the map, unused, and its
    /// structures stay in the project.
    pub fn remove_object_set(&mut self, id: u32) -> Result<()> {
        let before = self.objects.len();
        self.objects.retain(|s| s.id != id);
        if self.objects.len() == before {
            return Err(Error::Format("that set is no longer in the project".into()));
        }
        self.forget_set_in_presets(id);
        self.unsaved = true;
        Ok(())
    }

    /// The sets that use a structure, by name.
    pub(crate) fn sets_using(&self, structure: &str) -> Vec<&str> {
        self.objects
            .iter()
            .filter(|s| s.variants.iter().any(|v| v.structure == structure))
            .map(|s| s.name.as_str())
            .collect()
    }

    /// How far an object reaches from the column it stands on, at most.
    pub(crate) fn object_reach(&self) -> i32 {
        self.objects
            .iter()
            .flat_map(|s| &s.variants)
            .filter_map(|v| self.structure(&v.structure))
            .map(|s| s.size[0].max(s.size[2]) / 2 + 1)
            .max()
            .unwrap_or(0)
    }

    /// Every set painted on the map, with its layer.
    pub(crate) fn object_layers(&self) -> Vec<(&ObjectSet, LayerId)> {
        self.objects
            .iter()
            .filter_map(|s| self.layer_id(&s.layer_name()).map(|id| (s, id)))
            .collect()
    }

    /// The painted sets that have variants, with their layers.
    pub(crate) fn painted_sets(&self) -> Vec<(usize, LayerId)> {
        self.objects
            .iter()
            .enumerate()
            .filter(|(_, s)| s.variants.iter().any(|v| v.chance > 0.0))
            .filter_map(|(i, s)| self.layer_id(&s.layer_name()).map(|id| (i, id)))
            .collect()
    }

    /// Every object an export places standing on columns `from` to `to` (not included),
    /// over the whole map's depth.
    pub(crate) fn object_roots(&mut self, from: i32, to: i32) -> Result<Vec<Root>> {
        if self.painted_sets().is_empty() || from >= to {
            return Ok(Vec::new());
        }
        let area = self.export_area()?;
        let starts = self.object_starts(from, area.z0, to, area.z0 + area.height as i32)?;
        let mut roots = Vec::new();
        for (x, z, i) in starts {
            let set = &self.objects[i];
            let Some(variant) = set.variant_at(x, z) else {
                continue;
            };
            let (turn, mirror) = set.turn_at(x, z);
            roots.push(Root {
                x,
                z,
                set: i,
                variant,
                turn,
                mirror,
            });
        }
        Ok(roots)
    }

    /// The painted tree layers of the game's own kinds, in [`Feature::ALL`] order.
    pub(crate) fn tree_layers(&self) -> Vec<(terrain::paint::Feature, LayerId)> {
        terrain::paint::Feature::ALL
            .into_iter()
            .filter(|f| f.is_tree())
            .filter_map(|f| self.layer_id(f.name()).map(|id| (f, id)))
            .collect()
    }

    /// Which of `sets` (from [`Project::painted_sets`]) has an object starting at a
    /// column, if any. Your own trees share the squares the game's trees grow in
    /// ([`terrain::paint::pick_tree`]), after the game's kinds in `builtin`, so no two trees
    /// of any kind grow into each other; your own scattered objects come after, the first
    /// set painted there winning.
    pub(crate) fn set_at(
        &mut self,
        x: i32,
        z: i32,
        sets: &[(usize, LayerId)],
        builtin: &[(terrain::paint::Feature, LayerId)],
    ) -> Result<Option<usize>> {
        let trees: Vec<(usize, LayerId)> = sets
            .iter()
            .copied()
            .filter(|&(i, _)| self.objects[i].kind == ObjectKind::Tree)
            .collect();
        if !trees.is_empty() && terrain::paint::tree_slot(x, z) {
            let mut weights = Vec::with_capacity(builtin.len() + trees.len());
            for &(f, id) in builtin {
                weights.push(terrain::paint::tree_weight(f, self.layer(x, z, id)?));
            }
            for &(i, id) in &trees {
                let d = self.layer(x, z, id)?;
                weights.push(terrain::paint::weight_for(self.objects[i].chance(), d));
            }
            if let Some(k) = terrain::paint::pick_tree(x, z, &weights)
                && k >= builtin.len()
            {
                return Ok(Some(trees[k - builtin.len()].0));
            }
        }
        for &(i, layer) in sets {
            if self.objects[i].kind == ObjectKind::Tree {
                continue;
            }
            let d = self.layer(x, z, layer)?;
            if self.objects[i].starts_at(x, z, d) {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    /// Where objects stand in an area and which set each is from, for the map: x, z and
    /// the set's id.
    pub fn objects_in(
        &mut self,
        x0: i32,
        z0: i32,
        w: usize,
        h: usize,
    ) -> Result<Vec<(i32, i32, u32)>> {
        let starts = self.object_starts(x0, z0, x0 + w as i32, z0 + h as i32)?;
        Ok(starts
            .into_iter()
            .map(|(x, z, i)| (x, z, self.objects[i].id))
            .collect())
    }

    /// How wide each set's objects are, in blocks: the widest of its variants, counting
    /// only the blocks they really fill, either way round so turning doesn't matter.
    fn set_widths(&self) -> Vec<f32> {
        self.objects
            .iter()
            .map(|set| {
                set.variants
                    .iter()
                    .filter_map(|v| self.structure(&v.structure))
                    .map(filled_width)
                    .fold(0.0, f32::max)
            })
            .collect()
    }

    /// The objects starting in columns `x0` to `x1` and `z0` to `z1` (ends not included),
    /// each with its set's index, after keeping them apart by each set's spacing. Where two
    /// would stand too close, the one with the lower draw (a number fixed per column) gives
    /// way, but only to one that stays: that is worked out in three rounds, each looking at
    /// the last, which comes close to placing them one by one from the highest draw down
    /// while still never leaving two too close. Each round looks one spacing further out,
    /// so every area asked for gets the same answer where they meet, and the map, the 3D
    /// view and every strip of an export agree.
    pub(crate) fn object_starts(
        &mut self,
        x0: i32,
        z0: i32,
        x1: i32,
        z1: i32,
    ) -> Result<Vec<(i32, i32, usize)>> {
        const ROUNDS: i32 = 3;
        let sets = self.painted_sets();
        if sets.is_empty() || x0 >= x1 || z0 >= z1 {
            return Ok(Vec::new());
        }
        let builtin = self.tree_layers();
        // The distance each set keeps between centres.
        let apart: Vec<f32> = self
            .set_widths()
            .into_iter()
            .zip(&self.objects)
            .map(|(w, s)| w * f32::from(s.spacing()) / 100.0)
            .collect();
        let reach = sets
            .iter()
            .map(|&(i, _)| apart[i])
            .fold(0.0, f32::max)
            .ceil() as i32;
        let border = reach * ROUNDS;
        let mut all = Vec::new();
        for z in z0 - border..z1 + border {
            for x in x0 - border..x1 + border {
                if let Some(i) = self.set_at(x, z, &sets, &builtin)? {
                    all.push((x, z, i));
                }
            }
        }
        let inside =
            |&(x, z, _): &(i32, i32, usize)| (x0..x1).contains(&x) && (z0..z1).contains(&z);
        if reach == 0 {
            all.retain(inside);
            return Ok(all);
        }
        // For each start, the starts with a higher draw too close to it.
        let cell = reach.max(1);
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (n, &(x, z, _)) in all.iter().enumerate() {
            cells
                .entry((x.div_euclid(cell), z.div_euclid(cell)))
                .or_default()
                .push(n);
        }
        let draw = |x: i32, z: i32| (hash01(x, z, 0x5ace_0b1e), x, z);
        let higher: Vec<Vec<usize>> = all
            .iter()
            .map(|&(x, z, i)| {
                let mine = draw(x, z);
                let (cx, cz) = (x.div_euclid(cell), z.div_euclid(cell));
                let mut out = Vec::new();
                for ax in cx - 1..=cx + 1 {
                    for az in cz - 1..=cz + 1 {
                        for &m in cells.get(&(ax, az)).into_iter().flatten() {
                            let (ox, oz, oi) = all[m];
                            if (ox, oz) == (x, z) || draw(ox, oz) <= mine {
                                continue;
                            }
                            let keep = (apart[i] + apart[oi]) / 2.0;
                            let (dx, dz) = ((ox - x) as f32, (oz - z) as f32);
                            if dx * dx + dz * dz < keep * keep {
                                out.push(m);
                            }
                        }
                    }
                }
                out
            })
            .collect();
        // Round by round: a start stays when none of the higher ones near it stayed in the
        // round before. An odd number of rounds never leaves two too close.
        let mut stays = vec![true; all.len()];
        for _ in 0..ROUNDS {
            stays = higher
                .iter()
                .map(|h| !h.iter().any(|&m| stays[m]))
                .collect();
        }
        Ok(all
            .into_iter()
            .zip(stays)
            .filter(|(s, keep)| *keep && inside(s))
            .map(|(s, _)| s)
            .collect())
    }

    /// Places `roots` in the world, keeping to the x columns in `strip`. Gives how many
    /// stand in the strip. Objects keep off ground under the sea and off placed
    /// structures, and don't cut into the ground except as far as their set sinks them.
    /// `grid` must hold every column `reach` ([`Project::object_reach`]) around each root.
    pub(crate) fn stamp_objects_in(
        &self,
        world: &mut World,
        grid: &Grid,
        roots: &[Root],
        sea_level: i32,
        strip: Option<std::ops::Range<i32>>,
    ) -> usize {
        let keep = |x: i32| strip.as_ref().is_none_or(|r| r.contains(&x));
        let mut turned: HashMap<(usize, usize, u8, bool), Option<Shape>> = HashMap::new();
        let mut placed = 0;
        for r in roots {
            let Some(top) = grid.top_at(r.x, r.z) else {
                continue;
            };
            // Under the sea. Read from the grid, not the world, so every strip decides the same
            // way about an object that reaches into it.
            if top < sea_level || self.near_structure(r.x, r.z) {
                continue;
            }
            let set = &self.objects[r.set];
            let shape = turned
                .entry((r.set, r.variant, r.turn, r.mirror))
                .or_insert_with(|| {
                    let s = self.structure(&set.variants[r.variant].structure)?;
                    Shape::new(&s.transformed(r.turn, r.mirror), world)
                });
            let Some(shape) = shape else { continue };
            // The lowest real block sits on the ground, less what the set sinks it.
            let base = top + 1 - set.sink - shape.bottom;
            let (x0, z0) = (r.x - shape.size[0] / 2, r.z - shape.size[2] / 2);
            for &(x, y, z, id, water) in &shape.blocks {
                let (wx, wy, wz) = (x0 + x, base + y, z0 + z);
                if !keep(wx) {
                    continue;
                }
                let ground = grid.top_at(wx, wz).unwrap_or(i32::MIN);
                // Into the ground only as deep as the set sinks.
                if wy <= ground && y - shape.bottom >= set.sink {
                    continue;
                }
                world.set(wx, wy, wz, id);
                world.set_water(wx, wy, wz, water);
                // A bottom block over lower ground reaches down to it, so trunks and
                // stones on a slope stand on the ground instead of floating.
                if y == shape.bottom {
                    let mut down = wy - 1;
                    while down > ground && wy - down <= MOST_STRETCH {
                        world.set(wx, down, wz, id);
                        world.set_water(wx, down, wz, 0);
                        down -= 1;
                    }
                }
            }
            if keep(r.x) {
                placed += 1;
            }
        }
        placed
    }
}

/// How wide a structure's real blocks are, the wider of east-west and north-south, leaving
/// out air, structure void and structure blocks. 1 for a structure with none.
fn filled_width(s: &Structure) -> f32 {
    let (mut x0, mut x1, mut z0, mut z1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
    for x in 0..s.size[0] {
        for y in 0..s.size[1] {
            for z in 0..s.size[2] {
                let Ok(p) = usize::try_from(s.blocks[s.index(x, y, z)]) else {
                    continue;
                };
                let Some(b) = s.palette.get(p) else { continue };
                if b.is_air() || is_left_out(b) {
                    continue;
                }
                (x0, x1, z0, z1) = (x0.min(x), x1.max(x), z0.min(z), z1.max(z));
            }
        }
    }
    if x0 > x1 {
        return 1.0;
    }
    ((x1 - x0 + 1).max(z1 - z0 + 1)) as f32
}

/// A turned variant's real blocks as world ids, and its lowest layer with any.
struct Shape {
    size: [i32; 3],
    bottom: i32,
    blocks: Vec<(i32, i32, i32, u16, u16)>,
}

impl Shape {
    fn new(s: &Structure, world: &mut World) -> Option<Shape> {
        let ids: Vec<Option<u16>> = s
            .palette
            .iter()
            .map(|b| (!b.is_air() && !is_left_out(b)).then(|| world.id(b)))
            .collect();
        let id_of = |v: i32| usize::try_from(v).ok().and_then(|v| ids[v]);
        let mut blocks = Vec::new();
        for i in 0..s.len() {
            let Some(id) = id_of(s.blocks[i]) else {
                continue;
            };
            let [x, y, z] = s.position(i);
            blocks.push((x, y, z, id, id_of(s.water[i]).unwrap_or(0)));
        }
        let bottom = blocks.iter().map(|b| b.1).min()?;
        Some(Shape {
            size: s.size,
            bottom,
            blocks,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Paint, PaintDab, Settings};
    use bedrock::Block;

    /// A post `height` blocks tall of one block, with air around it in a 3 x 3 footprint.
    fn post(block: Block, height: i32) -> Vec<u8> {
        let mut s = Structure::new([3, height + 1, 3]);
        let id = s.palette_id(&block);
        let air = s.palette_id(&Block::air());
        s.blocks.fill(air);
        for y in 0..height {
            s.set(1, y, 1, id);
        }
        s.to_bytes()
    }

    fn slope() -> Project {
        let mut p = Project::new(Settings::default());
        for z in -60..60 {
            for x in -60..60 {
                p.set_height(x, z, Some(80.0 + x as f32 * 0.3)).unwrap();
            }
        }
        p
    }

    fn paint(p: &mut Project, id: u32) {
        p.apply_paint_dab(&PaintDab {
            paint: Paint::Objects(id),
            x: 0.0,
            z: 0.0,
            radius: 200.0,
            strength: 1.0,
            density: 1.0,
            erase: false,
        })
        .unwrap();
    }

    /// Logs and cobblestone standing right on the ground, by column.
    fn standing(p: &mut Project) -> (usize, usize, usize) {
        let (world, report) = p.to_world().unwrap();
        let grid = p.grid().unwrap();
        let id = |name: &str| world.existing_id(&Block::new(name)).unwrap_or(u16::MAX);
        let (log, cobble) = (id("oak_log"), id("cobblestone"));
        let (mut logs, mut cobbles) = (0, 0);
        for z in -60..60 {
            for x in -60..60 {
                let top = grid.top_at(x, z).unwrap();
                match world.get(x, top + 1, z) {
                    id if id == log => logs += 1,
                    id if id == cobble => cobbles += 1,
                    _ => {}
                }
            }
        }
        (logs, cobbles, report.objects)
    }

    /// A solid block of stone, `w` wide and deep, with a ring of air round it in the box.
    fn rock(w: i32) -> Vec<u8> {
        let mut s = Structure::new([w + 4, 2, w + 4]);
        let stone = s.palette_id(&Block::new("stone"));
        let air = s.palette_id(&Block::air());
        s.blocks.fill(air);
        for x in 2..w + 2 {
            for z in 2..w + 2 {
                for y in 0..2 {
                    s.set(x, y, z, stone);
                }
            }
        }
        s.to_bytes()
    }

    #[test]
    fn spacing_keeps_objects_apart_by_their_real_blocks() {
        let mut p = slope();
        let id = p.add_object_set("Rocks", ObjectKind::Scatter).unwrap();
        p.add_object_variants(id, vec![("rock".into(), rock(5))])
            .unwrap();
        let mut set = p.object_set(id).unwrap().clone();
        set.amount = 1.0;
        p.update_object_set(set.clone()).unwrap();
        paint(&mut p, id);
        assert_eq!(
            p.object_set(id).unwrap().spacing(),
            100,
            "scatter starts at 100%"
        );

        let min_gap = |starts: &[(i32, i32, usize)]| {
            let mut least = f32::MAX;
            for (n, a) in starts.iter().enumerate() {
                for b in &starts[n + 1..] {
                    let d = (((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)) as f32).sqrt();
                    least = least.min(d);
                }
            }
            least
        };
        let apart = p.object_starts(-40, -40, 40, 40).unwrap();
        // The box is 9 wide, but the rock fills 5: that's the width kept.
        assert!(min_gap(&apart) >= 5.0, "{}", min_gap(&apart));
        assert!(apart.len() > 60, "{}", apart.len());

        set.spacing = Some(0);
        p.update_object_set(set.clone()).unwrap();
        let close = p.object_starts(-40, -40, 40, 40).unwrap();
        assert!(
            close.len() > apart.len() * 2,
            "{} {}",
            close.len(),
            apart.len()
        );
        assert!(min_gap(&close) < 5.0);

        // Any area gives the same starts where they meet, so map tiles and export strips agree.
        set.spacing = Some(150);
        p.update_object_set(set).unwrap();
        let whole = p.object_starts(-40, -40, 40, 40).unwrap();
        let mut halves = p.object_starts(-40, -40, 0, 40).unwrap();
        halves.extend(p.object_starts(0, -40, 40, 40).unwrap());
        halves.sort();
        let mut whole_sorted = whole.clone();
        whole_sorted.sort();
        assert_eq!(halves, whole_sorted);
        assert!(min_gap(&whole) >= 7.5, "{}", min_gap(&whole));
    }

    #[test]
    fn variants_are_mixed_by_their_chances_and_stand_on_the_ground() {
        let mut p = slope();
        let id = p.add_object_set("Posts", ObjectKind::Scatter).unwrap();
        let names = p
            .add_object_variants(
                id,
                vec![
                    ("log".into(), post(Block::new("oak_log"), 3)),
                    ("cobble".into(), post(Block::new("cobblestone"), 1)),
                ],
            )
            .unwrap();
        assert_eq!(names, ["log", "cobble"]);
        let mut set = p.object_set(id).unwrap().clone();
        set.amount = 1.0;
        set.variants[1].chance = 0.25;
        p.update_object_set(set.clone()).unwrap();
        paint(&mut p, id);

        let (logs, cobbles, placed) = standing(&mut p);
        // 14,400 columns at one in 12: about 1,200 objects, four logs to one stone.
        assert!((900..1500).contains(&placed), "{placed}");
        assert_eq!(logs + cobbles, placed);
        let share = cobbles as f32 / placed as f32;
        assert!((0.12..0.28).contains(&share), "{share}");

        // A variant with no chance is never picked, and half the amount gives about half.
        set.variants[1].chance = 0.0;
        set.amount = 0.5;
        p.update_object_set(set).unwrap();
        let (logs, cobbles, fewer) = standing(&mut p);
        assert_eq!((cobbles, logs), (0, fewer));
        assert!((fewer as f32 / placed as f32 - 0.5).abs() < 0.1, "{fewer}");
    }

    #[test]
    fn the_bottom_reaches_down_to_ground_on_a_slope_and_sinks_when_asked() {
        let mut p = Project::new(Settings::default());
        // Steep ground: each column one block lower than the one east of it.
        for z in -20..20 {
            for x in -20..20 {
                p.set_height(x, z, Some(80.0 + x as f32)).unwrap();
            }
        }
        // A 3 x 1 x 1 slab of logs, the middle column on the root.
        let mut s = Structure::new([3, 1, 1]);
        let log = s.palette_id(&Block::new("oak_log"));
        for x in 0..3 {
            s.set(x, 0, 0, log);
        }
        let id = p.add_object_set("Slabs", ObjectKind::Scatter).unwrap();
        p.add_object_variants(id, vec![("slab".into(), s.to_bytes())])
            .unwrap();
        let mut set = p.object_set(id).unwrap().clone();
        (set.amount, set.random_turn) = (1.0, false);
        p.update_object_set(set.clone()).unwrap();
        paint(&mut p, id);
        let grid = p.grid().unwrap();
        let roots = p.object_roots(-20, 20).unwrap();
        assert!(!roots.is_empty());
        let (world, _) = p.to_world().unwrap();
        let wood = world.existing_id(&Block::new("oak_log")).unwrap();
        let r = roots
            .iter()
            .find(|r| r.x > -15 && r.x < 15 && r.z > -15 && r.z < 15)
            .unwrap();
        let top = grid.top_at(r.x, r.z).unwrap();
        // The west end hangs over lower ground and reaches down to it; the east end
        // would be inside the hill, and is left out.
        assert_eq!(world.get(r.x, top + 1, r.z), wood);
        assert_eq!(world.get(r.x - 1, top + 1, r.z), wood);
        assert_eq!(world.get(r.x - 1, top, r.z), wood);
        assert_ne!(world.get(r.x + 1, top + 1, r.z), wood);

        // Sunk one block, the slab replaces the top block of its own column.
        set.sink = 1;
        p.update_object_set(set).unwrap();
        let (world, _) = p.to_world().unwrap();
        assert_eq!(world.get(r.x, top, r.z), wood);
        assert_ne!(world.get(r.x, top + 1, r.z), wood);
    }

    #[test]
    fn sets_are_saved_and_keep_their_structures() {
        let mut p = slope();
        let id = p.add_object_set("Firs", ObjectKind::Tree).unwrap();
        p.add_object_variants(id, vec![("fir".into(), post(Block::new("oak_log"), 5))])
            .unwrap();
        paint(&mut p, id);
        assert!(p.remove_structure("fir").is_err());
        assert!(
            p.add_object_variants(id, vec![("bad".into(), b"nope".to_vec())])
                .is_err()
        );
        assert_eq!(p.structures().len(), 1);

        let path =
            std::env::temp_dir().join(format!("bpaint-objects-{}.bpaint", std::process::id()));
        p.save(&path).unwrap();
        let mut back = Project::open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(back.object_sets(), p.object_sets());
        assert_eq!(standing(&mut back), standing(&mut p));

        back.remove_object_set(id).unwrap();
        back.remove_structure("fir").unwrap();
        // The paint stays but places nothing, and a new set gets a new layer.
        assert_eq!(standing(&mut back).2, 0);
        let again = back.add_object_set("Firs", ObjectKind::Tree).unwrap();
        assert_ne!(again, id);
    }
}
