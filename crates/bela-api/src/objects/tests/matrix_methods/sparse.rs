//! matrices / sparse object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::matrices::*;

#[test]
fn sparse_symbolic_indexing_keeps_parent_class_and_distinguishes_builtin_indices() {
    let c = Context::new();
    let matrix = call(
        &c,
        "SparseMatrix",
        &[
            Value::Int(2),
            Value::Int(2),
            Value::List(vec![Value::Int(1); 4]),
        ],
        &[],
    )
    .unwrap();
    let symbol = Value::expression(c.symbol("i"));
    let key = |v| Value::Tuple(vec![symbol.clone(), v]);
    let selected = method(
        &c,
        &matrix,
        "__getitem__",
        &[key(Value::expression(c.int(-1)))],
        &[],
    )
    .unwrap();
    let Value::Expr(e) = selected else {
        panic!("symbolic matrix element")
    };
    assert_eq!(
        bela_matrices::expressions::class(&e.args()[0]),
        Some(bela_matrices::expressions::MatClass::ImmutableSparseMatrix)
    );
    assert_eq!(e.args()[2], c.int(-1));
    assert_eq!(
        method(&c, &matrix, "__getitem__", &[key(Value::Int(-1))], &[]).unwrap_err(),
        Error::InvalidArgument("index out of boundary".into())
    );
    assert_eq!(
        method(&c, &matrix, "__getitem__", &[key(Value::Bool(true))], &[]).unwrap_err(),
        Error::Index("indices out of range".into())
    );
    assert!(matches!(
        method(&c, &matrix, "__getitem__", &[key(Value::Float(1.0))], &[]).unwrap(),
        Value::Expr(_)
    ));
}

#[test]
fn sparse_nonzero_iterators_retain_storage_share_cursors_and_preserve_domain() {
    let c = Context::new();
    let other = Context::new();
    for name in ["MutableSparseMatrix", "ImmutableSparseMatrix"] {
        let iterator = {
            let matrix = call(
                &c,
                name,
                &[
                    Value::Int(1),
                    Value::Int(2),
                    Value::List(vec![Value::Int(2), Value::Int(3)]),
                ],
                &[],
            )
            .unwrap();
            method(&c, &matrix, "iter_values", &[], &[]).unwrap()
        };
        assert_eq!(iterator.type_name().unwrap(), "map");
        let alias = method(&c, &iterator, "__iter__", &[], &[]).unwrap();
        assert_eq!(
            next_value(&other, &iterator).unwrap_err(),
            Error::ContextMismatch
        );
        assert!(
            matches!(next_value(&c, &iterator).unwrap(), Some(Value::Expr(e)) if e == c.int(2))
        );
        assert!(matches!(next_value(&c, &alias).unwrap(), Some(Value::Expr(e)) if e == c.int(3)));
        assert!(next_value(&c, &iterator).unwrap().is_none());
        assert!(next_value(&c, &alias).unwrap().is_none());
        let matrix = call(
            &c,
            name,
            &[
                Value::Int(1),
                Value::Int(2),
                Value::List(vec![Value::expression(c.symbol("x")), Value::Int(0)]),
            ],
            &[],
        )
        .unwrap();
        let selected = method(&c, &matrix, "col", &[Value::Int(1)], &[]).unwrap();
        let empty = method(&c, &selected, "iter_values", &[], &[]).unwrap();
        assert_eq!(empty.type_name().unwrap(), "generator");
        assert!(next_value(&c, &empty).unwrap().is_none());
        let float = call(
            &c,
            name,
            &[
                Value::Int(1),
                Value::Int(1),
                Value::List(vec![Value::Float(0.0)]),
            ],
            &[],
        )
        .unwrap();
        let adjoint = method(&c, &float, "adjoint", &[], &[]).unwrap();
        assert!(
            matches!(method(&c,&adjoint,"values",&[],&[]).unwrap(),Value::List(values) if values.is_empty())
        );
    }
}

