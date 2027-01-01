//! `k*u_v + (A*w)*grad_w(u) = g*u` with constant `k`, `A`, and `g`, for a
//! pair `w` of variables, and data where `v` is constant: the data are moved
//! along the characteristics `w' = A*w/k` with the exponential of the matrix.

use bela_core::{Context, Expr, Func, Result};
use bela_ode::ode::util::*;

use super::quasilinear::Quasilinear;
use crate::algebra::{root, tidy};
use crate::check::{Candidate, holds};
use crate::initial::Data;
use crate::problem::Problem;

pub fn along_flow(
    c: &Context,
    problem: &Problem,
    equation: &Quasilinear,
    data: &Data,
) -> Result<Option<Candidate>> {
    let variables = &problem.variables;
    let plane: Vec<usize> = (0..variables.len())
        .filter(|&i| data.place[i] != variables[i])
        .collect();
    let ([n], 3, None) = (plane.as_slice(), variables.len(), &data.derivative) else {
        return Ok(None);
    };
    let (v, start) = (&variables[*n], &data.place[*n]);
    let constant = |e: &Expr| variables.iter().all(|w| !has(e, w)) && !has(e, &problem.value);
    let k = &equation.coefficients[*n];
    let growth = tidy(c, &diff(c, &equation.right, &problem.value)?);
    let rest = sub(c, &equation.right, &m2(c, &growth, &problem.value));
    if !constant(start)
        || !constant(k)
        || k.is_zero()
        || !constant(&growth)
        || !expand(c, &rest)?.is_zero()
    {
        return Ok(None);
    }
    let pair: Vec<&Expr> = variables.iter().filter(|w| *w != v).collect();
    let mut matrix = vec![];
    for w in &pair {
        let i = variables.iter().position(|e| e == *w).unwrap_or(0);
        let rate = expand(c, &div(c, &equation.coefficients[i], k))?;
        let row: Vec<Expr> = pair
            .iter()
            .map(|w| diff(c, &rate, w))
            .collect::<Result<_>>()?;
        let linear = a2(c, &m2(c, &row[0], pair[0]), &m2(c, &row[1], pair[1]));
        if !row.iter().all(constant) || !expand(c, &sub(c, &rate, &linear))?.is_zero() {
            return Ok(None);
        }
        matrix.extend(row);
    }
    let [p, q, r, s] = matrix.as_slice() else {
        return Ok(None);
    };
    // exp(-A*t) = exp(-m*t)*(C - S*(A - m)) with C = cosh(w*t) and
    // S = sinh(w*t)/w, or cos and sin.
    let time = sub(c, v, start);
    let half = rat(c, 1, 2);
    let m = m2(c, &half, &a2(c, p, s));
    let d = m2(c, &half, &sub(c, p, s));
    let square = factor(c, &a2(c, &powi(c, &d, 2), &m2(c, q, r)))?;
    let (even, odd) = if square.is_zero() {
        (c.one(), time.clone())
    } else {
        let turning = c.could_extract_minus_sign(&square);
        let w = root(c, &if turning { neg(c, &square) } else { square });
        let (even, odd) = if turning {
            (Func::Cos, Func::Sin)
        } else {
            (Func::Cosh, Func::Sinh)
        };
        let angle = expand(c, &m2(c, &w, &time))?;
        (f1(c, even, &angle)?, div(c, &f1(c, odd, &angle)?, &w))
    };
    let decay = exp(c, &expand(c, &neg(c, &m2(c, &m, &time)))?)?;
    let moved = |own: &Expr, diagonal: &Expr, other: &Expr, k: &Expr| {
        let back = a2(c, &m2(c, diagonal, own), &m2(c, k, other));
        expand(
            c,
            &m2(c, &decay, &sub(c, &m2(c, &even, own), &m2(c, &odd, &back))),
        )
    };
    let places = [
        (pair[0].clone(), moved(pair[0], &d, pair[1], q)?),
        (pair[1].clone(), moved(pair[1], &neg(c, &d), pair[0], r)?),
    ];
    let scale = exp(c, &expand(c, &div(c, &m2(c, &growth, &time), k))?)?;
    let u = m2(c, &scale, &c.subs_simultaneous_pairs(&data.value, &places)?);
    for u in [tidy(c, &u), u] {
        let u = Candidate::Explicit(u);
        if holds(c, problem, &u)? && data.holds(c, problem, &u)? {
            return Ok(Some(u));
        }
    }
    Ok(None)
}
