//! The arithmetic operators on matrices, as Python evaluates them between
//! SymPy's classes: `MatrixExpr.__add__` (`MatAdd(a, b).doit()`),
//! `MatrixBase.__add__` for explicit matrices, and the operand priorities
//! that decide which one runs.
use bela_matrix::prelude::FunctionsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::{MatClass, is_explicit, is_matrix, is_matrix_expr, shape};
use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::matrix_data::Matrix;
use crate::matrix_node::{from_matrix, to_matrix};

/// Matrix participation in a typed arithmetic operation. Outer None means
/// ordinary scalar dispatch; inner None means matrix NotImplemented.
#[inline]
pub fn matrix_binary(
    lhs: &Expr,
    rhs: &Expr,
    reflected: bool,
    name: &str,
) -> Result<Option<Option<Expr>>> {
    if !is_matrix(lhs) && !is_matrix(rhs) {
        return Ok(None);
    }
    let Some(op) = Op::from_name(name) else {
        return Ok(None);
    };
    let (a, b) = if reflected { (rhs, lhs) } else { (lhs, rhs) };
    binary(op, a, b).map(Some)
}

/// Finish Add/Mul after a language adapter has decoded its argument sequence.
/// The iterable legacy spelling deliberately selects scalar folding.
pub fn associative(
    context: &crate::expr::Context,
    xs: Vec<Expr>,
    legacy: bool,
    evaluate: bool,
    mul: bool,
) -> Result<Expr> {
    if !legacy && xs.iter().any(is_matrix) {
        return super::new::construct(
            context,
            if mul {
                MatClass::MatMul
            } else {
                MatClass::MatAdd
            },
            xs,
            super::new::Options {
                evaluate,
                check: true,
            },
        );
    }
    if evaluate {
        if mul {
            context.mul(xs)
        } else {
            context.add(xs)
        }
    } else if mul {
        context.mul_unevaluated(xs)
    } else {
        context.add_unevaluated(xs)
    }
}

/// A binary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    MatMul,
    Pow,
    Div,
}

impl Op {
    /// The operator of a Python method name (`"add"` for `__add__`).
    pub fn from_name(name: &str) -> Option<Op> {
        Some(match name {
            "add" => Op::Add,
            "sub" => Op::Sub,
            "mul" => Op::Mul,
            "matmul" => Op::MatMul,
            "pow" => Op::Pow,
            "truediv" => Op::Div,
            _ => return None,
        })
    }
}

/// `a <op> b` where one of them is a matrix; `None` where Python would
/// find no implementation (`TypeError: unsupported operand type(s)`).
pub fn binary(op: Op, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
    let ctx = a.context();
    let (ea, eb) = (is_explicit(a), is_explicit(b));
    let (xa, xb) = (is_matrix_expr(a), is_matrix_expr(b));
    Ok(Some(match op {
        Op::Add => {
            if ea && eb {
                explicit_add(a, b)?
            } else if xa || xb {
                let m = super::matadd::new(&ctx, vec![a.clone(), b.clone()], true)?;
                super::doit::doit(&m, true)?
            } else {
                return Ok(None);
            }
        }
        Op::Sub => {
            if ea && eb {
                explicit_add(a, &neg(b)?)?
            } else if xa || xb {
                let nb = if is_matrix(b) { neg(b)? } else { ctx.neg_(b) };
                let m = super::matadd::new(&ctx, vec![a.clone(), nb], true)?;
                super::doit::doit(&m, true)?
            } else {
                return Ok(None);
            }
        }
        Op::Mul | Op::MatMul => {
            if ea && eb {
                explicit_mul(a, b)?
            } else if xa || xb {
                if op == Op::MatMul && !(is_matrix(a) && is_matrix(b)) && !xa && !xb {
                    return Ok(None);
                }
                mul(a, b)?
            } else if op == Op::MatMul {
                return Ok(None);
            } else if ea {
                scalar_mul(a, b, false)?
            } else {
                scalar_mul(b, a, true)?
            }
        }
        Op::Pow => {
            if is_matrix(b) {
                if is_matrix(a) {
                    return Ok(None);
                }
                return Err(Error::NotImplemented("Matrix Power not defined".into()));
            }
            if ea {
                explicit_pow(a, b)?
            } else {
                super::doit::doit(&super::matpow::new(&ctx, a, b)?, true)?
            }
        }
        Op::Div => {
            if !is_matrix(a) {
                // `MatrixExpr.__rtruediv__`, which the immutable explicit
                // matrices inherit too.
                if xb || eb {
                    return Err(Error::NotImplemented(String::new()));
                }
                return Ok(None);
            }
            if ea {
                if is_matrix(b) {
                    return Ok(None);
                }
                let inv = ctx.div_(&ctx.one(), b);
                scalar_mul(a, &inv, false)?
            } else {
                let inv = if is_matrix(b) {
                    match binary(Op::Pow, b, &ctx.int(-1))? {
                        Some(v) => v,
                        None => return Ok(None),
                    }
                } else {
                    ctx.pow_(b, &ctx.int(-1))
                };
                mul(a, &inv)?
            }
        }
    }))
}

