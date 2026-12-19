//! `LagrangesMethod.form_lagranges_equations` and the matrices it exposes
//! (`mass_matrix`, `forcing`, `mass_matrix_full`, `forcing_full`), in the
//! order of SymPy's code (so the same expressions are built).
//!
//! The steps are separate so a binding can store each term as SymPy's
//! code stores it; [`lagranges_equations`] runs them all over the
//! engine's own [`crate::vector::FrameGraph`]. The generalized-force term runs over a
//! [`Kane`] implementation (the load list parsed as `KanesMethod` parses
//! it).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::CalculusContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
mod linearizer;
mod native;

use super::kane::Kane;
use crate::function::FunctionHead;
use crate::matrix_data::Matrix;
use crate::vector::kinematics::diff;
use crate::{Context, Expr, Result};

pub use linearizer::{LinearizerState, linearizer_inputs};
pub use native::{LagrangeEquations, lagranges_equations};

/// `M.diff(t)`: each stored entry differentiated.
pub fn matrix_diff(c: &Context, m: &Matrix, t: &Expr) -> Result<Matrix> {
    let zero = c.zero();
    let data = m
        .data
        .iter()
        .map(|e| {
            if *e == zero {
                Ok(zero.clone())
            } else {
                c.derivative(e, &[(t.clone(), c.one())], true)
            }
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Matrix::new(m.rows, m.cols, data))
}

/// `M.subs({k: 0 for k in keys})`.
pub fn matrix_subs_zero(c: &Context, m: &Matrix, keys: &[Expr]) -> Result<Matrix> {
    let map: Vec<(Expr, Expr)> = keys.iter().map(|k| (k.clone(), c.zero())).collect();
    let zero = c.zero();
    let data = m
        .data
        .iter()
        .map(|e| {
            if *e == zero {
                Ok(zero.clone())
            } else {
                c.subs_dict(e, &map)
            }
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Matrix::new(m.rows, m.cols, data))
}

/// `a - b` of matrices (`a + (-b)`).
fn sub(c: &Context, a: &Matrix, b: &Matrix) -> Matrix {
    c.matrix_add(a, &c.matrix_neg(b))
}

pub(super) fn column(v: &[Expr]) -> Matrix {
    Matrix::new(v.len(), 1, v.to_vec())
}

/// `_term1` and `_term2` of `l` (`_L`, `Matrix([L])`):
/// `l.jacobian(qdots).diff(t).T` and `l.jacobian(q).T`.
pub fn kinetic_terms(
    c: &Context,
    l: &Matrix,
    q: &[Expr],
    qdots: &[Expr],
    t: &Expr,
) -> Result<(Matrix, Matrix)> {
    let term1 = c.matrix_jacobian(l, &column(qdots))?;
    let term1 = matrix_diff(c, &term1, t)?.transpose();
    let term2 = c.matrix_jacobian(l, &column(q))?.transpose();
    Ok((term1, term2))
}

/// The multiplier terms of the constraint equations.
#[derive(Clone, Debug)]
pub struct Constraints {
    /// `lam_vec`: `Matrix(dynamicsymbols('lam1:m+1'))`.
    pub lam_vec: Matrix,
    /// `lam_coeffs`: `-coneqs.jacobian(qdots)`.
    pub lam_coeffs: Matrix,
    /// `_term3`: `lam_coeffs.T * lam_vec`.
    pub term3: Matrix,
    /// `_m_cd`: `coneqs.diff(t).jacobian(qdoubledots)`.
    pub m_cd: Matrix,
    /// `_f_cd`: `-coneqs.diff(t).subs({qdd: 0})`.
    pub f_cd: Matrix,
}

/// `dynamicsymbols(name)`: `Function(name)(t)`.
fn dynamicsymbol(c: &Context, name: &str, t: &Expr) -> Result<Expr> {
    c.apply(
        &FunctionHead::undefined(name, &[])?,
        std::slice::from_ref(t),
    )
}

/// The multiplier terms of the (non-empty) constraint column `coneqs`.
pub fn constraint_terms(
    c: &Context,
    coneqs: &Matrix,
    qdots: &[Expr],
    qdoubledots: &[Expr],
    t: &Expr,
) -> Result<Constraints> {
    let m = coneqs.data.len();
    let lams = (1..=m)
        .map(|i| dynamicsymbol(c, &format!("lam{i}"), t))
        .collect::<Result<Vec<_>>>()?;
    let lam_vec = column(&lams);
    let lam_coeffs = c.matrix_neg(&c.matrix_jacobian(coneqs, &column(qdots))?);
    let term3 = c.matrix_multiply(&lam_coeffs.transpose(), &lam_vec, None);
    let dc = matrix_diff(c, coneqs, t)?;
    let m_cd = c.matrix_jacobian(&dc, &column(qdoubledots))?;
    let f_cd = c.matrix_neg(&matrix_subs_zero(c, &dc, qdoubledots)?);
    Ok(Constraints {
        lam_vec,
        lam_coeffs,
        term3,
        m_cd,
        f_cd,
    })
}

/// `_term4`: for each `qd`, `sum(v.diff(qd, N).dot(f) for (v, f) in
/// zip(*_f_list_parser(forcelist, N)))`, the loads parsed for each `qd`.
pub fn forcing_term<K: Kane>(
    k: &mut K,
    inertial: &K::Frame,
    loads: &K::Loads,
    qdots: &[Expr],
) -> Result<Matrix, K::Err> {
    let c = k.context();
    let mut out = Vec::with_capacity(qdots.len());
    for qd in qdots {
        let (vels, forces) = k.parse_loads(loads, inertial)?;
        let mut sum = c.zero();
        for (v, f) in vels.iter().zip(&forces) {
            k.check_frame(inertial)?;
            let d = diff(k, v, qd, inertial, true)?;
            let d = k.v_dot(&d, f)?;
            sum = c.py_add(&sum, &d)?;
        }
        out.push(sum);
    }
    Ok(column(&out))
}

/// The equations of motion and their mass-matrix split.
#[derive(Clone, Debug)]
pub struct Eoms {
    /// `_m_d`: `(term1 - term2 - term4).jacobian(qdoubledots)`.
    pub m_d: Matrix,
    /// `_f_d`: `-(term1 - term2 - term4).subs({qdd: 0})`.
    pub f_d: Matrix,
    /// `eom`: `term1 - term2 - term4 - term3`.
    pub eom: Matrix,
}

/// The last step of `form_lagranges_equations`.
pub fn finish(
    c: &Context,
    term1: &Matrix,
    term2: &Matrix,
    term3: &Matrix,
    term4: &Matrix,
    qdoubledots: &[Expr],
) -> Result<Eoms> {
    let without = sub(c, &sub(c, term1, term2), term4);
    let m_d = c.matrix_jacobian(&without, &column(qdoubledots))?;
    let f_d = c.matrix_neg(&matrix_subs_zero(c, &without, qdoubledots)?);
    let eom = sub(c, &without, term3);
    Ok(Eoms { m_d, f_d, eom })
}

/// `mass_matrix`: `_m_d`, joined by `lam_coeffs.T` with constraints.
pub fn mass_matrix(m_d: &Matrix, lam_coeffs: Option<&Matrix>) -> Result<Matrix> {
    match lam_coeffs {
        Some(l) => Ok(m_d.row_join(&l.transpose())?),
        None => Ok(m_d.clone()),
    }
}

/// `forcing_full`: `qdots` over `forcing` (over `_f_cd` with
/// constraints).
pub fn forcing_full(qdots: &Matrix, forcing: &Matrix, f_cd: Option<&Matrix>) -> Result<Matrix> {
    let f = qdots.col_join(forcing)?;
    match f_cd {
        Some(f_cd) => Ok(f.col_join(f_cd)?),
        None => Ok(f),
    }
}

/// `mass_matrix_full` of `n` coordinates and `m` constraints: `[I, 0;
/// 0, mass_matrix]` (and `[0, _m_cd, 0]` with constraints).
pub fn mass_matrix_full(
    c: &Context,
    n: usize,
    m: usize,
    mass_matrix: &Matrix,
    m_cd: Option<&Matrix>,
) -> Result<Matrix> {
    let r1 = Matrix::eye(c, n).row_join(&Matrix::zeros(c, n, n + m))?;
    let r2 = Matrix::zeros(c, n, n).row_join(mass_matrix)?;
    let full = r1.col_join(&r2)?;
    match m_cd {
        Some(m_cd) => {
            let r3 = Matrix::zeros(c, m, n)
                .row_join(m_cd)?
                .row_join(&Matrix::zeros(c, m, m))?;
            Ok(full.col_join(&r3)?)
        }
        None => Ok(full),
    }
}