#[test]
fn sparse_assignment_failed_slice_promotes_domain_and_detaches_existing_views() {
    let c = Context::new();
    let matrix = call(
        &c,
        "SparseMatrix",
        &[
            Value::Int(1),
            Value::Int(2),
            Value::List(vec![Value::Int(1), Value::Int(2)]),
        ],
        &[],
    )
    .unwrap();
    let invalid = Value::Slice(Box::new([Value::None, Value::None, Value::Int(0)]));
    assert_eq!(
        method(
            &c,
            &matrix,
            "__setitem__",
            &[invalid, Value::Float(1.5)],
            &[]
        )
        .unwrap_err(),
        Error::InvalidArgument("slice step cannot be zero".into())
    );
    let old = method(&c, &matrix, "iter_values", &[], &[]).unwrap();
    assert_eq!(old.type_name().unwrap(), "map");
    let slice = Value::Slice(Box::new([Value::None, Value::None, Value::None]));
    assert!(matches!(
        method(&c, &matrix, "__setitem__", &[slice, Value::Float(1.5)], &[]).unwrap_err(),
        Error::Index(_)
    ));
    let current = method(&c, &matrix, "iter_values", &[], &[]).unwrap();
    assert_eq!(old.type_name().unwrap(), "map");
    assert_eq!(current.type_name().unwrap(), "generator");
    method(
        &c,
        &matrix,
        "__setitem__",
        &[Value::Int(1), Value::Int(9)],
        &[],
    )
    .unwrap();
    assert!(matches!(next_value(&c,&old).unwrap(),Some(Value::Expr(e)) if e == c.int(1)));
    assert!(matches!(next_value(&c,&old).unwrap(),Some(Value::Expr(e)) if e == c.int(2)));
    let reverse = Value::Slice(Box::new([Value::Int(0), Value::None, Value::Int(-1)]));
    method(&c, &matrix, "__setitem__", &[reverse, Value::Int(5)], &[]).unwrap();
    assert!(
        matches!(method(&c,&matrix,"__getitem__",&[Value::Int(1)],&[]).unwrap(),Value::Expr(e) if e == c.int(5))
    );
    for name in ["as_mutable", "as_immutable"] {
        let result = method(&c, &matrix, name, &[], &[]).unwrap();
        assert_eq!(
            method(&c, &result, "iter_values", &[], &[])
                .unwrap()
                .type_name()
                .unwrap(),
            "map"
        );
    }
    let immutable = call(&c, "ImmutableSparseMatrix", &[matrix], &[]).unwrap();
    let copied = call(
        &c,
        "ImmutableSparseMatrix",
        std::slice::from_ref(&immutable),
        &[],
    )
    .unwrap();
    let (Value::Matrix(a), Value::Matrix(b)) = (&immutable, &copied) else {
        panic!("matrices")
    };
    assert!(!std::sync::Arc::ptr_eq(a, b));
    let error = Error::Type(
        "Cannot set values of <class 'sympy.matrices.immutable.ImmutableSparseMatrix'>".into(),
    );
    for args in [vec![], vec![Value::Int(0)], vec![Value::Int(0); 3]] {
        assert_eq!(
            method(&c, &immutable, "__setitem__", &args, &[]).unwrap_err(),
            error
        );
    }
    assert_eq!(
        method(
            &c,
            &immutable,
            "__setitem__",
            &[],
            &[("key".into(), Value::Int(0))]
        )
        .unwrap_err(),
        Error::Type(
            "ImmutableRepMatrix.__setitem__() got an unexpected keyword argument 'key'".into()
        )
    );
}

