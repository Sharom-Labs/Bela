//! `XypicDiagramDrawer`: the Xy-pic picture of a diagram laid out on a
//! grid.
//!
//! The arrows are drawn in a fixed order (straight ones between
//! neighbours first, then longer straight ones, diagonals, and loops last),
//! each decided knowing the ones before: how to curve it ([`placement`]),
//! then what the arrow formatters change. The labels of the arrows on the
//! outside are then moved to the outer side ([`space`]).
//!
//! - [`arrow`]: the description of one arrow.

pub mod arrow;
mod placement;
mod space;

use std::collections::HashMap;

pub use arrow::ArrowString;

use super::grid::triangles::occupied;
use super::grid::{ObjGrid, Pt};
use super::{Cat, OrdMap, Role};
use crate::order::{Key, sort_key};
use crate::{Error, Expr, Result};

/// The drawer's settings.
#[derive(Clone, Debug)]
pub struct Settings {
    pub unit: String,
    pub default_curving_amount: i64,
    pub default_curving_step: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            unit: "mm".into(),
            default_curving_amount: 3,
            default_curving_step: 4,
        }
    }
}

/// The LaTeX of an object, and of a morphism name (as a `Symbol`).
pub trait Latex {
    fn object(&self, e: &Expr) -> Result<String>;
    fn name(&self, name: &str) -> Result<String>;
}

/// Where each object is on the grid.
pub(super) struct Coords(HashMap<Expr, Pt>);

impl Coords {
    fn new(grid: &ObjGrid) -> Coords {
        let mut m = HashMap::new();
        for (pt, c) in grid.cells() {
            if occupied(c) {
                m.insert(c.clone().unwrap(), pt);
            }
        }
        Coords(m)
    }

    pub(super) fn at(&self, e: &Expr) -> Result<Pt> {
        self.0
            .get(e)
            .copied()
            .ok_or_else(|| Error::Key(format!("{e}")))
    }
}

pub(super) type Arrows = OrdMap<Expr, ArrowString>;

/// The arrows decided so far, with the ends of their morphisms.
pub(super) struct Placed {
    pub arrows: Arrows,
    pub ends: Vec<(Expr, Expr)>,
}

fn repeat(times: i64, more: &str, less: &str) -> String {
    if times > 0 {
        more.repeat(times as usize)
    } else {
        less.repeat((-times) as usize)
    }
}

