//! Source differentiation retains the current parent and sparse term policy.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, slot};
use crate::ops::slim_po3_diff::DIFF;
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Context;
use bela_polys::domain::{Coef, Dom};

#[test]
fn source_derivative_keeps_parent_and_generator_order() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "diff_source_x,diff_source_y");
    let generators = attr::get(&c, &parent, "gens").unwrap();
    let x = slot::get_item(&c, &generators, &Value::int(0)).unwrap();
    let y = slot::get_item(&c, &generators, &Value::int(1)).unwrap();
    let f = crate::raw_ops::binary(&c, crate::Arith::Mul, &x, &y).unwrap();
    let result = run(&c, &DIFF, vec![f, x]).unwrap();
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &result, "ring").unwrap())
    );
    let Some((Dom::Poly(_), Coef::Poly(poly))) = crate::elements::element_of(&c, &result).unwrap()
    else {
        panic!("polynomial")
    };
    let evaluated = poly
        .evaluate_in(0, &Dom::QQ.from_int(2))
        .evaluate_univariate(&Dom::QQ.from_int(3));
    assert_eq!(evaluated, Dom::QQ.from_int(3));
}

#[test]
fn source_fraction_derivative_retains_the_field_and_uses_the_quotient_rule() {
    use crate::object::base;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = base::construct(
        &c,
        &Value::ClassIdentity(crate::ops::polys::field_general14::CLASS.identity()),
        vec![Value::str("frac_diff_x"), Value::Domain(Dom::QQ)],
        vec![],
    )
    .unwrap();
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let ring = attr::get(&c, &parent, "ring").unwrap();
    let poly_x =
        slot::get_item(&c, &attr::get(&c, &ring, "gens").unwrap(), &Value::int(0)).unwrap();
    let denominator = crate::raw_ops::binary(
        &c,
        crate::Arith::Add,
        &poly_x,
        &attr::get(&c, &ring, "one").unwrap(),
    )
    .unwrap();
    let f = run(
        &c,
        &crate::ops::slim_po3_field_builders::NEW,
        vec![parent.clone(), poly_x, denominator],
    )
    .unwrap();
    let result = run(&c, &crate::ops::slim_po3_diff::FRAC_DIFF, vec![f, x]).unwrap();
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &result, "field").unwrap())
    );
    let Some((Dom::Frac(_), Coef::Frac(f))) = crate::elements::element_of(&c, &result).unwrap()
    else {
        panic!("fraction")
    };
    assert_eq!(
        f.numer.evaluate_univariate(&Dom::QQ.from_int(2)),
        Dom::QQ.from_int(1)
    );
    assert_eq!(
        f.denom.evaluate_univariate(&Dom::QQ.from_int(2)),
        Dom::QQ.from_int(9)
    );
}

#[test]
fn intrinsic_fraction_derivative_uses_the_same_table_operation() {
    use bela_polys::{
        fields::SFrac,
        rings::{Gen, PolyRing, SPoly},
    };
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("frac_diff_intrinsic_x")], Dom::QQ);
    let x = SPoly::generator(&parent, 0);
    let one = SPoly::one(&parent);
    let f = SFrac::raw(one.clone(), x.add(&one));
    let variable = Value::element(
        &Dom::Frac(parent.clone()),
        Coef::Frac(Arc::new(SFrac::raw(x, one))),
    );
    let f = Value::element(&Dom::Frac(parent), Coef::Frac(Arc::new(f)));
    let error = run(
        &c,
        &crate::ops::slim_po3_diff::FRAC_DIFF,
        vec![Value::Builtin("receiver-must-not-be-read"), f.clone()],
    )
    .unwrap_err();
    assert_eq!(crate::error::exception_class(&error), Some("ValueError"));
    let result = run(&c, &crate::ops::slim_po3_diff::FRAC_DIFF, vec![f, variable]).unwrap();
    let Some((Dom::Frac(_), Coef::Frac(f))) = crate::elements::element_of(&c, &result).unwrap()
    else {
        panic!("fraction")
    };
    assert_eq!(
        f.numer.evaluate_univariate(&Dom::QQ.from_int(2)),
        Dom::QQ.from_int(-1)
    );
    assert_eq!(
        f.denom.evaluate_univariate(&Dom::QQ.from_int(2)),
        Dom::QQ.from_int(9)
    );
}
