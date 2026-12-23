//! Brush limits: where a brush is allowed to work. Like WorldPainter's brush options, a
//! brush can be kept inside (or outside) the selection, to a range of heights, to one
//! ground type, or to steep or flat ground. Every brush and paint tool follows them, except
//! the selection brush itself.

use serde::{Deserialize, Serialize};

use crate::paint::{SELECTION_LAYER, TERRAIN_LAYER};
use crate::{LayerId, Project, Result};

/// Where the selection lets a brush work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Within {
    /// The selection makes no difference.
    #[default]
    Anywhere,
    /// Only in the selected (blue) area.
    Inside,
    /// Everywhere but the selected area, so the selection protects what is in it.
    Outside,
}

/// A brush works only on one ground type, or everywhere but on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundRule {
    /// True: only on this ground. False: everywhere except on it.
    pub only: bool,
    /// The painted ground type, 1-based as in [`crate::Paint::Terrain`]; 0 is ground that
    /// isn't painted, which the export picks by itself (grass, sand, stone and so on).
    pub ground: u8,
}

/// A brush works only where the ground is steeper, or flatter, than an angle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlopeRule {
    /// True: only where it is at least this steep. False: only where it is flatter.
    pub steeper: bool,
    pub degrees: f32,
}

/// Where a brush is allowed to work. The default lets it work everywhere.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limit {
    pub selection: Within,
    /// Only at or above this height (y).
    pub at_or_above: Option<f32>,
    /// Only at or below this height (y).
    pub at_or_below: Option<f32>,
    /// How many blocks past a height limit the brush fades out over, so the edge is soft.
    pub feather: f32,
    pub ground: Option<GroundRule>,
    pub slope: Option<SlopeRule>,
}

impl Limit {
    /// True when the brush may work everywhere.
    pub fn is_open(&self) -> bool {
        *self == Limit::default()
    }
}

/// A [`Limit`] made ready for one dab: the layers it reads, looked up once.
pub(crate) struct Check<'a> {
    limit: &'a Limit,
    selection: Option<LayerId>,
    terrain: Option<LayerId>,
}

impl Project {
    pub(crate) fn check<'a>(&self, limit: &'a Limit) -> Option<Check<'a>> {
        (!limit.is_open()).then(|| Check {
            limit,
            selection: self.layer_id(SELECTION_LAYER),
            terrain: self.layer_id(TERRAIN_LAYER),
        })
    }

    /// The selection, 0 (not selected) to 255 (selected), at a column.
    pub fn selected(&mut self, x: i32, z: i32) -> Result<u8> {
        match self.layer_id(SELECTION_LAYER) {
            Some(id) => self.layer(x, z, id),
            None => Ok(0),
        }
    }

    /// Clears the whole selection, as one undo step. Returns the tiles that changed.
    pub fn clear_selection(&mut self) -> Result<Vec<(i32, i32)>> {
        let Some(id) = self.layer_id(SELECTION_LAYER) else {
            return Ok(Vec::new());
        };
        self.begin_edit("Clear the selection");
        let mut changed = Vec::new();
        for key in self.tile_keys() {
            if self
                .tile(key)?
                .is_some_and(|t| t.painted_layers().any(|l| l == id))
            {
                self.tile_mut(key)?.remove_layer(id);
                changed.push(key);
            }
        }
        self.end_edit();
        Ok(changed)
    }
}

