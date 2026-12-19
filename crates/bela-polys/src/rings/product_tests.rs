//! Compare entry accumulation with the former remove/reinsert convolution.

use super::*;
use crate::ff::FFDom;
use num_rational::BigRational;

fn reference(a: &SPoly, b: &SPoly) -> SPoly {
    let k = a.k();
    let mut terms = BTreeMap::new();
    for (ma, ca) in &a.terms {
        for (mb, cb) in &b.terms {
            let m = mono_mul(ma, mb);
            let product = k.mul(ca, cb);
            let value = match terms.remove(&m) {
                Some(old) => k.add(&old, &product),
                None => product,
            };
            terms.insert(m, value);
        }
    }
    terms.retain(|_, c| !c.is_zero());
    SPoly {
        ring: a.ring.clone(),
        terms: terms.into(),
    }
}

#[test]
fn accumulation_preserves_coefficients_and_operation_order() {
    let domains = [
        Dom::ZZ,
        Dom::QQ,
        Dom::ZZ_I,
        Dom::QQ_I,
        Dom::FF(Arc::new(FFDom::new(17.into(), true))),
        Dom::RR(53),
        Dom::CC(53),
    ];
    for dom in domains {
        for order in [
            MonomialOrder::Lex,
            MonomialOrder::Grlex,
            MonomialOrder::Grevlex,
        ] {
            let ring = PolyRing::with_order(
                vec![
                    Gen(Arc::new(NamedGen("x".into()))),
                    Gen(Arc::new(NamedGen("y".into()))),
                ],
                dom.clone(),
                order,
            );
            for seed in 0..8 {
                let coefficient = |i: usize| {
                    let n = BigInt::from(((seed + 3) * (i + 1)) as i64 % 13 - 6) << (seed * 16);
                    match dom {
                        Dom::QQ => Coef::Rat(BigRational::new(n, (i % 4 + 1).into())),
                        Dom::ZZ_I => Coef::GInt(Box::new((n, BigInt::from(i as i64 - 4)))),
                        Dom::QQ_I => Coef::GRat(Box::new((
                            BigRational::from_integer(n),
                            BigRational::new((i as i64 - 4).into(), 3.into()),
                        ))),
                        _ => dom.from_int(n),
                    }
                };
                let a =
                    SPoly::from_terms(&ring, (0..9).map(|i| (vec![i % 3, i / 3], coefficient(i))));
                let b = SPoly::from_terms(
                    &ring,
                    (0..9).map(|i| (vec![i / 3, i % 3], coefficient(8 - i))),
                );
                assert_eq!(a.mul(&b), reference(&a, &b));
                assert_eq!(a.mul(&a.neg()), reference(&a, &a.neg()));
                assert!(a.mul(&SPoly::zero(&ring)).is_zero());
            }
        }
    }
}

fn reference_iadd(p: &mut SPoly, monom: Monom, coefficient: Coef) {
    let value = match p.terms.get(&monom) {
        Some(old) => p.k().add(old, &coefficient),
        None => coefficient,
    };
    if value.is_zero() {
        p.terms.remove(&monom);
    } else {
        p.terms.insert(monom, value);
    }
}

#[test]
fn entry_updates_preserve_zero_removal_and_domain_arithmetic() {
    let domains = [
        Dom::ZZ,
        Dom::QQ,
        Dom::ZZ_I,
        Dom::QQ_I,
        Dom::FF(Arc::new(FFDom::new(17.into(), true))),
        Dom::RR(53),
        Dom::CC(53),
    ];
    for dom in domains {
        let ring = PolyRing::with_order(
            vec![Gen(Arc::new(NamedGen("x".into())))],
            dom.clone(),
            MonomialOrder::Lex,
        );
        let (mut actual, mut expected) = (SPoly::zero(&ring), SPoly::zero(&ring));
        for i in 0..100 {
            let monom = vec![i % 7];
            let value = dom.from_int(BigInt::from(i as i64 % 13 - 6) << (i % 5 * 64));
            for coefficient in [value.clone(), dom.zero(), dom.neg(&value)] {
                actual.iadd_term(monom.clone(), coefficient.clone());
                reference_iadd(&mut expected, monom.clone(), coefficient);
                assert_eq!(actual, expected);
                assert!(actual.terms.values().all(|c| !c.is_zero()));
            }
        }
        assert!(actual.is_zero());
    }
}

fn reference_div(f: &SPoly, g: &SPoly) -> (SPoly, SPoly) {
    let (mut q, mut r) = (SPoly::zero(&f.ring), SPoly::zero(&f.ring));
    let mut p = f.clone();
    let (gm, gc) = g.lt();
    while let Some((pm, pc)) = p.leading_term().map(|(m, c)| (m.clone(), c.clone())) {
        match f.term_div((&pm, &pc), (&gm, &gc)).unwrap() {
            Some((m, c)) => {
                reference_iadd(&mut q, m.clone(), c.clone());
                let negc = f.k().neg(&c);
                for (gk, gv) in &g.terms {
                    reference_iadd(&mut p, mono_mul(gk, &m), f.k().mul(gv, &negc));
                }
            }
            None => {
                reference_iadd(&mut r, pm.clone(), pc);
                p.terms.remove(&pm);
            }
        }
    }
    (q, r)
}

