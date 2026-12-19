//! Live Sum/Product and limits protocols.
use super::slim_ca1_support::*;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

static LIMITS_ATTRS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "ExprWithLimits",
    attrs: &[
        ("function", |c, value| {
            let e = require(c, value)?;
            Ok(Value::Expr(e.args()[0].clone()))
        }),
        ("limits", |c, value| {
            let e = require(c, value)?;
            Ok(Value::Tuple(
                e.args()[1..].iter().cloned().map(Value::Expr).collect(),
            ))
        }),
    ],
};
crate::register_value_attrs! { LIMITS_ATTRS }

fn rebuild(c: &Ctx<'_>, cls: &Value, f: Value, limits: &Value) -> Result<Value> {
    let mut args = vec![f];
    args.extend(items(c, limits)?);
    call(c, cls, args)
}
fn sum_product(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.value(0);
    let f = get(c, &e, "function")?;
    if !c.host.truthy(&get(c, &f, "is_extended_real")?)? {
        return Ok(Value::None);
    }
    let cls = module(c, "sympy", "Product")?;
    let exp = call(c, &module(c, "sympy", "exp")?, vec![f])?;
    let limits = get(c, &e, "limits")?;
    let p = rebuild(c, &cls, exp, &limits)?;
    call(c, &module(c, "sympy", "log")?, vec![p])
}
fn product_sum(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.value(0);
    let cls = module(c, "sympy", "Sum")?;
    let f = get(c, &e, "function")?;
    let log = call(c, &module(c, "sympy", "log")?, vec![f])?;
    let limits = get(c, &e, "limits")?;
    let s = rebuild(c, &cls, log, &limits)?;
    call(c, &module(c, "sympy", "exp")?, vec![s])
}
fn interval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.value(0);
    let x = a.value(1);
    let limits = items(c, &get(c, &e, "limits")?)?;
    let mut new = vec![];
    for l in limits {
        let head = item(c, &l, 0)?;
        new.push(if c.host.truthy(&c.host.rich_compare("!=", &head, &x)?)? {
            l
        } else {
            tuple(c, vec![x.clone(), a.value(2), a.value(3)])?
        });
    }
    let function = get(c, &e, "function")?;
    let cls = get(c, &e, "func")?;
    let mut args = vec![function];
    args.extend(new);
    call(c, &cls, args)
}
pub static PROPERTY: Op = Op::function(
    "slim_ca1_limits_property",
    "sympy_bela._runtime.slim_ca1_limits_property",
    &[pos("e", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    |c, a| {
        Ok(bela_concrete::slim_ca1::limits_property(
            &require(c, &a.value(0))?,
            &c.string(&a.value(1), "name")?,
        )?
        .map_or(Value::None, Value::Bool))
    },
);
pub static SUM_PRODUCT: Op = Op::function(
    "slim_ca1_sum_as_product",
    "sympy_bela._runtime.slim_ca1_sum_as_product",
    &[pos("e", Ty::Any)],
    Ty::Any,
    sum_product,
)
.borrow_objects();
pub static PRODUCT_SUM: Op = Op::function(
    "slim_ca1_product_as_sum",
    "sympy_bela._runtime.slim_ca1_product_as_sum",
    &[pos("e", Ty::Any)],
    Ty::Any,
    product_sum,
)
.borrow_objects();
pub static INTERVAL: Op = Op::function(
    "slim_ca1_limits_eval_interval",
    "sympy_bela._runtime.slim_ca1_limits_eval_interval",
    &[
        pos("e", Ty::Any),
        pos("x", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
    ],
    Ty::Any,
    interval,
)
.borrow_objects();
// Compatibility bindings share the descriptor, not a second wrapper/kernel.
pub static SUM_PRODUCT_ALIAS: Op = Op::function_alias(
    &SUM_PRODUCT,
    "sum_as_product",
    "sympy_bela._runtime.sum_as_product",
);
pub static PRODUCT_SUM_ALIAS: Op = Op::function_alias(
    &PRODUCT_SUM,
    "product_as_sum",
    "sympy_bela._runtime.product_as_sum",
);
pub static INTERVAL_ALIAS: Op =
    Op::function_alias(&INTERVAL, "eval_interval", "sympy_bela._runtime.eval_interval");
crate::register_ops! { PROPERTY, SUM_PRODUCT, PRODUCT_SUM, INTERVAL, SUM_PRODUCT_ALIAS, PRODUCT_SUM_ALIAS, INTERVAL_ALIAS, }
