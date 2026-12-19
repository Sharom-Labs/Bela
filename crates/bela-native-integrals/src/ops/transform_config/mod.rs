//! Fourier-type transform normalizations shared by both adapters.
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Value};
use bela_core::Special;
fn configuration(ctx: &Ctx<'_>, mode: u8) -> Result<Value> {
    let c = ctx.core;
    Ok(match mode {
        0 => Value::int(1),
        1 => Value::Expr(c.one()),
        2 | 3 => Value::Expr(c.mul([
            c.integer(if mode == 2 { -2 } else { 2 }),
            c.special(Special::Pi),
        ])?),
        _ => Value::Expr(c.div(&c.sqrt(&c.integer(2))?, &c.sqrt(&c.special(Special::Pi))?)?),
    })
}
macro_rules! config_shape {
    ($id:ident, $class:literal, $method:literal, $mode:literal) => {
        pub static $id: Op = Op::method(
            concat!($class, ".", $method),
            concat!("sympy.integrals.transforms.", $class, ".", $method),
            $class,
            &[pos("self", Ty::Any)],
            Ty::Any,
            |ctx, _a| configuration(ctx, $mode),
        );
    };
}
config_shape!(FOURIERTRANSFORM_B, "FourierTransform", "b", 2);
config_shape!(INVERSEFOURIERTRANSFORM_B, "InverseFourierTransform", "b", 3);
config_shape!(SINETRANSFORM_A, "SineTransform", "a", 4);
config_shape!(INVERSESINETRANSFORM_A, "InverseSineTransform", "a", 4);
config_shape!(COSINETRANSFORM_A, "CosineTransform", "a", 4);
config_shape!(INVERSECOSINETRANSFORM_A, "InverseCosineTransform", "a", 4);

config_shape!(FOURIERTRANSFORM_A, "FourierTransform", "a", 0);
config_shape!(INVERSEFOURIERTRANSFORM_A, "InverseFourierTransform", "a", 0);
config_shape!(SINETRANSFORM_B, "SineTransform", "b", 1);
config_shape!(INVERSESINETRANSFORM_B, "InverseSineTransform", "b", 1);
config_shape!(COSINETRANSFORM_B, "CosineTransform", "b", 1);
config_shape!(INVERSECOSINETRANSFORM_B, "InverseCosineTransform", "b", 1);
