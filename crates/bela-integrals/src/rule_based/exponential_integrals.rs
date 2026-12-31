//! `exp(-A)*Ei(u)/2 - exp(A)*Ei(-u)/2` for `cosh(A)*Shi(u) - sinh(A)*Chi(u)`
//! and the like, which have the same derivative. Where `A` is large the two
//! hyperbolic terms are nearly opposite, and with floating-point numbers no digit
//! of the sum is right. And `Chi(u)` has an imaginary part for `u < 0`, unlike
//! `Ei(u)` and `Ei(-u)`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr, Func, Node};
use crate::hash::ExprMap;

/// Up to this size of a number `A` the terms lose two digits at most, and stay.
const SMALL: f64 = 2.0;
/// Longer sums are left as they are.
const TERMS: usize = 60;

/// A term `rest*cosh(shift)*Shi(u)` or with `sinh` or `Chi` instead.
struct Term {
    rest: Expr,
    is_sinh: bool,
    shift: Expr,
    is_shi: bool,
    u: Expr,
}

fn read(c: &Context, term: &Expr) -> Option<Term> {
    let Node::Mul(factors) = term.node() else {
        return None;
    };
    let one_of = |a: Func, b: Func| {
        let mut found = factors
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match e.node() {
                Node::Func(f, u) if *f == a || *f == b => Some((i, *f == a, u[0].clone())),
                _ => None,
            });
        let first = found.next()?;
        found.next().is_none().then_some(first)
    };
    let (i, is_sinh, shift) = one_of(Func::Sinh, Func::Cosh)?;
    let (j, is_shi, u) = one_of(Func::Shi, Func::Chi)?;
    let rest = factors.iter().enumerate();
    let rest = rest
        .filter(|(k, _)| *k != i && *k != j)
        .map(|(_, e)| e.clone());
    Some(Term {
        rest: c.mul_(rest.collect()),
        is_sinh,
        shift,
        is_shi,
        u,
    })
}

/// The sum of two terms where they are a pair.
fn joined(c: &Context, a: &Term, b: &Term) -> Option<Expr> {
    if a.shift != b.shift || a.u != b.u || a.is_sinh == b.is_sinh || a.is_shi == b.is_shi {
        return None;
    }
    let (cosh, sinh) = if a.is_sinh { (b, a) } else { (a, b) };
    let same = sinh.rest == cosh.rest;
    if !same && sinh.rest != c.neg_(&cosh.rest) {
        return None;
    }
    if c.free_symbols(&a.shift).is_empty() {
        let size = crate::meijer::probe_float::value_at(&a.shift, &[], &mut |_| None)?.norm();
        if size <= SMALL {
            return None;
        }
    }
    let shift = if same {
        a.shift.clone()
    } else {
        c.neg_(&a.shift)
    };
    let half = c.div_(&cosh.rest, &c.int(2));
    let part = |sign: i64| -> Option<Expr> {
        let signed = |e: &Expr| c.mul_(vec![c.int(sign), e.clone()]);
        let exponential = c.func(Func::Exp, &[signed(&shift)]).ok()?;
        let integral = c.func(Func::Ei, &[c.expand(&signed(&a.u)).ok()?]).ok()?;
        Some(c.mul_(vec![half.clone(), exponential, integral]))
    };
    let (first, second) = (part(1)?, part(-1)?);
    Some(if cosh.is_shi {
        c.sub_(&first, &second)
    } else {
        c.add_(vec![first, second])
    })
}

/// `e` with every such pair of terms of a sum in the other form.
pub(super) fn exponential_form(c: &Context, e: &Expr) -> Option<Expr> {
    let mut better: ExprMap<Expr> = ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        let Node::Add(terms) = n.node() else {
            continue;
        };
        if terms.len() > TERMS {
            continue;
        }
        let known: Vec<Option<Term>> = terms.iter().map(|t| read(c, t)).collect();
        let mut left: Vec<usize> = (0..terms.len()).collect();
        let mut out = vec![];
        while let Some(i) = left.first().copied() {
            left.remove(0);
            let pair = left.iter().enumerate().find_map(|(at, j)| {
                let (a, b) = (known[i].as_ref()?, known[*j].as_ref()?);
                Some((at, joined(c, a, b)?))
            });
            match pair {
                Some((at, sum)) => {
                    left.remove(at);
                    out.push(sum);
                }
                None => out.push(terms[i].clone()),
            }
        }
        let new = c.add_(out);
        if new != n {
            better.insert(n, new);
        }
    }
    if better.is_empty() {
        return None;
    }
    crate::subs::xreplace(std::slice::from_ref(e), &better)
        .ok()?
        .pop()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_shifts_need_the_exponential_form() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        for (e, new) in [
            (
                "cosh(a)*Shi(x) - sinh(a)*Chi(x)",
                Some("exp(-a)*Ei(x)/2 - exp(a)*Ei(-x)/2"),
            ),
            (
                "b*cosh(a)*Chi(x) + b*sinh(a)*Shi(x) + x",
                Some("b*exp(a)*Ei(x)/2 + b*exp(-a)*Ei(-x)/2 + x"),
            ),
            (
                "cosh(9)*Shi(x) - sinh(9)*Chi(x)",
                Some("exp(-9)*Ei(x)/2 - exp(9)*Ei(-x)/2"),
            ),
            ("cosh(1)*Shi(x) + sinh(1)*Chi(x)", None),
            ("cosh(a)*Shi(x) - sinh(b)*Chi(x)", None),
            ("cosh(a)*Shi(x) - 2*sinh(a)*Chi(x)", None),
        ] {
            assert_eq!(exponential_form(&c, &parse(e)), new.map(parse), "{e}");
        }
        let x = c.symbol("x");
        let f = parse("sinh(x - a)/x");
        let answer =
            super::super::tidy::tidy(&c, &f, &x, &parse("cosh(a)*Shi(x) - sinh(a)*Chi(x)"));
        assert_eq!(answer, parse("exp(-a)*Ei(x)/2 - exp(a)*Ei(-x)/2"));
    }
}
