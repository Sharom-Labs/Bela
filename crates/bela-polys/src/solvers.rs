//! `sympy.polys.solvers`: linear systems of `PolyElement` equations
//! (`solve_lin_sys`) by row reduction of each connected component of the
//! unknowns, and the augmented matrix (`eqs_to_matrix`).
//!
//! Ported from SymPy 1.14 (`sympy/polys/solvers.py`), Copyright (c) SymPy
//! Development Team, BSD-3-Clause.

use std::sync::Arc;

use crate::domain::{Coef, Dom};
use crate::matrices::{DMError, DMat, Rep, rref};
use crate::rings::{PolyRing, SPoly};

/// An error of `solve_lin_sys`.
#[derive(Clone, Debug, PartialEq)]
pub enum LinSysError {
    /// `PolyNonlinearError`.
    Nonlinear,
    /// An error of the row reduction.
    Matrix(DMError),
}

impl From<DMError> for LinSysError {
    fn from(e: DMError) -> Self {
        LinSysError::Matrix(e)
    }
}

/// The value of an unknown: a ground element when the system has a unique
/// solution, else a polynomial in the free unknowns.
#[derive(Clone, Debug, PartialEq)]
pub enum LinSol {
    Ground(Coef),
    Poly(SPoly),
}

/// An equation `sum(c * gens[i]) + rhs`: the coefficients by unknown, in
/// the order of the equation's terms.
pub type LinEq = (Vec<(usize, Coef)>, Coef);

/// `eqs_to_matrix(eqs_coeffs, eqs_rhs, gens, domain)`: the rows
/// `[c_0, ..., c_{n-1}, -rhs]`.
pub fn eqs_to_matrix(eqs: &[LinEq], ngens: usize, k: &Dom) -> DMat {
    let rows: Vec<Vec<Coef>> = eqs
        .iter()
        .map(|(coeffs, rhs)| {
            let mut row = vec![k.zero(); ngens + 1];
            for (i, c) in coeffs {
                row[*i] = c.clone();
            }
            row[ngens] = k.neg(rhs);
            row
        })
        .collect();
    DMat::new(rows, eqs.len(), ngens + 1, k.clone())
}

/// `solve_lin_sys(eqs, ring)` (raw): the solution by unknown (an index
/// of `ring.gens`), or `None` for an inconsistent system.
pub fn solve_lin_sys(
    eqs: &[SPoly],
    ring: &Arc<PolyRing>,
) -> Result<Option<Vec<(usize, LinSol)>>, LinSysError> {
    let k = &ring.dom;
    let n = ring.ngens();
    let mut lin: Vec<LinEq> = vec![];
    for eq in eqs {
        let mut rhs = k.zero();
        let mut coeffs = vec![];
        // `dict(eq)` iterates the terms as the element stores them.
        for (m, c) in eq.ordered_terms() {
            match m.iter().sum::<usize>() {
                0 => rhs = c,
                1 => coeffs.push((m.iter().position(|&e| e == 1).unwrap(), c)),
                _ => return Err(LinSysError::Nonlinear),
            }
        }
        if coeffs.is_empty() {
            if rhs.is_zero() {
                continue;
            }
            return Ok(None);
        }
        lin.push((coeffs, rhs));
    }
    // `connected_components((V, E))`, E joining consecutive unknowns.
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(parent: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while parent[r] != r {
            r = parent[r];
        }
        parent[i] = r;
        r
    }
    for (coeffs, _) in &lin {
        for w in coeffs.windows(2) {
            let (a, b) = (find(&mut parent, w[0].0), find(&mut parent, w[1].0));
            if a != b {
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    let mut comps: Vec<(usize, Vec<LinEq>)> = vec![];
    for i in 0..n {
        let r = find(&mut parent, i);
        if !comps.iter().any(|(c, _)| *c == r) {
            comps.push((r, vec![]));
        }
    }
    for eq in lin {
        let r = find(&mut parent, eq.0[0].0);
        comps
            .iter_mut()
            .find(|(c, _)| *c == r)
            .expect("a component")
            .1
            .push(eq);
    }
    let mut sol = vec![];
    for (_, sub) in comps {
        match solve_component(&sub, ring)? {
            Some(s) => sol.extend(s),
            None => return Ok(None),
        }
    }
    Ok(Some(sol))
}

/// `_solve_lin_sys_component(eqs_coeffs, eqs_rhs, ring)`.
fn solve_component(
    eqs: &[LinEq],
    ring: &Arc<PolyRing>,
) -> Result<Option<Vec<(usize, LinSol)>>, LinSysError> {
    let n = ring.ngens();
    let matrix = Rep::Dense(eqs_to_matrix(eqs, n, &ring.dom));
    let (echelon, pivots) = rref::rref(&matrix, "auto")?;
    if pivots.last() == Some(&n) {
        return Ok(None);
    }
    let rows = echelon.to_dense().a;
    if pivots.len() == n {
        return Ok(Some(
            rows.into_iter()
                .take(n)
                .enumerate()
                .map(|(i, r)| (i, LinSol::Ground(r[n].clone())))
                .collect(),
        ));
    }
    let mut sols = vec![];
    for (i, &p) in pivots.iter().enumerate() {
        let mut v = SPoly::ground(ring, rows[i][n].clone());
        for (j, c) in rows[i].iter().enumerate().take(n).skip(p + 1) {
            if !c.is_zero() {
                v = v.sub(&SPoly::generator(ring, j).mul_ground(c));
            }
        }
        sols.push((p, LinSol::Poly(v)));
    }
    Ok(Some(sols))
}