impl Cat<'_> {
    /// `XypicDiagramDrawer.draw(diagram, grid, masked, diagram_format)`:
    /// `objects` are those of the diagram, `morphisms` those of the grid
    /// with their properties. `format` applies the arrow formatters to the
    /// arrow of a morphism with the given properties.
    #[allow(clippy::too_many_arguments)]
    pub fn xypic_draw(
        &self,
        settings: &Settings,
        objects: &[Expr],
        grid: &ObjGrid,
        morphisms: &OrdMap<Expr, Expr>,
        masked: &[Expr],
        diagram_format: &str,
        latex: &dyn Latex,
        format: &mut dyn FnMut(&mut ArrowString, &Expr) -> Result<()>,
    ) -> Result<String> {
        self.xypic_draw_live(
            &|| Ok(settings.clone()),
            objects,
            grid,
            morphisms,
            masked,
            diagram_format,
            latex,
            format,
        )
    }

    /// Drawing with settings read for each arrow, so formatter mutations
    /// affect subsequent arrows rather than a stale receiver snapshot.
    #[allow(clippy::too_many_arguments)]
    pub fn xypic_draw_live(
        &self,
        settings: &dyn Fn() -> Result<Settings>,
        objects: &[Expr],
        grid: &ObjGrid,
        morphisms: &OrdMap<Expr, Expr>,
        masked: &[Expr],
        diagram_format: &str,
        latex: &dyn Latex,
        format: &mut dyn FnMut(&mut ArrowString, &Expr) -> Result<()>,
    ) -> Result<String> {
        let coords = Coords::new(grid);
        let mut order: Vec<(Key, Expr, Expr)> = vec![];
        for (m, props) in morphisms.iter() {
            if masked.contains(m) {
                continue;
            }
            order.push((self.arrow_key(m, &coords)?, m.clone(), props.clone()));
        }
        order.sort_by(|a, b| a.0.cmp(&b.0));
        let mut placed = Placed {
            arrows: Arrows::new(),
            ends: vec![],
        };
        for (_, m, props) in &order {
            let mut a = self.arrow(&settings()?, grid, m, &mut placed, &coords, latex)?;
            format(&mut a, props)?;
            let ends = (self.domain(m)?, self.codomain(m)?);
            if !placed.arrows.contains_key(m) {
                placed.ends.push(ends);
            }
            placed.arrows.insert(m.clone(), a);
        }
        space::push_labels_out(&mut placed.arrows, &placed.ends, grid, &coords)?;
        // The arrows of each object, in drawing order.
        let mut outgoing: HashMap<Expr, Vec<Expr>> =
            objects.iter().map(|o| (o.clone(), vec![])).collect();
        for (_, m, _) in &order {
            let dom = self.domain(m)?;
            outgoing
                .get_mut(&dom)
                .ok_or_else(|| Error::Key(format!("{dom}")))?
                .push(m.clone());
        }
        let mut s = format!("\\xymatrix{diagram_format}{{\n");
        for (i, row) in grid.rows().iter().enumerate() {
            for (j, c) in row.iter().enumerate() {
                if let Some(obj) = c.as_ref().filter(|_| occupied(c)) {
                    s += &latex.object(obj)?;
                    s += " ";
                    let arrows = outgoing
                        .get(obj)
                        .ok_or_else(|| Error::Key(format!("{obj}")))?;
                    for m in arrows {
                        s += &placed.arrows.get(m).unwrap().render()?;
                        s += " ";
                    }
                }
                if j + 1 < grid.width() {
                    s += "& ";
                }
            }
            if i + 1 < grid.height() {
                s += "\\\\";
            }
            s += "\n";
        }
        s += "}\n";
        Ok(s)
    }

    /// The drawing order: straight arrows by length, then diagonals, then
    /// loops (so that a loop knows where the other arrows are).
    fn arrow_key(&self, m: &Expr, coords: &Coords) -> Result<Key> {
        let (dom, cod) = (self.domain(m)?, self.codomain(m)?);
        let ((i, j), (ti, tj)) = (coords.at(&dom)?, coords.at(&cod)?);
        let (class, dist) = if dom == cod {
            (3, 0)
        } else if ti == i {
            (1, (tj - j).abs())
        } else if tj == j {
            (1, (ti - i).abs())
        } else {
            (2, 0)
        };
        Ok(Key::Tuple(
            vec![Key::Int(class), Key::Int(dist), sort_key(m)].into(),
        ))
    }

    /// The arrow of `m`, given those placed before.
    fn arrow(
        &self,
        settings: &Settings,
        grid: &ObjGrid,
        m: &Expr,
        placed: &mut Placed,
        coords: &Coords,
        latex: &dyn Latex,
    ) -> Result<ArrowString> {
        let (dom, cod) = (self.domain(m)?, self.codomain(m)?);
        let ((i, j), (ti, tj)) = (coords.at(&dom)?, coords.at(&cod)?);
        let (di, dj) = (ti - i, tj - j);
        let (mut curving, mut label_pos, mut loop_start, mut loop_end) = ("", "^", "", "");
        if di == 0 && dj == 0 {
            [curving, label_pos, loop_start, loop_end] =
                placement::looping(i, j, grid, placed, coords)?;
        } else if di == 0 && (j - tj).abs() > 1 {
            curving = placement::horizontal(i, j, tj, grid, placed, coords)?;
            label_pos = curving;
        } else if dj == 0 && (i - ti).abs() > 1 {
            curving = placement::vertical(i, j, ti, grid, placed, coords)?;
            label_pos = curving;
        }
        // Arrows between the same objects curve more and more.
        let same_ends = |e: &(Expr, Expr)| (e.0 == dom && e.1 == cod) || (e.0 == cod && e.1 == dom);
        let count = placed.ends.iter().filter(|e| same_ends(e)).count() as i64;
        let mut amount = None;
        if !curving.is_empty() {
            amount = Some(settings.default_curving_amount + count * settings.default_curving_step);
        } else if count > 0 {
            curving = "^";
            let filtered = placed
                .ends
                .iter()
                .zip(placed.arrows.items())
                .filter(|(e, (_, a))| e.0 == dom && e.1 == cod && a.curving == curving)
                .count() as i64;
            amount =
                Some(settings.default_curving_amount + filtered * settings.default_curving_step);
        }
        let label = match self.role(m) {
            Some(Role::Identity) => {
                let obj = grid
                    .get(i, j)?
                    .clone()
                    .ok_or_else(|| Error::InvalidArgument("empty cell".into()))?;
                format!("id_{{%s}}{}", latex.object(&obj)?)
            }
            Some(Role::Composite) => {
                let mut names = vec![];
                for c in self.components(m).iter().rev() {
                    names.push(latex.name(self.name(c)?)?);
                }
                names.join("\\circ ")
            }
            Some(Role::Named) => latex.name(self.name(m)?)?,
            _ => String::new(),
        };
        Ok(ArrowString::new(
            &settings.unit,
            curving,
            amount,
            loop_start,
            loop_end,
            &repeat(dj, "r", "l"),
            &repeat(di, "d", "u"),
            label_pos,
            &label,
        ))
    }
}
