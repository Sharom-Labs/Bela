use super::*;
use bela_parsing::sympy;

#[test]
fn reorder_preserves_owning_context() -> Result<()> {
    bela_engine::install_table_by_name(crate::parser_call);
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let input = sympy::parse_expr(&core, "Sum(x*y,(x,1,2),(y,1,3))")
            .map_err(|error| crate::error::owner_error("parsing.error/v1", error))?;
        let expected = sympy::parse_expr(&core, "Sum(x*y,(y,1,3),(x,1,2))")
            .map_err(|error| crate::error::owner_error("parsing.error/v1", error))?;
        let args = crate::bind(
            &EXPRWITHINTLIMITS_REORDER_LIMIT,
            vec![Value::Expr(input), Value::int(0), Value::int(1)],
            Vec::<(String, Value)>::new(),
        )?;
        let Value::Expr(result) = EXPRWITHINTLIMITS_REORDER_LIMIT.run(&c, &args)? else {
            panic!("not an expression")
        };
        assert_eq!(result, expected);
    }
    Ok(())
}
