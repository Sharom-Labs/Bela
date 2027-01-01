//! `solve` on equations with factors that are never zero.
#[allow(unused_imports)]
use crate::prelude::*;
use proptest::prelude::*;

use crate::expr::{Context, Expr, Func};
use crate::solve::{SolveFlags, SolveOutput};

fn solve_for(c: &Context, f: &Expr, x: &Expr) -> Vec<Expr> {
    match c
        .solve(
            vec![f.clone()],
            true,
            vec![x.clone()],
            false,
            SolveFlags::default(),
        )
        .unwrap()
    {
        SolveOutput::Exprs(v) => v,
        other => panic!("solve returns a list, not {other:?}"),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// `exp(z)` and `b**z` (constant b != 0) never vanish, so a checked
    /// solve has no root from them, whatever the size of the exponent: the
    /// answer must not come from the polynomial `exp(x)**k` of degree k.
    /// A factor that can vanish keeps its root.
    #[test]
    fn never_zero_factors_have_no_roots(
        k in prop_oneof![1i64..50, 1_000_000i64..10_000_000],
        negative in any::<bool>(),
        (p, q) in (1i64..9, 1i64..9),
        form in 0usize..4,
        times_x in any::<bool>(),
    ) {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let y = c.symbol("y");
        let k = c.int(if negative { -k } else { k });
        let b = c.rat(p.into(), q.into());
        let kx = c.mul_(vec![k, x.clone()]);
        let f = match form {
            0 => c.func_(Func::Exp, vec![kx]),
            1 => c.func_(Func::Exp, vec![c.add_(vec![kx, b])]),
            2 => c.func_(Func::Exp, vec![c.mul_(vec![kx, y])]),
            _ => c.pow_(&c.add_(vec![b, c.imaginary_unit()]), &kx),
        };
        let (f, roots) = if times_x {
            (c.mul_(vec![x.clone(), f]), vec![c.zero()])
        } else {
            (f, vec![])
        };
        prop_assert_eq!(solve_for(&c, &f, &x), roots);
    }
}

#[test]
fn a_small_nonzero_denominator_is_not_a_pole() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let scale = c.int(1_000_000_000_000);
    let d = c.func_(Func::Sin, vec![c.div_(&x, &scale)]);
    // Only x=1 is a zero; x=0 is an excluded pole, not a second solution.
    let f = c.div_(&c.mul_(vec![x.clone(), c.sub_(&x, &c.one())]), &d);
    assert_eq!(solve_for(&c, &f, &x), vec![c.one()]);
}

#[test]
fn positive_power_equation_keeps_only_the_principal_root() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    use crate::assume::Fact;
    let x = c.symbol_with("x", &[(Fact::Positive, true)]).unwrap();
    let y = c.symbol_with("y", &[(Fact::Positive, true)]).unwrap();
    let f = c.sub_(
        &c.mul_(vec![y.clone(), c.pow_(&x, &c.rational(9, 8).unwrap())]),
        &c.mul_(vec![c.int(32), c.pow_(&x, &c.half())]),
    );
    let roots = solve_for(&c, &f, &x);
    assert_eq!(roots.len(), 1);
    // Division by sqrt(x) is valid here, and x**(5/8) = 32/y
    // has one positive root. At y=1 that root is 2**8.
    assert_eq!(c.subs(&roots[0], &y, &c.one()).unwrap(), c.int(256));
}

/// A term with an infinite factor is infinite or undefined for all values of
/// the symbols, so the sum is never 0. Without one, an equation that no method
/// solves is an error.
#[test]
fn an_infinite_term_leaves_no_solution() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let read = |source: &str| bela_parsing::sympy::parse_expr(&c, source).unwrap();
    for source in [
        "y + (x + zoo)*(x**2)**y",
        "x*sqrt(1 - x/2) - oo*p*(x**2)**y",
    ] {
        assert!(solve_for(&c, &read(source), &x).is_empty(), "{source}");
    }
    let unsolved = c.solve(
        vec![read("y + (x + 1)*(x**2)**y")],
        true,
        vec![x],
        false,
        SolveFlags::default(),
    );
    assert!(matches!(unsolved, Err(crate::Error::NotImplemented(_))));
}
