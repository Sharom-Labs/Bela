//! Source and detached term multiplication use the shared operation.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, slot};
use crate::ops::slim_po3_mul_term::MUL_TERM;
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::{Coef, Dom};

#[test]
fn source_term_multiplication_keeps_source_parent_and_coefficients() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "mul_term_source_x");
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let result = run(
        &c,
        &MUL_TERM,
        vec![
            x,
            Value::Tuple(vec![Value::Tuple(vec![Value::int(2)]), Value::int(3)]),
        ],
    )
    .unwrap();
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &result, "ring").unwrap())
    );
    let Some((Dom::Poly(_), Coef::Poly(poly))) = crate::elements::element_of(&c, &result).unwrap()
    else {
        panic!("polynomial result")
    };
    assert_eq!(
        poly.evaluate_univariate(&Dom::QQ.from_int(2)),
        Dom::QQ.from_int(24)
    );
    let zero = attr::get(&c, &parent, "zero").unwrap();
    let result = run(
        &c,
        &MUL_TERM,
        vec![
            zero,
            Value::Tuple(vec![Value::Builtin("opaque-monomial"), Value::None]),
        ],
    )
    .unwrap();
    assert!(!c.host.truthy(&result).unwrap());
}

#[test]
fn detached_term_multiplication_keeps_legacy_machine_exponents() {
    use std::sync::Arc;
    use bela_polys::rings::{Gen, PolyRing, SPoly};
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("mul_term_detached_x")], Dom::QQ);
    let value = Value::element(
        &Dom::Poly(parent.clone()),
        Coef::Poly(Arc::new(SPoly::generator(&parent, 0))),
    );
    let result = run(
        &c,
        &MUL_TERM,
        vec![
            value,
            Value::Tuple(vec![Value::Tuple(vec![Value::int(2)]), Value::int(3)]),
        ],
    )
    .unwrap();
    let Some((Dom::Poly(_), Coef::Poly(poly))) = crate::elements::element_of(&c, &result).unwrap()
    else {
        panic!("polynomial result")
    };
    assert_eq!(
        poly.evaluate_univariate(&Dom::QQ.from_int(2)),
        Dom::QQ.from_int(24)
    );
}

#[test]
fn source_monomial_multiplication_keeps_coefficients_without_multiplying_them() {
    use crate::ops::slim_po3_mul_term::MUL_MONOM;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "mul_monom_source_x");
    let value = attr::get(&c, &parent, "zero").unwrap();
    let coefficient = Value::Builtin("coefficient_without_numeric_operators");
    slot::set_item(
        &c,
        &value,
        Value::Tuple(vec![Value::int(1)]),
        coefficient.clone(),
    )
    .unwrap();
    let result = run(
        &c,
        &MUL_MONOM,
        vec![value, Value::Tuple(vec![Value::int(2)])],
    )
    .unwrap();
    let actual = slot::get_item(&c, &result, &Value::Tuple(vec![Value::int(3)])).unwrap();
    assert!(c.host.same_object(&actual, &coefficient));
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &result, "ring").unwrap())
    );
}

#[test]
fn source_term_and_monomial_multiplication_keep_the_installed_exponent_ceiling() {
    use crate::ops::slim_po3_mul_term::MUL_MONOM;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "mul_bound_x");
    let value =
        slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let monomial = Value::Tuple(vec![Value::int_u64(bela_polys::rings::big::MAX_EXPONENT)]);
    assert!(run(&c, &MUL_MONOM, vec![value.clone(), monomial.clone()]).is_err());
    assert!(
        run(
            &c,
            &MUL_TERM,
            vec![value, Value::Tuple(vec![monomial, Value::int(2)])]
        )
        .is_err()
    );
}
