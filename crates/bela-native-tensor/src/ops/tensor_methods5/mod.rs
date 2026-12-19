//! Abstract-tensor query, evaluation and comparison shapes.
use crate::op::{pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::{Error, Expr};
use bela_tensor::tens as tn;
use bela_tensor::tens::add;
use bela_tensor::tens::canon;
use bela_tensor::tens::expr as te;
use bela_tensor::tens::mul;
fn sequence(v: Vec<Expr>) -> Value {
    Value::List(v.into_iter().map(Value::Expr).collect())
}
fn unary(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.sympify_expr(&a.value(0))?;
    Ok(match a.op.name.rsplit('.').next().unwrap() {
        "get_indices" => sequence(te::get_indices(&e)?),
        "sorted_components" => Value::Expr(mul::sorted_components(&e)?),
        _ => unreachable!(),
    })
}
macro_rules! unary_shapes{($($id:ident,$module:literal,$owner:literal,$name:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".",$name),concat!("sympy.tensor.",$module,".",$owner,".",$name),$owner,&[pos("self",Ty::Any)],Ty::Any,unary);
 )*};}
unary_shapes! {
 ADD_INDICES,"tensor","TensAdd","get_indices";
 MUL_SORTED,"tensor","TensMul","sorted_components";
}
macro_rules! evaluations{($($id:ident,$module:literal,$owner:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".doit"),concat!("sympy.tensor.",$module,".",$owner,".doit"),$owner,&[pos("self",Ty::Any),varkw("hints")],Ty::Any,|c,a|Ok(Value::Expr(te::doit(&c.sympify_expr(&a.value(0))?,true)?)));
 )*};}
evaluations! {TENSOR_DOIT,"tensor","Tensor";PARTIAL_DOIT,"toperators","PartialDerivative";}
fn equals(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.sympify_expr(&a.value(0))?;
    let raw = a.value(1);
    if a.op.receiver != Some("TensAdd") && c.host.eq(&raw, &Value::int(0))? {
        return Ok(Value::Bool(te::coeff(&e)?.is_zero()));
    }
    let other = c.host.sympify_with(
        c.core,
        &raw,
        &crate::SympifyOptions {
            strict: true,
            ..Default::default()
        },
    )?;
    let other = c.convert(&other)?;
    let r = if a.op.receiver == Some("TensAdd") {
        // Keep 1.14's observable coefficient-access error when subtraction
        // collapses an addition to a bare Tensor. The engine's boolean helper
        // deliberately tolerates non-expression args; the public method does not.
        if tn::class(&other) != Some(tn::T::TensAdd)
            && !(tn::class(&other) == Some(tn::T::TensMul) && te::coeff(&other)?.is_zero())
            && !(tn::is_tens_expr(&other) && te::rank(&e)? != te::rank(&other)?)
        {
            let difference = te::sub(&e, &other)?;
            if tn::is_tensor(&difference) {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'coeff'",
                    bela_core::order::class_name(tn::component(&difference))
                ))
                .into());
            }
        }
        add::equals(&e, &other)
    } else {
        mul::equals(&e, &other)
    };
    Ok(Value::Bool(r.map_err(|e| match e {
        Error::InvalidArgument(s) if s == "AssertionError" => Error::Assertion(String::new()),
        e => e,
    })?))
}
macro_rules! comparisons{($($id:ident,$owner:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".equals"),concat!("sympy.tensor.tensor.",$owner,".equals"),$owner,&[pos("self",Ty::Any),pos("other",Ty::Any)],Ty::Any,equals);
 )*};}
comparisons! {TENSOR_EQUALS,"Tensor";MUL_EQUALS,"TensMul";ADD_EQUALS,"TensAdd";}
fn function(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let raw = a.value(0);
    let basic = c.host.basic_expr(&raw)?;
    if basic.is_none() {
        match a.op.name {
            "canon_bp" | "contract_metric" => return Ok(raw),
            _ => (),
        }
    }
    let e = basic.map(Ok).unwrap_or_else(|| c.sympify_expr(&raw))?;
    Ok(Value::Expr(match a.op.name {
        "canon_bp" => canon::canon_bp(&e)?,
        "riemann_cyclic" => canon::riemann_cyclic(&e)?,
        "riemann_cyclic_replace" => canon::riemann_cyclic_replace(&e)?,
        "contract_metric" => {
            if tn::is_tens_expr(&e) {
                canon::contract_metric(&e, &c.sympify_expr(&a.value(1))?)?
            } else {
                e
            }
        }
        _ => unreachable!(),
    }))
}
macro_rules! unary_functions{($($id:ident,$name:literal,$arg:literal;)*)=>{$(
 pub static $id:Op=Op::function($name,concat!("sympy.tensor.tensor.",$name),&[pos($arg,Ty::Any)],Ty::Any,function);
 )*};}
unary_functions! {CANON,"canon_bp","p";RIEMANN,"riemann_cyclic","t2";RIEMANN_REPLACE,"riemann_cyclic_replace","t_r";}
pub static CONTRACT: Op = Op::function(
    "contract_metric",
    "sympy.tensor.tensor.contract_metric",
    &[pos("t", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    function,
);
pub static PRODUCT: Op = Op::function(
    "tensor_mul",
    "sympy.tensor.tensor.tensor_mul",
    &[varargs("a", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Expr(canon::tensor_mul(
            c.core,
            &a.varargs
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?,
        )?))
    },
);
