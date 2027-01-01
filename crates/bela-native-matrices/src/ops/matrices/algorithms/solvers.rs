//! The linear solves that dispatch to other methods (`solve`,
//! `solve_least_squares`, `LUsolve`, `pinv`, `pinv_solve`,
//! `cramer_solve`), elementwise multiplication, the symmetry predicates
//! with callbacks and the other `MatrixBase` methods built on them.
use bela_matrix::prelude::AnalyticContext as _;
use bela_matrix::prelude::DetContext as _;
use bela_matrix::prelude::DmContext as _;
use bela_matrix::prelude::PredicatesContext as _;
use bela_matrix::prelude::ReduceContext as _;
use bela_matrix::prelude::RootContext as _;
use bela_matrix::prelude::SolveContext as _;
use bela_matrix::prelude::VectorsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::assume::{Fact, ask};
use bela_core::foreign::ExceptionKind;
use bela_core::matrix_data::DetMethod;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
use bela_core::{Error, Expr, Number};
use bela_matrix::Structure;

use super::elimination::CallbackPolicy;
use super::{
    CHOLESKY_SOLVE, GAUSS_JORDAN_SOLVE, INV, LDL_SOLVE, QR_SOLVE, call_method, matrix_method, of,
    recv, same,
};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result, exception_class};
use crate::op::{Lit, Ty, opt, pos};
use crate::{MatrixClass, Value};

const SELF: crate::op::Param = pos("self", Ty::Matrix);
const ISZERO: crate::op::Param = opt("iszerofunc", Ty::Callable, Lit::Name("_iszero"));

matrix_method!(
    MULTIPLY_ELEMENTWISE,
    "multiply_elementwise",
    &[SELF, pos("other", Ty::Matrix)],
    Ty::Matrix,
    multiply_elementwise
);
matrix_method!(
    LU_SOLVE,
    "LUsolve",
    &[SELF, pos("rhs", Ty::Matrix), ISZERO],
    Ty::Matrix,
    lu_solve
);
matrix_method!(
    SOLVE,
    "solve",
    &[
        SELF,
        pos("rhs", Ty::Matrix),
        opt("method", Ty::Any, Lit::Str("GJ"))
    ],
    Ty::Matrix,
    solve
);
matrix_method!(
    SOLVE_LEAST_SQUARES,
    "solve_least_squares",
    &[
        SELF,
        pos("rhs", Ty::Matrix),
        opt("method", Ty::Any, Lit::Str("CH"))
    ],
    Ty::Matrix,
    solve_least_squares
);
matrix_method!(
    PINV,
    "pinv",
    &[SELF, opt("method", Ty::Any, Lit::Str("RD"))],
    Ty::Matrix,
    pinv
);
matrix_method!(
    PINV_SOLVE,
    "pinv_solve",
    &[
        SELF,
        pos("B", Ty::Matrix),
        opt("arbitrary_matrix", Ty::Any, Lit::None)
    ],
    Ty::Matrix,
    pinv_solve
);
matrix_method!(
    CRAMER_SOLVE,
    "cramer_solve",
    &[
        SELF,
        pos("rhs", Ty::Matrix),
        opt("det_method", Ty::Any, Lit::Str("laplace"))
    ],
    Ty::Matrix,
    cramer_solve
);
matrix_method!(
    IS_SYMMETRIC,
    "is_symmetric",
    &[SELF, opt("simplify", Ty::Callable, Lit::Bool(true))],
    Ty::Any,
    is_symmetric
);
matrix_method!(
    IS_ANTI_SYMMETRIC,
    "is_anti_symmetric",
    &[SELF, opt("simplify", Ty::Callable, Lit::Bool(true))],
    Ty::Any,
    is_anti_symmetric
);
/// The deprecated mixin's `is_anti_symmetric`: an undecided entry counts
/// as nonzero (`all(... .is_zero)`), so the result is a `bool`.
pub static PROPERTIES_IS_ANTI_SYMMETRIC: crate::op::Op = crate::op::Op::method(
    "MatrixProperties.is_anti_symmetric",
    "sympy.matrices.common.MatrixProperties.is_anti_symmetric",
    "MatrixProperties",
    &[SELF, opt("simplify", Ty::Callable, Lit::Bool(true))],
    Ty::Any,
    is_anti_symmetric_decided,
);
matrix_method!(IS_NILPOTENT, "is_nilpotent", &[SELF], Ty::Any, is_nilpotent);
matrix_method!(
    RANK_DECOMPOSITION,
    "rank_decomposition",
    &[
        SELF,
        ISZERO,
        opt("simplify", Ty::Callable, Lit::Bool(false))
    ],
    Ty::Any,
    rank_decomposition
);
matrix_method!(
    NORMALIZED,
    "normalized",
    &[SELF, ISZERO],
    Ty::Matrix,
    normalized
);
matrix_method!(
    PROJECT,
    "project",
    &[SELF, pos("v", Ty::Matrix)],
    Ty::Matrix,
    project
);
matrix_method!(IS_SYMBOLIC, "is_symbolic", &[SELF], Ty::Any, is_symbolic);
matrix_method!(
    SUBS,
    "subs",
    &[
        SELF,
        crate::op::varargs("args", Ty::Any),
        crate::op::varkw("kwargs")
    ],
    Ty::Matrix,
    subs
);

