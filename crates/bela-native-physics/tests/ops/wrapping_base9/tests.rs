use super::*;
#[test]
fn native_abstract_protocol() -> Result<()> {
    let c = crate::protocols::native_ctx();
    for (op, values) in [
        (&SURFACE, vec![Value::None, Value::int(1)]),
        (&LENGTH, vec![Value::int(42), Value::None, Value::None]),
        (&ENDS, vec![Value::Bool(true), Value::None, Value::None]),
    ] {
        let a = crate::bind(op, values, Vec::<(String, Value)>::new())?;
        assert!(matches!(op.run(&c, &a)?, Value::None));
    }
    assert!(matches!(point(&c, &Value::None)?, Value::None));
    assert!(crate::class_identity::Identity::construct(&CLASS.identity(), &c, &[], &[]).is_err());
    Ok(())
}
