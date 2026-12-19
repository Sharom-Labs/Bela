//! Constructor and formatting protocols for engine-owned control state.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::{Args,Ctx,Op,Result,Ty,Value,Arith,raw_ops};
use crate::op::pos;
use crate::object::attr;
use super::slim_ph1_protocol::*;
use bela_core::Error;
use bela_physics::control::ControlClass;
macro_rules! operation{($id:ident,$name:literal,[$($arg:literal),*],$f:ident)=>{pub static $id:Op=Op::function(concat!("_slim_ph1_control_",$name),concat!("sympy_bela._runtime._slim_ph1_control_",$name),&[$(pos($arg,Ty::Any)),*],Ty::Any,$f).borrow_objects();};}
operation!(SS_NEW,"ss_new",["cls","A","B","C","D"],ss_new);
operation!(SS_REPR,"ss_repr",["self"],ss_repr);
operation!(SS_EVALF,"ss_evalf",["self","prec"],ss_evalf);
operation!(SS_PRETTY,"ss_pretty",["self","printer"],ss_pretty);
operation!(PID_NEW,"pid_new",["cls","kp","ki","kd","tf","var"],pid_new);
operation!(PID_REPR,"pid_repr",["self"],pid_repr);
operation!(SS_BINARY,"ss_binary",["self","other","op"],ss_binary);
operation!(SS_TO_TF,"ss_to_tf",["self"],ss_to_tf);
operation!(TF_TO_SS,"tf_to_ss",["self"],tf_to_ss);
crate::register_ops!{SS_NEW,SS_REPR,SS_EVALF,SS_PRETTY,PID_NEW,PID_REPR,SS_BINARY,SS_TO_TF,TF_TO_SS}
fn arithmetic(c:&Ctx<'_>,op:Arith,x:&Value,y:&Value)->Result<Value>{super::slim_ph1_protocol::py_binary(c,op,x,y)}
fn tf_to_ss(c:&Ctx<'_>,a:&Args)->Result<Value>{Ok(Value::Expr(c.core.control_tf_to_ss(&c.convert(&a.value(0))?)?))}
fn ss_to_tf(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let rows=c.core.control_ss_to_tf(&c.convert(&a.value(0))?)?;
    let mut out=vec![];
    for row in rows{let mut values=vec![];for value in row{flag(c,"TransferFunction",false)?;values.push(Value::Expr(value));}out.push(Value::List(values));}
    Ok(Value::List(out))
}
fn ss_binary(c:&Ctx<'_>,a:&Args)->Result<Value>{
    use bela_physics::control::StateScalarOp;
    let this=a.value(0);let other=a.value(1);let name=text(c,&a.value(2))?;
    if name=="sub"{return arithmetic(c,Arith::Add,&this,&super::slim_ph1_protocol::py_negate(c,&other)?);}
    if name=="rsub"{return arithmetic(c,Arith::Add,&other,&super::slim_ph1_protocol::py_negate(c,&this)?);}
    let ss=c.convert(&this)?;
    let op=match name.as_str(){"add"|"radd"=>StateScalarOp::Add,"rmul"=>StateScalarOp::RMul,_=>StateScalarOp::Mul};
    let node=if name=="neg"{c.core.control_ss_neg(&ss)?}
    else if isa(c,&other,"builtins","bool")?{c.core.control_ss_scalar_bool(&ss,c.truthy(&other)?,op)?}
    else if isa(c,&other,"builtins","int")?||isa(c,&other,"builtins","float")?||isa(c,&other,"builtins","complex")?||isa(c,&other,"sympy","Symbol")?{
        let value=call(c,"sympy","sympify",vec![other])?;
        c.core.control_ss_scalar(&ss,&c.convert(&value)?,op)?
    }else{
        let other=c.convert(&other).unwrap_or_else(|_|c.core.zero());
        if name=="add"||name=="radd"{c.core.control_ss_add(&ss,&other)?}else{c.core.control_ss_mul(&ss,&other)?}
    };
    Ok(Value::Expr(node))
}
fn ss_new(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let zero=|v|call(c,"sympy","zeros",v);
    let aa=if none(c,&a.value(1)){zero(vec![Value::int(1)])?}else{a.value(1)};
    let bb=if none(c,&a.value(2)){zero(vec![attr::get(c,&aa,"rows")?,Value::int(1)])?}else{a.value(2)};
    let cc=if none(c,&a.value(3)){zero(vec![Value::int(1),attr::get(c,&aa,"cols")?])?}else{a.value(3)};
    let dd=if none(c,&a.value(4)){zero(vec![attr::get(c,&cc,"rows")?,attr::get(c,&bb,"cols")?])?}else{a.value(4)};
    let mats=[strict(c,&aa)?,strict(c,&bb)?,strict(c,&cc)?,strict(c,&dd)?];
    for m in &mats{if !isa(c,m,"sympy","ImmutableDenseMatrix")?{return Err(Error::Type("A, B, C and D inputs must all be sympy Matrices.".into()).into());}}
    let node=c.core.control_new(ControlClass::StateSpace,mats.iter().map(|v|c.convert(v)).collect::<Result<Vec<_>>>()?)?;
    if c.host.exports_containers(){c.host.allocate_expression_class(&a.value(0),&node)}else{super::control_state7::own(c,node)}
}
fn fields(c:&Ctx<'_>,v:&Value)->Result<Vec<Value>>{["_A","_B","_C","_D"].into_iter().map(|n|attr::get(c,v,n)).collect()}
fn ss_repr(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let mut parts=vec![];
    for m in fields(c,&a.value(0))?{
        parts.push(if c.host.exports_containers(){text(c,&attr::call(c,&m,"__repr__",vec![])?)?}else{c.host.repr(&m)?});
    }
    Ok(Value::str(&format!("StateSpace(\n{},\n\n{},\n\n{},\n\n{})",parts[0],parts[1],parts[2],parts[3])))
}
fn ss_evalf(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let prec=c.host.index_integer(&a.value(1))?.to_i64().ok_or_else(||Error::Overflow("Python int too large to convert to C long".into()))?;
    let mut values=vec![];
    for m in fields(c,&a.value(0))?{values.push(attr::call_kw(c,&m,"evalf",vec![],vec![("n".into(),Value::int(bela_core::prec_to_dps(prec)))])?);}
    call(c,LTI,"StateSpace",values)
}
fn ss_pretty(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let f=fields(c,&a.value(0))?;
    let rows=Value::List(vec![Value::List(f[..2].to_vec()),Value::List(f[2..].to_vec())]);
    let block=call(c,"sympy","BlockMatrix",vec![rows])?;
    let blocks=if !c.host.exports_containers()&&let Value::Expr(node)=&block&&bela_matrices::expressions::is(node,bela_matrices::MatClass::BlockMatrix){
        Value::Expr(bela_core::matrix_node::from_matrix(c.core,&bela_matrices::expressions::blockmatrix::blocks(node)?))
    }else{attr::get(c,&block,"blocks")?};
    attr::call(c,&a.value(1),"_print",vec![blocks])
}
fn pid_new(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let kp=strict(c,&a.value(1))?;let ki=strict(c,&a.value(2))?;let kd=strict(c,&a.value(3))?;let tf=strict(c,&a.value(4))?;let var=a.value(5);
    let mul=|x:&Value,y:&Value|arithmetic(c,Arith::Mul,x,y);let add=|x:&Value,y:&Value|arithmetic(c,Arith::Add,x,y);
    let square=raw_ops::square(c,&var)?;
    let num=add(&add(&add(&add(&mul(&mul(&kp,&tf)?,&square)?,&mul(&kp,&var)?)?,&mul(&mul(&ki,&tf)?,&var)?)?,&ki)?,&mul(&kd,&square)?)?;
    let den=add(&mul(&tf,&square)?,&var)?;
    table(c,"_slim_ph1_control_tf_value",vec![a.value(0),num.clone(),den.clone(),var.clone()],vec![])?;
    let node=c.core.control_pid_from_parts(vec![c.convert(&num)?,c.convert(&den)?,c.convert(&var)?],vec![c.convert(&kp)?,c.convert(&ki)?,c.convert(&kd)?,c.convert(&tf)?])?;
    c.host.allocate_expression_class(&a.value(0),&node)
}
fn pid_repr(c:&Ctx<'_>,a:&Args)->Result<Value>{
    let mut parts=vec![];
    for name in ["kp","ki","kd","tf","var"]{parts.push(c.host.to_str(&control_field(c,&a.value(0),name)?)?);}
    Ok(Value::str(&format!("PIDController({})",parts.join(", "))))
}
