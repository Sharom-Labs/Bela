//! Another antiderivative with the same derivative where the rules' own choice
//! is awkward on the real line.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;

/// `primitive`, with
///
/// - `u` for `log(exp(u))`, which jumps wherever `u` leaves the strip of the
///   principal logarithm, and
/// - `acoth(u)` for `atanh(u)` where `u` is outside `-1..1` on the real line.
///   Both have the derivative `u'/(1 - u**2)`; `acoth` is real there and
///   `atanh` is not, so an answer for a real integrand stays real,
/// - `Chi(u)` for `Ci(I*u)`, which is less by a constant and real where `u`
///   is positive,
/// - `I*u + v` for `I*(u - I*v)`, and
/// - exponential integrals for some pairs of hyperbolic ones.
pub(super) fn tidy(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> Expr {
    // What replaces a product still has its factors as they were.
    let once = step(c, f, x, primitive);
    let better = if once == *primitive {
        once
    } else {
        step(c, f, x, &once)
    };
    let better = common_exponential(c, &better).unwrap_or(better);
    match super::exponential_integrals::exponential_form(c, &better) {
        Some(e) if super::verify::antiderivative(c, f, x, &e) => e,
        _ => better,
    }
}

/// `(u + v)*exp(w)` for `u*exp(w) + v*exp(w)`: shorter, and a quotient by
/// `exp(w)` cancels.
fn common_exponential(c: &Context, e: &Expr) -> Option<Expr> {
    let Node::Add(terms) = e.node() else {
        return None;
    };
    let factors = |t: &Expr| match t.node() {
        Node::Mul(factors) => factors.to_vec(),
        _ => vec![t.clone()],
    };
    let common = factors(terms.first()?).into_iter().find(|p| {
        matches!(p.node(), Node::Func(Func::Exp, _)) && terms.iter().all(|t| factors(t).contains(p))
    })?;
    let rest = terms.iter().map(|t| {
        let others = factors(t).into_iter().filter(|p| *p != common).collect();
        c.mul_(others)
    });
    Some(c.mul_(vec![c.add_(rest.collect()), common.clone()]))
}

fn step(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> Expr {
    let mut better: ExprMap<Expr> = ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(primitive)) {
        let new = match n.node() {
            Node::Func(Func::Log, a) => match a[0].node() {
                Node::Func(Func::Exp, u) => Some(u[0].clone()),
                _ => None,
            },
            Node::Func(Func::Atanh, a) if super::verify::outside_unit_interval(c, f, x, &a[0]) => {
                c.func(Func::Acoth, a).ok()
            }
            Node::Func(Func::Ci, a) => {
                without_unit(c, &a[0]).and_then(|u| c.func(Func::Chi, &[u]).ok())
            }
            Node::Mul(factors) => without_imaginary_factor(c, factors),
            _ => None,
        };
        if let Some(new) = new {
            better.insert(n, new);
        }
    }
    if better.is_empty() {
        return primitive.clone();
    }
    let replaced = crate::subs::xreplace(std::slice::from_ref(primitive), &better)
        .ok()
        .and_then(|mut e| e.pop());
    let failed = crate::build::take_pending_error().is_some();
    match replaced {
        Some(e) if !failed && super::verify::antiderivative(c, f, x, &e) => e,
        _ => primitive.clone(),
    }
}

/// `u` for `I*u`, also where it is a sum.
fn without_unit(c: &Context, e: &Expr) -> Option<Expr> {
    if let Node::Add(terms) = e.node() {
        let rest: Option<Vec<Expr>> = terms.iter().map(|t| without_unit(c, t)).collect();
        return Some(c.add_(rest?));
    }
    let Node::Mul(factors) = e.node() else {
        return None;
    };
    let unit = |e: &&Expr| matches!(e.node(), Node::Special(Special::ImaginaryUnit));
    factors.iter().find(unit)?;
    let rest = factors.iter().filter(|e| !unit(e)).cloned().collect();
    Some(c.mul_(rest))
}

/// The product with its factor `I` multiplied into a sum that has terms with
/// `I` themselves.
fn without_imaginary_factor(c: &Context, factors: &[Expr]) -> Option<Expr> {
    let unit = |e: &Expr| matches!(e.node(), Node::Special(Special::ImaginaryUnit));
    let at = factors.iter().position(unit)?;
    let imaginary = |t: &Expr| matches!(t.node(), Node::Mul(a) if a.iter().any(unit));
    let (sum, terms) = factors
        .iter()
        .enumerate()
        .find_map(|(i, e)| match e.node() {
            Node::Add(terms) if terms.iter().any(imaginary) => Some((i, terms)),
            _ => None,
        })?;
    let product = |t: &Expr| c.mul_(vec![factors[at].clone(), t.clone()]);
    let mut out = vec![c.add_(terms.iter().map(product).collect())];
    out.extend(
        factors
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != at && *i != sum)
            .map(|(_, e)| e.clone()),
    );
    Some(c.mul_(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_common_exponential_is_a_factor() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let parse = |s| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let factored = common_exponential(&c, &parse("x*exp(a*x)/a - exp(a*x)/a**2"));
        assert_eq!(factored, Some(parse("(x/a - 1/a**2)*exp(a*x)")));
        assert_eq!(common_exponential(&c, &parse("exp(x) + x")), None);
    }

    #[test]
    fn the_cosine_integral_off_the_real_line_becomes_the_hyperbolic_one() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let parse = |s| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let answer = tidy(
            &c,
            &parse("a*cosh(a/x)/x"),
            &c.symbol("x"),
            &parse("-a*Ci(I*a/x)"),
        );
        assert_eq!(answer, parse("-a*Chi(a/x)"));
        // Also inside a product that changes itself.
        let answer = tidy(
            &c,
            &parse("a*cosh(a/x)/x - 1/x**2"),
            &c.symbol("x"),
            &parse("I*(I*a*Ci(I*a/x) - I/x)"),
        );
        assert_eq!(answer, parse("-a*Chi(a/x) + 1/x"));
    }
}