#[test]
fn sparse_mutations_preserve_constructor_provenance_and_partial_swap_writes() {
    let c = Context::new();
    for (cell, expected) in [
        (Value::Bool(false), c.zero()),
        (Value::expression(c.boolean(false)), c.boolean(false)),
    ] {
        let m = call(
            &c,
            "SparseMatrix",
            &[Value::List(vec![Value::List(vec![cell])])],
            &[],
        )
        .unwrap();
        let Value::Matrix(m) = m else {
            panic!("matrix")
        };
        assert_eq!(m.snapshot().unwrap().data, vec![expected]);
    }
    let m = call(
        &c,
        "SparseMatrix",
        &[
            Value::Int(1),
            Value::Int(1),
            Value::List(vec![Value::Bool(false)]),
        ],
        &[],
    )
    .unwrap();
    let Value::Matrix(m) = m else {
        panic!("matrix")
    };
    assert_eq!(m.snapshot().unwrap().data, vec![c.boolean(false)]);
    let m = call(
        &c,
        "SparseMatrix",
        &[
            Value::Int(2),
            Value::Int(2),
            Value::List(vec![Value::Int(1); 4]),
        ],
        &[],
    )
    .unwrap();
    let err = method(
        &c,
        &m,
        "row_swap",
        &[Value::Int(0), Value::expression(c.symbol("i"))],
        &[],
    )
    .unwrap_err();
    assert!(matches!(err, Error::Index(_)));
    let Value::Matrix(state) = &m else {
        panic!("matrix")
    };
    let entry = state.snapshot().unwrap().data[0].clone();
    assert_eq!(
        bela_matrices::expressions::class(&entry),
        Some(bela_matrices::expressions::MatClass::MatrixElement)
    );
    assert_eq!(
        bela_matrices::expressions::class(&entry.args()[0]),
        Some(bela_matrices::expressions::MatClass::ImmutableSparseMatrix)
    );
    method(&c, &m, "fill", &[Value::Int(0)], &[]).unwrap();
    let iterator = method(&c, &m, "iter_values", &[], &[]).unwrap();
    assert_eq!(iterator.type_name().unwrap(), "generator");
    assert!(next_value(&c, &iterator).unwrap().is_none());
    method(&c, &m, "row_mult", &[Value::Int(0), Value::Float(1.5)], &[]).unwrap();
    method(
        &c,
        &m,
        "row_add",
        &[Value::Int(0), Value::Int(1), Value::Float(0.0)],
        &[],
    )
    .unwrap();
    assert!(
        state
            .snapshot()
            .unwrap()
            .data
            .iter()
            .all(|e| e == &c.zero())
    );
}

#[test]
fn sparse_deletion_preserves_symbolic_and_mixed_coordinate_keys() {
    #[derive(Debug)]
    struct Callback;
    impl NativeCallable for Callback {
        fn invoke(&self, _: &Context, args: &[Value], _: &[(String, Value)]) -> Result<Value> {
            assert!(args.iter().all(|v| matches!(v, Value::Expr(_))));
            Ok(Value::Bool(false))
        }
    }
    let c = Context::new();
    let callback = call(
        &c,
        "SparseMatrix",
        &[Value::Int(1), Value::Int(1), Value::callable(&c, Callback)],
        &[],
    )
    .unwrap();
    let Value::Dict(entries) = method(&c, &callback, "todok", &[], &[]).unwrap() else {
        panic!("dict")
    };
    assert_eq!(entries.len(), 1);
    let Value::Tuple(key) = &entries[0].0 else {
        panic!("key")
    };
    assert!(key.iter().all(|v| matches!(v, Value::Expr(_))));
    let matrix = call(
        &c,
        "ImmutableSparseMatrix",
        &[
            Value::Int(2),
            Value::Int(3),
            Value::List((1..=6).map(Value::Int).collect()),
        ],
        &[],
    )
    .unwrap();
    let deleted = method(&c, &matrix, "row_del", &[Value::Int(0)], &[]).unwrap();
    assert_eq!(deleted.type_name().unwrap(), "ImmutableSparseMatrix");
    let Value::Dict(entries) = method(&c, &deleted, "todok", &[], &[]).unwrap() else {
        panic!("dict")
    };
    let Value::Tuple(key) = &entries[0].0 else {
        panic!("key")
    };
    assert!(key.iter().all(|v| matches!(v, Value::Expr(_))));
    let mutable = method(&c, &deleted, "as_mutable", &[], &[]).unwrap();
    let key = Value::Tuple(vec![Value::Int(0), Value::Int(1)]);
    for value in [0, 9] {
        method(
            &c,
            &mutable,
            "__setitem__",
            &[key.clone(), Value::Int(value)],
            &[],
        )
        .unwrap();
    }
    let Value::Dict(entries) = method(&c, &mutable, "todok", &[], &[]).unwrap() else {
        panic!("dict")
    };
    let Value::Tuple(key) = &entries.last().unwrap().0 else {
        panic!("key")
    };
    assert!(matches!(key[0], Value::Expr(_)));
    assert!(matches!(key[1], Value::Int(1)));
    let iterator = method(&c, &mutable, "iter_items", &[], &[]).unwrap();
    for _ in 0..3 {
        assert!(next_value(&c, &iterator).unwrap().is_some());
    }
    assert!(next_value(&c, &iterator).unwrap().is_none());
    let old = method(&c, &mutable, "iter_values", &[], &[]).unwrap();
    method(&c, &mutable, "col_del", &[Value::Int(0)], &[]).unwrap();
    let Value::Dict(entries) = method(&c, &mutable, "todok", &[], &[]).unwrap() else {
        panic!("dict")
    };
    for (key, _) in entries {
        let Value::Tuple(key) = key else {
            panic!("key")
        };
        assert!(key.iter().all(|v| matches!(v, Value::Int(_))));
    }
    assert!(next_value(&c, &old).unwrap().is_some());
    assert_eq!(
        method(&c, &mutable, "row_del", &[Value::None], &[]).unwrap_err(),
        Error::Type("'<' not supported between instances of 'NoneType' and 'int'".into())
    );
}

