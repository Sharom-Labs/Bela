//! N17b owner transport against the frozen legacy representation contracts.
use crate::{Host, NativeHost, Value};
use std::sync::Arc;
use bela_core::matrix_data::Matrix;
use bela_native_matrix_support::{MatrixClass as New, values};

#[test]
fn owner_result_reader_preserves_every_legacy_class_and_representation() {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        for class in [
            New::Receiver,
            New::MutableDense,
            New::MutableSparse,
            New::ImmutableDense,
            New::ImmutableSparse,
            New::ReceiverMutable,
        ] {
            for (rows, cols, data, text) in [
                (0, 3, vec![], "Matrix(0, 3, [])"),
                (
                    1,
                    2,
                    vec![core.integer(0), core.integer(7)],
                    "Matrix([[0, 7]])",
                ),
            ] {
                let matrix = Matrix { rows, cols, data };
                let truth = !matrix.data.is_empty();
                let sparse = matches!(class, New::MutableSparse | New::ImmutableSparse);
                let expected = if sparse {
                    bela_core::matrix_node::from_matrix_sparse(&core, &matrix)
                } else {
                    bela_core::matrix_node::from_matrix(&core, &matrix)
                };
                let global = bela_core::Context::global();
                let mut imported = matrix.clone();
                for cell in &mut imported.data {
                    *cell = global.import(cell).unwrap();
                }
                let dense = bela_core::matrix_node::from_matrix(global, &imported);
                let repr = bela_core::display::to_str_checked(&dense).unwrap();
                let mro = match class {
                    New::ImmutableDense | New::ImmutableSparse => {
                        bela_printing::mro::mro_of_matrix(if sparse {
                            bela_matrices::MatClass::ImmutableSparseMatrix
                        } else {
                            bela_matrices::MatClass::ImmutableDenseMatrix
                        })
                    }
                    New::MutableSparse => vec![
                        "MutableSparseMatrix",
                        "SparseRepMatrix",
                        "MutableRepMatrix",
                        "RepMatrix",
                        "MatrixBase",
                    ],
                    _ => vec![
                        "MutableDenseMatrix",
                        "DenseMatrix",
                        "MutableRepMatrix",
                        "RepMatrix",
                        "MatrixBase",
                    ],
                };
                let value = values::of(matrix, class);
                assert_eq!(text, value.py_str().unwrap());
                assert_eq!(repr, value.py_repr().unwrap());
                assert_eq!(mro, crate::object::value::mro(&value));
                let class_view = crate::object::value::attribute(
                    &crate::Ctx::new(&core, &NativeHost),
                    &value,
                    "__class__",
                )
                .unwrap()
                .unwrap();
                let Value::Class(class_name) = class_view else {
                    panic!("matrix nominal class")
                };
                assert_eq!(&*class_name, mro[0]);
                assert_eq!(NativeHost.type_name(&value), mro[0]);
                assert_eq!(NativeHost.truthy(&value).unwrap(), truth);
                assert_eq!(
                    crate::context::native_sympify(&core, &value).unwrap(),
                    expected
                );
                assert!(value.to_expr().is_none());
                let Value::Payload(p) = &value else {
                    panic!("owner transport")
                };
                assert_eq!((p.descriptor().spec().protocols.c_kind)(p), 5);
                assert!((p.descriptor().spec().runtime_free)(p));
                assert!(std::ptr::eq(p.descriptor(), values::MATRIX.descriptor()));
            }
        }
    }
}

#[test]
fn consuming_codec_transfers_the_original_arc_without_an_extra_owner() {
    let core = bela_core::Context::new();
    let original = Arc::new((
        Matrix {
            rows: 1,
            cols: 1,
            data: vec![core.integer(3)],
        },
        New::Receiver,
    ));
    let value = values::from_arc(original.clone());
    assert_eq!(Arc::strong_count(&original), 2);
    let taken = values::MATRIX.into_arc(value).unwrap();
    assert!(Arc::ptr_eq(&original, &taken));
    assert_eq!(Arc::strong_count(&original), 2);
}

#[test]
fn sparse_snapshot_keeps_explicit_class_even_when_zero() {
    let context = bela_core::Context::new();
    let matrix = Matrix {
        rows: 1,
        cols: 1,
        data: vec![context.integer(0)],
    };
    let value = values::of(matrix, New::ImmutableSparse);
    let expression = crate::context::native_sympify(&context, &value).unwrap();
    assert_eq!(
        bela_core::matrix_node::explicit_kind(&expression),
        Some(true)
    );
}

