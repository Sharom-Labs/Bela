use super::*;

#[test]
fn multiplication_retains_norm_in_owning_context() -> Result<()> {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let cls = constructor(&c)?;
        let q = base::construct(
            &c,
            &cls,
            [4, 0, 3, 0].map(Value::int).to_vec(),
            vec![("norm".into(), Value::int(5))],
        )?;
        let args = crate::bind(
            &QUATERNION_MUL,
            vec![q, Value::int(2)],
            Vec::<(String, Value)>::new(),
        )?;
        let result = QUATERNION_MUL.run(&c, &args)?;
        for (field, expected) in [("a", 8), ("b", 0), ("c", 6), ("d", 0), ("_norm", 10)] {
            assert_eq!(
                c.sympify_expr(&attr::get(&c, &result, field)?)?,
                core.integer(expected)
            );
        }
    }
    Ok(())
}
