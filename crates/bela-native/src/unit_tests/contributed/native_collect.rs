use super::op_native_algebra_support::{context, expr};
use crate::{Ctx, NativeHost};

#[test]
fn test_native_collect() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let (x, a, b) = (c.symbol("x"), c.symbol("a"), c.symbol("b"));
    let input = c
        .add([
            c.mul([a.clone(), x.clone()]).unwrap(),
            c.mul([b.clone(), x.clone()]).unwrap(),
            c.one(),
        ])
        .unwrap();
    let collected = expr(&ctx, "native.collect", &[input, x.clone()]);
    assert_eq!(
        collected,
        c.add([c.mul([x, c.add([a, b]).unwrap()]).unwrap(), c.one()])
            .unwrap()
    );
}
