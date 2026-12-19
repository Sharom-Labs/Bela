use super::Pv;
use crate::display::to_str;
use crate::expr::Context;
#[allow(unused_imports)]
use crate::prelude::*;

#[test]
fn python_int_division_is_a_float() {
    let c = Context::new();
    let q = c.pv_div(&Pv::int(3), &Pv::int(2)).unwrap();
    assert!(matches!(q, Pv::Float(f) if f == 1.5));
    let z = c.pv_mul(&Pv::int(0), &Pv::E(c.symbol("x"))).unwrap();
    assert_eq!(to_str(z.expr().unwrap()), "0");
}