#[test]
fn retained_storage_and_live_iterator_keep_the_original_owner() {
    use bela_core::matrix_data::MatrixStorage;
    use bela_native_matrix_support::MatrixHost as _;
    let core = bela_core::Context::new();
    let state = crate::shared::Shared::new(
        "MutableDenseMatrix",
        MatrixStorage::new(
            Matrix {
                rows: 1,
                cols: 2,
                data: vec![core.integer(1), core.integer(2)],
            },
            true,
        ),
    );
    let representation = state.lock().unwrap().representation.clone().unwrap();
    let object = state.object();
    let identity = object.identity();
    let value = Value::Shared(object.clone());
    assert_eq!(object.protocols().unwrap().name, "matrix");
    assert_eq!(NativeHost.matrix(&value).unwrap().data[0], core.integer(1));
    let iterator = NativeHost.iterator(&value).unwrap();
    assert_eq!(
        NativeHost.next_item(&iterator).unwrap().unwrap().as_expr(),
        Some(&core.integer(1))
    );
    state.lock().unwrap().set(0, 1, core.integer(9));
    assert_eq!(
        NativeHost.next_item(&iterator).unwrap().unwrap().as_expr(),
        Some(&core.integer(9))
    );
    assert!(NativeHost.next_item(&iterator).unwrap().is_none());
    assert_eq!(identity, object.identity());
    assert!(Arc::ptr_eq(
        &representation,
        state.lock().unwrap().representation.as_ref().unwrap()
    ));
    assert_eq!(
        NativeHost
            .get_attr(&value, "cols")
            .unwrap()
            .py_str()
            .unwrap(),
        "2"
    );
    assert!(NativeHost.supports_iteration(&value).unwrap());
}

#[test]
fn owner_error_packets_keep_classes_arguments_and_non_core_matching() {
    use bela_core::matrix_data::MatrixError as M;
    for (source, class, args) in [
        (M::NonSquare(String::new()), "NonSquareMatrixError", 0),
        (M::Shape(String::new()), "ShapeError", 0),
        (
            M::NonInvertible(String::new()),
            "NonInvertibleMatrixError",
            0,
        ),
        (
            M::NonPositiveDefinite(String::new()),
            "NonPositiveDefiniteMatrixError",
            0,
        ),
        (M::Matrix(String::new()), "MatrixError", 0),
        (M::Value(String::new()), "ValueError", 1),
        (M::Type(String::new()), "TypeError", 1),
        (M::Index(String::new()), "IndexError", 1),
        (M::NotImplemented(String::new()), "NotImplementedError", 1),
        (M::NonSquare("bad".into()), "NonSquareMatrixError", 1),
        (M::Shape("bad".into()), "ShapeError", 1),
        (
            M::NonInvertible("bad".into()),
            "NonInvertibleMatrixError",
            1,
        ),
        (M::Value("bad".into()), "ValueError", 1),
        (M::Type("bad".into()), "TypeError", 1),
        (M::Index("bad".into()), "IndexError", 1),
        (
            M::NonPositiveDefinite("bad".into()),
            "NonPositiveDefiniteMatrixError",
            1,
        ),
        (M::Matrix("bad".into()), "MatrixError", 1),
        (M::NotImplemented("bad".into()), "NotImplementedError", 1),
        (
            M::PrecisionExhausted(String::new()),
            "PrecisionExhausted",
            0,
        ),
    ] {
        let expected = bela_native_matrix_support::errors::matrix_message(&source);
        let error: crate::NativeError = source.into();
        assert!(!matches!(error, crate::NativeError::Core(_)));
        assert_eq!(crate::exception_class(&error), Some(class));
        assert_eq!(crate::error_message(&error), expected);
        let packet = &crate::error::deferred_ref(&error).unwrap().packet;
        let crate::NativeError::Raised { args: actual, .. } = packet else {
            panic!("explicit owner packet")
        };
        assert_eq!(actual.len(), args);
    }
}

#[test]
fn polymatrix_shared_record_retains_full_usize_dimensions() {
    let core = bela_core::Context::new();
    let c = crate::Ctx::new(&core, &NativeHost);
    for (rows, cols) in [(usize::MAX, 0), (0, usize::MAX)] {
        let matrix = bela_polytools::polymatrix::PolyMatrix {
            rows,
            cols,
            gens: vec![],
            dom: bela_polys::domain::Dom::ZZ,
            data: vec![],
        };
        let record = crate::ops::risch_values::matrix_value(&core, matrix);
        let restored = crate::ops::risch_values::matrix(&c, &record).unwrap();
        assert_eq!((restored.rows, restored.cols), (rows, cols));
        assert!(matches!(record, Value::RuntimeObject(_)));
    }
}

