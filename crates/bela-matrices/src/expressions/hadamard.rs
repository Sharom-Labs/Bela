//! `HadamardProduct` and `HadamardPower`, the elementwise product and
//! power (`hadamard.py`).

use super::matadd::{flatten, rm_id, unpack};
use super::shape::validate_matadd;
use super::{MatClass, is, is_explicit, is_matrix, raw, shape};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::matrix_node as immutable;

/// `HadamardProduct(*args, evaluate=False, check=True)`.
pub fn product(ctx: &Context, args: Vec<Expr>, evaluate: bool, check: bool) -> Result<Expr> {
    if args.is_empty() {
        return Err(Error::InvalidArgument(
            "HadamardProduct needs at least one argument".into(),
        ));
    }
    if !args.iter().all(is_matrix) {
        return Err(Error::Type("Mix of Matrix and Scalar symbols".into()));
    }
    if check {
        validate_matadd(&args)?;
    }
    let obj = raw(ctx, MatClass::HadamardProduct, args);
    if evaluate {
        return product_doit(&obj);
    }
    Ok(obj)
}

/// `hadamard_product(*matrices)`.
pub fn hadamard_product(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    match args.len() {
        0 => Err(Error::Type("Empty Hadamard product is undefined".into())),
        1 => Ok(args[0].clone()),
        _ => super::doit::doit(&product(ctx, args, false, true)?, true),
    }
}

/// `HadamardPower(base, exp)`: of two scalars, the power.
pub fn power(ctx: &Context, base: &Expr, exp: &Expr) -> Result<Expr> {
    if !is_matrix(base) && !is_matrix(exp) {
        return Ok(ctx.pow_(base, exp));
    }
    if super::is_matrix_expr(base) && super::is_matrix_expr(exp) {
        validate_matadd(&[base.clone(), exp.clone()])?;
    }
    Ok(raw(
        ctx,
        MatClass::HadamardPower,
        vec![base.clone(), exp.clone()],
    ))
}

/// `hadamard_power(base, exp)`.
pub fn hadamard_power(ctx: &Context, base: &Expr, exp: &Expr) -> Result<Expr> {
    if exp.is_one() {
        return Ok(base.clone());
    }
    if !is_matrix(base) {
        return Ok(ctx.pow_(base, exp));
    }
    if is_matrix(exp) {
        return Err(Error::InvalidArgument(
            "cannot raise expression to a matrix".into(),
        ));
    }
    Ok(raw(
        ctx,
        MatClass::HadamardPower,
        vec![base.clone(), exp.clone()],
    ))
}

/// `HadamardPower.shape`.
pub fn power_shape(e: &Expr) -> Result<(Expr, Expr)> {
    let (b, x) = (&e.args()[0], &e.args()[1]);
    if is_matrix(b) { shape(b) } else { shape(x) }
}

/// `HadamardProduct.doit()` of a product whose arguments are done.
fn product_doit(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut expr = product(&ctx, e.args().to_vec(), false, true)?;
    let explicit: Vec<Expr> = expr
        .args()
        .iter()
        .filter(|a| is_explicit(a))
        .cloned()
        .collect();
    if !explicit.is_empty() {
        let remainder: Vec<Expr> = expr
            .args()
            .iter()
            .filter(|a| !explicit.contains(a))
            .cloned()
            .collect();
        let mats = explicit
            .iter()
            .map(immutable::to_matrix)
            .collect::<Result<Vec<_>>>()?;
        let n = mats.iter().map(|m| m.data.len()).min().unwrap_or(0);
        let data = (0..n)
            .map(|k| ctx.mul_(mats.iter().map(|m| m.data[k].clone()).collect()))
            .collect();
        let (r, c) = (mats[0].rows, mats[0].cols);
        let m = immutable::new(&ctx, r, c, data)?;
        let mut args = vec![m];
        args.extend(remainder);
        expr = product(&ctx, args, false, true)?;
    }
    canonicalize(&expr)
}

/// `canonicalize(x)`: flatten, drop the `OneMatrix` factors, absorb into a
/// `ZeroMatrix`, collect repeated factors into powers, sort, unpack.
pub fn canonicalize(x: &Expr) -> Result<Expr> {
    let ctx = x.context();
    let hp = |x: &Expr| is(x, MatClass::HadamardProduct);
    let mut x = x.clone();
    while hp(&x) {
        let f = flatten(&x);
        if f == x {
            break;
        }
        x = f;
    }
    if hp(&x) {
        x = rm_id(&x, |a| is(a, MatClass::OneMatrix));
    }
    if hp(&x) && x.args().iter().any(|a| is(a, MatClass::ZeroMatrix)) {
        let (r, c) = shape(&x)?;
        x = super::special::zero(&ctx, &r, &c)?;
    }
    if hp(&x) {
        let mut tally: Vec<(Expr, i64)> = Vec::new();
        for a in x.args() {
            match tally.iter_mut().find(|(b, _)| b == a) {
                Some((_, n)) => *n += 1,
                None => tally.push((a.clone(), 1)),
            }
        }
        let new_args = tally
            .into_iter()
            .map(|(b, n)| {
                if n == 1 {
                    Ok(b)
                } else {
                    power(&ctx, &b, &ctx.int(n))
                }
            })
            .collect::<Result<Vec<_>>>()?;
        x = product(&ctx, new_args, false, true)?;
    }
    if hp(&x) {
        let mut args = x.args().to_vec();
        args.sort_by_cached_key(crate::order::sort_key);
        if args.as_slice() != x.args() {
            x = raw(&ctx, MatClass::HadamardProduct, args);
        }
    }
    Ok(unpack(&x))
}

/// `doit` of a Hadamard node whose arguments are done.
pub fn doit(e: &Expr) -> Result<Expr> {
    if is(e, MatClass::HadamardProduct) {
        return product_doit(e);
    }
    power(&e.context(), &e.args()[0], &e.args()[1])
}

/// `_entry(i, j)`: the product (or power) of the entries.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    if is(e, MatClass::HadamardProduct) {
        let factors = e
            .args()
            .iter()
            .map(|a| super::matexpr::entry(a, i, j))
            .collect::<Result<Vec<_>>>()?;
        return Ok(ctx.mul_(factors));
    }
    let (b, x) = (&e.args()[0], &e.args()[1]);
    let a = if is_matrix(b) {
        super::matexpr::entry(b, i, j)?
    } else {
        b.clone()
    };
    let p = if is_matrix(x) {
        super::matexpr::entry(x, i, j)?
    } else {
        x.clone()
    };
    Ok(ctx.pow_(&a, &p))
}

/// `_eval_transpose`.
pub fn eval_transpose(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    if is(e, MatClass::HadamardProduct) {
        let args = e
            .args()
            .iter()
            .map(super::doit::transpose)
            .collect::<Result<Vec<_>>>()?;
        return Ok(Some(product(&ctx, args, false, true)?));
    }
    // The base or the exponent can be the scalar.
    let t = |a: &Expr| {
        if is_matrix(a) {
            super::doit::transpose(a)
        } else {
            Ok(a.clone())
        }
    };
    Ok(Some(power(&ctx, &t(&e.args()[0])?, &t(&e.args()[1])?)?))
}

/// `_eval_adjoint`: the default, `Adjoint(e)`.
pub fn eval_adjoint(e: &Expr) -> Result<Expr> {
    Ok(super::transpose::adjoint(&e.context(), e))
}

/// `_eval_conjugate`: the default, `Adjoint(Transpose(e))`.
pub fn eval_conjugate(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    Ok(super::transpose::adjoint(
        &ctx,
        &super::transpose::transpose(&ctx, e),
    ))
}
