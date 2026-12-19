//! `ElementwiseApplyFunction(function, expr)` (`applyfunc.py`): a function
//! (a `Lambda` of one variable) applied to each entry of a matrix.

use super::{MatClass, is, is_explicit, is_matrix, raw};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};
use crate::matrix_node as immutable;

/// The variable and body of a one-variable `Lambda`.
fn parts(f: &Expr) -> Option<(Expr, Expr)> {
    if !crate::lambda::is_lambda(f) {
        return None;
    }
    let (sig, body) = f.context().lambda_parts(f).ok()?;
    match sig.args() {
        [v] => Some((v.clone(), body)),
        _ => None,
    }
}

/// `function(x)`.
pub fn apply(f: &Expr, x: &Expr) -> Result<Expr> {
    let (v, body) = parts(f).ok_or_else(|| Error::Type(format!("{f} is not a Lambda")))?;
    f.context().replace_free(&body, &[(v, x.clone())])
}

/// `ElementwiseApplyFunction(function, expr)`.
pub fn new(ctx: &Context, f: &Expr, expr: &Expr) -> Result<Expr> {
    if !is_matrix(expr) {
        return Err(Error::InvalidArgument(format!(
            "{expr} must be a matrix instance."
        )));
    }
    if parts(f).is_none() {
        return Err(Error::InvalidArgument(format!(
            "{f} should be able to accept 1 arguments."
        )));
    }
    Ok(raw(
        ctx,
        MatClass::ElementwiseApplyFunction,
        vec![f.clone(), expr.clone()],
    ))
}

/// `doit` of a node whose arguments are done.
pub fn doit(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (f, expr) = (&e.args()[0], &e.args()[1]);
    let (v, body) = parts(f).ok_or_else(|| Error::Type(format!("{f} is not a Lambda")))?;
    if v == body {
        return Ok(expr.clone());
    }
    if is_explicit(expr) {
        let m = immutable::to_matrix(expr)?;
        let data = m
            .data
            .iter()
            .map(|x| apply(f, x))
            .collect::<Result<Vec<_>>>()?;
        return immutable::new(&ctx, m.rows, m.cols, data);
    }
    if is(expr, MatClass::ElementwiseApplyFunction) {
        // lambda x: self.function(expr.function(x))
        let (g, inner) = (&expr.args()[0], &expr.args()[1]);
        let (w, _) = parts(g).ok_or_else(|| Error::Type(format!("{g} is not a Lambda")))?;
        let composed = apply(f, &apply(g, &w)?)?;
        let sig = ctx.tuple(&[w])?;
        let h = ctx.rebuild(g.node(), vec![sig, composed])?;
        return doit(&new(&ctx, &h, inner)?);
    }
    Ok(e.clone())
}

/// `_entry(i, j)`.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    apply(&e.args()[0], &super::matexpr::entry(&e.args()[1], i, j)?)
}

/// `_eval_transpose`: the function of the transpose.
pub fn eval_transpose(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let t = super::doit::doit(&super::transpose::transpose(&ctx, &e.args()[1]), true)?;
    Ok(Some(new(&ctx, &e.args()[0], &t)?))
}

/// Multiply two expressions as Python's `a*b` does: the matrix operator
/// for matrices, `Mul` otherwise.
pub fn times(a: &Expr, b: &Expr) -> Result<Expr> {
    use super::ops;
    if super::is_matrix(a) || super::is_matrix(b) {
        if let Some(r) = ops::binary(ops::Op::Mul, a, b)? {
            return Ok(r);
        }
    }
    a.context().mul([a.clone(), b.clone()])
}

/// `Lambda(d, f(d))` with a fresh `Dummy('d')`, for the class of the
/// function application `f` (what `ArrayElementwiseApplyFunc(type(f),
/// ...)` and `ElementwiseApplyFunction(type(f), ...)` build).
pub fn class_lambda(f: &Expr) -> Result<Expr> {
    let ctx = f.context();
    // `Piecewise(d)` takes the dummy for an `(expr, cond)` pair.
    if matches!(f.node(), Node::Func(crate::Func::Piecewise, _)) {
        return Err(crate::error::Error::Type(
            "ExprCondPair.__new__() missing 2 required positional arguments: 'expr' and 'cond'"
                .into(),
        ));
    }
    let d = ctx.dummy(Some("d"), &[], None)?;
    let body = ctx.rebuild(f.node(), vec![d.clone()])?;
    ctx.lambda1(&d, &body)
}

/// Whether `e` is an application of a function (`isinstance(e,
/// Function)`).
pub fn is_function_application(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(..) | Node::Apply(..))
}

/// `_get_function_fdiff()` of a function (a `Lambda`): the derivative of
/// the function, as a function.
pub fn function_fdiff(f: &Expr) -> Result<Expr> {
    let ctx = f.context();
    let d = ctx.dummy(Some("d"), &[], None)?;
    let body = apply(f, &d)?;
    let fdiff = ctx.diff1(&body, &d)?;
    if is_function_application(&fdiff) {
        return class_lambda(&fdiff);
    }
    ctx.lambda1(&d, &fdiff)
}

/// `ElementwiseApplyFunction(function, expr)`, as SymPy's `__new__`: a
/// function of a 1x1 matrix returning a matrix is applied instead.
pub fn elementwise_apply(ctx: &Context, function: &Expr, expr: &Expr) -> Result<Expr> {
    use crate::expressions as mx;
    if mx::is_matrix(expr) {
        let (r, c) = mx::shape(expr)?;
        if r.is_one() && c.is_one() {
            let ret = mx::applyfunc::apply(function, expr)?;
            if mx::is_matrix(&ret) {
                return Ok(ret);
            }
        }
    }
    mx::applyfunc::new(ctx, function, expr)
}
