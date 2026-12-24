use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Context, Special};

/// The series 1 + 1/z + 1/z**2 + ... is z/(z - 1), which is 2 at z = 2, where
/// Abs(z) > 1.
#[test]
fn test_z_transform() {
    bela_engine::install_all();
    let c = Context::new();
    let ctx = Ctx::new(&c, &NativeHost);
    let (n, z) = (c.symbol("n"), c.symbol("z"));
    let op = find("sympy_bela.ext.z_transform").unwrap();
    let args = [c.one(), n, z.clone()].map(Value::Expr).to_vec();
    let Value::Tuple(result) = op.run(&ctx, &bind::<&str>(op, args, []).unwrap()).unwrap() else {
        panic!("expected the value, the radius, and the condition");
    };
    let result: Vec<_> = result.iter().map(|v| ctx.convert(v).unwrap()).collect();
    let at_two = c.subs(&result[0], &z, &c.int(2)).unwrap();
    assert_eq!(at_two, c.int(2));
    assert_eq!(result[1], c.one());
    assert_eq!(result[2], c.special(Special::True));
}
