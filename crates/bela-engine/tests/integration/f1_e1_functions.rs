//! Source-only phase-2 regressions; run at the coordinator's combined gate.
use bela_core::assume::Fact;
use bela_core::ext::special_functions;
use bela_core::rewrite::Target;
use bela_core::{Context, Error, Func};

#[test]
fn function_construction_and_nested_optional_facts_use_the_existing_provider() {
    bela_engine::install_all();
    let c = Context::new();
    for (f, args, value) in [
        (Func::Gamma, vec![c.int(4)], c.int(6)),
        (Func::Factorial, vec![c.int(5)], c.int(120)),
        (Func::Factorial2, vec![c.int(7)], c.int(105)),
        (Func::Binomial, vec![c.int(5), c.int(2)], c.int(10)),
        (Func::RisingFactorial, vec![c.int(3), c.int(2)], c.int(12)),
        (Func::Fibonacci, vec![c.int(8)], c.int(21)),
        (Func::Partition, vec![c.int(6)], c.int(11)),
        (Func::Totient, vec![c.int(12)], c.int(4)),
        (Func::Bernoulli, vec![c.one()], c.half()),
        (Func::Heaviside, vec![c.int(-1)], c.zero()),
        (Func::DiracDelta, vec![c.int(2)], c.zero()),
    ] {
        assert_eq!(c.func(f, &args).unwrap(), value);
    }
    let x = c.symbol("x");
    let methods = special_functions::get().unwrap();
    assert_eq!(
        methods.fact(&c, Func::Gamma, &[x.clone()], Fact::Real),
        Some(None)
    );
    assert_eq!(
        methods.fact(&c, Func::Gamma, &[x.clone()], Fact::Even),
        None
    );
    let p = c.symbol_with("p", &[(Fact::Positive, true)]).unwrap();
    assert_eq!(
        methods.fact(&c, Func::Gamma, &[p], Fact::Positive),
        Some(Some(true))
    );
    assert!(matches!(
        c.func(Func::DiracDelta, &[x, c.int(-1)]),
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        c.func(Func::Heaviside, &[c.imaginary_unit()]),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn derivatives_rewrites_conjugation_and_special_expansion_keep_their_class_rules() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let g = c.func_(Func::Gamma, vec![x.clone()]);
    let pg = c.func_(Func::Polygamma, vec![c.zero(), x.clone()]);
    assert_eq!(
        c.function_fdiff(&g, 0).unwrap(),
        c.mul_(vec![g.clone(), pg.clone()])
    );
    assert_eq!(
        c.function_fdiff(&pg, 0).unwrap(),
        c.default_fdiff(&pg, 0).unwrap()
    );
    assert!(matches!(
        c.function_fdiff(&pg, 2),
        Err(Error::InvalidArgument(_))
    ));
    let h = c.func_(Func::Heaviside, vec![x.clone(), c.half()]);
    let d = c.func_(Func::DiracDelta, vec![x.clone()]);
    assert_eq!(c.function_fdiff(&h, 0).unwrap(), d);
    assert_eq!(
        c.function_fdiff(&h, 1).unwrap(),
        c.default_fdiff(&h, 1).unwrap()
    );
    assert_eq!(
        c.function_fdiff(&d, 0).unwrap(),
        c.func_(Func::DiracDelta, vec![x.clone(), c.one()])
    );
    let shifted = c.func_(Func::Gamma, vec![c.add_(vec![x.clone(), c.one()])]);
    assert_eq!(
        c.expand_func(&shifted, false).unwrap(),
        c.mul_(vec![x.clone(), g.clone()])
    );
    let lg = c.func_(Func::LogGamma, vec![x.clone()]);
    assert_eq!(
        c.rewrite(&g, Target::Tractable).unwrap(),
        c.func_(Func::Exp, vec![lg])
    );
    let cx = c.func_(Func::Conjugate, vec![x.clone()]);
    assert_eq!(
        c.func_(Func::Conjugate, vec![g]),
        c.func_(Func::Gamma, vec![cx])
    );
    let factorial = c.func_(Func::Factorial, vec![x.clone()]);
    assert_eq!(
        c.rewrite(&factorial, Target::Gamma { piecewise: true })
            .unwrap(),
        shifted
    );
    let scaled = c.func_(Func::DiracDelta, vec![c.mul_(vec![c.int(2), x.clone()])]);
    assert_eq!(
        c.expand_diracdelta_hint(&scaled, Some(&x), true).unwrap(),
        c.mul_(vec![c.half(), d])
    );
}

#[test]
fn partition_and_binomial_modular_overrides_are_not_generic_modulo_fallbacks() {
    bela_engine::install_all();
    let c = Context::new();
    let rules = special_functions::get().unwrap();
    let p = c.func_unevaluated(Func::Partition, &[c.int(5)]).unwrap();
    assert_eq!(rules.modulo(&c, &p, &c.int(7)), Some(c.zero()));
    assert_eq!(c.mod_(&p, &c.int(7)), c.zero());
    let b = c
        .func_unevaluated(Func::Binomial, &[c.int(10), c.int(3)])
        .unwrap();
    assert_eq!(rules.modulo(&c, &b, &c.int(7)), Some(c.one()));
    assert_eq!(c.mod_(&b, &c.int(7)), c.one());
}

#[test]
fn numeric_adapters_keep_binary_precision_extra_bits_poles_and_handled_none() {
    bela_engine::install_all();
    let c = Context::new();
    let prec = 91;
    let a = [c.rational(3, 2).unwrap()];
    let held = c.func_unevaluated(Func::Gamma, &a).unwrap();
    let m = c.function_mpmath_args(&a, prec + 5).unwrap();
    let expected = bela_mp::context::gamma::gamma(&m[0], prec).unwrap();
    assert_eq!(
        c.eval_evalf(&held, prec),
        Some(c.mpmath_expr(expected, prec))
    );
    let a = [c.zero(), c.rational(3, 2).unwrap()];
    let s = c.to_mpmath_checked(&a[0], prec + 12, true).unwrap();
    let z = c.to_mpmath_checked(&a[1], prec + 12, true).unwrap();
    let expected = bela_mp::context::gamma::polygamma(&s, &z, prec)
        .unwrap()
        .unwrap()
        .unwrap();
    let rules = special_functions::get().unwrap();
    assert_eq!(
        rules.evalf(&c, Func::Polygamma, &a, prec),
        Some(Some(c.mpmath_expr(expected, prec)))
    );
    assert_eq!(
        rules.evalf(&c, Func::Polygamma, &[c.zero(), c.zero()], prec),
        Some(Some(c.zoo()))
    );
    assert_eq!(
        rules.evalf(&c, Func::Erfcinv, &[c.half()], prec),
        Some(None)
    );
    assert_eq!(rules.evalf(&c, Func::Sin, &[c.one()], prec), None);
    assert!(bela_core::take_pending_error().is_none());
}
