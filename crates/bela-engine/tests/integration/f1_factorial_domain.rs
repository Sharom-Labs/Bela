use bela_core::build::factorial_support::has_nonfinite_factorial;
use bela_core::build::factorial_support::nonfinite_factorial_args;
use bela_core::rewrite::Target;
use bela_core::{Context, Func};
use bela_simplify::prelude::GammasimpContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

#[test]
fn nonfinite_factorial_scalar_domain_is_not_an_interval_or_function_domain() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let bounds = c.accum_new(&c.neg_oo(), &c.oo()).unwrap();
    let opaque = c.func_unevaluated(Func::Sin, &[c.oo()]).unwrap();
    for f in [Func::RisingFactorial, Func::FallingFactorial] {
        for nonfinite in [c.oo(), c.neg_oo(), c.zoo(), c.nan()] {
            assert!(nonfinite_factorial_args(f, &[nonfinite, x.clone()]));
        }
        // A fixed infinite order has no integer-order specialization;
        // its existing normalization/invalid-comparison protocol is separate.
        assert!(!nonfinite_factorial_args(f, &[x.clone(), c.oo()]));
        for value in [x.clone(), bounds.clone(), opaque.clone(), c.int(3)] {
            assert!(!nonfinite_factorial_args(f, &[value, x.clone()]));
        }
    }
    assert!(!nonfinite_factorial_args(Func::Sin, &[c.zoo()]));
}

#[test]
fn nonfinite_factorial_gamma_routes_preserve_existing_polynomial_specializations() {
    bela_engine::install_all();
    let c = Context::new();
    let k = c.symbol("k");
    for f in [Func::RisingFactorial, Func::FallingFactorial] {
        let input = c.func_(f, vec![c.zoo(), k.clone()]);
        assert_eq!(c.combsimp(&input).unwrap(), input);
        assert_eq!(c.gammasimp(&input).unwrap(), input);
        for piecewise in [false, true] {
            assert_eq!(
                c.rewrite(&input, Target::Gamma { piecewise }).unwrap(),
                input
            );
        }
        // For positive integer orders these are monic polynomials. Each
        // has a pole at complex infinity, not the finite value 1 or NaN.
        for degree in [1, 2, 3] {
            assert_eq!(c.func_(f, vec![c.zoo(), c.int(degree)]), c.zoo());
        }
    }
}

#[test]
fn nonfinite_factorial_nested_gamma_normalization_is_conservative() {
    bela_engine::install_all();
    let c = Context::new();
    let k = c.symbol("k");
    let factorial = c.func_(Func::FallingFactorial, vec![c.zoo(), k.clone()]);
    let expression = c.add_(vec![factorial, c.func_(Func::Gamma, vec![k])]);
    assert!(has_nonfinite_factorial(&expression));
    assert_eq!(c.combsimp(&expression).unwrap(), expression);
    assert_eq!(c.gammasimp(&expression).unwrap(), expression);
}
