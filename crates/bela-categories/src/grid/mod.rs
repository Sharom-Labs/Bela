//! `DiagramGrid`: the objects of a diagram placed on a grid, so that the
//! morphisms can be drawn between them.
//!
//! - [`growable`]: the grid itself.
//! - [`triangles`]: the skeleton and triangles of a diagram, and welding
//!   them onto the grid.
//! - [`layout`]: the generic and sequential layouts, groups, and connected
//!   components.

pub mod growable;
mod layout;
pub mod triangles;

pub use growable::Grid;
use triangles::Skeleton;

use super::diagram::is_empty_set;
use super::{Cat, Diagram, OrdMap, Role};
use crate::{Error, Expr, Result};

/// A grid of objects (empty cells are `None`).
pub type ObjGrid = Grid<Option<Expr>>;

/// A cell, `(row, column)`.
pub type Pt = (i64, i64);

/// The layout hints: `layout` (only `"sequential"` is known) and
/// `transpose`.
#[derive(Clone, Debug, Default)]
pub struct Hints {
    pub layout: Option<String>,
    pub transpose: bool,
}

/// A group of objects laid out together, or a single object.
#[derive(Clone, Debug)]
pub enum Group {
    /// A `FiniteSet` of objects.
    Set(Expr),
    Object(Expr),
}

/// The groups, each with the hints to lay it out with (`None` for those of
/// the whole diagram).
#[derive(Clone, Debug, Default)]
pub struct Groups {
    pub items: Vec<(Group, Option<Hints>)>,
}

/// A diagram laid out on a grid.
#[derive(Clone, Debug)]
pub struct DiagramGrid {
    pub grid: ObjGrid,
    /// The morphisms worth drawing (no identities, no composites without
    /// properties) with their properties, premises first.
    pub morphisms: OrdMap<Expr, Expr>,
}

impl DiagramGrid {
    /// `DiagramGrid(diagram, groups, **hints)`.
    pub fn new(
        cat: &Cat<'_>,
        d: &Diagram,
        groups: Option<&Groups>,
        hints: &Hints,
    ) -> Result<DiagramGrid> {
        let premises = cat.drawable(&d.premises);
        let conclusions = cat.drawable(&d.conclusions);
        let mut all = premises;
        for (m, p) in conclusions.into_items() {
            all.insert(m, p);
        }
        // Loops don't matter to the layout.
        let mut merged = vec![];
        for m in all.keys() {
            if cat.domain(m)? != cat.codomain(m)? {
                merged.push(m.clone());
            }
        }
        let components = cat.connected_components(d, &all)?;
        let mut grid = if let Some(g) = groups.filter(|g| !g.items.is_empty()) {
            cat.group_layout(d, g, &merged, hints)?
        } else if components.len() > 1 {
            // Lay the components out on their own, in a line, in a fixed
            // order.
            let mut keyed = vec![];
            for c in components {
                keyed.push((cat.diagram_sort_key(&c)?, c));
            }
            keyed.sort_by(|a, b| a.0.cmp(&b.0));
            let mut grids = vec![];
            for (_, c) in keyed {
                grids.push(DiagramGrid::new(cat, &c, None, hints)?.grid);
            }
            let width = grids.iter().map(Grid::width).sum();
            let height = grids.iter().map(Grid::height).max().unwrap_or(0);
            let mut grid = ObjGrid::new(width, height);
            let mut start = 0;
            for g in &grids {
                for ((i, j), c) in g.cells() {
                    grid.set(i, start + j, c.clone())?;
                }
                start += g.width() as i64;
            }
            grid
        } else if let Some(layout) = &hints.layout {
            if layout != "sequential" {
                return Err(Error::Attribute(
                    "'DiagramGrid' object has no attribute '_grid'".into(),
                ));
            }
            cat.sequential_layout(d, &merged)?
        } else {
            cat.generic_layout(d, &merged)?
        };
        if hints.transpose {
            grid = grid.transposed();
        }
        Ok(DiagramGrid {
            grid,
            morphisms: all,
        })
    }
}

impl Cat<'_> {
    /// The morphisms without identities and without composites that have
    /// no properties.
    fn drawable(&self, morphisms: &OrdMap<Expr, Expr>) -> OrdMap<Expr, Expr> {
        morphisms
            .iter()
            .filter(|(m, p)| match self.role(m) {
                Some(Role::Identity) => false,
                Some(Role::Composite) => !is_empty_set(p),
                _ => true,
            })
            .map(|(m, p)| (m.clone(), p.clone()))
            .collect()
    }
}
