use super::*;
use bela_core::{Context, Func, assume::Fact};

#[test]
fn homogeneous_witness_never_rejects_a_real_parameter_fiber() {
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Positive, true)]).unwrap();
    let t = c.intern(Node::Func(Func::Exp, vec![c.one()].into()));
    let a = c.mul_(vec![x.clone(), t.clone()]);
    let b = c.pow_(&c.add_(vec![a.clone(), x.clone()]), &c.int(2));
    let factorized = c.pow_(
        &c.mul_(vec![x.clone(), c.add_(vec![t, c.one()])]),
        &c.int(2),
    );
    assert!(homogeneous_residual_nonzero(
        &c.sub_(&b, &c.pow_(&a, &c.int(2)))
    ));
    assert!(!homogeneous_residual_nonzero(&c.sub_(&b, &factorized)));
    // At x=1 this differs from zero, but x=2 remains a root.
    assert!(!homogeneous_residual_nonzero(&c.sub_(&x, &c.int(2))));
}
