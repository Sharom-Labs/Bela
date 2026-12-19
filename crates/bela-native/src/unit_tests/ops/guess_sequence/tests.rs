use super::*;

#[test]
fn interpolation_and_products_keep_the_owning_context() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let x = core.symbol("n");
        let y = core.symbol("m");
        let terms = Value::List((1..=5).map(Value::int).collect());
        let args = crate::bind(
            &GUESS,
            vec![terms],
            vec![(
                "variables",
                Value::Tuple(vec![Value::Expr(x.clone()), Value::Expr(y.clone())]),
            )],
        )?;
        let result = GUESS.run(&c, &args)?;
        let result = iter::items(&c, &result)?;
        assert_eq!(result.len(), 1);
        assert_eq!(c.sympify_expr(&result[0])?, x);
        let terms = Value::List([1, 2, 6, 24, 120].into_iter().map(Value::int).collect());
        let args = crate::bind(
            &GUESS,
            vec![terms],
            vec![
                ("evaluate", Value::Bool(false)),
                (
                    "variables",
                    Value::Tuple(vec![Value::Expr(x.clone()), Value::Expr(y.clone())]),
                ),
            ],
        )?;
        let result = GUESS.run(&c, &args)?;
        let result = iter::items(&c, &result)?;
        assert_eq!(result.len(), 1);
        let limits = Value::Tuple(vec![
            Value::Expr(y.clone()),
            Value::int(1),
            Value::Expr(core.sub(&x, &core.one())?),
        ]);
        let expected = super::super::concrete::construct(
            &c,
            Compound::Product,
            Value::Expr(core.add(vec![y.clone(), core.one()])?),
            &[limits],
            vec![],
        )?;
        assert_eq!(c.sympify_expr(&result[0])?, c.sympify_expr(&expected)?);
    }
    Ok(())
}
