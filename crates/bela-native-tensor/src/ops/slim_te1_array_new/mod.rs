//! Symbolic-array constructor argument policy, shared by both adapters.
use super::slim_te1_protocol::*;
use crate::context::readers::{type_error, value_error};
use crate::object::{attr, base, slot};
use crate::op::{pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use ae::{ArrClass, contraction, diagonal, elements, permute, product};
use bela_core::{Error, Expr};
use bela_tensor::array_expr as ae;

pub static NEW: Op = Op::function(
    "_slim_te1_arrexpr_new",
    "sympy_bela._runtime._slim_te1_arrexpr_new",
    &[
        pos("name", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    new,
)
.borrow_objects();
pub static PRODUCT: Op = Op::function(
    "_slim_te1_tensor_product_new",
    "sympy_bela._runtime._slim_te1_tensor_product_new",
    &[pos("args", Ty::Any), pos("evaluate", Ty::Any)],
    Ty::Any,
    |c, a| tensor_product(c, &list(c, &a.value(0))?, c.host.truthy(&a.value(1))?),
)
.borrow_objects();
pub static GETITEM: Op = Op::function(
    "_slim_te1_tensor_product_getitem",
    "sympy_bela._runtime._slim_te1_tensor_product_getitem",
    &[pos("obj", Ty::Any), pos("index", Ty::Any)],
    Ty::Any,
    product_getitem,
)
.borrow_objects();
crate::register_ops! {NEW,PRODUCT,GETITEM}
fn shape_arg(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    if c.string_value(v).is_some() || c.host.iterator(v).is_err() {
        return Ok(vec![sym(c, v)?]);
    }
    sequence(c, v)
}
fn symbol(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if let Some(s) = c.string_value(v) {
        Ok(c.core.symbol(&s))
    } else {
        sym(c, v)
    }
}
fn permutation_args(
    c: &Ctx<'_>,
    e: &Expr,
    p: Option<Value>,
    old: Option<Value>,
    new: Option<Value>,
) -> Result<Vec<usize>> {
    match p {
        None => {
            let (Some(old), Some(new)) = (old, new) else {
                return Err(value_error("Permutation not defined"));
            };
            let keys = |v: &Value| {
                list(c, v)?
                    .iter()
                    .map(|v| c.host.repr(v))
                    .collect::<Result<Vec<_>>>()
            };
            Ok(permute::from_index_orders(
                &keys(&old)?,
                &keys(&new)?,
                ae::get_rank(e)?,
            )?)
        }
        Some(p) => {
            if new.is_some() {
                return Err(value_error(
                    "index_order_new cannot be defined with permutation",
                ));
            }
            if old.is_some() {
                return Err(value_error(
                    "index_order_old cannot be defined with permutation",
                ));
            }
            permutation(c, &p)
        }
    }
}
fn new(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let name = text(c, &args.value(0))?;
    let class = ArrClass::from_name(&name)
        .ok_or_else(|| type_error(format!("no array expression class {name}")))?;
    let a = &args.varargs;
    let kw = &args.varkw;
    let cx = c.core;
    let canon = flag(c, kw, "canonicalize")?;
    let need = |n| {
        if a.len() < n {
            Err(type_error(format!(
                "{name}.__new__() missing required positional arguments"
            )))
        } else {
            Ok(())
        }
    };
    let present = |key| keyword(kw, key).filter(|v| !none(c, &v));
    let e = match class {
        ArrClass::ArraySymbol => {
            need(2)?;
            let s = if let Some(s) = c.string_value(&a[0]) {
                cx.symbol(&s)
            } else {
                c.convert(&a[0])?
            };
            elements::array_symbol(cx, &s, shape_arg(c, &a[1])?)
        }
        ArrClass::ArrayElement => {
            need(2)?;
            let idx = if c.host.iterator(&a[1]).is_ok() && c.string_value(&a[1]).is_none() {
                sequence(c, &a[1])?
            } else {
                vec![sym(c, &a[1])?]
            };
            elements::array_element(cx, &symbol(c, &a[0])?, idx)
        }
        ArrClass::ZeroArray => elements::zero_array(cx, exprs(c, a)?),
        ArrClass::OneArray => elements::one_array(cx, exprs(c, a)?),
        ArrClass::ArrayTensorProduct => product::new(cx, exprs(c, a)?, canon),
        ArrClass::ArraySum => {
            need(1)?;
            cx.limits_new(ae::sum_head(), &sym(c, &a[0])?, &exprs(c, &a[1..])?, 1)
        }
        ArrClass::ArrayAdd => ae::add::new(cx, exprs(c, a)?, canon),
        ArrClass::PermuteDims => {
            need(1)?;
            let e = sym(c, &a[0])?;
            let p = a
                .get(1)
                .filter(|v| !none(c, &v))
                .cloned()
                .or_else(|| present("permutation"));
            permute::new(
                cx,
                &e,
                &permutation_args(
                    c,
                    &e,
                    p,
                    present("index_order_old"),
                    present("index_order_new"),
                )?,
                canon,
            )
        }
        ArrClass::ArrayDiagonal => {
            need(1)?;
            diagonal::new(
                cx,
                &sym(c, &a[0])?,
                groups(c, &a[1..])?,
                canon,
                flag(c, kw, "allow_trivial_diags")?,
            )
        }
        ArrClass::ArrayContraction => {
            need(1)?;
            contraction::new(cx, &sym(c, &a[0])?, groups(c, &a[1..])?, canon)
        }
        ArrClass::ArrayElementwiseApplyFunc => {
            need(2)?;
            elements::apply_func(cx, &sym(c, &a[0])?, &sym(c, &a[1])?)
        }
        ArrClass::Reshape => {
            need(2)?;
            elements::reshape(cx, &sym(c, &a[0])?, shape_arg(c, &a[1])?)
        }
        ArrClass::TensorProduct => return tensor_product(c, a, true),
    }?;
    Ok(Value::Expr(e))
}
pub fn tensor_product(c: &Ctx<'_>, a: &[Value], evaluate: bool) -> Result<Value> {
    let a = a.iter().map(|v| c.sympify(v)).collect::<Result<Vec<_>>>()?;
    if !evaluate {
        return Ok(Value::Expr(ae::raw(
            c.core,
            ArrClass::TensorProduct,
            exprs(c, &a)?,
        )));
    }
    let mut arrays = vec![];
    let mut other = vec![];
    let mut scalar = Value::Expr(c.core.one());
    for a in &a {
        if instance(c, a, "collections.abc", "Iterable")?
            || instance(c, a, "sympy.matrices.matrixbase", "MatrixBase")?
            || instance(c, a, "sympy.tensor.array", "NDimArray")?
        {
            arrays.push(constructor(
                c,
                "sympy.tensor.array",
                "Array",
                vec![a.clone()],
            )?);
        } else if c
            .host
            .basic_expr(a)?
            .is_some_and(|e| bela_matrices::expressions::is_matrix(&e))
        {
            other.push(sym(c, a)?);
        } else {
            scalar = c.host.mul(c.core, &scalar, a)?;
        }
    }
    let product = base::call_global(
        c,
        "sympy.tensor.array.arrayop",
        "tensorproduct",
        arrays,
        vec![],
        |c, args| call_table(c, "tensorproduct", args, vec![]),
    )?;
    let coefficient = if owned_array(&product) {
        call_table(
            c,
            "_slim_te1_array_arithmetic",
            vec![product, scalar, Value::str("rmul")],
            vec![],
        )?
    } else {
        c.host.mul(c.core, &scalar, &product)?
    };
    if other.is_empty() {
        return Ok(coefficient);
    }
    Ok(Value::Expr(ae::explicit::tensor_product_items(
        c.core,
        sym(c, &coefficient)?,
        other,
    )))
}
fn product_getitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = sym(c, &a.value(0))?;
    let it = c.host.iterator(&a.value(1))?;
    let mut factors = vec![];
    for arg in e.args() {
        let n = match ae::shape::shape_attr(arg)? {
            Some(Some(s)) => s.len(),
            _ => 0,
        };
        let mut idx = vec![];
        for _ in 0..n {
            idx.push(
                c.host
                    .next_object(&it)?
                    .ok_or_else(|| Error::Runtime("generator raised StopIteration".into()))?,
            );
        }
        factors.push(slot::get_item(
            c,
            &Value::Expr(arg.clone()),
            &Value::Tuple(idx),
        )?);
    }
    let mul = base::global_value(c, "sympy.core.mul", "Mul", Value::Class("Mul".into()))?;
    attr::call(c, &mul, "fromiter", vec![Value::List(factors)])
}
