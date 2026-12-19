use super::*;
use crate::object::attr;

#[test]
fn tensor_metadata_without_a_runtime() {
    let core = bela_core::Context::global();
    let c = Ctx::new(core, &crate::NativeHost);
    let typ = tn::index::index_type(
        core,
        &core.symbol("L"),
        None,
        Some(core.integer(3)),
        None,
        core.integer(1),
        core.symbol("metric"),
    )
    .unwrap();
    let head = tn::head::head(
        core,
        &core.symbol("A"),
        vec![typ.clone()],
        None,
        &core.integer(0),
    )
    .unwrap();
    let i = tn::new_index(core, "i", &typ, true);
    let tensor = tn::tensor::tensor(core, &head, vec![i.clone()]).unwrap();
    let value = Value::Expr(tensor);
    let component = attr::get(&c, &value, "component").unwrap();
    assert!(matches!(component, Value::Expr(e) if e == head));
    assert_eq!(
        attr::get(&c, &value, "rank").unwrap().py_repr().unwrap(),
        "1"
    );
    assert_eq!(
        attr::get(&c, &value, "free").unwrap().py_repr().unwrap(),
        "[(i, 0)]"
    );
    let types = attr::get(&c, &Value::Expr(head), "index_types").unwrap();
    assert!(matches!(types, Value::List(ref items) if items.len() == 1
            && matches!(&items[0], Value::Expr(e) if e == &typ)));
    assert_eq!(
        attr::get(&c, &Value::Expr(i.clone()), "name")
            .unwrap()
            .py_repr()
            .unwrap(),
        "'i'"
    );
    assert_eq!(
        attr::get(&c, &Value::Expr(typ.clone()), "name")
            .unwrap()
            .py_repr()
            .unwrap(),
        "'L'"
    );
    assert_eq!(
        attr::get(&c, &Value::Expr(typ.clone()), "dummy_name")
            .unwrap()
            .py_repr()
            .unwrap(),
        "'L'"
    );
    assert!(
        matches!(attr::get(&c, &Value::Expr(i), "tensor_index_type").unwrap(), Value::Expr(e) if e == typ)
    );
}
