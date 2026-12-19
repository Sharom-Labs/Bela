//! ArrayDerivative constructor/evaluation policy, shared by both adapters.
use super::slim_te1_array_functions::Backend;
use super::slim_te1_protocol::*;
use crate::object::{attr, base, slot};
use crate::op::{pos, varkw};
use crate::{Ctx, Op, Result, Ty, Value};
use bela_core::{Expr, Node};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
use bela_tensor::{array as ar, array_expr::derivative::DerivativeEngine};

pub static NEW: Op = Op::function(
    "_slim_te1_array_derivative_new",
    "sympy_bela._runtime._slim_te1_array_derivative_new",
    &[
        pos("cls", Ty::Any),
        pos("expr", Ty::Any),
        pos("variables", Ty::Any),
        pos("evaluate", Ty::Truthy),
    ],
    Ty::Any,
    |c, a| {
        new(
            c,
            a.value(0),
            a.value(1),
            &list(c, &a.value(2))?,
            c.host.truthy(&a.value(3))?,
        )
    },
)
.borrow_objects();
pub static SHAPE: Op = Op::function(
    "_slim_te1_array_derivative_shape",
    "sympy_bela._runtime._slim_te1_array_derivative_shape",
    &[pos("obj", Ty::Any)],
    Ty::Any,
    |c, a| shape(c, &a.value(0)),
)
.borrow_objects();
pub static DOIT: Op = Op::function(
    "_slim_te1_array_derivative_doit",
    "sympy_bela._runtime._slim_te1_array_derivative_doit",
    &[pos("obj", Ty::Any), varkw("hints")],
    Ty::Any,
    |c, a| doit(c, a.value(0), a.varkw.clone()),
)
.borrow_objects();
pub static FORWARD: Op = Op::function(
    "_slim_te1_array_derivative_forward",
    "sympy_bela._runtime._slim_te1_array_derivative_forward",
    &[pos("expr", Ty::Any), pos("variables", Ty::Any)],
    Ty::Any,
    |c, a| {
        let r = forward(c, a.value(0), &list(c, &a.value(1))?)?;
        Ok(Value::Tuple(vec![
            Value::Bool(r.is_some()),
            r.unwrap_or(Value::None),
        ]))
    },
)
.borrow_objects();
crate::register_ops! {NEW,SHAPE,DOIT,FORWARD}
pub fn explicit(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    if owned_array(&v) {
        return Ok(true);
    }
    instance(c, v, "sympy.tensor.array", "NDimArray")
}
fn matrix(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    instance(c, v, "sympy.matrices.matrixbase", "MatrixBase")
}
fn symbolic(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(instance(c, v, "sympy.matrices.expressions", "MatrixExpr")? && !matrix(c, v)?)
}
fn scalar(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    if owned_array(v) || matrix_owner::get(&(v)).is_some() {
        return Ok(false);
    }
    match attr::get(c, v, "is_scalar") {
        Ok(value) => c.host.truthy(&value),
        Err(_) => Ok(true),
    }
}
fn frozen(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if matrix_owner::get(&(v)).is_some() {
        return Ok(Value::Expr(c.convert(v)?));
    }
    if attr::has(c, v, "as_immutable")? {
        attr::call(c, v, "as_immutable", vec![])
    } else {
        Ok(v.clone())
    }
}
fn array_like(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(instance(c, v, "builtins", "tuple")?
        || instance(c, v, "builtins", "list")?
        || instance(c, v, "sympy.core", "Tuple")?)
}
fn diff(
    c: &Ctx<'_>,
    expr: Value,
    variables: &[Value],
    hints: Vec<(String, Value)>,
) -> Result<Value> {
    let mut args = vec![expr];
    args.extend_from_slice(variables);
    call_table(c, "NDimArray.diff", args, hints)
}
fn derive(c: &Ctx<'_>, expr: Value, variable: Value) -> Result<Value> {
    call_table(c, "derive_by_array", vec![expr, variable], vec![])
}
pub fn forward(c: &Ctx<'_>, expr: Value, variables: &[Value]) -> Result<Option<Value>> {
    if variables.len() == 1 && explicit(c, &variables[0])? {
        return derive(c, expr, variables[0].clone()).map(Some);
    }
    if explicit(c, &expr)? {
        return diff(c, expr, variables, vec![]).map(Some);
    }
    // Keep the legacy Indexed sparse-array forwarding protocol.
    let indexed = attr::get(c, &expr, "is_Indexed")
        .ok()
        .and_then(|v| c.host.truthy(&v).ok())
        .unwrap_or(false);
    if indexed {
        let base = attr::get(c, &expr, "base")?;
        if explicit(c, &base)?
            && matches!(
                super::slim_te1_array_storage::read(c, &base)?.storage,
                ar::Storage::Sparse(_)
            )
        {
            let derived = diff(c, base, variables, vec![])?;
            let mut args = vec![derived];
            args.extend(list(c, &attr::get(c, &expr, "indices")?)?);
            return constructor(c, "sympy.tensor.indexed", "Indexed", args).map(Some);
        }
    }
    Ok(None)
}
pub fn new(
    c: &Ctx<'_>,
    cls: Value,
    expr: Value,
    variables: &[Value],
    evaluate: bool,
) -> Result<Value> {
    let default = base::global_value(
        c,
        "sympy.tensor.array.array_derivatives",
        "ArrayDerivative",
        Value::Class("ArrayDerivative".into()),
    )?;
    if c.host.same_object(&cls, &default) && explicit(c, &expr)? {
        return diff(
            c,
            expr,
            variables,
            vec![("evaluate".into(), Value::Bool(evaluate))],
        );
    }
    let mut frozen_vars = vec![];
    for v in variables {
        let value = if array_like(c, v)?
            && slot::len(c, v)? > 0
            && array_like(c, &slot::get_item(c, v, &Value::int(0))?)?
        {
            let first = slot::get_item(c, v, &Value::int(0))?;
            let array = constructor(c, "sympy.tensor.array", "Array", vec![first])?;
            let count = if slot::len(c, v)? == 1 {
                Value::int(1)
            } else {
                slot::get_item(c, v, &Value::int(1))?
            };
            Value::Tuple(vec![frozen(c, &array)?, count])
        } else if array_like(c, v)? {
            Value::Tuple(
                list(c, v)?
                    .iter()
                    .map(|v| frozen(c, v))
                    .collect::<Result<Vec<_>>>()?,
            )
        } else {
            frozen(c, v)?
        };
        frozen_vars.push(value);
    }
    let vc = crate::derivative_policy::variable_counts(c, &frozen_vars)?;
    let expr = frozen(c, &expr)?;
    if vc.is_empty() {
        return Ok(expr);
    }
    if !c.host.exports_containers()
        && matches!(&cls,Value::Class(name) if name.as_ref()=="ArrayDerivative")
    {
        let held = ar::deferred::new(c.core, c.sympify_expr(&expr)?, &vc)?;
        return if evaluate {
            crate::ops::arrays::evaluate_deferred(c, &held, vec![])
        } else {
            Ok(Value::Expr(held))
        };
    }
    let mut args = vec![cls, expr];
    for (v, n) in vc {
        args.push(Value::Expr(c.core.tuple(&[v, n])?));
    }
    let out = base::call_on_class(
        c,
        base::Base::Named("sympy.core", "Basic"),
        "__new__",
        args,
        vec![],
    )?;
    if evaluate {
        evaluate_object(c, out, vec![], false)
    } else {
        Ok(out)
    }
}
fn count(c: &Ctx<'_>, v: &Value) -> Result<usize> {
    use num_traits::ToPrimitive;
    c.host.index_integer(v)?.to_big().to_usize().ok_or_else(|| {
        bela_core::Error::Overflow("can't convert negative int to unsigned".into()).into()
    })
}
fn shape(c: &Ctx<'_>, obj: &Value) -> Result<Value> {
    let e = c.convert(obj)?;
    if ar::deferred::is_native(&e) {
        return crate::ops::arrays::deferred_shape(c, &e);
    }
    let args = list(c, &attr::get(c, obj, "args")?)?;
    let mut out = vec![];
    for pair in &args[1..] {
        let v = slot::get_item(c, pair, &Value::int(0))?;
        if let Ok(s) = attr::get(c, &v, "shape") {
            let n = count(c, &slot::get_item(c, pair, &Value::int(1))?)?;
            let values = list(c, &s)?;
            for _ in 0..n {
                out.extend(values.clone());
            }
        }
    }
    if let Ok(s) = attr::get(c, &args[0], "shape") {
        out.extend(list(c, &s)?);
    }
    Ok(Value::Tuple(out))
}
fn detached_derivative(c: &Ctx<'_>, e: &Expr, v: &Expr, once: bool) -> Result<Option<Expr>> {
    let mut result = None;
    c.host.detach(&mut || {
        result = Some(if once {
            e.context().derivative_once(e, v)
        } else {
            e.context()
                .derivative(e, &[(v.clone(), e.context().one())], true)
                .map(Some)
        });
    });
    Ok(result.expect("synchronous derivative")?)
}
fn matrix_derivative(c: &Ctx<'_>, expr: &Value, v: &Value) -> Result<Option<Value>> {
    Ok(DerivativeEngine::new(&Backend::new(c)?)
        .matrix_derivative(&sym(c, expr)?, &sym(c, v)?)?
        .map(Value::Expr))
}
fn symbolic_once(c: &Ctx<'_>, expr: &Value, v: &Value) -> Result<Option<Value>> {
    let has = || c.host.truthy(&attr::call(c, expr, "has", vec![v.clone()])?);
    if scalar(c, expr)? {
        if symbolic(c, v)? {
            if has()? {
                return matrix_derivative(c, expr, v);
            }
            return constructor(
                c,
                "sympy.matrices.expressions",
                "ZeroMatrix",
                list(c, &attr::get(c, v, "shape")?)?,
            )
            .map(Some);
        }
        if scalar(c, v)? {
            return Ok(
                detached_derivative(c, &c.sympify_expr(expr)?, &c.sympify_expr(v)?, false)?
                    .map(Value::Expr),
            );
        }
        return Ok(None);
    }
    if scalar(c, v)? {
        let e = c.sympify_expr(expr)?;
        let variable = c.sympify_expr(v)?;
        let mut result = detached_derivative(c, &e, &variable, true)?;
        if matches!(e.node(), Node::Opaque(..)) && result.as_ref().is_some_and(Expr::is_zero) {
            let shape = attr::get(c, expr, "shape")?;
            let rows = c.sympify_expr(&slot::get_item(c, &shape, &Value::int(0))?)?;
            let cols = c.sympify_expr(&slot::get_item(c, &shape, &Value::int(1))?)?;
            result = Some(bela_matrices::expressions::special::zero(
                &e.context(),
                &rows,
                &cols,
            )?);
        }
        return Ok(result.map(Value::Expr));
    }
    let result = DerivativeEngine::new(&Backend::new(c)?)
        .mixed_matrix_derivative(&c.sympify_expr(expr)?, &c.sympify_expr(v)?)?;
    if let Some(e) = result {
        return Ok(Some(Value::Expr(e)));
    }
    if symbolic(c, expr)? && symbolic(c, v)? && has()? {
        return matrix_derivative(c, expr, v);
    }
    Ok(None)
}
fn doit(c: &Ctx<'_>, obj: Value, hints: Vec<(String, Value)>) -> Result<Value> {
    let e = c.convert(&obj)?;
    if ar::deferred::is_native(&e) {
        return crate::ops::arrays::evaluate_deferred(c, &e, hints);
    }
    let deep = keyword(&hints, "deep")
        .map(|v| c.host.truthy(&v))
        .transpose()?
        .unwrap_or(true);
    evaluate_object(c, obj, hints, deep)
}
fn evaluate_object(
    c: &Ctx<'_>,
    obj: Value,
    hints: Vec<(String, Value)>,
    deep: bool,
) -> Result<Value> {
    let args = list(c, &attr::get(c, &obj, "args")?)?;
    let mut expr = args[0].clone();
    if deep {
        expr = attr::call_kw(c, &expr, "doit", vec![], hints.clone())?;
    }
    let pairs = &args[1..];
    let mut is_symbolic = symbolic(c, &expr)?;
    for pair in pairs {
        is_symbolic |= symbolic(c, &slot::get_item(c, pair, &Value::int(0))?)?;
    }
    if is_symbolic {
        for (i, pair) in pairs.iter().enumerate() {
            let v = slot::get_item(c, pair, &Value::int(0))?;
            let n = count(c, &slot::get_item(c, pair, &Value::int(1))?).ok();
            let mut result = Some(expr.clone());
            for _ in 0..n.unwrap_or(0) {
                result = match result {
                    Some(e) => symbolic_once(c, &e, &v)?,
                    None => None,
                };
            }
            match (n, result) {
                (Some(_), Some(e)) => expr = e,
                _ => return new(c, base::type_of(c, &obj)?, expr, &pairs[i..], false),
            }
        }
        return Ok(expr);
    }
    let mut is_matrix = matrix(c, &expr)?;
    for pair in pairs {
        let v = slot::get_item(c, pair, &Value::int(0))?;
        let n = count(c, &slot::get_item(c, pair, &Value::int(1))?)?;
        if symbolic(c, &v)? {
            return Ok(obj);
        }
        is_matrix |= matrix(c, &v)?;
        for _ in 0..n {
            let e = c.sympify_expr(&expr)?;
            if bela_matrices::expressions::is_explicit(&e) && scalar(c, &v)? {
                expr = Value::Expr(
                    detached_derivative(c, &e, &c.sympify_expr(&v)?, false)?
                        .expect("evaluated derivative"),
                );
            } else {
                expr = derive(c, expr, v.clone())?;
            }
        }
    }
    if is_matrix && attr::has(c, &expr, "_array_storage")? {
        if super::slim_te1_array_storage::read(c, &expr)?.shape.len() == 2 {
            let a = super::slim_te1_array_storage::read(c, &expr)?;
            return constructor(
                c,
                "sympy.matrices",
                "ImmutableMatrix",
                vec![
                    Value::int_u64(a.shape[0] as u64),
                    Value::int_u64(a.shape[1] as u64),
                    expressions(ar::creation::dense(c.core, &a)?),
                ],
            );
        }
    }
    Ok(expr)
}