#[test]
fn borrowed_leading_terms_preserve_division_and_remainder() {
    for dom in [
        Dom::ZZ,
        Dom::QQ,
        Dom::FF(Arc::new(FFDom::new(17.into(), true))),
    ] {
        for order in [
            MonomialOrder::Lex,
            MonomialOrder::Grlex,
            MonomialOrder::Grevlex,
        ] {
            let ring = PolyRing::with_order(
                vec![
                    Gen(Arc::new(NamedGen("x".into()))),
                    Gen(Arc::new(NamedGen("y".into()))),
                ],
                dom.clone(),
                order,
            );
            for seed in 0..8 {
                let make = |salt: usize| {
                    SPoly::from_terms(
                        &ring,
                        (0..6).map(|i| {
                            let value =
                                BigInt::from(((salt + 3) * (i + 1)) as i64 % 13 - 6) << (seed * 16);
                            (vec![i % 3, i / 3], dom.from_int(value))
                        }),
                    )
                };
                let divisor = make(seed);
                assert!(!divisor.is_zero());
                for f in [
                    SPoly::zero(&ring),
                    make(seed + 1),
                    divisor.mul(&make(seed + 2)),
                ] {
                    let (q, r) = f.div(&divisor).unwrap();
                    assert_eq!((q.clone(), r.clone()), reference_div(&f, &divisor));
                    assert_eq!(q.mul(&divisor).add(&r), f);
                    let (gm, gc) = divisor.lt();
                    assert!(
                        r.terms
                            .iter()
                            .all(|(m, c)| f.term_div((m, c), (&gm, &gc)).unwrap().is_none())
                    );
                }
            }
        }
    }
}

#[test]
fn monomial_division_matches_checked_subtraction_without_failed_allocations() {
    let mut state = 90210_u64;
    for na in 0..9 {
        for nb in 0..9 {
            for _ in 0..32 {
                let mut exponents = || {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                    match state % 7 {
                        0 => usize::MAX,
                        _ => (state >> 32) as usize % 8,
                    }
                };
                let a: Vec<_> = (0..na).map(|_| exponents()).collect();
                let b: Vec<_> = (0..nb).map(|_| exponents()).collect();
                let expected: Option<Vec<_>> =
                    a.iter().zip(&b).map(|(x, y)| x.checked_sub(*y)).collect();
                assert_eq!(mono_div(&a, &b), expected);
            }
        }
    }
}

fn reference_div_many(f: &SPoly, gs: &[SPoly]) -> (Vec<SPoly>, SPoly) {
    let mut p = f.clone();
    let mut r = SPoly::zero(&f.ring);
    if f.is_zero() {
        return (vec![], r);
    }
    let mut qs = vec![SPoly::zero(&f.ring); gs.len()];
    let lts: Vec<_> = gs.iter().map(SPoly::lt).collect();
    while let Some((pm, pc)) = p.leading_term().map(|(m, c)| (m.clone(), c.clone())) {
        let mut divided = false;
        for (i, (gm, gc)) in lts.iter().enumerate() {
            if let Some((m, c)) = f.term_div((&pm, &pc), (gm, gc)).unwrap() {
                reference_iadd(&mut qs[i], m.clone(), c.clone());
                let negc = f.k().neg(&c);
                for (fm, fc) in &gs[i].terms {
                    reference_iadd(&mut p, mono_mul(fm, &m), f.k().mul(fc, &negc));
                }
                divided = true;
                break;
            }
        }
        if !divided {
            reference_iadd(&mut r, pm.clone(), pc);
            p.terms.remove(&pm);
        }
    }
    (qs, r)
}

#[test]
fn remainder_only_reductions_match_quotient_building_for_all_orders_and_domains() {
    let domains = [
        Dom::ZZ,
        Dom::QQ,
        Dom::ZZ_I,
        Dom::QQ_I,
        Dom::FF(Arc::new(FFDom::new(17.into(), true))),
        Dom::RR(53),
        Dom::CC(53),
    ];
    for dom in domains {
        for order in [
            MonomialOrder::Lex,
            MonomialOrder::Grlex,
            MonomialOrder::Grevlex,
        ] {
            let ring =
                PolyRing::with_order(vec![Gen::named("x"), Gen::named("y")], dom.clone(), order);
            let poly = |terms: Vec<(Monom, i64)>| {
                SPoly::from_terms(&ring, terms.into_iter().map(|(m, c)| (m, dom.from_int(c))))
            };
            let g = poly(vec![(vec![2, 0], 1), (vec![0, 1], -1)]);
            let h = poly(vec![(vec![0, 2], 1), (vec![1, 0], -1), (vec![0, 0], 1)]);
            for seed in 0..16 {
                let f = poly(
                    (0..9)
                        .map(|i| (vec![i % 3, i / 3], ((seed + 3) * (i + 1)) as i64 % 13 - 6))
                        .collect(),
                );
                assert_eq!(f.rem(&g).unwrap(), reference_div(&f, &g).1);
                for gs in [
                    vec![],
                    vec![g.clone()],
                    vec![g.clone(), h.clone()],
                    vec![h.clone(), g.clone()],
                ] {
                    let expected = reference_div_many(&f, &gs);
                    assert_eq!(f.rem_many(&gs).unwrap(), expected.1);
                    assert_eq!(f.div_many(&gs).unwrap(), expected);
                }
            }
            let zero = SPoly::zero(&ring);
            assert!(matches!(g.rem(&zero), Err(PolyError::ZeroDivision)));
            assert!(matches!(
                zero.rem_many(std::slice::from_ref(&zero)),
                Err(PolyError::ZeroDivision)
            ));
            assert_eq!(zero.rem_many(&[g]).unwrap(), zero);
        }
    }
}
