//! Source DMF differentiation over genuine fraction/domain owners.
use crate::object::{attr, class};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};

pub static DMFDIFF: Op = Op::function(
    "DMFdiff",
    "sympy.holonomic.holonomic.DMFdiff",
    &[pos("frac", Ty::Any), pos("K", Ty::Any)],
    Ty::Any,
    dmfdiff,
)
.borrow_objects();

fn dmfdiff(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let fraction = a.value(0);
    let domain = a.value(1);
    let default =
        class::spec("sympy.polys.polyclasses.DMF").expect("registered dense fraction class");
    let dmf = c.host.module_value(
        "sympy.holonomic.holonomic",
        "DMF",
        Value::ClassIdentity(default.identity()),
    )?;
    if !c.host.instance_of(&fraction, &dmf)? {
        return attr::call(c, &fraction, "diff", vec![]);
    }
    let p = attr::call(c, &domain, "numer", vec![fraction.clone()])?;
    let q = attr::call(c, &domain, "denom", vec![fraction])?;
    let negative_p = raw_ops::negate(c, &p)?;
    let q_diff = attr::call(c, &q, "diff", vec![])?;
    let left = raw_ops::binary(c, Arith::Mul, &negative_p, &q_diff)?;
    let p_diff = attr::call(c, &p, "diff", vec![])?;
    let right = raw_ops::binary(c, Arith::Mul, &q, &p_diff)?;
    let numerator = raw_ops::binary(c, Arith::Add, &left, &right)?;
    let denominator = raw_ops::square(c, &q)?;
    let numerator = attr::call(c, &numerator, "to_list", vec![])?;
    let denominator = attr::call(c, &denominator, "to_list", vec![])?;
    c.host
        .call_object(&domain, vec![Value::Tuple(vec![numerator, denominator])])
}

crate::register_ops! { DMFDIFF }
