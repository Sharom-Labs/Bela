use super::*;
#[test]
fn shared_nonbinding_dags_remain_shared() {
    let c = Context::new();
    let x = c.symbol("x");
    let mut body = x.clone();
    for _ in 0..28 {
        body = c.add_(vec![
            c.func_(crate::Func::Sin, vec![body.clone()]),
            c.func_(crate::Func::Cos, vec![body]),
        ]);
    }
    assert_eq!(c.basic_as_dummy(&body).unwrap(), body);
    let lambda = c.lambda1(&c.symbol("y"), &body).unwrap();
    let expected = c.lambda1(&c.symbol("_0"), &body).unwrap();
    assert_eq!(c.basic_as_dummy(&lambda).unwrap(), expected);
}

#[test]
fn canonical_integral_limits_preserve_free_shadow() {
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let canonical = c.symbol("_0");
    for kind in [Compound::Integral, Compound::Sum, Compound::Product] {
        let limit = c.tuple_(vec![x.clone(), x.clone(), y.clone()]);
        let original = c.limits_new_(kind, &x, vec![limit], 1).unwrap();
        let limit = c.tuple_(vec![canonical.clone(), x.clone(), y.clone()]);
        let expected = c.limits_new_(kind, &canonical, vec![limit], 1).unwrap();
        assert_eq!(c.as_dummy(&original).unwrap(), expected);
    }
    let indefinite = c.integral_indef(&x, &x).unwrap();
    assert_eq!(c.as_dummy(&indefinite).unwrap(), indefinite);
}
#[test]
fn canonical_subs_uses_source_neutral_substitution() {
    let c = Context::new();
    let x = c.symbol("x");
    let canonical = c.symbol("_0");
    let f = c.func_(crate::Func::Sin, vec![x.clone()]);
    let sub = c
        .subs_node(&f, std::slice::from_ref(&x), std::slice::from_ref(&x))
        .unwrap();
    let renamed = c.as_dummy(&sub).unwrap();
    assert_eq!(renamed.args()[0].args(), std::slice::from_ref(&canonical));
    assert_eq!(renamed.args()[1].args(), std::slice::from_ref(&canonical));
    // Source Subs._eval_subs treats a fresh atomic replacement as
    // neutral and renames its point too, unlike Integral's binding.
    assert_eq!(renamed.args()[2].args(), std::slice::from_ref(&canonical));
}

#[test]
fn canonical_names_use_dummy_names_not_printed_names() {
    let c = Context::new();
    let x = c.symbol("x");
    let free = c.dummy(Some("_0"), &[], None).unwrap();
    let body = c.add_(vec![x.clone(), free.clone()]);
    let limit = c.tuple_(vec![x.clone(), c.zero(), c.one()]);
    let integral = c.integral_(&body, vec![limit]).unwrap();
    let renamed = c.as_dummy(&integral).unwrap();
    let expected = c.add_(vec![c.symbol("_1"), free]);
    assert_eq!(renamed.args()[0], expected);
    assert_eq!(renamed.args()[1].args()[0], c.symbol("_1"));
}
