//! Provenance for operations on finite cuts. Identical coefficients up to
//! the cut cannot distinguish an entire function from a divergent series.
use num_bigint::BigInt;
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::{Compound, Context, Error, Expr, Func, Integer, Node, Number, Result, Special};
use bela_polytools::prelude::*;

use super::pade::{Pade, reduce};

pub fn exact_rational(e: &Expr) -> Option<Q> {
    match e.as_number()? {
        n @ (Number::Integer(_) | Number::Rational(_)) => n.to_big_rational(),
        _ => None,
    }
}

pub fn coefficients(c: &Context, e: &Expr, x: &Expr, degree: usize) -> Result<Vec<Expr>> {
    let expanded = c.expand(e)?;
    let mut coefficients = vec![c.zero(); degree + 1];
    for term in c.make_add_args(&expanded) {
        if term.is_zero() {
            continue;
        }
        let (coefficient, dependent) = c.indep_mul(&term, x);
        let k = if dependent.is_one() {
            Some(0)
        } else if dependent == *x {
            Some(1)
        } else if let Node::Pow([base, p]) = dependent.node()
            && base == x
        {
            exact_rational(p)
                .filter(Q::is_integer)
                .and_then(|x| usize::try_from(x.to_integer()).ok())
        } else {
            None
        };
        let k = k.filter(|&k| k <= degree).ok_or_else(|| {
            Error::Unsupported(
                "operation needs a power series in nonnegative integer powers".into(),
            )
        })?;
        coefficients[k] = c.add([coefficient, coefficients[k].clone()])?;
    }
    Ok(coefficients)
}

pub fn polynomial(c: &Context, a: &[Expr], x: &Expr) -> Result<Expr> {
    let terms = a
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.is_zero())
        .map(|(n, a)| c.mul([a.clone(), c.pow(x, &c.int_(n as i64))?]))
        .collect::<Result<Vec<_>>>()?;
    c.add(terms)
}

pub fn borel_transform(c: &Context, e: &Expr, x: &Expr, degree: usize) -> Result<Expr> {
    let a = coefficients(c, e, x, degree)?;
    let mut fac = BigInt::one();
    let b = a
        .iter()
        .enumerate()
        .map(|(n, a)| {
            if n > 0 {
                fac *= n;
            }
            c.div(a, &c.integer(Integer::from_big(fac.clone())))
        })
        .collect::<Result<Vec<_>>>()?;
    polynomial(c, &b, x)
}

/// Recognize the exact formal family sum(k! (a*x)^k, (k, 0, oo)).
/// No other divergent series is inferred just by looking at large terms.
pub fn factorial_ratio(c: &Context, e: &Expr, x: &Expr) -> Option<Q> {
    let Node::Compound(Compound::Sum, args) = e.node() else {
        return None;
    };
    let [term, limit] = args.as_ref() else {
        return None;
    };
    let Node::Compound(Compound::Tuple, args) = limit.node() else {
        return None;
    };
    let [k, zero, end] = args.as_ref() else {
        return None;
    };
    if !zero.is_zero() || !matches!(end.node(), Node::Special(Special::Infinity)) || k == x {
        return None;
    }
    let Node::Mul(args) = term.node() else {
        return None;
    };
    let [a, b] = args.as_ref() else {
        return None;
    };
    let fact = |y: &Expr| matches!(y.node(),Node::Func(Func::Factorial,args) if args.as_ref() == [k.clone()]);
    let power = if fact(a) {
        b
    } else if fact(b) {
        a
    } else {
        return None;
    };
    let Node::Pow([base, degree]) = power.node() else {
        return None;
    };
    if degree != k {
        return None;
    }
    let (a, u) = c.indep_mul(base, x);
    if u != *x {
        return None;
    }
    exact_rational(&a).filter(|x| !x.is_zero())
}

pub fn factorial_cut(c: &Context, ratio: &Q, x: &Expr, degree: usize) -> Result<Expr> {
    let mut term = Q::one();
    let coeffs = (0..=degree)
        .map(|k| {
            if k > 0 {
                term *= ratio * BigInt::from(k);
            }
            c.rational(
                Integer::from_big(term.numer().clone()),
                Integer::from_big(term.denom().clone()),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    polynomial(c, &coeffs, x)
}

/// Complete rational model, not guessed from a selected Padé approximant.
pub fn rational_model(c: &Context, e: &Expr, x: &Expr) -> Result<Pade> {
    let (p, q) = c.fraction(&c.cancel(e, std::slice::from_ref(x))?, false);
    let coefficients = |e: &Expr| -> Result<Vec<Q>> {
        let p = c.poly_new(e, std::slice::from_ref(x), None)?;
        let a = c.poly_all_coeffs(&p)?;
        if a.len() > 65 {
            return Err(Error::Unsupported(
                "polynomial model exceeds the radius degree budget".into(),
            ));
        }
        a.iter()
            .rev()
            .map(|q| {
                exact_rational(q).ok_or_else(|| {
                    Error::Unsupported("radius analysis requires rational coefficients".into())
                })
            })
            .collect()
    };
    reduce(coefficients(&p)?, coefficients(&q)?)
}

fn entire(e: &Expr, x: &Expr, fuel: &mut usize) -> bool {
    if *fuel == 0 {
        return false;
    }
    *fuel -= 1;
    if e == x {
        return true;
    }
    match e.node() {
        Node::Number(_)
        | Node::Special(Special::Pi | Special::E | Special::ImaginaryUnit | Special::EulerGamma) => {
            true
        }
        Node::Add(a) | Node::Mul(a) => a.iter().all(|e| entire(e, x, fuel)),
        Node::Pow([b, n]) => {
            matches!(n.as_number(),Some(Number::Integer(n)) if !n.is_negative())
                && entire(b, x, fuel)
        }
        Node::Func(Func::Exp | Func::Sin | Func::Cos | Func::Sinh | Func::Cosh, args)
            if args.len() == 1 =>
        {
            entire(&args[0], x, fuel)
        }
        _ => false,
    }
}

/// A Taylor radius is a property of the complete germ. Unknown provenance
/// is not a radius of zero. For a reduced rational function the nearest
/// denominator root gives the exact radius (as algebraic expressions).
pub fn radius(c: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
    if factorial_ratio(c, e, x).is_some() {
        return Ok(c.zero());
    }
    if entire(e, x, &mut 2048) {
        return Ok(c.oo());
    }
    let model = rational_model(c,e,x).map_err(|_| Error::Unsupported("cannot establish the Taylor convergence radius from this germ; use transform('borel'), an approximant, or generalized summation as appropriate".into()))?;
    if model.denominator.len() == 1 {
        return Ok(c.oo());
    }
    let q = model
        .denominator
        .iter()
        .map(|a| {
            c.rational(
                Integer::from_big(a.numer().clone()),
                Integer::from_big(a.denom().clone()),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    let q = c.poly_new(&polynomial(c, &q, x)?, std::slice::from_ref(x), None)?;
    let roots = c.rootof_all_roots(&q, true)?;
    let distances = roots
        .into_iter()
        .map(|z| c.func_r(Func::Abs, vec![z]))
        .collect::<Result<Vec<_>>>()?;
    if distances.is_empty() {
        return Err(Error::Unsupported(
            "could not locate poles of the complete rational germ".into(),
        ));
    }
    if distances.len() == 1 {
        return Ok(distances.into_iter().next().expect("one root"));
    }
    c.func_r(Func::Min, distances)
}

#[cfg(test)]
mod tests;
