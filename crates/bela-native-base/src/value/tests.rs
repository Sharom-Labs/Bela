use super::Value;

#[test]
fn primitive_nan_uses_python_spelling() {
    for number in [f64::NAN, -f64::NAN] {
        let value = Value::Float(number);
        assert_eq!(value.py_repr().unwrap(), "nan");
        assert_eq!(format!("{value:?}"), "nan");
        assert_eq!(Value::Tuple(vec![value]).py_repr().unwrap(), "(nan,)");
    }
}
