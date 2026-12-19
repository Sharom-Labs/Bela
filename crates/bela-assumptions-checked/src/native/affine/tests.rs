use super::*;
use bela_core::{Context, assume::Fact};

#[test]
fn disjunction_disequality_and_nonvacuity() {
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
    let b = |k, l: &Expr, r: &Expr| c.logic_unevaluated(k, vec![l.clone(), r.clone()]).unwrap();
    let z = c.zero();
    let nonnegative = b(Compound::LessThan, &z, &x);
    let nonzero = b(Compound::Unequality, &x, &z);
    let positive = b(Compound::StrictLessThan, &z, &x);
    let contradiction = b(Compound::Equality, &x, &z);
    let mut cert = ask(&positive, &[nonnegative.clone(), nonzero.clone()]).unwrap();
    assert_eq!(cert.replay(), Some(true));
    let Trace::Affine(p) = &mut cert.0 else {
        panic!("affine trace")
    };
    assert_eq!(p.sums.len(), 2);
    p.sums[0].clear();
    assert_eq!(cert.replay(), None);
    assert!(ask(&positive, &[nonzero.clone(), contradiction]).is_none());
    let disjunction = b(Compound::Or, &nonnegative, &nonzero);
    assert_eq!(ask(&disjunction, &[]).unwrap().replay(), Some(true));
    assert!(ask(&positive, &[disjunction]).is_none());
}
