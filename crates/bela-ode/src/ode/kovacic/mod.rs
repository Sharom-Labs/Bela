//! Linear equations of second order with rational coefficients: every solution
//! by integrals, exponentials and algebraic functions, or the proof that there
//! is none.
//!
//! J. J. Kovacic, An algorithm for solving second order linear homogeneous
//! differential equations, J. Symbolic Computation 2 (1986), 3-43;
//! B. D. Saunders, An implementation of Kovacic's algorithm for solving second
//! order linear homogeneous differential equations, SYMSAC 1981, 105-108;
//! F. Ulmer and J.-A. Weil, Note on Kovacic's algorithm, J. Symbolic
//! Computation 22 (1996), 179-200.
//!
//! `y = z*exp(-Integral(p)/2)` takes `y'' + p*y' + q*y = 0` to `z'' = r*z`. As
//! in the third paper, everything is computed in the field of the
//! coefficients, without the poles themselves: two solutions that are only
//! exponential over a larger field have a product that belongs to case 2.
#[allow(unused_imports)]
use crate::prelude::*;

mod cases;
mod field;
pub(in crate::ode) mod higher;
mod poles;
mod solution;
#[cfg(test)]
mod tests;

use super::problem::OdeProblem;
use super::riccati::linearization::{numeric, sample_values};
use super::single::Matched;
use super::util::*;
use crate::Result;
use crate::expr::{Context, Expr};
use cases::Outcome;
use field::Field;
use poles::Normal;
use solution::Pair;

/// What the algorithm says about an equation.
pub(super) enum Answer {
    /// Two independent solutions, and a particular one if there is a forcing.
    Solved([Expr; 2], Option<Expr>),
    /// No solution but zero is Liouvillian.
    NoneExists,
    /// The coefficients or the limits don't allow a decision.
    Open,
}

/// `a[2]*y'' + a[1]*y' + a[0]*y = forcing`.
pub(super) fn solve(c: &Context, x: &Expr, a: &[Expr], forcing: &Expr) -> Result<Answer> {
    let [a0, a1, a2] = a else {
        return Ok(Answer::Open);
    };
    let over = |e: &Expr| div(c, e, a2);
    let Some((f, parts)) = Field::of(c, x, &[over(a1), over(a0)])? else {
        return Ok(Answer::Open);
    };
    let [p, q] = parts.as_slice() else {
        unreachable!()
    };
    // r = p**2/4 + p'/2 - q
    let mut r = f.multiple(&f.product(p, p)?, &f.ratio(1, 4)?);
    r = f.sum(&r, &f.multiple(&f.derivative(p)?, &f.ratio(1, 2)?))?;
    r = f.sum(&r, &f.times_int(q, -1))?;
    let n = Normal::new(&f, r)?;
    let first = cases::exponential(&f, &n)?;
    let mut open = matches!(first, Outcome::Open);
    let pair: Option<(Pair, _)> = if let Outcome::Found(found) = first {
        let m = solution::multiplier(&f, p)?;
        Some((solution::from_exponentials(&f, &n, &found, &m)?, m))
    } else {
        let second = cases::product(&f, &n)?;
        open |= matches!(second, Outcome::Open);
        if let Outcome::Found(found) = second {
            let m = solution::multiplier(&f, p)?;
            Some((solution::from_product(&f, &n, &found, &m)?, m))
        } else if open {
            None
        } else {
            match cases::form(&f, &n)? {
                Outcome::Found(found) => {
                    open = true;
                    let m = solution::multiplier(&f, p)?;
                    solution::from_form(&f, &n, &found, &m)?.map(|pair| (pair, m))
                }
                Outcome::None => None,
                Outcome::Open => {
                    open = true;
                    None
                }
            }
        }
    };
    let Some((pair, multiplier)) = pair else {
        return Ok(if open {
            Answer::Open
        } else {
            Answer::NoneExists
        });
    };
    let particular = if forcing.is_zero() {
        None
    } else {
        match solution::particular(&f, &pair, &multiplier, &over(forcing))? {
            Some(found) => Some(found),
            None => return Ok(Answer::Open),
        }
    };
    let zero = c.zero();
    let right = pair
        .values
        .iter()
        .map(|y| (y, &zero))
        .chain(particular.as_ref().map(|y| (y, forcing)));
    for (y, forcing) in right {
        if !confirmed(c, x, a, forcing, y)? {
            return Ok(Answer::Open);
        }
    }
    Ok(Answer::Solved(pair.values, particular))
}

