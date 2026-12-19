//! `array_derive` (`arrayexpr_derivatives.py`): the derivative (gradient)
//! of an array expression by an array, and `_matrix_derivative`, the
//! derivative of a matrix expression by a matrix through it.
#[allow(unused_imports)]
use crate::prelude::*;

use super::perm::invert;
use super::shape::{get_rank, get_shape};
use super::{
    ArrClass as A, add, class, contraction, diagonal, elements, is_codegen, permute, product,
};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};
use bela_matrices::MatClass as M;
use bela_matrices::expressions as mx;

fn shape_vec(e: &Expr) -> Result<Vec<Expr>> {
    Ok(get_shape(e)?.unwrap_or_default())
}

/// `ZeroArray(*(get_shape(x) + get_shape(expr)))`.
fn zero_of(ctx: &Context, x: &Expr, e: &Expr) -> Result<Expr> {
    let mut s = shape_vec(x)?;
    s.extend(shape_vec(e)?);
    elements::zero_array(ctx, s)
}

fn plus(v: &[usize], k: usize) -> Vec<usize> {
    v.iter().map(|j| j + k).collect()
}

/// A scalar expression's independent gradient: `ZeroArray(*get_shape(x))`.
fn zero_like_x(ctx: &Context, x: &Expr) -> Result<Expr> {
    elements::zero_array(ctx, shape_vec(x)?)
}

mod explicit;
#[cfg(test)]
mod explicit_tests;

/// Scalar protocols and explicit literal materialization belong to the host;
/// all gradient classification, axes, validation and arithmetic stay in core.
pub trait ExplicitBackend {
    fn valid_variable(&self, variable: &Expr) -> Result<bool> {
        variable.context().diff_wrt(variable)
    }
    fn scalar_diff(&self, expression: &Expr, variable: &Expr) -> Result<Expr> {
        if mx::is_matrix(variable) {
            let ctx = expression.context();
            ctx.check(variable)?;
            ctx.check_derivative_variable(variable)?;
            // A scalar field differentiated by a matrix has matrix axes,
            // even when independent. The scalar builder's zero_like(expr)
            // cannot supply those axes. Reborrow host services for the
            // existing native matrix-gradient algorithm.
            let backend = Reborrow(self);
            return DerivativeEngine::new(&backend)
                .matrix_derivative(expression, variable)?
                .ok_or_else(|| Error::NotImplemented("could not determine derivative".into()));
        }
        expression.context().diff1(expression, variable)
    }
    fn array_literal(&self, array: crate::array::Array) -> Result<Expr>;
}

// Sized adapter for an object-safe backend's default matrix subgradient.
// Every service forwards to the original backend; no protocol is replaced.
struct Reborrow<'a, B: ?Sized>(&'a B);
impl<B: ExplicitBackend + ?Sized> ExplicitBackend for Reborrow<'_, B> {
    fn valid_variable(&self, variable: &Expr) -> Result<bool> {
        self.0.valid_variable(variable)
    }
    fn scalar_diff(&self, expression: &Expr, variable: &Expr) -> Result<Expr> {
        self.0.scalar_diff(expression, variable)
    }
    fn array_literal(&self, array: crate::array::Array) -> Result<Expr> {
        self.0.array_literal(array)
    }
}

struct SymbolicBackend;
impl ExplicitBackend for SymbolicBackend {
    fn array_literal(&self, _array: crate::array::Array) -> Result<Expr> {
        Err(Error::NotImplemented(
            "explicit array literal materialization requires an array backend".into(),
        ))
    }
}

