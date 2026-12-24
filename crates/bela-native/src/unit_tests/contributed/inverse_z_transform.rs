use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

/// z/(z - 2) = 1 + 2/z + 4/z**2 + ...
#[test]
fn test_inverse_z_transform() {
    bela_engine::install_all();
    let c = Context::new();
    let ctx = Ctx::new(&c, &NativeHost);
    let (n, z) = (c.symbol("n"), c.symbol("z"));
    let op = find("sympy_bela.ext.inverse_z_transform").unwrap();
    let transform = c.div(&z, &c.sub(&z, &c.int(2)).unwrap()).unwrap();
    let args = [transform, z, n.clone()].map(Value::Expr).to_vec();
    let result = op.run(&ctx, &bind::<&str>(op, args, []).unwrap()).unwrap();
    let sequence = ctx.convert(&result).unwrap();
    for (index, term) in [1, 2, 4, 8].into_iter().enumerate() {
        let found = c.subs(&sequence, &n, &c.int(index as i64)).unwrap();
        assert_eq!(found, c.int(term));
    }
}