#[test]
fn sparse_elementary_results_retain_class_keys_and_typed_arithmetic() {
    let c = Context::new();
    for class in [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ] {
        let original = call(
            &c,
            class,
            &[
                Value::Int(2),
                Value::Int(2),
                Value::List(vec![
                    Value::Int(1),
                    Value::Float(0.0),
                    Value::Int(3),
                    Value::Int(4),
                ]),
            ],
            &[],
        )
        .unwrap();
        let args = [Value::Str("n->n+km".into()), Value::Int(0), Value::Int(2)];
        let result = method(
            &c,
            &original,
            "elementary_row_op",
            &args,
            &[("row2".into(), Value::Int(1))],
        )
        .unwrap();
        assert_eq!(result.type_name().unwrap(), class);
        let Value::Matrix(result) = result else {
            panic!("matrix")
        };
        assert_eq!(
            result.snapshot().unwrap().data,
            [c.int(7), c.float(8.0), c.int(3), c.int(4)]
        );
        let Value::Matrix(source) = &original else {
            panic!("matrix")
        };
        assert_eq!(
            source.snapshot().unwrap().data,
            [c.int(1), c.float(0.0), c.int(3), c.int(4)]
        );
        let no_match = method(
            &c,
            &original,
            "elementary_row_op",
            &[
                Value::Str("n->kn".into()),
                Value::Float(1.0),
                Value::Expr(c.boolean(true)),
            ],
            &[],
        )
        .unwrap();
        let Value::Matrix(no_match) = no_match else {
            panic!("matrix")
        };
        assert_eq!(
            source.snapshot().unwrap().data,
            no_match.snapshot().unwrap().data
        );
        if result.sparse {
            let Value::Dict(entries) =
                method(&c, &Value::Matrix(result), "todok", &[], &[]).unwrap()
            else {
                panic!("dict")
            };
            for (key, _) in entries {
                let Value::Tuple(key) = key else {
                    panic!("coordinate")
                };
                assert!(key.iter().all(|v| matches!(v, Value::Expr(_))));
            }
        }
        let error = method(
            &c,
            &original,
            "elementary_row_op",
            &[Value::Str("n->kn".into()), Value::Int(0), Value::Bool(true)],
            &[],
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "unsupported operand type(s) for *: 'bool' and 'Float'"
        );
        let error = method(
            &c,
            &original,
            "elementary_col_op",
            &[Value::Str("n<->m".into()), Value::Int(0), Value::Float(1.0)],
            &[],
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "Invalid index a[1.0]");
        let error = method(
            &c,
            &original,
            "elementary_row_op",
            &[
                Value::Str("n->kn".into()),
                Value::Expr(c.symbol("i")),
                Value::Int(2),
            ],
            &[],
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "cannot determine truth value of Relational: 0 <= i"
        );
    }
}

