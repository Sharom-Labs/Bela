use std::collections::BTreeMap;

use super::super::linsys::occurring;
use super::*;
use crate::expr::Context;
use bela_polytools::poly::coef_to_expr;

/// The terms agree with the general conversion over `QQ[V, coeffs]`,
/// including a repeated unknown (its last position) and declining a
/// nonlinear product.
#[test]
fn linear_conversion_matches_general_conversion() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let vs: Vec<_> = ["x", "y"].into_iter().map(|s| c.symbol(s)).collect();
    let ks: Vec<_> = ["a", "b", "a", "d"]
        .into_iter()
        .map(|s| c.symbol(s))
        .collect();
    let mut state = 7_u64;
    let mut next = |m: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % m
    };
    for trial in 0..40 {
        let scalar = |next: &mut dyn FnMut(u64) -> u64| {
            let terms: Vec<_> = (0..4)
                .map(|_| {
                    c.mul_(vec![
                        c.rational(next(9) as i64 - 4, next(4) as i64 + 1).unwrap(),
                        c.pow_(&vs[0], &c.int(next(3) as i64)),
                        c.pow_(&vs[1], &c.int(next(3) as i64)),
                    ])
                })
                .collect();
            c.add_(terms)
        };
        let lin: Vec<_> = ks
            .iter()
            .map(|k| c.mul_(vec![k.clone(), scalar(&mut next)]))
            .collect();
        let p = scalar(&mut next);
        let raw = c.add_(vec![
            c.mul_(vec![c.add_(lin), c.pow_(&p, &c.int(1 + (trial % 2)))]),
            scalar(&mut next),
        ]);
        let fast = c.heurisch_linear_numer(&raw, &vs, &ks).expect("linear");
        let fast: BTreeMap<(Vec<u32>, u32), Expr> = fast
            .terms
            .iter()
            .map(|(k, v)| {
                let m = (0..2).map(|i| fast.exponent(k.monom, i) as u32).collect();
                ((m, k.slot), coef_to_expr(&c, &v.to_coef()))
            })
            .collect();
        let distinct = [
            vs[0].clone(),
            vs[1].clone(),
            ks[0].clone(),
            ks[1].clone(),
            ks[3].clone(),
        ];
        let general: BTreeMap<(Vec<u32>, u32), Expr> = c
            .heurisch_exact_numer(&raw, &distinct)
            .unwrap()
            .into_iter()
            .map(|(m, v)| {
                let m: BTreeMap<usize, usize> = m.into_iter().collect();
                let at = |i| m.get(&i).copied().unwrap_or(0);
                let slot = match (at(2), at(3), at(4)) {
                    (0, 0, 0) => 0,
                    (1, 0, 0) => 3, // `a` at its last position
                    (0, 1, 0) => 2,
                    (0, 0, 1) => 4,
                    _ => panic!("nonlinear"),
                };
                ((vec![at(0) as u32, at(1) as u32], slot), v)
            })
            .collect();
        assert_eq!(fast, general);
    }
    let a = &ks[0];
    let nonlinear = c.mul_(vec![
        c.add_(vec![a.clone(), vs[0].clone()]),
        c.add_(vec![a.clone(), c.int(1)]),
    ]);
    assert!(c.heurisch_linear_numer(&nonlinear, &vs, &ks).is_none());
    let float = c.mul_(vec![c.float(0.5), a.clone()]);
    assert!(c.heurisch_linear_numer(&float, &vs, &ks).is_none());
}

/// With nested square roots of algebraic numbers (the roots of
/// `x**8 + 1`) as parameters, the coefficients are those of full expansion
/// and term collection, square reductions included.
#[test]
fn nested_roots_match_full_expansion() {
    use crate::heurisch::linsys::HeurischLinsysContextInternal as _;
    use bela_polytools::poly::monom_usize;
    use bela_polytools::prelude::PolyConversionContext as _;
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let ks: Vec<_> = ["a", "b"].into_iter().map(|s| c.symbol(s)).collect();
    let half = c.rational(1, 2).unwrap();
    let r2 = c.pow_(&c.int(2), &half);
    let rp = c.pow_(&c.add_(vec![c.int(2), r2.clone()]), &half);
    let rm = c.pow_(&c.sub_(&c.int(2), &r2), &half);
    let atoms = [r2, rp, rm, c.imaginary_unit(), c.int(3)];
    let mut state = 11_u64;
    let mut next = |m: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % m
    };
    for _ in 0..30 {
        let scalar = |next: &mut dyn FnMut(u64) -> u64| {
            let terms: Vec<_> = (0..3)
                .map(|_| {
                    c.mul_(vec![
                        c.int(next(5) as i64 - 2),
                        atoms[next(5) as usize].clone(),
                        atoms[next(5) as usize].clone(),
                        c.pow_(&x, &c.int(next(3) as i64)),
                    ])
                })
                .collect();
            c.add_(terms)
        };
        let lin: Vec<_> = ks
            .iter()
            .map(|k| c.mul_(vec![k.clone(), scalar(&mut next)]))
            .collect();
        let p = scalar(&mut next);
        let raw = c.add_(vec![
            c.mul_(vec![c.add_(lin), c.pow_(&p, &c.int(2))]),
            scalar(&mut next),
        ]);
        let vs = [x.clone()];
        let distinct = [x.clone(), ks[0].clone(), ks[1].clone()];
        let Some(fast) = c.heurisch_linear_param_terms(&raw, &vs, &ks, &distinct) else {
            panic!("nested roots convert: {raw}");
        };
        let fast: BTreeMap<_, Expr> = fast.into_iter().filter(|(_, v)| !v.is_zero()).collect();
        let expanded = c.expand(&raw).unwrap();
        let general: BTreeMap<_, Expr> = c
            .parallel_dict_if_gens_dense(std::slice::from_ref(&expanded), &distinct)
            .unwrap()
            .pop()
            .unwrap()
            .into_iter()
            .map(|(m, v)| (occurring(&monom_usize(&m)), v))
            .filter(|(_, v)| !v.is_zero())
            .collect();
        assert_eq!(fast, general, "{raw}");
    }
}
