//! Implicit curves and regions by interval subdivision of a box. A cell is
//! discarded only when interval arithmetic proves the relation fails at
//! every point of it, so no solution, however thin, is lost.

use super::interval::{Defined, Iv};
use super::tape::Tape;

/// The state of one raster cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Cell {
    /// Proved: the relation fails (or is undefined) at every point.
    Outside = 0,
    /// Proved: the relation holds at every point.
    Inside = 1,
    /// Undecided at the finest resolution: the curve, or a region's edge.
    Boundary = 2,
    /// Undecided at the finest resolution, with an unbounded enclosure
    /// (often a pole rather than a solution).
    Uncertain = 3,
}

/// A square raster of `n` by `n` cells over `x` by `y`, by row (y).
#[derive(Clone, Debug)]
pub struct Region {
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub n: usize,
    pub cells: Vec<Cell>,
}

/// What decides a box.
pub enum Test<'a> {
    /// An equation: the zero set of `f`.
    Zero(&'a Tape),
    /// A Boolean expression (inequalities and their combinations).
    Holds(&'a Tape),
}

fn decide(test: &Test<'_>, b: &[Iv; 2], regs: &mut Vec<Iv>) -> Option<Cell> {
    match test {
        Test::Zero(f) => {
            let v = f.eval_box(b, regs);
            if v.defined == Defined::Nowhere || v.lo > 0.0 || v.hi < 0.0 {
                Some(Cell::Outside)
            } else {
                None
            }
        }
        Test::Holds(f) => {
            let v = f.eval_box(b, regs);
            if v.is_true() {
                Some(Cell::Inside)
            } else if v.is_false() {
                Some(Cell::Outside)
            } else {
                None
            }
        }
    }
}

fn finest(test: &Test<'_>, b: &[Iv; 2], regs: &mut Vec<Iv>) -> Cell {
    match test {
        Test::Zero(f) => {
            let v = f.eval_box(b, regs);
            if v.lo.is_finite() && v.hi.is_finite() {
                Cell::Boundary
            } else {
                Cell::Uncertain
            }
        }
        Test::Holds(_) => Cell::Boundary,
    }
}

/// Subdivide `x` by `y` down to an `n` by `n` raster (`n` is rounded up to
/// a power of two).
pub fn region(test: &Test<'_>, x: [f64; 2], y: [f64; 2], n: usize) -> Region {
    let n = n.clamp(2, 4096).next_power_of_two();
    let mut cells = vec![Cell::Outside; n * n];
    let mut regs = Vec::new();
    // (column, row, size in cells)
    let mut stack = vec![(0usize, 0usize, n)];
    let at = |[lo, hi]: [f64; 2], i: usize| lo + (hi - lo) * i as f64 / n as f64;
    while let Some((i, j, size)) = stack.pop() {
        let b = [
            Iv::new(at(x, i), at(x, i + size)),
            Iv::new(at(y, j), at(y, j + size)),
        ];
        let state = match decide(test, &b, &mut regs) {
            Some(state) => state,
            None if size == 1 => finest(test, &b, &mut regs),
            None => {
                let h = size / 2;
                stack.extend([(i, j, h), (i + h, j, h), (i, j + h, h), (i + h, j + h, h)]);
                continue;
            }
        };
        if state != Cell::Outside {
            for row in j..j + size {
                cells[row * n + i..row * n + i + size].fill(state);
            }
        }
    }
    Region { x, y, n, cells }
}
