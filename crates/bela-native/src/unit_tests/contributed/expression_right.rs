use super::op_expression_head::{context, of};
use bela_core::Compound;

#[test]
fn test_expression_right() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let sum = c.add([x.clone(), c.one()]).unwrap();
    let less = c.relational(Compound::StrictLessThan, &x, &y).unwrap();
    assert_eq!(of("right", &less).unwrap(), y);
    let at_least = c.relational(Compound::GreaterThan, &y, &sum).unwrap();
    assert_eq!(of("right", &at_least).unwrap(), sum);
    assert!(of("right", &sum).is_err());
}
