use super::*;

#[test]
fn raw_none_is_one_literal_across_contexts() {
    let a = Context::new();
    let b = Context::new();
    let none = hold(&a, &Value::None).unwrap();
    assert_eq!(none, hold(&a, &Value::None).unwrap());
    let imported = b.import(&none).unwrap();
    assert!(bela_core::opaque::is_none(&imported));
    assert_eq!(bela_core::display::to_str(&imported), "None");
}

#[test]
fn raw_strings_are_data_not_parsed_expressions() {
    let c = Context::new();
    let value = hold(&c, &Value::str("x + 1")).unwrap();
    assert!(!bela_core::opaque::is_none(&value));
    assert_eq!(bela_core::display::to_str(&value), "x + 1");
    assert!(c.free_symbols(&value).is_empty());
}
