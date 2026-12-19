use super::op_expression_head::{context, of};
use bela_core::Compound;

#[test]
fn test_expression_term() {
    let c = context();
    let (k, n) = (c.symbol("k"), c.symbol("n"));
    let square = c.pow(&k, &c.int(2)).unwrap();
    let limit = c.tuple(&[k.clone(), c.one(), n]).unwrap();
    for kind in [Compound::Sum, Compound::Product] {
        let e = c
            .limits_new(kind, &square, std::slice::from_ref(&limit), 1)
            .unwrap();
        assert_eq!(of("term", &e).unwrap(), square);
    }
    let integral = c
        .limits_new(Compound::Integral, &square, &[limit], 1)
        .unwrap();
    assert!(of("term", &integral).is_err());
}
