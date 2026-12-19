//! Jacobian matrix protocols over the frozen kernel's forward-CSE math.
use super::slim_ca1_support::*;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_codegen::cse_diff::ForwardJacobian;
use bela_codegen::prelude::CseDiffContext as _;
#[allow(unused_imports)]
use bela_codegen::prelude::*;
use bela_core::{Error, Expr};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

fn pairs(c: &Ctx<'_>, v: &Value) -> Result<Vec<(Expr, Expr)>> {
    let iterator = c.host.iterator(v)?;
    let mut out = vec![];
    while let Some(p) = c.host.next_item(&iterator)? {
        out.push((require(c, &item(c, &p, 0)?)?, require(c, &item(c, &p, 1)?)?));
    }
    Ok(out)
}
fn replacements(xs: Vec<(Expr, Expr)>) -> Value {
    Value::List(
        xs.into_iter()
            .map(|(s, e)| Value::Tuple(vec![Value::Expr(s), Value::Expr(e)]))
            .collect(),
    )
}
fn matrix(c: &Ctx<'_>, cls: &Value, rows: Vec<Vec<Expr>>, cols: usize) -> Result<Value> {
    let n = rows.len();
    if !c.host.exports_containers() {
        return Ok(matrix_owner::values::from_arc(std::sync::Arc::new((
            bela_core::matrix_data::Matrix::new(n, cols, rows.into_iter().flatten().collect()),
            crate::MatrixClass::ImmutableDense,
        ))));
    }
    let entries = list(c, rows.into_iter().flatten().map(Value::Expr).collect())?;
    call(
        c,
        cls,
        vec![
            Value::int_u64(n as u64),
            Value::int_u64(cols as u64),
            entries,
        ],
    )
}
fn is_vector(c: &Ctx<'_>, m: &Value) -> Result<bool> {
    let shape = get(c, m, "shape")?;
    let shape = c.host.tuple_items(&shape)?;
    if shape.len() != 2 {
        return Err(Error::InvalidArgument(format!(
            "expected tuple of length 2, but got tuple of length {}",
            shape.len()
        ))
        .into());
    }
    let (r, cols) = (
        unsigned(c, &shape[0], "rows")?,
        unsigned(c, &shape[1], "cols")?,
    );
    Ok(r == 1 || cols == 1)
}
fn remove(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let reps = pairs(c, &a.value(0))?;
    let given = items(c, &a.value(1))?;
    let reduced = given
        .iter()
        .map(|v| exprs(c, v))
        .collect::<Result<Vec<_>>>()?;
    let (reps, reduced) = c.detached(|| c.core.remove_cse_from_derivative(&reps, &reduced))?;
    let mut out = vec![];
    for (red, exprs) in given.iter().zip(reduced) {
        if !c.host.exports_containers() {
            let (rows, cols) = c.host.matrix_dimensions(red)?;
            out.push(matrix_owner::values::from_arc(std::sync::Arc::new((
                bela_core::matrix_data::Matrix::new(rows, cols, exprs),
                crate::MatrixClass::ImmutableDense,
            ))));
        } else {
            let cls = c.host.class_of(red)?;
            let items = list(c, exprs.into_iter().map(Value::Expr).collect())?;
            out.push(call(c, &cls, vec![items])?);
        }
    }
    Ok(Value::Tuple(vec![replacements(reps), Value::List(out)]))
}
fn forward(
    c: &Ctx<'_>,
    replacements: &Value,
    reduced: &Value,
    wrt: &Value,
) -> Result<(ForwardJacobian, Value, usize)> {
    let matrix_base = module(c, "sympy.matrices", "MatrixBase")?;
    let r0 = item(c, reduced, 0)?;
    if !c.host.instance_of(&r0, &matrix_base)? {
        return Err(Error::Type("``expr`` must be of matrix type".into()).into());
    }
    if !is_vector(c, &r0)? {
        return Err(Error::Type("``expr`` must be a row or a column matrix".into()).into());
    }
    if !c.host.iterable(wrt)? {
        return Err(Error::Type("``wrt`` must be an iterable of variables".into()).into());
    }
    let wrt = if c.host.instance_of(wrt, &matrix_base)? {
        wrt.clone()
    } else if !c.host.exports_containers() {
        let entries = exprs(c, wrt)?;
        matrix_owner::values::from_arc(std::sync::Arc::new((
            bela_core::matrix_data::Matrix::new(entries.len(), 1, entries),
            crate::MatrixClass::ImmutableDense,
        )))
    } else {
        call(
            c,
            &module(c, "sympy.matrices", "Matrix")?,
            vec![wrt.clone()],
        )?
    };
    if !is_vector(c, &wrt)? {
        return Err(Error::Type("``wrt`` must be a row or a column matrix".into()).into());
    }
    let reps = pairs(c, replacements)?;
    let (red, w) = (exprs(c, &r0)?, exprs(c, &wrt)?);
    let f = c.detached(|| c.core.forward_jacobian_cse(&reps, &red, &w))?;
    Ok((f, c.host.class_of(&r0)?, w.len()))
}
fn output(c: &Ctx<'_>, f: ForwardJacobian, cls: &Value, cols: usize) -> Result<Value> {
    let jacobian = list(c, vec![matrix(c, cls, f.jacobian, cols)?])?;
    let fs = list(c, vec![])?;
    for s in f.precomputed_fs {
        let members = list(c, s.into_iter().map(Value::Expr).collect())?;
        let set = call(c, &module(c, "builtins", "set")?, vec![members])?;
        method(c, &fs, "append", vec![set])?;
    }
    Ok(Value::Tuple(vec![
        replacements(f.replacements),
        jacobian,
        fs,
    ]))
}
fn forward_cse(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, cls, cols) = forward(c, &a.value(0), &a.value(1), &a.value(2))?;
    output(c, f, &cls, cols)
}
fn cse(c: &Ctx<'_>, expr: &Value) -> Result<(Value, Value)> {
    // CSE consumes a mathematical snapshot, not mutable matrix storage.
    let input = if !c.host.exports_containers()
        && matches!(expr, Value::Shared(owner) if owner.typed::<bela_core::matrix_data::MatrixStorage>().is_some())
    {
        Value::Expr(c.convert(expr)?)
    } else {
        expr.clone()
    };
    let result = call(c, &module(c, "sympy", "cse")?, vec![input])?;
    Ok((item(c, &result, 0)?, item(c, &result, 1)?))
}
fn norm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (reps, red) = cse(c, &a.value(0))?;
    let (f, cls, cols) = forward(c, &reps, &red, &a.value(1))?;
    output(c, f, &cls, cols)
}
fn jacobian(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (reps, red) = cse(c, &a.value(0))?;
    let (f, cls, cols) = forward(c, &reps, &red, &a.value(1))?;
    let rows = c.detached(|| c.core.forward_jacobian_substitute(&f))?;
    matrix(c, &cls, rows, cols)
}
pub static REMOVE: Op = Op::function(
    "slim_ca1_remove_cse_from_derivative",
    "sympy_bela._runtime.slim_ca1_remove_cse_from_derivative",
    &[
        pos("replacements", Ty::Any),
        pos("reduced_expressions", Ty::Any),
    ],
    Ty::Any,
    remove,
)
.borrow_objects();
pub static FORWARD: Op = Op::function(
    "slim_ca1_forward_jacobian_cse",
    "sympy_bela._runtime.slim_ca1_forward_jacobian_cse",
    &[
        pos("replacements", Ty::Any),
        pos("reduced_expr", Ty::Any),
        pos("wrt", Ty::Any),
    ],
    Ty::Any,
    forward_cse,
)
.borrow_objects();
pub static NORM: Op = Op::function(
    "slim_ca1_forward_jacobian_norm_in_cse_out",
    "sympy_bela._runtime.slim_ca1_forward_jacobian_norm_in_cse_out",
    &[pos("expr", Ty::Any), pos("wrt", Ty::Any)],
    Ty::Any,
    norm,
)
.borrow_objects();
pub static JACOBIAN: Op = Op::function(
    "slim_ca1_forward_jacobian",
    "sympy_bela._runtime.slim_ca1_forward_jacobian",
    &[pos("expr", Ty::Any), pos("wrt", Ty::Any)],
    Ty::Any,
    jacobian,
)
.borrow_objects();
crate::register_ops! { REMOVE, FORWARD, NORM, JACOBIAN, }
