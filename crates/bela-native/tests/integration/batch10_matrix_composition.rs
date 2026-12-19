use std::sync::Arc;
use bela_core::Context;
use bela_native::indexed::item;
use bela_native::{self as native, Ctx, Host, NativeHost, Value};
use bela_native_matrix_support::{self as matrix_owner, MatrixClass, MatrixHost};
#[test]
fn matrix_slices_use_shared_normalization_and_extraction() {
    use native::shared::Shared;
    use bela_core::matrix_data::{Matrix, MatrixStorage};
    let c = Ctx::new(Context::global(), &NativeHost);
    let matrix = Matrix::new(3, 1, vec![c.core.one(), c.core.int(2), c.core.int(3)]);
    let carriers = [
        matrix_owner::values::from_arc(Arc::new((matrix.clone(), MatrixClass::MutableDense))),
        Value::Shared(
            Shared::new(
                "MutableDenseMatrix",
                MatrixStorage::new(matrix.clone(), true),
            )
            .object(),
        ),
        Value::Expr(bela_core::matrix_node::from_matrix(c.core, &matrix)),
    ];
    let tail = Value::Slice(Arc::new(native::slice::Slice {
        start: Value::int(1),
        stop: Value::None,
        step: Value::None,
        original: None,
    }));
    let reverse = Value::Slice(Arc::new(native::slice::Slice {
        start: Value::None,
        stop: Value::None,
        step: Value::int(-1),
        original: None,
    }));
    for value in carriers {
        let result = item(&c, &value, &Value::Tuple(vec![tail.clone(), Value::int(0)])).unwrap();
        let result = c.host.matrix(&result).unwrap();
        assert_eq!((result.rows, result.cols), (2, 1));
        assert_eq!(result.data, matrix.data[1..]);
        let reversed = item(
            &c,
            &value,
            &Value::Tuple(vec![reverse.clone(), Value::int(0)]),
        )
        .unwrap();
        assert_eq!(
            c.host.matrix(&reversed).unwrap().data,
            matrix.data.iter().rev().cloned().collect::<Vec<_>>()
        );
        let Value::List(flat) = item(&c, &value, &tail).unwrap() else {
            panic!("flat matrix slice is a list")
        };
        assert_eq!(flat.len(), 2);
        assert_eq!(c.sympify_expr(&flat[0]).unwrap(), c.core.int(2));
    }
}
#[test]
fn explicit_matrix_carriers_share_core_equality() {
    use native::shared::Shared;
    use bela_core::matrix_data::{Matrix, MatrixStorage};

    let core = Context::new();
    let zero = Matrix::zeros(&core, 3, 1);
    let owner = Shared::new("MutableDenseMatrix", MatrixStorage::new(zero.clone(), true));
    let carriers = [
        Value::Shared(owner.object()),
        matrix_owner::values::from_arc(std::sync::Arc::new((
            zero.clone(),
            MatrixClass::MutableDense,
        ))),
        Value::Expr(bela_core::matrix_node::from_matrix(&core, &zero)),
    ];
    let c = native::protocols::native_ctx();
    for left in &carriers {
        assert!(NativeHost.same_object(left, &left.clone()));
        assert_eq!(NativeHost.len_object(left).unwrap(), 3);
        assert_eq!(
            NativeHost.iter_items(left, false).unwrap().unwrap().len(),
            3
        );
        let transpose = native::object::attr::get(&c, left, "T").unwrap();
        let image = matrix_owner::comparison::image(&transpose)
            .unwrap()
            .unwrap();
        assert_eq!((image.rows, image.cols), (1, 3));
        for right in &carriers {
            assert!(NativeHost.eq(left, right).unwrap());
            let unequal = NativeHost.rich_compare("!=", left, right).unwrap();
            assert!(!NativeHost.truthy(&unequal).unwrap());
        }
    }
    owner.lock().unwrap().set(0, 0, core.one());
    assert!(!NativeHost.eq(&carriers[0], &carriers[1]).unwrap());
    assert!(!NativeHost.eq(&carriers[1], &carriers[0]).unwrap());
    let row = matrix_owner::values::from_arc(std::sync::Arc::new((
        Matrix::zeros(&core, 1, 3),
        MatrixClass::MutableDense,
    )));
    assert!(!NativeHost.eq(&row, &carriers[1]).unwrap());
}
#[test]
fn sparse_snapshot_keeps_explicit_class_even_when_zero() {
    let context = Context::new();
    let matrix = bela_core::matrix_data::Matrix {
        rows: 1,
        cols: 1,
        data: vec![context.integer(0)],
    };
    let value = matrix_owner::values::from_arc(std::sync::Arc::new((
        matrix,
        native::MatrixClass::ImmutableSparse,
    )));
    let expression = Ctx::new(&context, &NativeHost)
        .sympify_expr(&value)
        .unwrap();
    assert_eq!(
        bela_core::matrix_node::explicit_kind(&expression),
        Some(true)
    );
}
