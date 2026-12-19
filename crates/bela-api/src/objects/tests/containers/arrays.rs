//! arrays object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::*;

#[test]
fn explicit_array_protocols_preserve_types_and_reuse_native_kernels() {
    let c = Context::new();
    // Scalar access to sparse arrays must not materialize the logical extent.
    let sparse = bela_tensor::array::expr::pack(
        &c,
        bela_tensor::array::Array {
            shape: vec![1_000_000_000],
            storage: bela_tensor::array::Storage::Sparse(std::collections::BTreeMap::from([(
                5,
                c.int(7),
            )])),
        },
    )
    .unwrap();
    assert_eq!(
        to_expr(
            &c,
            &method(
                &c,
                &Value::Expr(sparse),
                "__getitem__",
                &[Value::Int(5)],
                &[]
            )
            .unwrap()
        )
        .unwrap(),
        Some(c.int(7))
    );
    let entries = Value::List(vec![
        Value::List(vec![Value::Int(1), Value::Int(2)]),
        Value::List(vec![Value::Int(3), Value::Int(4)]),
    ]);
    for name in ["ImmutableDenseNDimArray", "ImmutableSparseNDimArray"] {
        let a = call(&c, name, std::slice::from_ref(&entries), &[]).unwrap();
        assert!(matches!(method(&c,&a,"__len__",&[],&[]).unwrap(),Value::Expr(e) if e==c.int(4)));
        assert!(matches!(
            method(&c, &a, "rank", &[], &[]).unwrap(),
            Value::Int(2)
        ));
        assert!(matches!(method(&c,&a,"tolist",&[],&[]).unwrap(),Value::List(v) if v.len()==2));
        let row = method(
            &c,
            &a,
            "__getitem__",
            &[],
            &[("index".into(), Value::Int(-1))],
        )
        .unwrap();
        assert_eq!(row.type_name().unwrap(), name);
        let transpose = method(&c, &a, "transpose", &[], &[]).unwrap();
        let position = Value::Tuple(vec![Value::Int(0), Value::Int(1)]);
        assert_eq!(
            to_expr(
                &c,
                &method(&c, &transpose, "__getitem__", &[position], &[]).unwrap()
            )
            .unwrap(),
            Some(c.int(3))
        );
        let before = to_expr(&c, &a).unwrap();
        assert!(method(&c, &a, "reshape", &[Value::Int(3)], &[]).is_err());
        assert_eq!(to_expr(&c, &a).unwrap(), before);
    }
}

#[test]
fn mutable_arrays_preserve_raw_cells_aliases_and_sympy_partial_writes() {
    let c = Context::new();
    let data = Value::List(vec![
        Value::List(vec![Value::Int(1), Value::Int(2)]),
        Value::List(vec![Value::Int(3), Value::Int(4)]),
    ]);
    let a = call(&c, "MutableDenseNDimArray", &[data], &[]).unwrap();
    let alias = method(&c, &a, "as_mutable", &[], &[]).unwrap();
    let (Value::Array(left), Value::Array(right)) = (&a, &alias) else {
        panic!("mutable arrays need typed state")
    };
    assert!(std::sync::Arc::ptr_eq(left, right));
    let key = Value::Tuple(vec![Value::Int(0), Value::Int(1)]);
    assert!(matches!(
        method(&c, &a, "__getitem__", std::slice::from_ref(&key), &[]).unwrap(),
        Value::Int(2)
    ));
    let immutable = method(&c, &a, "as_immutable", &[], &[]).unwrap();
    let before = to_expr(&c, &immutable).unwrap();
    let row = method(&c, &a, "__getitem__", &[Value::Int(0)], &[]).unwrap();
    method(&c, &a, "__setitem__", &[key.clone(), Value::Int(9)], &[]).unwrap();
    assert!(
        matches!(method(&c,&alias,"__getitem__",&[key],&[]).unwrap(),Value::Expr(e) if e==c.int(9))
    );
    assert!(matches!(
        method(&c, &row, "__getitem__", &[Value::Int(1)], &[]).unwrap(),
        Value::Int(2)
    ));
    assert_eq!(to_expr(&c, &immutable).unwrap(), before);
    let slice = Value::Slice(Box::new([Value::None, Value::None, Value::None]));
    let block = Value::Tuple(vec![slice.clone(), slice]);
    let bad = Value::List(vec![Value::List(vec![Value::Int(7)])]);
    assert!(method(&c, &a, "__setitem__", &[block, bad], &[]).is_err());
    let pos = Value::Tuple(vec![Value::Int(0), Value::Int(0)]);
    assert!(matches!(
        method(&c, &alias, "__getitem__", &[pos], &[]).unwrap(),
        Value::Int(7)
    ));
}