fn shape(m: &Matrix) -> String {
    format!("({}, {})", m.rows, m.cols)
}

fn shape_error(msg: String) -> NativeError {
    crate::error::transport(MatrixError::Shape(msg))
}

/// `A.multiply(B)` of explicit matrices (the shapes checked).
fn multiply(ctx: &Ctx<'_>, a: &Matrix, b: &Matrix) -> Result<Matrix> {
    if a.cols != b.rows {
        return Err(shape_error(format!(
            "Matrix size mismatch: {} * {}.",
            shape(a),
            shape(b)
        )));
    }
    Ok(ctx.core.matrix_multiply(a, b, None))
}

/// `M.multiply_elementwise(other)`: of `classof(self, other)`.
fn multiply_elementwise(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (s, o) = (a.value(0), a.value(1));
    let (m, n) = (ctx.host.matrix(&s)?, ctx.host.matrix(&o)?);
    if (m.rows, m.cols) != (n.rows, n.cols) {
        return Err(shape_error(format!(
            "Matrix shapes must agree {} != {}",
            shape(&m),
            shape(&n)
        )));
    }
    let r = ctx.core.matrix_mul_elementwise(&m, &n);
    ctx.host.matrix_classof(ctx.core, &s, &o, r)
}

/// `M.LUsolve(rhs, iszerofunc=_iszero)`: of the class of `rhs`.
fn lu_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let rhs_v = a.value(1);
    let rhs = ctx.host.matrix(&rhs_v)?;
    if rhs.rows != m.rows {
        return Err(shape_error(
            "``M`` and ``rhs`` must have the same number of rows.".into(),
        ));
    }
    let zero = a.value(2);
    let r = ctx.core.matrix_lu_solve_with_zero(
        &m,
        &rhs,
        &mut |e, truth| super::functions::lu_zero(ctx, &zero, e, truth),
        |e| match e {
            NativeError::Core(Error::Foreign(ref f)) if f.kind() == ExceptionKind::Value => {
                crate::error::transport(MatrixError::NonInvertible(
                    "Matrix det == 0; not invertible.".into(),
                ))
            }
            e => e,
        },
    )?;
    ctx.host.matrix_like(ctx.core, &rhs_v, r)
}

/// Whether SymPy's `except ValueError` catches `e` (the matrix errors
/// derive from `ValueError`).
fn is_value_error(e: &NativeError) -> bool {
    match e {
        NativeError::Core(Error::Foreign(f)) => f.kind() == ExceptionKind::Value,
        e => matches!(
            exception_class(e),
            Some(
                "ValueError"
                    | "ShapeError"
                    | "NonSquareMatrixError"
                    | "NonInvertibleMatrixError"
                    | "NonPositiveDefiniteMatrixError"
            )
        ),
    }
}

