use super::*;

#[test]
fn powers_preserve_identity_and_norm_in_owning_contexts() -> Result<()> {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let q = base::construct(
            &c,
            &constructor(&c)?,
            [4, 0, 3, 0].map(Value::int).to_vec(),
            vec![("norm".into(), Value::int(5))],
        )?;
        let call = |p| {
            let args = crate::bind(
                &QUATERNION_POW,
                vec![q.clone(), Value::int(p)],
                Vec::<(String, Value)>::new(),
            )?;
            QUATERNION_POW.run(&c, &args)
        };
        assert!(c.host.same_object(&q, &call(1)?));
        let square = call(2)?;
        assert_eq!(
            c.sympify_expr(&attr::get(&c, &square, "a")?)?,
            core.integer(7)
        );
        assert_eq!(
            c.sympify_expr(&attr::get(&c, &square, "_norm")?)?,
            core.integer(25)
        );
        let inverse = call(-1)?;
        assert_eq!(
            c.sympify_expr(&attr::get(&c, &inverse, "a")?)?,
            core.rational(4, 25)?
        );
        assert_eq!(
            c.sympify_expr(&attr::get(&c, &inverse, "_norm")?)?,
            core.rational(1, 5)?
        );
    }
    Ok(())
}
