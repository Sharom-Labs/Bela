//! The eigenvalue methods (`sympy.matrices.eigen`): eigenvalues,
//! eigenvectors, diagonalization, Jordan forms and the singular value
//! decomposition, with SymPy's `simplify` and Float handling around the
//! engine's algorithms.
use bela_matrix::prelude::AnalyticContext as _;
use bela_matrix::prelude::DmContext as _;
use bela_matrix::prelude::EigenContext as _;
use bela_matrix::prelude::EigenMpmathContext as _;
use bela_matrix::prelude::JordanContext as _;
use bela_matrix::prelude::PredicatesContext as _;
use bela_matrix::prelude::SolveContext as _;
use bela_matrix::prelude::VectorsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use bela_core::Error;
use bela_core::Expr;
use bela_core::Number;
use bela_core::assume::{Fact, ask};
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
use bela_matrix::Eigenvals;
use bela_matrix::Structure;
use bela_polytools::roots::RootsOpts;

use super::{has_float, matrix_method, of, recv, run_op, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Ty, kwonly, opt, pos, varkw};
use crate::{MatrixClass, Value};

const SELF: crate::op::Param = pos("self", Ty::Matrix);
const ISZERO: crate::op::Param = opt("iszerofunc", Ty::Callable, Lit::Name("_iszero"));

