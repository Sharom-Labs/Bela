//! Matrix expressions (`sympy.matrices.expressions`): the classes' `doit`,
//! `MatrixExpr`'s `inv`/`det`/`as_explicit`/`transpose`/`conjugate`/
//! `adjoint`/`inverse`, `MatMul.expand`/`MatAdd.expand`, and the functions
//! `trace`, `det`, `transpose`, `block_collapse`, `kronecker_product`,
//! `hadamard_product`, `hadamard_power`. Each is one call into
//! `bela_matrices::expressions`, under the host's
//! `global_assumptions` (a block determinant asks whether a block is
//! invertible).
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

use bela_core::Expr;
use bela_matrices::expressions::blockcollapse;
use bela_matrices::expressions::doit;
use bela_matrices::expressions::hadamard;
use bela_matrices::expressions::kronecker;
use bela_matrices::expressions::{self as mx};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Kernel, Lit, Op, Param, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

const SELF: Param = pos("self", Ty::Basic);
const HINTS: &[Param] = &[SELF, varkw("hints")];

const fn method(
    name: &'static str,
    sympy: &'static str,
    class: &'static str,
    params: &'static [Param],
    k: Kernel,
) -> Op {
    Op::method(name, sympy, class, params, Ty::Any, k)
}

/// `Class.doit` statics of the matrix expression classes.
macro_rules! doits {
    ($($stat:ident = $class:literal, $module:literal, $params:expr, $kernel:ident;)*) => {
        $(
            pub static $stat: Op = method(
                concat!($class, ".doit"),
                concat!("sympy.matrices.expressions.", $module, ".", $class, ".doit"),
                $class,
                $params,
                $kernel,
            );
        )*
    };
}

doits! {
    MATRIXEXPR_DOIT = "MatrixExpr", "matexpr", HINTS, matexpr_doit;
    MATRIXELEMENT_DOIT = "MatrixElement", "matexpr", HINTS, matexpr_doit;
    ELEMENTWISE_DOIT = "ElementwiseApplyFunction", "applyfunc", HINTS, matexpr_doit;
    MATPOW_DOIT = "MatPow", "matpow", HINTS, matexpr_doit;
    MATMUL_DOIT = "MatMul", "matmul", HINTS, matexpr_doit;
    MATADD_DOIT = "MatAdd", "matadd", HINTS, matexpr_doit;
    TRANSPOSE_DOIT = "Transpose", "transpose", HINTS, matexpr_doit;
    ADJOINT_DOIT = "Adjoint", "adjoint", HINTS, matexpr_doit;
    HADAMARDPRODUCT_DOIT = "HadamardProduct", "hadamard", HINTS, matexpr_doit;
    KRONECKERPRODUCT_DOIT = "KroneckerProduct", "kronecker", HINTS, matexpr_doit;
    PERMUTATIONMATRIX_DOIT = "PermutationMatrix", "permutation", HINTS, matexpr_doit;
    DIAGMATRIX_DOIT = "DiagMatrix", "diagonal", HINTS, matexpr_doit;
    ONEMATRIX_DOIT = "OneMatrix", "special", HINTS, matexpr_doit;
    MATRIXPERMUTE_DOIT = "MatrixPermute", "permutation",
        &[SELF, opt("deep", Ty::Any, Lit::Bool(true)), varkw("hints")], permute_doit;
    INVERSE_DOIT = "Inverse", "inverse", HINTS, inverse_doit;
    TRACE_DOIT = "Trace", "trace", HINTS, deep_doit;
    DETERMINANT_DOIT = "Determinant", "determinant", HINTS, deep_doit;
    PERMANENT_DOIT = "Permanent", "determinant",
        &[SELF, opt("expand", Ty::Any, Lit::Bool(false)), varkw("hints")], shallow_doit;
    DOTPRODUCT_DOIT = "DotProduct", "dotproduct",
        &[SELF, opt("expand", Ty::Any, Lit::Bool(false)), varkw("hints")], dotproduct_doit;
}

/// `MatrixExpr.<name>(self)` statics.
macro_rules! matexpr_methods {
    ($($stat:ident = $name:literal, $kernel:ident;)*) => {
        $(
            pub static $stat: Op = method(
                concat!("MatrixExpr.", $name),
                concat!("sympy.matrices.expressions.matexpr.MatrixExpr.", $name),
                "MatrixExpr",
                &[SELF],
                $kernel,
            );
        )*
    };
}

