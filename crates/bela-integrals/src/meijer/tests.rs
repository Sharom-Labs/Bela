#[allow(unused_imports)]
use crate::prelude::*;
use crate::{
    Context,
    expr::{Func, Special},
};
#[test]
fn exponential_mellin_and_primitive() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let f = c.func(Func::Exp, &[c.neg(&x).unwrap()]).unwrap();
    let (r, q) = c
        .meijerint_definite(&f, &x, &c.zero(), &c.special(Special::Infinity))
        .unwrap()
        .unwrap();
    assert_eq!(r, c.one());
    assert_eq!(q, c.special(Special::True));
    let p = c.meijerint_indefinite(&f, &x).unwrap().unwrap();
    assert_eq!(p, c.neg(&f).unwrap());
}

#[test]
fn symbolic_mellin_strip() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let a = c.symbol("a");
    let f = c.mul_([c.pow_(&x, &a), c.func_(Func::Exp, vec![c.neg_(&x)])].to_vec());
    let (v, q) = c
        .meijerint_definite(&f, &x, &c.zero(), &c.special(Special::Infinity))
        .unwrap()
        .unwrap();
    assert_eq!(
        v,
        c.func_(Func::Gamma, vec![c.add_(vec![a.clone(), c.one()])])
    );
    assert_eq!(
        q,
        c.relational(
            crate::expr::Compound::StrictGreaterThan,
            &c.func_(Func::Re, vec![a]),
            &c.int(-1)
        )
        .unwrap()
    );
    let pole = c.div_(&c.func_(Func::Exp, vec![c.neg_(&x)]), &x);
    assert!(
        c.meijerint_definite(&pole, &x, &c.zero(), &c.special(Special::Infinity))
            .unwrap()
            .is_none()
    );
}
#[test]
fn convolution_different_scales() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let f = c.mul_(vec![
        c.func_(Func::Exp, vec![c.mul_(vec![c.int(-2), x.clone()])]),
        c.func_(Func::Sin, vec![c.mul_(vec![c.int(3), x.clone()])]),
    ]);
    let (v, q) = c
        .meijerint_definite(&f, &x, &c.zero(), &c.special(Special::Infinity))
        .unwrap()
        .unwrap();
    assert_eq!(v, c.rat(3.into(), 13.into()));
    assert_eq!(q, c.special(Special::True));
}
#[test]
fn antiderivative_parameter_augmentation() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let a = c.symbol("a");
    let b = c.symbol("b");
    let d = c.symbol("d");
    let e = c.symbol("e");
    let z = c.mul_(vec![c.int(4), c.pow_(&x, &c.rat(7.into(), 3.into()))]);
    let g = c
        .meijerg_new(
            std::slice::from_ref(&a),
            std::slice::from_ref(&b),
            std::slice::from_ref(&d),
            std::slice::from_ref(&e),
            &z,
            true,
        )
        .unwrap();
    let f = c.mul_(vec![c.int(3), c.pow_(&x, &c.rat(3.into(), 2.into())), g]);
    assert!(c.meijerint_indefinite(&f, &x).unwrap().is_some());
}
#[test]
fn finite_cutoff_and_refusals() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let f = c.func_(Func::Exp, vec![c.neg_(&c.pow_(&x, &c.int(2)))]);
    let (r, q) = c
        .meijerint_definite(&f, &x, &c.zero(), &c.int(2))
        .unwrap()
        .unwrap();
    assert_eq!(
        r,
        c.mul_(vec![
            c.rat(1.into(), 2.into()),
            c.pow_(&c.special(Special::Pi), &c.rat(1.into(), 2.into())),
            c.func_(Func::Erf, vec![c.int(2)])
        ])
    );
    assert_eq!(q, c.special(Special::True));
    // The low-level method's refusal differs from public antiderivative
    // dispatch; do not invent successes on an unsupported bound reduction.
    assert!(
        c.meijerint_definite(&f, &x, &c.int(2), &c.zero())
            .unwrap()
            .is_none()
    );
    let unsupported = c.pow_(&x, &c.pow_(&x, &x));
    assert!(c.meijerint_indefinite(&unsupported, &x).unwrap().is_none());
}
#[test]
fn inflation_preserves_symbolic_groups() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let a = c.symbol("a");
    let g = c
        .meijerg_new(std::slice::from_ref(&a), &[], &[c.zero()], &[], &x, true)
        .unwrap();
    let (_, h) = c.meijer_inflate(&g, 3).unwrap().unwrap();
    let h = super::G::from_expr(&h).unwrap();
    assert_eq!(h.an.len(), 3);
    assert_eq!(h.bm.len(), 3);
    assert_eq!(h.argument, c.pow_(&x, &c.int(3)));
    assert!(c.meijer_inflate(&g, 0).is_err());
}