/// `-e` of a matrix.
pub fn neg(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    if is_explicit(e) {
        return Ok(from_matrix(&ctx, &ctx.matrix_neg(&to_matrix(e)?)));
    }
    let m = super::matmul::new(&ctx, vec![ctx.int(-1), e.clone()], true)?;
    super::doit::doit(&m, true)
}

/// `a*b` with a matrix among them: `MatMul(a, b).doit()`, or explicit
/// arithmetic.
pub fn mul(a: &Expr, b: &Expr) -> Result<Expr> {
    let ctx = a.context();
    let (ea, eb) = (is_explicit(a), is_explicit(b));
    if ea && eb {
        return explicit_mul(a, b);
    }
    // Explicit MatrixBase scalar multiplication maps entries. An empty
    // matrix therefore accepts BooleanAtoms without evaluating a product;
    // symbolic MatMul's Expr-only validation must not run first.
    let boolean = |e: &Expr| matches!(e.node(), crate::Node::Special(s) if s.is_boolean());
    if (ea && boolean(b) && to_matrix(a)?.data.is_empty())
        || (eb && boolean(a) && to_matrix(b)?.data.is_empty())
    {
        return Ok(if ea { a.clone() } else { b.clone() });
    }
    if is_matrix_expr(a) || is_matrix_expr(b) {
        let m = super::matmul::new(&ctx, vec![a.clone(), b.clone()], true)?;
        return super::doit::doit(&m, true);
    }
    if ea {
        return scalar_mul(a, b, false);
    }
    if eb {
        return scalar_mul(b, a, true);
    }
    Ok(ctx.mul_(vec![a.clone(), b.clone()]))
}

/// `M*s` (or `s*M` with `reverse`) of an explicit matrix and a scalar.
pub fn scalar_mul(m: &Expr, s: &Expr, reverse: bool) -> Result<Expr> {
    let ctx = m.context();
    Ok(from_matrix(
        &ctx,
        &ctx.matrix_scalar_mul(&to_matrix(m)?, s, reverse),
    ))
}

fn shape_str(m: &Matrix) -> String {
    format!("({}, {})", m.rows, m.cols)
}

/// `A + B` of explicit matrices.
pub fn explicit_add(a: &Expr, b: &Expr) -> Result<Expr> {
    let ctx = a.context();
    let (x, y) = (to_matrix(a)?, to_matrix(b)?);
    if (x.rows, x.cols) != (y.rows, y.cols) {
        return Err(Error::Shape(format!(
            "Matrix size mismatch: {} + {}.",
            shape_str(&x),
            shape_str(&y)
        )));
    }
    Ok(crate::matrix_node::from_matrix_of(
        a,
        b,
        &ctx.matrix_add(&x, &y),
    ))
}

/// `A*B` of explicit matrices.
pub fn explicit_mul(a: &Expr, b: &Expr) -> Result<Expr> {
    let ctx = a.context();
    let (x, y) = (to_matrix(a)?, to_matrix(b)?);
    if x.cols != y.rows {
        return Err(Error::Shape(format!(
            "Matrix size mismatch: {} * {}.",
            shape_str(&x),
            shape_str(&y)
        )));
    }
    Ok(crate::matrix_node::from_matrix_of(
        a,
        b,
        &ctx.matrix_multiply(&x, &y, None),
    ))
}

/// `M**exp` of an explicit matrix (`MatrixBase.pow` with the default
/// method): a matrix, or `MatPow(M, exp)` left unevaluated.
pub fn explicit_pow(m: &Expr, exp: &Expr) -> Result<Expr> {
    let ctx = m.context();
    let a = to_matrix(m)?;
    Ok(match ctx.matrix_pow_expr(&a, exp, None)? {
        bela_matrix::MatrixPow::Matrix(r) => crate::matrix_node::from_matrix_like(m, &r),
        bela_matrix::MatrixPow::Unevaluated(_) => super::matpow::new(&ctx, m, exp)?,
    })
}

/// The constructor `Pow(b, e)` (evaluated) of a matrix base `b`, which is
/// not `b**e`: `Pow.__new__`'s exponent rules (`zoo` and `nan` give `nan`,
/// `0` gives `1`, `1` the base, `-1` of an empty explicit matrix `zoo`),
/// then `b._eval_power(e)`, which is `MatPow(b, e)` unevaluated
/// (`MatrixExpr._eval_power`; explicit immutable matrices included) except
/// for the special classes (`Identity`, `ZeroMatrix`, `OneMatrix`,
/// `PermutationMatrix`). None when `b` is not a matrix.
pub fn pow_constructor(b: &Expr, e: &Expr) -> Result<Option<Expr>> {
    use crate::expr::{Node, Special};
    if !is_matrix(b) {
        return Ok(None);
    }
    let ctx = b.context();
    if matches!(
        e.node(),
        Node::Special(Special::ComplexInfinity | Special::NaN)
    ) {
        return Ok(Some(ctx.special(Special::NaN)));
    }
    if e.is_zero() {
        return Ok(Some(ctx.one()));
    }
    if e.is_one() {
        return Ok(Some(b.clone()));
    }
    // `exp == -1 and not base`: only an explicit matrix has a length.
    if super::as_int(e) == Some(-1) && is_explicit(b) {
        let (r, c) = shape(b)?;
        if r.is_zero() || c.is_zero() {
            return Ok(Some(ctx.special(Special::ComplexInfinity)));
        }
    }
    super::matpow::eval_power(b, e).map(Some)
}