#[test]
fn sparse_primitive_mapping_shapes_negation_and_zero_filter_stay_sparse() {
    use num_complex::Complex64;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use bela_tensor::array::Array;
    use bela_tensor::array::Storage;
    #[derive(Debug)]
    struct Map {
        image: Value,
        calls: Arc<AtomicUsize>,
    }
    impl NativeCallable for Map {
        fn invoke(&self, c: &Context, args: &[Value], _: &[(String, Value)]) -> Result<Value> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            if to_expr(c, &args[0])?.unwrap() == c.zero() {
                Ok(Value::Int(0))
            } else {
                Ok(self.image.clone())
            }
        }
    }
    let c = Context::new();
    let source = Value::array(Array {
        shape: vec![2, 1_000_000_000],
        storage: Storage::Sparse([(3, c.int(7))].into()),
    });
    let calls = Arc::new(AtomicUsize::new(0));
    let callback = Value::callable(
        &c,
        Map {
            image: Value::Complex(Complex64::new(1.0, -0.0)),
            calls: calls.clone(),
        },
    );
    let mapped = method(&c, &source, "applyfunc", &[callback], &[]).unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    let transposed = method(&c, &mapped, "transpose", &[], &[]).unwrap();
    let key = Value::Tuple(vec![Value::Int(3), Value::Int(0)]);
    assert!(
        matches!(method(&c, &transposed, "__getitem__", &[key], &[]).unwrap(), Value::Complex(n) if n.re == 1.0 && n.im.to_bits() == (-0.0_f64).to_bits())
    );
    let reshaped = method(&c, &mapped, "reshape", &[Value::Int(2_000_000_000)], &[]).unwrap();
    let negated = method(&c, &reshaped, "__neg__", &[], &[]).unwrap();
    assert!(
        matches!(method(&c, &negated, "__getitem__", &[Value::Int(3)], &[]).unwrap(), Value::Complex(n) if n.re == -1.0 && n.im.to_bits() == 0)
    );
    for array in [&mapped, &transposed, &reshaped, &negated] {
        let Value::Array(a) = array else {
            panic!("typed sparse result")
        };
        assert!(matches!(a.snapshot().unwrap().storage, Storage::Sparse(v) if v.len() == 1));
        assert_eq!(a.parts().unwrap().raw_sparse.len(), 1);
    }
    for zero in [0.0, -0.0] {
        calls.store(0, Ordering::Relaxed);
        let callback = Value::callable(
            &c,
            Map {
                image: Value::Float(zero),
                calls: calls.clone(),
            },
        );
        let filtered = method(&c, &source, "applyfunc", &[callback], &[]).unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        let Value::Array(a) = filtered else {
            panic!("sparse array")
        };
        assert!(matches!(a.snapshot().unwrap().storage, Storage::Sparse(v) if v.is_empty()));
        assert!(a.parts().unwrap().raw_sparse.is_empty());
    }
}

