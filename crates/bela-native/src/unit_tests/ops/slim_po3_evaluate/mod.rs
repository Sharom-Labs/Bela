//! Source and detached sparse evaluation retain their separate contracts.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, slot};
use crate::ops::slim_po3_evaluate::{EVALUATE, SUBS};
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::{Coef, Dom};

#[test]
fn source_evaluation_and_substitution_use_general_polynomial_records() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "source_evaluate_x");
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let scalar = run(&c, &EVALUATE, vec![x.clone(), x.clone(), Value::int(2)]).unwrap();
    assert!(c.host.eq(&scalar, &Value::int(2)).unwrap());
    let scalar_list = run(
        &c,
        &EVALUATE,
        vec![
            x.clone(),
            Value::List(vec![Value::Tuple(vec![x.clone(), Value::int(3)])]),
        ],
    )
    .unwrap();
    assert!(c.host.eq(&scalar_list, &Value::int(3)).unwrap());
    let substituted = run(&c, &SUBS, vec![x.clone(), x.clone(), Value::int(2)]).unwrap();
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &substituted, "ring").unwrap())
    );
    let Some((Dom::Poly(_), Coef::Poly(poly))) =
        crate::elements::element_of(&c, &substituted).unwrap()
    else {
        panic!("polynomial result")
    };
    assert_eq!(poly.constant(), Dom::QQ.from_int(2));
    let empty = run(&c, &SUBS, vec![x.clone(), Value::List(vec![])]).unwrap();
    assert!(c.host.same_object(&empty, &x));
    let error = run(&c, &EVALUATE, vec![x, Value::List(vec![])]).unwrap_err();
    assert_eq!(crate::error::exception_class(&error), Some("IndexError"));
}

#[test]
fn source_multivariate_evaluation_drops_only_the_selected_dimension() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "source_evaluate_multi_x,source_evaluate_multi_y");
    let generators = attr::get(&c, &parent, "gens").unwrap();
    let x = slot::get_item(&c, &generators, &Value::int(0)).unwrap();
    let y = slot::get_item(&c, &generators, &Value::int(1)).unwrap();
    let f = crate::raw_ops::binary(&c, crate::Arith::Add, &x, &y).unwrap();
    let evaluated = run(&c, &EVALUATE, vec![f.clone(), x.clone(), Value::int(2)]).unwrap();
    let Some((Dom::Poly(_), Coef::Poly(poly))) =
        crate::elements::element_of(&c, &evaluated).unwrap()
    else {
        panic!("polynomial result")
    };
    assert_eq!(poly.ring.ngens(), 1);
    assert_eq!(
        poly.evaluate_univariate(&Dom::QQ.from_int(3)),
        Dom::QQ.from_int(5)
    );
    let scalar = run(
        &c,
        &EVALUATE,
        vec![
            f.clone(),
            Value::List(vec![
                Value::Tuple(vec![x.clone(), Value::int(2)]),
                Value::Tuple(vec![y, Value::int(3)]),
            ]),
        ],
    )
    .unwrap();
    assert!(c.host.eq(&scalar, &Value::int(5)).unwrap());
    let substituted = run(&c, &SUBS, vec![f, x, Value::int(2)]).unwrap();
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &substituted, "ring").unwrap())
    );
}

#[test]
fn detached_empty_evaluation_remains_a_polynomial() {
    use std::sync::Arc;
    use bela_polys::rings::{Gen, PolyRing, SPoly};
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("detached_evaluate_x")], Dom::QQ);
    let x = Value::element(
        &Dom::Poly(parent.clone()),
        Coef::Poly(Arc::new(SPoly::generator(&parent, 0))),
    );
    let result = run(&c, &EVALUATE, vec![x, Value::List(vec![])]).unwrap();
    let Some((Dom::Poly(_), Coef::Poly(poly))) = crate::elements::element_of(&c, &result).unwrap()
    else {
        panic!("polynomial result")
    };
    assert_eq!(poly, Arc::new(SPoly::generator(&parent, 0)));
}

#[test]
fn detached_working_snapshots_follow_generator_index_callbacks() {
    use crate::ops::polys::element_state;
    use crate::shared::Shared;
    use std::sync::Arc;
    use bela_polys::rings::{Gen, PolyRing, SPoly};
    struct MutatingIndex {
        storage: Shared<element_state::Storage>,
        replacement: Coef,
    }
    impl crate::Host for MutatingIndex {
        fn builtin_type_is(&self, value: &Value, kind: &str, exact: bool) -> crate::Result<bool> {
            if matches!(value, Value::Builtin("mutating-generator-index")) {
                return Ok(kind == "int");
            }
            crate::Host::builtin_type_is(&NativeHost, value, kind, exact)
        }
        fn index_integer(&self, value: &Value) -> crate::Result<bela_core::Integer> {
            if matches!(value, Value::Builtin("mutating-generator-index")) {
                element_state::update(&self.storage, |coefficient| {
                    *coefficient = self.replacement.clone()
                })?;
                return Ok(bela_core::Integer::from(0i64));
            }
            crate::Host::index_integer(&NativeHost, value)
        }
    }
    let parent = PolyRing::new(vec![Gen::named("callback_snapshot_x")], Dom::QQ);
    let x = Coef::Poly(Arc::new(SPoly::generator(&parent, 0)));
    let replacement = Coef::Poly(Arc::new(SPoly::ground(&parent, Dom::QQ.from_int(7))));
    let storage = element_state::storage(Dom::Poly(parent), x.clone());
    let owner = Shared::new("test-polynomial-parent", ()).object();
    let value = element_state::value(&storage, &owner).unwrap();
    let host = MutatingIndex {
        storage: storage.clone(),
        replacement,
    };
    let c = Ctx::new(Context::global(), &host);
    let result = run(
        &c,
        &EVALUATE,
        vec![
            value.clone(),
            Value::Builtin("mutating-generator-index"),
            Value::int(2),
        ],
    )
    .unwrap();
    assert!(c.host.eq(&result, &Value::int(7)).unwrap());
    element_state::update(&storage, |coefficient| *coefficient = x.clone()).unwrap();
    let derivative = run(
        &c,
        &crate::ops::slim_po3_diff::DIFF,
        vec![value.clone(), Value::Builtin("mutating-generator-index")],
    )
    .unwrap();
    assert!(!c.host.truthy(&derivative).unwrap());
    element_state::update(&storage, |coefficient| *coefficient = x).unwrap();
    let result = run(
        &c,
        &crate::ops::slim_po3_element_drop::DROP,
        vec![value, Value::Builtin("mutating-generator-index")],
    )
    .unwrap();
    assert!(c.host.eq(&result, &Value::int(7)).unwrap());
}
