//! Control constructor boundary policy over the existing engine records.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::{Args,Ctx,Op,Result,Ty,Value};
use crate::op::pos;
use crate::object::{attr,set};
use super::slim_ph1_protocol::*;
use bela_core::Error;
use bela_physics::control::ControlClass;
pub static LTI_NEW:Op=Op::function("_slim_ph1_control_lti_new","sympy_bela._runtime._slim_ph1_control_lti_new",&[pos("cls",Ty::Any),pos("args",Ty::Any)],Ty::Any,lti_new).borrow_objects();
pub static TF_NEW:Op=Op::function("_slim_ph1_control_tf_new","sympy_bela._runtime._slim_ph1_control_tf_new",&[pos("cls",Ty::Any),pos("num",Ty::Any),pos("den",Ty::Any),pos("var",Ty::Any)],Ty::Any,tf_new).borrow_objects();
pub static CHECK:Op=Op::function("_slim_ph1_control_check","sympy_bela._runtime._slim_ph1_control_check",&[pos("cls",Ty::Any),pos("args",Ty::Any)],Ty::Any,check).borrow_objects();
pub static TF_VALUE:Op=Op::function("_slim_ph1_control_tf_value","sympy_bela._runtime._slim_ph1_control_tf_value",&[pos("cls",Ty::Any),pos("num",Ty::Any),pos("den",Ty::Any),pos("var",Ty::Any)],Ty::Any,|c,a|Ok(Value::Expr(tf_value(c,a)?))).borrow_objects();
crate::register_ops!{LTI_NEW,TF_NEW,TF_VALUE,CHECK}
fn lti_new(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let cls=a.value(0);
    if c.host.same_object(&cls,&global(c,LTI,"LinearTimeInvariant")?){return Err(Error::NotImplemented("The LTICommon class is not meant to be used directly.".into()).into());}
    let is_siso=if !c.host.exports_containers()&&matches!(&cls,Value::Class(n) if n.as_ref()=="SISOLinearTimeInvariant"){true}else if !c.host.exports_containers()&&matches!(&cls,Value::Class(n) if n.as_ref()=="MIMOLinearTimeInvariant"){false}else{c.truthy(&attr::get(c,&cls,"_is_SISO")?)?};
    let kind=if is_siso{ControlClass::Siso}else{ControlClass::Mimo};
    let args=list(c,&a.value(1))?.iter().map(|v|sym(c,v)).collect::<Result<Vec<_>>>()?;
    let node=c.core.control_new(kind,args)?;
    c.host.allocate_expression_class(&cls,&node)
}
fn tf_new(c:&Ctx<'_>,a:&Args)->Result<Value>{let node=tf_value(c,a)?;c.host.allocate_expression_class(&a.value(0),&node)}
fn tf_value(c:&Ctx<'_>,a:&Args)->Result<bela_core::Expr>{
    let cls=a.value(0);let num=strict(c,&a.value(1))?;let den=strict(c,&a.value(2))?;let var=a.value(3);
    if !isa(c,&var,"sympy","Symbol")?{return Err(Error::Type("Variable input must be a Symbol.".into()).into());}
    if c.host.eq(&den,&Value::int(0))?{return Err(Error::InvalidArgument("TransferFunction cannot have a zero denominator.".into()).into());}
    let symbol=global(c,"sympy","Symbol")?;
    for value in [&num,&den]{
        let eligible=isa(c,value,"sympy","Expr")?||isa(c,value,LTI,"TransferFunction")?||isa(c,value,LTI,"Series")?||isa(c,value,LTI,"Parallel")?;
        if !(eligible&&c.truthy(&attr::call(c,value,"has",vec![symbol.clone()])?)?||c.truthy(&attr::get(c,value,"is_number")?)?){
            return Err(Error::Type("Unsupported type for numerator or denominator of TransferFunction.".into()).into());
        }
    }
    if c.host.exports_containers(){attr::set(c,&cls,"is_StateSpace_object",Value::Bool(false))?;}
    let node=c.core.control_new(ControlClass::TransferFunction,vec![c.convert(&num)?,c.convert(&den)?,c.convert(&var)?])?;
    Ok(node)
}
fn check(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let args=list(c,&a.value(1))?;
    if args.is_empty(){return Err(Error::InvalidArgument("At least 1 argument must be passed.".into()).into());}
    let cls=a.value(0);
    let expected=if !c.host.exports_containers()&&let Value::Class(name)=&cls{
        match name.as_ref(){
            "SISOLinearTimeInvariant"|"TransferFunction"|"PIDController"|"Series"|"Parallel"|"Feedback"=>global(c,LTI,"SISOLinearTimeInvariant")?,
            "MIMOLinearTimeInvariant"|"TransferFunctionMatrix"|"MIMOSeries"|"MIMOParallel"|"MIMOFeedback"=>global(c,LTI,"MIMOLinearTimeInvariant")?,
            _=>attr::get(c,&cls,"_clstype")?,
        }
    }else{attr::get(c,&cls,"_clstype")?};
    for v in &args{
        let valid=if !c.host.exports_containers()&&let Value::Class(name)=&expected{isa(c,v,LTI,name)?}else{c.host.instance_of(v,&expected)?};
        if !valid{
            let label=if !c.host.exports_containers()&&let Value::Class(name)=&expected&&ControlClass::from_name(name).is_some(){format!("<class '{LTI}.{name}'>")}else{c.host.to_str(&expected)?};
            return Err(Error::Type(format!("All arguments must be of type {label}.")).into());
        }
    }
    let vars=set::new(c,set::Flavor::Set)?;
    for v in args{set::add(c,&vars,attr::get(c,&v,"var")?)?;}
    let count=set::len(c,&vars)?;
    if count!=1{return Err(Error::InvalidArgument(dedent(c,&format!("\n                All transfer functions should use the same complex variable\n                of the Laplace transform. {count} different\n                values found."))?).into());}
    Ok(Value::None)
}
