use super::*;

#[test]
fn numerical_derivative_in_non_global_contexts() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let x = core.symbol("x");
        let f = core.func(bela_core::Func::Sin, &[x.clone()])?;
        let derivative = core.derivative(&f, &[(x, core.one())], false)?;
        let args = crate::bind(
            &DERIVATIVE_DOIT_NUMERICALLY,
            vec![Value::Expr(derivative), Value::int(1)],
            Vec::<(String, Value)>::new(),
        )?;
        let value = DERIVATIVE_DOIT_NUMERICALLY.run(&c, &args)?;
        let value = c.sympify_expr(&value)?;
        assert_eq!(bela_core::display::to_str(&value), "0.540302305868140");
        core.add(vec![value, core.one()])?;
    }
    Ok(())
}
