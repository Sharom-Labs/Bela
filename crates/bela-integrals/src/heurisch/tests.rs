use super::{HeurischOpts, next_permutation};
use crate::Context;
use crate::expr::{Expr, Func};
#[allow(unused_imports)]
use crate::prelude::*;

fn h(c: &Context, f: &Expr, x: &Expr) -> String {
    match c.heurisch(f, x, &HeurischOpts::default()).unwrap() {
        Some(r) => r.to_string(),
        None => "None".into(),
    }
}

#[test]
fn heurisch_elementary() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let y = c.symbol("y");
    assert_eq!(h(&c, &c.pow_(&x, &c.int(2)), &x), "x**3/3");
    let xs = c.mul_(vec![x.clone(), c.mf(Func::Sin, &x)]);
    assert_eq!(h(&c, &xs, &x), "-x*cos(x) + sin(x)");
    let yt = c.mul_(vec![y.clone(), c.mf(Func::Tan, &x)]);
    assert_eq!(h(&c, &yt, &x), "y*log(tan(x)**2 + 1)/2");
    // exp(-x**2) needs the hints
    let g = c.mf(Func::Exp, &c.neg_(&c.pow_(&x, &c.int(2))));
    assert_eq!(h(&c, &g, &x), "None");
    let opts = HeurischOpts {
        hints: Some(vec![]),
        ..Default::default()
    };
    let r = c.heurisch(&g, &x, &opts).unwrap().unwrap();
    assert_eq!(r.to_string(), "sqrt(pi)*erf(x)/2");
}

#[test]
fn rounded_quotients_are_no_error() {
    // The rational function 1/(a + 3.1*x) does not cancel exactly.
    let c = Context::new();
    crate::test_support::install_subsystems();
    let (a, x) = (c.symbol("a"), c.symbol("x"));
    let sum = c.add_(vec![a, c.mul_(vec![c.float(3.1), x.clone()])]);
    let f = c.div_(&c.mf(Func::Log, &sum), &x);
    assert_eq!(h(&c, &f, &x), "None");
}

#[test]
fn heurisch_wrapper_piecewise() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let n = c.symbol("n");
    let f = c.mf(Func::Cos, &c.mul_(vec![n.clone(), x.clone()]));
    let r = c
        .heurisch_wrapper(&f, &x, &HeurischOpts::default())
        .unwrap()
        .unwrap();
    assert_eq!(
        r.to_string(),
        "Piecewise((sin(n*x)/n, Ne(n, 0)), (x, True))"
    );
}

#[test]
fn heurisch_wrapper_gaussian_parameter() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let a = c.symbol("a");
    let exponent = c.neg_(&c.mul_(vec![a, c.pow_(&x, &c.int(2))]));
    let f = c.mf(Func::Exp, &exponent);
    let opts = HeurischOpts {
        hints: Some(vec![]),
        ..Default::default()
    };
    let result = c.heurisch_wrapper(&f, &x, &opts).unwrap().unwrap();
    assert_eq!(
        result.to_string(),
        "Piecewise((sqrt(pi)*erf(sqrt(a)*x)/(2*sqrt(a)), Ne(a, 0)), (x, True))"
    );
}

#[test]
fn permutations_in_itertools_order() {
    let mut p = Some(vec![0, 1, 2]);
    let mut seen = vec![];
    while let Some(q) = p {
        p = next_permutation(&q);
        seen.push(q);
    }
    assert_eq!(
        seen,
        vec![
            vec![0, 1, 2],
            vec![0, 2, 1],
            vec![1, 0, 2],
            vec![1, 2, 0],
            vec![2, 0, 1],
            vec![2, 1, 0]
        ]
    );
}
