//! Source parent coercion dispatch and publication.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, instance, slot};
use crate::{Ctx, NativeHost, Op, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_native_polys::ops::slim_po3_parent_coercion as coercion;
use bela_polys::domain::Dom;
fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> crate::Result<Value> {
    op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
}
fn parent(c: &Ctx<'_>, field: bool) -> Value {
    let spec = if field {
        &crate::ops::polys::field_general14::CLASS
    } else {
        &crate::ops::polys::ring_general14::CLASS
    };
    base::construct(
        c,
        &Value::ClassIdentity(spec.identity()),
        vec![Value::str("x"), Value::Domain(Dom::QQ)],
        vec![],
    )
    .unwrap()
}
#[test]
fn ring_coercion_keeps_source_identity_and_builds_mapping_inputs() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = parent(&c, false);
    let x = slot::get_item(&c, &attr::get(&c, &ring, "gens").unwrap(), &Value::int(0)).unwrap();
    let same = run(&c, &coercion::RING_NEW, vec![ring.clone(), x.clone()]).unwrap();
    assert!(c.host.same_object(&x, &same));
    let data = Value::Dict(vec![(Value::Tuple(vec![Value::int(2)]), Value::int(1))]);
    let value = run(&c, &coercion::RING_CALL, vec![ring.clone(), data]).unwrap();
    assert!(instance::of(&value).is_some());
    assert!(
        c.host
            .same_object(&ring, &attr::get(&c, &value, "ring").unwrap())
    );
}
#[test]
fn field_coercion_maps_a_pair_and_keeps_source_fraction_identity() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let field = parent(&c, true);
    let value = run(
        &c,
        &coercion::FIELD_CALL,
        vec![
            field.clone(),
            Value::Tuple(vec![Value::int(1), Value::int(2)]),
        ],
    )
    .unwrap();
    assert!(instance::of(&value).is_some());
    assert!(
        c.host
            .same_object(&field, &attr::get(&c, &value, "field").unwrap())
    );
    let same = run(&c, &coercion::FIELD_NEW, vec![field, value.clone()]).unwrap();
    assert!(c.host.same_object(&value, &same));
}
#[test]
fn source_parent_string_rejection_keeps_the_original_error() {
    let c = Ctx::new(Context::global(), &NativeHost);
    for (op, field) in [(&coercion::RING_NEW, false), (&coercion::FIELD_NEW, true)] {
        let error = run(&c, op, vec![parent(&c, field), Value::str("x")]).unwrap_err();
        assert_eq!(
            crate::error::exception_class(&error),
            Some("NotImplementedError")
        );
        assert!(
            matches!(error, crate::NativeError::Core(bela_core::Error::NotImplemented(ref message)) if message == "parsing")
        );
    }
}

#[test]
fn tuple_coercion_captures_the_converter_before_its_first_callback() {
    use crate::object::callable;
    use crate::op::{Ty, pos};
    static REPLACED: Op = Op::function(
        "po3_replaced_ring_new",
        "test.replaced_ring_new",
        &[pos("env", Ty::Any), pos("value", Ty::Any)],
        Ty::Any,
        |_, _| {
            Err(
                bela_core::Error::InvalidArgument("replacement converter was called".into())
                    .into(),
            )
        },
    );
    static OLD: Op = Op::function(
        "po3_old_ring_new",
        "test.old_ring_new",
        &[pos("env", Ty::Any), pos("value", Ty::Any)],
        Ty::Any,
        |c, a| {
            let ring = slot::get_item(c, &a.value(0), &Value::int(0))?;
            let replacement = slot::get_item(c, &a.value(0), &Value::int(1))?;
            attr::set(c, &ring, "ring_new", replacement)?;
            slot::get_item(c, &a.value(0), &Value::int(2))
        },
    );
    let function = |op: &'static Op, captures| {
        callable::function(callable::Function {
            op,
            captures,
            capture_names: &[],
            defaults: vec![],
            name: "test",
            qualname: "test",
            module: "test",
        })
    };
    let c = Ctx::new(Context::global(), &NativeHost);
    let field = parent(&c, true);
    let ring = attr::get(&c, &field, "ring").unwrap();
    let one = attr::get(&c, &ring, "one").unwrap();
    let replacement = function(&REPLACED, Value::None);
    let converter = function(
        &OLD,
        Value::Tuple(vec![ring.clone(), replacement.clone(), one]),
    );
    attr::set(&c, &ring, "ring_new", converter).unwrap();
    let result = run(
        &c,
        &coercion::FIELD_NEW,
        vec![
            field.clone(),
            Value::Tuple(vec![Value::int(1), Value::int(2)]),
        ],
    )
    .unwrap();
    assert!(instance::of(&result).is_some());
    assert!(
        c.host
            .same_object(&field, &attr::get(&c, &result, "field").unwrap())
    );
    assert!(
        c.host
            .same_object(&replacement, &attr::get(&c, &ring, "ring_new").unwrap())
    );
}

