use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

#[test]
fn inverse_restores_original_function_before_automatic_reconstruction() {
    crate::test_support::install_subsystems();
    crate::install();
    bela_polys_factor::install();
    bela_polytools::install();
    let c = Context::new();
    let x = c.symbol("x");
    let d = c.dummy(Some("rotation"), &[], None).unwrap();
    for f in [
        Func::Sin,
        Func::Cos,
        Func::Tan,
        Func::Cot,
        Func::Sec,
        Func::Csc,
    ] {
        // Rebuilding this parent first can yield a hyperbolic function, a
        // scalar times one, or a reciprocal containing the still-free d.
        let input = c.ff(f, &c.fm(&d, &c.ff(Func::Sin, &c.fm(&d, &x))));
        let inner = c.div_(&c.ff(Func::Sinh, &x), &c.imaginary_unit());
        let argument = c.fm(&c.neg_(&c.imaginary_unit()), &inner);
        // The existing inverse rule's imaginary sech/csch evaluation uses
        // reciprocal cos/sin, not a new sec/csc canonical-form adoption.
        let expected = match f {
            Func::Sec => c.div_(&c.one(), &c.ff(Func::Cos, &argument)),
            Func::Csc => c.div_(&c.one(), &c.ff(Func::Sin, &argument)),
            _ => c.ff(f, &argument),
        };
        let actual = c.osbornei(&input, &d).unwrap();
        assert_eq!(actual, expected, "{f:?}: {input}");
        assert_eq!(c.free_symbols(&actual), c.free_symbols(&x));
    }
}

#[test]
fn already_hyperbolic_terms_use_the_same_inverse_rotation_for_all_parities() {
    crate::test_support::install_subsystems();
    crate::install();
    bela_polys_factor::install();
    bela_polytools::install();
    let c = Context::new();
    let x = c.symbol("x");
    let p = c.symbol("p");
    let d = c.dummy(Some("rotation"), &[], None).unwrap();
    for f in [
        Func::Sinh,
        Func::Cosh,
        Func::Tanh,
        Func::Coth,
        Func::Sech,
        Func::Csch,
    ] {
        let input = c.ff(f, &c.fa(&c.fm(&d, &x), &p));
        let expected = c.ff(f, &c.fa(&c.fm(&c.neg_(&c.imaginary_unit()), &x), &p));
        let actual = c.osbornei(&input, &d).unwrap();
        assert_eq!(actual, expected);
        assert!(!c.free_symbols(&actual).contains(&d));
        let held = c.ff_raw(f, &c.zero());
        assert_eq!(c.osbornei(&held, &d).unwrap(), held);
    }
}

#[test]
fn all_nested_hyperbolic_roundtrips_restore_user_symbols_and_masks() {
    crate::test_support::install_subsystems();
    crate::install();
    bela_polys_factor::install();
    bela_polytools::install();
    let c = Context::new();
    let x = c.dummy(Some("user"), &[], None).unwrap();
    let p = c.symbol("p");
    let families = [
        Func::Sinh,
        Func::Cosh,
        Func::Tanh,
        Func::Coth,
        Func::Sech,
        Func::Csch,
    ];
    for outer in families {
        for inner in families {
            let input = c.ff(outer, &c.fa(&c.ff(inner, &x), &c.ff(Func::Sin, &p)));
            let (masked, back) = c.hyper_as_trig(&input).unwrap();
            let result = c.hyper_as_trig_back(&masked, &back).unwrap();
            assert_eq!(result, input, "{outer:?}/{inner:?}");
            assert_eq!(c.free_symbols(&result), c.free_symbols(&input));
        }
    }
    let (masked, d, back) = c.hyper_as_trig_pub(&c.ff(Func::Sinh, &x)).unwrap();
    let foreign = Context::new();
    assert_eq!(
        foreign.hyper_as_trig_pub(&x).err(),
        Some(Error::ContextMismatch)
    );
    assert_eq!(
        foreign.hyper_as_trig_back_pub(&masked, &d, &back),
        Err(Error::ContextMismatch)
    );
    assert_eq!(
        c.hyper_as_trig_back_pub(&masked, &d, &back).unwrap(),
        c.ff(Func::Sinh, &x)
    );
}

