use super::op_expression_head::{context, of};
use bela_core::Compound;

#[test]
fn test_expression_left() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let sum = c.add([x.clone(), c.one()]).unwrap();
    let less = c.relational(Compound::StrictLessThan, &x, &y).unwrap();
    assert_eq!(of("left", &less).unwrap(), x);
    let at_least = c.relational(Compound::GreaterThan, &y, &sum).unwrap();
    assert_eq!(of("left", &at_least).unwrap(), y);
    assert!(of("left", &sum).is_err());
}
