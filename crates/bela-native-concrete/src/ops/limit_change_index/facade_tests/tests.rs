use super::*;
use bela_parsing::sympy;

#[test]
fn change_index_keeps_the_callers_context() -> Result<()> {
    bela_engine::install_table_by_name(crate::parser_call);
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let input = sympy::parse_expr(&core, "Sum(x,(x,1,3))")
            .map_err(|error| crate::error::owner_error("parsing.error/v1", error))?;
        let trafo = sympy::parse_expr(&core, "x+1")
            .map_err(|error| crate::error::owner_error("parsing.error/v1", error))?;
        let expected = sympy::parse_expr(&core, "Sum(y-1,(y,2,4))")
            .map_err(|error| crate::error::owner_error("parsing.error/v1", error))?;
        let args = crate::bind(
            &EXPRWITHINTLIMITS_CHANGE_INDEX,
            vec![
                Value::Expr(input),
                Value::Expr(core.symbol("x")),
                Value::Expr(trafo),
                Value::Expr(core.symbol("y")),
            ],
            Vec::<(String, Value)>::new(),
        )?;
        let Value::Expr(result) = EXPRWITHINTLIMITS_CHANGE_INDEX.run(&c, &args)? else {
            panic!("not an expression")
        };
        assert_eq!(result, expected);
    }
    Ok(())
}
