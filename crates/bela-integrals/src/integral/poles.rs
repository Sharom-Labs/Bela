//! Real poles of an integrand, for antiderivatives that don't show them.

#[allow(unused_imports)]
use crate::prelude::*;
use bela_polys::domain::Dom;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::traverse::{has, post_order};

/// Whether `e` has a logarithm under the `Lambda` of a `RootSum`: its poles
/// depend on the roots.
pub(super) fn hides_poles(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Compound(Compound::RootSum, _)))
}

/// Whether the denominator of `f` has a polynomial factor of degree three or
/// more, whose zeros are no simple points for the antiderivative.
pub(super) fn has_high_degree(c: &Context, f: &Expr, x: &Expr) -> bool {
    c.make_mul_args(&c.as_numer_denom(f).1)
        .iter()
        .any(|factor| {
            let base = c.as_base_exp(factor).0;
            matches!(base.node(), Node::Add(_))
                && matches!(c.as_poly_opt(&base, std::slice::from_ref(x)), Ok(Some(p))
                if c.poly_degree(&p, 0).is_some_and(|d| d > 2))
        })
}

/// What is known about the poles of an integrand in an interval.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Poles {
    /// None in the closed interval.
    Absent,
    /// One of odd order inside: the integral has the value of `oo - oo`.
    Odd,
    /// One of even order, or at an end.
    Other,
    Undecided,
}

/// The real zeros of `f` with their multiplicities, for a polynomial with
/// rational coefficients in `x`, in `exp(x)`, or in `log(x)`; `None` for
/// anything else.
pub(super) fn real_zeros(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Vec<(Expr, usize)>>> {
    let roots = |f: &Expr, t: &Expr| -> Result<Option<Vec<(Expr, usize)>>> {
        let Ok(Some(p)) = c.as_poly_opt(f, std::slice::from_ref(t)) else {
            return Ok(None);
        };
        if !matches!(p.dom, Dom::ZZ | Dom::QQ) {
            return Ok(None);
        }
        Ok(Some(c.poly_real_roots(&p)?))
    };
    if let Some(found) = roots(f, x)? {
        return Ok(Some(found));
    }
    use crate::assume::Fact;
    // `x = log(t)` for a positive `t`, and `x = exp(t)` for a real one.
    for (inner, fact) in [(Func::Log, Fact::Positive), (Func::Exp, Fact::Real)] {
        let t = c.dummy(None, &[(fact, true)], None)?;
        let g = c.subs1(f, x, &c.func_r(inner, vec![t.clone()])?)?;
        let Some(found) = roots(&g, &t)? else {
            continue;
        };
        let mut zeros = vec![];
        for (r, multiplicity) in found {
            if inner == Func::Exp {
                zeros.push((c.func_r(Func::Exp, vec![r])?, multiplicity));
            } else if facts(&r).positive() == Some(true) {
                zeros.push((c.func_r(Func::Log, vec![r])?, multiplicity));
            }
        }
        return Ok(Some(zeros));
    }
    Ok(None)
}

/// The poles of the integrand `f` between `a` and `b`.
pub(super) fn poles_between(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Poles> {
    let (lo, hi) = if c.is_lt(b, a) == Some(true) {
        (b, a)
    } else {
        (a, b)
    };
    let mut result = Poles::Absent;
    for factor in c.make_mul_args(&c.as_numer_denom(&c.cancel(f, &[])?).1) {
        let (base, power) = c.as_base_exp(&factor);
        if !has(&base, x) {
            continue;
        }
        let power = power.as_number().and_then(|n| n.as_integer()?.to_i64());
        let (Some(power), Some(zeros)) = (power, real_zeros(c, &base, x)?) else {
            result = Poles::Undecided;
            continue;
        };
        for (r, multiplicity) in zeros {
            match (c.is_lt(lo, &r), c.is_lt(&r, hi)) {
                (Some(true), Some(true)) if power % 2 != 0 && multiplicity % 2 != 0 => {
                    return Ok(Poles::Odd);
                }
                (Some(true), Some(true)) => result = Poles::Other,
                (Some(false), _) if c.is_lt(&r, lo) == Some(true) => {}
                (_, Some(false)) if c.is_lt(hi, &r) == Some(true) => {}
                (Some(false), _) | (_, Some(false)) => result = Poles::Other,
                _ => result = Poles::Undecided,
            }
        }
    }
    Ok(result)
}
