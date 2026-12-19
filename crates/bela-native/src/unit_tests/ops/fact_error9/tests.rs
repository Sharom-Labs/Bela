use super::*;
use crate::object::base;

fn format(c: &Ctx<'_>, args: Value) -> Result<Value> {
    let obj = base::construct(
        c,
        &Value::ClassIdentity(super::super::fact_kb9::CLASS.identity()),
        vec![Value::None],
        vec![],
    )?;
    attr::set(c, &obj, "args", args)?;
    let bound = crate::bind(
        &INCONSISTENTASSUMPTIONS_DUNDER_STR,
        vec![obj],
        std::iter::empty::<(&str, Value)>(),
    )?;
    INCONSISTENTASSUMPTIONS_DUNDER_STR.run(c, &bound)
}

#[test]
fn native_format_and_exact_argument_count_errors() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let value = format(
        &c,
        Value::Tuple(vec![Value::int(1), Value::str("a"), Value::Bool(false)]),
    )
    .unwrap();
    assert!(matches!(value, Value::Str(s) if &*s == "1, a=False"));
    for n in [0, 1, 2, 4] {
        let error = format(&c, Value::Tuple(vec![Value::None; n])).unwrap_err();
        let expected = if n < 3 {
            format!("not enough values to unpack (expected 3, got {n})")
        } else {
            format!("too many values to unpack (expected 3, got {n})")
        };
        assert_eq!(crate::error_message(&error), expected);
    }
    let error = format(&c, Value::None).unwrap_err();
    assert_eq!(
        crate::error_message(&error),
        "cannot unpack non-iterable NoneType object"
    );
}
