use super::*;
use crate::assume::Fact;

#[test]
fn inverse_zero_has_undefined_components_not_real_zero() {
    let c = Context::new();
    for base in [c.zero(), c.symbol_with("z", &[(Fact::Zero, true)]).unwrap()] {
        let input = c.intern(Node::Pow([base, c.int(-2)]));
        assert_eq!(c.as_real_imag_pub(&input).unwrap(), (c.nan(), c.nan()));
    }
    let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
    let input = c.intern(Node::Pow([x, c.int(-1)]));
    assert_eq!(c.as_real_imag_pub(&input).unwrap(), (input, c.zero()));
}
