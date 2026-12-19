use super::*;

#[test]
fn cnf_state_and_projection_use_owning_context() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let (a, b, d) = (core.symbol("a"), core.symbol("b"), core.symbol("d"));
        let inner = core.and_or(true, vec![a.clone(), b.clone()])?;
        let expression = core.and_or(false, vec![inner, d.clone()])?;
        let cls = Value::ClassIdentity(super::super::cnf_object::CNF.identity());
        let args = crate::bind(
            &CNF_TO_CNF,
            vec![cls.clone(), Value::Expr(expression)],
            Vec::<(String, Value)>::new(),
        )?;
        let result = CNF_TO_CNF.run(&c, &args)?;
        let clauses = attr::get(&c, &result, "clauses")?;
        assert_eq!(iter::items(&c, &clauses)?.len(), 2);
        let args = crate::bind(
            &CNF_CNF_TO_CNF,
            vec![cls, result],
            Vec::<(String, Value)>::new(),
        )?;
        let projected = CNF_CNF_TO_CNF.run(&c, &args)?;
        let left = core.and_or(false, vec![a, d.clone()])?;
        let right = core.and_or(false, vec![b, d])?;
        assert_eq!(
            c.sympify_expr(&projected)?,
            core.and_or(true, vec![left, right])?
        );
    }
    Ok(())
}