#[test]
fn sparse_reshape_keeps_key_provenance_and_raw_dimension_types() {
    let c = Context::new();
    for class in ["MutableSparseMatrix", "ImmutableSparseMatrix"] {
        let source = call(
            &c,
            class,
            &[
                Value::Int(2),
                Value::Int(3),
                Value::List((1..=6).map(Value::Int).collect()),
            ],
            &[],
        )
        .unwrap();
        let result = method(
            &c,
            &source,
            "reshape",
            &[Value::Expr(c.int(3)), Value::Expr(c.int(2))],
            &[],
        )
        .unwrap();
        assert_eq!(result.type_name().unwrap(), class);
        let Value::Dict(entries) = method(&c, &result, "todok", &[], &[]).unwrap() else {
            panic!("dict")
        };
        for (key, _) in entries {
            let Value::Tuple(key) = key else {
                panic!("coordinate")
            };
            assert!(key.iter().all(|v| matches!(v, Value::Expr(_))));
        }
        let transposed = method(&c, &result, "transpose", &[], &[]).unwrap();
        let Value::Tuple(shape) = method(&c, &transposed, "shape", &[], &[]).unwrap() else {
            panic!("shape")
        };
        assert!(shape.iter().all(|v| matches!(v, Value::Expr(_))));
        let result = method(
            &c,
            &source,
            "reshape",
            &[Value::Bool(true), Value::Int(6)],
            &[],
        )
        .unwrap();
        let conjugate = method(&c, &result, "conjugate", &[], &[]).unwrap();
        let Value::Tuple(shape) = method(&c, &conjugate, "shape", &[], &[]).unwrap() else {
            panic!("shape")
        };
        assert!(matches!(shape[0], Value::Bool(true)));
        assert_eq!(
            method(&c, &result, "adjoint", &[], &[])
                .unwrap_err()
                .to_string(),
            "True is not an integer"
        );
        for (rows, cols, message) in [
            (-1, 6, "Invalid reshape parameters -1 6"),
            (2, -3, "Invalid reshape parameters 2 -3"),
        ] {
            assert_eq!(
                method(
                    &c,
                    &source,
                    "reshape",
                    &[Value::Int(rows), Value::Int(cols)],
                    &[]
                )
                .unwrap_err()
                .to_string(),
                message
            );
        }
        let error = method(
            &c,
            &source,
            "reshape",
            &[
                Value::integer(num_bigint::BigInt::from(1_u8) << 100),
                Value::Int(1),
            ],
            &[],
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "Invalid reshape parameters 1267650600228229401496703205376 1"
        );
    }
}

#[test]
fn sparse_predicates_preserve_unknowns_and_stored_only_symmetry_callbacks() {
    crate::test_support::install_subsystems();
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[derive(Debug)]
    struct FloatZero(Arc<AtomicUsize>);
    impl NativeCallable for FloatZero {
        fn invoke(&self, _: &Context, _: &[Value], _: &[(String, Value)]) -> Result<Value> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Float(0.0))
        }
    }
    let c = Context::new();
    for class in [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ] {
        let source = call(
            &c,
            class,
            &[
                Value::Int(2),
                Value::Int(2),
                Value::List(vec![
                    Value::Int(0),
                    Value::Expr(c.symbol("x")),
                    Value::Int(0),
                    Value::Int(0),
                ]),
            ],
            &[],
        )
        .unwrap();
        for name in [
            "is_zero_matrix",
            "is_diagonal",
            "is_anti_symmetric",
            "is_hermitian",
        ] {
            assert!(matches!(
                method(&c, &source, name, &[], &[]).unwrap(),
                Value::None
            ));
        }
        assert!(matches!(
            method(&c, &source, "is_nilpotent", &[], &[]).unwrap(),
            Value::Bool(true)
        ));
        let calls = Arc::new(AtomicUsize::new(0));
        let callback = Value::callable(&c, FloatZero(calls.clone()));
        let answer = method(
            &c,
            &source,
            "is_symmetric",
            &[],
            &[("simplify".into(), callback)],
        )
        .unwrap();
        let sparse = class.contains("Sparse");
        assert!(matches!(answer, Value::Bool(b) if b == sparse));
        assert_eq!(calls.load(Ordering::SeqCst), if sparse { 2 } else { 3 });
        let boolean = call(
            &c,
            class,
            &[
                Value::Int(2),
                Value::Int(2),
                Value::List(vec![
                    Value::Bool(true),
                    Value::Int(0),
                    Value::Int(0),
                    Value::Int(0),
                ]),
            ],
            &[],
        )
        .unwrap();
        for flag in [true, false] {
            assert_eq!(
                method(&c, &boolean, "is_anti_symmetric", &[Value::Bool(flag)], &[])
                    .unwrap_err()
                    .to_string(),
                "BooleanAtom not allowed in this context."
            );
        }
        assert_eq!(
            method(&c, &boolean, "is_hermitian", &[], &[])
                .unwrap_err()
                .to_string(),
            "'BooleanTrue' object has no attribute 'adjoint'"
        );
        assert_eq!(
            method(&c, &boolean, "is_nilpotent", &[], &[])
                .unwrap_err()
                .to_string(),
            "'BooleanTrue' object has no attribute 'as_coeff_Add'"
        );
    }
}

