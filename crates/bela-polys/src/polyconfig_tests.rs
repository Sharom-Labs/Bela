use super::polyconfig::{Value, parse_configuration_value};

#[test]
fn environment_values_preserve_the_binding_grammar() {
    assert_eq!(parse_configuration_value("True"), Value::Bool(true));
    assert_eq!(parse_configuration_value("False"), Value::Bool(false));
    assert_eq!(parse_configuration_value("-17"), Value::Int(-17));
    assert_eq!(
        parse_configuration_value("\"hybrid\""),
        Value::Str("hybrid".into())
    );
    assert_eq!(parse_configuration_value(" 17 "), Value::Str(" 17 ".into()));
    assert_eq!(parse_configuration_value("true"), Value::Str("true".into()));
    assert_eq!(
        parse_configuration_value("9223372036854775808"),
        Value::Str("9223372036854775808".into())
    );
}