#[test]
fn cell_snapshot_transfers_original_vector_and_full_usize_dimensions() {
    use bela_native_matrix_support::snapshots::CELLS;
    let cells = vec![Value::int(7), Value::str("retained cell")];
    let original = cells.as_ptr();
    let value = CELLS.value(Arc::new(Some((1, 2, cells))));
    let (_, _, restored) = Arc::unwrap_or_clone(CELLS.into_arc(value).unwrap()).unwrap();
    assert_eq!(original, restored.as_ptr());
    for dimensions in [(usize::MAX, 0), (0, usize::MAX)] {
        let value = CELLS.value(Arc::new(Some((dimensions.0, dimensions.1, vec![]))));
        let (rows, cols, cells) = Arc::unwrap_or_clone(CELLS.into_arc(value).unwrap()).unwrap();
        assert_eq!((rows, cols), dimensions);
        assert!(cells.is_empty());
    }
}

#[test]
fn expression_item_routes_remain_after_class_subscription() {
    use bela_tensor::array::{Array, Storage, snapshot::Class};
    bela_engine::install_all();
    let core = bela_core::Context::new();
    let c = crate::Ctx::new(&core, &NativeHost);
    let cells: Vec<_> = (0..4).map(|i| core.integer(i)).collect();
    let key = Value::Tuple(vec![Value::int(1), Value::int(0)]);
    for (storage, class) in [
        (Storage::Dense(cells.clone()), Class::ImmutableDense),
        (
            Storage::Sparse(cells.iter().cloned().enumerate().collect()),
            Class::ImmutableSparse,
        ),
    ] {
        let expression = bela_tensor::array::expr::pack(
            &core,
            Array {
                shape: vec![2, 2],
                storage,
            },
        )
        .unwrap();
        let value = Value::Expr(expression);
        // This probe runs before class subscription. In particular it must not
        // consume borrowed Python tuples as if they were scalar integer keys.
        assert!(crate::payload::item(&c, &value, &key).is_none());
        // The native fallback still selects the existing tensor owner route.
        let result = crate::indexed::item(&c, &value, &key).unwrap();
        assert!(matches!(result, Value::Expr(e) if e == cells[2]));

        // Retained payloads still use their original direct item slot.
        let array = crate::arrays::ArrayValue::from_cells(
            vec![2, 2],
            cells.clone(),
            class.sparse().then(|| (0..cells.len()).collect()),
            class,
            false,
        )
        .unwrap();
        let value = bela_native_tensor_support::value(Arc::new(array));
        let result = crate::payload::item(&c, &value, &key).unwrap().unwrap();
        assert!(matches!(result, Value::Expr(e) if e == cells[2]));
    }
}

#[test]
fn retained_polynomial_matrix_imports_generators_into_the_calling_context() {
    use crate::ops::risch_values::{matrix, matrix_value};
    use bela_core::Context;
    use bela_polytools::prelude::*;

    let record = {
        let source = Context::new();
        let x = source.symbol("x");
        let expression = source.add_(vec![x.clone(), source.one()]);
        let matrix = source.pm_from_exprs(1, 1, &[expression], &[x]).unwrap();
        matrix_value(&source, matrix)
    };
    let target = Context::new();
    let context = crate::Ctx::new(&target, &NativeHost);
    let imported = matrix(&context, &record).unwrap();
    assert!(imported.gens.iter().all(|g| target.owns(g)));
    assert!(
        imported
            .data
            .iter()
            .flat_map(|p| &p.gens)
            .all(|g| target.owns(g))
    );
    let values = target.pm_exprs(&imported);
    assert!(values.iter().all(|e| target.owns(e)));
    assert_eq!(
        values,
        vec![target.add_(vec![target.symbol("x"), target.one()])]
    );
}

#[test]
fn scalar_products_bind_native_carriers_to_the_existing_kernel() {
    use crate::{
        Ctx, MatrixHost,
        ops::polys::elements::operators::{Arith, binary},
        shared::Shared,
    };
    use bela_core::{Context, matrix_data::MatrixStorage};

    let c = Ctx::new(Context::global(), &NativeHost);
    let data = Matrix::new(2, 1, vec![c.core.one(), c.core.int(2)]);
    let carriers = [
        values::from_arc(Arc::new((data.clone(), New::MutableDense))),
        Value::Shared(
            Shared::new("MutableDenseMatrix", MatrixStorage::new(data.clone(), true)).object(),
        ),
        Value::Expr(bela_core::matrix_node::from_matrix(c.core, &data)),
    ];
    let scalar = Value::Expr(c.core.int(-1));
    for matrix in carriers {
        for product in [
            binary(&c, Arith::Mul, &scalar, &matrix).unwrap(),
            binary(&c, Arith::Mul, &matrix, &scalar).unwrap(),
        ] {
            let actual = c.host.matrix(&product).unwrap();
            assert_eq!((actual.rows, actual.cols), (2, 1));
            assert_eq!(actual.data, vec![c.core.int(-1), c.core.int(-2)]);
            assert_eq!(values::matrix_kind(&product), values::matrix_kind(&matrix));
        }
        assert_eq!(c.host.matrix(&matrix).unwrap().data, data.data);
    }
}