/// Whether `y` satisfies the equation at every point where it has a value, and
/// at two at least. An integral left in `y` has any value: the equation holds
/// for each if it holds.
fn confirmed(c: &Context, x: &Expr, a: &[Expr], forcing: &Expr, y: &Expr) -> Result<bool> {
    let mut parts = vec![y.clone()];
    for _ in 1..a.len() {
        parts.push(diff(c, &parts[parts.len() - 1], x)?);
    }
    let mut at: Vec<(Expr, Expr)> = vec![];
    loop {
        let mut integrals: Vec<Expr> = parts
            .iter()
            .flat_map(|e| atoms_where(e, is_integral))
            .collect();
        integrals.sort_by_key(|e| std::cmp::Reverse(c.count_ops(e)));
        let Some(outer) = integrals.into_iter().next() else {
            break;
        };
        let value = dummy(c, "integral");
        at.push((value.clone(), rat(c, 7 + 2 * at.len() as i64, 9)));
        for e in &mut parts {
            *e = xreplace(e, &[(outer.clone(), value.clone())])?;
        }
    }
    let of = parts.iter().chain(a).chain([forcing]);
    sample_values(c, x, of, &mut at);
    let mut good = 0;
    for point in [(3, 10), (7, 5), (-4, 5), (23, 10), (-17, 5), (61, 7)] {
        let mut there = at.clone();
        there.push((x.clone(), rat(c, point.0, point.1)));
        let value = |e: &Expr| numeric(c, e, &there);
        let mut total = num_complex::Complex64::new(0.0, 0.0);
        let mut size = 0.0;
        let mut known = true;
        for (e, by) in parts.iter().zip(a) {
            let (Some(e), Some(by)) = (value(e), value(by)) else {
                known = false;
                break;
            };
            total += e * by;
            size += (e * by).norm();
        }
        let Some(right) = value(forcing).filter(|_| known) else {
            continue;
        };
        size += right.norm();
        // So small that floats lose digits, as exp(-x**4) far away.
        if size > 0.0 && size < 1e12 * f64::MIN_POSITIVE {
            continue;
        }
        if (total - right).norm() > 1e-6 * size {
            return Ok(false);
        }
        good += 1;
    }
    Ok(good > 1)
}

pub(super) fn kovacic_match(p: &OdeProblem) -> Result<Option<Matched>> {
    let c = &p.c;
    if p.order() != 2 || !is_symbol(&p.sym) {
        return Ok(None);
    }
    let Some(found) = p.linear_coefficients(&p.eq_high_order_free()?, &p.func, 2)? else {
        return Ok(None);
    };
    if found.terms[2].is_zero() {
        return Ok(None);
    }
    let forcing = neg(c, &found.rhs);
    Ok(match solve(c, &p.sym, &found.terms, &forcing)? {
        Answer::Solved(values, particular) => Some(Matched::Kovacic { values, particular }),
        Answer::NoneExists | Answer::Open => None,
    })
}

pub(super) fn kovacic_solution(p: &OdeProblem, m: &Matched) -> Result<Vec<Expr>> {
    let Matched::Kovacic { values, particular } = m else {
        unreachable!()
    };
    let c = &p.c;
    let k = p.numbered_constants(2);
    let mut terms = vec![m2(c, &k[0], &values[0]), m2(c, &k[1], &values[1])];
    terms.extend(particular.clone());
    Ok(vec![eq(c, &p.func, &add(c, terms))?])
}
