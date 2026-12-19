//! Shared abstract-tensor method shapes over the existing tensor engine.
use crate::context::readers::list;
use crate::op::{pos, varargs};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::{Error, Expr};
use bela_tensor::tens as tn;
use bela_tensor::tens::canon;
use bela_tensor::tens::head;
use bela_tensor::tens::index;
use bela_tensor::tens::symmetry;
use bela_tensor::tens::tensor;

fn unary(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.sympify_expr(&a.value(0))?;
    let name = a.op.name.rsplit('.').next().unwrap();
    Ok(match name {
        "canon_bp" => Value::Expr(canon::canon_bp(&e)?),
        "split" => Value::List(canon::split_any(&e)?.into_iter().map(Value::Expr).collect()),
        _ => unreachable!(),
    })
}
macro_rules! unary_shapes {($($id:ident,$owner:literal,$method:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".",$method),concat!("sympy.tensor.tensor.",$owner,".",$method),$owner,&[pos("self",Ty::Any)],Ty::Any,unary);
 )*};}
unary_shapes! {
 TENSOR_CANON,"Tensor","canon_bp";
 MUL_CANON,"TensMul","canon_bp";
 ADD_CANON,"TensAdd","canon_bp";
 MUL_SPLIT,"TensMul","split";
}
fn contraction(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.op.name.ends_with("contract_delta")
        && a.op.receiver != Some("TensAdd")
        && c.host.overrides(&a.value(0), "contract_metric")
    {
        return c.host.call_method_preserving(
            &a.value(0),
            "contract_metric",
            vec![a.value(1)],
            vec![],
        );
    }
    let e = c.sympify_expr(&a.value(0))?;
    let g = c.sympify_expr(&a.value(1))?;
    Ok(Value::Expr(if a.op.name.ends_with("contract_metric") {
        canon::contract_metric(&e, &g)?
    } else {
        canon::contract_delta(&e, &g)?
    }))
}
macro_rules! contractions{($($id:ident,$owner:literal,$method:literal,$arg:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".",$method),concat!("sympy.tensor.tensor.",$owner,".",$method),$owner,&[pos("self",Ty::Any),pos($arg,Ty::Any)],Ty::Any,contraction).borrow_objects();
 )*};}
contractions! {
 TENSOR_METRIC,"Tensor","contract_metric","g";
 MUL_METRIC,"TensMul","contract_metric","g";
 ADD_METRIC,"TensAdd","contract_metric","g";
 TENSOR_DELTA,"Tensor","contract_delta","metric";
 MUL_DELTA,"TensMul","contract_delta","delta";
 ADD_DELTA,"TensAdd","contract_delta","delta";
}
fn substitute(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut pairs = vec![];
    for v in &a.varargs {
        if !c.host.iterable(v)? {
            return Err(Error::Type(format!(
                "cannot unpack non-iterable {} object",
                c.host.type_name(v)
            ))
            .into());
        }
        let vs = list(c, v)?;
        if vs.len() < 2 {
            return Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected 2, got {})",
                vs.len()
            ))
            .into());
        }
        if vs.len() > 2 {
            return Err(Error::InvalidArgument(if c.host.cpython_minor() >= 14 {
                format!("too many values to unpack (expected 2, got {})", vs.len())
            } else {
                "too many values to unpack (expected 2)".into()
            })
            .into());
        }
        pairs.push((c.sympify_expr(&vs[0])?, c.sympify_expr(&vs[1])?));
    }
    Ok(Value::Expr(canon::substitute_indices(
        &c.sympify_expr(&a.value(0))?,
        &pairs,
    )?))
}
macro_rules! substitutions{($($id:ident,$owner:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".substitute_indices"),concat!("sympy.tensor.tensor.",$owner,".substitute_indices"),$owner,&[pos("self",Ty::Any),varargs("index_tuples",Ty::Any)],Ty::Any,substitute);
 )*};}
substitutions! {TENSOR_SUBS,"Tensor";MUL_SUBS,"TensMul";ADD_SUBS,"TensAdd";}
fn symmetry_rank(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let rank = c.index(&a.value(1), "rank")?;
    Ok(Value::Expr(if a.op.name.ends_with("fully_symmetric") {
        symmetry::fully_symmetric(c.core, rank)?
    } else {
        symmetry::no_symmetry(c.core, rank)?
    }))
}
macro_rules! rank_shapes{($($id:ident,$name:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!("TensorSymmetry.",$name),concat!("sympy.tensor.tensor.TensorSymmetry.",$name),"TensorSymmetry",&[pos("cls",Ty::Any),pos("rank",Ty::Any)],Ty::Any,symmetry_rank).classmethod();
 )*};}
