use super::*;
#[test]
fn native_maxima_compositions() {
    bela_engine::install_all();
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let x = Value::Expr(c.core.symbol("x"));
    let args = vec![x.clone(), x, Value::int(1), Value::int(4)];
    let sum = SUM
        .run(
            &c,
            &crate::bind::<String>(&SUM, args.clone(), vec![]).unwrap(),
        )
        .unwrap();
    let product = PRODUCT
        .run(&c, &crate::bind::<String>(&PRODUCT, args, vec![]).unwrap())
        .unwrap();
    assert_eq!(sum.py_str().unwrap(), "10");
    assert_eq!(product.py_str().unwrap(), "24");
}
