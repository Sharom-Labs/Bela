//! Live control operator protocols: classification, flattening and feedback.
use crate::{Args,Ctx,Op,Result,Ty,Value,Arith,raw_ops};
use crate::op::pos;
use crate::object::{attr,base,list as lists,set,slot};
use super::slim_ph1_protocol::*;
use bela_core::Error;
pub static SISO:Op=Op::function("_slim_ph1_control_binary","sympy_bela._runtime._slim_ph1_control_binary",&[pos("self",Ty::Any),pos("other",Ty::Any),pos("op",Ty::Any)],Ty::Any,siso).borrow_objects();
pub static MIMO:Op=Op::function("_slim_ph1_control_mimo_binary","sympy_bela._runtime._slim_ph1_control_mimo_binary",&[pos("self",Ty::Any),pos("other",Ty::Any),pos("op",Ty::Any)],Ty::Any,mimo).borrow_objects();
pub static METHOD:Op=Op::function("_slim_ph1_control_mimo_method","sympy_bela._runtime._slim_ph1_control_mimo_method",&[pos("self",Ty::Any),pos("kind",Ty::Any),pos("name",Ty::Any),pos("cancel",Ty::Any)],Ty::Any,method).borrow_objects();
crate::register_ops!{SISO,MIMO,METHOD}
fn is(c:&Ctx<'_>,v:&Value,name:&str)->Result<bool>{isa(c,v,LTI,name)}
fn args(c:&Ctx<'_>,v:&Value)->Result<Vec<Value>>{list(c,&attr::get(c,v,"args")?)}
fn ne(c:&Ctx<'_>,a:&Value,b:&Value)->Result<bool>{c.truthy(&c.host.rich_compare("!=",a,b)?)}
fn mismatch(c:&Ctx<'_>)->Result<crate::NativeError>{Ok(Error::InvalidArgument(dedent(c,"\n                    All the transfer functions should use the same complex variable\n                    of the Laplace transform.")?).into())}
fn type_str(c:&Ctx<'_>,v:&Value)->Result<String>{c.host.to_str(&base::type_of(c,v)?)}
fn binary(c:&Ctx<'_>,op:Arith,a:&Value,b:&Value)->Result<Value>{super::slim_ph1_protocol::py_binary(c,op,a,b)}
fn siso(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let this=a.value(0);let other=a.value(1);let op=text(c,&a.value(2))?;
    let tf=is(c,&this,"TransferFunction")?;let ser=is(c,&this,"Series")?;let par=is(c,&this,"Parallel")?;
    if !tf&&!ser&&!par||op=="div"&&par{return Ok(Value::NotImplemented);}
    if op=="rsub"{return binary(c,Arith::Add,&super::slim_ph1_protocol::py_negate(c,&this)?,&other);}
    let ot=is(c,&other,"TransferFunction")?;let os=is(c,&other,"Series")?;let op_=is(c,&other,"Parallel")?;let of=is(c,&other,"Feedback")?;
    if matches!(op.as_str(),"add"|"sub"|"mul")&&!tf&&!is(c,&other,"SISOLinearTimeInvariant")?{return Ok(Value::NotImplemented);}
    if op=="sub"&&!tf{return binary(c,Arith::Add,&this,&super::slim_ph1_protocol::py_negate(c,&other)?);}
    if matches!(op.as_str(),"add"|"sub"|"mul"){
        if tf{
            let declared=!c.host.exports_containers()&&matches!(&other,Value::Expr(e) if bela_physics::control::ControlClass::of_expr(e).is_some());
            let state=(declared||attr::has(c,&other,"is_StateSpace_object")?)&&c.truthy(&control_field(c,&other,"is_StateSpace_object")?)?;
            let accepted=if op=="sub"{ot||os||op_}else{ot||os||op_||of};
            if !state&&!accepted{let ty=type_str(c,&other)?;return Err(Error::InvalidArgument(match op.as_str(){"add"=>format!("TransferFunction cannot be added with {ty}."),"sub"=>format!("{ty} cannot be subtracted from a TransferFunction."),_=>format!("TransferFunction cannot be multiplied with {ty}.")}).into());}
            if !state&&ne(c,&control_field(c,&this,"var")?,&control_field(c,&other,"var")?)?{return Err(mismatch(c)?);}
            let flatten=if op=="mul"{os}else{op_};let mut out=vec![this];
            if flatten{for v in args(c,&other)?{out.push(if op=="sub"{super::slim_ph1_protocol::py_negate(c,&v)?}else{v});}}else{out.push(if op=="sub"{super::slim_ph1_protocol::py_negate(c,&other)?}else{other});}
            return call(c,LTI,if op=="mul"{"Series"}else{"Parallel"},out);
        }
        if ser{
            if op=="add"{let mut out=vec![this];if op_{out.extend(args(c,&other)?);}else{out.push(other);}return call(c,LTI,"Parallel",out);}
            let mut out=args(c,&this)?;out.push(other);return call(c,LTI,"Series",out);
        }
        if op=="add"{let mut out=args(c,&this)?;out.push(other);return call(c,LTI,"Parallel",out);}
        let mut out=vec![this];if os{out.extend(args(c,&other)?);}else{out.push(other);}return call(c,LTI,"Series",out);
    }
    if op=="div"{
        if ot{
            if tf&&ne(c,&control_field(c,&this,"var")?,&control_field(c,&other,"var")?)?{return Err(mismatch(c)?);}
            let inverse=call(c,LTI,"TransferFunction",vec![control_field(c,&other,"den")?,control_field(c,&other,"num")?,control_field(c,&other,"var")?])?;
            let mut out=if ser{args(c,&this)?}else{vec![this]};out.push(inverse);return call(c,LTI,"Series",out);
        }
        if ser&&os{
            let class=global(c,LTI,"TransferFunction")?;
            let lhs=attr::call(c,&this,"rewrite",vec![class.clone()])?;let rhs=attr::call(c,&other,"rewrite",vec![class])?;
            return raw_ops::true_divide(c,&lhs,&rhs);
        }
        if op_&&c.host.sequence_len(&attr::get(c,&other,"args")?)?==2{
            let seq=attr::get(c,&other,"args")?;let first=slot::get_item(c,&seq,&Value::int(0))?;let second=slot::get_item(c,&seq,&Value::int(1))?;
            if is(c,&first,"TransferFunction")?&&(is(c,&second,"Series")?||tf&&is(c,&second,"TransferFunction")?){
                if ne(c,&control_field(c,&this,"var")?,&control_field(c,&other,"var")?)?{
                    if tf{return Err(Error::InvalidArgument(dedent(c,"\n                    Both TransferFunction and Parallel should use the\n                    same complex variable of the Laplace transform.")?).into());}return Err(mismatch(c)?);
                }
                if tf{
                    if c.host.eq(&second,&this)?{return call(c,LTI,"Feedback",vec![this,first]);}
                    if !is(c,&second,"Series")?{return call(c,LTI,"Feedback",vec![this,second]);}
                    let values=lists::new(args(c,&second)?);let value=Value::Shared(values.object());
                    if slot::contains(c,&value,&this)?{lists::remove(c,&values,&this)?;}else{return call(c,LTI,"Feedback",vec![this,call(c,LTI,"Series",list(c,&value)?)?]);}
                    let second=if c.host.sequence_len(&value)?==1{slot::get_item(c,&value,&Value::int(0))?}else{call(c,LTI,"Series",list(c,&value)?)?};
                    return call(c,LTI,"Feedback",vec![this,second]);
                }
                let first_set=Value::Shared(set::from_items(c,set::Flavor::Set,args(c,&this)?)?.object());let second_set=Value::Shared(set::from_items(c,set::Flavor::Set,args(c,&second)?)?.object());
                let result=attr::call(c,&first_set,"symmetric_difference",vec![second_set])?;let result=list(c,&result)?;
                let second=if result.is_empty(){first}else if result.len()==1{result[0].clone()}else{call(c,LTI,"Series",result)?};
                return call(c,LTI,"Feedback",vec![this,second]);
            }
        }
        return Err(Error::InvalidArgument(if tf{format!("TransferFunction cannot be divided by {}.",type_str(c,&other)?)}else{"This transfer function expression is invalid.".into()}).into());
    }
    Ok(Value::NotImplemented)
}
fn mimo(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let this=a.value(0);let other=a.value(1);let op=text(c,&a.value(2))?;
    let ser=is(c,&this,"MIMOSeries")?;let par=is(c,&this,"MIMOParallel")?;let tfm=is(c,&this,"TransferFunctionMatrix")?;
    if !ser&&!par&&!tfm{return Ok(Value::NotImplemented);}
    if op=="rsub"{return if tfm{Ok(Value::NotImplemented)}else{binary(c,Arith::Add,&super::slim_ph1_protocol::py_negate(c,&this)?,&other)};}
    if op=="radd"&&tfm||!is(c,&other,"MIMOLinearTimeInvariant")?{return Ok(Value::NotImplemented);}
    match op.as_str(){
        "add"|"radd"=>{let mut out=if par{args(c,&this)?}else{vec![this]};if !par&&is(c,&other,"MIMOParallel")?{out.extend(args(c,&other)?);}else{out.push(other);}call(c,LTI,"MIMOParallel",out)},
        "sub"=>binary(c,Arith::Add,&this,&super::slim_ph1_protocol::py_negate(c,&other)?),
        "mul"=>{let mut out=if is(c,&other,"MIMOSeries")?{args(c,&other)?}else{vec![other]};if ser{out.extend(args(c,&this)?);}else{out.push(this);}call(c,LTI,"MIMOSeries",out)},
        _=>Ok(Value::NotImplemented),
    }
}
fn method(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let this=a.value(0);let kind=text(c,&a.value(1))?;let name=text(c,&a.value(2))?;
    if name=="rewrite"{
        let flag=if kind.ends_with("Series"){"_is_series_StateSpace"}else{"_is_parallel_StateSpace"};
        if c.truthy(&control_field(c,&this,flag)?)?{return attr::call(c,&attr::call(c,&this,"doit",vec![])?,"rewrite",vec![global(c,LTI,"TransferFunction")?]);}
        return attr::call(c,&this,"doit",vec![]);
    }
    let mut values=args(c,&this)?;
    if name=="neg"{if kind=="MIMOSeries"{let first=values.first_mut().ok_or_else(||Error::Index("list index out of range".into()))?;*first=super::slim_ph1_protocol::py_negate(c,first)?;}else{values=values.iter().map(|v|super::slim_ph1_protocol::py_negate(c,v)).collect::<Result<Vec<_>>>()?;}return call(c,LTI,&kind,values);}
    Ok(Value::NotImplemented)
}
