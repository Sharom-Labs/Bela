//! matrices / protocols object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::matrices::*;

#[test]
fn typed_arguments_and_native_matrix_results() {
    let c = Context::new();
    let p = call(
        &c,
        "Point2D",
        &[Value::List(vec![Value::Int(1), Value::Int(2)])],
        &[],
    )
    .unwrap();
    let matrix = call(
        &c,
        "geometry.translate",
        &[Value::Int(2), Value::Int(3)],
        &[],
    )
    .unwrap();
    assert!(matches!(matrix, Value::Matrix(_)));
    let out = method(&c, &p, "transform", &[matrix], &[]).unwrap();
    assert_eq!(
        to_expr(&c, &out).unwrap().unwrap().to_string(),
        "Point2D(3, 5)"
    );
    let out = method(
        &c,
        &p,
        "scale",
        &[Value::Int(2), Value::Int(3), Value::None],
        &[],
    )
    .unwrap();
    assert_eq!(
        to_expr(&c, &out).unwrap().unwrap().to_string(),
        "Point2D(2, 6)"
    );
}

#[test]
fn matrices_preserve_class_state_and_context() {
    let c = Context::new();
    let entries = Value::List((1..=4).map(Value::Int).collect());
    let value = call(&c, "Matrix", &[Value::Int(2), Value::Int(2), entries], &[]).unwrap();
    assert_eq!(value.type_name().unwrap(), "MutableDenseMatrix");
    let alias = value.clone();
    let copy = method(&c, &value, "copy", &[], &[]).unwrap();
    let immutable = method(&c, &value, "as_immutable", &[], &[]).unwrap();
    assert_eq!(immutable.type_name().unwrap(), "ImmutableDenseMatrix");
    assert!(matches!(
        method(&c, &value, "row_del", &[Value::Int(-1)], &[]).unwrap(),
        Value::None
    ));
    for (v, want) in [(&alias, 1), (&copy, 2), (&immutable, 2)] {
        assert!(matches!(method(&c,v,"rows",&[],&[]).unwrap(),Value::Int(n) if n==want));
    }
    assert!(matches!(
        method(&c, &value, "col_del", &[Value::Int(20)], &[]),
        Err(Error::Index(_))
    ));
    assert!(matches!(
        method(&c, &value, "cols", &[], &[]).unwrap(),
        Value::Int(2)
    ));
    let deleted = method(&c, &immutable, "row_del", &[Value::Int(0)], &[]).unwrap();
    assert!(matches!(
        method(&c, &deleted, "rows", &[], &[]).unwrap(),
        Value::Int(1)
    ));
    let joined = method(&c, &alias, "row_join", std::slice::from_ref(&alias), &[]).unwrap();
    assert!(matches!(
        method(&c, &joined, "cols", &[], &[]).unwrap(),
        Value::Int(4)
    ));
    let foreign = Context::new();
    let bad = Value::matrix(crate::matrix_data::Matrix::new(1, 1, vec![foreign.one()]));
    assert!(matches!(
        method(&c, &value, "row_join", &[bad], &[]),
        Err(Error::ContextMismatch)
    ));
}

#[test]
fn matrix_shape_preserves_dimension_value_types() {
    let c = Context::new();
    let value = call(
        &c,
        "Matrix",
        &[Value::List((1..=4).map(Value::Int).collect())],
        &[],
    )
    .unwrap();
    let reshaped = method(
        &c,
        &value,
        "reshape",
        &[Value::Bool(true), Value::Int(4)],
        &[],
    )
    .unwrap();
    let shape = method(&c, &reshaped, "shape", &[], &[]).unwrap();
    assert!(
        matches!(shape,Value::Tuple(v) if matches!(v[0],Value::Bool(true)) && matches!(v[1],Value::Int(4)))
    );
    let copy = method(&c, &reshaped, "copy", &[], &[]).unwrap();
    assert!(matches!(
        method(&c, &copy, "rows", &[], &[]).unwrap(),
        Value::Bool(true)
    ));
}

