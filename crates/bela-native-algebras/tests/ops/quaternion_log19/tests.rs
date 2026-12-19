use super::*;
#[test]
fn native_limits_and_contexts() -> Result<()> {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        for parts in [[1, 0, 0, 0], [1, 2, 3, 4], [-1, 0, 0, 0]] {
            let q = crate::object::base::construct(
                &c,
                &Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity()),
                parts.into_iter().map(Value::int).collect(),
                vec![],
            )?;
            let bound = crate::bind(&QUATERNION_LOG, vec![q], Vec::<(String, Value)>::new())?;
            let out = QUATERNION_LOG.run(&c, &bound)?;
            assert!(attr::get(&c, &out, "_norm")?.is_none());
            if parts == [1, 0, 0, 0] {
                assert_eq!(attr::get(&c, &out, "b")?.py_str()?, "0");
            }
        }
    }
    Ok(())
}