#[test]
fn sparse_dict_construction_keeps_explicit_zero_and_primitive_cells() {
    let c = Context::new();
    let key = Value::Tuple(vec![Value::Int(0), Value::Int(1)]);
    let data = Value::Dict(vec![
        (Value::Int(0), Value::Int(0)),
        (key.clone(), Value::Float(-0.0)),
        (Value::Int(5), Value::Bool(false)),
    ]);
    let array = call(
        &c,
        "MutableSparseNDimArray",
        &[data, Value::Tuple(vec![Value::Int(2), Value::Int(3)])],
        &[],
    )
    .unwrap();
    assert!(
        matches!(method(&c, &array, "__getitem__", std::slice::from_ref(&key), &[]).unwrap(), Value::Float(n) if n.to_bits() == (-0.0_f64).to_bits())
    );
    let Value::Array(a) = &array else {
        panic!("typed array")
    };
    assert!(
        matches!(a.snapshot().unwrap().storage, bela_tensor::array::Storage::Sparse(v) if v.len() == 3)
    );
    let immutable = method(&c, &array, "as_immutable", &[], &[]).unwrap();
    let projected = to_expr(&c, &immutable).unwrap().unwrap();
    assert!(
        matches!(bela_tensor::array::expr::read(&projected).unwrap().storage, bela_tensor::array::Storage::Sparse(v) if v.len() == 3)
    );
    let row = method(&c, &array, "__getitem__", &[Value::Int(0)], &[]).unwrap();
    assert!(
        matches!(method(&c, &row, "__getitem__", &[Value::Int(1)], &[]).unwrap(), Value::Expr(e) if e == c.zero())
    );
    let neg = method(&c, &array, "__neg__", &[], &[]).unwrap();
    for value in [&array, &neg] {
        let projection = to_expr(&c, value).unwrap().unwrap();
        assert!(
            matches!(bela_tensor::array::expr::read(&projection).unwrap().storage, bela_tensor::array::Storage::Sparse(v) if v.len() == 3)
        );
    }
    let end = Value::Tuple(vec![Value::Int(1), Value::Int(2)]);
    assert!(matches!(
        method(&c, &neg, "__getitem__", &[end], &[]).unwrap(),
        Value::Int(0)
    ));
    let big = call(
        &c,
        "MutableSparseNDimArray",
        &[
            Value::Dict(vec![(
                Value::Tuple(vec![Value::Int(1), Value::Int(999_999_999)]),
                Value::Complex(num_complex::Complex64::new(1.0, 2.0)),
            )]),
            Value::Tuple(vec![Value::Int(2), Value::Int(1_000_000_000)]),
        ],
        &[],
    )
    .unwrap();
    let Value::Array(a) = &big else {
        panic!("typed sparse array")
    };
    assert!(
        matches!(a.snapshot().unwrap().storage, bela_tensor::array::Storage::Sparse(v) if v.len() == 1 && v.contains_key(&1_999_999_999))
    );
}

#[test]
fn sparse_copy_constructor_is_independent_and_shape_controls_sympification() {
    let c = Context::new();
    let source = call(
        &c,
        "MutableSparseNDimArray",
        &[
            Value::Dict(vec![
                (Value::Int(0), Value::Float(-0.0)),
                (
                    Value::Int(1),
                    Value::Complex(num_complex::Complex64::new(1.0, 2.0)),
                ),
                (Value::Int(2), Value::Int(0)),
            ]),
            Value::Int(3),
        ],
        &[],
    )
    .unwrap();
    let copy = call(
        &c,
        "MutableSparseNDimArray",
        std::slice::from_ref(&source),
        &[],
    )
    .unwrap();
    let (Value::Array(a), Value::Array(b)) = (&source, &copy) else {
        panic!("typed sparse arrays")
    };
    assert!(!std::sync::Arc::ptr_eq(a, b));
    assert_eq!(b.parts().unwrap().raw_sparse.len(), 3);
    method(
        &c,
        &source,
        "__setitem__",
        &[Value::Int(0), Value::Int(5)],
        &[],
    )
    .unwrap();
    assert!(
        matches!(method(&c, &copy, "__getitem__", &[Value::Int(0)], &[]).unwrap(), Value::Float(n) if n.to_bits() == (-0.0_f64).to_bits())
    );
    let shape_copy = call(
        &c,
        "MutableSparseNDimArray",
        &[copy.clone(), Value::Int(3)],
        &[],
    )
    .unwrap();
    assert!(
        matches!(method(&c, &shape_copy, "__getitem__", &[Value::Int(0)], &[]).unwrap(), Value::Expr(e) if e == c.zero())
    );
    assert!(matches!(
        method(&c, &shape_copy, "__getitem__", &[Value::Int(1)], &[]).unwrap(),
        Value::Expr(_)
    ));
    let dense = call(&c, "MutableDenseNDimArray", &[copy, Value::Int(3)], &[]).unwrap();
    assert!(
        matches!(method(&c, &dense, "__getitem__", &[Value::Int(1)], &[]).unwrap(), Value::Complex(n) if n.re == 1.0 && n.im == 2.0)
    );
    let big = Value::array(bela_tensor::array::Array {
        shape: vec![2_000_000_000],
        storage: bela_tensor::array::Storage::Sparse([(1_999_999_999, c.int(1))].into()),
    });
    let big_copy = call(&c, "MutableSparseNDimArray", &[big], &[]).unwrap();
    let Value::Array(a) = big_copy else {
        panic!("typed sparse copy")
    };
    assert!(
        matches!(a.snapshot().unwrap().storage, bela_tensor::array::Storage::Sparse(v) if v.len() == 1)
    );
}

