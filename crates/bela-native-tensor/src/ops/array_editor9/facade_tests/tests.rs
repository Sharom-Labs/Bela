use super::*;
use crate::class_identity::Identity;

#[test]
fn source_annotation_is_shared_metadata_and_survives_aliases() {
    let alias = Op::alias(
        &ARGE_DUNDER_INIT,
        "Alias.__init__",
        "example.Alias.__init__",
        "Alias",
    );
    assert_eq!(
        alias.signature_annotations,
        ARGE_DUNDER_INIT.signature_annotations
    );
    assert_eq!(
        alias.text_signature(),
        "($self, element, indices: 'list[int | None] | None' = None)"
    );
}

#[test]
fn argument_defaults_are_fresh_and_explicit_aliases_are_retained() {
    let c = crate::protocols::native_ctx();
    let make = |args: &[Value]| Identity::construct(&CLASS.identity(), &c, args, &[]).unwrap();
    let first = make(&[Value::int(2)]);
    let second = make(&[Value::int(2)]);
    let a = attr::get(&c, &first, "indices").unwrap();
    let b = attr::get(&c, &second, "indices").unwrap();
    assert_eq!(slot::len(&c, &a).unwrap(), 0);
    assert!(!c.host.same_object(&a, &b));
    let supplied = Value::Shared(list::new(vec![Value::None]).object());
    let argument = make(&[supplied.clone(), supplied.clone()]);
    assert!(
        c.host
            .same_object(&attr::get(&c, &argument, "element").unwrap(), &supplied)
    );
    assert!(
        c.host
            .same_object(&attr::get(&c, &argument, "indices").unwrap(), &supplied)
    );
    let text = attr::call(&c, &argument, "__str__", vec![]).unwrap();
    assert_eq!(c.host.to_str(&text).unwrap(), "_ArgE([None], [None])");
}
