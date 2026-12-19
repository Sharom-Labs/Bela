//! Sparse subtraction slots over the canonical source dictionary.
use super::ring;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, slot};
use crate::{Arith, Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::{Coef, Dom};
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Value {
    crate::raw_ops::binary(c, op, a, b).unwrap()
}
fn evaluate(c: &Ctx<'_>, value: &Value) -> Coef {
    let Some((_, Coef::Poly(poly))) = crate::elements::element_of(c, value).unwrap() else {
        panic!("polynomial")
    };
    poly.evaluate_in(0, &Dom::QQ.from_int(2))
        .evaluate_univariate(&Dom::QQ.from_int(3))
}
#[test]
fn source_subtraction_keeps_parent_terms_and_scalar_directions() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "subtract_source_x,subtract_source_y");
    let gens = attr::get(&c, &parent, "gens").unwrap();
    let x = slot::get_item(&c, &gens, &Value::int(0)).unwrap();
    let y = slot::get_item(&c, &gens, &Value::int(1)).unwrap();
    let sum = binary(&c, Arith::Add, &x, &y);
    let difference = binary(&c, Arith::Sub, &sum, &x);
    assert_eq!(evaluate(&c, &difference), Dom::QQ.from_int(3));
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &difference, "ring").unwrap())
    );
    assert_eq!(evaluate(&c, &sum), Dom::QQ.from_int(5));
    let difference = binary(&c, Arith::Sub, &sum, &Value::int(7));
    assert_eq!(evaluate(&c, &difference), Dom::QQ.from_int(-2));
    let reflected = binary(&c, Arith::Sub, &Value::int(7), &sum);
    assert_eq!(evaluate(&c, &reflected), Dom::QQ.from_int(2));
    let cancelled = binary(&c, Arith::Sub, &sum, &sum);
    assert!(!c.host.truthy(&cancelled).unwrap());
}

#[test]
fn intrinsic_subtraction_projects_only_the_existing_canonical_carrier() {
    use crate::ops::slim_po3_subtract::{REFLECTED_SUBTRACT, SUBTRACT};
    use std::sync::Arc;
    use bela_polys::rings::{Gen, PolyRing, SPoly};
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("subtract_intrinsic_x")], Dom::QQ);
    let x = SPoly::generator(&parent, 0);
    let f = x.add(&SPoly::one(&parent));
    let f = Value::element(&Dom::Poly(parent.clone()), Coef::Poly(Arc::new(f)));
    let x = Value::element(&Dom::Poly(parent), Coef::Poly(Arc::new(x)));
    for (operation, right, expected) in
        [(&SUBTRACT, x, 1), (&REFLECTED_SUBTRACT, Value::int(2), -1)]
    {
        let result = super::run(&c, operation, vec![f.clone(), right]).unwrap();
        let Some((_, Coef::Poly(poly))) = crate::elements::element_of(&c, &result).unwrap() else {
            panic!("polynomial")
        };
        assert_eq!(
            poly.evaluate_univariate(&Dom::QQ.from_int(2)),
            Dom::QQ.from_int(expected)
        );
    }
}
