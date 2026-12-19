//! Portable Gruntz MRV sets and rewriting, using the existing SubsSet class.
use crate::object::{attr, base, iter, slot};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Expr};

pub static MRV: Op = Op::function(
    "mrv",
    "sympy.series.gruntz.mrv",
    &[pos("e", Ty::Expr), pos("x", Ty::Expr)],
    Ty::Any,
    mrv,
);

fn mrv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (e, x) = (a.expr(c, 0)?, a.expr(c, 1)?);
    let ((items, rewrites), exps) = c.core.gruntz_mrv(&e, &x)?;
    let spec = &super::subsset_object::SUBSSET;
    let set = base::call_global(c, spec.module, "SubsSet", vec![], vec![], |c, _| {
        base::construct(c, &Value::ClassIdentity(spec.identity()), vec![], vec![])
    })?;
    for (key, value) in items {
        slot::set_item(c, &set, Value::Expr(key), Value::Expr(value))?;
    }
    let target = attr::get(c, &set, "rewrites")?;
    for (key, value) in rewrites {
        slot::set_item(c, &target, Value::Expr(key), Value::Expr(value))?;
    }
    Ok(Value::Tuple(vec![set, Value::Expr(exps)]))
}

pub static REWRITE: Op = Op::function(
    "rewrite",
    "sympy.series.gruntz.rewrite",
    &[
        pos("e", Ty::Expr),
        pos("Omega", Ty::Any),
        pos("x", Ty::Expr),
        pos("wsym", Ty::Any),
    ],
    Ty::Any,
    rewrite,
)
.borrow_objects();

/// Transport a SubsSet mapping without changing its keys, values or rewrites.
fn pairs(c: &Ctx<'_>, mapping: &Value) -> Result<Vec<(Expr, Expr)>> {
    let items = attr::call(c, mapping, "items", vec![])?;
    iter::items(c, &items)?
        .into_iter()
        .map(|pair| {
            let pair = iter::items(c, &pair)?;
            if pair.len() != 2 {
                return Err(Error::Type("expected a pair".into()).into());
            }
            Ok((c.sympify_expr(&pair[0])?, c.sympify_expr(&pair[1])?))
        })
        .collect()
}

fn rewrite(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let omega = a.value(1);
    let spec = &super::subsset_object::SUBSSET;
    let class = base::global_value(
        c,
        spec.module,
        "SubsSet",
        Value::ClassIdentity(spec.identity()),
    )?;
    if !c.host.instance_of(&omega, &class)? {
        return Err(Error::Type("Omega should be an instance of SubsSet".into()).into());
    }
    let e = a.expr(c, 0)?;
    let items = pairs(c, &omega)?;
    let rewrites = pairs(c, &attr::get(c, &omega, "rewrites")?)?;
    let (x, w) = (a.expr(c, 2)?, c.sympify_expr(&a.value(3))?);
    let (result, logw) = c.core.gruntz_rewrite(&e, (items, rewrites), &x, &w)?;
    Ok(Value::Tuple(vec![Value::Expr(result), Value::Expr(logw)]))
}

crate::register_ops! { MRV, REWRITE, }
