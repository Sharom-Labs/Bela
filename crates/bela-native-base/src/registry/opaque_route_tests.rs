use super::*;
static PROTOCOLS: ValueProtocols<bela_core::Expr> = ValueProtocols {
    mro: None,
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: |_| "fixture",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 5,
    render: |_, _, _| Ok(String::new()),
    to_expr: |_, _| Ok(None),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |_, _, _, _| Ok(Value::None),
};
static GENERIC: ExpressionRoute = ExpressionRoute {
    selector: ExprSelector::Opaque,
    priority: 100,
    protocols: &PROTOCOLS,
    worker_safe: |_| true,
    import: None,
    legacy_render: None,
    legacy_get_attr: None,
};
static EXACT: ExpressionRoute = ExpressionRoute {
    selector: ExprSelector::OpaqueShape {
        name: "fixture",
        arity: 2,
    },
    priority: 0,
    protocols: &PROTOCOLS,
    worker_safe: |_| true,
    import: None,
    legacy_render: None,
    legacy_get_attr: None,
};
#[test]
fn exact_opaque_routes_preserve_generic_fallback_and_order() {
    let index = OpaqueIndex::new([&GENERIC, &EXACT]);
    let exact = index.get("fixture", 2);
    assert_eq!(exact.len(), 2);
    assert!(std::ptr::eq(exact[0], &EXACT));
    assert!(std::ptr::eq(exact[1], &GENERIC));
    for (name, arity) in [("other", 2), ("fixture", 3)] {
        let fallback = index.get(name, arity);
        assert_eq!(fallback.len(), 1);
        assert!(std::ptr::eq(fallback[0], &GENERIC));
    }
}