#[test]
fn indexing_slices_huge_integers_and_assignment_transactions() {
    let c = Context::new();
    let entries = Value::List((1..=4).map(Value::Int).collect());
    let matrix = call(&c, "Matrix", &[Value::Int(2), Value::Int(2), entries], &[]).unwrap();
    let alias = matrix.clone();
    let empty = call(
        &c,
        "Matrix",
        &[Value::Int(0), Value::Int(0), Value::List(vec![])],
        &[],
    )
    .unwrap();
    let invalid_slice = call(&c, "slice", &[Value::None, Value::None, Value::Int(0)], &[]).unwrap();
    assert!(matches!(
        method(&c, &empty, "__getitem__", &[invalid_slice], &[]),
        Err(Error::InvalidArgument(_))
    ));
    let reverse = call(
        &c,
        "slice",
        &[Value::None, Value::None, Value::Int(-1)],
        &[],
    )
    .unwrap();
    assert_eq!(reverse.type_name().unwrap(), "slice");
    assert!(
        matches!(method(&c,&matrix,"__getitem__",&[reverse],&[]).unwrap(),Value::List(v) if v.len()==4)
    );
    let huge = Value::integer(
        "10000000000000000000000000000000000000000000000"
            .parse()
            .unwrap(),
    );
    assert_eq!(huge.type_name().unwrap(), "int");
    assert!(matches!(
        method(&c, &matrix, "__getitem__", std::slice::from_ref(&huge), &[]),
        Err(Error::Index(_))
    ));
    let all = call(&c, "slice", &[Value::None], &[]).unwrap();
    assert!(
        matches!(method(&c,&all,"indices",&[huge],&[]).unwrap(),Value::Tuple(v) if matches!(&v[1],Value::BigInt(_)))
    );
    let key = Value::Tuple(vec![Value::Int(0), Value::Int(1)]);
    assert!(matches!(
        method(
            &c,
            &matrix,
            "__setitem__",
            &[key.clone(), Value::Int(9)],
            &[]
        )
        .unwrap(),
        Value::None
    ));
    assert_eq!(
        to_expr(&c, &method(&c, &alias, "__getitem__", &[key], &[]).unwrap()).unwrap(),
        Some(c.int(9))
    );
    let before = to_expr(&c, &matrix).unwrap();
    let blockkey = Value::Tuple(vec![all.clone(), all]);
    let bad = call(&c, "Matrix", &[Value::List(vec![Value::Int(1)])], &[]).unwrap();
    assert!(matches!(
        method(&c, &matrix, "__setitem__", &[blockkey.clone(), bad], &[]),
        Err(Error::Shape(_))
    ));
    assert_eq!(to_expr(&c, &alias).unwrap(), before);
    assert!(matches!(
        method(&c, &matrix, "__setitem__", &[blockkey, matrix.clone()], &[]).unwrap(),
        Value::None
    ));
}

#[test]
fn immutable_matrix_nonzero_iterators_own_data_and_share_cursors() {
    let c = Context::new();
    let matrix = call(
        &c,
        "ImmutableMatrix",
        &[Value::List(vec![
            Value::Int(0),
            Value::Int(1),
            Value::Int(2),
        ])],
        &[],
    )
    .unwrap();
    let iterator = method(&c, &matrix, "iter_values", &[], &[]).unwrap();
    assert_eq!(iterator.type_name().unwrap(), "map");
    let alias = iterator.clone();
    drop(matrix);
    let foreign = Context::new();
    assert!(matches!(
        next_value(&foreign, &iterator),
        Err(Error::ContextMismatch)
    ));
    assert!(matches!(next_value(&c, &alias).unwrap(), Some(Value::Expr(e)) if e == c.one()));
    assert!(matches!(next_value(&c, &iterator).unwrap(), Some(Value::Expr(e)) if e == c.int(2)));
    assert!(next_value(&c, &alias).unwrap().is_none());
    assert!(next_value(&c, &iterator).unwrap().is_none());
    let mutable = call(&c, "Matrix", &[Value::List(vec![Value::Int(1)])], &[]).unwrap();
    let live = method(&c, &mutable, "iter_values", &[], &[]).unwrap();
    assert!(matches!(next_value(&c, &live).unwrap(), Some(Value::Expr(e)) if e == c.one()));
}

