use super::*;
use crate::array_expr::{self as ae, ArrClass as A};

#[test]
fn symbolic_coefficient_sum_preserves_domain_and_shape() {
    crate::test_support::install_subsystems();
    use crate::assume::Fact;
    let ctx = crate::Context::new();
    let i = ctx.symbol("i");
    let n = ctx
        .symbol_with("n", &[(Fact::Integer, true), (Fact::Positive, true)])
        .unwrap();
    let a = elements::array_symbol(&ctx, &ctx.symbol("A"), vec![ctx.int(2)]).unwrap();
    let function = product::new(&ctx, vec![i.clone(), a.clone()], false).unwrap();
    let limit = ctx.tuple(&[i.clone(), ctx.one(), n.clone()]).unwrap();
    let e = ctx
        .limits_new(
            crate::array_expr::sum_head(),
            &function,
            std::slice::from_ref(&limit),
            1,
        )
        .unwrap();
    let scalar = ctx.limits_new(Compound::Sum, &i, &[limit], 1).unwrap();
    let weight = ctx.limits_doit(&scalar, false).unwrap();
    let expected = product::new(&ctx, vec![weight, a.clone()], true).unwrap();
    assert_eq!(doit(&e, false).unwrap(), expected);
    let k = ctx.symbol_with("k", &[(Fact::Integer, true)]).unwrap();
    let unknown = ctx.subs(&e, &n, &k).unwrap();
    assert_eq!(doit(&unknown, false).unwrap(), unknown);
    let empty = ctx.subs(&unknown, &k, &ctx.int(-2)).unwrap();
    assert_eq!(
        doit(&empty, false).unwrap(),
        elements::zero_array(&ctx, vec![ctx.int(2)]).unwrap()
    );
}

#[test]
fn native_sum_binds_and_evaluates_without_python() {
    let ctx = crate::Context::new();
    let i = ctx.symbol("i");
    let n = ctx.symbol("n");
    let a = elements::array_symbol(&ctx, &ctx.symbol("A"), vec![ctx.int(2)]).unwrap();
    let f = product::new(&ctx, vec![i.clone(), a.clone()], false).unwrap();
    let limit = ctx.tuple(&[i.clone(), ctx.zero(), n.clone()]).unwrap();
    let e = ctx
        .limits_new(crate::array_expr::sum_head(), &f, &[limit], 1)
        .unwrap();
    let free = ctx.free_symbols(&e);
    assert!(!free.contains(&i));
    assert!(free.contains(&n));
    assert_eq!(crate::assume::facts(&e).zero(), Some(false));
    let finite = ctx.subs(&e, &n, &ctx.int(2)).unwrap();
    let actual = ctx.limits_doit(&finite, false).unwrap();
    let expected = product::new(&ctx, vec![ctx.int(3), a], true).unwrap();
    assert_eq!(actual, expected);
    assert!(ae::is(&ctx.subs(&e, &i, &ctx.int(7)).unwrap(), A::ArraySum));
    assert_eq!(ctx.subs(&e, &i, &ctx.int(7)).unwrap(), e);
}
