use crate::{Host, NativeHost, Value};
use bela_core::{Context, Special};

#[test]
fn native_singleton_namespace_exposes_canonical_values() {
    let core = Context::global();
    for (name, expected) in [
        ("Half", core.rational(1, 2).unwrap()),
        ("One", core.integer(1)),
        ("Exp1", core.special(Special::E)),
        ("true", core.special(Special::True)),
        ("ComplexInfinity", core.special(Special::ComplexInfinity)),
    ] {
        assert!(
            matches!(NativeHost.get_attr(&Value::Builtin("S"), name).unwrap(),
                Value::Expr(value) if value == expected)
        );
    }
}

#[test]
fn native_fuzzy_assumptions_keep_three_valued_results() {
    let core = Context::global();
    assert!(matches!(
        NativeHost
            .get_attr(&Value::Expr(core.integer(2)), "is_integer")
            .unwrap(),
        Value::Bool(true)
    ));
    assert!(matches!(
        NativeHost
            .get_attr(&Value::Expr(core.rational(1, 2).unwrap()), "is_integer")
            .unwrap(),
        Value::Bool(false)
    ));
    assert!(matches!(
        NativeHost
            .get_attr(
                &Value::Expr(core.symbol("native_unknown_fact")),
                "is_integer"
            )
            .unwrap(),
        Value::None
    ));
    // Primitive host values are not symbolic objects with assumption slots.
    assert!(NativeHost.get_attr(&Value::int(2), "is_integer").is_err());
}
