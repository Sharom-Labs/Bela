//! Relational equality composes the shared expression-equality proof.
use crate::{
    Value,
    bind::{Args, bind},
    context::Ctx,
    error::Result,
    op::{Lit, Op, Ty, opt, pos},
};
use bela_core::{Compound, Expr, Node};
fn kind(e: &Expr) -> Option<Compound> {
    match e.node() {
        Node::Compound(k, _) if k.is_relational() => Some(*k),
        _ => None,
    }
}
/// Whether a solution of the equation `e`, found where `e` is linear in one of
/// its symbols with a number as the slope, doesn't solve `other`.
fn solution_fails(c: &Ctx<'_>, e: &Expr, other: &Expr) -> Result<bool> {
    if [e, other]
        .iter()
        .flat_map(|e| e.args())
        .any(|side| !bela_core::build::logic::is_expr(side))
    {
        return Ok(false);
    }
    let difference = |e: &Expr| c.core.sub(&e.args()[0], &e.args()[1]);
    let left = c.core.expand(&difference(e)?)?;
    let (zero, one) = (c.core.integer(0), c.core.integer(1));
    for s in c.core.free_symbols_sorted(&left) {
        let constant = c.core.subs(&left, &s, &zero)?;
        let slope = c
            .core
            .expand(&c.core.sub(&c.core.subs(&left, &s, &one)?, &constant)?)?;
        if slope.is_zero() || slope.as_number().is_none() {
            continue;
        }
        let line = c
            .core
            .add([c.core.mul([slope.clone(), s.clone()])?, constant.clone()])?;
        if !c.core.expand(&c.core.sub(&left, &line)?)?.is_zero() {
            continue;
        }
        let solution = c.core.neg(&c.core.div(&constant, &slope)?)?;
        let residual = c.core.subs(&difference(other)?, &s, &solution)?;
        return Ok(c.core.equals(&residual, &zero)? == Some(false));
    }
    Ok(false)
}
fn equals(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    let Some(mut other) = c.host.basic_expr(&a.value(1))? else {
        return Ok(Value::None);
    };
    let Some(mut bk) = kind(&other) else {
        return Ok(Value::None);
    };
    let ak = kind(&e).ok_or_else(|| bela_core::Error::Type("expected a Relational".into()))?;
    let rev = c.core.rel_reversed(&e).unwrap();
    if c.host
        .eq(&Value::Expr(other.clone()), &Value::Expr(e.clone()))?
        || c.host.eq(&Value::Expr(other.clone()), &Value::Expr(rev))?
    {
        return Ok(Value::Bool(true));
    }
    let side = |left: &Expr, right: &Expr| -> Result<Value> {
        let l = Value::Expr(left.clone());
        let r = Value::Expr(right.clone());
        if c.host.overrides(&l, "equals") {
            let v = c.host.call_method_preserving(
                &l,
                "equals",
                vec![r],
                vec![("failing_expression".into(), a.value(2))],
            )?;
            return Ok(if c.host.same_object(&v, &Value::Bool(true)) {
                Value::Bool(true)
            } else if c.host.same_object(&v, &Value::Bool(false)) {
                Value::Bool(false)
            } else {
                v
            });
        }
        let op = &super::expr_equals::COMPONENT_EQUALS;
        op.run(c, &bind::<String>(op, vec![l, r, a.value(2)], vec![])?)
    };
    let eqne = |k| matches!(k, Compound::Equality | Compound::Unequality);
    if eqne(ak) || eqne(bk) {
        if ak != bk {
            return Ok(Value::Bool(false));
        }
        let left = side(&e.args()[0], &other.args()[0])?;
        let right = side(&e.args()[1], &other.args()[1])?;
        // Other sides prove nothing: x = 0 and 2*x = 0 are the same.
        let checked = |found: Value| -> Result<Value> {
            if !matches!(found, Value::Bool(false)) {
                return Ok(found);
            }
            let refuted = solution_fails(c, &e, &other)? || solution_fails(c, &other, &e)?;
            Ok(if refuted {
                Value::Bool(false)
            } else {
                Value::None
            })
        };
        if matches!(left, Value::Bool(true)) {
            return checked(right);
        }
        if matches!(right, Value::Bool(true)) {
            return checked(left);
        }
        let lr = side(&e.args()[0], &other.args()[1])?;
        let rl = side(&e.args()[1], &other.args()[0])?;
        if matches!(lr, Value::Bool(true)) {
            return checked(rl);
        }
        if matches!(rl, Value::Bool(true)) {
            return checked(lr);
        }
        let values = [left, right, lr, rl];
        if values.iter().all(|v| matches!(v, Value::Bool(false))) {
            return checked(Value::Bool(false));
        }
        return Ok(values
            .into_iter()
            .find(|v| !matches!(v, Value::Bool(_)))
            .unwrap_or(Value::None));
    }
    if ak != bk {
        other = c.core.rel_reversed(&other).unwrap();
        bk = kind(&other).unwrap();
    }
    if ak != bk {
        return Ok(Value::Bool(false));
    }
    let left = side(&e.args()[0], &other.args()[0])?;
    if matches!(left, Value::Bool(false)) {
        return Ok(left);
    }
    let right = side(&e.args()[1], &other.args()[1])?;
    if matches!(right, Value::Bool(false)) || matches!(left, Value::Bool(true)) {
        return Ok(right);
    }
    Ok(left)
}
pub static EQUALS: Op = Op::method(
    "Relational.equals",
    "sympy.core.relational.Relational.equals",
    "Relational",
    &[
        pos("self", Ty::Basic),
        pos("other", Ty::Any),
        opt("failing_expression", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    equals,
);