#[test]
fn product_to_sum_restores_odd_imaginary_term_with_correct_sign() {
    crate::test_support::install_subsystems();
    crate::install();
    bela_polys_factor::install();
    bela_polytools::install();
    let c = Context::new();
    let x = c.symbol("x");
    let p = c.symbol("p");
    let ip = c.fm(&c.imaginary_unit(), &p);
    let input = c.fm(
        &c.ff(Func::Sinh, &c.fa(&x, &ip)),
        &c.ff(Func::Cosh, &c.sub_(&x, &ip)),
    );
    let (masked, back) = c.hyper_as_trig(&input).unwrap();
    let sum = c.tr8(&masked, true).unwrap();
    let result = c.hyper_as_trig_back(&sum, &back).unwrap();
    let expected = c.div_(
        &c.fa(
            &c.ff(Func::Sinh, &c.fm(&c.int(2), &x)),
            &c.fm(&c.imaginary_unit(), &c.ff(Func::Sin, &c.fm(&c.int(2), &p))),
        ),
        &c.int(2),
    );
    assert_eq!(c.expand_(&result), c.expand_(&expected));
    // The safe high-level original is not retargeted to master's wrong sign.
    assert_eq!(c.futrig(&input, true).unwrap(), input);
}

#[test]
fn both_exact_pr_29121_originals_have_no_unbound_rotation_dummy() {
    crate::test_support::install_subsystems();
    crate::install();
    bela_polys_factor::install();
    bela_polytools::install();
    let c = Context::new();
    let x = c.symbol("x");
    let half = c.div_(&x, &c.int(2));
    let quarter = c.div_(&x, &c.int(4));
    let sh = c.ff(Func::Sinh, &half);
    let ch = c.ff(Func::Cosh, &half);
    let b = c.div_(
        &c.fm(&c.imaginary_unit(), &c.ff(Func::Atan, &sh)),
        &c.int(2),
    );
    let plus = c.fa(&quarter, &b);
    let minus = c.sub_(&quarter, &b);
    let first = c.neg_(&c.fm(&c.ff(Func::Sinh, &minus), &c.ff(Func::Sinh, &plus)));
    let root = c.pow_(
        &c.fa(&c.pow_(&sh, &c.int(2)), &c.one()),
        &c.rational(1, 2).unwrap(),
    );
    let expected_first = c.fa(
        &c.neg_(&c.div_(&ch, &c.int(2))),
        &c.div_(&c.one(), &c.fm(&c.int(2), &root)),
    );
    let z = c.fm(&c.ff(Func::Cosh, &plus), &c.ff(Func::Cosh, &c.neg_(&minus)));
    let z1 = c.fm(
        &c.fm(&c.neg_(&c.imaginary_unit()), &c.ff(Func::Sinh, &plus)),
        &c.fm(
            &c.neg_(&c.imaginary_unit()),
            &c.ff(Func::Sinh, &c.neg_(&minus)),
        ),
    );
    let second = c.fm(&ch, &c.sub_(&z, &z1));
    for (input, expected) in [(first, expected_first), (second, c.div_(&ch, &root))] {
        let result = c.futrig(&input, true).unwrap();
        assert_eq!(c.free_symbols(&result), c.free_symbols(&expected));
        // The low-level pass may leave either expression uncontracted.
        // Compare the value at regular points, not the choice of form.
        for at in [c.int(-2), c.rational(2, 3).unwrap(), c.int(3)] {
            let residual = c.sub_(&result, &expected);
            let residual = c.subs(&residual, &x, &at).unwrap();
            let (re, im) = c.evalf_complex(&residual, 96).unwrap();
            let float = |n| bela_mp::mpf::to_float(n, bela_mp::Rnd::Nearest);
            assert!(float(&re).hypot(float(&im)) < 1e-20);
        }
    }
}
