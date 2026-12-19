// native-module: skip
use super::*;
use crate::Host;

#[test]
fn immutable_matrix_iterator_yields_elements_not_constructor_arguments() {
    let core = bela_core::Context::new();
    let matrix = bela_core::matrix_data::Matrix::new(1, 2, vec![core.integer(3), core.integer(7)]);
    let expression = bela_core::matrix_node::from_matrix(&core, &matrix);
    let iterator = crate::NativeHost
        .iterator(&Value::Expr(expression))
        .unwrap();
    for expected in [3, 7] {
        let value = crate::NativeHost.next_object(&iterator).unwrap().unwrap();
        assert!(crate::NativeHost.eq(&value, &Value::int(expected)).unwrap());
    }
    assert!(crate::NativeHost.next_object(&iterator).unwrap().is_none());
}