/// A derivative invocation carries immutable host services through recursion,
/// including matrix-aware subgradients. No global/context callback state.
pub struct DerivativeEngine<'a> {
    backend: &'a dyn ExplicitBackend,
}
impl<'a> DerivativeEngine<'a> {
    pub fn new(backend: &'a dyn ExplicitBackend) -> Self {
        Self { backend }
    }
    /// `self.array_derive(expr, x)`.
    pub fn array_derive(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        if let Some(result) = explicit::symbolic_matrix_by_explicit(self, e, x)? {
            return Ok(result);
        }
        if let Some(result) = explicit::derive(self, e, x)? {
            return Ok(result);
        }
        let ctx = e.context();
        match e.node() {
            Node::Add(_) => {
                let args = crate::order::sympy_args(e);
                let terms = args
                    .iter()
                    .map(|a| self.array_derive(a, x))
                    .collect::<Result<_>>()?;
                return add::array_add(&ctx, terms);
            }
            Node::Mul(_) => {
                let args = crate::order::sympy_args(e);
                let mut terms = Vec::with_capacity(args.len());
                for (i, arg) in args.iter().enumerate() {
                    let before = ctx.mul_(args[..i].to_vec());
                    let after = ctx.mul_(args[i + 1..].to_vec());
                    let derivative = self.array_derive(arg, x)?;
                    terms.push(product::tensor_product(
                        &ctx,
                        vec![before, derivative, after],
                    )?);
                }
                // Mul's rule retains the unevaluated ArrayAdd, as upstream does.
                return add::new(&ctx, terms, false);
            }
            Node::Pow(args) => {
                if mx::is(x, M::MatrixSymbol)
                    && crate::assume::ask(&args[0], crate::assume::Fact::Commutative) != Some(false)
                {
                    // Pow's public base.diff(x)/exp.diff(x) are matrix-aware.
                    // Internal scalar diff1 cannot differentiate a Trace by a
                    // matrix and must not be substituted for that dispatch.
                    let dbase = self
                        .matrix_derivative(&args[0], x)?
                        .ok_or_else(|| Error::NotImplemented(String::new()))?;
                    let dexp = self
                        .matrix_derivative(&args[1], x)?
                        .ok_or_else(|| Error::NotImplemented(String::new()))?;
                    let log = ctx.func(crate::expr::Func::Log, &[args[0].clone()])?;
                    let left = mx::ops::mul(&dexp, &log)?;
                    let right = mx::ops::mul(&dbase, &args[1])?;
                    let right = mx::ops::binary(mx::ops::Op::Div, &right, &args[0])?
                        .ok_or_else(|| Error::NotImplemented(String::new()))?;
                    let sum = mx::ops::binary(mx::ops::Op::Add, &left, &right)?
                        .ok_or_else(|| Error::NotImplemented(String::new()))?;
                    return mx::ops::mul(e, &sum);
                }
                return ctx
                    .eval_derivative(e, x)?
                    .ok_or_else(|| Error::NotImplemented(String::new()));
            }
            Node::Func(..) | Node::Apply(..) => {
                let variables = ctx.free_symbols(x);
                let mut terms = Vec::new();
                for (i, arg) in e.args().iter().enumerate() {
                    if ctx.free_symbols(arg).is_disjoint(&variables) {
                        continue;
                    }
                    if !shape_vec(arg)?.is_empty() {
                        return Err(Error::NotImplemented(
                            "derivative of a function of a non-scalar argument is not supported"
                                .into(),
                        ));
                    }
                    let derivative = self.array_derive(arg, x)?;
                    if super::is_zero_array(&derivative) || derivative.is_zero() {
                        continue;
                    }
                    terms.push(product::tensor_product(
                        &ctx,
                        vec![ctx.function_fdiff(e, i)?, derivative],
                    )?);
                }
                return if terms.is_empty() {
                    zero_like_x(&ctx, x)
                } else {
                    add::array_add(&ctx, terms)
                };
            }
            _ => {}
        }
        match class(e) {
            Some(A::ArrayTensorProduct) => return self.derive_tensor_product(e, x),
            Some(A::ArraySymbol) => {
                if e == x {
                    let shape = e.args()[1].args().to_vec();
                    let n = shape.len();
                    let ids = shape
                        .iter()
                        .map(|s| mx::special::identity(&ctx, s))
                        .collect::<Result<Vec<_>>>()?;
                    let tp = product::new(&ctx, ids, false)?;
                    let mut p: Vec<usize> = (0..n).map(|i| 2 * i).collect();
                    p.extend((0..n).map(|i| 2 * i + 1));
                    return permute::permute_dims(&ctx, &tp, &p);
                }
                return zero_of(&ctx, x, e);
            }
            Some(A::ArrayElementwiseApplyFunc) => {
                let fdiff = elements::function_fdiff(&e.args()[0])?;
                let sub = &e.args()[1];
                let dsub = self.array_derive(sub, x)?;
                let f = elements::apply_func(&ctx, &fdiff, sub)?;
                let tp = product::tensor_product(&ctx, vec![dsub, f])?;
                let b = get_rank(x)?.max(0) as usize;
                let c = get_rank(e)?.max(0) as usize;
                let groups = (0..c).map(|i| vec![b + i, b + c + i]).collect();
                return diagonal::diagonal(&ctx, &tp, groups, false);
            }
            Some(A::ArrayContraction) => {
                let fd = self.array_derive(&e.args()[0], x)?;
                let rx = shape_vec(x)?.len();
                let groups = super::groups(e)?.iter().map(|g| plus(g, rx)).collect();
                return contraction::contraction(&ctx, &fd, groups);
            }
            Some(A::ArrayDiagonal) => {
                let fd = self.array_derive(&e.args()[0], x)?;
                let rx = shape_vec(x)?.len();
                let groups = super::groups(e)?.iter().map(|g| plus(g, rx)).collect();
                return diagonal::diagonal(&ctx, &fd, groups, false);
            }
            Some(A::ZeroArray) => return zero_of(&ctx, x, e),
            Some(A::ArrayAdd) => {
                let args = e
                    .args()
                    .iter()
                    .map(|a| self.array_derive(a, x))
                    .collect::<Result<Vec<_>>>()?;
                return add::array_add(&ctx, args);
            }
            Some(A::PermuteDims) => {
                let de = self.array_derive(&e.args()[0], x)?;
                let af = super::perm::af_of(&e.args()[1])?;
                let rank = shape_vec(x)?.len();
                let mut p: Vec<usize> = (0..rank).collect();
                p.extend(plus(&af, rank));
                return permute::permute_dims(&ctx, &de, &p);
            }
            Some(A::Reshape) => {
                let de = self.array_derive(&e.args()[0], x)?;
                let mut s = shape_vec(x)?;
                s.extend(e.args()[1].args().iter().cloned());
                return elements::reshape(&ctx, &de, s);
            }
            // Other Expr subclasses (OneArray, ArrayElement, TensorProduct)
            // need the generic dependency guard below, not unconditional zero.
            _ => {}
        }
        match mx::class(e) {
            Some(M::Trace) => {
                self.array_derive(&super::from_matrix::convert_matrix_to_array(e)?, x)
            }
            Some(M::Determinant) => {
                let arg = &e.args()[0];
                let inverse = mx::doit::inverse(arg)?;
                let derivative = self.array_derive(arg, x)?;
                let rank = shape_vec(x)?.len();
                let tp = product::tensor_product(&ctx, vec![e.clone(), inverse, derivative])?;
                contraction::contraction(&ctx, &tp, vec![vec![0, rank + 3], vec![1, rank + 2]])
            }
            Some(M::MatrixSymbol) => {
                if e == x {
                    let (m, n) = mx::shape(e)?;
                    let ids = vec![
                        mx::special::identity(&ctx, &m)?,
                        mx::special::identity(&ctx, &n)?,
                    ];
                    let tp = product::tensor_product(&ctx, ids)?;
                    return permute::permute_dims(&ctx, &tp, &[0, 2, 1, 3]);
                }
                if mx::is(x, M::MatrixElement) && x.args()[0] == *e {
                    let (m, n) = mx::shape(e)?;
                    return Ok(mx::special::unit(&ctx, &m, &n, &x.args()[1], &x.args()[2]));
                }
                zero_of(&ctx, x, e)
            }
            Some(M::DiagMatrix) => {
                let vector = &e.args()[0];
                let derivative = self.array_derive(vector, x)?;
                if super::is_zero_array(&derivative) {
                    return zero_of(&ctx, x, e);
                }
                let rank = shape_vec(x)?.len();
                let (n, _) = mx::shape(e)?;
                let axis = if mx::shape(vector)?.0.is_one() {
                    rank + 1
                } else {
                    rank
                };
                let identity = mx::special::identity(&ctx, &n)?;
                let tensor = product::tensor_product(&ctx, vec![derivative, identity])?;
                let diagonal =
                    diagonal::diagonal(&ctx, &tensor, vec![vec![axis, rank + 2]], false)?;
                let mut shape = shape_vec(x)?;
                shape.extend(shape_vec(e)?);
                elements::reshape(&ctx, &diagonal, shape)
            }
            Some(M::DiagonalMatrix) => {
                let (r, c) = mx::shape(e)?;
                if r != c {
                    return Err(Error::NotImplemented(
                        "derivative of a non-square DiagonalMatrix".into(),
                    ));
                }
                let derivative = self.array_derive(&e.args()[0], x)?;
                if super::is_zero_array(&derivative) {
                    return zero_of(&ctx, x, e);
                }
                let rank = shape_vec(x)?.len();
                let identity = mx::special::identity(&ctx, &r)?;
                let tensor = product::tensor_product(&ctx, vec![derivative, identity])?;
                diagonal::diagonal(&ctx, &tensor, vec![vec![rank, rank + 1, rank + 2]], false)
            }
            Some(M::Identity | M::OneMatrix | M::ZeroMatrix) => zero_of(&ctx, x, e),
            Some(M::MatrixElement) => {
                if ctx.free_symbols(e).is_disjoint(&ctx.free_symbols(x)) {
                    return zero_like_x(&ctx, x);
                }
                let a = e.args();
                let (m, n) = mx::shape(&a[0])?;
                let unit = mx::special::unit(&ctx, &m, &n, &a[1], &a[2]);
                if a[0] == *x && mx::is(x, M::MatrixSymbol) {
                    return Ok(unit);
                }
                let dparent = self.array_derive(&a[0], x)?;
                let rank = shape_vec(x)?.len();
                let tp = product::tensor_product(&ctx, vec![dparent, unit])?;
                contraction::contraction(
                    &ctx,
                    &tp,
                    vec![vec![rank, rank + 2], vec![rank + 1, rank + 3]],
                )
            }
            Some(M::Transpose) => {
                let fd = self.array_derive(&e.args()[0], x)?;
                let rank = shape_vec(x)?.len();
                let mut p: Vec<usize> = (0..rank).collect();
                p.extend([rank + 1, rank]);
                permute::permute_dims(&ctx, &fd, &p)
            }
            Some(M::MatPow) => self.derive_matrix_power(e, x),
            Some(M::Inverse) => {
                let mat = mx::doit::inverse(e)?;
                let dexpr = self.array_derive(&mat, x)?;
                let neg = mx::ops::neg(e)?;
                let tp = product::tensor_product(&ctx, vec![neg, dexpr, e.clone()])?;
                let rank = shape_vec(x)?.len();
                let mp = contraction::contraction(
                    &ctx,
                    &tp,
                    vec![vec![1, rank + 2], vec![rank + 3, rank + 4]],
                )?;
                let mut p: Vec<usize> = (1..=rank).collect();
                p.extend([0, rank + 1]);
                permute::permute_dims(&ctx, &mp, &p)
            }
            Some(M::ElementwiseApplyFunction) => {
                if get_rank(e)? != 2 || get_rank(x)? != 2 {
                    return Err(Error::InvalidArgument("AssertionError".into()));
                }
                let fdiff = elements::function_fdiff(&e.args()[0])?;
                let sub = &e.args()[1];
                let dexpr = self.array_derive(sub, x)?;
                let f = elements::elementwise_apply(&ctx, &fdiff, sub)?;
                let tp = product::tensor_product(&ctx, vec![f, dexpr])?;
                diagonal::diagonal(&ctx, &tp, vec![vec![0, 4], vec![1, 5]], false)
            }
            Some(M::HadamardProduct) => Err(Error::NotImplemented(String::new())),
            Some(c) if c.is_matrix() => {
                let cg = super::from_matrix::convert_matrix_to_array(e)?;
                if cg == *e {
                    return Err(Error::NotImplemented(String::new()));
                }
                self.array_derive(&cg, x)
            }
            _ => {
                if crate::build::logic::is_expr(e) {
                    if !ctx.free_symbols(e).is_disjoint(&ctx.free_symbols(x)) {
                        return Err(Error::NotImplemented(
                            "algorithm not implemented for this case".into(),
                        ));
                    }
                    return zero_of(&ctx, x, e);
                }
                Err(Error::NotImplemented(format!(
                    "not implemented for type <class '{}'>",
                    crate::order::class_name(e)
                )))
            }
        }
    }