matexpr_methods! {
    MATRIXEXPR_INV = "inv", inverse;
    MATRIXEXPR_INVERSE = "inverse", inverse;
    MATRIXEXPR_DET = "det", det_method;
    MATRIXEXPR_AS_EXPLICIT = "as_explicit", as_explicit;
    MATRIXEXPR_TRANSPOSE = "transpose", transpose_method;
    MATRIXEXPR_CONJUGATE = "conjugate", conjugate;
    MATRIXEXPR_ADJOINT = "adjoint", adjoint;
}

pub static MATMUL_EXPAND: Op = method(
    "MatMul.expand",
    "sympy.matrices.expressions.matmul.MatMul.expand",
    "MatMul",
    &[SELF, varkw("kwargs")],
    expand,
);
pub static MATADD_EXPAND: Op = method(
    "MatAdd.expand",
    "sympy.matrices.expressions.matadd.MatAdd.expand",
    "MatAdd",
    &[SELF, varkw("kwargs")],
    expand,
);

pub static TRACE_FN: Op = Op::function(
    "trace",
    "sympy.matrices.expressions.trace.trace",
    &[pos("expr", Ty::Expr)],
    Ty::Any,
    trace,
);
pub static DET_FN: Op = Op::function(
    "det",
    "sympy.matrices.expressions.determinant.det",
    &[pos("matexpr", Ty::Expr)],
    Ty::Any,
    det,
);
pub static TRANSPOSE_FN: Op = Op::function(
    "transpose",
    "sympy.matrices.expressions.transpose.transpose",
    &[pos("expr", Ty::Basic)],
    Ty::Any,
    transpose,
);
pub static BLOCK_COLLAPSE: Op = Op::function(
    "block_collapse",
    "sympy.matrices.expressions.blockmatrix.block_collapse",
    &[pos("expr", Ty::Basic)],
    Ty::Any,
    block_collapse,
);
pub static KRONECKER_PRODUCT: Op = Op::function(
    "kronecker_product",
    "sympy.matrices.expressions.kronecker.kronecker_product",
    &[varargs("matrices", Ty::Expr)],
    Ty::Any,
    kronecker_product,
);
pub static HADAMARD_PRODUCT: Op = Op::function(
    "hadamard_product",
    "sympy.matrices.expressions.hadamard.hadamard_product",
    &[varargs("matrices", Ty::Expr)],
    Ty::Any,
    hadamard_product,
);
pub static HADAMARD_POWER: Op = Op::function(
    "hadamard_power",
    "sympy.matrices.expressions.hadamard.hadamard_power",
    &[pos("base", Ty::Expr), pos("exp", Ty::Expr)],
    Ty::Any,
    hadamard_power,
);

/// `f()` under the host's global assumptions.
fn global<T>(ctx: &Ctx<'_>, f: impl FnOnce() -> bela_core::Result<T>) -> Result<T> {
    let g = ctx.host.global_assumptions()?;
    Ok(blockcollapse::with_global(&g, f)?)
}

fn ex(v: Expr) -> Value {
    Value::Expr(v)
}

/// The hint `name` of `**hints`, if given.
fn hint(a: &Args, name: &str) -> Option<Value> {
    a.varkw
        .iter()
        .rev()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.clone())
}

/// `doit(deep=hints.get('deep', True))` with `inv_expand` (`Inverse`s
/// kept when it equals `False`).
fn run_doit(ctx: &Ctx<'_>, e: &Expr, deep: bool, inv_expand: bool) -> Result<Value> {
    let g = ctx.host.global_assumptions()?;
    let r = doit::with_inv_expand(inv_expand, || {
        blockcollapse::with_global(&g, || doit::doit(e, deep))
    })?;
    Ok(ex(r))
}

fn deep_hint(ctx: &Ctx<'_>, a: &Args) -> Result<bool> {
    hint(a, "deep").map_or(Ok(true), |v| ctx.truthy(&v))
}

fn matexpr_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    let deep = deep_hint(ctx, a)?;
    let inv_expand = match hint(a, "inv_expand") {
        Some(v) => !ctx.host.eq_bool(&v, false)?,
        None => true,
    };
    run_doit(ctx, &e, deep, inv_expand)
}

