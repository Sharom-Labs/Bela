use super::*;
#[test]
fn native_names_and_constructor_protocol() -> Result<()> {
    let c = crate::protocols::native_ctx();
    let cls = Value::ClassIdentity(CLASS.identity());
    assert!(base::construct(&c, &cls, vec![Value::int(1)], vec![]).is_err());
    let obj = base::construct(&c, &cls, vec![], vec![])?;
    assert!(attr::get(&c, &obj, "name").is_err());
    assert!(attr::set(&c, &obj, "name", Value::str("")).is_err());
    attr::set(&c, &obj, "name", Value::str("a"))?;
    assert_eq!(attr::get(&c, &obj, "name")?.py_str()?, "a");
    assert!(attr::set(&c, &obj, "name", Value::str("b")).is_err());
    attr::del(&c, &obj, "_name")?;
    attr::set(&c, &obj, "name", Value::str("b"))?;
    Ok(())
}
