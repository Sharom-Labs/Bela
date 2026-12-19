use std::sync::Arc;

use proptest::prelude::*;

use crate::assume::{Fact, ask};
use crate::build::matching::mget;
use crate::expr::{Context, Expr, Func};
use crate::manual::util::IsOddInteger;
use crate::prelude::*;

use super::{
    needs_legacy_matching, polynomial_candidate, quadratic_radical_candidate,
    quadratic_reciprocal_candidate, trig_quadratic_candidate,
};

fn generated_term(c: &Context, x: &Expr, a: &Expr, i: u8, k: i64) -> Expr {
    match i {
        0 => c.int(k),
        1 => a.clone(),
        2 => x.clone(),
        3 => c.pow_(x, &c.int(k)),
        4 => c.mul_(vec![a.clone(), c.pow_(x, &c.int(k))]),
        5 => c.mf(Func::Sin, x),
        6 => c.mf(Func::Log, &c.add2_(x, a)),
        7 => c.msqrt(&c.add2_(x, &c.int(k))),
        8 => c.pow_(&c.add2_(x, a), &c.int(k)),
        _ => c.mf(Func::Cos, a),
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 96,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xC3),
        ..ProptestConfig::default()
    })]

    // A structural rejection must not hide a rule the unfiltered Wild
    // matcher would select or reject with an error, including validation
    // of coefficients that are nonfinite before or after a rewrite.
    #[test]
    fn guards_preserve_wild_applicability(
        terms in prop::collection::vec((0_u8..10, -3_i64..5), 1..5),
        scale in -3_i64..4,
        variant in 0_u8..4,
        coeff in 1_i64..5,
    ) {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let x = c.symbol("x");
        let a = c.symbol("a");
        let args: Vec<_> = terms.iter().map(|&(i, k)| generated_term(&c, &x, &a, i, k)).collect();
        let sum = c.add_(args.clone());
        let expr = match variant {
            0 => sum.clone(),
            1 => c.mul_(args),
            2 => c.mul_(vec![c.int(scale), sum.clone()]),
            _ => c.pow_(&sum, &c.int(scale)),
        };
        let square = c.pow_(&x, &c.int(2));
        let w = |name| c.mwild(name, std::slice::from_ref(&x)).unwrap();
        let w_nonzero = |name| c.mwild(name, &[x.clone(), c.zero()]).unwrap();
        let monomial = |a: &Expr, p: &Expr| c.mul_(vec![a.clone(), p.clone()]);
        let affine = c.add2_(&w("a"), &monomial(&w_nonzero("b"), &x));
        let quadratic = c.add_(vec![w("a"), monomial(&w("b"), &x), monomial(&w_nonzero("c"), &square)]);
        let biquadratic = c.add2_(&w_nonzero("a"), &monomial(&w_nonzero("b"), &square));
        let hit = |e: &Expr, pat: &Expr| match c.pattern_match(e, pat, false) {
            Ok(m) => m.is_some_and(|m| !m.0.is_empty()),
            Err(_) => true,
        };
        let generated_linear = c.add2_(&a, &c.mul_(vec![c.int(coeff), x.clone()]));
        let generated_quadratic = c.add2_(&a, &c.mul_(vec![c.int(coeff), square.clone()]));
        let nonlinear = c.mf(Func::Sin, &x);
        let unevaluated = c.add_unevaluated(vec![
            nonlinear.clone(), generated_quadratic.clone(), c.neg_(&nonlinear),
        ]).unwrap();
        let nonfinite = c.mul_(vec![c.zoo(), x.clone()]);
        let binomial = c.func_(Func::Binomial, vec![c.int(-coeff), x.clone()]);
        let with_binomial = c.mul_(vec![binomial, x.clone()]);
        let mixed = c.add2_(&c.mul_(vec![a.clone(), nonfinite.clone()]), &c.div_(&square, &a));
        let wrapped = [
            c.func_(Func::Besseli, vec![c.zero(), nonfinite.clone()]),
            c.func_(Func::Besselk, vec![c.zero(), with_binomial.clone()]),
            c.mf(Func::Log, &mixed),
        ];
        for candidate in [&sum, &expr, &generated_linear, &generated_quadratic, &unevaluated,
            &nonfinite, &with_binomial, &mixed].into_iter().chain(&wrapped) {
            let linear = hit(candidate, &affine);
            let quadratic_hit = hit(candidate, &quadratic);
            let trig = hit(candidate, &biquadratic);
            prop_assert_eq!(polynomial_candidate(candidate, &x, 1) && linear, linear, "{}", candidate);
            prop_assert_eq!(polynomial_candidate(candidate, &x, 2) && quadratic_hit, quadratic_hit, "{}", candidate);
            prop_assert_eq!(trig_quadratic_candidate(candidate, &x, needs_legacy_matching(candidate)) && trig, trig, "{}", candidate);
        }

        let radical = c.mul_(vec![
            c.mwild("f", &[]).unwrap(),
            c.pow_(&c.msqrt(&quadratic), &c.mwild_p("n", &[], Arc::new(IsOddInteger)).unwrap()),
        ]);
        for candidate in [
            &expr,
            &c.mul_(vec![expr.clone(), c.msqrt(&sum)]),
            &c.pow_(&c.msqrt(&sum), &c.int(scale)),
            &c.div_(&x, &c.msqrt(&generated_quadratic)),
        ].into_iter().chain(&wrapped) {
            let matched = hit(candidate, &radical);
            prop_assert_eq!(quadratic_radical_candidate(candidate, &x) && matched, matched, "{}", candidate);
        }

        let (wa, wb, wc, wd, we) = (w("a"), w("b"), w("c"), w("d"), w("e"));
        let patterns = [
            (c.div_(&wa, &c.add2_(&monomial(&wb, &square), &wc)), None),
            (c.div_(&wa, &c.add_(vec![monomial(&wb, &square), monomial(&wc, &x), wd.clone()])), Some(&wb)),
            (c.div_(&c.add2_(&monomial(&wa, &x), &wb), &c.add_(vec![monomial(&wc, &square), monomial(&wd, &x), we])), Some(&wc)),
        ];
        for candidate in [
            &expr,
            &c.div_(&expr, &sum),
            &c.div_(&c.add2_(&c.int(scale), &x), &sum),
            &c.div_(&c.add2_(&c.int(scale), &x), &generated_quadratic),
        ].into_iter().chain(&wrapped) {
            let hits = patterns.iter().find_map(|(pattern, coeff)| {
                let m = match c.pattern_match(candidate, pattern, false) {
                    Ok(m) => m?,
                    Err(_) => return Some(true),
                };
                (!m.0.is_empty()).then(|| coeff.is_none_or(|b| {
                    mget(&m, b).is_some_and(|v| ask(&v, Fact::Zero) != Some(true))
                }))
            }).unwrap_or(false);
            prop_assert_eq!(quadratic_reciprocal_candidate(candidate, &x) && hits, hits, "{}", candidate);
        }
    }
}
