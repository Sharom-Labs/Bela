use crate::expr::Context;

use crate::assume::Fact;

#[test]
fn symbolic_termination_requires_regular_lower_parameters() {
    let c = Context::new();
    let n = c
        .symbol_with("n", &[(Fact::Integer, true), (Fact::Positive, true)])
        .unwrap();
    let upper = c.sub_(&c.one(), &n);
    assert!(c.hyper_terminates_safely(std::slice::from_ref(&upper), &[]));
    assert!(c.hyper_terminates_safely(std::slice::from_ref(&upper), &[c.int(2)]));
    assert!(!c.hyper_terminates_safely(std::slice::from_ref(&upper), &[c.symbol("b")]));
    assert!(!c.hyper_terminates_safely(&[upper], &[c.int(-2)]));
}