#[test]
fn matrix_simplify_flags_share_native_scalar_array_and_self_truth() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let expanded = c
        .add([
            c.pow(&x, &c.int(2)).unwrap(),
            c.mul([c.int(2), x.clone()]).unwrap(),
            c.int(1),
        ])
        .unwrap();
    let factored = c.pow(&c.add([x, c.int(1)]).unwrap(), &c.int(2)).unwrap();
    let matrix = Value::matrix(crate::matrix_data::Matrix {
        rows: 2,
        cols: 2,
        data: vec![c.zero(), expanded, factored, c.zero()],
    });
    let empty_array = call(&c, "ImmutableDenseNDimArray", &[Value::List(vec![])], &[]).unwrap();
    for (flag, expected) in [
        (Value::Float(0.0), false),
        (Value::Complex(num_complex::Complex64::new(0.0, 1.0)), true),
        (empty_array, false),
        (matrix.clone(), true),
    ] {
        assert!(
            matches!(method(&c, &matrix, "is_symmetric", &[flag], &[]).unwrap(), Value::Bool(b) if b == expected)
        );
    }
}

#[test]
fn matrix_simplify_truth_errors_precede_rectangular_shape_short_circuit() {
    let c = Context::new();
    let matrix = Value::matrix(crate::matrix_data::Matrix {
        rows: 0,
        cols: 3,
        data: vec![],
    });
    let symbolic_range = call(
        &c,
        "Range",
        &[Value::Int(0), Value::Expr(c.symbol("n"))],
        &[],
    )
    .unwrap();
    for name in ["is_symmetric", "is_anti_symmetric"] {
        assert_eq!(
            method(
                &c,
                &matrix,
                name,
                std::slice::from_ref(&symbolic_range),
                &[]
            )
            .unwrap_err(),
            Error::InvalidArgument("cannot tell if Range is null or not".into())
        );
        assert_eq!(
            method(&c, &matrix, name, &[Value::NotImplemented], &[]).unwrap_err(),
            Error::Type("NotImplemented should not be used in a boolean context".into())
        );
        let iterator = iter_value(&c, &Value::List(vec![Value::Int(7)])).unwrap();
        assert!(matches!(
            method(&c, &matrix, name, std::slice::from_ref(&iterator), &[]).unwrap(),
            Value::Bool(false)
        ));
        assert!(matches!(
            next_value(&c, &iterator).unwrap(),
            Some(Value::Int(7))
        ));
    }
}

