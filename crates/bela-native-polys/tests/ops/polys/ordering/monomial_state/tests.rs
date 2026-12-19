use super::*;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[test]
fn signed_unbounded_exponents_and_zip_semantics() {
    let huge: Integer = "184467440737095516170000".parse().unwrap();
    let m = Monomial {
        exponents: vec![huge.clone(), (-3).into(), 8.into()],
        generators: Value::None,
    };
    assert_eq!(
        m.multiply(&[1.into(), 4.into()]).exponents,
        vec![huge.add(&1.into()), 1.into()]
    );
    assert_eq!(
        m.gcd(&[2.into(), 7.into()]).exponents,
        vec![2.into(), (-3).into()]
    );
    assert_eq!(
        m.lcm(&[2.into(), 7.into()]).exponents,
        vec![huge.clone(), 7.into()]
    );
    assert!(m.quotient(&[2.into(), 7.into()]).is_none());
    assert_eq!(
        m.quotient(&[2.into()]).unwrap().exponents,
        vec![huge.sub(&2.into())]
    );
}
#[test]
fn constructor_and_generator_expression() {
    let core = bela_core::Context::global();
    let ctx = Ctx::new(core, &crate::NativeHost);
    let x = core.symbol("x");
    let monomial = construct(
        &ctx,
        Value::Tuple(vec![Value::Float(2.75), Value::Int((-3).into())]),
        Value::Tuple(vec![Value::Expr(x.clone())]),
    )
    .unwrap();
    let m = snapshot(&monomial).unwrap();
    assert_eq!(m.exponents, vec![2.into(), (-3).into()]);
    assert_eq!(
        m.as_expr(&ctx, None).unwrap().to_expr().unwrap(),
        core.pow(&x, &core.integer(2)).unwrap()
    );
    let parsed = construct(
        &ctx,
        Value::Expr(core.pow(&x, &core.integer(7)).unwrap()),
        Value::None,
    )
    .unwrap();
    assert_eq!(snapshot(&parsed).unwrap().exponents, vec![7.into()]);
    let text = construct(&ctx, Value::Str("x**9".into()), Value::None).unwrap();
    assert_eq!(snapshot(&text).unwrap().exponents, vec![9.into()]);
    assert!(
        construct(
            &ctx,
            Value::Expr(core.add([x, core.one()]).unwrap()),
            Value::None
        )
        .is_err()
    );
}
