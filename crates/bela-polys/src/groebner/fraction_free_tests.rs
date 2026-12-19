use super::super::{GPoly, MonomOrder, groebner_field};
use crate::domain::{Coef, Dom};
use crate::fields::SFrac;
use crate::rings::{Gen, NamedGen, PolyRing, SPoly};
use proptest::prelude::*;
use std::sync::Arc;

fn ring(ground: Dom, names: &[&str]) -> Arc<PolyRing> {
    PolyRing::new(
        names
            .iter()
            .map(|n| Gen(Arc::new(NamedGen((*n).into()))))
            .collect(),
        ground,
    )
}

/// `(a0 + a1*t + a2*s) / (b0 + b1*t)` in `K(t, s)`, or `None` for zero
/// denominators.
fn fraction(ring: &Arc<PolyRing>, n: [i64; 3], d: [i64; 2]) -> Option<Coef> {
    let k = &ring.dom;
    let poly = |c: &[i64]| {
        let mut p = SPoly::ground(ring, k.from_int(c[0]));
        for (i, ci) in c[1..].iter().enumerate() {
            let g = SPoly::generator(ring, i).mul_ground(&k.from_int(*ci));
            p = p.add(&g);
        }
        p
    };
    let (numer, denom) = (poly(&n), poly(&d));
    if denom.is_zero() {
        return None;
    }
    Some(Coef::Frac(Arc::new(SFrac::new(numer, denom).ok()?)))
}

type RawTerm = ([u32; 2], [i64; 3], [i64; 2]);

fn system(dom: &Dom, raw: &[Vec<RawTerm>], order: MonomOrder) -> Vec<GPoly> {
    let Dom::Frac(ring) = dom else { unreachable!() };
    raw.iter()
        .map(|terms| {
            let terms = terms
                .iter()
                .filter_map(|(m, n, d)| Some((m.to_vec(), fraction(ring, *n, *d)?)))
                .collect();
            GPoly::new(terms, dom, order)
        })
        .collect()
}

fn raw_term() -> impl Strategy<Value = RawTerm> {
    (
        [0u32..3, 0u32..3],
        [-3i64..4, -2i64..3, -1i64..2],
        [1i64..3, -1i64..2],
    )
}

fn raw_system() -> impl Strategy<Value = Vec<Vec<RawTerm>>> {
    prop::collection::vec(prop::collection::vec(raw_term(), 1..4), 1..4)
}

fn order() -> impl Strategy<Value = MonomOrder> {
    prop_oneof![
        Just(MonomOrder::Lex),
        Just(MonomOrder::Grlex),
        Just(MonomOrder::Grevlex)
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// The fraction-free basis over `K(t, s)` is the field algorithm's
    /// reduced basis, coefficient for coefficient.
    #[test]
    fn fraction_free_basis_equals_field_basis(
        raw in raw_system(),
        order in order(),
        integral in any::<bool>(),
    ) {
        let ground = if integral { Dom::ZZ } else { Dom::QQ };
        let dom = Dom::Frac(ring(ground, &["t", "s"]));
        let polys = system(&dom, &raw, order);
        let fast = super::groebner(&polys, &dom, order).unwrap().expect("fraction field");
        let field = groebner_field(&polys, &dom, order).unwrap();
        prop_assert_eq!(fast, field);
    }
}
