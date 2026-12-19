//! The real registry, mutable native CNF state and the engine SAT solver.
use bela_core::Context;
use bela_native::object::{attr, base, iter};
use bela_native::{Ctx, NativeHost, Result, Value};

fn run(c: &Ctx<'_>, name: &str, values: Vec<Value>) -> Result<Value> {
    let op = bela_native::find(name).expect("registered operation");
    op.run(
        c,
        &bela_native::bind(op, values, Vec::<(String, Value)>::new())?,
    )
}

fn encoded(c: &Ctx<'_>) -> Result<Value> {
    base::construct(
        c,
        &Value::ClassIdentity(bela_native::ops::encoded_cnf::ENCODED.identity()),
        vec![],
        vec![],
    )
}

fn cnf(c: &Ctx<'_>, expression: bela_core::Expr) -> Result<Value> {
    run(
        c,
        "CNF.to_CNF",
        vec![
            Value::ClassIdentity(bela_native::ops::cnf_object::CNF.identity()),
            Value::Expr(expression),
        ],
    )
}

#[test]
fn native_sat_helper_covers_all_four_classifications_without_mutating_base() -> Result<()> {
    for core in [Context::new(), Context::new()] {
        let c = Ctx::new(&core, &NativeHost);
        let x = core.symbol("x");
        let not_x = core.not(&x)?;
        let prop = cnf(&c, x.clone())?;
        let neg = cnf(&c, not_x.clone())?;
        for mode in 0..4 {
            let base = encoded(&c)?;
            if mode == 1 || mode == 3 {
                attr::call(&c, &base, "add_from_cnf", vec![prop.clone()])?;
            }
            if mode == 2 || mode == 3 {
                attr::call(&c, &base, "add_from_cnf", vec![neg.clone()])?;
            }
            let before = iter::items(&c, &attr::get(&c, &base, "data")?)?.len();
            let result = run(
                &c,
                "check_satisfiability",
                vec![prop.clone(), neg.clone(), base.clone()],
            );
            match mode {
                0 => assert!(matches!(result?, Value::None)),
                1 => assert!(matches!(result?, Value::Bool(true))),
                2 => assert!(matches!(result?, Value::Bool(false))),
                _ => {
                    let error = result.unwrap_err();
                    assert_eq!(
                        bela_native::error::exception_class(&error),
                        Some("ValueError")
                    );
                    assert_eq!(
                        bela_native::error::error_message(&error),
                        "Inconsistent assumptions"
                    );
                }
            }
            assert_eq!(
                iter::items(&c, &attr::get(&c, &base, "data")?)?.len(),
                before
            );
        }
    }
    Ok(())
}

#[test]
fn native_sat_helper_uses_both_supplied_queries_independently() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let prop = cnf(&c, core.symbol("x"))?;
    let result = run(
        &c,
        "check_satisfiability",
        vec![prop.clone(), prop, encoded(&c)?],
    )?;
    assert!(matches!(result, Value::None));
    Ok(())
}

#[test]
fn native_sat_solver_accepts_encoded_state_directly() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    // Solver-internal empty clauses denote False, unlike an explicit
    // empty clause supplied through public EncodedCNF state.
    assert!(matches!(
        run(&c, "satisfiable", vec![Value::Expr(core.boolean(false))])?,
        Value::Bool(false)
    ));
    let base = encoded(&c)?;
    let model = run(&c, "satisfiable", vec![base.clone()])?;
    assert!(c.truthy(&model)?);
    let prop = cnf(&c, core.boolean(false))?;
    attr::call(&c, &base, "add_from_cnf", vec![prop])?;
    assert!(matches!(
        run(&c, "satisfiable", vec![base])?,
        Value::Bool(false)
    ));
    Ok(())
}