#[test]
fn sparse_dictionary_transport_preserves_explicit_zero_and_truth_length_overflow() {
    let c = Context::new();
    let array = call(
        &c,
        "ImmutableSparseNDimArray",
        &[
            Value::Dict(vec![(Value::Int(0), Value::Int(0))]),
            Value::Tuple(vec![Value::Int(2)]),
        ],
        &[],
    )
    .unwrap();
    let Value::Expr(e) = array else {
        panic!("immutable sparse expression required")
    };
    let state = bela_tensor::array::expr::read(&e).unwrap();
    assert!(matches!(state.storage, bela_tensor::array::Storage::Sparse(v) if v.contains_key(&0)));
    let huge = Value::integer(num_bigint::BigInt::from(isize::MAX) + 1);
    let array = call(
        &c,
        "ImmutableSparseNDimArray",
        &[Value::Dict(vec![]), Value::Tuple(vec![huge])],
        &[],
    )
    .unwrap();
    assert_eq!(
        truth::truth(&array).unwrap_err(),
        Error::Overflow("cannot fit 'int' into an index-sized integer".into())
    );
}

#[test]
fn arrays_reject_iterable_scalars_before_operating_on_any_cells() {
    let c = Context::new();
    let iterator = iter_value(&c, &Value::List(vec![Value::Int(9)])).unwrap();
    let operands = [
        Value::FrozenSet(vec![]),
        Value::SymbolicTuple(vec![]),
        Value::DefaultIntDict(vec![]),
        call(&c, "FiniteSet", &[], &[]).unwrap(),
        point(&c, 0, 0),
        call(&c, "Integers", &[], &[]).unwrap(),
        iterator.clone(),
    ];
    for cls in [
        "MutableDenseNDimArray",
        "ImmutableDenseNDimArray",
        "MutableSparseNDimArray",
        "ImmutableSparseNDimArray",
    ] {
        for data in [vec![], vec![Value::Int(1)]] {
            let array = call(&c, cls, &[Value::List(data)], &[]).unwrap();
            for operand in &operands {
                for name in ["__mul__", "__rmul__", "__truediv__"] {
                    let expected = if name == "__truediv__" {
                        "scalar expected"
                    } else {
                        "scalar expected, use tensorproduct(...) for tensorial product"
                    };
                    assert_eq!(
                        method(&c, &array, name, std::slice::from_ref(operand), &[]).unwrap_err(),
                        Error::InvalidArgument(expected.into())
                    );
                }
            }
        }
    }
    assert!(matches!(
        next_value(&c, &iterator).unwrap(),
        Some(Value::Int(9))
    ));
}

