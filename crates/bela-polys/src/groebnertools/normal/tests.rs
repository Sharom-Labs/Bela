use super::*;
use crate::rings::{Gen, MonomialOrder};
use num_rational::BigRational;

fn ring(order: MonomialOrder, dom: Dom) -> std::sync::Arc<PolyRing> {
    PolyRing::with_order(vec![Gen::named("x"), Gen::named("y")], dom, order)
}

#[test]
fn primitive_normal_matches_ordered_rational_division_on_seeded_polynomials() {
    let mut state = 381_u64;
    for order in [
        MonomialOrder::Lex,
        MonomialOrder::Grlex,
        MonomialOrder::Grevlex,
    ] {
        let ring = ring(order, Dom::QQ);
        for trial in 0..64 {
            let mut polynomial = || {
                let mut terms = vec![];
                for _ in 0..7 {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                    let mut n = BigInt::from(((state >> 32) % 19) as i64 - 9);
                    if trial % 4 == 0 {
                        n = n * ((BigInt::one() << 129) + BigInt::from(state))
                            + BigInt::from(trial + 1);
                    }
                    let mut d = BigInt::from(1 + (state >> 24) % 11);
                    if trial % 4 == 1 {
                        d += (BigInt::one() << 130) + BigInt::from(state);
                    }
                    terms.push((
                        vec![(state as usize) % 3, ((state >> 8) as usize) % 3],
                        Coef::Rat(BigRational::new(n, d)),
                    ));
                }
                SPoly::from_terms(&ring, terms)
            };
            let f = polynomial();
            let mut gs: Vec<_> = (0..trial % 3)
                .map(|_| {
                    let g = polynomial();
                    if g.is_zero() { SPoly::one(&ring) } else { g }
                })
                .collect();
            for _ in 0..2 {
                assert_eq!(
                    normal_monic(&f, &gs),
                    f.rem_many(&gs).and_then(|p| p.monic()),
                    "trial={trial}, order={order:?}"
                );
                assert_eq!(
                    fraction_free(&f, &gs),
                    f.rem_many(&gs).and_then(|p| p.monic()),
                    "fraction-free trial={trial}, order={order:?}"
                );
                gs.reverse();
            }
        }
    }
}

#[test]
fn frozen_irreducible_terms_scale_together_and_divisor_order_is_preserved() {
    let ring = ring(MonomialOrder::Lex, Dom::QQ);
    let rat = |n, d| Coef::Rat(BigRational::new(BigInt::from(n), BigInt::from(d)));
    let f = SPoly::from_terms(
        &ring,
        vec![
            (vec![1, 0], rat(2, 3)),
            (vec![0, 3], rat(1, 1)),
            (vec![0, 0], rat(5, 7)),
        ],
    );
    let g = SPoly::from_terms(
        &ring,
        vec![
            (vec![0, 2], rat(3, 5)),
            (vec![0, 1], rat(2, 7)),
            (vec![0, 0], rat(1, 11)),
        ],
    );
    let h = SPoly::from_terms(
        &ring,
        vec![(vec![0, 2], rat(-2, 3)), (vec![0, 1], rat(1, 7))],
    );
    let forward = normal_monic(&f, &[g.clone(), h.clone()]).unwrap();
    let reverse = normal_monic(&f, &[h.clone(), g.clone()]).unwrap();
    assert_ne!(forward, reverse);
    assert_eq!(fraction_free(&f, &[g.clone(), h.clone()]).unwrap(), forward);
    assert_eq!(fraction_free(&f, &[h.clone(), g.clone()]).unwrap(), reverse);
    assert_eq!(
        forward,
        f.rem_many(&[g.clone(), h.clone()])
            .unwrap()
            .monic()
            .unwrap()
    );
    assert_eq!(reverse, f.rem_many(&[h, g]).unwrap().monic().unwrap());
}

#[test]
fn monomial_reducers_preserve_terminating_inverse_order_cases() {
    for order in [
        MonomialOrder::Lex,
        MonomialOrder::Grlex,
        MonomialOrder::Grevlex,
        MonomialOrder::Ilex,
        MonomialOrder::Igrlex,
        MonomialOrder::Igrevlex,
    ] {
        let ring = ring(order, Dom::QQ);
        let f = SPoly::from_terms(
            &ring,
            vec![
                (vec![3, 4], Dom::QQ.from_int(2)),
                (vec![1, 1], Dom::QQ.from_int(-3)),
                (vec![0, 0], Dom::QQ.from_int(7)),
            ],
        );
        let gs = [
            SPoly::from_terms(&ring, vec![(vec![2, 0], Dom::QQ.from_int(2))]),
            SPoly::from_terms(&ring, vec![(vec![0, 2], Dom::QQ.from_int(-5))]),
        ];
        assert_eq!(
            normal_monic(&f, &gs),
            f.rem_many(&gs).and_then(|p| p.monic())
        );
        assert_eq!(
            fraction_free(&f, &gs),
            f.rem_many(&gs).and_then(|p| p.monic())
        );
    }
}

#[test]
fn zero_errors_ring_errors_and_other_domains_retain_the_original_path() {
    for dom in [
        Dom::ZZ,
        Dom::QQ,
        Dom::QQ_I,
        Dom::FF(std::sync::Arc::new(crate::ff::FFDom::new(7.into(), true))),
    ] {
        let ring = ring(MonomialOrder::Lex, dom.clone());
        let x = SPoly::generator(&ring, 0);
        let g = x.add(&SPoly::one(&ring));
        let f = x.pow(3).add(&SPoly::generator(&ring, 1));
        assert_eq!(
            normal_monic(&f, std::slice::from_ref(&g)),
            f.rem_many(std::slice::from_ref(&g)).and_then(|p| p.monic())
        );
        assert_eq!(
            normal_monic(&SPoly::zero(&ring), &[g]),
            Ok(SPoly::zero(&ring))
        );
        assert_eq!(
            normal_monic(&f, &[SPoly::zero(&ring)]),
            Err(PolyError::ZeroDivision)
        );
    }
    let a = ring(MonomialOrder::Lex, Dom::QQ);
    let b = ring(MonomialOrder::Grlex, Dom::QQ);
    let (f, g) = (SPoly::one(&a), SPoly::one(&b));
    assert_eq!(normal_monic(&f, std::slice::from_ref(&g)), f.rem_many(&[g]));
}
