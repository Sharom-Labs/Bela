use super::*;
#[test]
fn limits_stop_after_the_first_excess_postorder_node() {
    let c = bela_core::Context::new();
    let x = c.symbol("x");
    let e = c.add([x, c.integer(1)]).unwrap();
    let mut count = 0;
    assert!(too_large(&e, 1, &mut count));
    assert_eq!(count, 2);
    let mut count = 0;
    assert!(!too_large(&e, 3, &mut count));
    assert_eq!(count, 3);
    let mut count = 0;
    assert!(too_large(&e, -1, &mut count));
    assert_eq!(count, 1);
}
#[test]
fn wrapped_docstring_pieces_are_not_reformatted() {
    assert_eq!(
        docstring(
            "f(x)",
            "x",
            "def f(x):\n    return x\n",
            &["from math import sin".into()]
        ),
        "Created with lambdify. Signature:\n\nf(x)\n\nExpression:\n\nx\n\nSource code:\n\ndef f(x):\n    return x\n\n\nImported modules:\n\nfrom math import sin"
    );
}