#[test]
fn lowergamma_polar_factor_kept_apart() {
    // SymPy's `lowergamma(3/4, x**2*exp_polar(I*pi))` result is wrong for
    // x < 0 (docs/known-differences-index.md, bug 9); the repair keeps
    // `(-x**2)**(-3/4)*lowergamma(3/4, -x**2)` whole.
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let f = c.mul_(vec![
        c.pow_(&x, &c.rat(1.into(), 2.into())),
        c.func_(Func::Exp, vec![c.pow_(&x, &c.int(2))]),
    ]);
    let r = c.meijerint_indefinite(&f, &x).unwrap().unwrap();
    assert_eq!(
        r.to_string(),
        "3*x**(3/2)*gamma(3/4)*lowergamma(3/4, -x**2)/(8*(-x**2)**(3/4)*gamma(7/4))"
    );
}

#[test]
fn power_substitution_repair() {
    // `-sqrt(3)*asinh(sqrt(3)/x)/3` has the wrong sign for x < 0 (bug 9).
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let f = c.div_(
        &c.one(),
        &c.mul_(vec![
            x.clone(),
            c.pow_(
                &c.add_(vec![c.pow_(&x, &c.int(2)), c.int(3)]),
                &c.rat(1.into(), 2.into()),
            ),
        ]),
    );
    let r = c.meijerint_indefinite(&f, &x).unwrap().unwrap();
    assert!(
        r.to_string().contains("atanh(sqrt(3)*sqrt(x**2 + 3)/3)"),
        "{r}"
    );
}

#[test]
fn public_gaussian_extended_real_bound() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let a = c
        .symbol_with("a", &[(crate::assume::Fact::ExtendedReal, true)])
        .unwrap();
    let f = c.mul_(vec![
        x.clone(),
        c.func_(Func::Exp, vec![c.neg_(&c.pow_(&x, &c.int(2)))]),
    ]);
    assert!(
        c.meijerint_definite(&f, &x, &a, &c.special(Special::Infinity))
            .unwrap()
            .is_none()
    );
    let integral = c
        .integral_(
            &f,
            vec![c.tuple_(vec![x, a.clone(), c.special(Special::Infinity)])],
        )
        .unwrap();
    let r = c.integral_doit(&integral, &Default::default()).unwrap();
    assert_eq!(
        r,
        c.div_(
            &c.func_(Func::Exp, vec![c.neg_(&c.pow_(&a, &c.int(2)))]),
            &c.int(2)
        )
    );
}

#[test]
fn distinct_method_outcomes() {
    use super::DefiniteOutcome;
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let oo = c.special(Special::Infinity);
    let growing = c.func_(Func::Exp, vec![x.clone()]);
    assert!(matches!(
        c.meijer_definite_outcome(&growing, &x, &c.zero(), &oo)
            .unwrap(),
        DefiniteOutcome::Divergent
    ));
    let unknown = c.pow_(&x, &x);
    assert!(matches!(
        c.meijer_definite_outcome(&unknown, &x, &c.zero(), &oo)
            .unwrap(),
        DefiniteOutcome::Unported
    ));
    let delta = c.func_(Func::DiracDelta, vec![x.clone()]);
    assert!(matches!(
        c.meijer_definite_outcome(&delta, &x, &c.zero(), &oo)
            .unwrap(),
        DefiniteOutcome::Failed
    ));
}

#[test]
fn global_hyperexpand_routes_g_and_hyper() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let g = c.meijerg_new(&[], &[], &[c.zero()], &[], &x, true).unwrap();
    let h = c.hyper_new(&[], &[], &x, true).unwrap();
    let input = c.add_(vec![g, h]);
    let expected = c.add_(vec![
        c.func_(Func::Exp, vec![c.neg_(&x)]),
        c.func_(Func::Exp, vec![x]),
    ]);
    assert_eq!(c.hyperexpand(&input).unwrap(), expected);
}

#[test]
fn global_hyperexpand_keeps_compact_support_boundary() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let g = c
        .meijerg_new(&[], &[c.one()], &[c.zero()], &[], &x, true)
        .unwrap();
    assert!(matches!(
        c.hyperexpand(&g).unwrap().node(),
        crate::expr::Node::Func(Func::Piecewise, _)
    ));
    let cut = c
        .meijerg_new(&[], &[c.one()], &[c.zero()], &[], &c.int(-1), true)
        .unwrap();
    assert_eq!(c.hyperexpand(&cut).unwrap(), cut);
}

#[test]
fn splitting_infinite_affine_points() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let denom = c.add_(vec![x.clone(), c.special(Special::Infinity)]);
    let f = c.div_(&x, &denom);
    let points = super::rewrite::splitting_points(&c, &f, &x).unwrap();
    assert!(points.contains(&c.special(Special::NegativeInfinity)));
}
