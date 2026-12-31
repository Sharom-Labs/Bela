//! The arguments of special functions in their plain form.
use bela_polytools::prelude::PolyRationalContext;

use super::choose::size;
use super::doubles;
use crate::expr::{Context, Expr, Node};
use crate::hash::ExprMap;
#[allow(unused_imports)]
use crate::prelude::*;

/// A larger argument is left as it is.
const LARGEST: usize = 150;

/// `primitive` with every argument of a special function as one fraction where
/// that is shorter: the rules put quotients into the coefficients of the next
/// integral, and `(a*d - b*c)*(a*d**2/(a*d - b*c) - b*c*d/(a*d - b*c))` is
/// `d*(a*d - b*c)`. Besides, the digits of its value don't cancel.
pub(super) fn plain(c: &Context, primitive: &Expr) -> Expr {
    let mut better: ExprMap<Expr> = ExprMap::default();
    for h in doubles::functions(primitive) {
        if !matches!(h.node(), Node::Func(..)) {
            continue;
        }
        let mut arguments: ExprMap<Expr> = ExprMap::default();
        for a in h.args() {
            if !has_nested_fraction(a) || size(a) > LARGEST {
                continue;
            }
            if let Ok(fraction) = c.together(a)
                && size(&fraction) < size(a)
            {
                arguments.insert(a.clone(), fraction);
            }
        }
        if !arguments.is_empty() {
            let new = c.xreplace_one(&h, &arguments);
            better.insert(h, new);
        }
    }
    let new = if better.is_empty() {
        None
    } else {
        Some(c.xreplace_one(primitive, &better))
    };
    let failed = crate::build::take_pending_error().is_some();
    new.filter(|_| !failed).unwrap_or_else(|| primitive.clone())
}

/// Whether `e` has a sum with a fraction in it.
fn has_nested_fraction(e: &Expr) -> bool {
    let fraction = |t: &Expr| {
        t.args().iter().chain([t]).any(|p| match p.node() {
            Node::Pow([base, exponent]) => {
                !matches!(base.node(), Node::Number(_))
                    && exponent.as_number().is_some_and(|n| n.is_negative())
            }
            _ => false,
        })
    };
    super::super::has_node(e, |n| match n.node() {
        Node::Add(terms) => terms.iter().any(fraction),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotients_inside_of_an_argument_are_taken_together() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        for (long, short) in [
            (
                "appellf1(1/2, 1/2, -m, 3/2, x, b*(1 - x)/((-a - b)*(a/(-a - b) + b/(-a - b))))",
                "appellf1(1/2, 1/2, -m, 3/2, x, b*(1 - x)/(a + b))",
            ),
            ("elliptic_f(x, 1/a + 1/b)", "elliptic_f(x, 1/a + 1/b)"),
            ("sin(1/(1/a + 1/b))", "sin(1/(1/a + 1/b))"),
        ] {
            assert_eq!(plain(&c, &parse(long)), parse(short), "{long}");
        }
    }
}
