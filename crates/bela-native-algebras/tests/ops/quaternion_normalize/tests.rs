use super::*;

#[test]
fn fixed_norm_in_non_global_contexts() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let class = Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity());
        let q = base::construct(
            &c,
            &class,
            [1, 2, 2, 0].into_iter().map(Value::int).collect(),
            vec![("norm".into(), Value::int(3))],
        )?;
        let args = crate::bind(
            &QUATERNION_NORMALIZE,
            vec![q.clone()],
            Vec::<(String, Value)>::new(),
        )?;
        let out = QUATERNION_NORMALIZE.run(&c, &args)?;
        assert_eq!(attr::get(&c, &out, "a")?.py_str()?, "1/3");
        assert_eq!(attr::get(&c, &out, "b")?.py_str()?, "2/3");
        assert_eq!(attr::get(&c, &out, "_norm")?.py_str()?, "1");
        assert_eq!(attr::get(&c, &q, "_norm")?.py_str()?, "3");
    }
    Ok(())
}