#[test]
fn matrix_comparisons_preserve_sparse_class_and_inequality_binding_kinds() {
    let c = Context::new();
    let data = Value::List(vec![Value::List(vec![Value::Int(1)])]);
    let dense = call(&c, "Matrix", std::slice::from_ref(&data), &[]).unwrap();
    let sparse = call(&c, "MutableSparseMatrix", std::slice::from_ref(&data), &[]).unwrap();
    let immutable = call(&c, "ImmutableSparseMatrix", &[data], &[]).unwrap();
    assert_eq!(sparse.type_name().unwrap(), "MutableSparseMatrix");
    assert_eq!(
        immutable.frozen().unwrap().type_name().unwrap(),
        "ImmutableSparseMatrix"
    );
    assert!(matches!(
        method(&c, &dense, "__eq__", std::slice::from_ref(&sparse), &[]).unwrap(),
        Value::Bool(true)
    ));
    assert!(matches!(
        method(&c, &Value::List(vec![dense]), "count", &[sparse], &[]).unwrap(),
        Value::Int(1)
    ));
    assert!(matches!(
        method(&c, &immutable, "__ne__", &[Value::Int(1)], &[]).unwrap(),
        Value::Bool(true)
    ));
    assert!(matches!(
        method(&c, &immutable, "__eq__", &[Value::Int(1)], &[]).unwrap(),
        Value::NotImplemented
    ));
    let mutable = call(&c, "Matrix", &[Value::List(vec![])], &[]).unwrap();
    assert!(matches!(
        method(&c, &mutable, "__ne__", &[Value::Int(1)], &[]).unwrap(),
        Value::NotImplemented
    ));
    assert_eq!(
        method(
            &c,
            &mutable,
            "__ne__",
            &[],
            &[("other".into(), Value::Int(1))]
        )
        .unwrap_err(),
        Error::Type("wrapper __ne__() takes no keyword arguments".into())
    );
}

#[test]
fn immutable_matrix_literals_are_native_typed_values_without_python_registration() {
    let c = Context::new();
    let other = Context::new();
    let empty = Value::expression(bela_core::matrix_node::from_matrix(
        &c,
        &crate::matrix_data::Matrix {
            rows: 0,
            cols: 2,
            data: vec![],
        },
    ));
    assert_eq!(validate(&other, &empty), Err(Error::ContextMismatch));
    assert_eq!(
        validate(&other, &empty.frozen().unwrap()),
        Err(Error::ContextMismatch)
    );
    bela_matrix::install();
    bela_matrices::install();
    bela_parsing::sympy::install();
    bela_core::ext::by_name::register(crate::call);
    let expr =
        bela_parsing::sympy::parse_expr(&c, "ImmutableSparseMatrix([[1, 0], [0, 2]])").unwrap();
    assert_eq!(
        bela_matrices::expressions::class(&expr),
        Some(bela_matrices::expressions::MatClass::ImmutableSparseMatrix)
    );
    let value = Value::expression(expr);
    assert_eq!(value.type_name().unwrap(), "ImmutableSparseMatrix");
    assert_eq!(
        bela_matrices::expressions::class(&to_expr(&c, &value).unwrap().unwrap()),
        Some(bela_matrices::expressions::MatClass::ImmutableSparseMatrix)
    );
    let false_data = Value::List(vec![Value::List(vec![Value::Bool(false)])]);
    let sparse = call(&c, "SparseMatrix", std::slice::from_ref(&false_data), &[]).unwrap();
    let dense = call(&c, "Matrix", &[false_data], &[]).unwrap();
    assert!(matches!(
        method(&c, &sparse, "__eq__", &[dense], &[]).unwrap(),
        Value::Bool(false)
    ));
}

