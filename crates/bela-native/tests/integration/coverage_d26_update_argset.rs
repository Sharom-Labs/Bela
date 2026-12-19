//! The real native object graph, including in-place forward/inverse mutations.
use bela_core::Context;
use bela_native::object::{attr, base, iter};
use bela_native::{Ctx, NativeHost, Result, Value};
fn run(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    let op = bela_native::find("FuncArgTracker.update_func_argset").unwrap();
    op.run(
        c,
        &bela_native::bind(op, values, Vec::<(String, Value)>::new())?,
    )
}
fn tracker(c: &Ctx<'_>) -> Result<Value> {
    let x = c.core.symbol("x");
    let y = c.core.symbol("y");
    let z = c.core.symbol("z");
    let funcs = vec![
        c.core.add([x.clone(), y.clone()])?,
        c.core.add([x.clone(), y, z.clone()])?,
        c.core.add([x, z])?,
    ];
    base::construct(
        c,
        &Value::ClassIdentity(bela_native::ops::arg_tracker20::CLASS.identity()),
        vec![Value::List(funcs.into_iter().map(Value::Expr).collect())],
        vec![],
    )
}
fn snapshot(c: &Ctx<'_>, this: &Value, name: &str) -> Result<String> {
    let rows = iter::items(c, &attr::get(c, this, name)?)?
        .iter()
        .map(|row| iter::items(c, row))
        .collect::<Result<Vec<_>>>()?;
    Ok(format!("{rows:?}"))
}
#[test]
fn update_mutates_both_indices_without_replacing_forward_sets() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let this = tracker(&c)?;
    let forward = attr::get(&c, &this, "func_to_argset")?;
    let before = iter::items(&c, &forward)?;
    assert!(
        run(
            &c,
            vec![
                this.clone(),
                Value::int(0),
                Value::List(vec![Value::int(2), Value::int(0)])
            ]
        )?
        .is_none()
    );
    assert_eq!(
        snapshot(&c, &this, "func_to_argset")?,
        "[[2, 0], [0, 1, 2], [0, 2]]"
    );
    assert_eq!(
        snapshot(&c, &this, "arg_to_funcset")?,
        "[[0, 1, 2], [1], [1, 2, 0]]"
    );
    let after = iter::items(&c, &attr::get(&c, &this, "func_to_argset")?)?;
    assert!(
        before
            .iter()
            .zip(&after)
            .all(|(a, b)| c.host.same_object(a, b))
    );
    run(&c, vec![this.clone(), Value::int(0), Value::List(vec![])])?;
    assert_eq!(
        snapshot(&c, &this, "func_to_argset")?,
        "[[], [0, 1, 2], [0, 2]]"
    );
    assert_eq!(
        snapshot(&c, &this, "arg_to_funcset")?,
        "[[1, 2], [1], [1, 2]]"
    );
    Ok(())
}
#[test]
fn missing_new_argument_retains_the_source_partial_mutations() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let this = tracker(&c)?;
    let error = run(
        &c,
        vec![
            this.clone(),
            Value::int(0),
            Value::List(vec![Value::int(99)]),
        ],
    )
    .unwrap_err();
    assert_eq!(
        bela_native::error::exception_class(&error),
        Some("IndexError")
    );
    assert_eq!(
        snapshot(&c, &this, "func_to_argset")?,
        "[[0, 1], [0, 1, 2], [0, 2]]"
    );
    assert_eq!(
        snapshot(&c, &this, "arg_to_funcset")?,
        "[[1, 2], [1], [1, 2]]"
    );
    Ok(())
}
