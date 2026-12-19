//! `LagrangesMethod.to_linearizer`: the `Linearizer`'s arguments.
use super::matrix_diff;
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Expr, Result};

/// The state of a `LagrangesMethod` its `to_linearizer` reads.
pub struct LinearizerState<'a> {
    pub q: &'a Matrix,
    pub qdots: &'a Matrix,
    pub lam_vec: &'a Matrix,
    pub hol_coneqs: &'a Matrix,
    pub coneqs: &'a Matrix,
    pub term1: &'a Matrix,
    pub term2: &'a Matrix,
    pub term3: &'a Matrix,
    pub term4: &'a Matrix,
}

/// `LagrangesMethod.to_linearizer(q_ind, qd_ind, q_dep, qd_dep)`: the
/// `Linearizer`'s arguments (`q_ind` .. `qd_dep` as `Matrix(v)`, or
/// `Matrix()` for none).
pub fn linearizer_inputs(
    c: &Context,
    t: &Expr,
    s: &LinearizerState<'_>,
    q_i: Matrix,
    u_i: Matrix,
    q_d: Matrix,
    u_d: Matrix,
) -> Result<crate::mechanics::linearize::Inputs> {
    use crate::mechanics::linearize::{Inputs, add, stack};
    let u = s.qdots;
    let du = matrix_diff(c, u, t)?;
    let fa = matrix_diff(c, s.coneqs, t)?;
    let f2 = s.term1.clone();
    let f3 = c.matrix_neg(&add(c, s.term2, s.term4)?);
    let f4 = c.matrix_neg(s.term3);
    let len = |m: &Matrix| m.rows * m.cols;
    if len(&q_d) != len(s.hol_coneqs) || len(&u_d) != len(s.coneqs) {
        return Err(crate::Error::InvalidArgument(format!(
            "Must supply {} dependent coordinates, and {} dependent speeds",
            len(s.hol_coneqs),
            len(s.coneqs)
        )));
    }
    let same =
        |a: &[Expr], b: &[Expr]| a.iter().all(|e| b.contains(e)) && b.iter().all(|e| a.contains(e));
    if !same(&stack(&[&q_i, &q_d])?.data, &s.q.data) {
        return Err(crate::Error::InvalidArgument(
            "Must partition q into q_ind and q_dep, with no extra or missing symbols.".into(),
        ));
    }
    if !same(&stack(&[&u_i, &u_d])?.data, &u.data) {
        return Err(crate::Error::InvalidArgument(
            "Must partition qd into qd_ind and qd_dep, with no extra or missing symbols.".into(),
        ));
    }
    let ins = stack(&[s.q, u, &du, s.lam_vec])?.data;
    let mut r: Vec<Expr> = Vec::new();
    for e in crate::mechanics::native::dynamicsymbols(c, &f3.data, t) {
        if !ins.contains(&e) && !r.contains(&e) {
            r.push(e);
        }
    }
    r.sort_by_cached_key(crate::order::sort_key);
    for i in &r {
        let d = c.derivative(i, &[(t.clone(), c.one())], true)?;
        if r.contains(&d) {
            return Err(crate::Error::InvalidArgument(
                "Cannot have derivatives of specified                                  quantities when linearizing forcing terms."
                    .into(),
            ));
        }
    }
    let n = r.len();
    Ok(Inputs {
        f: [
            u.clone(),
            c.matrix_neg(u),
            f2,
            f3,
            f4,
            s.hol_coneqs.clone(),
            s.coneqs.clone(),
            fa,
        ],
        q: s.q.clone(),
        u: u.clone(),
        q_i,
        q_d,
        u_i,
        u_d,
        r: Matrix::new(n, usize::from(n > 0), r),
        lams: s.lam_vec.clone(),
    })
}
