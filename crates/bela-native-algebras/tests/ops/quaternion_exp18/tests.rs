use super::*;
#[test]
fn scalar_and_general_non_global_contexts() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        for parts in [[0, 0, 0, 0], [1, 2, 3, 4]] {
            let q = base::construct(
                &c,
                &Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity()),
                parts.into_iter().map(Value::int).collect(),
                vec![],
            )?;
            let args = crate::bind(&QUATERNION_EXP, vec![q], Vec::<(String, Value)>::new())?;
            let out = QUATERNION_EXP.run(&c, &args)?;
            assert!(attr::get(&c, &out, "_norm")?.is_none());
            if parts == [0, 0, 0, 0] {
                assert_eq!(attr::get(&c, &out, "b")?.py_str()?, "0");
            } else {
                assert!(attr::get(&c, &out, "b")?.py_str()?.contains("sinc"));
            }
        }
    }
    Ok(())
}
