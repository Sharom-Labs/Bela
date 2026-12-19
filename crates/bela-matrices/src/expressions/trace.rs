//! `Trace`, the trace of a matrix as a scalar (`trace.py`).

use super::{MatClass, is_explicit, is_matrix, is_square, raw};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `Trace(mat)`, unevaluated.
pub fn new(ctx: &Context, mat: &Expr) -> Result<Expr> {
    if !is_matrix(mat) {
        return Err(Error::Type(format!(
            "input to Trace, {mat}, is not a matrix"
        )));
    }
    if is_square(mat)? == Some(false) {
        return Err(Error::NonSquare("Trace of a non-square matrix".into()));
    }
    Ok(raw(ctx, MatClass::Trace, vec![mat.clone()]))
}

/// `trace(mat)`: `Trace(mat).doit()`.
pub fn trace(mat: &Expr) -> Result<Expr> {
    doit(&new(&mat.context(), mat)?, true)
}

/// `Trace.doit(deep)`.
pub fn doit(e: &Expr, deep: bool) -> Result<Expr> {
    let ctx = e.context();
    let arg = &e.args()[0];
    if deep {
        let arg = super::doit::doit(arg, true)?;
        return Ok(
            super::doit::eval_trace(&arg)?.unwrap_or_else(|| raw(&ctx, MatClass::Trace, vec![arg]))
        );
    }
    if is_explicit(arg) {
        return trace(arg);
    }
    Ok(e.clone())
}

/// `uniquely_named_symbol(name, [e])`: a symbol named `name`, or `name0`,
/// `name1`, ... if a free symbol of `e` prints as it.
pub(crate) fn unique_symbol(ctx: &Context, name: &str, e: &Expr) -> Expr {
    let taken: Vec<String> = ctx
        .free_symbols(e)
        .iter()
        .map(ToString::to_string)
        .collect();
    let mut x = name.to_string();
    let mut k = 0;
    while taken.contains(&x) {
        x = format!("{name}{k}");
        k += 1;
    }
    ctx.symbol(&x)
}

/// The sum of the diagonal entries of `mat`, `Sum(mat[i, i], (i, 0,
/// rows - 1)).doit()`, with `i` a symbol not in `e`.
fn diagonal_sum(e: &Expr, mat: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let i = unique_symbol(&ctx, "i", e);
    let rows = super::shape(mat)?.0;
    let body = super::matexpr::getitem(mat, &i, &i)?;
    let lim = ctx.tuple(&[i, ctx.zero(), ctx.sub_(&rows, &ctx.one())])?;
    let s = ctx.limits_new(crate::Compound::Sum, &body, &[lim], 1)?;
    ctx.doit(&s)
}

/// `Trace(A)._eval_rewrite_as_Sum()`.
pub fn rewrite_as_sum(e: &Expr) -> Result<Expr> {
    diagonal_sum(e, &e.args()[0])
}

/// `FunctionMatrix._eval_trace`: `Trace(self).rewrite(Sum).doit()`.
pub(crate) fn function_matrix_trace(m: &Expr) -> Result<Expr> {
    let t = raw(&m.context(), MatClass::Trace, vec![m.clone()]);
    diagonal_sum(&t, m)
}

/// `Trace._normalize()`: the factors of a traced product rotated so the
/// least (by sort key, transposes counted as their argument) comes first,
/// transposing the whole product if that factor is a transpose.
pub fn normalize(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut arg = e.args()[0].clone();
    if !super::is(&arg, MatClass::MatMul) {
        return Ok(e.clone());
    }
    let key = |a: &Expr, untranspose: bool| {
        let a = if untranspose && super::is(a, MatClass::Transpose) {
            &a.args()[0]
        } else {
            a
        };
        crate::order::sort_key(a)
    };
    let argmin = |args: &[Expr], untranspose: bool| {
        (0..args.len())
            .min_by(|&x, &y| key(&args[x], untranspose).cmp(&key(&args[y], untranspose)))
            .unwrap_or(0)
    };
    let mut indmin = argmin(arg.args(), true);
    if super::is(&arg.args()[indmin], MatClass::Transpose) {
        arg = super::doit::doit(&super::transpose::transpose(&ctx, &arg), true)?;
        indmin = argmin(arg.args(), false);
    }
    let a = arg.args();
    let rotated: Vec<Expr> = a[indmin..].iter().chain(&a[..indmin]).cloned().collect();
    let prod = if rotated.len() == 1 {
        rotated[0].clone()
    } else {
        raw(&ctx, MatClass::MatMul, rotated)
    };
    new(&ctx, &prod)
}
