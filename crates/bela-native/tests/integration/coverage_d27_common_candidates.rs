//! Common-argument counts through the real registry without a Python runtime.
use bela_core::Context;
use bela_native::object::{attr, base, iter, repr, slot};
use bela_native::{Ctx, NativeHost, Result, Value};
fn run(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    let op = bela_native::find("FuncArgTracker.get_common_arg_candidates").unwrap();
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
#[test]
fn ordered_counts_cutoffs_and_duplicate_aliases() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let this = tracker(&c)?;
    for (args, cutoff, expected) in [
        (vec![0, 2], 0, "{1: 2, 2: 2}"),
        (vec![0, 2], 2, "{2: 2}"),
        (vec![0, 0], 0, "{}"),
        (vec![0, 0, 1], 0, "{0: 2, 1: 2}"),
    ] {
        let result = run(
            &c,
            vec![
                this.clone(),
                Value::List(args.into_iter().map(Value::int).collect()),
                Value::int(cutoff),
            ],
        )?;
        assert_eq!(repr::of(&c, &result)?, expected);
    }
    Ok(())
}
#[test]
fn empty_returns_fresh_defaultdict_with_callable_zero_factory() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let first = run(&c, vec![Value::None, Value::List(vec![])])?;
    let second = run(&c, vec![Value::None, Value::List(vec![])])?;
    assert_eq!(c.host.type_name(&first), "defaultdict");
    let factory = attr::get(&c, &first, "default_factory")?;
    assert!(
        !c.host
            .same_object(&factory, &attr::get(&c, &second, "default_factory")?)
    );
    assert_eq!(
        repr::of(&c, &base::construct(&c, &factory, vec![], vec![])?)?,
        "0"
    );
    assert_eq!(
        repr::of(&c, &slot::get_item(&c, &first, &Value::int(99))?)?,
        "0"
    );
    assert_eq!(slot::len(&c, &first)?, 1);
    assert_eq!(slot::len(&c, &second)?, 0);
    Ok(())
}
#[test]
fn truthy_empty_iterator_reports_maximum_value_error() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let iterator = iter::of(&c, &Value::List(vec![]))?;
    let error = run(&c, vec![Value::None, iterator]).unwrap_err();
    assert_eq!(
        bela_native::error::exception_class(&error),
        Some("ValueError")
    );
    assert_eq!(error.to_string(), "max() iterable argument is empty");
    Ok(())
}
