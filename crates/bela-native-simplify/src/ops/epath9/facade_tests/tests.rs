use super::*;
fn run(c: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Result<Value> {
    op.run(
        c,
        &crate::bind(op, values, std::iter::empty::<(&str, Value)>())?,
    )
}
#[test]
fn standalone_parser_and_traversal() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let path = run(&c, &EPATH, vec![Value::str("/[::-1]")]).unwrap();
    let expr = Value::Tuple(vec![Value::int(1), Value::int(2), Value::int(3)]);
    let selected = run(&c, &SELECT, vec![path.clone(), expr.clone()]).unwrap();
    let selected = iter::items(&c, &selected).unwrap();
    assert_eq!(
        selected
            .iter()
            .map(|v| v.py_repr().unwrap())
            .collect::<Vec<_>>(),
        ["3", "2", "1"]
    );
    let rendered = run(&c, &REPR, vec![path.clone()]).unwrap();
    assert!(matches!(rendered, Value::Str(s) if s.as_ref() == "EPath('/[::-1]')"));
    let args = vec![Value::ClassIdentity(CLASS.identity()), path.clone()];
    let same = run(&c, &NEW, args).unwrap();
    assert!(c.host.same_object(&same, &path));
    let unicode = run(&c, &EPATH, vec![Value::str("/[١]")]).unwrap();
    let selected = run(&c, &SELECT, vec![unicode, expr]).unwrap();
    assert_eq!(
        iter::items(&c, &selected).unwrap()[0].py_repr().unwrap(),
        "2"
    );
}
#[test]
fn standalone_parser_errors() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    for (path, expected) in [
        ("/[", "expected ']', got EOL"),
        ("/", "empty selector"),
        ("/x y", "trailing characters in selector"),
    ] {
        let error = run(&c, &EPATH, vec![Value::str(path)]).unwrap_err();
        assert!(error.to_string().contains(expected), "{path}: {error}");
    }
}
#[test]
fn standalone_primitive_constructor_protocols() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let path = run(&c, &EPATH, vec![Value::str("/missing")]).unwrap();
    let inner = Value::Shared(list::new(vec![Value::int(1)]).object());
    let original = Value::Shared(list::new(vec![inner.clone()]).object());
    let result = run(
        &c,
        &APPLY,
        vec![path.clone(), original.clone(), Value::None],
    )
    .unwrap();
    assert!(!c.host.same_object(&original, &result));
    assert!(
        c.host
            .same_object(&iter::items(&c, &result).unwrap()[0], &inner)
    );
    let bytes = Value::Bytes(vec![0, 128, 255].into());
    let result = run(&c, &APPLY, vec![path.clone(), bytes, Value::None]).unwrap();
    assert!(matches!(result, Value::Bytes(b) if b.as_ref() == [0, 128, 255]));
    let selected = run(&c, &SELECT, vec![path.clone(), path]).unwrap();
    assert!(iter::items(&c, &selected).unwrap().is_empty());
    let ordered = crate::object::dict::new(crate::object::dict::Flavor::OrderedDict);
    crate::object::dict::set_item(&c, &ordered, Value::str("ba"), Value::int(0)).unwrap();
    let ordered = Value::Shared(ordered.object());
    let query = run(&c, &EPATH, vec![Value::str("/missing")]).unwrap();
    let rebuilt = run(&c, &APPLY, vec![query, ordered, Value::None]).unwrap();
    let state = crate::object::dict::of(&rebuilt).unwrap();
    assert!(matches!(
        crate::object::dict::flavor(&state).unwrap(),
        crate::object::dict::Flavor::OrderedDict
    ));
    // The C boundary follows CPython 3.14's OrderedDict dict-style repr.
    assert_eq!(rebuilt.py_repr().unwrap(), "OrderedDict({'b': 'a'})");
    assert_eq!(
        Value::str("\u{85}\u{200b}").py_repr().unwrap(),
        "'\\x85\\u200b'"
    );
    let long = Value::str(&"1".repeat(4301));
    assert!(
        integer(&c, &long)
            .unwrap_err()
            .to_string()
            .contains("value has 4301 digits")
    );
    assert!(integer(&c, &Value::str("\u{1c}2")).is_err());
}
#[test]
fn builtin_annotations_are_not_forward_references() {
    assert!(HASATTRS.signature_builtin_annotations);
    assert_eq!(HASATTRS.text_signature(), "($self, expr, attrs) -> bool");
    let alias = Op::alias(&HASATTRS, "other", "other", "Other");
    assert!(alias.signature_builtin_annotations);
}
