//! SISO/MIMO feedback constructor ordering and live sensitivity protocol.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::{Args,Ctx,Op,Result,Ty,Value,Arith};
use crate::op::pos;
use crate::object::attr;
use super::slim_ph1_protocol::*;
use bela_core::Error;
pub static NEW:Op=Op::function("_slim_ph1_control_feedback_new","sympy_bela._runtime._slim_ph1_control_feedback_new",&[pos("cls",Ty::Any),pos("sys1",Ty::Any),pos("sys2",Ty::Any),pos("sign",Ty::Any)],Ty::Any,|c,a|new(c,a,false)).borrow_objects();
pub static MIMO_NEW:Op=Op::function("_slim_ph1_control_mimo_feedback_new","sympy_bela._runtime._slim_ph1_control_mimo_feedback_new",&[pos("cls",Ty::Any),pos("sys1",Ty::Any),pos("sys2",Ty::Any),pos("sign",Ty::Any)],Ty::Any,|c,a|new(c,a,true)).borrow_objects();
pub static INVERTIBLE:Op=Op::function("_slim_ph1_control_mimo_invertible","sympy_bela._runtime._slim_ph1_control_mimo_invertible",&[pos("a",Ty::Any),pos("b",Ty::Any),pos("sign",Ty::Any)],Ty::Any,|c,a|Ok(Value::Bool(invertible(c,&a.value(0),&a.value(1),&a.value(2))?))).borrow_objects();
pub static METHOD:Op=Op::function("_slim_ph1_control_mimo_feedback","sympy_bela._runtime._slim_ph1_control_mimo_feedback",&[pos("self",Ty::Any),pos("name",Ty::Any),pos("cancel",Ty::Any),pos("expand",Ty::Any)],Ty::Any,method).borrow_objects();
crate::register_ops!{NEW,MIMO_NEW,INVERTIBLE,METHOD}
fn ne(c:&Ctx<'_>,a:&Value,b:&Value)->Result<bool>{c.truthy(&c.host.rich_compare("!=",a,b)?)}
fn mul(c:&Ctx<'_>,a:&Value,b:&Value)->Result<Value>{super::slim_ph1_protocol::py_binary(c,Arith::Mul,a,b)}
fn state(c:&Ctx<'_>,v:&Value)->Result<bool>{c.truthy(&control_field(c,v,"is_StateSpace_object")?)}
fn sign_check(c:&Ctx<'_>,sign:&Value)->Result<()>{
    if !c.host.eq(sign,&Value::int(-1))?&&!c.host.eq(sign,&Value::int(1))?{return Err(Error::InvalidArgument(dedent(c,"\n                Unsupported type for feedback. `sign` arg should\n                either be 1 (positive feedback loop) or -1\n                (negative feedback loop).")?).into());}Ok(())
}
fn invertible(c:&Ctx<'_>,a:&Value,b:&Value,sign:&Value)->Result<bool>{
    let eye=call(c,"sympy","eye",vec![control_field(c,a,"num_outputs")?])?;
    let first=mul(c,sign,&control_field(c,&attr::call(c,a,"doit",vec![])?,"_expr_mat")?)?;
    let second=control_field(c,&attr::call(c,b,"doit",vec![])?,"_expr_mat")?;
    let m=super::slim_ph1_protocol::py_binary(c,Arith::Sub,&eye,&mul(c,&first,&second)?)?;
    ne(c,&attr::call(c,&m,"det",vec![])?,&Value::int(0))
}
fn new(c:&Ctx<'_>,a:&Args,mimo:bool)->Result<Value>{
    let cls=a.value(0);let first=a.value(1);let sign=a.value(3);
    let second=if !mimo&&!c.truthy(&a.value(2))?{call(c,LTI,"TransferFunction",vec![Value::int(1),Value::int(1),control_field(c,&first,"var")?])?}else{a.value(2)};
    for (v,label) in [(&first,"sys1"),(&second,"sys2")]{
        let names:&[&str]=if mimo{&["TransferFunctionMatrix","MIMOSeries","StateSpace"]}else{&["TransferFunction","Series","Feedback","StateSpace"]};
        let mut valid=false;for name in names{if isa(c,v,LTI,name)?{valid=true;break;}}
        if !valid{return Err(Error::Type(format!("Unsupported type for `{label}` in {}.",if mimo{"MIMO Feedback"}else{"Feedback"})).into());}
    }
    if mimo{
        if ne(c,&control_field(c,&first,"num_inputs")?,&control_field(c,&second,"num_outputs")?)?||ne(c,&control_field(c,&first,"num_outputs")?,&control_field(c,&second,"num_inputs")?)?{return Err(Error::InvalidArgument(dedent(c,"\n                Product of `sys1` and `sys2` must\n                yield a square matrix.")?).into());}
    }else{
        let counts=[control_field(c,&first,"num_inputs")?,control_field(c,&first,"num_outputs")?,control_field(c,&second,"num_inputs")?,control_field(c,&second,"num_outputs")?];
        for i in 0..4{let right=if i==3{Value::int(1)}else{counts[i+1].clone()};if !c.host.eq(&counts[i],&right)?{return Err(Error::InvalidArgument("To use Feedback connection for MIMO systems\n                            use MIMOFeedback instead.".into()).into());}}
    }
    sign_check(c,&sign)?;
    if state(c,&first)?||state(c,&second)?{
        class_flag(c,&cls,"is_StateSpace_object",true)?;
    }else{
        if mimo{
            if !invertible(c,&first,&second,&sign)?{return Err(Error::InvalidArgument("Non-Invertible system inputted.".into()).into());}
            class_flag(c,&cls,"is_StateSpace_object",false)?;
        }else{
            let product=call(c,"sympy","Mul",vec![attr::call(c,&first,"to_expr",vec![])?,attr::call(c,&second,"to_expr",vec![]) ?])?;
            if c.host.eq(&attr::call(c,&product,"simplify",vec![])?,&sign)?{return Err(Error::InvalidArgument("The equivalent system will have zero denominator.".into()).into());}
        }
        if ne(c,&control_field(c,&first,"var")?,&control_field(c,&second,"var")?)?{return Err(Error::InvalidArgument(dedent(c,if mimo{"\n                Both `sys1` and `sys2` should be using the\n                same complex variable."}else{"Both `sys1` and `sys2` should be using the\n                same complex variable."})?).into());}
        if !mimo{class_flag(c,&cls,"is_StateSpace_object",false)?;}
    }
    let args=vec![c.convert(&first)?,c.convert(&second)?,sym(c,&sign)?];
    let node=if mimo{c.core.control_mimo_feedback_from_validated_args(args)?}else{c.core.control_feedback_from_validated_args(args)?};
    c.host.allocate_expression_class(&cls,&node)
}
/// The legacy matrix transport accepts a matrix view with a `tolist` slot.
pub fn expr_matrix(c:&Ctx<'_>,v:&Value)->Result<bela_core::Expr>{
    match c.convert(v){Ok(e)=>Ok(e),Err(_)=>c.convert(&call(c,"sympy","ImmutableMatrix",vec![attr::call(c,v,"tolist",vec![]) ?])?)}
}
fn method(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let this=a.value(0);let name=text(c,&a.value(1))?;
    if name=="rewrite"{return attr::call(c,&this,"doit",vec![]);}
    let first=control_field(c,&this,"sys1")?;let second=control_field(c,&this,"sys2")?;let sign=control_field(c,&this,"sign")?;
    if name=="neg"{return call(c,LTI,"MIMOFeedback",vec![super::slim_ph1_protocol::py_negate(c,&first)?,super::slim_ph1_protocol::py_negate(c,&second)?,sign]);}
    if name=="doit"&&state(c,&this)?{return super::control_more50::state_feedback(c,&this);}
    let live=|v:&Value|->Result<bela_core::matrix_data::Matrix>{bela_core::matrix_node::to_matrix(&expr_matrix(c,&control_field(c,&attr::call(c,v,"doit",vec![])?,"_expr_mat")?)?).map_err(Into::into)};
    let (m1,m2)=(live(&first)?,live(&second)?);let sign=c.convert(&sign)?;
    if name=="sensitivity"{let m=c.core.control_mimo_sensitivity_of(&m1,&m2,&sign)?;return Ok(Value::Expr(bela_core::matrix_node::from_matrix(c.core,&m)));}
    let result=c.core.control_mimo_feedback_eval_of(&m1,&m2,&sign,&c.convert(&control_field(c,&this,"var")?)?,c.truthy(&a.value(2))?,c.truthy(&a.value(3))?);
    flag(c,"TransferFunction",false)?;
    Ok(Value::Expr(result?))
}
