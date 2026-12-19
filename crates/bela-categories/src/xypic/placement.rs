//! How each arrow is drawn: loops curve into the freest quadrant, and
//! straight arrows passing over objects curve to the side fewer arrows of
//! those objects stick out to.

use super::{Coords, Placed};
use crate::grid::ObjGrid;
use crate::grid::triangles::occupied;
use crate::{Expr, Result};

/// `(curving, label position, looping start, looping end)` of a loop at
/// `(i, j)`.
pub(super) fn looping(
    i: i64,
    j: i64,
    grid: &ObjGrid,
    placed: &Placed,
    coords: &Coords,
) -> Result<[&'static str; 4]> {
    let mut quadrant = [0usize; 4];
    let obj = grid.get(i, j)?.clone();
    for (k, (dom, cod)) in placed.ends.iter().enumerate() {
        let a = &placed.arrows.items()[k].1;
        if Some(dom) == obj.as_ref() && Some(cod) == obj.as_ref() {
            // Another loop: its quadrant is taken.
            match (a.looping_start.as_str(), a.looping_end.as_str()) {
                ("r", "u") => quadrant[0] += 1,
                ("u", "l") => quadrant[1] += 1,
                ("l", "d") => quadrant[2] += 1,
                ("d", "r") => quadrant[3] += 1,
                _ => {}
            }
            continue;
        }
        let (end, goes_out) = if Some(dom) == obj.as_ref() {
            (coords.at(cod)?, true)
        } else if Some(cod) == obj.as_ref() {
            (coords.at(dom)?, false)
        } else {
            continue;
        };
        let (d_i, d_j) = (end.0 - i, end.1 - j);
        let curving = a.curving.as_str();
        // A straight arrow counts in the quadrants on both of its sides.
        let mut count = |first: usize, second: usize| match curving {
            "^" => quadrant[first] += 1,
            "_" => quadrant[second] += 1,
            "" => {
                quadrant[first] += 1;
                quadrant[second] += 1;
            }
            _ => {}
        };
        if d_i != 0 && d_j != 0 {
            let q = match (d_i > 0, d_j > 0) {
                (true, true) => 0,
                (true, false) => 1,
                (false, false) => 2,
                (false, true) => 3,
            };
            quadrant[q] += 1;
        } else if d_i == 0 {
            // (upper, lower)
            match (d_j > 0, goes_out) {
                (true, true) => count(0, 3),
                (true, false) => count(3, 0),
                (false, true) => count(2, 1),
                (false, false) => count(1, 2),
            }
        } else {
            // (left, right)
            match (d_i < 0, goes_out) {
                (true, true) => count(1, 0),
                (true, false) => count(0, 1),
                (false, true) => count(3, 2),
                (false, false) => count(2, 3),
            }
        }
    }
    let mut freest = 0;
    for q in 0..4 {
        if quadrant[q] < quadrant[freest] {
            freest = q;
        }
    }
    let (s, e) = [("r", "u"), ("u", "l"), ("l", "d"), ("d", "r")][freest];
    Ok(["", "^", s, e])
}

/// The arrows of the objects strictly between two cells of a row (or a
/// column): those sticking out on each side, and the straight ones along
/// the row (or column).
fn crossing(
    between: Vec<Option<Expr>>,
    placed: &Placed,
    coords: &Coords,
    side: impl Fn((i64, i64)) -> std::cmp::Ordering,
) -> Result<(usize, usize, Vec<usize>)> {
    let (mut before, mut after, mut straight) = (0, 0, vec![]);
    for obj in between.iter().filter(|c| occupied(c)).flatten() {
        for (k, (dom, cod)) in placed.ends.iter().enumerate() {
            let end = if dom == obj {
                coords.at(cod)?
            } else if cod == obj {
                coords.at(dom)?
            } else {
                continue;
            };
            match side(end) {
                std::cmp::Ordering::Greater => after += 1,
                std::cmp::Ordering::Less => before += 1,
                std::cmp::Ordering::Equal => {
                    if placed.arrows.items()[k].1.curving.is_empty() {
                        straight.push(k);
                    }
                }
            }
        }
    }
    Ok((before, after, straight))
}

/// `(curving, label position)` of a horizontal arrow from `(i, j)` to
/// `(i, target_j)` over other objects; the straight horizontal arrows over
/// those objects get their labels on the other side, for good.
pub(super) fn horizontal(
    i: i64,
    j: i64,
    target_j: i64,
    grid: &ObjGrid,
    placed: &mut Placed,
    coords: &Coords,
) -> Result<&'static str> {
    let backwards = target_j < j;
    let (start, end) = if backwards {
        (target_j, j)
    } else {
        (j, target_j)
    };
    let mut between = vec![];
    for k in start + 1..end {
        between.push(grid.get(i, k)?.clone());
    }
    let (up, down, straight) = crossing(between, placed, coords, |e| e.0.cmp(&i))?;
    // Curve away from the side more arrows stick out to.
    let curve_up = up < down;
    let curving = if curve_up != backwards { "^" } else { "_" };
    for k in straight {
        let (dom, cod) = placed.ends[k].clone();
        let left_to_right = coords.at(&dom)?.1 < coords.at(&cod)?.1;
        let a = placed.arrows.value_mut(k);
        a.label_position = if left_to_right == curve_up { "_" } else { "^" }.into();
        a.forced_label_position = true;
    }
    Ok(curving)
}

/// `(curving, label position)` of a vertical arrow from `(i, j)` to
/// `(target_i, j)` over other objects, as for horizontal ones.
pub(super) fn vertical(
    i: i64,
    j: i64,
    target_i: i64,
    grid: &ObjGrid,
    placed: &mut Placed,
    coords: &Coords,
) -> Result<&'static str> {
    let backwards = target_i < i;
    let (start, end) = if backwards {
        (target_i, i)
    } else {
        (i, target_i)
    };
    let mut between = vec![];
    for k in start + 1..end {
        between.push(grid.get(k, j)?.clone());
    }
    let (left, right, straight) = crossing(between, placed, coords, |e| e.1.cmp(&j))?;
    let curve_right = left < right;
    let curving = if curve_right != backwards { "_" } else { "^" };
    for k in straight {
        let (dom, cod) = placed.ends[k].clone();
        let top_to_bottom = coords.at(&dom)?.0 < coords.at(&cod)?.0;
        let a = placed.arrows.value_mut(k);
        a.label_position = if top_to_bottom == curve_right {
            "^"
        } else {
            "_"
        }
        .into();
        a.forced_label_position = true;
    }
    Ok(curving)
}
