//! Fractions with a square root in the coefficients, which Rubi's `PosQ` sees
//! simplified: with `q = sqrt(c/a)`, `(c*d - a*e*q)/(a*(e - d*q))` is `-q`.
use bela_core::traverse::post_order;
use bela_core::{Context, Expr, Node};
use bela_polytools::prelude::PolyRationalContext;

use crate::eval::{coefficient, poly_degree, rat_of};

/// The number of nodes.
fn size(e: &Expr) -> usize {
    1 + e.args().iter().map(size).sum::<usize>()
}

/// The radicands of the half-integer powers in `e`, without numbers.
fn radicands(c: &Context, e: &Expr) -> Vec<Expr> {
    let mut found: Vec<Expr> = vec![];
    for n in post_order(std::slice::from_ref(e)) {
        if let Node::Pow([base, exponent]) = n.node()
            && rat_of(exponent).is_some_and(|p| *p.denom() == 2.into())
            && !c.free_symbols(base).is_empty()
            && !found.contains(base)
        {
            found.push(base.clone());
        }
    }
    found
}

/// `e` as a fraction in lowest terms if that is shorter, where the square root
/// in `e`, one at most, is a variable and one symbol of the radicand is expressed
/// by it.
pub(crate) fn reduced(c: &Context, e: &Expr) -> Option<Expr> {
    const LARGEST: usize = 200;
    if !post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Add(_)))
        || size(e) > LARGEST
    {
        return None;
    }
    let found = radicands(c, e);
    let [radicand] = &found[..] else {
        return None;
    };
    let t = c.dummy(None, &[], None).ok()?;
    let (n, d) = c.numer_denom(&c.together(radicand).ok()?).ok()?;
    // Zero where `t` is the root.
    let relation = c.sub_(&c.mul_(vec![c.pow_(&t, &c.int(2)), d]), &n);
    let relation = c.expand(&relation).ok()?;
    let mut symbols: Vec<Expr> = c.free_symbols(radicand).into_iter().collect();
    symbols.sort_by_key(ToString::to_string);
    let (s, value) = symbols.into_iter().find_map(|s| {
        let one = poly_degree(&relation, &s) == Some(1);
        let first = one.then(|| coefficient(c, &relation, &s, 1).ok())??;
        let rest = coefficient(c, &relation, &s, 0).ok()?;
        (!first.is_zero()).then(|| (s, c.neg_(&c.div_(&rest, &first))))
    })?;
    // The powers of the root first: the symbol is in the radicand as well.
    let powers = post_order(std::slice::from_ref(e))
        .into_iter()
        .filter_map(|p| {
            let Node::Pow([base, exponent]) = p.node() else {
                return None;
            };
            let twice = c.mul_(vec![c.int(2), exponent.clone()]);
            (base == radicand && rat_of(exponent).is_some_and(|p| *p.denom() == 2.into()))
                .then(|| (p.clone(), c.pow_(&t, &twice)))
        });
    let rational = c.xreplace_one(e, &powers.collect());
    let rational = c.xreplace1(&rational, &s, &value);
    let short = c.cancel(&c.together(&rational).ok()?, &[]).ok()?;
    let root = c.sqrt(radicand).ok()?;
    // The symbol may be left in other places than the radicand.
    let short = c.xreplace1(&short, &t, &root);
    (size(&short) < size(e)).then_some(short)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fraction_that_is_a_root() {
        bela_engine::install_all();
        let c = Context::new();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        for (e, short) in [
            (
                "(c*d - a*e*sqrt(c/a))/(a*(e - d*sqrt(c/a)))",
                Some("-sqrt(c/a)"),
            ),
            (
                "-c*(c*d - a*e*sqrt(c/a))/(a*c*d*sqrt(c/a) - a*c*e)",
                Some("-sqrt(c/a)"),
            ),
            ("(b + sqrt(b**2 - 4*a*c))/(2*c)", None),
            ("sqrt(a + b) + sqrt(c)", None),
            ("a + b", None),
        ] {
            assert_eq!(reduced(&c, &parse(e)), short.map(parse), "{e}");
        }
    }
}
