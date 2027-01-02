//! `residue(expr, x, x0)` (`sympy/series/residues.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_core::display::text::Excerpt;

use super::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticResidueContext {
    /// `residue(expr, x, x0)`: the residue of `expr` at `x = x0`.
    fn asymptotic_residue(&self, expr: &Expr, x: &Expr, x0: &Expr) -> Result<Expr>;
}

impl AsymptoticResidueContext for crate::Context {
    fn asymptotic_residue(&self, expr: &Expr, x: &Expr, x0: &Expr) -> Result<Expr> {
        // As in SymPy, `x` can be anything that `subs` takes.
        if !is_symbol(x) {
            return by_series(self, expr, x);
        }
        let near = match super::hidden_zeros::centered(self, expr, x, x0)? {
            Some(near) => near,
            None if x0.is_zero() => expr.clone(),
            None => self.subs_(expr, x, &self.add_(vec![x.clone(), x0.clone()]))?,
        };
        let near = reflected_at_poles(self, &near, x)?;
        if has_cut_through_zero(self, &near, x)? {
            return Err(Error::NotImplemented(format!(
                "the residue at a point of a branch cut: {}",
                Excerpt(expr)
            )));
        }
        if self.asymptotic_is_meromorphic(&near, x, &self.zero())? == Some(true) {
            return by_series(self, &near, x);
        }
        if !has_singular_function(self, &near, x)? {
            return by_series(self, &near, x);
        }
        // The residue is linear.
        let mut parts = vec![];
        let mut meromorphic = vec![];
        for term in self.make_add_args(&self.expand_r(&near)?) {
            if self.asymptotic_is_meromorphic(&term, x, &self.zero())? == Some(true) {
                meromorphic.push(term);
            } else if is_analytic_outside(self, &term, x)? {
                parts.push(from_outside(self, &term, x)?);
            } else {
                return Err(Error::NotImplemented(format!(
                    "the residue at a singularity that is no pole: {}",
                    Excerpt(expr)
                )));
            }
        }
        parts.push(by_series(self, &self.add_r(meromorphic)?, x)?);
        self.add_r(parts)
    }
}

/// `e` with the gamma functions that have a pole at `x = 0` with a symbolic
/// number, as `gamma(x - n)` for a nonnegative integer `n`, reflected to the
/// right half-plane. Their series needs the number of steps to the pole.
fn reflected_at_poles(c: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
    let args = sympy_args(e);
    if args.is_empty() || !has(e, x) {
        return Ok(e.clone());
    }
    // The reciprocal gamma function is entire.
    let entire = |e: &Expr| matches!(e.node(), Node::Func(Func::Gamma | Func::Factorial, _));
    if let Node::Pow([base, power]) = e.node()
        && entire(base)
        && matches!(power.as_number(), Some(v) if v.is_negative())
    {
        return Ok(e.clone());
    }
    let new = args
        .iter()
        .map(|a| reflected_at_poles(c, a, x))
        .collect::<Result<Vec<_>>>()?;
    let e = if new == args {
        e.clone()
    } else {
        c.rebuild(e.node(), new)?
    };
    let Node::Func(f, a) = e.node() else {
        return Ok(e);
    };
    let (argument, order) = match f {
        Func::Gamma => (a[0].clone(), None),
        Func::Factorial => (c.add_(vec![a[0].clone(), c.one()]), None),
        Func::Digamma => (a[0].clone(), Some(0)),
        Func::Polygamma => match a[0].as_number() {
            Some(Number::Integer(m)) => (a[1].clone(), m.to_i64()),
            _ => return Ok(e),
        },
        _ => return Ok(e),
    };
    let at = c.subs1(&argument, x, &c.zero())?;
    if !has(&argument, x) || at.as_number().is_some() || facts(&at).integer() != Some(true) {
        return Ok(e);
    }
    if facts(&at).nonpositive() != Some(true) {
        // At `n >= 0` only `n = 0` is a pole.
        if facts(&at).nonnegative() == Some(true) {
            return Ok(e);
        }
        return Err(Error::NotImplemented(format!(
            "the residue at a point that can be a pole or not: {}",
            Excerpt(&e)
        )));
    }
    let pi = c.special(Special::Pi);
    let beyond = c.sub_(&c.one(), &argument);
    let turned = |f: Func, u: &Expr| -> Result<Expr> {
        let shift = c.expand_r(&c.sub_(u, &at))?;
        Ok(c.func_(f, vec![c.mul_(vec![pi.clone(), shift])]))
    };
    let Some(order) = order else {
        // gamma(u)*gamma(1 - u) = pi/sin(pi*u)
        let sign = c.pow_(&c.int(-1), &c.neg_(&at));
        let below = c.mul_(vec![
            turned(Func::Sin, &argument)?,
            c.func_(Func::Gamma, vec![beyond]),
        ]);
        return Ok(c.div_(&c.mul_(vec![sign, pi.clone()]), &below));
    };
    // polygamma(m, u) = (-1)**m*polygamma(m, 1 - u) - diff(pi*cot(pi*u), (u, m))
    let u = c.dummy(Some("u"), &[], None)?;
    let mut poles = c.mul_(vec![pi.clone(), turned(Func::Cot, &u)?]);
    for _ in 0..order {
        poles = c.diff1(&poles, &u)?;
    }
    let sign = c.int(if order % 2 == 0 { 1 } else { -1 });
    let regular = c.func_(Func::Polygamma, vec![c.int(order), beyond]);
    Ok(c.sub_(
        &c.mul_(vec![sign, regular]),
        &c.subs1(&poles, &u, &argument)?,
    ))
}