rank_shapes! {FULLY_SYMMETRIC,"fully_symmetric";NO_SYMMETRY,"no_symmetry";}
pub static RIEMANN: Op = Op::method(
    "TensorSymmetry.riemann",
    "sympy.tensor.tensor.TensorSymmetry.riemann",
    "TensorSymmetry",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |c, _| Ok(Value::Expr(symmetry::riemann(c.core)?)),
)
.classmethod();
pub static DIRECT_PRODUCT: Op = Op::method(
    "TensorSymmetry.direct_product",
    "sympy.tensor.tensor.TensorSymmetry.direct_product",
    "TensorSymmetry",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let ranks = a
            .varargs
            .iter()
            .map(|v| c.index(v, "rank"))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(symmetry::direct_product(c.core, &ranks)?))
    },
)
.classmethod();

/// Typed constructor codec for standalone fixtures. It invokes genuine checked
/// engine constructors; it does not parse undefined heads as tensor objects.
pub static NEW: Op = Op::function(
    "sympy_bela._tensor.new",
    "sympy_bela._tensor.new",
    &[pos("class_name", Ty::Str), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "class_name")?;
        let arg = |i: usize| -> Result<Expr> {
            a.varargs
                .get(i)
                .ok_or_else(|| Error::Type(format!("{name}: missing field {i}")).into())
                .and_then(|v| c.sympify_expr(v))
        };
        let seq = |i: usize| -> Result<Vec<Expr>> {
            list(
                c,
                a.varargs
                    .get(i)
                    .ok_or_else(|| Error::Type(format!("{name}: missing field {i}")))?,
            )?
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect()
        };
        let out = match name.as_str() {
            "TensorIndexType" => index::index_type(
                c.core,
                &arg(0)?,
                a.varargs.get(1).map(|v| c.sympify_expr(v)).transpose()?,
                a.varargs.get(2).map(|v| c.sympify_expr(v)).transpose()?,
                a.varargs.get(3).map(|v| c.sympify_expr(v)).transpose()?,
                a.varargs
                    .get(4)
                    .map(|v| c.sympify_expr(v))
                    .transpose()?
                    .unwrap_or_else(|| c.core.one()),
                a.varargs
                    .get(5)
                    .map(|v| c.sympify_expr(v))
                    .transpose()?
                    .unwrap_or_else(|| c.core.symbol("metric")),
            )?,
            "TensorIndex" => index::tensor_index(
                c.core,
                index::IndexName::Name(arg(0)?),
                &arg(1)?,
                a.varargs
                    .get(2)
                    .map(|v| c.truthy(v))
                    .transpose()?
                    .unwrap_or(true),
                None,
            )?,
            "TensorHead" => head::head(
                c.core,
                &arg(0)?,
                seq(1)?,
                a.varargs
                    .get(2)
                    .filter(|v| !v.is_none())
                    .map(|v| c.sympify_expr(v))
                    .transpose()?,
                &a.varargs
                    .get(3)
                    .map(|v| c.sympify_expr(v))
                    .transpose()?
                    .unwrap_or_else(|| c.core.zero()),
            )?,
            "PartialDerivative" => tn::partial::new(
                c.core,
                &arg(0)?,
                a.varargs[1..]
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            )?,
            "TensorElement" | "WildTensorIndex" => {
                let mut values = vec![Value::str(&name)];
                values.extend(a.varargs.clone());
                let operation = &super::slim_te1_tens_new::NEW;
                let bound = crate::bind::<&str>(operation, values, vec![])?;
                c.sympify_expr(&operation.run(c, &bound)?)?
            }
            "Tensor" => tensor::tensor(c.core, &arg(0)?, seq(1)?)?,
            "TensMul" => tn::mul::new(
                c.core,
                a.varargs
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            )?,
            "TensAdd" => tn::add::new(
                c.core,
                a.varargs
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            )?,
            _ => super::array_expr5::construct(c, &name, &a.varargs)?,
        };
        Ok(Value::Expr(out))
    },
);
