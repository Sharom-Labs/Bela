//! `Truss.solve` of `sympy.physics.continuum_mechanics.truss`: the method
//! of joints as one linear system, its solution's numerical noise cleared
//! relative to the smallest numeric load. The bindings keep the truss's
//! state (labels, dicts) and pass its nodes and members here in order.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::FunctionsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use crate::expr::{Func, Special};
use crate::{Compound, Error, Expr, Node, Result};

/// A node's support, `Truss.supports[label]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Pinned,
    Roller,
    /// Any other value given to `apply_support`: no reaction.
    Other,
}

/// A node of the truss, in `Truss.nodes` order.
#[derive(Clone, Debug)]
pub struct TrussNode {
    pub x: Expr,
    pub y: Expr,
    pub support: Option<Support>,
    /// `Truss.loads[label]`: `(magnitude, direction in degrees)`.
    pub loads: Vec<(Expr, Expr)>,
    /// The reaction symbols `R_<label>_x` and `R_<label>_y`, whose loads
    /// are the unknowns rather than applied loads.
    pub reaction_x: Expr,
    pub reaction_y: Expr,
}

/// `type(v) in [Symbol, Mul, Add]` (the exact classes).
fn symbolic_type(v: &Expr) -> bool {
    matches!(crate::order::class_name(v), "Symbol" | "Mul" | "Add")
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ContinuumTrussContext {
    /// `Truss.solve()`: the reactions of the supports in node order
    /// (`x` then `y` for a pinned support, `y` for a roller), then the
    /// internal forces of `members` (pairs of node indices, in
    /// `Truss.members` order).
    fn truss_solve(&self, nodes: &[TrussNode], members: &[(usize, usize)]) -> Result<Vec<Expr>>;
}

impl ContinuumTrussContext for crate::Context {
    fn truss_solve(&self, nodes: &[TrussNode], members: &[(usize, usize)]) -> Result<Vec<Expr>> {
        let count: usize = nodes
            .iter()
            .map(|n| match n.support {
                Some(Support::Pinned) => 2,
                Some(Support::Roller) => 1,
                _ => 0,
            })
            .sum();
        let n = nodes.len();
        if 2 * n != members.len() + count {
            return Err(Error::InvalidArgument(
                "The given truss cannot be solved".into(),
            ));
        }
        let zero = self.zero();
        let mut coeff = vec![vec![zero.clone(); 2 * n]; 2 * n];
        let mut load_matrix = vec![zero.clone(); 2 * n];
        let pi = self.special(Special::Pi);
        for (k, node) in nodes.iter().enumerate() {
            let row = 2 * k;
            for (mag, dir) in &node.loads {
                if *mag != node.reaction_x && *mag != node.reaction_y {
                    let angle = self.div(&self.mul([pi.clone(), dir.clone()])?, &self.int(180))?;
                    let c = self.mul([
                        mag.clone(),
                        self.func(Func::Cos, std::slice::from_ref(&angle))?,
                    ])?;
                    let s = self.mul([mag.clone(), self.func(Func::Sin, &[angle])?])?;
                    load_matrix[row] = self.sub(&load_matrix[row], &c)?;
                    load_matrix[row + 1] = self.sub(&load_matrix[row + 1], &s)?;
                }
            }
        }
        let one = self.one();
        let mut cols = 0;
        for (k, node) in nodes.iter().enumerate() {
            let row = 2 * k;
            match node.support {
                Some(Support::Pinned) => {
                    coeff[row][cols] = self.add([coeff[row][cols].clone(), one.clone()])?;
                    coeff[row + 1][cols + 1] =
                        self.add([coeff[row + 1][cols + 1].clone(), one.clone()])?;
                    cols += 2;
                }
                Some(Support::Roller) => {
                    coeff[row + 1][cols] = self.add([coeff[row + 1][cols].clone(), one.clone()])?;
                    cols += 1;
                }
                _ => {}
            }
        }
        let two = self.int(2);
        for &(si, ei) in members {
            let (s, e) = (&nodes[si], &nodes[ei]);
            let dx = self.pow(&self.sub(&s.x, &e.x)?, &two)?;
            let dy = self.pow(&self.sub(&s.y, &e.y)?, &two)?;
            let length = self.sqrt(&self.add([dx, dy])?)?;
            let hs = self.div(&self.sub(&e.x, &s.x)?, &length)?;
            let vs = self.div(&self.sub(&e.y, &s.y)?, &length)?;
            let he = self.div(&self.sub(&s.x, &e.x)?, &length)?;
            let ve = self.div(&self.sub(&s.y, &e.y)?, &length)?;
            for (r, v) in [
                (si * 2, hs),
                (si * 2 + 1, vs),
                (ei * 2, he),
                (ei * 2 + 1, ve),
            ] {
                coeff[r][cols] = self.add([coeff[r][cols].clone(), v])?;
            }
            cols += 1;
        }
        // `Matrix(coefficients)**-1 * Matrix(load_matrix)`.
        let m =
            crate::matrix_data::Matrix::new(2 * n, 2 * n, coeff.into_iter().flatten().collect());
        let inv = match self.matrix_pow_expr(&m, &self.int(-1), None)? {
            bela_matrix::MatrixPow::Matrix(inv) => inv,
            bela_matrix::MatrixPow::Unevaluated(_) => {
                return Err(Error::Unsupported("an unevaluated inverse".into()));
            }
        };
        let column = crate::matrix_data::Matrix::new(2 * n, 1, load_matrix);
        let mut forces = self.matrix_multiply(&inv, &column, None).data;
        // `min(min_load, mag)` over the numeric loads, from `inf`.
        let mut min_load = self.special(Special::Infinity);
        for node in nodes {
            for (mag, _) in &node.loads {
                if !symbolic_type(mag) && self.truss_lt(mag, &min_load)? {
                    min_load = mag.clone();
                }
            }
        }
        let tiny = self.float(1e-10);
        for f in forces.iter_mut() {
            if !symbolic_type(f) {
                let ratio = self.func(Func::Abs, &[self.div(f, &min_load)?])?;
                if self.truss_lt(&ratio, &tiny)? {
                    *f = self.zero();
                }
            }
        }
        Ok(forces)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ContinuumTrussContextInternal {
    /// `bool(a < b)`: a `TypeError` when undecided.
    fn truss_lt(&self, a: &Expr, b: &Expr) -> Result<bool>;
}

impl ContinuumTrussContextInternal for crate::Context {
    fn truss_lt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        let r = self.relational(Compound::StrictLessThan, a, b)?;
        match r.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => Err(Error::RelationalTruth(r)),
        }
    }
}
