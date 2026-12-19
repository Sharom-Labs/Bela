//! Second-quantization commutators through live doit and Wick callbacks.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_physics::secondquant::WicksOpts;
use bela_core::Node;
const HOME: &str = "sympy.physics.secondquant";
fn flag(c: &Ctx<'_>, a: &Args, name: &str, default: bool) -> Result<bool> {
    a.varkw
        .iter()
        .find(|(key, _)| key == name)
        .map_or(Ok(default), |(_, value)| c.truthy(value))
}
fn evaluate(c: &Ctx<'_>, value: &Value, a: &Args) -> Result<Value> {
    if c.host.exports_containers() {
        attr::call_kw(c, value, "doit", vec![], a.varkw.clone())
    } else {
        let expr = c.sympify_expr(value)?;
        if matches!(expr.node(), Node::Add(_) | Node::Mul(_)) && !flag(c, a, "deep", true)? {
            return Ok(Value::Expr(expr));
        }
        Ok(Value::Expr(c.core.sq_doit_hinted(
            &expr,
            flag(c, a, "wicks", false)?,
            flag(c, a, "remove_brackets", true)?,
        )?))
    }
}
fn wick_product(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    let wick = base::global_value(c, HOME, "wicks", Value::Builtin("_comm_wicks98"))?;
    let product = c.host.mul(c.core, left, right)?;
    if matches!(wick, Value::Builtin("_comm_wicks98")) {
        Ok(Value::Expr(
            c.core
                .sq_wicks(&c.sympify_expr(&product)?, WicksOpts::new())?,
        ))
    } else {
        base::construct(c, &wick, vec![product], vec![])
    }
}
fn doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let args = if !c.host.exports_containers()
        && let Value::Expr(expr) = &value
        && let Node::Compound(bela_physics::secondquant::head::COMMUTATOR, args) = expr.node()
    {
        Value::Tuple(args.iter().cloned().map(Value::Expr).collect())
    } else {
        attr::get(c, &value, "args")?
    };
    let mut left = slot::get_item(c, &args, &Value::int(0))?;
    // The Source reloads self.args before the second subscript.
    let args = if !c.host.exports_containers() {
        args
    } else {
        attr::get(c, &value, "args")?
    };
    let mut right = slot::get_item(c, &args, &Value::int(1))?;
    if flag(c, a, "wicks", false)? {
        left = evaluate(c, &left, a)?;
        right = evaluate(c, &right, a)?;
        let attempt = (|| {
            let forward = wick_product(c, &left, &right)?;
            let backward = wick_product(c, &right, &left)?;
            crate::raw_ops::binary(c, crate::Arith::Sub, &forward, &backward)
        })();
        match attempt {
            Ok(result) => return Ok(result),
            Err(error) => {
                let contraction = base::global_value(
                    c,
                    HOME,
                    "ContractionAppliesOnlyToFermions",
                    Value::Class("ContractionAppliesOnlyToFermions".into()),
                )?;
                if !c.host.exception_matches(&error, &contraction)? {
                    let theorem = base::global_value(
                        c,
                        HOME,
                        "WicksTheoremDoesNotApply",
                        Value::Class("WicksTheoremDoesNotApply".into()),
                    )?;
                    if !c.host.exception_matches(&error, &theorem)? {
                        return Err(error);
                    }
                }
            }
        }
    }
    let forward = c.host.mul(c.core, &left, &right)?;
    let backward = c.host.mul(c.core, &right, &left)?;
    let difference = crate::raw_ops::binary(c, crate::Arith::Sub, &forward, &backward)?;
    evaluate(c, &difference, a)
}
pub static COMMUTATOR_DOIT: Op = Op::method(
    "Commutator.doit",
    "sympy.physics.secondquant.Commutator.doit",
    "SQCommutator",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    doit,
)
.borrow_objects();
crate::register_ops! { COMMUTATOR_DOIT }