    /// Integer matrix powers use the noncommutative Frechet sum. A
    /// negative power differentiates the inverse of its positive power,
    /// never an empty positive-power sum.
    fn derive_matrix_power(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        use crate::assume::facts;
        let ctx = e.context();
        let (base, exponent) = (&e.args()[0], &e.args()[1]);
        let mut dexp = self.array_derive(exponent, x)?;
        if super::is(&dexp, A::ArrayAdd) {
            // Mul's derivative intentionally retains ArrayAdd; a constant
            // symbolic exponent such as -n therefore has a sum of zeros.
            dexp = add::canonicalize(&dexp)?;
        }
        if !dexp.is_zero() && !super::is_zero_array(&dexp) {
            return Err(Error::NotImplemented(String::new()));
        }
        if exponent.is_zero() {
            return zero_of(&ctx, x, e);
        }
        let integer = exponent.as_number().and_then(crate::Number::as_integer);
        let f = facts(exponent);
        let is_integer = integer.is_some() || f.integer() == Some(true);
        if is_integer && f.negative() == Some(true) {
            let positive = ctx.neg(exponent)?;
            let power = mx::matpow::doit_shallow(&mx::matpow::new(&ctx, base, &positive)?)?;
            let inverse = mx::matpow::inverse(&ctx, &power, None)?;
            return self.array_derive(&inverse, x);
        }
        let dbase = self.array_derive(base, x)?;
        if dbase.is_zero() || super::is_zero_array(&dbase) {
            return zero_of(&ctx, x, e);
        }
        // Master's finite-sum formula is not a derivative of fractional
        // powers, and silently becomes zero on negative substitutions.
        // Unconstrained symbolic signs need a piecewise matrix algorithm.
        if !is_integer || (integer.is_none() && f.nonnegative() != Some(true)) {
            return Err(Error::NotImplemented(String::new()));
        }
        let d = ctx.dummy(Some("d"), &[], None)?;
        let left = mx::matpow::doit_shallow(&mx::matpow::new(&ctx, base, &d)?)?;
        let right_exp = ctx.sub(&ctx.sub(exponent, &d)?, &ctx.one())?;
        let right = mx::matpow::doit_shallow(&mx::matpow::new(&ctx, base, &right_exp)?)?;
        let rank = shape_vec(x)?.len();
        let tp = product::tensor_product(&ctx, vec![left, dbase, right])?;
        let tc =
            contraction::contraction(&ctx, &tp, vec![vec![1, rank + 2], vec![rank + 3, rank + 4]])?;
        let mut axes: Vec<usize> = (1..=rank).collect();
        axes.extend([0, rank + 1]);
        let pd = permute::permute_dims(&ctx, &tc, &axes)?;
        if super::is_zero_array(&pd) {
            return Ok(pd);
        }
        let limit = ctx.tuple(&[d, ctx.zero(), ctx.sub(exponent, &ctx.one())?])?;
        ctx.limits_new(crate::array_expr::sum_head(), &pd, &[limit], 1)
    }

