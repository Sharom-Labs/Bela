//! The existing division-error policy (`Rational.from_coprime_ints` lives in
//! numeric_construct34).
use crate::object::base;
use crate::op::{Lit, Ty, opt};
use crate::{Args, Ctx, Op, Result, Value};

pub static SETERR: Op = Op::function(
    "seterr",
    "sympy.core.numbers.seterr",
    &[opt("divide", Ty::Truthy, Lit::Bool(false))],
    Ty::Any,
    seterr,
);

fn seterr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let divide = a.truthy(c, 0)?;
    if bela_core::divide_raises() != divide {
        base::call_global(
            c,
            "sympy.core.cache",
            "clear_cache",
            vec![],
            vec![],
            |c, _| {
                let op = &crate::ops::core::CLEAR_CACHE;
                let args = crate::bind(op, vec![], Vec::<(String, Value)>::new())?;
                op.run(c, &args)
            },
        )?;
        bela_core::set_divide_raises(divide);
    }
    Ok(Value::None)
}

crate::register_ops! { SETERR, }