/// The two items of a pair result (SymPy's tuple unpacking).
fn pair(ctx: &Ctx<'_>, v: Value) -> Result<(Value, Value)> {
    let items = match v {
        Value::Tuple(xs) | Value::List(xs) => xs,
        v => ctx.host.iter_items(&v, true)?.unwrap_or_default(),
    };
    let n = items.len();
    let mut it = items.into_iter();
    match (it.next(), it.next()) {
        (Some(a), Some(b)) if n == 2 => Ok((a, b)),
        _ if n > 2 => Err(NativeError::Core(Error::InvalidArgument(
            "too many values to unpack (expected 2)".into(),
        ))),
        _ => Err(NativeError::Core(Error::InvalidArgument(format!(
            "not enough values to unpack (expected 2, got {n})"
        )))),
    }
}

/// `M.solve(rhs, method='GJ')`: SymPy's dispatch to the receiver's own
/// methods.
fn solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (s, rhs, method) = (a.value(0), a.value(1), a.value(2));
    let name = ctx.string_value(&method);
    match name.as_deref() {
        Some("GJ" | "GE") => {
            let r = (|| {
                let sol = call_method(
                    ctx,
                    &GAUSS_JORDAN_SOLVE,
                    s.clone(),
                    vec![rhs.clone()],
                    vec![],
                )?;
                let (sol, params) = pair(ctx, sol)?;
                if ctx.truthy(&params)? {
                    return Err(NativeError::Core(Error::InvalidArgument(
                        "Matrix det == 0; not invertible. Try ``M.gauss_jordan_solve(rhs)`` to obtain a parametric solution.".into(),
                    )));
                }
                Ok(sol)
            })();
            match r {
                Err(e) if is_value_error(&e) => Err(crate::error::transport(
                    MatrixError::NonInvertible("Matrix det == 0; not invertible.".into()),
                )),
                r => r,
            }
        }
        Some("LU") => call_method(ctx, &LU_SOLVE, s, vec![rhs], vec![]),
        Some("CH") => call_method(ctx, &CHOLESKY_SOLVE, s, vec![rhs], vec![]),
        Some("QR") => call_method(ctx, &QR_SOLVE, s, vec![rhs], vec![]),
        Some("LDL") => call_method(ctx, &LDL_SOLVE, s, vec![rhs], vec![]),
        Some("PINV") => call_method(ctx, &PINV_SOLVE, s, vec![rhs], vec![]),
        Some("CRAMER") => call_method(ctx, &CRAMER_SOLVE, s, vec![rhs], vec![]),
        _ => {
            let inv = call_method(ctx, &INV, s.clone(), vec![], vec![("method", method)])?;
            let (i, b) = (super::matrix_of(ctx, &inv)?, ctx.host.matrix(&rhs)?);
            let r = multiply(ctx, &i, &b)?;
            ctx.host.matrix_classof(ctx.core, &s, &rhs, r)
        }
    }
}

/// `M.solve_least_squares(rhs, method='CH')`.
fn solve_least_squares(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (s, rhs, method) = (a.value(0), a.value(1), a.value(2));
    match ctx.string_value(&method).as_deref() {
        Some("CH") => call_method(ctx, &CHOLESKY_SOLVE, s, vec![rhs], vec![]),
        Some("QR") => call_method(ctx, &QR_SOLVE, s, vec![rhs], vec![]),
        Some("LDL") => call_method(ctx, &LDL_SOLVE, s, vec![rhs], vec![]),
        Some("PINV") => call_method(ctx, &PINV_SOLVE, s, vec![rhs], vec![]),
        _ => {
            // `(M.H*M).solve(M.H*rhs, method=method)`.
            let (m, b) = (ctx.host.matrix(&s)?, ctx.host.matrix(&rhs)?);
            let t = ctx.core.matrix_adjoint_checked(&m)?;
            let tm = multiply(ctx, &t, &m)?;
            let tb = multiply(ctx, &t, &b)?;
            let tm = ctx.host.matrix_like(ctx.core, &s, tm)?;
            let tb = ctx.host.matrix_classof(ctx.core, &s, &rhs, tb)?;
            call_method(ctx, &SOLVE, tm, vec![tb], vec![("method", method)])
        }
    }
}

fn is_zero_matrix(ctx: &Ctx<'_>, m: &Matrix) -> bool {
    ctx.core.matrix_structure(m, Structure::ZeroMatrix) == Some(true)
}

