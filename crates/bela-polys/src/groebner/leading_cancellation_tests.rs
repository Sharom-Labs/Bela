use super::*;
use crate::ff::FFDom;
use crate::fields::SFrac;
use crate::rings::{Gen, NamedGen, PolyRing, SPoly};
use std::sync::Arc;

fn coefficient(dom: &Dom, value: i64) -> Coef {
    match dom {
        Dom::Frac(ring) => {
            let t = SPoly::generator(ring, 0);
            let ground = |n| SPoly::ground(ring, ring.dom.from_int(n));
            Coef::Frac(Arc::new(
                SFrac::new(t.add(&ground(value)), t.add(&ground(value + 1))).unwrap(),
            ))
        }
        _ => dom.from_int(value),
    }
}

// The previous reduction, intentionally using full polynomial subtraction.
fn reference_reduce(f: &GPoly, divisors: &[GPoly], dom: &Dom, order: MonomOrder) -> PResult<GPoly> {
    let mut p = f.clone();
    let mut rest = vec![];
    while !p.is_zero() {
        let (m, c) = p.terms[0].clone();
        if let Some(g) = divisors.iter().find(|g| divides(g.lm(), &m)) {
            let q: Vec<u32> = m.iter().zip(g.lm()).map(|(a, b)| a - b).collect();
            let qc = dom.exquo(&c, g.lc())?;
            p = p.sub_mul_term(g, &q, &qc, dom, order);
        } else {
            rest.push(p.terms.remove(0));
        }
    }
    Ok(GPoly { terms: rest })
}

#[test]
fn exact_leading_cancellation_matches_full_subtraction_and_normal_form() {
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("t".into())))], Dom::QQ);
    let domains = [
        Dom::QQ,
        Dom::ZZ,
        Dom::FF(Arc::new(FFDom::new(17.into(), true))),
        Dom::Frac(ring),
    ];
    for dom in domains {
        for order in [MonomOrder::Lex, MonomOrder::Grlex, MonomOrder::Grevlex] {
            for seed in 1..9 {
                let g = GPoly::new(
                    vec![
                        (vec![3, 3], coefficient(&dom, seed)),
                        (vec![2, 2], coefficient(&dom, seed + 1)),
                        (vec![0, 0], dom.one()),
                    ],
                    &dom,
                    order,
                );
                let shift = [seed as u32 % 3, seed as u32 % 2];
                let f = GPoly::new(
                    vec![
                        (
                            vec![3 + shift[0], 3 + shift[1]],
                            dom.mul(g.lc(), &dom.from_int(seed + 1)),
                        ),
                        (vec![1, 0], dom.one()),
                        (vec![0, 0], dom.one()),
                    ],
                    &dom,
                    order,
                );
                let scale = dom.exquo(f.lc(), g.lc()).unwrap();
                let expected = f.sub_mul_term(&g, &shift, &scale, &dom, order);
                assert_eq!(
                    f.clone().cancel_leading(&g, &shift, &scale, &dom, order),
                    expected
                );
                // ZZ can fail a later exact quotient; preserve those
                // errors as well as the successful field normal forms.
                assert_eq!(
                    reduce(&f, std::slice::from_ref(&g), &dom, order),
                    reference_reduce(&f, &[g], &dom, order)
                );
            }
        }
    }
}

#[test]
fn inexact_reduction_retains_full_coefficient_subtraction() {
    let dom = Dom::RR(53);
    assert!(!dom.is_exact());
    let order = MonomOrder::Lex;
    let f = GPoly::new(
        vec![(vec![2], dom.from_int(6)), (vec![0], dom.one())],
        &dom,
        order,
    );
    let g = GPoly::new(
        vec![(vec![1], dom.from_int(3)), (vec![0], dom.one())],
        &dom,
        order,
    );
    assert_eq!(
        reduce(&f, std::slice::from_ref(&g), &dom, order).unwrap(),
        reference_reduce(&f, &[g], &dom, order).unwrap()
    );
}
