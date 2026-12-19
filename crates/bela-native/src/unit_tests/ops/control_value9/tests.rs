use super::*;
#[test]
fn numerical_evalf_lookup_uses_shared_descriptor() -> Result<()> {
    let c = crate::protocols::native_ctx();
    let value = Value::Expr(c.core.integer(1));
    for name in ["evalf", "n"] {
        let f = crate::object::attr::get(&c, &value, name)?;
        let (_, op) = crate::object::callable::of(&f).expect("bound table method");
        assert_eq!(op.name, "EvalfMixin.evalf");
        let result = crate::object::attr::call_kw(
            &c,
            &value,
            name,
            vec![],
            vec![("n".into(), Value::int(20))],
        )?;
        assert_eq!(result.py_str()?, "1.0000000000000000000");
    }
    Ok(())
}
#[test]
fn numerical_property_is_not_a_class_flag() -> Result<()> {
    let c = crate::protocols::native_ctx();
    for (node, expected) in [
        (c.core.symbol("s"), false),
        (c.core.integer(1), true),
        (c.core.special(bela_core::Special::Pi), true),
    ] {
        let value = crate::object::attr::get(&c, &Value::Expr(node), "is_number")?;
        assert!(matches!(value, Value::Bool(v) if v == expected));
    }
    Ok(())
}
