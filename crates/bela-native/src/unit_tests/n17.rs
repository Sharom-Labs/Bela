//! N17a composition checks; typed runtime codecs intentionally remain unchanged.
use crate::{Ctx, NativeHost, Value};
use bela_native_matrices::ops as owner;

#[test]
fn matrix_transport_and_relocated_operations_use_each_callers_context() {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let context = Ctx::new(&core, &NativeHost);
        let matrix = bela_core::matrix_data::Matrix::new(
            2,
            2,
            vec![
                core.integer(1),
                core.integer(2),
                core.integer(3),
                core.integer(4),
            ],
        );
        let value = owner::matrices::same(matrix.clone());
        assert!(crate::matrix_support::is_matrix_base(&context, &value));
        assert_eq!(
            crate::matrix_support::matrix_of(&context, &value)
                .unwrap()
                .data,
            matrix.data
        );
        let determinant = crate::matrix_support::run_op(
            &context,
            crate::find("MatrixBase.det").unwrap(),
            vec![value],
            vec![],
        )
        .unwrap();
        assert_eq!(determinant.to_expr().unwrap(), core.integer(-2));
        assert!(matches!(determinant, Value::Expr(_)));
    }
}
