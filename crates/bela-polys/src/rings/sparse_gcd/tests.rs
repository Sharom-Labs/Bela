use super::*;
use crate::rings::Gen;

fn repeated_power_image(poly: &SPoly, direction: &[i64], shift: Option<usize>) -> Vec<Coef> {
    let k = poly.k();
    let mut out = vec![];
    for (m, c) in poly.terms.iter() {
        let total: usize = m.iter().sum();
        if out.len() <= total {
            out.resize(total + 1, k.zero());
        }
        let e = shift.map_or(0, |i| m[i]);
        let mut ground = c.clone();
        for (i, &power) in m.iter().enumerate() {
            if Some(i) != shift {
                ground = k.mul(&ground, &k.pow(&k.from_int(direction[i]), power));
            }
        }
        let mut binomial = 1i64;
        for j in 0..=e {
            let term = k.mul(&ground, &k.from_int(binomial));
            let term = if let Some(i) = shift {
                k.mul(&term, &k.pow(&k.from_int(direction[i]), j))
            } else {
                term
            };
            out[total - e + j] = k.add(&out[total - e + j], &term);
            if j < e {
                binomial = binomial * (e - j) as i64 / (j + 1) as i64;
            }
        }
    }
    while out.last().is_some_and(Coef::is_zero) {
        out.pop();
    }
    out.reverse();
    out
}

#[test]
fn line_power_tables_match_repeated_domain_powers() {
    for k in [Dom::ZZ, Dom::QQ] {
        let ring = PolyRing::new(
            (0..3).map(|i| Gen::named(&format!("x{i}"))).collect(),
            k.clone(),
        );
        let coefficient = |n| {
            k.quo(
                &k.from_int(n),
                &k.from_int(if k == Dom::QQ { 7 } else { 1 }),
            )
            .unwrap()
        };
        let poly = SPoly::from_terms(
            &ring,
            [
                (vec![5, 0, 0], coefficient(3)),
                (vec![0, 5, 0], coefficient(-3)),
                (vec![2, 1, 2], coefficient(-11)),
                (vec![1, 2, 0], coefficient(17)),
                (vec![0, 0, 0], coefficient(-29)),
            ],
        );
        for source in [SPoly::zero(&ring), SPoly::one(&ring), poly] {
            for direction in [[1, 1, 1], [0, -1, 2], [-3, 2, -5], [11, 13, 17]] {
                for shift in [None, Some(0), Some(1), Some(2)] {
                    assert_eq!(
                        source.line_image(&direction, shift),
                        repeated_power_image(&source, &direction, shift)
                    );
                }
            }
        }
    }
}

#[test]
fn parallel_line_gcd_certifies_affine_cofactor() {
    for k in [Dom::ZZ, Dom::QQ] {
        let ring = PolyRing::new(
            (0..24).map(|i| Gen::named(&format!("x{i}"))).collect(),
            k.clone(),
        );
        let xs: Vec<_> = (0..24).map(|i| SPoly::generator(&ring, i)).collect();
        let mut h = SPoly::one(&ring);
        let mut a = SPoly::ground(&ring, k.from_int(2));
        for i in 0..24 {
            h = h.add(&xs[i].mul(&xs[(i + 1) % 24]));
            a = a.add(&xs[i]);
        }
        for j in [23, 11] {
            // x0-x11 loses its leading degree on the first line.
            let b = xs[0].sub(&xs[j]).add(&SPoly::ground(&ring, k.from_int(3)));
            let f = h.mul(&a);
            let g = h.mul(&b);
            let (actual, ca, cb) = f
                .sparse_cofactor_gcd(&g)
                .unwrap()
                .expect("sparse certificate, not fallback");
            let expected = if k == Dom::QQ {
                h.monic().unwrap()
            } else {
                h.clone()
            };
            assert_eq!(actual, expected);
            assert_eq!(actual.mul(&ca), f);
            assert_eq!(actual.mul(&cb), g);
        }
    }
}

#[test]
fn sparse_division_rejects_expansion_and_overflow() {
    let ring = PolyRing::new(
        vec![Gen::named("x"), Gen::named("y"), Gen::named("z")],
        Dom::ZZ,
    );
    let x = SPoly::generator(&ring, 0);
    let y = SPoly::generator(&ring, 1);
    let f = SPoly::from_terms(
        &ring,
        [
            (vec![usize::MAX, usize::MAX, 0], Coef::int(1)),
            (vec![0, usize::MAX, 0], Coef::int(1)),
        ],
    );
    assert!(f.exact_div_bounded(&x.add(&y)).unwrap().is_none());
    assert!(
        f.sparse_cofactor_gcd(&x.add(&y).add(&SPoly::one(&ring)))
            .unwrap()
            .is_none()
    );
    let explosive = x.pow(10000).add(&SPoly::one(&ring));
    assert!(explosive.exact_div_bounded(&x.add(&y)).unwrap().is_none());
}