/// `_pinv_full_rank(M)`.
fn pinv_full_rank(ctx: &Ctx<'_>, m: &Matrix) -> Result<Matrix> {
    let h = ctx.core.matrix_adjoint_checked(m)?;
    if is_zero_matrix(ctx, m) {
        return Ok(h);
    }
    if m.rows >= m.cols {
        let inv = ctx.core.matrix_inv(&multiply(ctx, &h, m)?)?;
        multiply(ctx, &inv, &h)
    } else {
        let inv = ctx.core.matrix_inv(&multiply(ctx, m, &h)?)?;
        multiply(ctx, &h, &inv)
    }
}

/// `rank_decomposition`'s `(C, F)`, `F` with the class `rref` gives it.
fn rank_decomposition_of(
    ctx: &Ctx<'_>,
    s: &Value,
    m: &Matrix,
    zero: Value,
    simplify: Value,
) -> Result<(Matrix, Matrix, MatrixClass)> {
    let mut p = CallbackPolicy::new(ctx, zero, simplify);
    let (f, piv) = p.run(|core, p| core.matrix_rref_with(m, true, p))?;
    let rational = m.data.iter().all(|e| {
        matches!(
            e.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    });
    let fclass = if rational && ctx.host.matrix_domain_rep(s)? {
        MatrixClass::MutableDense
    } else {
        MatrixClass::Receiver
    };
    let rank = piv.len();
    let c = Matrix::new(
        m.rows,
        rank,
        (0..m.rows)
            .flat_map(|i| piv.iter().map(move |&j| (i, j)))
            .map(|(i, j)| m.get(i, j).clone())
            .collect(),
    );
    let f = Matrix::new(rank, f.cols, f.data[..rank * f.cols].to_vec());
    Ok((c, f, fclass))
}

/// `M.rank_decomposition(iszerofunc=_iszero, simplify=False)`.
fn rank_decomposition(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let (c, f, fclass) = rank_decomposition_of(ctx, &s, &m, a.value(1), a.value(2))?;
    Ok(Value::Tuple(vec![same(c), of(f, fclass)]))
}

/// `M.pinv(method='RD')`.
fn pinv(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    pinv_of(ctx, &s, &m, &a.value(1))
}

fn pinv_of(ctx: &Ctx<'_>, s: &Value, m: &Matrix, method: &Value) -> Result<Value> {
    let core = ctx.core;
    if is_zero_matrix(ctx, m) {
        return Ok(same(core.matrix_adjoint_checked(m)?));
    }
    match ctx.string_value(method).as_deref() {
        Some("RD") => {
            if let Some(v) = ctx.detached(|| core.matrix_pinv_vector(m))? {
                return Ok(same(v));
            }
            let (b, c, _) =
                rank_decomposition_of(ctx, s, m, Value::Builtin("_iszero"), Value::Bool(false))?;
            let bp = pinv_full_rank(ctx, &b)?;
            let cp = pinv_full_rank(ctx, &c)?;
            Ok(same(multiply(ctx, &cp, &bp)?))
        }
        Some("ED") => {
            let ah = core.matrix_adjoint_checked(m)?;
            let r = (|| -> Result<Matrix> {
                let tall = m.rows >= m.cols;
                let g = if tall {
                    multiply(ctx, &ah, m)?
                } else {
                    multiply(ctx, m, &ah)?
                };
                let (p, _, d) = super::eigen::diagonalize_of(ctx, &g, false, false, true)?;
                let dp = Matrix::new(
                    d.rows,
                    d.cols,
                    d.data
                        .iter()
                        .map(|x| {
                            if ask(x, Fact::Zero) == Some(true) {
                                Ok(core.zero())
                            } else {
                                core.div(&core.one(), x)
                            }
                        })
                        .collect::<bela_core::Result<Vec<_>>>()?,
                );
                let ph = core.matrix_adjoint_checked(&p)?;
                if tall {
                    multiply(ctx, &multiply(ctx, &multiply(ctx, &p, &dp)?, &ph)?, &ah)
                } else {
                    multiply(ctx, &multiply(ctx, &multiply(ctx, &ah, &p)?, &dp)?, &ph)
                }
            })();
            match r {
                Ok(x) => Ok(same(x)),
                Err(ref error) if matches!(bela_native_matrix_support::errors::source(error), Some(MatrixError::Matrix(_))) => {
                    Err(NativeError::Core(Error::NotImplemented(
                        "pinv for rank-deficient matrices where diagonalization of A.H*A fails is not supported yet.".into(),
                    )))
                }
                Err(e) => Err(e),
            }
        }
        _ => Err(NativeError::Core(Error::InvalidArgument(format!(
            "invalid pinv method {}",
            ctx.host.repr(method)?
        )))),
    }
}

/// `M.pinv_solve(B, arbitrary_matrix=None)`: the free parameters are the
/// dummies `w{i}_{j}` of `arbitrary_matrix`.
fn pinv_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (s, bv) = (a.value(0), a.value(1));
    let (m, b) = (ctx.host.matrix(&s)?, ctx.host.matrix(&bv)?);
    let core = ctx.core;
    let p = super::matrix_of(ctx, &pinv_of(ctx, &s, &m, &Value::str("RD"))?)?;
    let arb = match a.value(2) {
        Value::None => {
            let (rows, cols) = (m.cols, b.cols);
            let mut w = Vec::with_capacity(rows * cols);
            for i in 0..rows {
                for j in 0..cols {
                    w.push(core.dummy(Some(&format!("w{i}_{j}")), &[], None)?);
                }
            }
            // `A.__class__(cols, rows, w).T`
            Matrix::new(cols, rows, w).transpose()
        }
        v => ctx.host.matrix(&v)?,
    };
    let first = multiply(ctx, &p, &b)?;
    let eye = super::build(m.cols, m.cols, |i, j| {
        Ok(if i == j { core.one() } else { core.zero() })
    })?;
    let pa = multiply(ctx, &p, &m)?;
    if (eye.rows, eye.cols) != (pa.rows, pa.cols) {
        return Err(shape_error(format!(
            "Matrix size mismatch: {} + {}.",
            shape(&eye),
            shape(&pa)
        )));
    }
    let rest = multiply(ctx, &core.matrix_sub(&eye, &pa), &arb)?;
    if (first.rows, first.cols) != (rest.rows, rest.cols) {
        return Err(shape_error(format!(
            "Matrix size mismatch: {} + {}.",
            shape(&first),
            shape(&rest)
        )));
    }
    let r = core.matrix_add(&first, &rest);
    ctx.host.matrix_classof(core, &s, &bv, r)
}

