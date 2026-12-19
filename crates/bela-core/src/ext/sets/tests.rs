use super::{Sets, Uninstalled};
use crate::{Compound, Context, Error, Func};

#[test]
fn absent_service_is_not_a_mathematical_result() {
    let c = Context::new();
    assert!(matches!(
        Uninstalled.finite_set(&c, vec![c.one()], true),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        Uninstalled.set_is_subset(&c, &c.empty_set(), &c.reals()),
        Err(Error::Unsupported(_))
    ));
    let setexpr = c
        .set_unevaluated(Compound::SetExpr, vec![c.empty_set()])
        .unwrap();
    assert!(matches!(
        Uninstalled.setexpr_eval_class(&c, &setexpr, Func::Sin),
        Err(Error::Unsupported(_))
    ));
    assert_eq!(c.elements(&c.empty_set()), &[]);
    assert_eq!(
        c.set_rebuild(Compound::EmptySet, vec![]).unwrap(),
        c.empty_set()
    );
    assert!(c.setexpr_eval_func(Func::Sin, &[c.symbol("x")]).is_none());
    assert!(c.setexpr_eval_func(Func::Abs, &[setexpr]).is_none());
}
