use super::{Operand, Quaternion};
use crate::expr::Context;
#[allow(unused_imports)]
use crate::prelude::*;

fn q(c: &Context, xs: [i64; 4]) -> Quaternion {
    let [a, b, cc, d] = xs.map(|x| c.int(x));
    c.quat(a, b, cc, d).unwrap()
}

#[test]
fn scalar_and_sub() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let q1 = q(&c, [1, 2, 3, 4]);
    let d = c.quaternion_sub(&q1, &Operand::Quat(q1.clone())).unwrap();
    assert_eq!(d.args(), q(&c, [0, 0, 0, 0]).args());
    let x = c.symbol("x");
    let s = c.quaternion_add(&q1, &Operand::Scalar(x.clone())).unwrap();
    assert_eq!(s.a, c.op_add(&c.one(), &x));
}