#[test]
fn expression_conversion_passes_the_live_mapping_to_the_overridden_rebuilder() {
    use crate::object::callable;
    use crate::op::{Ty, pos};
    static REBUILD: Op = Op::function(
        "po3_expression_rebuild",
        "test.expression_rebuild",
        &[
            pos("env", Ty::Any),
            pos("expr", Ty::Any),
            pos("mapping", Ty::Any),
        ],
        Ty::Any,
        |c, a| slot::get_item(c, &a.value(2), &a.value(1)),
    );
    let c = Ctx::new(Context::global(), &NativeHost);
    for (field, op) in [
        (false, &coercion::RING_FROM_EXPR),
        (true, &coercion::FIELD_FROM_EXPR),
    ] {
        let owner = parent(&c, field);
        let x = slot::get_item(
            &c,
            &attr::get(&c, &owner, "symbols").unwrap(),
            &Value::int(0),
        )
        .unwrap();
        let gen_value =
            slot::get_item(&c, &attr::get(&c, &owner, "gens").unwrap(), &Value::int(0)).unwrap();
        let function = callable::function(callable::Function {
            op: &REBUILD,
            captures: Value::None,
            capture_names: &[],
            defaults: vec![],
            name: "_rebuild_expr",
            qualname: "_rebuild_expr",
            module: "test",
        });
        attr::set(&c, &owner, "_rebuild_expr", function).unwrap();
        let result = run(&c, op, vec![owner, x]).unwrap();
        assert!(c.host.same_object(&result, &gen_value));
    }
}

#[test]
fn expression_conversion_does_not_catch_the_final_converter_failure() {
    use crate::object::callable;
    use crate::op::{Ty, pos};
    static REBUILD: Op = Op::function(
        "po3_expression_identity",
        "test.expression_identity",
        &[
            pos("env", Ty::Any),
            pos("expr", Ty::Any),
            pos("mapping", Ty::Any),
        ],
        Ty::Any,
        |_, a| Ok(a.value(1)),
    );
    static FAIL: Op = Op::function(
        "po3_expression_final_failure",
        "test.expression_final_failure",
        &[pos("env", Ty::Any), pos("value", Ty::Any)],
        Ty::Any,
        |c, _| {
            Err(crate::NativeError::raised(
                c,
                "sympy.polys.rings",
                "CoercionFailed",
                vec![Value::str("final conversion")],
            ))
        },
    );
    let function = |op: &'static Op| {
        callable::function(callable::Function {
            op,
            captures: Value::None,
            capture_names: &[],
            defaults: vec![],
            name: "test",
            qualname: "test",
            module: "test",
        })
    };
    let c = Ctx::new(Context::global(), &NativeHost);
    for (field, op) in [
        (false, &coercion::RING_FROM_EXPR),
        (true, &coercion::FIELD_FROM_EXPR),
    ] {
        let owner = parent(&c, field);
        attr::set(&c, &owner, "_rebuild_expr", function(&REBUILD)).unwrap();
        attr::set(
            &c,
            &owner,
            if field { "field_new" } else { "ring_new" },
            function(&FAIL),
        )
        .unwrap();
        let error = run(&c, op, vec![owner, Value::int(1)]).unwrap_err();
        assert_eq!(
            crate::error::exception_class(&error),
            Some("CoercionFailed")
        );
    }
}

#[test]
fn expression_rebuild_coercion_failure_has_the_source_value_error() {
    use crate::object::callable;
    use crate::op::{Ty, pos};
    static FAIL: Op = Op::function(
        "po3_expression_rebuild_failure",
        "test.expression_rebuild_failure",
        &[
            pos("env", Ty::Any),
            pos("expr", Ty::Any),
            pos("mapping", Ty::Any),
        ],
        Ty::Any,
        |c, _| {
            Err(crate::NativeError::raised(
                c,
                "sympy.polys.rings",
                "CoercionFailed",
                vec![Value::str("rebuild conversion")],
            ))
        },
    );
    let c = Ctx::new(Context::global(), &NativeHost);
    for (field, op) in [
        (false, &coercion::RING_FROM_EXPR),
        (true, &coercion::FIELD_FROM_EXPR),
    ] {
        let owner = parent(&c, field);
        let description = c.host.to_str(&owner).unwrap();
        attr::set(
            &c,
            &owner,
            "_rebuild_expr",
            callable::function(callable::Function {
                op: &FAIL,
                captures: Value::None,
                capture_names: &[],
                defaults: vec![],
                name: "test",
                qualname: "test",
                module: "test",
            }),
        )
        .unwrap();
        let error = run(&c, op, vec![owner, Value::int(1)]).unwrap_err();
        assert_eq!(crate::error::exception_class(&error), Some("ValueError"));
        let kind = if field {
            "a rational function"
        } else {
            "a polynomial"
        };
        assert_eq!(
            crate::error::error_message(&error),
            format!("expected an expression convertible to {kind} in {description}, got 1")
        );
    }
}

#[test]
fn scalar_coercion_marks_builtin_classes_for_runtime_namespace_fallback() {
    struct BuiltinScope;
    impl crate::Host for BuiltinScope {
        fn module_value(&self, _module: &str, name: &str, native: Value) -> crate::Result<Value> {
            if matches!(name, "str" | "dict" | "list" | "tuple") {
                assert!(
                    matches!(native, Value::Builtin(builtin) if builtin == name),
                    "{name} must use the runtime's ordinary builtin fallback"
                );
            }
            Ok(native)
        }
    }
    let c = Ctx::new(Context::global(), &BuiltinScope);
    let parent = parent(&c, false);
    let scalar = run(
        &c,
        &crate::ops::slim_po3_parent_coercion::RING_NEW,
        vec![parent.clone(), Value::int(1)],
    )
    .unwrap();
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &scalar, "ring").unwrap())
    );
}
