use super::*;

#[test]
fn owning_context_and_lazy_validation() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let iterator = ordered(
            &c,
            vec![
                Value::List(vec![Value::int(3), Value::int(1), Value::int(2)]),
                Value::None,
                Value::Bool(true),
                Value::Bool(false),
            ],
        );
        let values = crate::with_iter_host(c.host, || iter::items(&c, &iterator))?;
        assert_eq!(
            values
                .iter()
                .map(|value| value.py_repr())
                .collect::<Result<Vec<_>>>()?,
            ["1", "2", "3"]
        );
        let mixed = Value::List(vec![Value::int(1), Value::List(vec![]), Value::int(1)]);
        assert_eq!(iter::items(&c, &unique(&c, &mixed)?)?.len(), 3);
        let mapping = Value::Dict(vec![(
            Value::Str("x".into()),
            Value::Expr(core.symbol("x")),
        )]);
        assert_eq!(nodes(&c, &mapping)?.py_repr()?, "3");
        let invalid = ordered(
            &c,
            vec![
                Value::int(0),
                Value::None,
                Value::Bool(false),
                Value::Bool(false),
            ],
        );
        let error = crate::with_iter_host(c.host, || iter::items(&c, &invalid)).unwrap_err();
        assert_eq!(crate::exception_class(&error), Some("ValueError"));
    }
    Ok(())
}