/// `MatrixPermute.doit(deep=True, **hints)`.
fn permute_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    let deep = a.truthy(ctx, 1)?;
    let inv_expand = match hint(a, "inv_expand") {
        Some(v) => !ctx.host.eq_bool(&v, false)?,
        None => true,
    };
    run_doit(ctx, &e, deep, inv_expand)
}

/// `Inverse.doit(**hints)`: itself when `inv_expand is False`.
fn inverse_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if matches!(hint(a, "inv_expand"), Some(Value::Bool(false))) {
        return Ok(a.value(0));
    }
    let e = a.expr(ctx, 0)?;
    let deep = deep_hint(ctx, a)?;
    run_doit(ctx, &e, deep, true)
}

fn deep_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    let deep = deep_hint(ctx, a)?;
    run_doit(ctx, &e, deep, true)
}

fn shallow_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    run_doit(ctx, &e, false, true)
}

fn dotproduct_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || mx::dotproduct_doit(&e)).map(ex)
}

fn inverse(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || doit::inverse(&e)).map(ex)
}

fn det_method(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || mx::determinant::det(&e)).map(ex)
}

fn as_explicit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || mx::matexpr::as_explicit(&e)).map(ex)
}

fn transpose_method(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || doit::transpose(&e)).map(ex)
}

fn conjugate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || doit::conjugate(&e)).map(ex)
}

fn adjoint(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || doit::adjoint(&e)).map(ex)
}

/// `expand(**kwargs)`: the `kroneckerproduct` hint expands Kronecker
/// products too.
fn expand(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    let kron = match hint(a, "kroneckerproduct") {
        Some(v) => ctx.truthy(&v)?,
        None => false,
    };
    Ok(ex(mx::expand::expand(&e, kron)?))
}

fn trace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || mx::trace::trace(&e)).map(ex)
}

fn det(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || mx::determinant::det(&e)).map(ex)
}

fn transpose(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || doit::transpose(&e)).map(ex)
}

fn block_collapse(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    global(ctx, || blockcollapse::block_collapse(&e)).map(ex)
}

fn kronecker_product(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let xs = a.varargs_exprs(ctx)?;
    Ok(ex(kronecker::kronecker_product(ctx.core, xs)?))
}

fn hadamard_product(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let xs = a.varargs_exprs(ctx)?;
    Ok(ex(hadamard::hadamard_product(ctx.core, xs)?))
}

fn hadamard_power(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (b, e) = (a.expr(ctx, 0)?, a.expr(ctx, 1)?);
    Ok(ex(hadamard::hadamard_power(ctx.core, &b, &e)?))
}

pub static TRACE_AS_EXPLICIT: Op = method(
    "Trace.as_explicit",
    "sympy.matrices.expressions.trace.Trace.as_explicit",
    "Trace",
    &[SELF],
    trace_as_explicit,
);
pub static DIAGMATRIX_AS_EXPLICIT: Op = method(
    "DiagMatrix.as_explicit",
    "sympy.matrices.expressions.diagonal.DiagMatrix.as_explicit",
    "DiagMatrix",
    &[SELF],
    diagmatrix_as_explicit,
);
pub static ONEMATRIX_AS_EXPLICIT: Op = Op::alias(
    &MATRIXEXPR_AS_EXPLICIT,
    "OneMatrix.as_explicit",
    "sympy.matrices.expressions.special.OneMatrix.as_explicit",
    "OneMatrix",
);

/// `Trace(A).as_explicit()`: `trace(A.as_explicit())`.
fn trace_as_explicit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    if !mx::is(&e, mx::MatClass::Trace) {
        // Another receiver by name (C): its own `as_explicit`, none on a
        // scalar.
        if mx::is_matrix(&e) {
            return global(ctx, || mx::matexpr::as_explicit(&e)).map(ex);
        }
        return Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute 'as_explicit'",
            bela_core::order::class_name(&e)
        ))
        .into());
    }
    let arg = e.args()[0].clone();
    global(ctx, || mx::trace::trace(&mx::matexpr::as_explicit(&arg)?)).map(ex)
}

/// `DiagMatrix(v).as_explicit()`: a `MutableDenseMatrix`.
fn diagmatrix_as_explicit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    let m = global(ctx, || mx::matexpr::as_explicit(&e))?;
    let m = bela_core::matrix_node::to_matrix(&m)?;
    Ok(matrix_owner::values::from_arc(std::sync::Arc::new((
        m,
        matrix_owner::MatrixClass::MutableDense,
    ))))
}
