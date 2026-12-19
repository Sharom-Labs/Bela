//! Sparse coefficient selection through source records and intrinsic carriers.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, slot};
use crate::ops::slim_po3_coeff_wrt::COEFF_WRT;
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Context;
use bela_polys::{
    domain::{Coef, Dom},
    rings::SPoly,
};

#[test]
fn source_coefficient_keeps_the_original_parent_and_clears_only_selected_exponent() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "coeff_source_x,coeff_source_y");
    let gens = attr::get(&c, &parent, "gens").unwrap();
    let x = slot::get_item(&c, &gens, &Value::int(0)).unwrap();
    let y = slot::get_item(&c, &gens, &Value::int(1)).unwrap();
    let f = crate::raw_ops::binary(&c, crate::Arith::Mul, &x, &y).unwrap();
    let result = run(&c, &COEFF_WRT, vec![f.clone(), x.clone(), Value::int(1)]).unwrap();
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &result, "ring").unwrap())
    );
    let Some((Dom::Poly(_), Coef::Poly(poly))) = crate::elements::element_of(&c, &result).unwrap()
    else {
        panic!("polynomial")
    };
    assert_eq!(
        poly.evaluate_in(0, &Dom::QQ.from_int(2))
            .evaluate_univariate(&Dom::QQ.from_int(3)),
        Dom::QQ.from_int(3)
    );
    let empty = run(&c, &COEFF_WRT, vec![f, x, Value::int(-1)]).unwrap();
    assert!(!c.host.truthy(&empty).unwrap());
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &empty, "ring").unwrap())
    );
}

#[test]
fn intrinsic_coefficient_keeps_unsigned_degree_extraction() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = bela_polys::rings::PolyRing::new(
        vec![bela_polys::rings::Gen::named("coeff_intrinsic_x")],
        Dom::QQ,
    );
    let x = Value::element(
        &Dom::Poly(parent.clone()),
        Coef::Poly(Arc::new(SPoly::generator(&parent, 0))),
    );
    let result = run(
        &c,
        &COEFF_WRT,
        vec![x.clone(), Value::int(0), Value::int(1)],
    )
    .unwrap();
    let Some((_, Coef::Poly(poly))) = crate::elements::element_of(&c, &result).unwrap() else {
        panic!("polynomial")
    };
    assert_eq!(
        poly.evaluate_univariate(&Dom::QQ.from_int(7)),
        Dom::QQ.from_int(1)
    );
    let error = run(&c, &COEFF_WRT, vec![x, Value::int(0), Value::int(-1)]).unwrap_err();
    assert_eq!(crate::error::exception_class(&error), Some("OverflowError"));
}
