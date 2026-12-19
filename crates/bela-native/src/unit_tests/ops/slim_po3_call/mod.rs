//! Shared polynomial application and source override dispatch.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, slot};
use crate::{Ctx, NativeHost, Op, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::Dom;

#[test]
fn polynomial_application_calls_the_live_evaluate_override() {
    use crate::object::callable::{self, Function};
    use crate::op::{Ty, pos};
    static EVALUATE: Op = Op::function(
        "po3_call_evaluate",
        "test.po3_call_evaluate",
        &[pos("env", Ty::Any), pos("pairs", Ty::Any)],
        Ty::Any,
        |_, a| Ok(a.value(1)),
    );
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "call_override_x,call_override_y");
    let gens = attr::get(&c, &parent, "gens").unwrap();
    let x = slot::get_item(&c, &gens, &Value::int(0)).unwrap();
    attr::set(
        &c,
        &x,
        "evaluate",
        callable::function(Function {
            op: &EVALUATE,
            captures: Value::None,
            capture_names: &[],
            defaults: vec![],
            name: "evaluate",
            qualname: "evaluate",
            module: "test",
        }),
    )
    .unwrap();
    let argument = Value::str("opaque-value-not-a-coefficient");
    let result = run(
        &c,
        &crate::ops::slim_po3_call::CALL,
        vec![x.clone(), argument.clone()],
    )
    .unwrap();
    let rows = crate::object::iter::items(&c, &result).unwrap();
    assert_eq!(rows.len(), 1);
    let row = crate::object::iter::items(&c, &rows[0]).unwrap();
    assert!(c.host.same_object(&row[0], &x));
    assert!(crate::native_eq(&row[1], &argument));
}

#[test]
fn detached_polynomial_application_keeps_partial_and_scalar_evaluation() {
    use std::sync::Arc;
    use bela_polys::domain::Coef;
    use bela_polys::rings::{Gen, PolyRing, SPoly};
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(
        vec![Gen::named("call_detached_x"), Gen::named("call_detached_y")],
        Dom::QQ,
    );
    let poly = SPoly::generator(&parent, 0).add(&SPoly::generator(&parent, 1));
    let value = Value::element(&Dom::Poly(parent), Coef::Poly(Arc::new(poly)));
    let partial = run(
        &c,
        &crate::ops::slim_po3_call::CALL,
        vec![value.clone(), Value::int(2)],
    )
    .unwrap();
    assert!(matches!(
        crate::elements::element_of(&c, &partial).unwrap(),
        Some((Dom::Poly(_), _))
    ));
    let scalar = run(
        &c,
        &crate::ops::slim_po3_call::CALL,
        vec![value.clone(), Value::int(2), Value::int(3)],
    )
    .unwrap();
    assert!(c.host.eq(&scalar, &Value::int(5)).unwrap());
    let error = run(&c, &crate::ops::slim_po3_call::CALL, vec![value]).unwrap_err();
    assert_eq!(
        crate::error_message(&error),
        "expected at least 1 and at most 2 values, got 0"
    );
}
