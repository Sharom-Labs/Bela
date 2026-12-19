//! Existing object/slot protocols adapt the engine's explicit evaluation.
use crate::{Ctx,Result,Value,Op,Ty};
use crate::op::pos;
macro_rules! methods {
    ($($id:ident,$owner:literal;)*)=>{$(
        pub static $id:Op=Op::method(concat!($owner,".as_explicit"),concat!("sympy.tensor.array.expressions.array_expressions.",$owner,".as_explicit"),$owner,&[pos("self",Ty::Any)],Ty::Any,|c,a|{
            let object=a.value(0);let e=sym(c,&object)?;evaluate(c,object,&e)
        }).borrow_objects();
    )*};
}
methods! {
    PRODUCT,"ArrayTensorProduct";
    ADD,"ArrayAdd";
    PERMUTE,"PermuteDims";
    DIAGONAL,"ArrayDiagonal";
    CONTRACTION,"ArrayContraction";
    APPLY,"ArrayElementwiseApplyFunc";
    RESHAPE,"Reshape";
}
crate::register_ops! { PRODUCT, ADD, PERMUTE, DIAGONAL, CONTRACTION, APPLY, RESHAPE }
use crate::object::{attr,slot};
use super::slim_te1_protocol::{constructor,instance,sym,owned_array,call_table};
use bela_tensor::array_expr::explicit::{self,Protocol};
use bela_core::Expr;

struct Adapter<'a,'b>(&'a Ctx<'b>);
impl Adapter<'_,'_> {
    fn native<T>(&self,r:Result<T>)->bela_core::Result<T>{r.map_err(crate::NativeError::into_core)}
}
impl Protocol for Adapter<'_,'_> {
    type Value=Value;
    fn expression(&self,e:&Expr)->bela_core::Result<Value>{
        if !self.0.host.exports_containers() && bela_tensor::array::expr::is_native(e) {
            return Ok(bela_native_tensor_support::value(std::sync::Arc::new(crate::arrays::ArrayValue {
                live: Default::default(),
                snapshot: bela_tensor::array::snapshot::Snapshot::from_packed(e)?,
                source: None, raw: Default::default(),
            })));
        }
        Ok(Value::Expr(e.clone()))
    }
    fn scalar(&self,v:&Value)->bela_core::Result<Expr>{self.native(sym(self.0,v))}
    fn explicit(&self,v:Value)->bela_core::Result<Value>{
        self.native(attr::has(self.0,&v,"as_explicit").and_then(|has|if has {attr::call(self.0,&v,"as_explicit",vec![])}else{Ok(v)}))
    }
    fn is_array(&self,v:&Value)->bela_core::Result<bool>{self.native(instance(self.0,v,"sympy.tensor.array.ndim_array","NDimArray"))}
    fn is_matrix(&self,v:&Value)->bela_core::Result<bool>{self.native(instance(self.0,v,"sympy.matrices.matrixbase","MatrixBase"))}
    fn is_matrix_expr(&self,v:&Value)->bela_core::Result<bool>{self.native(instance(self.0,v,"sympy.matrices.expressions.matexpr","MatrixExpr"))}
    fn array(&self,v:Value)->bela_core::Result<Value>{self.native(constructor(self.0,"sympy.tensor.array.dense_ndim_array","ImmutableDenseNDimArray",vec![v]))}
    fn operation(&self,name:&str,args:Vec<Value>)->bela_core::Result<Value>{
        self.native(crate::object::base::call_global(self.0,"sympy.tensor.array.arrayop",name,args,vec![],|c,args| super::slim_te1_protocol::call_table(c,name,args,vec![])))
    }
    fn add(&self,a:Value,b:Value)->bela_core::Result<Value>{
        if owned_array(&a) {
            return self.native(call_table(self.0,"_slim_te1_array_arithmetic",vec![a,b,Value::str("add")],vec![]));
        }
        if self.0.host.exports_containers()
            && let Some(value) = self.native(self.0.host.binary_operator("+", &a, &b))?
        {
            return Ok(value);
        }
        self.native(crate::raw_ops::binary(self.0, crate::Arith::Add, &a, &b))
    }
    fn scalar_cell(&self,v:Value)->bela_core::Result<Value>{self.native(slot::get_item(self.0,&v,&Value::Tuple(vec![])))}
    fn apply(&self,v:Value,function:&Expr)->bela_core::Result<Value>{self.native(attr::call(self.0,&v,"applyfunc",vec![Value::Expr(function.clone())]))}
    fn reshape(&self,v:Value,shape:&[Expr])->bela_core::Result<Value>{self.native(attr::call(self.0,&v,"reshape",shape.iter().cloned().map(Value::Expr).collect()))}
}
pub fn evaluate(c:&Ctx<'_>,object:Value,e:&Expr)->Result<Value>{Ok(explicit::evaluate(&Adapter(c),object,e)?)}
