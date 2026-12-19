use super::*;

#[test]
fn held_parse_keeps_ordered_typed_nodes_for_explicit_release() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let held = parse_held(c, "z + sin(0) + z").unwrap();
    let [left, right] = held.args() else {
        panic!("expected ordered addition")
    };
    let [first, call] = left.args() else {
        panic!("expected the written left operand")
    };
    assert_eq!(first, &c.symbol("z"));
    assert_eq!(right, first);
    assert!(matches!(
        call.node(),
        crate::Node::Func(crate::Func::Sin, _)
    ));
    assert_eq!(
        c.doit(&held).unwrap(),
        c.mul_(vec![c.integer(2), c.symbol("z")])
    );
}