/// `M.cramer_solve(rhs, det_method='laplace')` (a method name or a
/// function of the matrix).
fn cramer_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (s, rv, dm) = (a.value(0), a.value(1), a.value(2));
    let (m, rhs) = (ctx.host.matrix(&s)?, ctx.host.matrix(&rv)?);
    let core = ctx.core;
    let Some(name) = ctx.string_value(&dm) else {
        // A function of the matrix: called on matrices of the receiver's
        // class.
        let det_m = ctx.host.call(&dm, vec![s.clone()])?;
        let mut x = vec![core.zero(); rhs.rows * rhs.cols];
        for sol in 0..rhs.cols {
            for col in 0..rhs.rows {
                let mi = super::build(m.rows, m.cols, |i, j| {
                    Ok(if j == col {
                        rhs.get(i, sol).clone()
                    } else {
                        m.get(i, j).clone()
                    })
                })?;
                let mi = ctx.host.matrix_like(core, &s, mi)?;
                let d = ctx.host.call(&dm, vec![mi])?;
                let q = ctx.host.div(core, &d, &det_m)?;
                x[col * rhs.cols + sol] = ctx.convert(&q)?;
            }
        }
        return Ok(same(Matrix::new(rhs.rows, rhs.cols, x)));
    };
    if name == "bird" && !m.is_square() {
        return Err(NativeError::Core(Error::Polynomial(
            "DMShapeError: Matrix shape mismatch".into(),
        )));
    }
    let method = DetMethod::from_name(&name).ok_or_else(|| {
        NativeError::Core(Error::InvalidArgument(format!(
            "Determinant method '{name}' unrecognized"
        )))
    })?;
    let raw = matches!(name.as_str(), "bird" | "laplace");
    let r = ctx.detached(|| {
        let mut det = |x: &Matrix| {
            if raw {
                if x.rows == 0 {
                    return Ok(core.one());
                }
                core.matrix_det_method(x, method)
            } else {
                core.matrix_det(x, method)
            }
        };
        core.matrix_cramer_solve(&m, &rhs, &mut det)
    })?;
    Ok(same(r))
}

