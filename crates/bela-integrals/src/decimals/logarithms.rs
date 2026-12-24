//! The sums of an integrand in the logarithms of its antiderivative.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr, Func, Node};
use crate::has;
use crate::number::Number;
use crate::traverse::post_order;

/// The antiderivative `e` of `f` with `log(u)` for `log(k*u)`, where `u` is a
/// sum of `f` and `k` a positive number: the methods clear denominators, such
/// as those of `51.05*x + 1`. The two differ by a constant as terms, or as a
/// factor of a constant.
pub(super) fn with_sums_of_integrand(c: &Context, f: &Expr, x: &Expr, e: &Expr) -> Expr {
    let sums: Vec<Expr> = post_order(std::slice::from_ref(f))
        .into_iter()
        .filter(|n| matches!(n.node(), Node::Add(_)) && has(n, x))
        .collect();
    if sums.is_empty() {
        return e.clone();
    }
    terms(c, &sums, x, e)
}

fn terms(c: &Context, sums: &[Expr], x: &Expr, e: &Expr) -> Expr {
    match e.node() {
        Node::Add(parts) => c.add_(parts.iter().map(|t| terms(c, sums, x, t)).collect()),
        Node::Mul(factors) => {
            let mut with_x = (0..factors.len()).filter(|i| has(&factors[*i], x));
            let (Some(at), None) = (with_x.next(), with_x.next()) else {
                return e.clone();
            };
            let mut factors = factors.to_vec();
            factors[at] = logarithm(c, sums, &factors[at]);
            c.mul_(factors)
        }
        Node::Func(Func::Piecewise, _) => {
            let cases = e.args().iter().map(|case| {
                let mut parts = case.args().to_vec();
                let value = parts.first_mut()?;
                *value = terms(c, sums, x, value);
                c.rebuild_r(case, parts).ok()
            });
            cases
                .collect::<Option<Vec<_>>>()
                .and_then(|cases| c.rebuild_r(e, cases).ok())
                .unwrap_or_else(|| e.clone())
        }
        _ => logarithm(c, sums, e),
    }
}

fn logarithm(c: &Context, sums: &[Expr], e: &Expr) -> Expr {
    let Node::Func(Func::Log, a) = e.node() else {
        return e.clone();
    };
    sums.iter()
        .find(|sum| is_positive_multiple(c, &a[0], sum))
        .map_or_else(|| e.clone(), |sum| c.func_(Func::Log, vec![sum.clone()]))
}

/// Whether `u` is `k*sum` for a positive rational number `k`.
fn is_positive_multiple(c: &Context, u: &Expr, sum: &Expr) -> bool {
    let (Node::Add(u_terms), Node::Add(terms)) = (u.node(), sum.node()) else {
        return false;
    };
    if u_terms.len() != terms.len() {
        return false;
    }
    let Some(first) = terms.iter().find(|t| t.as_number().is_none()) else {
        return false;
    };
    let over = c.pow_(first, &c.integer(-1));
    u_terms.iter().any(|t| {
        let ratio = c.mul_(vec![t.clone(), over.clone()]);
        matches!(ratio.as_number(), Some(n @ (Number::Integer(_) | Number::Rational(_))) if !n.is_negative())
            && *u == c.add_(terms.iter().map(|t| c.mul_(vec![ratio.clone(), t.clone()])).collect())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_constants_are_dropped() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let f = parse("1/(1 - 51*x*y/20)");
        for (e, wanted) in [
            (
                "-20*log(20 - 51*x*y)/(51*y)",
                "-20*log(1 - 51*x*y/20)/(51*y)",
            ),
            ("x + log(20 - 51*x*y)", "x + log(1 - 51*x*y/20)"),
            // Not a constant, and `I*pi` more.
            ("x*log(20 - 51*x*y)", "x*log(20 - 51*x*y)"),
            ("log(20 - 51*x*y)**2", "log(20 - 51*x*y)**2"),
            ("log(51*x*y - 20)", "log(51*x*y - 20)"),
            ("log(21 - 51*x*y)", "log(21 - 51*x*y)"),
        ] {
            let found = with_sums_of_integrand(&c, &f, &x, &parse(e));
            assert_eq!(found, parse(wanted), "{e}");
        }
    }
}
