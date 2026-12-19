//! Phase-2 calculus regressions for the combined apply/build; not run in prep.
use bela_core::function::FunctionHead;
use bela_core::{Compound, Context};
use bela_series::finite_diff::Points;
#[allow(unused_imports)]
use bela_series::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

fn context() -> Context {
    bela_engine::install_all();
    Context::new()
}

#[test]
fn domain_and_inequality_algorithms_share_the_sets_owner() {
    let c = context();
    let x = c.symbol("x");
    let square = c.pow_(&x, &c.int(2));
    assert_eq!(
        c.function_range(&square, &x, &c.reals()).unwrap(),
        c.interval(&c.zero(), &c.oo(), false, true).unwrap()
    );
    let pole = c.div_(&c.one(), &x);
    assert_eq!(
        c.singularities(&pole, &x, &c.reals()).unwrap(),
        c.finite_set(vec![c.zero()], true).unwrap()
    );
    let zero_power = c.pow_(&c.zero(), &x);
    assert_eq!(
        c.continuous_domain(&zero_power, &x, &c.reals()).unwrap(),
        c.interval(&c.zero(), &c.oo(), true, true).unwrap()
    );
}

#[test]
fn finite_difference_weights_are_owned_by_series() {
    let c = context();
    let grid = [c.zero(), c.one()];
    let weights = c.finite_diff_weights(1, &grid, &c.zero());
    assert_eq!(weights[1][1], vec![c.int(-1), c.one()]);
    assert_eq!(c.apply_finite_diff(1, &grid, &grid, &c.zero()), c.one());

    let x = c.symbol("x");
    let head = FunctionHead::undefined("v", &[]).unwrap();
    let v = c.apply(&head, std::slice::from_ref(&x)).unwrap();
    let derivative = c
        .derivative_(&v, vec![(x.clone(), c.one())], false)
        .unwrap();
    let difference = c
        .as_finite_diff(
            &derivative,
            &Points::List(grid.to_vec()),
            Some(&c.zero()),
            Some(&x),
        )
        .unwrap();
    let right = c.apply(&head, &[c.one()]).unwrap();
    let left = c.apply(&head, &[c.zero()]).unwrap();
    assert_eq!(difference, c.sub_(&right, &left));
}

#[test]
fn euler_first_variation_is_owned_by_solvers() {
    let c = context();
    let x = c.symbol("x");
    let head = FunctionHead::undefined("u", &[]).unwrap();
    let u = c.apply(&head, std::slice::from_ref(&x)).unwrap();
    let lagrangian = c.div_(&c.pow_(&u, &c.int(2)), &c.int(2));
    let equations = c
        .euler_equations(&lagrangian, std::slice::from_ref(&u), &[x])
        .unwrap();
    assert_eq!(
        equations,
        vec![c.relational(Compound::Equality, &u, &c.zero()).unwrap()]
    );
}
