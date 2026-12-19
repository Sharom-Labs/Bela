//! Source recursive expression rebuilding and its lexical callback.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, callable, dict, slot};
use crate::{Ctx, NativeHost, Op, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_native_polys::ops::slim_po3_expressions::RING_REBUILD;
use bela_polys::domain::Dom;
fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> crate::Result<Value> {
    op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
}
#[test]
fn recursive_function_keeps_its_identity_without_a_strong_self_cycle() {
    use crate::op::{Ty, pos};
    static BODY: Op = Op::function(
        "po3_recursive_identity",
        "test.recursive_identity",
        &[pos("env", Ty::Any), pos("remaining", Ty::Any)],
        Ty::Any,
        |c, a| {
            let function = slot::get_item(c, &a.value(0), &Value::int(0))?;
            let remaining = c.index(&a.value(1), "remaining")?;
            if remaining == 0 {
                return Ok(function);
            }
            base::construct(c, &function, vec![Value::int(remaining - 1)], vec![])
        },
    );
    let c = Ctx::new(Context::global(), &NativeHost);
    let function = callable::function(callable::Function {
        op: &BODY,
        captures: Value::Tuple(vec![callable::SELF_CAPTURE]),
        capture_names: &["local"],
        defaults: vec![],
        name: "local",
        qualname: "outer.<locals>.local",
        module: "test",
    });
    let Value::Shared(owner) = &function else {
        panic!("function")
    };
    let weak = owner.downgrade();
    let returned = base::construct(&c, &function, vec![Value::int(4)], vec![]).unwrap();
    assert!(c.host.same_object(&returned, &function));
    drop(returned);
    drop(function);
    assert!(!weak.is_alive());
}
#[test]
fn ring_rebuilder_recurses_over_sums_products_and_powers() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = base::construct(
        &c,
        &Value::ClassIdentity(crate::ops::polys::ring_general14::CLASS.identity()),
        vec![Value::str("x"), Value::Domain(Dom::QQ)],
        vec![],
    )
    .unwrap();
    let x = c.core.symbol("x");
    let generator =
        slot::get_item(&c, &attr::get(&c, &ring, "gens").unwrap(), &Value::int(0)).unwrap();
    let mapping = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &mapping, Value::Expr(x.clone()), generator.clone()).unwrap();
    let square = c.core.pow(&x, &c.core.integer(2)).unwrap();
    let product = c.core.mul(vec![c.core.integer(3), x.clone()]).unwrap();
    let expression = c
        .core
        .add(vec![square, product, c.core.integer(2)])
        .unwrap();
    let value = run(
        &c,
        &RING_REBUILD,
        vec![
            ring.clone(),
            Value::Expr(expression),
            Value::Shared(mapping.object()),
        ],
    )
    .unwrap();
    let expected = crate::raw_ops::binary(
        &c,
        crate::Arith::Add,
        &crate::raw_ops::binary(
            &c,
            crate::Arith::Add,
            &crate::raw_ops::natural_power(&c, &generator, 2).unwrap(),
            &crate::raw_ops::binary(&c, crate::Arith::Mul, &Value::int(3), &generator).unwrap(),
        )
        .unwrap(),
        &Value::int(2),
    )
    .unwrap();
    assert!(
        c.host
            .truthy(&crate::object::compare::rich_equal(&c, &value, &expected).unwrap())
            .unwrap()
    );
    assert!(
        c.host
            .same_object(&attr::get(&c, &value, "ring").unwrap(), &ring)
    );
}

#[test]
fn field_expression_entry_point_uses_recursive_rebuild_and_associated_field_fallback() {
    use bela_native_polys::ops::{
        slim_po3_expressions::FIELD_REBUILD, slim_po3_parent_coercion::FIELD_FROM_EXPR,
    };
    let c = Ctx::new(Context::global(), &NativeHost);
    let domain = Dom::ZZ;
    let field = base::construct(
        &c,
        &Value::ClassIdentity(crate::ops::polys::field_general14::CLASS.identity()),
        vec![Value::str("x"), Value::Domain(domain)],
        vec![],
    )
    .unwrap();
    attr::set(
        &c,
        &field,
        "_rebuild_expr",
        callable::bound(field.clone(), &FIELD_REBUILD),
    )
    .unwrap();
    let expression = c.core.div(&c.core.integer(1), &c.core.integer(2)).unwrap();
    let value = run(
        &c,
        &FIELD_FROM_EXPR,
        vec![field.clone(), Value::Expr(expression)],
    )
    .unwrap();
    assert!(
        c.host
            .same_object(&attr::get(&c, &value, "field").unwrap(), &field)
    );
    assert!(
        c.host
            .truthy(
                &crate::object::compare::rich_equal(
                    &c,
                    &attr::get(&c, &value, "numer").unwrap(),
                    &Value::int(1),
                )
                .unwrap()
            )
            .unwrap()
    );
    assert!(
        c.host
            .truthy(
                &crate::object::compare::rich_equal(
                    &c,
                    &attr::get(&c, &value, "denom").unwrap(),
                    &Value::int(2),
                )
                .unwrap()
            )
            .unwrap()
    );
    // Release the deliberate instance override's receiver edge.
    attr::del(&c, &field, "_rebuild_expr").unwrap();
}