#[test]
fn shapeless_array_scalar_results_preserve_constructor_and_empty_semantics() {
    let c = Context::new();
    for cls in ["MutableDenseNDimArray", "MutableSparseNDimArray"] {
        let array = call(&c, cls, &[], &[]).unwrap();
        for name in ["__mul__", "__rmul__", "__truediv__"] {
            let out = method(&c, &array, name, &[Value::Int(1)], &[]).unwrap();
            assert!(matches!(
                method(&c, &out, "__len__", &[], &[]).unwrap(),
                Value::Int(0)
            ));
            let (Value::Array(a), Value::Array(b)) = (&array, &out) else {
                panic!("mutable array result")
            };
            assert!(!std::sync::Arc::ptr_eq(a, b));
            assert_eq!(
                method(&c, &array, name, &[point(&c, 0, 0)], &[]).unwrap_err(),
                Error::InvalidArgument(
                    if name == "__truediv__" {
                        "scalar expected"
                    } else {
                        "scalar expected, use tensorproduct(...) for tensorial product"
                    }
                    .into()
                )
            );
        }
    }
    let args = [Value::List(vec![Value::Int(1)]), Value::Tuple(vec![])];
    let array = call(&c, "MutableSparseNDimArray", &args, &[]).unwrap();
    let zero = method(&c, &array, "__mul__", &[Value::Int(0)], &[]).unwrap();
    assert!(matches!(
        method(&c, &zero, "__len__", &[], &[]).unwrap(),
        Value::Int(0)
    ));
    let array = call(&c, "ImmutableSparseNDimArray", &args, &[]).unwrap();
    assert_eq!(
        method(&c, &array, "__mul__", &[Value::Int(0)], &[]).unwrap_err(),
        Error::InvalidArgument("arrays without shape need one scalar value".into())
    );
}

#[test]
fn sparse_list_construction_distinguishes_primitive_and_symbolic_float_zero() {
    let c = Context::new();
    for cls in ["MutableSparseNDimArray", "ImmutableSparseNDimArray"] {
        for (zero, expected) in [
            (Value::Float(0.0), c.zero()),
            (Value::Expr(c.float(0.0)), c.nan()),
        ] {
            let array = call(&c, cls, &[Value::List(vec![zero, Value::Int(1)])], &[]).unwrap();
            let out = method(&c, &array, "__mul__", &[Value::Expr(c.oo())], &[]).unwrap();
            let item = method(&c, &out, "__getitem__", &[Value::Int(0)], &[]).unwrap();
            assert_eq!(to_expr(&c, &item).unwrap().unwrap(), expected);
        }
    }
}

#[test]
fn sparse_none_division_retains_dictionary_cell_type() {
    let c = Context::new();
    let array = call(
        &c,
        "MutableSparseNDimArray",
        &[
            Value::Dict(vec![
                (Value::Int(0), Value::Int(0)),
                (Value::Int(1), Value::Int(1)),
            ]),
            Value::Tuple(vec![Value::Int(3)]),
        ],
        &[],
    )
    .unwrap();
    assert_eq!(
        method(&c, &array, "__truediv__", &[Value::None], &[]).unwrap_err(),
        Error::Type("unsupported operand type(s) for /: 'int' and 'NoneType'".into())
    );
}

#[test]
fn sparse_dictionary_bool_none_division_preserves_primitive_and_symbolic_slots() {
    let c = Context::new();
    for (cell, expected) in [
        (
            Value::Bool(false),
            "unsupported operand type(s) for /: 'bool' and 'NoneType'",
        ),
        (
            Value::Expr(c.boolean(false)),
            "BooleanAtom not allowed in this context.",
        ),
    ] {
        let array = call(
            &c,
            "MutableSparseNDimArray",
            &[Value::Dict(vec![(Value::Int(0), cell)]), Value::Int(1)],
            &[],
        )
        .unwrap();
        assert_eq!(
            method(&c, &array, "__truediv__", &[Value::None], &[]).unwrap_err(),
            Error::Type(expected.into())
        );
    }
    let immutable = call(
        &c,
        "ImmutableSparseNDimArray",
        &[
            Value::Dict(vec![(Value::Int(0), Value::Bool(false))]),
            Value::Int(1),
        ],
        &[],
    )
    .unwrap();
    assert_eq!(
        method(&c, &immutable, "__truediv__", &[Value::None], &[]).unwrap_err(),
        Error::Type("BooleanAtom not allowed in this context.".into())
    );
}

