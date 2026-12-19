use super::*;
use crate::{Ctx, Host, NativeHost, bind, find};
use std::sync::{Arc, Mutex};
use bela_core::{Context, Error};
use bela_tensor::array::snapshot::Class;

fn call(host: &dyn Host, name: &str, args: Vec<Value>) -> Result<Value> {
    let op = find(name).unwrap();
    let args = bind::<String>(op, args, vec![])?;
    op.run(&Ctx::new(Context::global(), host), &args)
}

#[test]
fn array_metadata_and_nested_results_use_shared_descriptors() {
    let ctx = Context::global();
    for class in [
        Class::ImmutableDense,
        Class::ImmutableSparse,
        Class::MutableDense,
        Class::MutableSparse,
    ] {
        let array = bela_native_tensor_support::value(Arc::new(
            ArrayValue::from_cells(
                vec![2, 0],
                vec![],
                class.sparse().then(Vec::new),
                class,
                false,
            )
            .unwrap(),
        ));
        assert_eq!(
            call(&NativeHost, "NDimArray.rank", vec![array.clone()])
                .unwrap()
                .py_str()
                .unwrap(),
            "2"
        );
        assert_eq!(
            call(&NativeHost, "NDimArray.tolist", vec![array])
                .unwrap()
                .py_str()
                .unwrap(),
            "[[], []]"
        );
        let scalar = bela_native_tensor_support::value(Arc::new(
            ArrayValue::from_cells(
                vec![],
                vec![ctx.integer(7)],
                class.sparse().then_some(vec![0]),
                class,
                false,
            )
            .unwrap(),
        ));
        assert!(matches!(
            call(&NativeHost, "NDimArray.tolist", vec![scalar]),
            Err(crate::NativeError::Core(Error::Index(_)))
        ));
    }
}

#[test]
fn snapshot_factory_rejects_duplicate_and_missing_sparse_indices() {
    let ctx = Context::global();
    assert!(
        ArrayValue::from_cells(
            vec![3],
            vec![ctx.integer(1), ctx.integer(2)],
            Some(vec![1, 1]),
            Class::ImmutableSparse,
            false
        )
        .is_err()
    );
    assert!(
        ArrayValue::from_cells(
            vec![3],
            vec![ctx.integer(1)],
            Some(vec![]),
            Class::ImmutableSparse,
            false
        )
        .is_err()
    );
    assert!(
        ArrayValue::from_cells(
            vec![3],
            vec![ctx.integer(1)],
            None,
            Class::ImmutableSparse,
            false
        )
        .is_err()
    );
}

struct TraceHost(Mutex<Vec<String>>);
impl Host for TraceHost {
    fn call(&self, _: &Value, args: Vec<Value>) -> Result<Value> {
        self.0.lock().unwrap().push(args[0].py_str()?);
        Ok(args[0].clone())
    }
}

#[test]
fn native_sparse_callback_order_survives_value_clones() {
    let ctx = Context::global();
    let value = bela_native_tensor_support::value(Arc::new(
        ArrayValue::from_cells(
            vec![4],
            vec![ctx.symbol("x"), ctx.symbol("y")],
            Some(vec![3, 1]),
            Class::ImmutableSparse,
            false,
        )
        .unwrap(),
    ));
    let copy = value.clone();
    drop(value);
    let host = TraceHost(Mutex::new(vec![]));
    let output = call(
        &host,
        "NDimArray.applyfunc",
        vec![copy, Value::Foreign(Arc::new(()))],
    )
    .unwrap();
    assert_eq!(*host.0.lock().unwrap(), ["0", "x", "x", "y", "y"]);
    let Some(output) = bela_native_tensor_support::ARRAY.get(&output) else {
        panic!("typed array result")
    };
    assert_eq!(output.snapshot.order, [3, 1]);
    assert_eq!(output.class_name(), "ImmutableSparseNDimArray");
}