impl Check<'_> {
    /// How much of a brush the limit lets through at a column, 0 to 1.
    pub(crate) fn at(&self, p: &mut Project, x: i32, z: i32) -> Result<f32> {
        let l = self.limit;
        let mut k = 1.0f32;
        if l.selection != Within::Anywhere {
            let s = match self.selection {
                Some(id) => p.layer(x, z, id)? as f32 / 255.0,
                None => 0.0,
            };
            k *= if l.selection == Within::Inside {
                s
            } else {
                1.0 - s
            };
            if k <= 0.0 {
                return Ok(0.0);
            }
        }
        if let Some(rule) = l.ground {
            let t = match self.terrain {
                Some(id) => p.layer(x, z, id)?,
                None => 0,
            };
            if (t == rule.ground) != rule.only {
                return Ok(0.0);
            }
        }
        if l.at_or_above.is_some() || l.at_or_below.is_some() || l.slope.is_some() {
            let Some(h) = p.height(x, z)? else {
                return Ok(0.0);
            };
            let feather = l.feather.max(0.0);
            // 1 on the allowed side, fading to 0 over `feather` blocks past the line.
            let past = |by: f32| {
                if by <= 0.0 {
                    1.0
                } else if feather > 0.0 {
                    (1.0 - by / feather).max(0.0)
                } else {
                    0.0
                }
            };
            if let Some(a) = l.at_or_above {
                k *= past(a - h);
            }
            if let Some(b) = l.at_or_below {
                k *= past(h - b);
            }
            if let Some(rule) = l.slope {
                let mut most = 0.0f32;
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if let Some(n) = p.height(x + dx, z + dz)? {
                        most = most.max((n - h).abs());
                    }
                }
                let degrees = most.atan().to_degrees();
                if (degrees >= rule.degrees) != rule.steeper {
                    return Ok(0.0);
                }
            }
        }
        Ok(k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Paint, PaintDab, Settings, Shape};

    fn hill() -> Project {
        // Flat at 60 in the west, a 45° ramp up to the east from x = 0.
        let mut p = Project::new(Settings::default());
        for z in -20..20 {
            for x in -20..20 {
                p.set_height(x, z, Some(60.0 + x.max(0) as f32)).unwrap();
            }
        }
        p
    }

    fn sand(x: f32) -> PaintDab {
        PaintDab {
            paint: Paint::Terrain(2),
            x,
            z: 0.0,
            radius: 30.0,
            strength: 1.0,
            density: 1.0,
            erase: false,
        }
    }

    fn painted(p: &mut Project, x: i32) -> u8 {
        p.paint_at(x, 0, TERRAIN_LAYER).unwrap()
    }

    fn with(limit: Limit) -> Shape {
        Shape {
            fade: crate::Fade::Hard,
            limit,
            ..Shape::default()
        }
    }

    #[test]
    fn height_and_slope_limits_keep_the_brush_where_they_say() {
        let mut p = hill();
        let limit = Limit {
            at_or_above: Some(65.0),
            ..Limit::default()
        };
        p.apply_shaped_paint_dab(&sand(0.0), &with(limit)).unwrap();
        assert_eq!(painted(&mut p, -5), 0);
        assert_eq!(painted(&mut p, 10), 2);

        let mut p = hill();
        let limit = Limit {
            slope: Some(SlopeRule {
                steeper: true,
                degrees: 30.0,
            }),
            ..Limit::default()
        };
        p.apply_shaped_paint_dab(&sand(0.0), &with(limit)).unwrap();
        assert_eq!(painted(&mut p, -5), 0, "flat ground is left alone");
        assert_eq!(painted(&mut p, 8), 2, "the 45° ramp is painted");
    }

    /// The hill with its west end selected.
    fn selected_west() -> Project {
        let mut p = hill();
        let select = PaintDab {
            paint: Paint::Selection,
            x: -10.0,
            z: 0.0,
            radius: 6.0,
            strength: 1.0,
            density: 1.0,
            erase: false,
        };
        p.apply_shaped_paint_dab(&select, &with(Limit::default()))
            .unwrap();
        p
    }

    #[test]
    fn the_selection_keeps_brushes_inside_or_out() {
        let mut q = selected_west();
        assert_eq!(q.selected(-10, 0).unwrap(), 255);
        let inside = Limit {
            selection: Within::Inside,
            ..Limit::default()
        };
        q.apply_shaped_paint_dab(&sand(0.0), &with(inside)).unwrap();
        assert_eq!(painted(&mut q, -10), 2);
        assert_eq!(painted(&mut q, 5), 0);

        let mut p = selected_west();
        let outside = Limit {
            selection: Within::Outside,
            ..Limit::default()
        };
        p.apply_shaped_paint_dab(&sand(0.0), &with(outside))
            .unwrap();
        assert_eq!(painted(&mut p, -10), 0, "the selection protects it");
        assert_eq!(painted(&mut p, 5), 2);

        assert!(!p.clear_selection().unwrap().is_empty());
        assert_eq!(p.selected(-10, 0).unwrap(), 0);
        p.undo().unwrap();
        assert_eq!(
            p.selected(-10, 0).unwrap(),
            255,
            "Undo brings the selection back"
        );
    }
}
