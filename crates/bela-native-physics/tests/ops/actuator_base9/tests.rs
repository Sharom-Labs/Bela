use super::*;
#[test]
fn primitive_repr_and_abstract_allocation() -> Result<()> {
    let c = crate::protocols::native_ctx();
    for (value, expected) in [
        (Value::int(42), "int()"),
        (Value::None, "NoneType()"),
        (Value::Bool(true), "bool()"),
    ] {
        let args = crate::bind(&REPR, vec![value], Vec::<(String, Value)>::new())?;
        assert_eq!(REPR.run(&c, &args)?.py_str()?, expected);
    }
    assert!(crate::class_identity::Identity::construct(&CLASS.identity(), &c, &[], &[]).is_err());
    Ok(())
}
