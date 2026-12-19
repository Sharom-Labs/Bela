use super::*;

#[test]
fn approximations_run_in_independent_contexts() -> Result<()> {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let k = core.symbol("k");
        let function = core.pow(&k, &core.integer(2))?;
        let limit = core.tuple(&[k, core.integer(1), core.integer(5)])?;
        let sum = core.limits_new(Compound::Sum, &function, &[limit], 1)?;
        let args = crate::bind(
            &SUM_EULER_MACLAURIN,
            vec![Value::Expr(sum)],
            vec![("n", Value::int(1))],
        )?;
        let Value::Tuple(parts) = SUM_EULER_MACLAURIN.run(&c, &args)? else {
            panic!("tuple expected")
        };
        assert_eq!(c.sympify_expr(&parts[0])?, core.integer(55));
        assert_eq!(c.sympify_expr(&parts[1])?, core.integer(0));
    }
    Ok(())
}
