use super::*;
#[test]
fn plain_native_maps_and_replace_callbacks() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let owner =
        base::construct(&c, &Value::ClassIdentity(CLASS.identity()), vec![], vec![]).unwrap();
    attr::call(
        &c,
        &owner,
        "set_quantity_dimension",
        vec![Value::str("q"), Value::int(1)],
    )
    .unwrap();
    let dimension =
        attr::call(&c, &owner, "get_quantity_dimension", vec![Value::str("q")]).unwrap();
    assert_eq!(dimension.py_repr().unwrap(), "Dimension(1)");
    attr::call(
        &c,
        &owner,
        "set_quantity_scale_factor",
        vec![Value::str("q"), Value::int(2)],
    )
    .unwrap();
    let factor = attr::call(
        &c,
        &owner,
        "get_quantity_scale_factor",
        vec![Value::str("q")],
    )
    .unwrap();
    assert_eq!(factor.py_repr().unwrap(), "2");
}
