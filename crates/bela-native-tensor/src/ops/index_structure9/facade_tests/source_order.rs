use super::*;
#[test]
fn native_sort_must_match_source_for_unequal_types_with_equal_names() {
    let core = bela_core::Context::global();
    let c = Ctx::new(core, &crate::NativeHost);
    let typ = |dim| {
        tens::index::index_type(
            core,
            &core.symbol("T"),
            None,
            Some(core.integer(dim)),
            None,
            core.one(),
            core.symbol("metric"),
        )
        .unwrap()
    };
    let a = typ(3);
    let b = typ(4);
    let input = Value::List(vec![
        Value::Expr(tens::new_index(core, "z", &a, true)),
        Value::Expr(tens::new_index(core, "y", &a, true)),
        Value::Expr(tens::new_index(core, "a", &b, true)),
        Value::Expr(tens::new_index(core, "a", &a, true)),
    ]);
    let got = values(&c, &sorted(&c, input, "get_free_indices", None).unwrap()).unwrap();
    let names = got
        .iter()
        .map(|v| tens::name(&c.convert(v).unwrap()))
        .collect::<Vec<_>>();
    // Independently captured from live SymPy: target/b9-index-order-oracle.py.
    assert_eq!(names, ["y", "a", "a", "z"]);
}
