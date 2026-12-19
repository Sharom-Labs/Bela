//! Frozen-kernel rewrite/matching orchestration, shared by both adapters.
use super::slim_ca1_support::*;
use crate::{Args, Ctx, Result, Value};
use crate::op::{Op, Ty, pos, opt, Lit};
use bela_core::{Error, Expr, rewrite::Target};

pub fn supported(name: &str) -> bool { Target::from_name(name).is_some() }
pub fn rewrite(e: &Expr, name: &str, piecewise: bool) -> bela_core::Result<Option<Expr>> {
    let Some(mut target) = Target::from_name(name) else { return Ok(None); };
    if let Target::Gamma { .. } = target { target = Target::Gamma { piecewise }; }
    e.context().rewrite(e, target).map(Some)
}
pub fn rule(e: &Expr, name: &str, args: &[Expr], piecewise: bool) -> bela_core::Result<Option<Expr>> {
    let Some(mut target) = Target::from_name(name) else { return Ok(None); };
    if let Target::Gamma { .. } = target { target = Target::Gamma { piecewise }; }
    e.context().rewrite_node(e, args, target)
}
pub fn preorder(e: Expr) -> Vec<Expr> {
    let mut out = vec![];
    let mut stack = vec![e];
    while let Some(n) = stack.pop() {
        stack.extend(bela_core::order::sympy_args(&n).into_iter().rev());
        out.push(n);
    }
    out
}
fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = require(c, &a.value(0))?;
    Ok(rewrite(&e, &c.string(&a.value(1), "target")?, c.host.truthy(&a.value(2))?)?.map_or(Value::None, Value::Expr))
}
fn run_rule(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = require(c, &a.value(0))?;
    let name = c.string(&a.value(1), "target")?;
    if Target::from_name(&name).is_none() { return Ok(Value::None); }
    let mut args = vec![];
    for v in items(c, &a.value(2))? { match require(c, &v) { Ok(e) => args.push(e), Err(_) => return Ok(Value::None) } }
    Ok(rule(&e, &name, &args, c.host.truthy(&a.value(3))?)?.map_or(Value::None, Value::Expr))
}
fn combine(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.combine_inverse(&require(c, &a.value(0))?, &require(c, &a.value(1))?, c.host.truthy(&a.value(2))?)?))
}
pub fn accum(op: &str, a: &Expr, b: &Expr) -> bela_core::Result<Expr> {
    let c = a.context();
    match op { "add" => c.py_add(a,b), "sub" => c.py_sub(a,b), "mul" => c.py_mul(a,b),
        "truediv" => c.py_div(a,b), "pow" => c.py_pow(a,b),
        _ => Err(Error::InvalidArgument(format!("unknown operator {op}"))), }
}
pub static REWRITE: Op = Op::function("slim_ca1_rewrite", "sympy_bela._runtime.slim_ca1_rewrite", &[pos("e",Ty::Any),pos("target",Ty::Str),opt("piecewise",Ty::Any,Lit::Bool(true))],Ty::Any,run);
pub static RULE: Op = Op::function("slim_ca1_rewrite_rule", "sympy_bela._runtime.slim_ca1_rewrite_rule", &[pos("e",Ty::Any),pos("target",Ty::Str),pos("args",Ty::Any),opt("piecewise",Ty::Any,Lit::Bool(true))],Ty::Any,run_rule);
pub static PREORDER: Op = Op::function("slim_ca1_preorder", "sympy_bela._runtime.slim_ca1_preorder", &[pos("e",Ty::Any)],Ty::Any,|c,a| Ok(values(preorder(require(c, &a.value(0))?))));
pub static HAS: Op = Op::function("slim_ca1_has", "sympy_bela._runtime.slim_ca1_has", &[pos("e",Ty::Any),pos("p",Ty::Any)],Ty::Any,|c,a| Ok(Value::Bool(c.core.has_pattern(&require(c,&a.value(0))?,&require(c,&a.value(1))?)?)));
pub static COMBINE: Op = Op::function("slim_ca1_combine_inverse", "sympy_bela._runtime.slim_ca1_combine_inverse", &[pos("lhs",Ty::Any),pos("rhs",Ty::Any),pos("add",Ty::Any)],Ty::Any,combine);
pub static ACCUM: Op = Op::function("slim_ca1_accum_binop", "sympy_bela._runtime.slim_ca1_accum_binop", &[pos("op",Ty::Str),pos("a",Ty::Any),pos("b",Ty::Any)],Ty::Any,|c,a| Ok(Value::Expr(accum(&c.string(&a.value(0),"op")?,&require(c,&a.value(1))?,&require(c,&a.value(2))?)?)));
crate::register_ops! { REWRITE, RULE, PREORDER, HAS, COMBINE, ACCUM, }
