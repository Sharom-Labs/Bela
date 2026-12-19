use super::*;

#[test]
fn whitelist_is_closed_and_recursive() {
    assert!(export_safe(&Value::int(1)));
    assert!(export_safe(&Value::Tuple(vec![
        Value::str("a"),
        Value::Tuple(vec![Value::Float(1.5)])
    ])));
    assert!(!export_safe(&Value::Float(f64::NAN)));
    assert!(!export_safe(&Value::Tuple(vec![Value::List(vec![])])));
    let e = Value::Expr(bela_core::Context::global().integer(bela_core::Integer::from(15)));
    assert!(!export_safe(&e));
}

#[test]
fn numeric_keys_collide_as_in_python() {
    let (a, b, c) = (Value::int(1), Value::Float(1.0), Value::Bool(true));
    assert_eq!(hash(&a).unwrap(), hash(&b).unwrap());
    assert_eq!(hash(&a).unwrap(), hash(&c).unwrap());
    assert!(equal(&a, &b) && equal(&a, &c));
    let fifteen = Value::Expr(bela_core::Context::global().integer(bela_core::Integer::from(15)));
    assert_eq!(hash(&fifteen).unwrap(), hash(&Value::int(15)).unwrap());
    assert!(equal(&fifteen, &Value::int(15)));
}

#[test]
fn a_caught_panic_closes_the_content_scope() {
    // Left open, every later scope would count as nested and lose the errors
    // its comparisons raise.
    let panicked = std::panic::catch_unwind(|| content_scope(|| -> Result<()> { panic!("test") }));
    assert!(panicked.is_err());
    assert!(!in_scope());
}
