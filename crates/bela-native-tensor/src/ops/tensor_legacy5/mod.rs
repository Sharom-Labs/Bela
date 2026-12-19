//! Deprecated tensor symmetry/head-view operations, over existing kernels.
use crate::context::readers::list;
use crate::op::{Lit, opt, pos, varargs};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::{Error, Expr};
use bela_tensor::array_expr::perm;
use bela_tensor::tens::head;
use bela_tensor::tens::index;
use bela_tensor::tens::symmetry;
fn symmetry_args(c: &Ctx<'_>, args: &[Value]) -> Result<Expr> {
    if args.len() == 2 {
        let generators = list(c, &args[1])?;
        let first = generators
            .first()
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        if matches!(first,Value::Expr(e) if perm::af_of(e).is_ok()) {
            let bases = list(c, &args[0])?
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            let gens = generators
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(symmetry::symmetry_from(
                c.core,
                &c.core.tuple(&bases)?,
                &c.core.tuple(&gens)?,
            ));
        }
    }
    let shapes = args
        .iter()
        .map(|v| {
            list(c, v)?
                .iter()
                .map(|v| c.index(v, "rank"))
                .collect::<Result<Vec<_>>>()
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(symmetry::tensorsymmetry(c.core, &shapes)?)
}
pub static SYMMETRY: Op = Op::function(
    "tensorsymmetry",
    "sympy.tensor.tensor.tensorsymmetry",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        c.host.deprecation_warning("\n    The tensorsymmetry() function is deprecated. Use the TensorSymmetry\n    constructor instead.\n    ","1.5","deprecated-tensorsymmetry",2)?;
        Ok(Value::Expr(symmetry_args(c, &a.varargs)?))
    },
);
pub static HEAD: Op = Op::function(
    "tensorhead",
    "sympy.tensor.tensor.tensorhead",
    &[
        pos("name", Ty::Any),
        pos("typ", Ty::Any),
        opt("sym", Ty::Any, Lit::None),
        opt("comm", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    |c, a| {
        c.host.deprecation_warning(
            "\n    The tensorhead() function is deprecated. Use tensor_heads() instead.\n    ",
            "1.5",
            "deprecated-tensorhead",
            2,
        )?;
        let typ = a.value(1);
        let shapes = if a.value(2).is_none() {
            let n = c.host.sequence_len(&typ)?;
            (0..n).map(|_| Value::List(vec![Value::int(1)])).collect()
        } else {
            list(c, &a.value(2))?
        };
        let sym = symmetry_args(c, &shapes)?;
        let raw = a.value(0);
        let name = match &raw {
            Value::Str(s) => c.core.symbol(s),
            _ => match c.host.str_arg(&raw) {
                Some(s) => c.core.symbol(&s),
                None => match &raw {
                    Value::Expr(e) => e.clone(),
                    _ => c
                        .host
                        .basic_expr(&raw)?
                        .ok_or_else(|| Error::InvalidArgument("invalid name".into()))?,
                },
            },
        };
        if !matches!(name.node(), bela_core::Node::Symbol(_)) {
            return Err(Error::InvalidArgument("invalid name".into()).into());
        }
        let types = list(c, &typ)?
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        let comm = c.sympify_expr(&a.value(3))?;
        let result = head::head(c.core, &name, types, Some(sym), &comm).map_err(|e| match e {
            Error::InvalidArgument(s) if s == "AssertionError" => Error::Assertion(String::new()),
            e => e,
        })?;
        Ok(Value::Expr(result))
    },
);
fn view(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let method = "get_kronecker_delta";
    let attr = "delta";
    c.host.deprecation_warning(&format!("\n        The TensorIndexType.{method}() method is deprecated. Use\n        the TensorIndexType.{attr} attribute instead.\n        "),"1.5","deprecated-tensorindextype-methods",2)?;
    let e = c.sympify_expr(&a.value(0))?;
    Ok(Value::Expr(index::delta(&e)?))
}
macro_rules! views{($($id:ident,$name:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!("TensorIndexType.",$name),concat!("sympy.tensor.tensor.TensorIndexType.",$name),"TensorIndexType",&[pos("self",Ty::Any)],Ty::Any,view);
 )*};}
views! {DELTA,"get_kronecker_delta";}
