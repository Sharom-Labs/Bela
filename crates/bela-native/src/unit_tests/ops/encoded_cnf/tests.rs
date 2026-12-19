use super::*;

fn run(c: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Result<Value> {
    let args = crate::bind(op, values, Vec::<(String, Value)>::new())?;
    op.run(c, &args)
}

#[test]
fn numbered_state_copy_and_extension_keep_the_owner() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let x = core.symbol("x");
        let y = core.symbol("y");
        let expression = core.and_or(true, vec![x.clone(), core.not(&y)?])?;
        let cnf = run(
            &c,
            &super::super::cnf_conversion::CNF_TO_CNF,
            vec![
                Value::ClassIdentity(super::super::cnf_object::CNF.identity()),
                Value::Expr(expression),
            ],
        )?;
        let value = base::construct(
            &c,
            &Value::ClassIdentity(ENCODED.identity()),
            vec![],
            vec![],
        )?;
        run(&c, &ENCODEDCNF_FROM_CNF, vec![value.clone(), cnf.clone()])?;
        let mapping = attr::get(&c, &value, "encoding")?;
        let ix = slot::get_item(&c, &mapping, &Value::Expr(x))?;
        let iy = raw_ops::negate(&c, &slot::get_item(&c, &mapping, &Value::Expr(y))?)?;
        let data = attr::get(&c, &value, "data")?;
        let clauses = iter::items(&c, &data)?;
        assert_eq!(clauses.len(), 2);
        let numbers = clauses
            .iter()
            .map(|clause| {
                let values = iter::items(&c, clause)?;
                c.host.int(&values[0])
            })
            .collect::<Result<std::collections::BTreeSet<_>>>()?;
        assert_eq!(
            numbers,
            [c.host.int(&ix)?, c.host.int(&iy)?].into_iter().collect()
        );
        let added = base::construct(
            &c,
            &Value::ClassIdentity(ENCODED.identity()),
            vec![],
            vec![],
        )?;
        run(
            &c,
            &ENCODEDCNF_ADD_PROP,
            vec![
                added.clone(),
                Value::Expr(core.and_or(true, vec![core.symbol("p"), core.symbol("q")])?),
            ],
        )?;
        assert_eq!(iter::items(&c, &attr::get(&c, &added, "data")?)?.len(), 2);
        let copy = run(&c, &ENCODEDCNF_COPY, vec![value.clone()])?;
        assert!(!c.host.same_object(&data, &attr::get(&c, &copy, "data")?));
        run(&c, &ENCODEDCNF_ADD_FROM_CNF, vec![value.clone(), cnf])?;
        assert!(c.host.same_object(&data, &attr::get(&c, &value, "data")?));
        assert_eq!(iter::items(&c, &data)?.len(), 4);
        assert_eq!(iter::items(&c, &attr::get(&c, &copy, "data")?)?.len(), 2);
    }
    Ok(())
}