#[test]
fn sparse_line_callbacks_retain_partial_writes_and_immutable_class_errors() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    #[derive(Debug)]
    struct Partial(Arc<AtomicUsize>);
    impl NativeCallable for Partial {
        fn invoke(&self, _: &Context, args: &[Value], _: &[(String, Value)]) -> Result<Value> {
            assert_eq!(args.len(), 2);
            let count = self.0.fetch_add(1, Ordering::SeqCst);
            if count == 1 {
                return Err(Error::Type("update stopped".into()));
            }
            Ok(Value::Int(10))
        }
    }
    let c = Context::new();
    for method_name in ["row_op", "col_op", "zip_row_op"] {
        for class in ["MutableSparseMatrix", "ImmutableSparseMatrix"] {
            let source = call(
                &c,
                class,
                &[
                    Value::Int(2),
                    Value::Int(2),
                    Value::List((1..=4).map(Value::Int).collect()),
                ],
                &[],
            )
            .unwrap();
            let calls = Arc::new(AtomicUsize::new(0));
            let callback = Value::callable(&c, Partial(calls.clone()));
            let mut args = vec![Value::Int(0)];
            if method_name == "zip_row_op" {
                args.push(Value::Int(1));
            }
            let error =
                method(&c, &source, method_name, &args, &[("f".into(), callback)]).unwrap_err();
            let Value::Matrix(matrix) = source else {
                panic!("matrix")
            };
            if matrix.mutable {
                assert_eq!(calls.load(Ordering::SeqCst), 2);
                assert_eq!(error.to_string(), "update stopped");
                assert_eq!(
                    matrix.snapshot().unwrap().data,
                    [10, 2, 3, 4].map(|n| c.int(n))
                );
            } else {
                assert_eq!(calls.load(Ordering::SeqCst), 0);
                assert_eq!(
                    error.to_string(),
                    format!("'ImmutableSparseMatrix' object has no attribute '{method_name}'")
                );
                assert_eq!(
                    matrix.snapshot().unwrap().data,
                    [1, 2, 3, 4].map(|n| c.int(n))
                );
            }
        }
    }
    for (method_name, rows, cols) in [("row_op", 2, 0), ("col_op", 0, 3), ("zip_row_op", 2, 0)] {
        let empty = call(
            &c,
            "MutableSparseMatrix",
            &[Value::Int(rows), Value::Int(cols), Value::List(vec![])],
            &[],
        )
        .unwrap();
        let mut args = vec![Value::Int(99)];
        if method_name == "zip_row_op" {
            args.push(Value::Int(99));
        }
        assert!(matches!(
            method(&c, &empty, method_name, &args, &[("f".into(), Value::None)]).unwrap(),
            Value::None
        ));
    }
}
