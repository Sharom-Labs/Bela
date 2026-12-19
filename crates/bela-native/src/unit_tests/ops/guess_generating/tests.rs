use super::*;
use bela_parsing::sympy;

#[test]
fn generating_function_uses_owning_context() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let v = Value::List(vec![Value::int(1); 8]);
        let args = crate::bind(
            &GUESS_GENERATING_FUNCTION,
            vec![v],
            vec![("types", Value::List(vec![Value::str("ogf")]))],
        )?;
        let result = GUESS_GENERATING_FUNCTION.run(&c, &args)?;
        let Value::Dict(pairs) = result else {
            panic!("expected generating-function dictionary")
        };
        assert_eq!(pairs.len(), 1);
        assert_eq!(
            c.sympify_expr(&pairs[0].1)?,
            sympy::parse_expr(&core, "1/(1-x)")
                .map_err(|error| crate::error::owner_error("parsing.error/v1", error))?
        );
    }
    Ok(())
}
