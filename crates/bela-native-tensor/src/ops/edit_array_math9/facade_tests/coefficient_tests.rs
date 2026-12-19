use super::*;
fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Value {
    op.run(
        c,
        &crate::bind(op, args, std::iter::empty::<(&str, Value)>()).unwrap(),
    )
    .unwrap()
}
#[test]
fn preserve_adopted_master_coefficient_normalization() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let matrix = run(
        &c,
        crate::find("_stats_new").unwrap(),
        vec![
            Value::str("MatrixSymbol"),
            Value::List(vec![Value::str("A"), Value::int(2), Value::int(2)]),
        ],
    );
    let result = run(
        &c,
        &A2M_TENSOR_PRODUCT,
        vec![Value::int(2), matrix.clone(), matrix],
    );
    assert_eq!(result.py_repr().unwrap(), "ArrayTensorProduct(2, A, A)");
    let scalar_product = run(
        &c,
        &ARRAY_TENSOR_PRODUCT,
        vec![Value::int(2), Value::int(3)],
    );
    assert_eq!(scalar_product.py_repr().unwrap(), "6");
    let empty = run(&c, &ARRAY_TENSOR_PRODUCT, vec![]);
    assert_eq!(empty.py_repr().unwrap(), "1");
}
