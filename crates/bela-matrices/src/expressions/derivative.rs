//! `_eval_derivative` of the matrix classes with respect to a scalar (or
//! a `MatrixElement`). Matrix/array differentiation is handled by the
//! separate array-expression derivative engine.

use super::{MatClass, class, is_matrix, shape};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr};

/// Whether `v` counts as a symbol for `Derivative` (SymPy's `is_symbol`):
/// a `MatrixSymbol` or a `MatrixElement`.
pub fn is_symbol_like(v: &Expr) -> bool {
    matches!(
        class(v),
        Some(MatClass::MatrixSymbol | MatClass::MatrixElement)
    )
}

/// `Derivative._get_zero_with_shape_like(expr)`.
pub fn zero_like(ctx: &Context, e: &Expr) -> Result<Expr> {
    if super::is_explicit(e) {
        let (r, c) = shape(e)?;
        let (r, c) = (
            super::as_int(&r).unwrap_or(0) as usize,
            super::as_int(&c).unwrap_or(0) as usize,
        );
        return crate::matrix_node::new(ctx, r, c, vec![ctx.zero(); r * c]);
    }
    if is_matrix(e) {
        return super::special::zero_like(e);
    }
    Ok(ctx.zero())
}

fn has(e: &Expr, x: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e)).contains(x)
}

/// `e._eval_derivative(s)`; `None` leaves the derivative unevaluated.
pub fn eval_derivative(e: &Expr, s: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let a = e.args();
    let Some(c) = class(e) else {
        return Ok(None);
    };
    let d = |x: &Expr| ctx.diff1(x, s);
    Ok(Some(match c {
        MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => {
            let m = crate::matrix_node::to_matrix(e)?;
            let data = m.data.iter().map(d).collect::<Result<Vec<_>>>()?;
            let m = crate::matrix_data::Matrix::new(m.rows, m.cols, data);
            crate::matrix_node::from_matrix_like(e, &m)
        }
        MatClass::MatrixSymbol => {
            if super::is(s, MatClass::MatrixElement) && s.args()[0] == *e {
                super::special::unit(&ctx, &a[1], &a[2], &s.args()[1], &s.args()[2])
            } else if ctx.free_symbols(s).contains(e) {
                return Ok(None);
            } else {
                super::special::zero_like(e)?
            }
        }
        MatClass::MatrixElement => return element_derivative(e, s),
        MatClass::MatAdd => {
            let terms = a.iter().map(d).collect::<Result<Vec<_>>>()?;
            super::matadd::new_evaluated(&ctx, terms)?
        }
        MatClass::MatMul => {
            // Mul._eval_derivative: the product rule.
            let mut terms = Vec::new();
            for i in 0..a.len() {
                let di = d(&a[i])?;
                if di.is_zero() {
                    continue;
                }
                let mut acc = ctx.one();
                for (j, x) in a.iter().enumerate() {
                    let f = if j == i { &di } else { x };
                    acc = super::ops::mul(&acc, f)?;
                }
                terms.push(acc);
            }
            ctx.add_(terms)
        }
        MatClass::MatPow | MatClass::Inverse => {
            if super::shape::shape_attr(s)?.is_some() {
                return Err(crate::error::Error::Assertion(String::new()));
            }
            // MatPow._eval_derivative: the finite product rule applies
            // only to constant nonnegative integer powers. Other matrix
            // functions must keep their array derivative unevaluated.
            if !d(&a[1])?.is_zero() {
                return Ok(None);
            }
            match super::as_int(&a[1]) {
                Some(0) => super::special::zero_like(e)?,
                Some(n) if n > 0 => {
                    let product = super::matmul::new(&ctx, vec![a[0].clone(); n as usize], true)?;
                    return eval_derivative(&product, s);
                }
                _ => return Ok(None),
            }
        }
        MatClass::BlockMatrix | MatClass::BlockDiagMatrix => super::blockmatrix::derivative(e, s)?,
        // MatrixSolve._eval_derivative:
        // MatrixSolve(A, b.diff(x) - A.diff(x)*MatrixSolve(A, b))
        MatClass::MatrixSolve => {
            let (m, v) = (&a[0], &a[1]);
            let inner = super::ops::mul(&d(m)?, e)?;
            let rhs = super::ops::binary(super::ops::Op::Sub, &d(v)?, &inner)?
                .unwrap_or_else(|| ctx.sub_(&d(v).unwrap_or_else(|_| ctx.zero()), &inner));
            super::raw(&ctx, MatClass::MatrixSolve, vec![m.clone(), rhs])
        }
        MatClass::Transpose => match eval_derivative(&a[0], s)? {
            Some(r) => super::doit::transpose(&r)?,
            None => return Ok(None),
        },
        // `Trace._eval_derivative`: by an entry, of the sum it is; else of
        // its value.
        MatClass::Trace => {
            if super::is(s, MatClass::MatrixElement) {
                return Ok(Some(d(&super::trace::rewrite_as_sum(e)?)?));
            }
            let expr = super::trace::doit(e, true)?;
            if super::is(&expr, MatClass::Trace) {
                let Some(derivative) = ctx.derivative_once(&expr.args()[0], s)? else {
                    return Ok(None);
                };
                super::trace::trace(&derivative)?
            } else {
                d(&expr)?
            }
        }
        // `HadamardProduct._eval_derivative`: the product rule.
        MatClass::HadamardProduct => {
            let mut terms = vec![];
            for i in 0..a.len() {
                let mut factors = a.to_vec();
                factors[i] = d(&a[i])?;
                terms.push(super::hadamard::hadamard_product(&ctx, factors)?);
            }
            ctx.add(terms)?
        }
        // `HadamardPower._eval_derivative`.
        MatClass::HadamardPower => {
            let (base, exp) = (&a[0], &a[1]);
            let dexp = d(exp)?;
            let log = ctx.dummy(Some("d"), &[], None)?;
            let f = ctx.lambda1(
                &log,
                &ctx.func(crate::expr::Func::Log, std::slice::from_ref(&log))?,
            )?;
            let logbase = super::applyfunc::elementwise_apply(&ctx, &f, base)?;
            let dlbase = d(&logbase)?;
            let t1 = super::applyfunc::times(&dexp, &logbase)?;
            let t2 = super::applyfunc::times(exp, &dlbase)?;
            let sum = super::ops::binary(super::ops::Op::Add, &t1, &t2)?
                .map_or_else(|| ctx.add([t1.clone(), t2.clone()]), Ok)?;
            super::hadamard::hadamard_product(&ctx, vec![sum, e.clone()])?
        }
        // `ElementwiseApplyFunction._eval_derivative`.
        MatClass::ElementwiseApplyFunction => {
            let dexpr = d(&a[1])?;
            let fdiff = super::applyfunc::function_fdiff(&a[0])?;
            let g = super::applyfunc::elementwise_apply(&ctx, &fdiff, &a[1])?;
            super::hadamard::hadamard_product(&ctx, vec![dexpr, g])?
        }
        _ if !has(e, s) => super::special::zero_like(e)?,
        _ => return Ok(None),
    }))
}

