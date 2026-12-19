//! TransferFunctionMatrix validation, live matrix transforms and printer slots.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::{Args,Ctx,Op,Result,Ty,Value,record};
use crate::op::pos;
use crate::object::{attr,slot};
use super::slim_ph1_protocol::*;
use super::slim_ph1_control_feedback::expr_matrix;
use bela_core::Error;
use bela_physics::control::{ControlClass,TfmOp};
pub static NEW:Op=Op::function("_slim_ph1_control_tfm_new","sympy_bela._runtime._slim_ph1_control_tfm_new",&[pos("cls",Ty::Any),pos("arg",Ty::Any)],Ty::Any,new).borrow_objects();
pub static METHOD:Op=Op::function("_slim_ph1_control_tfm_method","sympy_bela._runtime._slim_ph1_control_tfm_method",&[pos("self",Ty::Any),pos("name",Ty::Any),pos("args",Ty::Any),pos("kwargs",Ty::Any)],Ty::Any,method).borrow_objects();
pub static PRINT:Op=Op::function("_slim_ph1_control_tfm_print","sympy_bela._runtime._slim_ph1_control_tfm_print",&[pos("self",Ty::Any),pos("printer",Ty::Any),pos("pretty",Ty::Any)],Ty::Any,print).borrow_objects();
crate::register_ops!{NEW,METHOD,PRINT}
fn item(c:&Ctx<'_>,v:&Value,i:i64)->Result<Value>{slot::get_item(c,v,&Value::int(i))}
fn new(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let arg=a.value(1);
    let var=(||->Result<Value>{control_field(c,&item(c,&item(c,&arg,0)?,0)?,"var")})();
    let var=match var{Ok(v)=>v,Err(e) if crate::error::exception_class(&e)==Some("TypeError")=>return Err(Error::InvalidArgument(dedent(c,"\n                `arg` param in TransferFunctionMatrix should\n                strictly be a nested list containing TransferFunction\n                objects.")?).into()),Err(e)=>return Err(e)};
    let mut rows=vec![];let mut exprs=vec![];let it=c.host.iterator(&arg)?;
    while let Some(row)=c.host.next_object(&it)?{
        let mut items=vec![];let mut values=vec![];let it=c.host.iterator(&row)?;
        while let Some(el)=c.host.next_object(&it)?{
            if !isa(c,&el,LTI,"SISOLinearTimeInvariant")?{return Err(Error::Type(dedent(c,"\n                        Each element is expected to be of\n                        type `SISOLinearTimeInvariant`.")?).into());}
            if c.truthy(&c.host.rich_compare("!=",&var,&control_field(c,&el,"var")?)?)?{return Err(Error::InvalidArgument(dedent(c,"\n                        Conflicting value(s) found for `var`. All TransferFunction\n                        instances in TransferFunctionMatrix should use the same\n                        complex variable in Laplace domain.")?).into());}
            values.push(attr::call(c,&el,"to_expr",vec![])?);items.push(el);
        }
        exprs.push(Value::List(values));rows.push(call(c,"sympy","Tuple",items)?);
    }
    let matrix=call(c,"sympy","ImmutableMatrix",vec![Value::List(exprs)])?;
    let rows=call(c,"sympy","Tuple",rows)?;
    let node=c.core.control_new(ControlClass::TransferFunctionMatrix,vec![c.convert(&rows)?])?;
    if c.host.exports_containers(){return Ok(Value::Tuple(vec![Value::Expr(node),matrix,Value::Bool(false)]));}
    Ok(Value::Shared(record::new("TransferFunctionMatrix",vec![("_node".into(),Value::Expr(node)),("_expr_mat".into(),matrix),("is_StateSpace_object".into(),Value::Bool(false))])?.object()))
}
fn to_tfm(c:&Ctx<'_>,matrix:&Value,var:&Value)->Result<Value>{
    let result=c.core.control_tfm_from_rational(&expr_matrix(c,matrix)?,&c.convert(var)?);
    flag(c,"TransferFunction",false)?;
    Ok(Value::Expr(result?))
}
fn method(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let this=a.value(0);let name=text(c,&a.value(1))?;let args=a.value(2);
    c.convert(&this)?;
    let mat=control_field(c,&this,"_expr_mat")?;let var=control_field(c,&this,"var")?;
    match name.as_str(){
        "neg"|"simplify"=>{let result=c.core.control_tfm_op_of(&expr_matrix(c,&mat)?,&c.convert(&var)?,if name=="neg"{TfmOp::Neg}else{TfmOp::Simplify});flag(c,"TransferFunction",false)?;Ok(Value::Expr(result?))},
        "getitem"=>{
            let entry=slot::get_item(c,&mat,&item(c,&args,0)?)?;
            if isa(c,&entry,"sympy","ImmutableMatrix")?{to_tfm(c,&entry,&var)}else{attr::call(c,&global(c,LTI,"TransferFunction")?,"from_rational_expression",vec![entry,var])}
        },
        "flat"=>{let mut out=vec![];let rows=item(c,&attr::get(c,&this,"args")?,0)?;let it=c.host.iterator(&rows)?;while let Some(row)=c.host.next_object(&it)?{let it=c.host.iterator(&row)?;while let Some(el)=c.host.next_object(&it)?{out.push(el);}}Ok(Value::List(out))},
        "evalf"=>{
            let prec=c.host.index_integer(&item(c,&args,0)?)?.to_i64().ok_or_else(||Error::Overflow("Python int too large to convert to C long".into()))?;
            let opts=vec![("n".into(),Value::int(bela_core::prec_to_dps(prec)))];let mut rows=vec![];
            let values=attr::call(c,&mat,"tolist",vec![])?;let it=c.host.iterator(&values)?;
            while let Some(row)=c.host.next_object(&it)?{let mut values=vec![];let it=c.host.iterator(&row)?;while let Some(el)=c.host.next_object(&it)?{values.push(attr::call_kw(c,&el,"evalf",vec![],opts.clone())?);}rows.push(Value::List(values));}
            to_tfm(c,&call(c,"sympy","ImmutableMatrix",vec![Value::List(rows)])?,&var)
        },
        _=>Err(Error::NotImplemented(format!("TFM.{name} is not ported yet")).into()),
    }
}
fn print(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let printer=a.value(1);let p=attr::call(c,&printer,"_print",vec![control_field(c,&a.value(0),"_expr_mat")?])?;
    if !c.truthy(&a.value(2))?{return Ok(Value::str(&format!("{}_\\tau",text(c,&p)?)));}
    let h=c.host.index_integer(&attr::call(c,&p,"height",vec![])?)?.to_i64().ok_or_else(||Error::Overflow("Python int too large to convert to C long".into()))?;
    attr::set(c,&p,"baseline",Value::int(h-1))?;
    let unicode=c.truthy(&attr::get(c,&printer,"_use_unicode")?)?;
    let parts=attr::call(c,&p,"right",vec![Value::str(if unicode{"τ"}else{"{t}"})])?;
    if !isa(c,&parts,"builtins","tuple")?{return Err(Error::Type("expected tuple".into()).into());}
    call(c,"sympy.printing.pretty.stringpict","prettyForm",list(c,&parts)?)
}
