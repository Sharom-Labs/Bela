use super::*;
#[test]
fn portable_components_and_context() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let q = crate::object::base::construct(
            &c,
            &Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity()),
            vec![Value::int(1), Value::int(2), Value::int(3), Value::int(4)],
            vec![],
        )?;
        let x = Value::Expr(core.symbol("x"));
        let bound = crate::bind(
            &QUATERNION_INTEGRATE,
            vec![q, x],
            Vec::<(String, Value)>::new(),
        )?;
        let result = QUATERNION_INTEGRATE.run(&c, &bound)?;
        assert_eq!(attr::get(&c, &result, "a")?.py_str()?, "x");
        assert!(attr::get(&c, &result, "_norm")?.is_none());
    }
    Ok(())
}
