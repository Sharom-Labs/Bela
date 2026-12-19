//! `KanesMethod.to_linearizer`: the `Linearizer`'s arguments, in the
//! order of SymPy's code (so the same expressions are built and the same
//! errors raised first).
use crate::matrix_data::Matrix;
use crate::mechanics::lagrange::matrix_diff;
use crate::mechanics::linearize::{Inputs, add, mul, stack, zeros};
use crate::mechanics::native::dynamicsymbols;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};

/// The `msubs(m, dict.fromkeys(keys, 0))` steps of `to_linearizer`.
pub trait ZeroSubs {
    /// The caller's error, which carries the engine's.
    type Err: From<Error>;
    /// `msubs(m, dict.fromkeys(keys, 0))`.
    fn zero_subs(&mut self, m: &Matrix, keys: &[Expr]) -> std::result::Result<Matrix, Self::Err>;
}

/// The engine's own [`ZeroSubs`]: the native `msubs`.
pub struct NativeZeroSubs;

impl ZeroSubs for NativeZeroSubs {
    type Err = Error;
    fn zero_subs(&mut self, m: &Matrix, keys: &[Expr]) -> Result<Matrix> {
        let c = m.data.first().map(Expr::context);
        let Some(c) = c else {
            return Ok(m.clone());
        };
        let map = keys.iter().map(|k| (k.clone(), c.zero())).collect();
        let data = super::super::msubs_native_many(&m.data, &map)?;
        Ok(Matrix::new(m.rows, m.cols, data))
    }
}

/// The state of a `KanesMethod` its `to_linearizer` reads (each matrix
/// as SymPy holds it; `fr` and `frstar` are `None` before
/// `kanes_equations`).
pub struct KaneLinearizerState<'a> {
    pub fr: Option<&'a Matrix>,
    pub frstar: Option<&'a Matrix>,
    pub f_h: &'a Matrix,
    pub f_nh: &'a Matrix,
    pub k_nh: &'a Matrix,
    pub f_dnh: &'a Matrix,
    pub k_dnh: &'a Matrix,
    pub f_k: &'a Matrix,
    pub k_ku: &'a Matrix,
    pub k_kqdot: &'a Matrix,
    pub k_d: &'a Matrix,
    pub f_d: &'a Matrix,
    pub q: &'a Matrix,
    pub u: &'a Matrix,
    pub qdot: &'a Matrix,
    pub udot: &'a Matrix,
    pub qdep: &'a Matrix,
    pub udep: &'a Matrix,
    pub uaux: &'a Matrix,
}

fn truthy(m: &Matrix) -> bool {
    m.rows * m.cols != 0
}

/// A list as the `Linearizer` takes it: `Matrix(v)`, or `Matrix()`.
fn column(v: Vec<Expr>) -> Matrix {
    let n = v.len();
    Matrix::new(n, usize::from(n > 0), v)
}

/// `v[:-k]` of a matrix's entries when `k` is not zero, else `v`.
fn independent(v: &Matrix, dep: &Matrix) -> Matrix {
    let k = dep.rows * dep.cols;
    if k == 0 {
        return v.clone();
    }
    let n = v.data.len().saturating_sub(k);
    column(v.data[..n].to_vec())
}

/// `find_dynamicsymbols(m, exclude)` is not empty.
fn has_dynamicsymbols(c: &Context, m: &Matrix, t: &Expr, exclude: &[Expr]) -> bool {
    dynamicsymbols(c, &m.data, t)
        .iter()
        .any(|e| !exclude.contains(e))
}

/// `KanesMethod.to_linearizer()`: the `Linearizer`'s arguments.
pub fn linearizer_inputs<S: ZeroSubs>(
    s: &mut S,
    c: &Context,
    t: &Expr,
    k: &KaneLinearizerState<'_>,
) -> std::result::Result<Inputs, S::Err> {
    let (Some(fr), Some(frstar)) = (k.fr, k.frstar) else {
        return Err(Error::InvalidArgument("Need to compute Fr, Fr* first.".into()).into());
    };
    let empty = || Matrix::new(0, 0, vec![]);
    let f_c = k.f_h.clone();
    let f_v = if truthy(k.f_nh) && truthy(k.k_nh) {
        add(c, k.f_nh, &mul(c, k.k_nh, k.u)?)?
    } else {
        empty()
    };
    let f_a = if truthy(k.f_dnh) && truthy(k.k_dnh) {
        add(c, k.f_dnh, &mul(c, k.k_dnh, k.udot)?)?
    } else {
        empty()
    };
    let qd_u = stack(&[k.qdot, k.u])?;
    let f_0 = add(
        c,
        &s.zero_subs(k.f_k, &k.u.data)?,
        &mul(c, k.k_kqdot, k.qdot)?,
    )?;
    let f_1 = add(c, &s.zero_subs(k.f_k, &k.qdot.data)?, &mul(c, k.k_ku, k.u)?)?;
    let f_2 = s.zero_subs(frstar, &qd_u.data)?;
    let f_3 = add(c, &s.zero_subs(frstar, &k.udot.data)?, fr)?;
    let f_4 = zeros(c, (f_2.rows * f_2.cols) as i64, 1)?;
    let q_i = independent(k.q, k.qdep);
    let u_i = independent(k.u, k.udep);
    let uauxdot = matrix_diff(c, k.uaux, t)?;
    let uaux_both = stack(&[k.uaux, &uauxdot])?;
    let syms = stack(&[k.q, k.qdot, k.u, k.udot, k.uaux, &uauxdot])?.data;
    for m in [k.k_kqdot, k.k_ku, k.f_k, k.k_dnh, k.f_dnh, k.k_d] {
        if has_dynamicsymbols(c, m, t, &syms) {
            return Err(Error::InvalidArgument(
                "Cannot have dynamicsymbols outside dynamic                              forcing vector."
                    .into(),
            )
            .into());
        }
    }
    let forcing = s.zero_subs(k.f_d, &uaux_both.data)?;
    let mut r: Vec<Expr> = Vec::new();
    for e in dynamicsymbols(c, &forcing.data, t) {
        if !syms.contains(&e) && !r.contains(&e) {
            r.push(e);
        }
    }
    r.sort_by_cached_key(crate::order::sort_key);
    for i in &r {
        let d = c.derivative(i, &[(t.clone(), c.one())], true)?;
        if r.contains(&d) {
            return Err(Error::InvalidArgument(
                "Cannot have derivatives of specified                                  quantities when linearizing forcing terms."
                    .into(),
            )
            .into());
        }
    }
    let part = |m: &Matrix| column(m.data.clone());
    Ok(Inputs {
        f: [f_0, f_1, f_2, f_3, f_4, f_c, f_v, f_a],
        q: k.q.clone(),
        u: k.u.clone(),
        q_i: part(&q_i),
        q_d: part(k.qdep),
        u_i: part(&u_i),
        u_d: part(k.udep),
        r: column(r),
        lams: empty(),
    })
}
