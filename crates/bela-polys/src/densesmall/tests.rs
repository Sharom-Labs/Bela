use super::*;
use crate::densearith as da;
use crate::densetools as dt;
use crate::domain::{Coef, Dom};

fn big(f: &[i64]) -> Vec<Coef> {
    f.iter().map(|&c| Coef::int(c)).collect()
}

const POLYS: &[&[i64]] = &[
    &[],
    &[0],
    &[1],
    &[-1],
    &[0, 0, 3],
    &[1, 2],
    &[3],
    &[1, 2, 3, 4, 5, 6, 7, 8],
    &[-3, 4, -5, 0, 7],
    &[2, -2],
    &[-2, 2],
    &[i64::MAX, 1],
    &[i64::MIN],
];

fn agree(small: Option<Vec<i64>>, general: Vec<Coef>) {
    if let Some(s) = small {
        assert_eq!(big(&s), general);
    }
}

#[test]
fn matches_the_general_functions() {
    let k = Dom::ZZ;
    for &f in POLYS {
        agree(dup_neg(f), da::dup_neg(&big(f), &k));
        agree(dup_abs(f), da::dup_abs(&big(f), &k));
        agree(dup_sqr(f), da::dup_sqr(&big(f), &k));
        if let Some(m) = dup_max_norm(f) {
            assert_eq!(Coef::int(m), da::dup_max_norm(&big(f), &k));
        }
        for n in 0..5 {
            agree(dup_pow(f, n), da::dup_pow(&big(f), n, &k));
            agree(dup_diff(f, n), dt::dup_diff(&big(f), n, &k));
        }
        for c in [-2, 0, 1, 3] {
            for i in 0..10 {
                agree(
                    dup_add_term(f, c, i),
                    da::dup_add_term(&big(f), &Coef::int(c), i, &k),
                );
                agree(
                    dup_sub_term(f, c, i),
                    da::dup_sub_term(&big(f), &Coef::int(c), i, &k),
                );
                agree(
                    dup_mul_term(f, c, i),
                    da::dup_mul_term(&big(f), &Coef::int(c), i, &k),
                );
            }
            agree(
                dup_mul_ground(f, c),
                da::dup_mul_ground(&big(f), &Coef::int(c), &k),
            );
            if let Some(v) = dup_eval(f, c) {
                assert_eq!(Coef::int(v), dt::dup_eval(&big(f), &Coef::int(c), &k));
            }
        }
        for &g in POLYS {
            agree(dup_add(f, g), da::dup_add(&big(f), &big(g), &k));
            agree(dup_sub(f, g), da::dup_sub(&big(f), &big(g), &k));
            agree(dup_mul(f, g), da::dup_mul(&big(f), &big(g), &k));
        }
    }
    assert_eq!(dup_add(&[i64::MAX], &[1]), None);
    assert_eq!(dup_neg(&[i64::MIN]), None);
}