matrix_method!(
    EIGENVALS,
    "eigenvals",
    &[
        SELF,
        opt("error_when_incomplete", Ty::Truthy, Lit::Bool(true)),
        kwonly("simplify", Ty::Callable, Lit::Bool(false)),
        kwonly("multiple", Ty::Truthy, Lit::Bool(false)),
        kwonly("rational", Ty::Truthy, Lit::Bool(false)),
        varkw("flags"),
    ],
    Ty::Any,
    eigenvals
);
matrix_method!(
    EIGENVECTS,
    "eigenvects",
    &[
        SELF,
        opt("error_when_incomplete", Ty::Truthy, Lit::Bool(true)),
        ISZERO,
        kwonly("chop", Ty::Any, Lit::Bool(false)),
        varkw("flags"),
    ],
    Ty::Any,
    eigenvects
);
matrix_method!(
    LEFT_EIGENVECTS,
    "left_eigenvects",
    &[SELF, varkw("flags")],
    Ty::Any,
    left_eigenvects
);
matrix_method!(
    IS_DIAGONALIZABLE,
    "is_diagonalizable",
    &[
        SELF,
        opt("reals_only", Ty::Truthy, Lit::Bool(false)),
        varkw("kwargs"),
    ],
    Ty::Any,
    is_diagonalizable
);
matrix_method!(
    DIAGONALIZE,
    "diagonalize",
    &[
        SELF,
        opt("reals_only", Ty::Truthy, Lit::Bool(false)),
        opt("sort", Ty::Truthy, Lit::Bool(false)),
        opt("normalize", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    diagonalize
);
matrix_method!(
    JORDAN_FORM,
    "jordan_form",
    &[
        SELF,
        opt("calc_transform", Ty::Truthy, Lit::Bool(true)),
        kwonly("chop", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    jordan_form
);
matrix_method!(
    SINGULAR_VALUE_DECOMPOSITION,
    "singular_value_decomposition",
    &[SELF],
    Ty::Any,
    singular_value_decomposition
);

/// The `roots` options among `flags` (the others bela does not support).
fn roots_flags(ctx: &Ctx<'_>, flags: &[(String, Value)]) -> Result<RootsOpts> {
    let mut o = RootsOpts {
        auto: true,
        cubics: true,
        trig: false,
        quartics: true,
        quintics: false,
    };
    let mut extra: Vec<&str> = vec![];
    for (k, v) in flags {
        let b = ctx.truthy(v);
        match k.as_str() {
            "auto" => o.auto = b?,
            "cubics" => o.cubics = b?,
            "trig" => o.trig = b?,
            "quartics" => o.quartics = b?,
            "quintics" => o.quintics = b?,
            k => extra.push(k),
        }
    }
    if !extra.is_empty() {
        // `roots(..., **flags)` builds a `Poly` with the other flags: an
        // unknown option is SymPy's `OptionError`.
        let rest: Vec<(String, Value)> = flags
            .iter()
            .filter(|(k, _)| extra.contains(&k.as_str()))
            .cloned()
            .collect();
        crate::ops::polys::options::Options::build(ctx, &[], &rest)?;
        extra.sort_unstable();
        let shown: Vec<String> = extra.iter().map(|k| format!("'{k}'")).collect();
        return Err(NativeError::Core(Error::NotImplemented(format!(
            "roots with options [{}]",
            shown.join(", ")
        ))));
    }
    Ok(o)
}

/// An eigenvalue as SymPy returns it (an integer root of a rational
/// characteristic polynomial found by `roots` stays a Python `int`).
fn root_value(e: Expr, literal: bool) -> Value {
    if literal && let Some(Number::Integer(i)) = e.as_number() {
        return Value::Int(i.clone());
    }
    Value::Expr(e)
}

/// `_simplify(e)` (the table's `simplify`), or the callback `f(e)`.
fn simplified(ctx: &Ctx<'_>, f: Option<&Value>, v: Value) -> Result<Value> {
    match f {
        Some(f) => ctx.host.call(f, vec![v]),
        None => bela_core::ext::simplify::for_engine(|| {
            let simplify = &bela_native_matrix_support::parallel::refs::SIMPLIFY;
            run_op(ctx, simplify, vec![v], vec![])
        }),
    }
}

/// `M.eigenvals(error_when_incomplete=True, *, simplify=False,
/// multiple=False, rational=False, **flags)`.
fn eigenvals(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let error_when_incomplete = a.truthy(ctx, 1)?;
    let simplify = a.value(2);
    let multiple = a.truthy(ctx, 3)?;
    let rational = a.truthy(ctx, 4)?;
    let opts = roots_flags(ctx, &a.varkw)?;
    let core = ctx.core;
    let (r, kinds) = ctx.detached(|| {
        core.matrix_eigenvals_tagged(&m, multiple, error_when_incomplete, rational, opts)
    })?;
    // The values are simplified, but not those computed by mpmath.
    let simplify =
        ctx.truthy(&simplify)? && !m.data.is_empty() && !core.matrix_eig_by_mpmath_pub(&m);
    let f = if ctx.host.is_function(&simplify_value(a)) {
        Some(simplify_value(a))
    } else {
        None
    };
    Ok(match r {
        Eigenvals::List(v) => {
            let mut out = Vec::with_capacity(v.len());
            for (e, lit) in v.into_iter().zip(kinds) {
                let x = root_value(e, lit);
                out.push(if simplify {
                    simplified(ctx, f.as_ref(), x)?
                } else {
                    x
                });
            }
            Value::List(out)
        }
        Eigenvals::Dict(d) => {
            let mut out: Vec<(Value, Value)> = Vec::with_capacity(d.len());
            for ((e, k), lit) in d.into_iter().zip(kinds) {
                let x = root_value(e, lit);
                let x = if simplify {
                    simplified(ctx, f.as_ref(), x)?
                } else {
                    x
                };
                let k = Value::int(k as i64);
                // `{f(k): v ...}`: equal simplified keys collapse.
                match out.iter_mut().find(|(y, _)| same_key(y, &x)) {
                    Some(slot) => slot.1 = k,
                    None => out.push((x, k)),
                }
            }
            Value::Dict(out)
        }
    })
}

fn simplify_value(a: &Args) -> Value {
    a.value(2)
}

fn same_key(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Expr(x), Value::Expr(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Int(i), Value::Expr(e)) | (Value::Expr(e), Value::Int(i)) => {
            matches!(e.as_number(), Some(Number::Integer(j)) if j == i)
        }
        _ => false,
    }
}

/// One `(value, multiplicity, basis)` of `eigenvects`, the vectors with
/// their class.
type Vects = Vec<(Value, usize, Vec<(Matrix, MatrixClass)>)>;

fn vects_value(v: Vects) -> Value {
    Value::List(
        v.into_iter()
            .map(|(val, k, basis)| {
                Value::Tuple(vec![
                    val,
                    Value::int(k as i64),
                    Value::List(basis.into_iter().map(|(m, c)| of(m, c)).collect()),
                ])
            })
            .collect(),
    )
}

fn non_square_message(m: &Matrix) -> Result<String> {
    Ok(format!(
        "{} must be a square matrix.",
        of(m.clone(), MatrixClass::MutableDense).py_str()?
    ))
}

/// SymPy's `_eigenvects` over the explicit matrix `m`.
fn eigenvects_of(
    ctx: &Ctx<'_>,
    m: &Matrix,
    chop: &Value,
    flags: &[(String, Value)],
) -> Result<Vects> {
    let flag = |name: &str| {
        flags
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    let simplify_flag = flag("simplify");
    let simplify = match &simplify_flag {
        Some(v) => ctx.truthy(v)?,
        None => true,
    };
    let primitive = match &simplify_flag {
        Some(v) => ctx.truthy(v)?,
        None => false,
    };
    if let Some(v) = &simplify_flag
        && ctx.host.is_function(v)
    {
        return Err(NativeError::Core(Error::NotImplemented(
            "eigenvects with a custom simplify".into(),
        )));
    }
    let core = ctx.core;
    // Before any shape check, as SymPy (mpmath's errors for non-square).
    if core.matrix_eig_by_mpmath_pub(m) {
        let r = ctx.detached(|| core.matrix_eigenvects_mpmath(m))?;
        return Ok(r
            .into_iter()
            .map(|(v, k, basis)| {
                let basis = basis
                    .into_iter()
                    .map(|b| (b, MatrixClass::ImmutableDense))
                    .collect();
                (Value::Expr(v), k, basis)
            })
            .collect());
    }
    let floats = has_float(m);
    let exact;
    let mm = if floats {
        let opts = bela_core::build::simplification_options::NsimplifyOpts {
            rational: Some(true),
            ..Default::default()
        };
        let data = m
            .data
            .iter()
            .map(|x| core.nsimplify(x, &opts))
            .collect::<bela_core::Result<Vec<_>>>()?;
        exact = Matrix::new(m.rows, m.cols, data);
        &exact
    } else {
        m
    };
    if !mm.is_square() {
        // DomainMatrix raises, unless the entries need EX (not just an
        // algebraic field), when eigenvals does.
        if core.matrix_eigenvects_uses_expr_domain(mm)? {
            return Err(crate::error::transport(MatrixError::NonSquare(
                non_square_message(mm)?,
            )));
        }
        return Err(NativeError::Core(Error::Polynomial(
            "DMNonSquareMatrixError: not square".into(),
        )));
    }
    let r = ctx.detached(|| core.matrix_eigenvects(mm))?;
    let mut ret: Vects = Vec::with_capacity(r.len());
    for (val, k, basis) in r {
        let mut vs = Vec::with_capacity(basis.len());
        for v in basis {
            let v = if primitive {
                let g = run_op(
                    ctx,
                    &crate::ops::polys::GCD,
                    vec![Value::List(
                        v.data.iter().cloned().map(Value::Expr).collect(),
                    )],
                    vec![],
                )?;
                let g = ctx.convert(&g)?;
                let inv = core.div(&core.one(), &g)?;
                let scaled = core.matrix_scalar_mul(&v, &inv, false);
                if simplify {
                    map_entries(&scaled, |e| {
                        let s = simplified(ctx, None, Value::Expr(e.clone()))?;
                        ctx.convert(&s)
                    })?
                } else {
                    scaled
                }
            } else {
                v
            };
            vs.push(v);
        }
        let (val, vs) = if floats {
            let ev = |e: &Expr| -> Result<Expr> {
                let r = run_op(
                    ctx,
                    &crate::ops::basic::EVALF,
                    vec![Value::Expr(e.clone())],
                    vec![("chop", chop.clone())],
                )?;
                ctx.convert(&r)
            };
            let val = ev(&val)?;
            let vs = vs
                .iter()
                .map(|v| map_entries(v, &ev))
                .collect::<Result<Vec<_>>>()?;
            (val, vs)
        } else {
            (val, vs)
        };
        ret.push((
            Value::Expr(val),
            k,
            vs.into_iter().map(|v| (v, MatrixClass::Receiver)).collect(),
        ));
    }
    Ok(ret)
}

fn map_entries(m: &Matrix, mut f: impl FnMut(&Expr) -> Result<Expr>) -> Result<Matrix> {
    let data = m.data.iter().map(&mut f).collect::<Result<Vec<_>>>()?;
    Ok(Matrix::new(m.rows, m.cols, data))
}

/// `M.eigenvects(error_when_incomplete=True, iszerofunc=_iszero, *,
/// chop=False, **flags)`.
fn eigenvects(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(vects_value(eigenvects_of(ctx, &m, &a.value(3), &a.varkw)?))
}

/// `M.left_eigenvects(**flags)`: the eigenvectors of the transpose,
/// transposed.
fn left_eigenvects(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?.transpose();
    let mut chop = Value::Bool(false);
    let mut flags = vec![];
    for (k, v) in &a.varkw {
        match k.as_str() {
            "chop" => chop = v.clone(),
            "error_when_incomplete" | "iszerofunc" => {}
            _ => flags.push((k.clone(), v.clone())),
        }
    }
    let r = eigenvects_of(ctx, &m, &chop, &flags)?;
    Ok(vects_value(
        r.into_iter()
            .map(|(val, k, basis)| {
                (
                    val,
                    k,
                    basis.into_iter().map(|(v, c)| (v.transpose(), c)).collect(),
                )
            })
            .collect(),
    ))
}

/// `_is_diagonalizable_with_eigen(M, reals_only)`.
fn diagonalizable_with_eigen(ctx: &Ctx<'_>, m: &Matrix, reals_only: bool) -> Result<(bool, Vects)> {
    if !m.is_square() {
        return Ok((false, vec![]));
    }
    let flags = vec![("simplify".to_string(), Value::Bool(true))];
    let vecs = eigenvects_of(ctx, m, &Value::Bool(false), &flags)?;
    for (val, k, basis) in &vecs {
        if reals_only {
            let real = match val {
                Value::Expr(e) => ask(e, Fact::Real) == Some(true),
                _ => true,
            };
            if !real {
                return Ok((false, vecs));
            }
        }
        if *k != basis.len() {
            return Ok((false, vecs));
        }
    }
    Ok((true, vecs))
}

/// `M.is_diagonalizable(reals_only=False, **kwargs)`.
fn is_diagonalizable(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let reals_only = a.truthy(ctx, 1)?;
    if !m.is_square() {
        return Ok(Value::Bool(false));
    }
    let core = ctx.core;
    if m.data.iter().all(|e| ask(e, Fact::Real) == Some(true))
        && core.matrix_structure(&m, Structure::Symmetric { simplify: true }) == Some(true)
    {
        return Ok(Value::Bool(true));
    }
    if m.data.iter().all(|e| ask(e, Fact::Complex) == Some(true))
        && core.matrix_structure(&m, Structure::Hermitian) == Some(true)
    {
        return Ok(Value::Bool(true));
    }
    Ok(Value::Bool(
        diagonalizable_with_eigen(ctx, &m, reals_only)?.0,
    ))
}

/// `(P, D)` of `M.diagonalize(...)`, the columns of `P` with their class.
pub fn diagonalize_of(
    ctx: &Ctx<'_>,
    m: &Matrix,
    reals_only: bool,
    sort: bool,
    normalize: bool,
) -> Result<(Matrix, MatrixClass, Matrix)> {
    if !m.is_square() {
        return Err(crate::error::transport(MatrixError::NonSquare(
            String::new(),
        )));
    }
    let (ok, mut vecs) = diagonalizable_with_eigen(ctx, m, reals_only)?;
    if !ok {
        return Err(crate::error::transport(MatrixError::Matrix(
            "Matrix is not diagonalizable".into(),
        )));
    }
    let core = ctx.core;
    if sort {
        // SymPy sorts the (value, multiplicity, basis) tuples, whose keys
        // differ in their (distinct) values.
        let mut keyed = vecs
            .into_iter()
            .map(|t| {
                let e = ctx.convert(&t.0)?;
                Ok((bela_core::order::sort_key(&e), t))
            })
            .collect::<Result<Vec<_>>>()?;
        keyed.sort_by(|x, y| x.0.cmp(&y.0));
        vecs = keyed.into_iter().map(|(_, t)| t).collect();
    }
    let mut cols: Vec<Matrix> = vec![];
    let mut class = MatrixClass::Receiver;
    let mut diagonal: Vec<Expr> = vec![];
    for (val, k, basis) in vecs {
        let val = ctx.convert(&val)?;
        diagonal.extend(std::iter::repeat_n(val, k));
        for (v, c) in basis {
            if cols.is_empty() {
                class = c;
            }
            cols.push(v);
        }
    }
    if normalize {
        cols = cols
            .into_iter()
            .map(|v| {
                let n = core.matrix_norm(&v, None)?;
                let inv = core.div(&core.one(), &n)?;
                Ok(core.matrix_scalar_mul(&v, &inv, false))
            })
            .collect::<Result<Vec<_>>>()?;
    }
    let p = if cols.is_empty() {
        Matrix::new(0, 0, vec![])
    } else {
        let rows = cols[0].rows;
        let mut data = vec![core.zero(); rows * cols.len()];
        for (j, c) in cols.iter().enumerate() {
            for i in 0..rows {
                data[i * cols.len() + j] = c.get(i, 0).clone();
            }
        }
        Matrix::new(rows, cols.len(), data)
    };
    let n = diagonal.len();
    let mut d = vec![core.zero(); n * n];
    for (i, v) in diagonal.into_iter().enumerate() {
        d[i * n + i] = v;
    }
    Ok((p, class, Matrix::new(n, n, d)))
}

/// `M.diagonalize(reals_only=False, sort=False, normalize=False)`.
fn diagonalize(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let (p, class, d) = diagonalize_of(
        ctx,
        &m,
        a.truthy(ctx, 1)?,
        a.truthy(ctx, 2)?,
        a.truthy(ctx, 3)?,
    )?;
    Ok(Value::Tuple(vec![of(p, class), same(d)]))
}

/// `M.jordan_form(calc_transform=True, *, chop=False)`.
fn jordan_form(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let calc = a.truthy(ctx, 1)?;
    let chop = if a.truthy(ctx, 2)? {
        bela_core::Chop::On
    } else {
        bela_core::Chop::Off
    };
    let core = ctx.core;
    let (p, j) = ctx.detached(|| core.matrix_jordan_form_chop(&m, calc, chop))?;
    let j = same(j);
    let Some(p) = p.filter(|_| calc) else {
        return Ok(j);
    };
    // With Floats, SymPy's `restore_floats` gives the pair as a list.
    if has_float(&m) {
        return Ok(Value::List(vec![same(p), j]));
    }
    Ok(Value::Tuple(vec![same(p), j]))
}

/// `M.singular_value_decomposition()`: `(U, S, V)` from the
/// diagonalization of `A.H*A` (or `A*A.H`) and QR decompositions.
fn singular_value_decomposition(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let core = ctx.core;
    let ah = core.matrix_adjoint_checked(&m)?;
    let tall = m.rows >= m.cols;
    let gram = if tall {
        core.matrix_mul(&ah, &m)
    } else {
        core.matrix_mul(&m, &ah)
    };
    let (vu, _, s) = diagonalize_of(ctx, &gram, false, false, false)?;
    let ranked: Vec<usize> = (0..s.rows)
        .filter(|&i| ask(s.get(i, i), Fact::Zero) != Some(true))
        .collect();
    let picked = Matrix::new(
        vu.rows,
        ranked.len(),
        (0..vu.rows)
            .flat_map(|i| ranked.iter().map(move |&j| (i, j)))
            .map(|(i, j)| vu.get(i, j).clone())
            .collect(),
    );
    let n = ranked.len();
    let mut sd = vec![core.zero(); n * n];
    for (k, &i) in ranked.iter().enumerate() {
        sd[k * n + k] = core.sqrt(s.get(i, i))?;
    }
    let sm = Matrix::new(n, n, sd);
    let (q, _) = core.matrix_qr_named(&picked, true, "MutableDenseMatrix")?;
    let sinv = core.matrix_inv(&sm)?;
    let other = if tall {
        core.matrix_mul(&core.matrix_mul(&m, &q), &sinv)
    } else {
        core.matrix_mul(&core.matrix_mul(&ah, &q), &sinv)
    };
    let (u, v) = if tall { (other, q) } else { (q, other) };
    Ok(Value::Tuple(vec![same(u), same(sm), same(v)]))
}
