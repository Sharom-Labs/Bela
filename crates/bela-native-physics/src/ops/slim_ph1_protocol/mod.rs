//! Shared PH1 boundary readers. Retain callback-owned items until each scalar
//! conversion is explicitly requested; do not use the legacy next_item codec.
use crate::{Ctx,Result,Value,SympifyOptions};
use crate::object::{attr,base};
use bela_core::Expr;
pub const LTI:&str="sympy.physics.control.lti";
pub fn none(c:&Ctx<'_>,v:&Value)->bool{v.is_none()||c.host.same_object(v,&Value::None)}
pub fn list(c:&Ctx<'_>,v:&Value)->Result<Vec<Value>>{
    match v {
        Value::List(v)|Value::Tuple(v)|Value::Set(v)|Value::FrozenSet(v)=>Ok(v.clone()),
        _=>{let it=c.host.iterator(v)?;let mut out=vec![];while let Some(v)=c.host.next_object(&it)?{out.push(v);}Ok(out)}
    }
}
pub fn text(c:&Ctx<'_>,v:&Value)->Result<String>{c.string_value(v).ok_or_else(||bela_core::Error::Type("expected str".into()).into())}
pub fn strict(c:&Ctx<'_>,v:&Value)->Result<Value>{base::call_global(c,"sympy.core.sympify","_sympify",vec![v.clone()],vec![],|c,args|c.host.sympify_with(c.core,&args[0],&SympifyOptions{strict:true,..Default::default()}))}
pub fn sym(c:&Ctx<'_>,v:&Value)->Result<Expr>{c.convert(&strict(c,v)?)}
pub fn expr(c:&Ctx<'_>,v:&Value)->Result<Expr>{c.sympify_expr(v)}
pub fn expressions(v:impl IntoIterator<Item=Expr>)->Value{Value::Tuple(v.into_iter().map(Value::Expr).collect())}
pub fn global(c:&Ctx<'_>,module:&str,name:&str)->Result<Value>{base::global_value(c,module,name,Value::Class(name.into()))}
pub fn isa(c:&Ctx<'_>,v:&Value,module:&str,name:&str)->Result<bool>{
    let class=global(c,module,name)?;
    if !c.host.exports_containers()&&module==LTI&&matches!(&class,Value::Class(n) if n.as_ref()==name){
        use bela_physics::control::ControlClass as C;
        let actual=match v{Value::Expr(e)=>C::of_expr(e),Value::Shared(owner) if crate::record::kind(owner.kind()).is_some()=>C::from_name(owner.kind()),_=>None};
        if let Some(actual)=actual{
            if name=="LinearTimeInvariant"{return Ok(true);}
            if name=="SISOLinearTimeInvariant"{return Ok(matches!(actual,C::Siso|C::TransferFunction|C::PIDController|C::Series|C::Parallel|C::Feedback));}
            if name=="MIMOLinearTimeInvariant"{return Ok(matches!(actual,C::Mimo|C::TransferFunctionMatrix|C::MIMOSeries|C::MIMOParallel|C::MIMOFeedback));}
            if let Some(base)=C::from_name(name){return Ok(bela_physics::control::class_derives(actual,base));}
        }
    }
    c.host.instance_of(v,&class)
}
pub fn call(c:&Ctx<'_>,module:&str,name:&str,args:Vec<Value>)->Result<Value>{
    let class=global(c,module,name)?;
    if !c.host.exports_containers()&&matches!(&class,Value::Class(n) if n.as_ref()==name){
        if crate::find(name).is_some(){return table(c,name,args,vec![]);}
        if module=="sympy"&&name=="Tuple"{return Ok(Value::Expr(c.core.tuple(&args.iter().map(|v|expr(c,v)).collect::<Result<Vec<_>>>()?)?));}
        if module=="sympy"&&name=="Mul"{return Ok(Value::Expr(c.core.mul(args.iter().map(|v|expr(c,v)).collect::<Result<Vec<_>>>()?)?));}
        if module=="sympy"&&matches!(name,"ImmutableMatrix"|"BlockMatrix")&&args.len()==1{
            let rows=list(c,&args[0])?.iter().map(|row|list(c,row)?.iter().map(|v|expr(c,v)).collect::<Result<Vec<_>>>()).collect::<Result<Vec<_>>>()?;
            let value=if name=="BlockMatrix"{bela_matrices::expressions::blockmatrix::new(c.core,rows)?}else{bela_physics::control::matrix::immutable_rows(c.core,rows)?};
            return Ok(Value::Expr(value));
        }
        if module==LTI&&matches!(name,"Series"|"Parallel"|"MIMOSeries"|"MIMOParallel"){
            return table(c,if name.starts_with("MIMO"){"_slim_ph1_control_mimo_new"}else{"_slim_ph1_control_connection_new"},vec![class,Value::str(name),Value::Tuple(args),Value::Bool(false)],vec![]);
        }
        if module==LTI&&matches!(name,"Feedback"|"MIMOFeedback"){
            let mut values=vec![class];values.extend(args);if values.len()==2{values.push(Value::None);}if values.len()==3{values.push(Value::int(-1));}
            return table(c,if name=="Feedback"{"_slim_ph1_control_feedback_new"}else{"_slim_ph1_control_mimo_feedback_new"},values,vec![]);
        }
        let constructor=match (module,name){(LTI,"TransferFunction")=>Some(("_slim_ph1_control_tf_new",3)),(LTI,"StateSpace")=>Some(("_slim_ph1_control_ss_new",4)),_=>None};
        if let Some((op,count))=constructor{let mut values=vec![class];values.extend(args);while values.len()<=count{values.push(Value::None);}return table(c,op,values,vec![]);}
    }
    base::construct(c,&class,args,vec![])
}
pub fn table(c:&Ctx<'_>,name:&str,args:Vec<Value>,kw:Vec<(String,Value)>)->Result<Value>{let op=crate::find(name).ok_or_else(||bela_core::Error::Attribute(format!("unknown operation {name}")))?;op.run(c,&crate::bind(op,args,kw)?)}
pub fn dedent(c:&Ctx<'_>,s:&str)->Result<String>{
    let f=base::global_value(c,"sympy.utilities.misc","filldedent",Value::None)?;
    if !none(c,&f){return text(c,&base::construct(c,&f,vec![Value::str(s)],vec![])?);}
    Ok(bela_core::error_text::filldedent(s))
}
/// Declared data properties of canonical immutable control nodes. Hosted
/// receivers and shared records always retain their own descriptor protocol.
pub fn control_field(c:&Ctx<'_>,v:&Value,name:&str)->Result<Value>{
    use bela_physics::control::{ControlClass as C,has_state};
    if !c.host.exports_containers()&&let Value::Expr(node)=v&&let Some(kind)=C::of_expr(node){
        match name{
            "is_StateSpace_object"|"_is_series_StateSpace"|"_is_parallel_StateSpace"=>return Ok(Value::Bool(has_state(node))),
            "num_inputs"|"num_outputs"|"shape"|"is_SISO"=>{
                let (inputs,outputs)=bela_physics::control::mimo::signal_counts(c.core,node)?;
                return Ok(match name{"num_inputs"=>Value::int_u64(inputs as u64),"num_outputs"=>Value::int_u64(outputs as u64),"is_SISO"=>Value::Bool(inputs==1&&outputs==1),_=>Value::Tuple(vec![Value::int_u64(outputs as u64),Value::int_u64(inputs as u64)])});
            },
            "sys1"|"sys2"|"sign" if matches!(kind,C::Feedback|C::MIMOFeedback)=>{return Ok(Value::Expr(node.args()[match name{"sys1"=>0,"sys2"=>1,_=>2}].clone()));},
            "kp"|"ki"|"kd"|"tf" if matches!(kind,C::PIDController)=>{
                if let bela_core::Node::Compound(_, raw) = node.node() {
                    return Ok(Value::Expr(raw[3+match name{"kp"=>0,"ki"=>1,"kd"=>2,_=>3}].clone()));
                }
            },
            _=>{}
        }
        return super::control_more50::field(c,v,name);
    }
    attr::get(c,v,name)
}
pub fn class_flag(c:&Ctx<'_>,class:&Value,name:&str,value:bool)->Result<()>{
    if c.host.exports_containers(){attr::set(c,class,name,Value::Bool(value))?;}
    Ok(())
}
pub fn flag(c:&Ctx<'_>,class:&str,value:bool)->Result<()>{
    let cls=global(c,LTI,class)?;
    if c.host.exports_containers(){attr::set(c,&cls,"is_StateSpace_object",Value::Bool(value))?;}
    Ok(())
}
/// `a op b` as the runtime evaluates it (its numeric slots, reflected
/// operations included), as the former binding's `a.add(b)` did; natively,
/// the shared raw arithmetic.
pub fn py_binary(c: &Ctx<'_>, op: crate::Arith, a: &Value, b: &Value) -> Result<Value> {
    if c.host.exports_containers()
        && let Some(value) = c.host.binary_operator(op.symbol(), a, b)?
    {
        return Ok(value);
    }
    if !c.host.exports_containers() {
        use bela_matrices::expressions::{self as mx, matadd, matmul};
        let (left, right) = (expr(c, a)?, expr(c, b)?);
        if mx::is_matrix(&left) || mx::is_matrix(&right) {
            let value = match op {
                crate::Arith::Add => matadd::new_evaluated(c.core, vec![left, right])?,
                crate::Arith::Sub => {
                    let negative = matmul::new_evaluated(c.core, vec![c.core.integer(-1), right])?;
                    matadd::new_evaluated(c.core, vec![left, negative])?
                },
                crate::Arith::Mul => matmul::new_evaluated(c.core, vec![left, right])?,
            };
            return Ok(Value::Expr(value));
        }
    }
    crate::raw_ops::binary(c, op, a, b)
}
/// `-value` as the runtime evaluates it (the former binding's `neg()`).
pub fn py_negate(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if c.host.exports_containers()
        && let Some(result) = c.host.unary_operator("-", value)?
    {
        return Ok(result);
    }
    if !c.host.exports_containers()
        && let Value::Expr(node) = value
    {
        use bela_physics::prelude::*;
        use bela_physics::control::{ControlClass as C, TfmOp};
        if let Some(class) = C::of_expr(node) {
            let result = match class {
                C::TransferFunctionMatrix => c.core.control_tfm_op(node, TfmOp::Neg)?,
                C::StateSpace => c.core.control_ss_neg(node)?,
                C::TransferFunction | C::PIDController | C::Series | C::Parallel | C::Feedback => c.core.control_neg(node)?,
                C::MIMOFeedback => return table(c, "_slim_ph1_control_mimo_feedback", vec![value.clone(), Value::str("neg"), Value::Bool(true), Value::Bool(true)], vec![]),
                C::MIMOSeries | C::MIMOParallel => return table(c, "_slim_ph1_control_mimo_method", vec![value.clone(), Value::str(class.name()), Value::str("neg"), Value::Bool(false)], vec![]),
                _ => return Err(bela_core::Error::Type(format!("bad operand type for unary -: '{}'", class.name())).into()),
            };
            return Ok(Value::Expr(result));
        }
    }
    crate::raw_ops::negate(c, value)
}