/// The callback's image: an expression (`image == 0`), with `None` and
/// Python booleans read as SymPy's code reads them.
fn symmetric_callback(ctx: &Ctx<'_>, m: &Matrix, f: &Value, sparse: bool) -> Result<bool> {
    let core = ctx.core;
    let mut err: Option<NativeError> = None;
    let mut test = |entry: &Expr| -> bela_core::Result<bool> {
        let r = (|| -> Result<bool> {
            let image = ctx.host.call(f, vec![Value::Expr(entry.clone())])?;
            Ok(match image {
                Value::None => sparse,
                Value::Bool(b) if !sparse => {
                    let _ = b;
                    false
                }
                v => {
                    if sparse {
                        match &v {
                            Value::Bool(b) => !*b,
                            Value::Int(i) => i == &bela_core::Integer::from(0),
                            _ => ctx.convert(&v)?.is_zero(),
                        }
                    } else {
                        ctx.convert(&v)? == core.zero()
                    }
                }
            })
        })();
        r.map_err(|e| {
            err = Some(e);
            Error::Runtime("callback failed".into())
        })
    };
    let r = if sparse {
        core.matrix_symmetric_sparse_with(m, &mut test)
    } else {
        core.matrix_symmetric_with(m, &mut test)
    };
    if let Some(e) = err {
        return Err(e);
    }
    Ok(r?)
}

/// `M.is_symmetric(simplify=True)`.
fn is_symmetric(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let simplify = a.value(1);
    if ctx.host.is_function(&simplify) {
        let sparse = ctx.host.matrix_is_sparse(&s);
        return Ok(Value::Bool(symmetric_callback(ctx, &m, &simplify, sparse)?));
    }
    let simplify = ctx.truthy(&simplify)?;
    Ok(super::fuzzy(
        ctx.core
            .matrix_structure(&m, Structure::Symmetric { simplify }),
    ))
}

/// `M.is_anti_symmetric(simplify=True)`.
fn is_anti_symmetric(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let simplify = a.value(1);
    if ctx.host.is_function(&simplify) {
        let mut err: Option<NativeError> = None;
        let mut read_err: Option<NativeError> = None;
        // The entries are read live: the callback may change the receiver.
        let r = ctx.core.matrix_anti_symmetric_with(
            &m,
            |i, j| match ctx.host.matrix(&s) {
                Ok(now) => Ok(now.get(i, j).clone()),
                Err(e) => {
                    read_err = Some(e);
                    Err(Error::Runtime("read failed".into()))
                }
            },
            |sum| {
                let r = (|| -> Result<Option<bool>> {
                    let image = ctx.host.call(&simplify, vec![Value::Expr(sum.clone())])?;
                    // `simpfunc(...).is_zero`
                    let Value::Expr(e) = image else {
                        return Err(NativeError::Core(Error::Attribute(format!(
                            "'{}' object has no attribute 'is_zero'",
                            ctx.host.type_name(&image)
                        ))));
                    };
                    Ok(ask(&e, Fact::Zero))
                })();
                r.map_err(|e| {
                    err = Some(e);
                    Error::Runtime("callback failed".into())
                })
            },
        );
        if let Some(e) = err.or(read_err) {
            return Err(e);
        }
        return Ok(super::fuzzy(r?));
    }
    let simplify = ctx.truthy(&simplify)?;
    Ok(super::fuzzy(ctx.core.matrix_structure(
        &m,
        Structure::AntiSymmetric { simplify },
    )))
}

fn is_anti_symmetric_decided(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = is_anti_symmetric(ctx, a)?;
    Ok(Value::Bool(matches!(r, Value::Bool(true))))
}