    /// `array_derive` of an `ArrayTensorProduct`: the product rule.
    fn derive_tensor_product(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        let ctx = e.context();
        let args = e.args();
        let mut addends = vec![];
        for (i, arg) in args.iter().enumerate() {
            let darg = self.array_derive(arg, x)?;
            if darg.is_zero() {
                continue;
            }
            let mut prev = 0;
            for a in &args[..i] {
                prev += shape_vec(a)?.len();
            }
            let mut succ = 0;
            for a in &args[i + 1..] {
                succ += shape_vec(a)?.len();
            }
            let mut factors: Vec<Expr> = args[..i].to_vec();
            factors.push(darg);
            factors.extend(args[i + 1..].iter().cloned());
            let addend = product::tensor_product(&ctx, factors)?;
            let tot1 = shape_vec(x)?.len();
            let tot2 = tot1 + prev;
            let tot3 = tot2 + shape_vec(arg)?.len();
            let tot4 = tot3 + succ;
            let mut p: Vec<usize> = (tot1..tot2).collect();
            p.extend(0..tot1);
            p.extend(tot2..tot3);
            p.extend(tot3..tot4);
            addends.push(permute::permute_dims(&ctx, &addend, &invert(&p))?);
        }
        match addends.len() {
            0 => Ok(ctx.zero()),
            1 => Ok(addends.remove(0)),
            _ => add::array_add(&ctx, addends),
        }
    }

