//! Connection constructor policy and live state-space classification.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::{Args,Ctx,Op,Result,Ty,Value};
use crate::op::pos;
use crate::object::attr;
use super::slim_ph1_protocol::*;
use bela_core::Error;
use bela_physics::control::ControlClass as C;
pub static NEW:Op=Op::function("_slim_ph1_control_connection_new","sympy_bela._runtime._slim_ph1_control_connection_new",&[pos("cls",Ty::Any),pos("kind",Ty::Any),pos("args",Ty::Any),pos("evaluate",Ty::Any)],Ty::Any,new).borrow_objects();
pub static MIMO_NEW:Op=Op::function("_slim_ph1_control_mimo_new","sympy_bela._runtime._slim_ph1_control_mimo_new",&[pos("cls",Ty::Any),pos("kind",Ty::Any),pos("args",Ty::Any),pos("evaluate",Ty::Any)],Ty::Any,mimo_new).borrow_objects();
crate::register_ops!{NEW,MIMO_NEW}
fn ne(c:&Ctx<'_>,a:&Value,b:&Value)->Result<bool>{c.truthy(&c.host.rich_compare("!=",a,b)?)}
pub fn contains(c:&Ctx<'_>,args:&[Value])->Result<bool>{
    for a in args{
        let declared=!c.host.exports_containers()&&matches!(a,Value::Expr(e) if C::of_expr(e).is_some());
        if isa(c,a,LTI,"StateSpace")?||(declared||attr::has(c,a,"is_StateSpace_object")?)&&c.truthy(&control_field(c,a,"is_StateSpace_object")?)?{return Ok(true);}
    }
    Ok(false)
}
pub fn validate(c:&Ctx<'_>,kind:&str,args:&[Value])->Result<()>{
    let first=args.first().ok_or_else(||Error::Index("list index out of range".into()))?;
    if kind=="Series"&&(!c.host.eq(&control_field(c,first,"num_inputs")?,&Value::int(1))?||!c.host.eq(&control_field(c,args.last().unwrap(),"num_outputs")?,&Value::int(1))?){return Err(Error::InvalidArgument("To use Series connection for MIMO systems use MIMOSeries instead.".into()).into());}
    if kind=="Series"||kind=="MIMOSeries"{
        for pair in args.windows(2){if ne(c,&control_field(c,&pair[1],"num_inputs")?,&control_field(c,&pair[0],"num_outputs")?)?{return Err(Error::InvalidArgument(dedent(c,&format!("Systems with incompatible inputs and outputs\n                        cannot be connected in {kind}."))?).into());}}
    }else if kind=="Parallel"{
        for a in args{if !c.truthy(&control_field(c,a,"is_SISO")?)?{return Err(Error::InvalidArgument("To use Parallel connection for MIMO systems use MIMOParallel instead.".into()).into());}}
    }else{
        for a in &args[1..]{if ne(c,&control_field(c,a,"num_inputs")?,&control_field(c,first,"num_inputs")?)?||ne(c,&control_field(c,a,"num_outputs")?,&control_field(c,first,"num_outputs")?)?{return Err(Error::Shape("Systems with incompatible inputs and outputs cannot be connected in MIMOParallel.".into()).into());}}
    }
    Ok(())
}
fn flattened(c:&Ctx<'_>,a:&Args,kind:&str,all:bool)->Result<Vec<Value>>{
    let mut flat=vec![];
    for v in list(c,&a.value(2))?{if (all||kind=="MIMOParallel")&&isa(c,&v,LTI,kind)?{flat.extend(list(c,&attr::get(c,&v,"args")?)?);}else{flat.push(v);}}
    Ok(flat)
}
fn checked(c:&Ctx<'_>,cls:&Value,_kind:C,values:&[Value])->Result<()>{
    if c.host.exports_containers(){attr::call(c,cls,"_check_args",vec![Value::Tuple(values.to_vec())])?;return Ok(());}
    // Canonical C classes share the same check, not a frontend constructor.
    table(c,"_slim_ph1_control_check",vec![cls.clone(),Value::Tuple(values.to_vec())],vec![])?;
    Ok(())
}
fn new(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let kind=text(c,&a.value(1))?;let flat=flattened(c,a,&kind,true)?;let state=contains(c,&flat)?;
    if state{validate(c,&kind,&flat)?;}
    class_flag(c,&a.value(0),if kind=="Series"{"_is_series_StateSpace"}else{"_is_parallel_StateSpace"},state)?;
    let k=C::from_name(&kind).ok_or_else(||Error::Type("expected a connection class".into()))?;
    if !state{checked(c,&a.value(0),k,&flat)?;}
    let args=flat.iter().map(|v|c.convert(v)).collect::<Result<Vec<_>>>()?;
    let node=if state{c.core.control_state_connection_from_validated_args(k,args)?}else{c.core.control_new(k,args)?};
    let value=c.host.allocate_expression_class(&a.value(0),&node)?;
    if c.truthy(&a.value(3))?{attr::call(c,&value,"doit",vec![])}else{Ok(value)}
}
fn mimo_new(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let kind=text(c,&a.value(1))?;let flat=flattened(c,a,&kind,false)?;let state=contains(c,&flat)?;
    let k=C::from_name(&kind).ok_or_else(||Error::Type("expected a connection class".into()))?;
    if state{
        validate(c,&kind,&flat)?;
        let node=c.core.control_state_connection_from_validated_args(k,flat.iter().map(|v|c.convert(v)).collect::<Result<Vec<_>>>()?)?;
        if kind=="MIMOParallel"{class_flag(c,&a.value(0),"_is_parallel_StateSpace",true)?;}
        let value=c.host.allocate_expression_class(&a.value(0),&node)?;
        if kind=="MIMOSeries"{class_flag(c,&a.value(0),"_is_series_StateSpace",true)?;}
        return if c.truthy(&a.value(3))?{attr::call(c,&value,"doit",vec![])}else{Ok(value)};
    }
    checked(c,&a.value(0),k,&flat)?;
    if kind=="MIMOSeries"{
        class_flag(c,&a.value(0),"_is_series_StateSpace",false)?;
        for pair in flat.windows(2){if ne(c,&control_field(c,&pair[0],"num_outputs")?,&control_field(c,&pair[1],"num_inputs")?)?{return Err(Error::InvalidArgument(dedent(c,"\n                    Number of input signals do not match the number\n                    of output signals of adjacent systems for some args.")?).into());}}
    }else{
        let first=flat.first().ok_or_else(||Error::Index("list index out of range".into()))?;
        let shape=control_field(c,first,"shape")?;
        for v in &flat{if ne(c,&control_field(c,v,"shape")?,&shape)?{return Err(Error::Type("Shape of all the args is not equal.".into()).into());}}
        class_flag(c,&a.value(0),"_is_parallel_StateSpace",false)?;
    }
    let node=c.core.control_new(k,flat.iter().map(|v|c.convert(v)).collect::<Result<Vec<_>>>()?)?;
    let value=c.host.allocate_expression_class(&a.value(0),&node)?;
    if c.truthy(&a.value(3))?{attr::call(c,&value,"doit",vec![])}else{Ok(value)}
}