#[test]
fn native_lambda_maps_through_engine_without_runtime() {
    let ctx = Context::global();
    let x = ctx.symbol("x");
    let f = ctx
        .lambda1(&x, &ctx.add(vec![x.clone(), ctx.one()]).unwrap())
        .unwrap();
    let array = bela_native_tensor_support::value(Arc::new(
        ArrayValue::from_cells(
            vec![2],
            vec![ctx.integer(4), ctx.integer(5)],
            None,
            Class::ImmutableDense,
            false,
        )
        .unwrap(),
    ));
    assert_eq!(
        call(
            &NativeHost,
            "NDimArray.applyfunc",
            vec![array, Value::Expr(f)]
        )
        .unwrap()
        .py_str()
        .unwrap(),
        "[5, 6]"
    );
}

#[test]
fn freezing_normalizes_raw_cells_without_mutating_the_receiver() {
    let core = Context::global();
    let ctx = Ctx::new(core, &NativeHost);
    let mut source = ArrayValue::from_cells(
        vec![3],
        vec![core.zero(), core.zero()],
        Some(vec![2, 1]),
        Class::MutableSparse,
        false,
    )
    .unwrap();
    source.raw.insert(2, Value::Bool(false));
    source.raw.insert(1, Value::None);
    let frozen = source.freeze(&ctx).unwrap();
    assert_eq!(frozen.snapshot.class, Class::ImmutableSparse);
    assert_eq!(frozen.snapshot.order, [2, 1]);
    assert!(matches!(source.cell(2, false), Value::Bool(false)));
    assert!(
        matches!(frozen.cell(2, false), Value::Expr(e) if e == core.special(bela_core::Special::False))
    );
    assert!(matches!(frozen.cell(1, false), Value::None));
    let Storage::Sparse(values) = &frozen.snapshot.array.storage else {
        panic!("sparse freeze");
    };
    assert!(bela_core::indexed::is_null(&values[&1]));
}

#[test]
fn shared_array_diff_and_held_metadata_run_without_a_python_host() {
    let core = Context::global();
    let x = core.symbol("x");
    let y = core.symbol("y");
    let array = bela_native_tensor_support::value(Arc::new(
        ArrayValue::from_cells(
            vec![2],
            vec![core.pow(&x, &core.integer(2)).unwrap(), y.clone()],
            None,
            Class::MutableDense,
            false,
        )
        .unwrap(),
    ));
    let derived = call(
        &NativeHost,
        "NDimArray.diff",
        vec![array.clone(), Value::Expr(x.clone())],
    )
    .unwrap();
    let Some(derived) = bela_native_tensor_support::ARRAY.get(&derived) else {
        panic!("array derivative");
    };
    assert_eq!(derived.snapshot.class, Class::ImmutableDense);
    assert_eq!(derived.cell(0, false).py_str().unwrap(), "2*x");
    assert_eq!(derived.cell(1, false).py_str().unwrap(), "0");
    let op = find("NDimArray.diff").unwrap();
    let args = bind(
        op,
        vec![array, Value::Expr(y.clone())],
        vec![("evaluate".to_owned(), Value::Bool(false))],
    )
    .unwrap();
    let ctx = Ctx::new(core, &NativeHost);
    let Value::Expr(held) = op.run(&ctx, &args).unwrap() else {
        panic!("held derivative");
    };
    assert!(bela_tensor::array::deferred::is_native(&held));
    assert_eq!(
        crate::ops::arrays::deferred_shape(&ctx, &held)
            .unwrap()
            .py_str()
            .unwrap(),
        "(2,)"
    );
    assert_eq!(core.free_symbols(&held), [x, y].into_iter().collect());
    assert_eq!(
        crate::ops::arrays::evaluate_deferred(&ctx, &held, vec![])
            .unwrap()
            .py_str()
            .unwrap(),
        "[0, 1]"
    );
}
