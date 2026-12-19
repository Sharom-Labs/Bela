//! Definite integrals of `q(x)*(A + B*x**n)**p` across a zero of the binomial.
//!
//! The antiderivative found for such an integrand is a multiple of
//! `x**(m + 1)*hyper((-p, (m + 1)/n), ((m + 1)/n + 1,), -B*x**n/A)`, which is
//! right only up to the zero of the binomial, where the argument reaches the
//! branch point 1. Beyond it the function lies on its cut and differs from
//! an antiderivative. Here the interval is split at 0 and at the zeros, and
//! each part uses a series whose argument stays below 1 there. A negative
//! binomial is `exp(I*pi)` times a positive one, so its principal power is
//! `exp(I*pi*p)` times the power of that.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::*;
use bela_sets::prelude::*;

use super::super::{has, has_node};
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};

/// Whether `anti` has a `hyper` or `meijerg` whose argument leaves the region
/// connected to 0 (`z < 1` for a balanced `hyper`) between `a` and `b`, so
/// that it need not be an antiderivative there.
pub(crate) fn leaves_disk(c: &Context, anti: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<bool> {
    for n in crate::traverse::post_order(std::slice::from_ref(anti)) {
        let Node::Func(Func::Hyper, args) = n.node() else {
            continue;
        };
        let [ap, bq, z] = args.as_ref() else { continue };
        if !has(z, x) || ap.args().len() != bq.args().len() + 1 {
            continue;
        }
        let z = c.unpolarify(z, false)?;
        if facts(&z).extended_real() != Some(true) {
            // Off the real axis except where it can be told to be below 1.
            continue;
        }
        let over = c.sub_(&z, &c.one());
        for end in [a, b] {
            let at = c.subs_(&over, x, end)?;
            if facts(&at).nonpositive() != Some(true) && c.is_lt(&c.zero(), &at) != Some(false) {
                return Ok(true);
            }
        }
        // Both ends are below; a bump in between has a turning point.
        let slope = c.diff1(&z, x)?;
        let monotone =
            facts(&slope).nonnegative() == Some(true) || facts(&slope).nonpositive() == Some(true);
        if !monotone {
            let Ok(set) = c.solveset_real(&over, x) else {
                return Ok(true);
            };
            match crate::set_node::set_kind(&set) {
                Some(Compound::EmptySet) => {}
                Some(Compound::FiniteSet) => {
                    for s in c.elements(&set).to_vec() {
                        let inside = |lo: &Expr, hi: &Expr| {
                            c.is_lt(lo, &s) != Some(false) && c.is_lt(&s, hi) != Some(false)
                        };
                        if inside(a, b) || inside(b, a) {
                            return Ok(true);
                        }
                    }
                }
                _ => return Ok(true),
            }
        }
    }
    Ok(false)
}

/// `k*q(x)*(A + B*x**n)**p`.
struct Binomial {
    /// `(m, coefficient of x**m)`, with `k` multiplied in.
    moments: Vec<(i64, Expr)>,
    constant: Expr,
    leading: Expr,
    n: i64,
    p: Expr,
}

fn monomials(c: &Context, e: &Expr, x: &Expr) -> Result<Option<Vec<(i64, Expr)>>> {
    let Some(poly) = c.as_poly_opt(e, std::slice::from_ref(x))? else {
        return Ok(None);
    };
    Ok(Some(
        c.poly_terms(&poly)
            .into_iter()
            .map(|(degree, value)| (degree[0] as i64, value))
            .collect(),
    ))
}

fn parse(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Binomial>> {
    let number = |e: &Expr| e.as_number().is_some_and(|n| n.is_exact());
    let mut power = None;
    let mut rest = vec![];
    for factor in c.make_mul_args(f) {
        match factor.node() {
            Node::Pow([base, p])
                if has(base, x) && number(p) && facts(p).integer() != Some(true) =>
            {
                if power.is_some() || facts(p).rational() != Some(true) {
                    return Ok(None);
                }
                power = Some((base.clone(), p.clone()));
            }
            _ => rest.push(factor),
        }
    }
    let Some((base, p)) = power else {
        return Ok(None);
    };
    let Some(base) = monomials(c, &base, x)? else {
        return Ok(None);
    };
    let Some(moments) = monomials(c, &c.mul_(rest), x)? else {
        return Ok(None);
    };
    let real = |e: &Expr| facts(e).real() == Some(true) && facts(e).zero() == Some(false);
    let (mut constant, mut leading) = (None, None);
    for (degree, value) in base {
        if !c.free_symbols(&value).is_empty() || !real(&value) {
            return Ok(None);
        }
        let slot = if degree == 0 {
            &mut constant
        } else {
            &mut leading
        };
        if slot.replace((degree, value)).is_some() {
            return Ok(None);
        }
    }
    let (Some((_, constant)), Some((n, leading))) = (constant, leading) else {
        return Ok(None);
    };
    Ok(Some(Binomial {
        moments,
        constant,
        leading,
        n,
        p,
    }))
}

/// The integral over `[y0, y1]`, `0 <= y0 < y1`, of `y**m*(A + B*y**n)**p`,
/// where `A + B*y**n` is positive except perhaps at an end; `root` tells
/// which end, if any, is its zero.
fn positive_part(
    c: &Context,
    (m, n): (i64, i64),
    (constant, leading, p): (&Expr, &Expr, &Expr),
    ends: [(&Expr, bool); 2],
) -> Result<Option<Expr>> {
    let one = c.one();
    let gamma = |u: Expr| c.func_r(Func::Gamma, vec![u]);
    // Integrable at the zero only for p > -1.
    let up = c.add2_(p, &one);
    if ends.iter().any(|e| e.1) && facts(&up).positive() != Some(true) {
        return Ok(None);
    }
    // x**s/s*hyper((-p, t), (t + 1,), z), in powers of x**n or of x**(-n).
    let near_zero = facts(constant).positive() == Some(true);
    let (s, t) = if near_zero {
        let s = c.int(m + 1);
        let t = c.div_(&s, &c.int(n));
        (s, t)
    } else {
        let s = c.add2_(&c.int(m + 1), &c.mul_(vec![c.int(n), p.clone()]));
        let t = c.neg_(&c.div_(&s, &c.int(n)));
        if facts(&t).integer() == Some(true) && facts(&t).nonpositive() == Some(true) {
            return Ok(None);
        }
        (s, t)
    };
    let third = c.add2_(&t, &one);
    let ratio = c.neg_(&c.div_(leading, constant));
    let mut values = vec![];
    for (y, root) in ends {
        if y.is_zero() {
            values.push(c.zero());
            continue;
        }
        let series = if root {
            // Gauss: the value at 1.
            c.div_(
                &c.mul_(vec![gamma(third.clone())?, gamma(up.clone())?]),
                &gamma(c.add2_(&third, p))?,
            )
        } else {
            let power = c.mul_(vec![ratio.clone(), c.pow_(y, &c.int(n))]);
            let z = if near_zero {
                power
            } else {
                c.div_(&one, &power)
            };
            c.hyper_new(
                &[c.neg_(p), t.clone()],
                std::slice::from_ref(&third),
                &z,
                true,
            )?
        };
        values.push(c.mul_(vec![c.pow_(y, &s), series]));
    }
    let scale = c.pow_(if near_zero { constant } else { leading }, p);
    let difference = c.sub_(&values[1], &values[0]);
    Ok(Some(c.div_(&c.mul_(vec![scale, difference]), &s)))
}

/// The integral of `f` from `a` to `b` (real numbers), for a polynomial times
/// a rational power of a real binomial.
pub(crate) fn definite(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
) -> Result<Option<Expr>> {
    match c.is_lt(a, b) {
        Some(true) => {}
        Some(false) if c.is_lt(b, a) == Some(true) => {
            return Ok(definite(c, f, x, b, a)?.map(|v| c.neg_(&v)));
        }
        _ => return Ok(None),
    }
    let mut total = vec![];
    for term in c.make_add_args(f) {
        let Some(term) = parse(c, &term, x)? else {
            return Ok(None);
        };
        let zero = c.zero();
        // The halves of the line, as intervals of y = |x|.
        let mut halves: Vec<(Expr, Expr, bool)> = vec![];
        let (Some(a_neg), Some(b_neg)) = (c.is_lt(a, &zero), c.is_lt(b, &zero)) else {
            return Ok(None);
        };
        if a_neg {
            let near = if b_neg { c.neg_(b) } else { zero.clone() };
            halves.push((near, c.neg_(a), true));
        }
        if !b_neg {
            halves.push((if a_neg { zero } else { a.clone() }, b.clone(), false));
        }
        for (lo, hi, reflected) in halves {
            if lo == hi {
                continue;
            }
            let odd = reflected && term.n % 2 != 0;
            let leading = if odd {
                c.neg_(&term.leading)
            } else {
                term.leading.clone()
            };
            let square = c.neg_(&c.div_(&term.constant, &leading));
            let mut cuts = vec![(lo.clone(), false), (hi.clone(), false)];
            if facts(&square).positive() == Some(true) {
                let root = c.pow_(&square, &c.rat(1.into(), term.n.into()));
                if root == lo {
                    cuts[0].1 = true;
                } else if root == hi {
                    cuts[1].1 = true;
                } else {
                    match (c.is_lt(&lo, &root), c.is_lt(&root, &hi)) {
                        (Some(true), Some(true)) => cuts.insert(1, (root, true)),
                        (Some(false), _) | (_, Some(false)) => {}
                        _ => return Ok(None),
                    }
                }
            }
            for w in cuts.windows(2) {
                let middle = c.div_(&c.add2_(&w[0].0, &w[1].0), &c.int(2));
                let value = c.add2_(
                    &term.constant,
                    &c.mul_(vec![leading.clone(), c.pow_(&middle, &c.int(term.n))]),
                );
                let (constant, leading, phase) = match c.is_lt(&value, &c.zero()) {
                    Some(false) => (term.constant.clone(), leading.clone(), c.one()),
                    Some(true) => (
                        c.neg_(&term.constant),
                        c.neg_(&leading),
                        c.func_r(
                            Func::Exp,
                            vec![c.mul_(vec![c.imaginary_unit(), c.pi(), term.p.clone()])],
                        )?,
                    ),
                    None => return Ok(None),
                };
                for (m, k) in &term.moments {
                    let Some(part) = positive_part(
                        c,
                        (*m, term.n),
                        (&constant, &leading, &term.p),
                        [(&w[0].0, w[0].1), (&w[1].0, w[1].1)],
                    )?
                    else {
                        return Ok(None);
                    };
                    let sign = if reflected && m % 2 != 0 { -1 } else { 1 };
                    total.push(c.mul_(vec![c.int(sign), k.clone(), phase.clone(), part]));
                }
            }
        }
    }
    let total = c.add_(total);
    Ok((!has_node(&total, |n| {
        matches!(n.node(), Node::Special(s) if s.is_number_class() && !n.is_zero() && facts(n).finite() != Some(true))
    }))
    .then_some(total))
}
