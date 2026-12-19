use super::frac_field_rref;
use crate::domain::{Coef, Dom};
use crate::fields::SFrac;
use crate::rings::{Gen, NamedGen, PolyRing, SPoly};
use proptest::prelude::*;
use std::sync::Arc;

/// Gauss-Jordan elimination with field arithmetic.
fn field_rref(mut m: Vec<Coef>, rows: usize, cols: usize, k: &Dom) -> (Vec<Coef>, Vec<usize>) {
    let mut pivots = vec![];
    let mut r = 0;
    for col in 0..cols {
        if r == rows {
            break;
        }
        let Some(p) = (r..rows).find(|&i| !m[i * cols + col].is_zero()) else {
            continue;
        };
        for j in 0..cols {
            m.swap(p * cols + j, r * cols + j);
        }
        let pv = m[r * cols + col].clone();
        for j in 0..cols {
            m[r * cols + j] = k.exquo(&m[r * cols + j], &pv).unwrap();
        }
        for i in 0..rows {
            if i == r {
                continue;
            }
            let f = m[i * cols + col].clone();
            for j in 0..cols {
                m[i * cols + j] = k.sub(&m[i * cols + j], &k.mul(&f, &m[r * cols + j]));
            }
        }
        pivots.push(col);
        r += 1;
    }
    (m, pivots)
}

/// `(a0 + a1*t + a2*s) / (b0 + b1*s)`; zero denominators give zero.
fn entry(dom: &Dom, n: [i64; 3], d: [i64; 2]) -> Coef {
    let Dom::Frac(ring) = dom else { unreachable!() };
    let k = &ring.dom;
    let term = |i, c: i64| SPoly::generator(ring, i).mul_ground(&k.from_int(c));
    let numer = SPoly::ground(ring, k.from_int(n[0]))
        .add(&term(0, n[1]))
        .add(&term(1, n[2]));
    let denom = SPoly::ground(ring, k.from_int(d[0])).add(&term(1, d[1]));
    if denom.is_zero() {
        return dom.zero();
    }
    Coef::Frac(Arc::new(SFrac::new(numer, denom).unwrap()))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// The fraction-free RREF over `K(t, s)` equals field elimination,
    /// including rank-deficient matrices (repeated and zero rows).
    #[test]
    fn fraction_free_rref_equals_field_rref(
        rows in 1usize..5,
        cols in 1usize..6,
        raw in prop::collection::vec(([-2i64..3, -1i64..2, -1i64..2], [-1i64..3, -1i64..2]), 20),
        repeat in any::<bool>(),
        integral in any::<bool>(),
        sparse in any::<bool>(),
        gap in any::<bool>(),
    ) {
        let names = ["t", "s"].map(|n| Gen(Arc::new(NamedGen(n.into()))));
        let ground = if integral { Dom::ZZ } else { Dom::QQ };
        let dom = Dom::Frac(PolyRing::new(names.to_vec(), ground));
        let mut m: Vec<Coef> = raw[..rows * cols].iter().map(|(n, d)| entry(&dom, *n, *d)).collect();
        if sparse {
            // mostly zero: the sparse elimination's path
            for (k, e) in m.iter_mut().enumerate() {
                if k % 3 != 0 {
                    *e = dom.zero();
                }
            }
        }
        if gap && cols > 2 {
            // A skipped column can still contain entries in earlier pivot rows.
            for i in 1..rows {
                m[i * cols + 1] = dom.zero();
            }
        }
        if repeat && rows > 1 {
            // the last row a multiple of the first
            let f = entry(&dom, [1, 1, 0], [2, 1]);
            for j in 0..cols {
                m[(rows - 1) * cols + j] = dom.mul(&f, &m[j]);
            }
        }
        let fast = frac_field_rref(&m, rows, cols, &dom).unwrap().expect("fraction field");
        prop_assert_eq!(fast, field_rref(m, rows, cols, &dom));
    }
}
