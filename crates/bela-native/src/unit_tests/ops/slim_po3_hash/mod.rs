//! Hash slots must remain available while intrinsic views are retained.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, slot};
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};
use bela_core::Context;
use bela_polys::{
    domain::{Coef, Dom},
    rings::{Gen, PolyRing, SPoly},
};
#[test]
fn intrinsic_hash_keeps_the_retained_wrapping_hash() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("hash_intrinsic_x")], Dom::QQ);
    let poly = SPoly::generator(&parent, 0);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    poly.hash(&mut hasher);
    let expected = hasher.finish() as isize;
    let expected = if expected == -1 { -2 } else { expected as i64 };
    let poly = Value::element(&Dom::Poly(parent), Coef::Poly(Arc::new(poly)));
    let result = run(&c, &crate::ops::slim_po3_hash::HASH, vec![poly]).unwrap();
    assert_eq!(
        c.host.index_integer(&result).unwrap().to_big(),
        expected.into()
    );
}
#[test]
fn source_hash_observes_and_retains_the_source_cache() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "hash_source_x");
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let result = run(&c, &crate::ops::slim_po3_hash::HASH, vec![x.clone()]).unwrap();
    assert_eq!(
        c.host.index_integer(&result).unwrap(),
        c.host
            .index_integer(&attr::get(&c, &x, "_hash").unwrap())
            .unwrap()
    );
    attr::set(&c, &x, "_hash", Value::int(123)).unwrap();
    let result = run(&c, &crate::ops::slim_po3_hash::HASH, vec![x]).unwrap();
    assert_eq!(c.host.index_integer(&result).unwrap().to_big(), 123.into());
}

#[test]
fn intrinsic_fraction_hash_keeps_the_retained_sequence_for_both_widths() {
    use bela_polys::{
        fields::{BigFrac, SFrac},
        rings::big::BigPoly,
    };
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("fraction_hash_intrinsic_x")], Dom::QQ);
    let numerator = SPoly::generator(&parent, 0);
    let denominator = SPoly::one(&parent);
    for wide in [false, true] {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        parent.hash(&mut hash);
        let coefficient = if wide {
            let numerator = BigPoly::from_small(&numerator);
            let denominator = BigPoly::from_small(&denominator);
            numerator.hash(&mut hash);
            denominator.hash(&mut hash);
            Coef::BigFrac(Arc::new(BigFrac::raw(numerator, denominator)))
        } else {
            numerator.hash(&mut hash);
            denominator.hash(&mut hash);
            Coef::Frac(Arc::new(SFrac::raw(numerator.clone(), denominator.clone())))
        };
        let expected = hash.finish() as isize;
        let expected = if expected == -1 { -2 } else { expected as i64 };
        let fraction = Value::element(&Dom::Frac(parent.clone()), coefficient);
        let result = run(
            &c,
            &crate::ops::slim_po3_hash::FRACTION_HASH,
            vec![fraction],
        )
        .unwrap();
        assert_eq!(
            c.host.index_integer(&result).unwrap().to_big(),
            expected.into()
        );
    }
}

#[test]
fn source_fraction_hash_retains_the_live_cache() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let field = run(
        &c,
        &crate::ops::slim_po3_family::FIELD_NEW,
        vec![
            Value::ClassIdentity(crate::ops::polys::field_general14::CLASS.identity()),
            Value::str("fraction_hash_source_x"),
            Value::Domain(Dom::QQ),
        ],
    )
    .unwrap();
    let x = slot::get_item(&c, &attr::get(&c, &field, "gens").unwrap(), &Value::int(0)).unwrap();
    attr::set(&c, &x, "_hash", Value::int(321)).unwrap();
    let result = run(&c, &crate::ops::slim_po3_hash::FRACTION_HASH, vec![x]).unwrap();
    assert_eq!(c.host.index_integer(&result).unwrap().to_big(), 321.into());
}
