//! The free space on the two sides of a straight arrow, and the labels of
//! the arrows on the outside of the picture put on their outer side.

use super::{Arrows, Coords};
use crate::grid::ObjGrid;
use crate::grid::triangles::occupied;
use crate::{Expr, Result};

fn cell(grid: &ObjGrid, i: i64, j: i64) -> Result<bool> {
    Ok(occupied(grid.get(i, j)?))
}

fn span(a: i64, b: i64) -> std::ops::RangeInclusive<i64> {
    if a < b { a..=b } else { b..=a }
}

/// `(free above, free below, backwards)` for a horizontal arrow. "Free
/// above" is SymPy's test, which asks for every cell above to be taken.
fn horizontal(dom_i: i64, dom_j: i64, cod_j: i64, grid: &ObjGrid) -> Result<(bool, bool, bool)> {
    let backwards = dom_j >= cod_j;
    let mut up = true;
    if dom_i != 0 {
        for j in span(dom_j, cod_j) {
            up &= cell(grid, dom_i - 1, j)?;
        }
    }
    let mut down = true;
    if dom_i != grid.height() as i64 - 1 {
        for j in span(dom_j, cod_j) {
            down &= !cell(grid, dom_i + 1, j)?;
        }
    }
    Ok((up, down, backwards))
}

/// `(free on the left, free on the right, backwards)` for a vertical
/// arrow.
fn vertical(dom_i: i64, cod_i: i64, dom_j: i64, grid: &ObjGrid) -> Result<(bool, bool, bool)> {
    let backwards = dom_i >= cod_i;
    let mut left = true;
    if dom_j != 0 {
        for i in span(dom_i, cod_i) {
            left &= !cell(grid, i, dom_j - 1)?;
        }
    }
    let mut right = true;
    if dom_j != grid.width() as i64 - 1 {
        for i in span(dom_i, cod_i) {
            right &= !cell(grid, i, dom_j + 1)?;
        }
    }
    Ok((left, right, backwards))
}

/// `(free above, free below, backwards)` for a diagonal arrow: a cell of
/// the rectangle the arrow spans is above it when the slope from the start
/// to it is smaller than the arrow's, below when it is larger.
fn diagonal(dom: (i64, i64), cod: (i64, i64), grid: &ObjGrid) -> Result<(bool, bool, bool)> {
    let ((di, dj), (ci, cj)) = (dom, cod);
    let (start, end, backwards) = if (di < ci) == (dj < cj) {
        // Top-left to bottom-right, or back.
        if di < ci {
            (dom, cod, false)
        } else {
            (cod, dom, true)
        }
    } else if di < ci {
        (dom, cod, true)
    } else {
        (cod, dom, false)
    };
    let alpha = (end.0 - start.0) as f64 / (end.1 - start.1) as f64;
    let (mut up, mut down) = (true, true);
    'rows: for i in span(start.0, end.0) {
        for j in span(start.1, end.1) {
            if !up && !down {
                break 'rows;
            }
            if (i, j) == start {
                continue;
            }
            let alpha1 = if j == start.1 {
                None
            } else {
                Some((i - start.0) as f64 / (j - start.1) as f64)
            };
            if cell(grid, i, j)? {
                match alpha1 {
                    None => down = false,
                    Some(a) if a.abs() > alpha.abs() => down = false,
                    Some(a) if a.abs() < alpha.abs() => up = false,
                    _ => {}
                }
            }
        }
    }
    Ok((up, down, backwards))
}

/// Put the label of each straight arrow on its freer side, unless it is
/// curved, a loop, or its position was fixed.
pub(super) fn push_labels_out(
    arrows: &mut Arrows,
    ends: &[(Expr, Expr)],
    grid: &ObjGrid,
    coords: &Coords,
) -> Result<()> {
    for (k, (dom, cod)) in ends.iter().enumerate() {
        let a = &arrows.items()[k].1;
        if !a.curving.is_empty() || a.forced_label_position || dom == cod {
            continue;
        }
        let (d, c) = (coords.at(dom)?, coords.at(cod)?);
        let (free1, free2, backwards, mut pos) = if d.0 == c.0 {
            let (u, w, b) = horizontal(d.0, d.1, c.1, grid)?;
            (u, w, b, ("^", "_"))
        } else if d.1 == c.1 {
            let (l, r, b) = vertical(d.0, c.0, d.1, grid)?;
            (l, r, b, ("_", "^"))
        } else {
            let (u, w, b) = diagonal(d, c, grid)?;
            (u, w, b, ("^", "_"))
        };
        if backwards {
            pos = (pos.1, pos.0);
        }
        let a = arrows.value_mut(k);
        if free1 && !free2 {
            a.label_position = pos.0.into();
        } else if free2 && !free1 {
            a.label_position = pos.1.into();
        }
    }
    Ok(())
}