#[test]
fn matrix_selection_preserves_class_and_uses_extract_masks_only_after_scalar_fallback() {
    let c = Context::new();
    let all = Value::Slice(Box::new([Value::None, Value::None, Value::None]));
    for name in [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ] {
        for (rows, cols) in [(0, 2), (2, 0), (2, 3), (1, 1)] {
            let cells = (0..rows * cols).map(Value::Int).collect();
            let matrix = call(
                &c,
                name,
                &[Value::Int(rows), Value::Int(cols), Value::List(cells)],
                &[],
            )
            .unwrap();
            for key in [
                Value::Tuple(vec![all.clone(), all.clone()]),
                Value::Tuple(vec![Value::List(vec![]), all.clone()]),
            ] {
                let selected = method(&c, &matrix, "__getitem__", &[key], &[]).unwrap();
                assert_eq!(selected.type_name().unwrap(), name);
            }
            if rows > 0 && cols > 0 {
                let key = Value::Tuple(vec![Value::Bool(false), all.clone()]);
                let selected = method(&c, &matrix, "__getitem__", &[key], &[]).unwrap();
                let Value::Matrix(m) = selected else {
                    panic!("matrix selection")
                };
                assert_eq!(m.snapshot().unwrap().rows, 0);
                assert_eq!(
                    method(&c, &matrix, "row", &[Value::Bool(false)], &[])
                        .unwrap()
                        .type_name()
                        .unwrap(),
                    name
                );
                let key = Value::Tuple(vec![Value::Bool(false), Value::Bool(false)]);
                assert!(matches!(
                    method(&c, &matrix, "__getitem__", &[key], &[]).unwrap(),
                    Value::Expr(_)
                ));
            } else {
                assert_eq!(
                    method(&c, &matrix, "__getitem__", &[Value::None], &[]).unwrap_err(),
                    Error::Type("list indices must be integers or slices, not NoneType".into())
                );
            }
        }
        let nested = Value::List(vec![Value::List(vec![]), Value::List(vec![])]);
        let matrix = call(&c, name, &[nested], &[]).unwrap();
        let Value::Matrix(m) = matrix else {
            panic!("matrix constructor")
        };
        assert_eq!(
            m.snapshot().unwrap().rows,
            if name.contains("Sparse") { 0 } else { 2 }
        );
    }
}

#[test]
fn matrix_unary_transforms_and_conversion_retain_sparse_class_and_copy_storage() {
    use std::sync::Arc;
    let c = Context::new();
    for name in [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ] {
        for (rows, cols) in [(0, 3), (2, 0), (2, 3)] {
            let cells = (0..rows * cols).map(Value::Int).collect();
            let matrix = call(
                &c,
                name,
                &[Value::Int(rows), Value::Int(cols), Value::List(cells)],
                &[],
            )
            .unwrap();
            let immutable_name = if name.contains("Sparse") {
                "ImmutableSparseMatrix"
            } else {
                "ImmutableDenseMatrix"
            };
            let mutable_name = if name.contains("Sparse") {
                "MutableSparseMatrix"
            } else {
                "MutableDenseMatrix"
            };
            for (method_name, expected) in [
                ("copy", name),
                ("transpose", name),
                ("T", name),
                ("conjugate", name),
                ("C", name),
                ("adjoint", name),
                ("H", name),
                ("as_mutable", mutable_name),
                ("as_immutable", immutable_name),
            ] {
                let result = method(&c, &matrix, method_name, &[], &[]).unwrap();
                assert_eq!(result.type_name().unwrap(), expected);
                let Value::Matrix(m) = &matrix else {
                    panic!("matrix")
                };
                let Value::Matrix(r) = &result else {
                    panic!("matrix result")
                };
                if method_name == "copy" && !m.mutable {
                    assert!(Arc::ptr_eq(m, r));
                } else {
                    assert!(!Arc::ptr_eq(m, r));
                }
                let result_matrix = r.snapshot().unwrap();
                if matches!(method_name, "transpose" | "T" | "adjoint" | "H") {
                    assert_eq!(
                        (result_matrix.rows, result_matrix.cols),
                        (cols as usize, rows as usize)
                    );
                } else {
                    assert_eq!(result_matrix, m.snapshot().unwrap());
                }
                assert_eq!(result.frozen().unwrap().type_name().unwrap(), expected);
            }
        }
    }
    let matrix = call(
        &c,
        "SparseMatrix",
        &[
            Value::Int(1),
            Value::Int(1),
            Value::List(vec![Value::Int(2)]),
        ],
        &[],
    )
    .unwrap();
    let copy = method(&c, &matrix, "copy", &[], &[]).unwrap();
    let Value::Matrix(m) = &matrix else {
        panic!("matrix")
    };
    m.lock().unwrap().set(0, 0, c.int(9));
    let Value::Matrix(copied) = copy else {
        panic!("copied matrix")
    };
    assert_eq!(copied.snapshot().unwrap().get(0, 0), &c.int(2));
}