/// `is_matrix` for the operand class checks of the bindings.
pub fn is_operand_matrix(e: &Expr) -> bool {
    is_matrix(e)
}

/// The shape of a matrix operand, for error messages.
pub fn shape_of(e: &Expr) -> Result<(Expr, Expr)> {
    shape(e)
}

/// The class of `e` is `c`.
pub fn is_class(e: &Expr, c: MatClass) -> bool {
    super::is(e, c)
}

/// `Add(*args)` or `Mul(*args)` (`mul`) with matrices among the
/// arguments: SymPy's constructor postprocessor for `MatrixExpr`, which
/// makes the matrices a `MatAdd` or `MatMul`. A sum keeps its scalars
/// beside the sum of the matrices; a product absorbs them into an explicit
/// matrix, if there is one.
pub fn postprocess(ctx: &crate::Context, args: Vec<Expr>, mul: bool) -> Result<Expr> {
    if mul
        && args
            .iter()
            .any(|arg| !is_matrix(arg) && !crate::assume::commutes(arg))
    {
        // During successive substitutions, a noncommutative factor may
        // not have its matrix value yet. Absorbing it into explicit matrix
        // entries both changes factor order and prevents later matrix multiplication.
        return Ok(ctx.raw_mul(args));
    }
    let (mut matrices, nonmatrices): (Vec<Expr>, Vec<Expr>) = args.into_iter().partition(is_matrix);
    if !mul {
        let sum = super::matadd::new(ctx, matrices, true)?;
        let sum = super::doit::doit(&sum, false)?;
        if nonmatrices.is_empty() {
            return Ok(sum);
        }
        let scalars = ctx.add_(nonmatrices);
        if scalars.is_zero() {
            return Ok(sum);
        }
        return Ok(ctx.raw_add(vec![scalars, sum]));
    }
    let mut scalars = ctx.mul_(nonmatrices);
    if !scalars.is_one() {
        if let Some(m) = matrices.iter_mut().find(|m| is_explicit(m)) {
            *m = scalar_mul(m, &scalars, false)?;
            scalars = ctx.one();
        }
    }
    let mut all = vec![scalars];
    all.extend(matrices);
    let prod = super::matmul::new(ctx, all, true)?;
    super::doit::doit(&prod, false)
}

/// `_eval_is_eq` for matrices: matrices of different shapes differ, and so
/// do a matrix and a scalar; two matrices are equal when their difference
/// is a zero matrix. `None` when undecided (or no matrix is involved).
pub fn is_eq(lhs: &Expr, rhs: &Expr) -> Option<bool> {
    let (ml, mr) = (is_matrix(lhs), is_matrix(rhs));
    if !ml && !mr {
        return None;
    }
    if ml != mr {
        // (MatrixExpr, Expr)
        let scalar = if ml { rhs } else { lhs };
        return crate::build::logic::is_expr(scalar).then_some(false);
    }
    if shape(lhs).ok()? != shape(rhs).ok()? {
        return Some(false);
    }
    let diff = binary(Op::Sub, lhs, rhs).ok()??;
    if is_explicit(lhs) && is_explicit(rhs) {
        // (lhs - rhs).is_zero_matrix
        let m = to_matrix(&diff).ok()?;
        let mut rv = Some(true);
        for v in m.data.iter().filter(|v| crate::matrix_data::stored(v)) {
            match crate::assume::ask(v, crate::assume::Fact::Zero) {
                Some(true) => {}
                Some(false) => return Some(false),
                None => rv = None,
            }
        }
        return rv;
    }
    super::special::is_zero_matrix(&diff).then_some(true)
}

#[cfg(test)]
mod empty_scalar_tests {
    use super::*;
    use crate::{Context, build::take_pending_error};

    #[test]
    fn empty_boolean_scalars_do_not_evaluate_or_poison_the_next_call() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        for (rows, cols) in [(0, 0), (0, 3), (3, 0)] {
            let matrix = Matrix::new(rows, cols, vec![]);
            let expression = from_matrix(&c, &matrix);
            for boolean in [false, true] {
                let scalar = c.boolean(boolean);
                for reverse in [false, true] {
                    let output = c.matrix_scalar_mul(&matrix, &scalar, reverse);
                    assert_eq!((output.rows, output.cols), (rows, cols));
                    assert!(output.data.is_empty());
                    assert!(take_pending_error().is_none());
                    let (a, b) = if reverse {
                        (&scalar, &expression)
                    } else {
                        (&expression, &scalar)
                    };
                    assert_eq!(binary(Op::Mul, a, b).unwrap(), Some(expression.clone()));
                    assert!(take_pending_error().is_none());
                }
            }
        }
    }
}
