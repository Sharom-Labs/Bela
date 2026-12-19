use super::*;

#[test]
fn immutable_tuple_literals_keep_their_container_and_signature() {
    const DEFAULT: Lit = Lit::Tuple(&[Lit::Str("t"), Lit::Str("s")]);
    assert_eq!(DEFAULT.repr(), "('t', 's')");
    let Value::Tuple(values) = DEFAULT.value() else {
        panic!("tuple default");
    };
    assert!(matches!(&values[..], [Value::Str(t), Value::Str(s)] if &**t == "t" && &**s == "s"));
    assert_eq!(Lit::Tuple(&[Lit::Int(1)]).repr(), "(1,)");
    assert_eq!(Lit::Tuple(&[]).repr(), "()");
}

#[test]
fn published_signatures_do_not_restrict_forwarded_arguments() {
    static OP: Op = Op::function(
        "wrapper",
        "wrapper",
        &[
            pos("reg", Ty::Any),
            varargs("args", Ty::Any),
            varkw("kwargs"),
        ],
        Ty::Any,
        |_, _| Ok(Value::None),
    )
    .published_signature("(reg)");
    assert_eq!(OP.text_signature(), "(reg)");
    let bound = crate::bind(
        &OP,
        vec![Value::int(1), Value::int(2)],
        [("parameter", Value::str("u"))],
    )
    .unwrap();
    assert_eq!(bound.varargs.len(), 1);
    assert_eq!(bound.varkw.len(), 1);
}

#[test]
fn aliases_preserve_source_frame_transport() {
    static BASE: Op = Op::method(
        "Frame.method",
        "Frame.method",
        "Frame",
        &[pos("self", Ty::Any)],
        Ty::Any,
        |_, _| Ok(Value::None),
    )
    .source_frame();
    static ALIAS: Op = Op::alias(&BASE, "Alias.method", "Alias.method", "Alias");
    assert!(ALIAS.source_frame);
    assert!(ALIAS.borrow_objects);
    assert_eq!(ALIAS.text_signature(), BASE.text_signature());
}

#[test]
fn variadic_method_receiver_is_not_a_dollar_named_parameter() {
    static OP: Op = Op::method(
        "DFM_dummy.__init__",
        "sympy.polys.matrices.dfm.DFM.__init__",
        "DFM_dummy",
        &[varargs("args", Ty::Any), varkw("kwargs")],
        Ty::Any,
        |_, _| Ok(Value::None),
    );
    assert_eq!(OP.text_signature(), "(*args, **kwargs)");
}
