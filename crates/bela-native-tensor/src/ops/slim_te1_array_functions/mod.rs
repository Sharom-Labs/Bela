//! Array-expression function transport, shared by Python and C.
use crate::{Args, Ctx, Op, Result, Ty, Value};
use crate::op::{pos,varargs};
use crate::object::{attr,base};
use super::slim_te1_protocol::*;
use bela_core::{Expr,Error};
use bela_tensor::array_expr as ae;
use ae::{product,to_matrix,from_indexed,derivative};

pub static FUNCTION: Op = Op::function("_slim_te1_arrexpr_fn", "sympy_bela._runtime._slim_te1_arrexpr_fn", &[pos("name",Ty::Any),varargs("args",Ty::Any)],Ty::Any,run).borrow_objects();
crate::register_ops! { FUNCTION }

pub struct Backend<'a,'b> { pub ctx: &'a Ctx<'b>, diff: Value }
impl<'a,'b> Backend<'a,'b> {
    pub fn new(ctx: &'a Ctx<'b>) -> Result<Self> {
        Ok(Self { ctx, diff: base::global_value(ctx,"sympy.core.function","diff",Value::Builtin("diff"))? })
    }
}
impl derivative::ExplicitBackend for Backend<'_,'_> {
    fn valid_variable(&self, v: &Expr) -> bela_core::Result<bool> {
        attr::get(self.ctx,&Value::Expr(v.clone()),"_diff_wrt")
            .and_then(|v| self.ctx.host.truthy(&v)).map_err(crate::NativeError::into_core)
    }
    fn scalar_diff(&self, e: &Expr, v: &Expr) -> bela_core::Result<Expr> {
        let c=self.ctx;
        let args=vec![Value::Expr(e.clone()),Value::Expr(v.clone())];
        let result=if matches!(&self.diff,Value::Builtin("diff")) {
            call_table(c,"diff",args,vec![])
        } else { base::construct(c,&self.diff,args,vec![]) };
        result.and_then(|v|sym(c,&v)).map_err(crate::NativeError::into_core)
    }
    fn array_literal(&self, array: bela_tensor::array::Array) -> bela_core::Result<Expr> {
        if !self.ctx.host.exports_containers() {
            return bela_tensor::array::expr::pack_stored(self.ctx.core,array);
        }
        let shape=int_tuple(array.shape);
        let (name,data)=match array.storage {
            bela_tensor::array::Storage::Dense(v)=>("ImmutableDenseNDimArray",expressions(v)),
            bela_tensor::array::Storage::Sparse(v)=>("ImmutableSparseNDimArray",Value::Dict(v.into_iter().map(|(i,e)|(Value::int_u64(i as u64),Value::Expr(e))).collect())),
        };
        constructor(self.ctx,"sympy.tensor.array",name,vec![data,shape]).and_then(|v|sym(self.ctx,&v)).map_err(crate::NativeError::into_core)
    }
}
fn removed(r:(Expr,Vec<usize>))->Value { Value::Tuple(vec![Value::Expr(r.0),ints(r.1)]) }
fn nested(c:&Ctx<'_>, f:&Value, v:&Value)->Result<Value> {
    let tuple=c.host.basic_expr(v)?.is_some_and(|e|matches!(e.node(),bela_core::Node::Compound(bela_core::Compound::Tuple,_)));
    if tuple || matches!(v,Value::Tuple(_)|Value::List(_)) || instance(c,v,"builtins","tuple")? || instance(c,v,"builtins","list")? {
        let items=list(c,v)?.iter().map(|v|nested(c,f,v)).collect::<Result<Vec<_>>>()?;
        if tuple { Ok(Value::Expr(c.core.tuple(&exprs(c,&items)?)?)) } else { Ok(Value::Tuple(items)) }
    } else { base::construct(c,f,vec![v.clone()],vec![]) }
}
pub fn run(c:&Ctx<'_>,a:&Args)->Result<Value> {
    function(c,&text(c,&a.value(0))?,&a.varargs)
}
pub fn function(c:&Ctx<'_>,name:&str,a:&[Value])->Result<Value> {
    let cx=c.core;
    let e=||sym(c,&a[0]);
    let ex=|r:bela_core::Result<Expr>|r.map(Value::Expr).map_err(Into::into);
    match name {
        "_apply_recursively_over_nested_lists"=>nested(c,&a[0],&a[1]),
        "_array_tensor_product"=>ex(product::tensor_product(cx,exprs(c,a)?)),
        "_array_add"=>ex(ae::add::array_add(cx,exprs(c,a)?)),
        "_array2matrix"=>Ok(optional(to_matrix::array2matrix(&e()?)?)),
        "_remove_trivial_dims"=>if none(c,&a[0]){Ok(Value::Tuple(vec![Value::None,Value::List(vec![])]))}else{Ok(removed(to_matrix::trivial::remove_trivial_dims(&e()?)?))},
        "array_derive"=>ex(derivative::DerivativeEngine::new(&Backend::new(c)?).array_derive(&e()?,&sym(c,&a[1])?)),
        "matrix_derive"|"_matrix_derivative"=>{
            let b=Backend::new(c)?; let engine=derivative::DerivativeEngine::new(&b);
            Ok(optional(if name=="matrix_derive"{engine.matrix_derive(&e()?,&sym(c,&a[1])?)}else{engine.matrix_derivative(&e()?,&sym(c,&a[1])?)}?))
        },
        "_convert_indexed_to_array"=>{
            let (e,idx)=from_indexed::convert(&e()?)?;
            let idx=idx.into_iter().map(|i|match i{from_indexed::Index::One(e)=>Value::Expr(e),from_indexed::Index::Set(v)=>Value::FrozenSet(v.into_iter().map(Value::Expr).collect())}).collect();
            Ok(Value::Tuple(vec![Value::Expr(e),Value::Tuple(idx)]))
        },
        "_support_function_tp1_recognize"=>{
            let g=groups(c,&list(c,&a[0])?)?;let args=sequence(c,&a[1])?;
            ex(if g.is_empty(){to_matrix::a2m_tensor_product(cx,args)}else{to_matrix::recognize::support_function_tp1_recognize(&g,args)})
        },
        "_combine_removed"=>Ok(ints(to_matrix::trivial::combine_removed(&axes(c,&a[1])?,&axes(c,&a[2])?))),
        "_array_contraction_to_diagonal_multiple_identity"=>Ok(removed(to_matrix::recognize::contraction_to_diagonal_multiple_identity(&e()?)?)),
        "_remove_diagonalized_identity_matrices"=>Ok(removed(to_matrix::recognize::remove_diagonalized_identity_matrices(&e()?)?)),
        "_array_diag2contr_diagmatrix"=>ex(to_matrix::recognize::array_diag2contr_diagmatrix(&e()?)),
        "_a2m_mul"=>ex(to_matrix::a2m_mul(cx,exprs(c,a)?)),
        "_a2m_tensor_product"=>ex(to_matrix::a2m_tensor_product(cx,exprs(c,a)?)),
        "_a2m_add"=>ex(to_matrix::a2m_add(cx,exprs(c,a)?)),
        "_a2m_trace"=>ex(to_matrix::a2m_trace(cx,&e()?)),
        "_a2m_transpose"=>ex(to_matrix::a2m_transpose(&e()?)),
        "get_rank"=>Ok(Value::int(ae::get_rank(&e()?)?)),
        "_get_subrank"=>Ok(Value::int(ae::subrank(&e()?)?)),
        "_get_subranks"=>Ok(Value::List(ae::subranks(&e()?)?.into_iter().map(Value::int).collect())),
        "get_shape"=>Ok(ae::get_shape(&e()?)?.map(|s|Value::Tuple(s.into_iter().map(Value::Expr).collect())).unwrap_or(Value::None)),
        _=>Err(Error::Attribute(format!("no array expression function {name}")).into())
    }
}
