use super::*;

#[test]
fn source_defaults_in_non_global_contexts() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let class = Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity());
        let q = base::construct(
            &c,
            &class,
            vec![
                Value::int(1),
                Value::int(2),
                Value::int(2),
                Value::int(0),
                Value::Bool(false),
                Value::int(3),
            ],
            vec![],
        )?;
        let same = c
            .host
            .call_operation(&c, &super::super::core::SYMPIFY, vec![q.clone()])?;
        assert!(c.host.same_object(&q, &same));
        let args = crate::bind(
            &QUATERNION_ADD,
            vec![
                q.clone(),
                Value::Expr(core.special(bela_core::Special::ImaginaryUnit)),
            ],
            Vec::<(String, Value)>::new(),
        )?;
        let out = QUATERNION_ADD.run(&c, &args)?;
        assert!(c.truthy(&attr::get(&c, &out, "real_field")?)?);
        assert!(attr::get(&c, &out, "_norm")?.is_none());
        assert!(!c.truthy(&attr::get(&c, &q, "real_field")?)?);
        let a = c.sympify_expr(&attr::get(&c, &out, "a")?)?;
        core.add(vec![a, core.one()])?;
    }
    Ok(())
}
