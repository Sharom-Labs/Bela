//! Plain recurrence codec for exact engine-owned series propagation.
use crate::context::readers::list;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use std::sync::Arc;
use bela_core::Error;
use bela_holonomic::sequence::{self, HSeq};
use bela_holonomic::{Alg, Base, Op as Recurrence};
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;

fn extend(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let domain = bela_native_poly_values::value_policy::domain(c, &a.value(2))?
        .ok_or_else(|| Error::Type("expected a polynomial coefficient domain".into()))?;
    let x = a.expr(c, 1)?;
    let base = Base::with_gen(&domain, &x).map_err(bela_holonomic::api::core_error)?;
    let alg = Arc::new(Alg {
        base,
        gen_symbol: c.core.symbol("Sn"),
        shift: true,
    });
    let coefficients = list(c, &a.value(0))?
        .iter()
        .map(|v| {
            let e = c.sympify_expr(v)?;
            alg.base
                .from_sympy(&e)
                .map_err(|e| bela_holonomic::api::core_error(e).into())
        })
        .collect::<Result<Vec<_>>>()?;
    if coefficients.is_empty() {
        return Err(Error::InvalidArgument("empty recurrence".into()).into());
    }
    let rec = Recurrence::new(coefficients, &alg);
    let u0 = list(c, &a.value(3))?
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    if u0.len() < rec.order() {
        return Err(Error::Type("Not Enough Initial Conditions".into()).into());
    }
    let values = sequence::extend(&HSeq { rec, u0 }, c.index(&a.value(4), "n")?)
        .map_err(bela_holonomic::api::core_error)?;
    Ok(Value::List(values.into_iter().map(Value::Expr).collect()))
}
pub static EXTEND: Op = Op::function(
    "_slim_ho1_sequence_extend",
    "sympy_bela._runtime._slim_ho1_sequence_extend",
    &[
        pos("coefficients", Ty::Any),
        pos("variable", Ty::Expr),
        pos("domain", Ty::Any),
        pos("u0", Ty::Any),
        pos("n", Ty::Int),
    ],
    Ty::Any,
    extend,
);
crate::register_ops! { EXTEND }
