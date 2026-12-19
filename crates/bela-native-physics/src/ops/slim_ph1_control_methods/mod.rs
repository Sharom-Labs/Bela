//! Connection transport and source metadata effects over shared math kernels.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::{Args,Ctx,Op,Result,Ty,Value,Arith,raw_ops};
use crate::op::pos;
use crate::object::{attr,base,slot};
use super::slim_ph1_protocol::*;
use bela_physics::control::{has_state,connections::has_feedback};
pub static METHOD:Op=Op::function("_slim_ph1_control_connection","sympy_bela._runtime._slim_ph1_control_connection",&[pos("self",Ty::Any),pos("kind",Ty::Any),pos("name",Ty::Any),pos("kwargs",Ty::Any)],Ty::Any,method).borrow_objects();
pub static REPR:Op=Op::function("_slim_ph1_control_connection_repr","sympy_bela._runtime._slim_ph1_control_connection_repr",&[pos("self",Ty::Any),pos("kind",Ty::Any)],Ty::Any,repr).borrow_objects();
pub static PRINT:Op=Op::function("_slim_ph1_control_feedback_print","sympy_bela._runtime._slim_ph1_control_feedback_print",&[pos("self",Ty::Any),pos("printer",Ty::Any)],Ty::Any,|c,a|{control_field(c,&a.value(0),"var")?;attr::call(c,&a.value(1),"_print_Feedback",vec![a.value(0)])}).borrow_objects();
crate::register_ops!{METHOD,REPR,PRINT}
fn clear(c:&Ctx<'_>,classes:&[&str])->Result<()>{for name in classes{class_flag(c,&global(c,LTI,name)?,match *name{"Series"=>"_is_series_StateSpace","Parallel"=>"_is_parallel_StateSpace",_=>"is_StateSpace_object"},false)?;}Ok(())}
fn flag_value(c:&Ctx<'_>,kwargs:&Value,key:&str)->Result<bool>{
    let value=match c.host.mapping_get(kwargs,&Value::str(key))?{Some(value)=>value,None=>match slot::get_item(c,kwargs,&Value::str(key)){Ok(v)=>Some(v),Err(e) if crate::error::exception_class(&e)==Some("KeyError")=>None,Err(e)=>return Err(e)}};
    match value{Some(v)=>c.truthy(&v),None=>Ok(false)}
}
fn engine(c:&Ctx<'_>,this:&Value,kind:&str,name:&str,node:&bela_core::Expr,kwargs:&Value)->Result<Value>{
    let evaluated:&[&str]=if kind=="Feedback"||has_feedback(node){&["TransferFunction","Series","Parallel"]}else{&["TransferFunction"]};
    let (value,classes):(bela_core::Expr,&[&str])=match name{
        "neg"=>(c.core.control_neg(node)?,if kind=="Feedback"{&["TransferFunction","Series","Feedback"]}else{&["TransferFunction","Series"]}),
        "to_expr"=>(c.core.control_to_expr(node)?,if kind=="Feedback"||has_feedback(node){evaluated}else{&[]}),
        "doit"=>(c.core.control_siso_doit(node,flag_value(c,kwargs,"cancel")?,flag_value(c,kwargs,"expand")?)?,evaluated),
        "den"=>(c.core.control_feedback_den(node)?,&["TransferFunction","Series","Parallel"]),
        "sensitivity"=>(c.core.control_feedback_sensitivity(node)?,if has_feedback(&node.args()[0])||has_feedback(&node.args()[1]){evaluated}else{&[]}),
        _=>return attr::get(c,&attr::call(c,this,"doit",vec![])?,name),
    };
    clear(c,classes)?;Ok(Value::Expr(value))
}
fn method(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let this=a.value(0);let kind=text(c,&a.value(1))?;let name=text(c,&a.value(2))?;let kwargs=a.value(3);
    let canonical=!c.host.exports_containers()&&matches!(&this,Value::Expr(e) if bela_physics::control::ControlClass::of_expr(e).is_some());
    if !matches!(name.as_str(),"rewrite"|"is_proper"|"is_strictly_proper"|"is_biproper")&&!((canonical||attr::has(c,&this,"is_StateSpace_object")?)&&c.truthy(&control_field(c,&this,"is_StateSpace_object")?)?){
        let node=c.convert(&this)?;
        if !has_state(&node){return engine(c,&this,&kind,&name,&node,&kwargs);}
    }
    let args=attr::get(c,&this,"args")?;
    if name=="neg"{
        if kind=="Feedback"{return call(c,LTI,&kind,vec![super::slim_ph1_protocol::py_negate(c,&control_field(c,&this,"sys1")?)?,super::slim_ph1_protocol::py_negate(c,&control_field(c,&this,"sys2")?)?,control_field(c,&this,"sign")?]);}
        let unit=call(c,LTI,"TransferFunction",vec![Value::int(-1),Value::int(1),control_field(c,&this,"var")?])?;
        return call(c,LTI,"Series",vec![unit,this]);
    }
    if name=="to_expr"{
        if kind=="Feedback"{return attr::call(c,&attr::call(c,&this,"doit",vec![])?,"to_expr",vec![]);}
        let mut values=vec![];let it=c.host.iterator(&args)?;while let Some(v)=c.host.next_object(&it)?{values.push(attr::call(c,&v,"to_expr",vec![])?);}
        return base::construct(c,&global(c,"sympy",if kind=="Series"{"Mul"}else{"Add"})?,values,vec![("evaluate".into(),Value::Bool(false))]);
    }
    if name=="rewrite"{
        let flag=if kind=="Feedback"{"is_StateSpace_object"}else if kind.ends_with("Series"){"_is_series_StateSpace"}else{"_is_parallel_StateSpace"};
        if c.truthy(&control_field(c,&this,flag)?)?{
            let result=attr::call(c,&attr::call(c,&this,"doit",vec![])?,"rewrite",vec![global(c,LTI,"TransferFunction")?])?;
            return slot::get_item(c,&slot::get_item(c,&result,&Value::int(0))?,&Value::int(0));
        }
        return attr::call(c,&this,"doit",vec![]);
    }
    // Public shared operations already own the live StateSpace block math,
    // argument iteration and feedback evaluation. Do not duplicate that body.
    if name=="doit"{
        let kw=match c.host.items(&kwargs)?{Some(crate::Items::Mapping(items))=>items.into_iter().map(|(k,v)|Ok((text(c,&k)?,v))).collect::<Result<Vec<_>>>()?,_=>vec![]};
        return table(c,&format!("{kind}.doit"),vec![this],kw);
    }
    if name=="den"{
        let first=control_field(c,&this,"sys1")?;
        let unit=call(c,LTI,"TransferFunction",vec![Value::int(1),Value::int(1),control_field(c,&this,"var")?])?;
        let mut values=vec![control_field(c,&this,"sys2")?];
        if isa(c,&first,LTI,"Series")?{values.extend(list(c,&attr::get(c,&first,"args")?)?);}else{values.push(first);}
        let series=call(c,LTI,"Series",values)?;
        let series=if c.host.eq(&control_field(c,&this,"sign")?,&Value::int(1))?{super::slim_ph1_protocol::py_negate(c,&series)?}else{series};
        return call(c,LTI,"Parallel",vec![unit,series]);
    }
    if name=="sensitivity"{
        let sign=control_field(c,&this,"sign")?;
        let first=attr::call(c,&control_field(c,&this,"sys1")?,"to_expr",vec![])?;
        let product=super::slim_ph1_protocol::py_binary(c,Arith::Mul,&sign,&first)?;
        let second=attr::call(c,&control_field(c,&this,"sys2")?,"to_expr",vec![])?;
        let product=super::slim_ph1_protocol::py_binary(c,Arith::Mul,&product,&second)?;
        let denominator=super::slim_ph1_protocol::py_binary(c,Arith::Sub,&Value::int(1),&product)?;
        return raw_ops::true_divide(c,&Value::int(1),&denominator);
    }
    attr::get(c,&attr::call(c,&this,"doit",vec![])?,&name)
}
fn repr(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let kind=text(c,&a.value(1))?;let args=attr::get(c,&a.value(0),"args")?;
    let mut parts=vec![];let it=c.host.iterator(&args)?;while let Some(arg)=c.host.next_object(&it)?{parts.push(c.host.repr(&arg)?);}
    Ok(Value::str(&format!("{kind}({})",parts.join(", "))))
}
