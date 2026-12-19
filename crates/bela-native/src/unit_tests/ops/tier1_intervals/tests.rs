use super::CLASS;
use crate::{Ctx, NativeHost, Result, Value, bind, find};

fn run(ctx: &Ctx<'_>, name: &str, values: Vec<Value>) -> Result<Value> {
    let op = find(name).unwrap();
    let args = bind(op, values, Vec::<(&str, Value)>::new())?;
    op.run(ctx, &args)
}

fn interval(ctx: &Ctx<'_>, start: Value, end: Value, valid: Value) -> Result<Value> {
    run(
        ctx,
        "_object_new",
        vec![
            Value::str(CLASS),
            Value::List(vec![
                Value::str("start"),
                Value::str("end"),
                Value::str("is_valid"),
            ]),
            Value::List(vec![start, end, valid]),
        ],
    )
}

#[test]
fn interval_descriptors_keep_their_aliases() {
    for name in [
        "Abs", "acos", "asin", "atan", "ceil", "exp", "floor", "log", "log10", "sinh", "sin",
        "cos", "sqrt", "acosh", "atanh", "cosh",
    ] {
        let short = format!("intervalmath.{name}");
        let qualified = format!("sympy.plotting.intervalmath.lib_interval.{name}");
        assert!(std::ptr::eq(
            find(&short).unwrap(),
            find(&qualified).unwrap()
        ));
    }
}

#[test]
fn named_field_codec_and_registered_repr_share_the_interval_owner() {
    let core = bela_core::Context::new();
    let ctx = Ctx::new(&core, &NativeHost);
    let source = interval(
        &ctx,
        Value::Float(-1.0),
        Value::Float(2.0),
        Value::Bool(true),
    )
    .unwrap();
    assert_eq!(source.py_repr().unwrap(), "interval(-1.000000, 2.000000)");
    let result = run(&ctx, "intervalmath.Abs", vec![source.clone()]).unwrap();
    assert_eq!(result.py_repr().unwrap(), "interval(0.000000, 2.000000)");
    assert_eq!(result.py_str().unwrap(), "[0.000000, 2.000000]");
    assert_eq!(source.py_repr().unwrap(), "interval(-1.000000, 2.000000)");
}

#[test]
fn registered_repr_decodes_fields_and_preserves_errors() {
    let core = bela_core::Context::new();
    let ctx = Ctx::new(&core, &NativeHost);
    let nonfinite = interval(
        &ctx,
        Value::Float(f64::NEG_INFINITY),
        Value::Float(f64::INFINITY),
        Value::None,
    )
    .unwrap();
    assert_eq!(nonfinite.py_repr().unwrap(), "interval(-inf, inf)");
    let invalid = interval(
        &ctx,
        Value::str("not a number"),
        Value::Float(1.0),
        Value::None,
    )
    .unwrap();
    assert!(invalid.py_repr().is_err());
    assert!(
        run(
            &ctx,
            "_object_new",
            vec![
                Value::str(CLASS),
                Value::List(vec![Value::str("start"), Value::str("end")]),
                Value::List(vec![Value::Float(0.0), Value::Float(1.0)]),
            ],
        )
        .is_err()
    );
}