/// `M.is_nilpotent()`: whether the characteristic polynomial (the
/// receiver's own `charpoly`) is `x**n`.
fn is_nilpotent(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    if m.data.is_empty() {
        return Ok(Value::Bool(true));
    }
    if !m.is_square() {
        return Err(crate::error::transport(MatrixError::NonSquare(
            "Nilpotency is valid only for square matrices".into(),
        )));
    }
    let x = super::subspaces::unique_symbol(ctx, &m, &Value::str("x"))?;
    let p = call_method(
        ctx,
        &super::CHARPOLY,
        s,
        vec![Value::Expr(x.clone())],
        vec![],
    )?;
    let core = ctx.core;
    let e = match &p {
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let pv = bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            core.poly_as_expr(&pv.poly)
        }
        v => {
            let f = ctx.host.get_method(v, "as_expr")?;
            ctx.convert(&ctx.host.call_kw(&f, vec![], vec![])?)?
        }
    };
    let xn = core.pow(&x, &core.integer(m.rows as i64))?;
    Ok(Value::Bool(e == xn))
}

/// `M.normalized(iszerofunc=_iszero)`.
fn normalized(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    if m.rows != 1 && m.cols != 1 {
        return Err(shape_error(
            "A Matrix must be a vector to normalize.".into(),
        ));
    }
    let core = ctx.core;
    let norm = core.matrix_norm(&m, None)?;
    let zero = a.value(1);
    let is_zero = match zero {
        Value::Builtin("_iszero") => ask(&norm, Fact::Zero) == Some(true),
        f => {
            let v = ctx.host.call(&f, vec![Value::Expr(norm.clone())])?;
            ctx.truthy(&v)?
        }
    };
    if is_zero {
        return Ok(same(Matrix::zeros(core, m.rows, m.cols)));
    }
    let data = m
        .data
        .iter()
        .map(|e| core.div(e, &norm))
        .collect::<bela_core::Result<Vec<_>>>()?;
    Ok(same(Matrix::new(m.rows, m.cols, data)))
}

/// `M.project(v)`: `v * (M.dot(v) / v.dot(v))`.
fn project(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (s, vv) = (a.value(0), a.value(1));
    let dot = |x: &Value, y: &Value| -> Result<Value> { run_dot(ctx, x.clone(), y.clone()) };
    let v = ctx.host.matrix(&vv)?;
    // The inner product of complex vectors conjugates one of them.
    let conjugated = v.data.iter().map(|x| ctx.core.conjugate_(x)).collect();
    let conjugated = Matrix::new(v.rows, v.cols, conjugated);
    let conjugated = ctx.host.matrix_like(ctx.core, &vv, conjugated)?;
    let num = dot(&s, &conjugated)?;
    let den = dot(&vv, &conjugated)?;
    let q = ctx.host.div(ctx.core, &num, &den)?;
    let q = ctx.convert(&q)?;
    let r = ctx.core.matrix_scalar_mul(&v, &q, false);
    ctx.host.matrix_like(ctx.core, &vv, r)
}

fn run_dot(ctx: &Ctx<'_>, x: Value, y: Value) -> Result<Value> {
    super::run_op(ctx, &super::DOT, vec![x, y], vec![])
}

/// `M.is_symbolic()`: `self.has(Symbol)`.
fn is_symbolic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let _ = ctx;
    Ok(Value::Bool(
        bela_core::traverse::post_order(&m.data)
            .iter()
            .any(|e| matches!(e.node(), bela_core::Node::Symbol(_))),
    ))
}

/// `M.subs(*args, **kwargs)`: `subs` of each entry (a single iterable that
/// is not a mapping, set or sequence is read as a list of pairs).
fn subs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let m = ctx.host.matrix(&s)?;
    let mut args = a.varargs.clone();
    if args.len() == 1
        && matches!(args[0], Value::Foreign(_))
        && let Some(crate::context::Items::Sequence(xs)) = ctx.host.items(&args[0])?
    {
        args = vec![Value::List(xs)];
    }
    let kw: Vec<(&str, Value)> = a
        .varkw
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let pre = bela_native_matrix_support::parallel::subs_images(ctx, &m.data, &args, &kw)?;
    let data = m
        .data
        .iter()
        .map(|e| {
            if let Some(x) = pre.as_ref().and_then(|p| p.get(e)) {
                return Ok(x.clone());
            }
            let mut pos = vec![Value::Expr(e.clone())];
            pos.extend(args.iter().cloned());
            let r = super::run_op(ctx, &crate::ops::basic::SUBS, pos, kw.clone())?;
            ctx.convert(&r)
        })
        .collect::<Result<Vec<_>>>()?;
    ctx.host
        .matrix_like(ctx.core, &s, Matrix::new(m.rows, m.cols, data))
}