#[test]
fn sparse_rank_zero_none_division_runs_result_construction_even_without_entries() {
    let c = Context::new();
    let args = [Value::List(vec![Value::Bool(false)]), Value::Tuple(vec![])];
    let mutable = call(&c, "MutableSparseNDimArray", &args, &[]).unwrap();
    assert!(matches!(
        method(&c, &mutable, "__len__", &[], &[]).unwrap(),
        Value::Int(1)
    ));
    let out = method(&c, &mutable, "__truediv__", &[Value::None], &[]).unwrap();
    assert!(matches!(
        method(&c, &out, "__len__", &[], &[]).unwrap(),
        Value::Int(0)
    ));
    let immutable = call(&c, "ImmutableSparseNDimArray", &args, &[]).unwrap();
    assert_eq!(
        method(&c, &immutable, "__truediv__", &[Value::None], &[]).unwrap_err(),
        Error::InvalidArgument("arrays without shape need one scalar value".into())
    );
}

#[test]
fn dense_boolean_binary_results_retain_builtin_types_for_sparse_implicit_zeros() {
    let c = Context::new();
    let left = call(
        &c,
        "MutableDenseNDimArray",
        &[Value::List(vec![Value::Bool(false)])],
        &[],
    )
    .unwrap();
    for cls in ["MutableSparseNDimArray", "ImmutableSparseNDimArray"] {
        let right = call(&c, cls, &[Value::List(vec![Value::Bool(false)])], &[]).unwrap();
        for name in ["__add__", "__sub__"] {
            let out = method(&c, &left, name, std::slice::from_ref(&right), &[]).unwrap();
            assert!(matches!(
                method(&c, &out, "__getitem__", &[Value::Int(0)], &[]).unwrap(),
                Value::Int(0)
            ));
        }
    }
}

#[test]
fn higher_dimensional_points_are_not_array_scalars() {
    let c = Context::new();
    let point = call(
        &c,
        "Point",
        &[Value::Int(0), Value::Int(1), Value::Int(2), Value::Int(3)],
        &[],
    )
    .unwrap();
    for class in [
        "MutableDenseNDimArray",
        "MutableSparseNDimArray",
        "ImmutableDenseNDimArray",
        "ImmutableSparseNDimArray",
    ] {
        let array = call(&c, class, &[Value::List(vec![Value::Int(1)])], &[]).unwrap();
        for name in ["__mul__", "__rmul__", "__truediv__"] {
            assert!(matches!(
                method(&c, &array, name, std::slice::from_ref(&point), &[]),
                Err(Error::InvalidArgument(_))
            ));
        }
    }
}

#[test]
fn array_container_comparison_uses_typed_cells_without_nullable_projection() {
    let c = Context::new();
    let make = |cells| call(&c, "MutableDenseNDimArray", &[Value::List(cells)], &[]).unwrap();
    let a = make(vec![Value::None]);
    let b = make(vec![Value::None]);
    let zero = make(vec![Value::Int(0)]);
    assert!(matches!(
        method(&c, &a, "__eq__", std::slice::from_ref(&b), &[]).unwrap(),
        Value::Bool(true)
    ));
    assert!(matches!(
        method(&c, &a, "__eq__", &[zero], &[]).unwrap(),
        Value::Bool(false)
    ));
    assert!(matches!(
        method(&c, &Value::List(vec![a.clone()]), "count", &[b], &[]).unwrap(),
        Value::Int(1)
    ));
    assert!(matches!(
        method(&c, &a, "__getitem__", &[Value::Int(0)], &[]).unwrap(),
        Value::None
    ));
    assert!(matches!(
        to_expr(&c, &a).unwrap_err(),
        Error::Unsupported(_)
    ));
    assert!(matches!(
        method(&c, &a, "as_immutable", &[], &[]).unwrap_err(),
        Error::Unsupported(_)
    ));
    assert!(matches!(
        method(&c, &a, "__mul__", &[Value::Int(2)], &[]).unwrap_err(),
        Error::Unsupported(_)
    ));
    let one = make(vec![Value::Int(1)]);
    let float = make(vec![Value::Float(1.0)]);
    assert!(matches!(
        method(&c, &one, "__eq__", &[float], &[]).unwrap(),
        Value::Bool(true)
    ));
    assert_eq!(
        call(
            &c,
            "MutableDenseNDimArray",
            &[Value::List(vec![Value::Str("x".into())])],
            &[]
        )
        .unwrap_err(),
        Error::Recursion("maximum recursion depth exceeded".into())
    );
}
