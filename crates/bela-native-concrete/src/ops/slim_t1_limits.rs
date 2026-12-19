//! The residual limits-class selector, independent of Python type objects.
use crate::op::{Op, Ty, pos};
use bela_core::{Compound, Error, Result};

pub fn kind_of(name: &str) -> Result<Compound> {
    match name {
        "Sum" => Ok(Compound::Sum),
        "ArraySum" => Ok(bela_tensor::array_expr::sum_head()),
        "Product" => Ok(Compound::Product),
        "Integral" => Ok(Compound::Integral),
        "NonElementaryIntegral" => Ok(Compound::NonElementaryIntegral),
        _ => Err(Error::InvalidArgument(format!(
            "not a class with limits: {name}"
        ))),
    }
}

pub static NEW: Op = Op::function(
    "slim_t1_limits_new",
    "sympy_bela._runtime.slim_t1_limits_new",
    &[
        pos("class_", Ty::Str),
        pos("function", Ty::Any),
        pos("symbols", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let kind = kind_of(&c.string(&a.value(0), "class")?)?;
        let limits = crate::object::iter::items(c, &a.value(2))?;
        crate::ops::concrete::limits_new(c, kind, a.value(1), &limits)
    },
);
crate::register_ops! { NEW }