/// `MatrixElement._eval_derivative(v)`.
fn element_derivative(e: &Expr, v: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let (parent, i, j) = (&e.args()[0], &e.args()[1], &e.args()[2]);
    if !super::is(v, MatClass::MatrixElement) {
        if super::is(v, MatClass::MatrixSymbol) && parent == v {
            let (m, n) = shape(v)?;
            return Ok(Some(super::special::unit(&ctx, &m, &n, i, j)));
        }
        // Scalar indexing cannot extract two axes from a derivative with
        // respect to a matrix: that result carries the variable's axes too.
        // The public array derivative engine handles this full contraction.
        if is_matrix(v) {
            return Ok(None);
        }
        let dp = ctx.diff1(parent, v)?;
        if shape(&dp).ok() != shape(parent).ok() {
            return Ok(None);
        }
        return Ok(Some(super::matexpr::getitem(&dp, i, j)?));
    }
    let (m, n) = shape(parent)?;
    let va = v.args();
    if *parent == va[0] {
        let range = |k: &Expr| ctx.tuple(&[ctx.zero(), ctx.sub_(k, &ctx.one())]);
        let d1 = ctx.kronecker_delta(i, &va[1], Some(&range(&m)?))?;
        let d2 = ctx.kronecker_delta(j, &va[2], Some(&range(&n)?))?;
        return Ok(Some(ctx.mul_(vec![d1, d2])));
    }
    if super::is(parent, MatClass::Inverse) {
        let y = &parent.args()[0];
        let (r1, r2) = shape(y)?;
        let i1 = ctx.dummy(Some("z1"), &[], None)?;
        let i2 = ctx.dummy(Some("z2"), &[], None)?;
        let left = super::matexpr::getitem(parent, i, &i1)?;
        let mid = ctx.diff1(&super::matexpr::getitem(y, &i1, &i2)?, v)?;
        let right = super::matexpr::getitem(parent, &i2, j)?;
        let body = ctx.mul_(vec![left, mid, right]);
        let l1 = ctx.tuple(&[i1, ctx.zero(), ctx.sub_(&r1, &ctx.one())])?;
        let l2 = ctx.tuple(&[i2, ctx.zero(), ctx.sub_(&r2, &ctx.one())])?;
        let sum = ctx.limits_new(Compound::Sum, &body, &[l1, l2], 1)?;
        return Ok(Some(ctx.neg_(&sum)));
    }
    if has(e, &va[0]) {
        return Ok(None);
    }
    Ok(Some(ctx.zero()))
}

#[cfg(test)]
mod tests {
    use crate::expressions as mx;

    #[test]
    fn scalar_matrix_step_preserves_shape_and_unsupported_status() {
        crate::test_support::install_subsystems();
        let ctx = crate::Context::new();
        let t = ctx.symbol("t");
        let f = mx::matexpr::symbol(&ctx, &ctx.symbol("F"), &ctx.int(2), &ctx.int(2)).unwrap();
        let base = mx::ops::mul(&t, &f).unwrap();
        let square = mx::matpow::new(&ctx, &base, &ctx.int(2)).unwrap();
        let power = mx::matpow::new(&ctx, &f, &ctx.int(2)).unwrap();
        let weight = ctx.mul_(vec![ctx.int(2), t.clone()]);
        let expected = mx::ops::mul(&weight, &power).unwrap();
        assert_eq!(ctx.derivative_once(&square, &t).unwrap(), Some(expected));
        let inverse = mx::matpow::new(&ctx, &base, &ctx.int(-1)).unwrap();
        assert_eq!(ctx.derivative_once(&inverse, &t).unwrap(), None);
        let huge = ctx.pow(&ctx.int(10), &ctx.int(30)).unwrap();
        let constant = mx::matpow::new(&ctx, &f, &huge).unwrap();
        assert_eq!(
            ctx.derivative_once(&constant, &t).unwrap(),
            Some(mx::special::zero_like(&f).unwrap())
        );
        let invalid = ctx.pow(&t, &ctx.int(2)).unwrap();
        assert!(ctx.derivative_once(&constant, &invalid).is_err());
    }
}