#[test]
fn field_rebuild_recognizes_power_and_inverse_generators() {
    use bela_native_polys::ops::slim_po3_expressions::FIELD_REBUILD;
    let c = Ctx::new(Context::global(), &NativeHost);
    let t = c.core.symbol("expr_power_t");
    let half = c.core.div(&c.core.integer(1), &c.core.integer(2)).unwrap();
    let three_halves = c.core.div(&c.core.integer(3), &c.core.integer(2)).unwrap();
    let root = c.core.pow(&t, &half).unwrap();
    let inverse = c.core.pow(&t, &c.core.integer(-1)).unwrap();
    for (symbol, expression, exponent) in [
        (root, c.core.pow(&t, &three_halves).unwrap(), 3),
        (inverse, t, -1),
    ] {
        let field = base::construct(
            &c,
            &Value::ClassIdentity(crate::ops::polys::field_general14::CLASS.identity()),
            vec![
                Value::Tuple(vec![Value::Expr(symbol.clone())]),
                Value::Domain(Dom::QQ),
            ],
            vec![],
        )
        .unwrap();
        let generator =
            slot::get_item(&c, &attr::get(&c, &field, "gens").unwrap(), &Value::int(0)).unwrap();
        let mapping = dict::new(dict::Flavor::Dict);
        dict::set_item(&c, &mapping, Value::Expr(symbol), generator.clone()).unwrap();
        let value = run(
            &c,
            &FIELD_REBUILD,
            vec![
                field,
                Value::Expr(expression),
                Value::Shared(mapping.object()),
            ],
        )
        .unwrap();
        let expected = slot::binary(&c, "**", &generator, &Value::int(exponent))
            .unwrap()
            .expect("fraction power");
        assert!(
            c.host
                .truthy(&crate::object::compare::rich_equal(&c, &value, &expected).unwrap())
                .unwrap()
        );
    }
}

#[test]
fn native_reduce_override_can_invoke_the_default_operator() {
    use crate::op::{Ty, pos};
    use std::sync::atomic::{AtomicUsize, Ordering};
    static REDUCE: Op = Op::function(
        "po3_reduce_probe",
        "test.reduce_probe",
        &[
            pos("env", Ty::Any),
            pos("function", Ty::Any),
            pos("values", Ty::Any),
        ],
        Ty::Any,
        |c, a| {
            let values = crate::object::iter::items(c, &a.value(2))?;
            let mut values = values.into_iter();
            let mut result = values.next().expect("nonempty source args");
            for value in values {
                result = base::construct(c, &a.value(1), vec![result, value], vec![])?;
            }
            Ok(result)
        },
    );
    struct ReduceHost(AtomicUsize);
    impl crate::Host for ReduceHost {
        fn module_value(&self, _: &str, name: &str, native: Value) -> crate::Result<Value> {
            if name == "reduce" {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(callable::function(callable::Function {
                    op: &REDUCE,
                    captures: Value::None,
                    capture_names: &[],
                    defaults: vec![],
                    name: "reduce",
                    qualname: "reduce",
                    module: "test",
                }))
            } else {
                Ok(native)
            }
        }
    }
    let host = ReduceHost(AtomicUsize::new(0));
    let c = Ctx::new(Context::global(), &host);
    let ring = base::construct(
        &c,
        &Value::ClassIdentity(crate::ops::polys::ring_general14::CLASS.identity()),
        vec![Value::str("reduce_probe_x"), Value::Domain(Dom::QQ)],
        vec![],
    )
    .unwrap();
    let symbol = c.core.symbol("reduce_probe_x");
    let generator =
        slot::get_item(&c, &attr::get(&c, &ring, "gens").unwrap(), &Value::int(0)).unwrap();
    let mapping = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &mapping, Value::Expr(symbol.clone()), generator.clone()).unwrap();
    let expression = c
        .core
        .add(vec![
            c.core.mul(vec![c.core.integer(2), symbol]).unwrap(),
            c.core.integer(1),
        ])
        .unwrap();
    let actual = run(
        &c,
        &RING_REBUILD,
        vec![
            ring,
            Value::Expr(expression),
            Value::Shared(mapping.object()),
        ],
    )
    .unwrap();
    let expected = crate::raw_ops::binary(
        &c,
        crate::Arith::Add,
        &crate::raw_ops::binary(&c, crate::Arith::Mul, &Value::int(2), &generator).unwrap(),
        &Value::int(1),
    )
    .unwrap();
    assert!(
        c.host
            .truthy(&crate::object::compare::rich_equal(&c, &actual, &expected).unwrap())
            .unwrap()
    );
    assert_eq!(host.0.load(Ordering::SeqCst), 2);
}