/// Whether the branch cut of an inverse function in `e` goes through `x = 0`, as
/// that of `atan(1/x)` does, from `-I` to `I`: there is no residue then.
fn has_cut_through_zero(c: &Context, e: &Expr, x: &Expr) -> Result<bool> {
    for n in post_order(std::slice::from_ref(e)) {
        let Node::Func(f, a) = n.node() else {
            continue;
        };
        let of_inverse = match f {
            Func::Asin | Func::Acos | Func::Atan | Func::Asinh | Func::Acosh | Func::Atanh => false,
            Func::Acot | Func::Asec | Func::Acsc | Func::Acoth | Func::Asech | Func::Acsch => true,
            _ => continue,
        };
        if !has(&a[0], x) {
            continue;
        }
        let at = c.subs1(&a[0], x, &c.zero())?;
        let on_cut = if of_inverse { zero(&at) } else { infinite(&at) };
        if on_cut == Some(true) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether a function in `e` has an essential singularity or a branch point at
/// `x = 0`, or is no analytic function at all: the terms of a series in powers
/// of a positive `x` don't show the residue then, or there is none.
fn has_singular_function(c: &Context, e: &Expr, x: &Expr) -> Result<bool> {
    for n in post_order(std::slice::from_ref(e)) {
        let found = match n.node() {
            Node::Pow([base, power]) if has(base, x) => {
                facts(power).integer() != Some(true) && {
                    let at = c.subs1(base, x, &c.zero())?;
                    zero(&at) == Some(true) || infinite(&at) == Some(true) || is_nan(&at)
                }
            }
            Node::Func(Func::Log, a) if has(&a[0], x) => {
                let at = c.subs1(&a[0], x, &c.zero())?;
                zero(&at) == Some(true) || infinite(&at) == Some(true) || is_nan(&at)
            }
            Node::Func(
                Func::Abs
                | Func::Sign
                | Func::Re
                | Func::Im
                | Func::Arg
                | Func::Conjugate
                | Func::Heaviside
                | Func::Floor
                | Func::Ceiling
                | Func::Frac
                | Func::Min
                | Func::Max,
                a,
            ) => a.iter().any(|a| has(a, x)),
            Node::Pow([_, power]) => is_singular(c, power, x)?,
            Node::Func(
                Func::Exp
                | Func::Sin
                | Func::Cos
                | Func::Tan
                | Func::Cot
                | Func::Sec
                | Func::Csc
                | Func::Sinh
                | Func::Cosh
                | Func::Tanh
                | Func::Coth
                | Func::Sech
                | Func::Csch
                | Func::Erf
                | Func::Erfc
                | Func::Erfi,
                a,
            ) => is_singular(c, &a[0], x)?,
            _ => false,
        };
        if found {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_singular(c: &Context, e: &Expr, x: &Expr) -> Result<bool> {
    if !has(e, x) {
        return Ok(false);
    }
    let at = c.subs1(e, x, &c.zero())?;
    Ok(infinite(&at) == Some(true) || is_nan(&at) || has_illegal(&at))
}

/// Whether `e` is analytic for all finite `x` but 0, and meromorphic at
/// infinity: a product of powers of `x` and entire functions of polynomials in
/// `1/x`.
fn is_analytic_outside(c: &Context, e: &Expr, x: &Expr) -> Result<bool> {
    if !has(e, x) || e == x {
        return Ok(true);
    }
    let entire_in_inverse = |a: &Expr| -> Result<bool> {
        let outside = c.expand_r(&c.subs1(a, x, &c.div_r(&c.one(), x)?)?)?;
        Ok(c.is_polynomial(&outside, x))
    };
    match e.node() {
        Node::Add(args) | Node::Mul(args) => {
            for a in args.iter() {
                if !is_analytic_outside(c, a, x)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Node::Pow([base, power]) if !has(power, x) => Ok(facts(power).integer() == Some(true)
            && (base == x
                || facts(power).nonnegative() == Some(true) && is_analytic_outside(c, base, x)?)),
        Node::Pow([base, power]) if !has(base, x) => entire_in_inverse(power),
        Node::Func(
            Func::Exp
            | Func::Sin
            | Func::Cos
            | Func::Sinh
            | Func::Cosh
            | Func::Erf
            | Func::Erfc
            | Func::Erfi,
            a,
        ) => entire_in_inverse(&a[0]),
        _ => Ok(false),
    }
}

/// The residue at 0 of an `e` for which [`is_analytic_outside`] holds. The
/// Laurent series is the one around infinity then, where `e` has a pole at
/// most: the coefficient of `1/x` is that of `t` for `x = 1/t`.
fn from_outside(c: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
    let inverse = c.div_r(&c.one(), x)?;
    let outside = c.mul_r(vec![c.subs1(e, x, &inverse)?, c.pow_r(x, &c.int(-2))?])?;
    by_series(c, &outside, x)
}

/// The coefficient of `1/x` in the series of `expr` at 0.
fn by_series(c: &Context, expr: &Expr, x: &Expr) -> Result<Expr> {
    let zero = c.zero();
    let mut s = expr.clone();
    let mut complete = false;
    for n in [0, 1, 2, 4, 8, 16, 32, 64, 128] {
        s = c.asymptotic_nseries(expr, Some(x), &zero, n, "+", None, &c.one())?;
        if c.get_o(&s).is_none() {
            complete = true;
            break;
        }
        match c.asymptotic_getn(&s)? {
            Some(k) if matches!(k.as_number(), Some(v) if !v.is_negative()) => {
                complete = true;
                break;
            }
            _ => {}
        }
    }
    if !complete {
        return Err(Error::NotImplemented(format!(
            "no series up to 1/{x} for {}",
            Excerpt(expr)
        )));
    }
    let s = c.remove_o(&s);
    let s = match c.collect(&s, std::slice::from_ref(x), true, None)? {
        Ok(e) => e,
        Err(_) => s,
    };
    let args = match s.node() {
        Node::Add(_) => sympy_args(&s),
        _ => vec![s.clone()],
    };
    let mut res = c.zero();
    let inv_x = c.pow_(x, &c.int(-1));
    for arg in args {
        let (k, m) = c.coeff_mul_of(&arg, x);
        let ok = m.is_one()
            || m == *x
            || matches!(m.node(), Node::Pow([_, e])
                if matches!(e.as_number(), Some(Number::Integer(_))));
        if !ok {
            return Err(Error::NotImplemented(format!(
                "term of unexpected form: {m}"
            )));
        }
        if m == inv_x {
            res = c.add_(vec![res, k]);
        }
    }
    Ok(res)
}
