use super::*;
use crate::op::{opt, pos, varkw};

#[test]
fn required_positional_shapes_agree_with_binding() {
    static PLAIN: Op = Op::function(
        "test",
        "test",
        &[pos("f", Ty::Any), pos("x", Ty::Any)],
        Ty::Any,
        |_, _| Ok(Value::None),
    );
    static OPTIONS: Op = Op::function(
        "test",
        "test",
        &[pos("f", Ty::Any), pos("x", Ty::Any), varkw("options")],
        Ty::Any,
        |_, _| Ok(Value::None),
    );
    for op in [&PLAIN, &OPTIONS] {
        for n in 0..5 {
            assert_eq!(
                required_positional_arity(op, n),
                bind_with::<&str>(op, n, |_| Ok(Value::None), []).is_ok()
            );
        }
    }
    static OPTIONAL: Op = Op::function(
        "test",
        "test",
        &[opt("x", Ty::Any, crate::op::Lit::None)],
        Ty::Any,
        |_, _| Ok(Value::None),
    );
    assert!(!required_positional_arity(&OPTIONAL, 0));
    assert!(!required_positional_arity(&OPTIONAL, 1));
}

#[test]
fn positional_fast_binding_preserves_defaults_and_failure_order() {
    static OP: Op = Op::function(
        "sample",
        "sample",
        &[
            pos("input", Ty::Any),
            opt("flag", Ty::Any, crate::Lit::Bool(true)),
            varkw("kw"),
        ],
        Ty::Any,
        |_, _| Ok(Value::None),
    );
    let bound = bind_with::<&str>(
        &OP,
        1,
        |i| {
            assert_eq!(i, 0);
            Ok(Value::int(7))
        },
        [],
    )
    .unwrap();
    assert!(matches!(bound.value(0), Value::Int(n) if n == Integer::from(7)));
    assert!(matches!(bound.value(1), Value::Bool(true)));
    assert!(bound.varkw.is_empty());
    let with_kw = bind_with(
        &OP,
        1,
        |_| Ok(Value::int(7)),
        [("flag", Value::Bool(false))],
    )
    .unwrap();
    assert!(matches!(with_kw.value(1), Value::Bool(false)));
    assert!(bind_with::<&str>(&OP, 0, |_| panic!("no argument to convert"), []).is_err());
    assert!(
        matches!(bind_with::<&str>(&OP, 1, |_| Err(type_error("conversion".into())), []),
            Err(NativeError::Core(Error::Type(msg))) if msg == "conversion")
    );
}

#[test]
fn wide_constructor_shapes_bind_all_slots() {
    static WIDE: Op = Op::function(
        "wide",
        "wide",
        &[
            pos("a0", Ty::Any),
            pos("a1", Ty::Any),
            pos("a2", Ty::Any),
            pos("a3", Ty::Any),
            pos("a4", Ty::Any),
            pos("a5", Ty::Any),
            pos("a6", Ty::Any),
            pos("a7", Ty::Any),
            pos("a8", Ty::Any),
            pos("a9", Ty::Any),
            pos("a10", Ty::Any),
            pos("a11", Ty::Any),
            pos("a12", Ty::Any),
            pos("a13", Ty::Any),
            pos("a14", Ty::Any),
            pos("a15", Ty::Any),
            opt("a16", Ty::Any, crate::Lit::None),
            opt("a17", Ty::Any, crate::Lit::Str("LU")),
        ],
        Ty::Any,
        |_, _| Ok(Value::None),
    );
    let args = bind_with(
        &WIDE,
        16,
        |i| Ok(Value::int(i as i64)),
        [("a17", Value::str("QR"))],
    )
    .unwrap();
    assert!(matches!(args.value(16), Value::None));
    assert!(matches!(args.value(17), Value::Str(s) if s.as_ref() == "QR"));
    for i in 0..16 {
        assert!(matches!(args.value(i), Value::Int(n) if n == Integer::from(i as i64)));
    }
    assert!(bind_with(&WIDE, 18, |_| Ok(Value::None), [("a17", Value::None)]).is_err());
    assert!(bind_with::<&str>(&WIDE, 15, |_| Ok(Value::None), []).is_err());
    assert!(bind_with::<&str>(&WIDE, 19, |_| Ok(Value::None), []).is_err());
}

#[test]
fn single_argument_with_literal_trailing_defaults() {
    static HELPER: Op = Op::function(
        "selector",
        "selector",
        &[
            pos("integral", Ty::Any),
            opt("degenerate", Ty::Any, crate::Lit::Bool(true)),
        ],
        Ty::Any,
        |_, _| Ok(Value::None),
    );
    assert_eq!(single_argument_slot(&HELPER, 1, &[]), Some(0));
    assert_eq!(single_argument_slot(&HELPER, 0, &["integral"]), Some(0));
    assert_eq!(single_argument_slot(&HELPER, 0, &[]), None);
    assert_eq!(single_argument_slot(&HELPER, 2, &[]), None);
    assert_eq!(single_argument_slot(&HELPER, 1, &["degenerate"]), None);
    assert_eq!(single_argument_slot(&HELPER, 0, &["degenerate"]), None);
}
