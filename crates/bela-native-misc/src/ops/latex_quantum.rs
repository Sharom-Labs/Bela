//! Quantum labels and adjacent-expression grammar reuse native constructors.
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Node};
use bela_physics::quantum::QRole;
use bela_physics::quantum::registry;
fn at(v: &[Value], i: usize) -> Result<Value> {
    v.get(i)
        .cloned()
        .ok_or_else(|| Error::Index("list index out of range".into()).into())
}
fn construct(ctx: &Ctx<'_>, class: &str, args: Vec<Value>) -> Result<Value> {
    let mut positional = vec![Value::Class(class.into())];
    positional.extend(args);
    crate::matrix_support::run_op(ctx, &super::quantum::NEW, positional, vec![])
}
fn role(ctx: &Ctx<'_>, v: &Value, role: QRole) -> Result<bool> {
    let e = match v {
        Value::Expr(e) => Some(e.clone()),
        _ => ctx.host.basic_expr(v)?,
    };
    Ok(e.is_some_and(|e| match e.node() {
        Node::Opaque(class, _) => registry::class_info(class).is_some_and(|info| info.is(role)),
        _ => false,
    }))
}
fn rule(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = crate::context::readers::list(ctx, &a.value(1))?;
    match a.op.short_name() {
        "bra" => construct(ctx, "Bra", vec![at(&v, 1)?]),
        "ket" => construct(ctx, "Ket", vec![at(&v, 1)?]),
        "inner_product" => {
            let bra = construct(ctx, "Bra", vec![at(&v, 1)?])?;
            let ket = construct(ctx, "Ket", vec![at(&v, 3)?])?;
            construct(ctx, "InnerProduct", vec![bra, ket])
        }
        "adjacent_expressions" => {
            let first = at(&v, 0)?;
            let second = at(&v, 1)?;
            if role(ctx, &first, QRole::Ket)? && role(ctx, &second, QRole::Bra)? {
                return construct(ctx, "OuterProduct", vec![first, second]);
            }
            if ctx.host.eq(&first, &Value::Expr(ctx.core.symbol("d")))? {
                return Ok(Value::Tuple(vec![first, second]));
            }
            if matches!(first, Value::Tuple(_))
                || ctx
                    .host
                    .instance_of(&first, &Value::Class("tuple".into()))?
            {
                if let Value::Tuple(items) = &first
                    && items.len() < 2
                {
                    return Err(Error::Index("tuple index out of range".into()).into());
                }
                let variable = ctx.host.sequence_item(&first, 1)?;
                return super::calculus::derivative_new(ctx, second, vec![variable], vec![], true);
            }
            let first = ctx.sympify_expr(&first)?;
            let second = ctx.sympify_expr(&second)?;
            Ok(Value::Expr(if bela_core::parameters::evaluate() {
                ctx.core.mul([first, second])?
            } else {
                ctx.core.mul_unevaluated(vec![first, second])?
            }))
        }
        _ => unreachable!(),
    }
}
macro_rules! rows {($($id:ident,$name:literal;)*)=>{$(pub static $id:Op=Op::method(concat!("TransformToSymPyExpr.",$name),concat!("sympy.parsing.latex.lark.transformer.TransformToSymPyExpr.",$name),"TransformToSymPyExpr",&[pos("self",Ty::Any),pos("tokens",Ty::Any)],Ty::Any,rule).borrow_objects();)*};}
rows! {BRA,"bra";KET,"ket";INNER_PRODUCT,"inner_product";ADJACENT,"adjacent_expressions";}
