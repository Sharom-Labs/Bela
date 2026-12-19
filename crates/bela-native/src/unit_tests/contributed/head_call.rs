use super::op_expression_head::{call, context, expr, sin};
use crate::Value;

#[test]
fn test_head_call() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let head = |e| call("head", vec![Value::Expr(e)]).unwrap();
    let apply = |h: Value, args: &[bela_core::Expr]| {
        let mut all = vec![h];
        all.extend(args.iter().cloned().map(Value::Expr));
        call("apply_head", all)
    };
    // Construction rules run again on the new arguments.
    let add = head(c.add([x.clone(), y.clone()]).unwrap());
    let twice = c.mul([c.int(2), x.clone()]).unwrap();
    assert_eq!(expr(apply(add, &[x.clone(), x.clone()]).unwrap()), twice);
    let power = head(c.pow(&x, &y).unwrap());
    assert_eq!(
        expr(apply(power.clone(), &[x.clone(), c.int(0)]).unwrap()),
        c.one()
    );
    assert_eq!(expr(apply(head(sin(&x)), &[c.int(0)]).unwrap()), c.int(0));
    // Arity is checked.
    assert!(apply(power, &[x]).is_err());
}