#[test]
fn fraction_power_captures_builder_before_operand_callbacks() {
    use crate::op::{Ty, pos};
    use std::sync::Mutex;
    static BUILDER: Op = Op::function(
        "po3_power_builder",
        "test.power_builder",
        &[
            pos("env", Ty::Any),
            pos("numer", Ty::Any),
            pos("denom", Ty::Any),
        ],
        Ty::Any,
        |_, a| Ok(Value::Tuple(vec![a.value(0), a.value(1), a.value(2)])),
    );
    fn builder(marker: &str) -> Value {
        callable::function(callable::Function {
            op: &BUILDER,
            captures: Value::str(marker),
            capture_names: &[],
            defaults: vec![],
            name: "builder",
            qualname: "builder",
            module: "test",
        })
    }
    struct PowerHost {
        receiver: Value,
        calls: Mutex<Vec<String>>,
    }
    impl crate::Host for PowerHost {
        fn binary_object(
            &self,
            op: &str,
            operand: &Value,
            exponent: &Value,
        ) -> crate::Result<Option<Value>> {
            assert_eq!(op, "**");
            assert!(crate::native_eq(exponent, &Value::int(2)));
            let Value::Str(name) = operand else {
                panic!("live operand")
            };
            self.calls.lock().unwrap().push(name.to_string());
            let c = Ctx::new(Context::global(), self);
            attr::set(&c, &self.receiver, "raw_new", builder("replacement"))?;
            Ok(Some(operand.clone()))
        }
    }
    for (exponent, expected) in [(2, ["numer", "denom"]), (-2, ["denom", "numer"])] {
        let c = Ctx::new(Context::global(), &NativeHost);
        let field = base::construct(
            &c,
            &Value::ClassIdentity(crate::ops::polys::field_general14::CLASS.identity()),
            vec![Value::str("power_callback_x"), Value::Domain(Dom::QQ)],
            vec![],
        )
        .unwrap();
        let receiver =
            slot::get_item(&c, &attr::get(&c, &field, "gens").unwrap(), &Value::int(0)).unwrap();
        attr::set(&c, &receiver, "numer", Value::str("numer")).unwrap();
        attr::set(&c, &receiver, "denom", Value::str("denom")).unwrap();
        attr::set(&c, &receiver, "raw_new", builder("original")).unwrap();
        let host = PowerHost {
            receiver: receiver.clone(),
            calls: Mutex::new(vec![]),
        };
        let c = Ctx::new(Context::global(), &host);
        let actual = run(
            &c,
            &crate::ops::polys::fraction_element_general14::FRACELEMENT_DUNDER_POW,
            vec![receiver, Value::int(exponent)],
        )
        .unwrap();
        assert!(crate::native_eq(
            &actual,
            &Value::Tuple(vec![
                Value::str("original"),
                Value::str(expected[0]),
                Value::str(expected[1]),
            ])
        ));
        assert_eq!(*host.calls.lock().unwrap(), expected);
    }
}

#[test]
fn source_fraction_equality_compares_components_and_short_circuits() {
    use crate::ops::polys::fraction_element_general14::{
        FRACELEMENT_DUNDER_EQ as EQ, FRACELEMENT_DUNDER_NE as NE,
    };
    let c = Ctx::new(Context::global(), &NativeHost);
    let field = base::construct(
        &c,
        &Value::ClassIdentity(crate::ops::polys::field_general14::CLASS.identity()),
        vec![Value::str("fraction_equality_x"), Value::Domain(Dom::QQ)],
        vec![],
    )
    .unwrap();
    let generator =
        slot::get_item(&c, &attr::get(&c, &field, "gens").unwrap(), &Value::int(0)).unwrap();
    let copied = attr::call(&c, &generator, "copy", vec![]).unwrap();
    assert!(crate::native_eq(
        &run(&c, &EQ, vec![generator.clone(), copied.clone()]).unwrap(),
        &Value::Bool(true)
    ));
    assert!(crate::native_eq(
        &run(&c, &NE, vec![generator, copied]).unwrap(),
        &Value::Bool(false)
    ));
    let one = attr::get(&c, &field, "one").unwrap();
    assert!(crate::native_eq(
        &run(&c, &EQ, vec![one.clone(), Value::int(1)]).unwrap(),
        &Value::Bool(true)
    ));
    // Numerator mismatch must not read the denominator at all.
    attr::del(&c, &one, "denom").unwrap();
    assert!(crate::native_eq(
        &run(&c, &EQ, vec![one, Value::int(2)]).unwrap(),
        &Value::Bool(false)
    ));
}