    /// Mixed symbolic/explicit matrix derivatives, retaining matrix-valued
    /// fields where the existing public matrix API uses block containers.
    /// NDimArray inputs keep the scalar-tensor representation.
    pub fn mixed_matrix_derivative(&self, e: &Expr, x: &Expr) -> Result<Option<Expr>> {
        explicit::mixed_matrix(self, e, x)
    }

    /// `_matrix_derivative(expr, x)` (the array-expression algorithm):
    /// `convert_array_to_matrix(self.array_derive(convert_matrix_to_array(expr),
    /// x))`.
    pub fn matrix_derivative(&self, e: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let a = super::from_matrix::convert_matrix_to_array(e)?;
        let d = self.array_derive(&a, x)?;
        super::to_matrix::convert_array_to_matrix(&d)
    }

    /// `matrix_derive(expr, x)`: `_matrix_derivative`, done.
    pub fn matrix_derive(&self, e: &Expr, x: &Expr) -> Result<Option<Expr>> {
        match self.matrix_derivative(e, x)? {
            Some(r) => Ok(Some(e.context().doit(&r)?)),
            None => Ok(None),
        }
    }
}

/// Array-expression gradient with the default symbolic-only host.
pub fn array_derive(e: &Expr, x: &Expr) -> Result<Expr> {
    DerivativeEngine::new(&SymbolicBackend).array_derive(e, x)
}
pub fn matrix_derivative(e: &Expr, x: &Expr) -> Result<Option<Expr>> {
    DerivativeEngine::new(&SymbolicBackend).matrix_derivative(e, x)
}
pub fn matrix_derive(e: &Expr, x: &Expr) -> Result<Option<Expr>> {
    DerivativeEngine::new(&SymbolicBackend).matrix_derive(e, x)
}

/// Whether `e` is an operation node (for the derivative dispatch).
pub fn is_array_operation(e: &Expr) -> bool {
    is_codegen(e)
}
