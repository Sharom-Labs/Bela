//! The derivative of an answer with special functions. Their factors are often
//! constant between two jumps, such as `sqrt(4*x**2 + 4)/sqrt(x**2 + 1)`, but
//! the usual derivative of these is a sum that only adds up to zero, for which
//! every value of the functions would be needed.
use crate::expr::{Context, Expr, Node};
use crate::has;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;

/// Whether `e` is made of numbers, symbols, and their whole powers.
fn is_rational(e: &Expr) -> bool {
    match e.node() {
        Node::Number(Number::Integer(_) | Number::Rational(_)) | Node::Symbol(_) => true,
        Node::Add(args) | Node::Mul(args) => args.iter().all(is_rational),
        Node::Pow([base, n]) => {
            matches!(n.node(), Node::Number(Number::Integer(_))) && is_rational(base)
        }
        _ => false,
    }
}

/// A root of a rational function: its base and its exponent.
fn root(e: &Expr) -> Option<(&Expr, &Expr)> {
    match e.node() {
        Node::Pow([base, n])
            if matches!(n.node(), Node::Number(Number::Rational(_))) && is_rational(base) =>
        {
            Some((base, n))
        }
        _ => None,
    }
}

/// The derivative of `e`, with that of the roots in a product as one rational
/// function times the product: `b**n` has the derivative `b**n * n*b'/b`.
pub(super) fn slope(c: &Context, e: &Expr, x: &Expr) -> crate::Result<Expr> {
    if !has(e, x) {
        return Ok(c.zero());
    }
    match e.node() {
        Node::Add(terms) => {
            let terms: crate::Result<Vec<Expr>> = terms.iter().map(|t| slope(c, t, x)).collect();
            Ok(c.add_(terms?))
        }
        Node::Mul(factors) => of_product(c, factors, x),
        _ => crate::diff::diff(e, x),
    }
}

fn of_product(c: &Context, factors: &[Expr], x: &Expr) -> crate::Result<Expr> {
    // A function in a sum has its own roots beside it.
    let sum = factors.iter().position(|f| {
        matches!(f.node(), Node::Add(_)) && !super::super::doubles::functions(f).is_empty()
    });
    if let Some(k) = sum
        && let Node::Add(terms) = factors[k].node()
    {
        let mut all = vec![];
        for t in terms.iter() {
            let mut factors = factors.to_vec();
            factors[k] = t.clone();
            all.push(slope(c, &c.mul_(factors), x)?);
        }
        return Ok(c.add_(all));
    }
    let (roots, others): (Vec<Expr>, Vec<Expr>) = factors
        .iter()
        .cloned()
        .partition(|f| has(f, x) && root(f).is_some());
    if roots.len() < 2 {
        return crate::diff::diff(&c.mul_(factors.to_vec()), x);
    }
    let mut rates = vec![];
    for (base, n) in roots.iter().filter_map(root) {
        let change = c.mul_(vec![n.clone(), crate::diff::diff(base, x)?]);
        rates.push(c.div_(&change, base));
    }
    let rate = c.cancel(&c.add_(rates), &[])?;
    let (roots, others) = (c.mul_(roots), c.mul_(others));
    let change = crate::diff::diff(&others, x)?;
    Ok(c.add_(vec![
        c.mul_(vec![rate, roots.clone(), others]),
        c.mul_(vec![roots, change]),
    ]))
}

#[cfg(test)]
mod tests {
    use super::slope;

    /// No value of the elliptic integral is needed where its factor is constant.
    #[test]
    fn a_factor_with_derivative_zero() {
        let c = crate::expr::Context::new();
        crate::test_support::install_subsystems();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let constant = "sqrt(k + p*x**2)/(sqrt(a*(k + p*x**2)/(k*(a + x**2)))*sqrt(a + x**2))";
        let e = parse(&format!("{constant}*elliptic_f(atan(x), m) + sqrt(x)*x"));
        let found = slope(&c, &e, &parse("x")).unwrap();
        assert!(!found.to_string().contains("elliptic_f"), "{found}");
        assert!(found.to_string().contains("3*sqrt(x)/2"), "{found}");
    }
}
