//! `sympy.polys.matrices`: `DM` and `DomainMatrix`'s constructors and
//! format conversions over [`Value::DomainMatrix`] values (a host's
//! `DomainMatrix` object is read through
//! [`Host::domain_matrix`](crate::Host::domain_matrix)).
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::DomainsContext as _;
use bela_polytools::prelude::OptionsConstructContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::collections::BTreeMap;
use std::sync::Arc;

use bela_core::{Error, Number, matrix_data::Matrix};
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{DMError, DMat, Rep, SMat, SRow};

use crate::bind::Args;
use crate::context::Ctx;
use crate::elements;
use crate::error::{NativeError, Result};
use crate::op::{Kernel, Op, Param, Ty, pos};
use crate::value::Value;

use super::domains::{dom, perr};

pub static DM: Op = Op::function(
    "DM",
    "sympy.polys.matrices.domainmatrix.DM",
    &[pos("rows", Ty::Any), pos("domain", Ty::Any)],
    Ty::Any,
    dm,
);

const fn method(
    name: &'static str,
    sympy: &'static str,
    params: &'static [Param],
    k: Kernel,
) -> Op {
    Op::method(name, sympy, "DomainMatrix", params, Ty::Any, k)
}

macro_rules! dm_method {
    ($stat:ident, $name:literal, $params:expr, $kernel:ident) => {
        pub static $stat: Op = method(
            concat!("DomainMatrix.", $name),
            concat!("sympy.polys.matrices.domainmatrix.DomainMatrix.", $name),
            $params,
            $kernel,
        );
    };
    ($stat:ident, $name:literal, $params:expr, $kernel:ident, classmethod) => {
        pub static $stat: Op = method(
            concat!("DomainMatrix.", $name),
            concat!("sympy.polys.matrices.domainmatrix.DomainMatrix.", $name),
            $params,
            $kernel,
        )
        .classmethod();
    };
}

#[path = "construct.rs"]
pub mod construct;
#[path = "normalforms.rs"]
pub mod normalforms;

const SELF: &[Param] = &[pos("self", Ty::Any)];
const CLS_SHAPE: &[Param] = &[
    pos("cls", Ty::Any),
    pos("shape", Ty::Any),
    pos("domain", Ty::Any),
];

dm_method!(
    FROM_LIST,
    "from_list",
    &[
        pos("cls", Ty::Any),
        pos("rows", Ty::Any),
        pos("domain", Ty::Any)
    ],
    from_list,
    classmethod
);
dm_method!(EYE, "eye", CLS_SHAPE, eye, classmethod);
dm_method!(ONES, "ones", CLS_SHAPE, ones, classmethod);
dm_method!(TO_SPARSE, "to_sparse", SELF, to_sparse);
dm_method!(TO_DENSE, "to_dense", SELF, to_dense);
dm_method!(TRANSPOSE, "transpose", SELF, transpose);
dm_method!(
    CONVERT_TO,
    "convert_to",
    &[pos("self", Ty::Any), pos("K", Ty::Any)],
    convert_to
);
dm_method!(TO_FIELD, "to_field", SELF, to_field);
dm_method!(TO_SYMPY, "to_sympy", SELF, to_sympy);
dm_method!(TO_MATRIX, "to_Matrix", SELF, to_matrix);
dm_method!(TO_LIST, "to_list", SELF, to_list);
dm_method!(TO_LIST_FLAT, "to_list_flat", SELF, to_list_flat);
dm_method!(NNZ, "nnz", SELF, nnz);

/// A matrix error as SymPy's exception (`polys.matrices.exceptions`).
pub fn dm_err(e: DMError) -> NativeError {
    let (cls, m) = match e {
        DMError::BadInput(m) => ("DMBadInputError", m),
        DMError::Domain(m) => ("DMDomainError", m),
        DMError::NotAField(m) => ("DMNotAField", m),
        DMError::Format(m) => ("DMFormatError", m),
        DMError::NonInvertible(m) => ("DMNonInvertibleMatrixError", m),
        DMError::Rank(m) => ("DMRankError", m),
        DMError::Shape(m) => ("DMShapeError", m),
        DMError::NonSquare(m) => ("DMNonSquareMatrixError", m),
        DMError::Value(m) => ("DMValueError", m),
        DMError::NotImplemented(m) => return NativeError::Core(Error::NotImplemented(m)),
        DMError::PyValue(m) => return NativeError::Core(Error::InvalidArgument(m)),
        DMError::PyType(m) => return NativeError::Core(Error::Type(m)),
        DMError::ZeroDivision(m) => return NativeError::Core(Error::ZeroDivision(m)),
        DMError::Poly(e) => return perr(e),
    };
    NativeError::Core(Error::Polynomial(format!("{cls}: {m}")))
}

/// SymPy's `IndexError`/`KeyError` for `nullspace_from_rref` pivots that
/// don't fit the matrix.
pub fn check_nullspace_pivots(m: &Rep, pivots: Option<&[usize]>) -> Result<()> {
    use bela_polys::matrices::domainmatrix::PivotFault;
    match pivots.and_then(|p| m.nullspace_pivots_fault(p)) {
        None => Ok(()),
        Some(PivotFault::Index) => Err(Error::Index("list index out of range".into()).into()),
        Some(PivotFault::Key(k)) => Err(NativeError::Key {
            key: Value::int(k as i64),
            message: k.to_string(),
        }),
    }
}

fn bad_input(m: &str) -> NativeError {
    dm_err(DMError::BadInput(m.into()))
}

/// The receiver's representation.
#[inline(always)]
pub fn this(ctx: &Ctx<'_>, a: &Args) -> Result<Arc<Rep>> {
    let v = a.value(0);
    ctx.domain_matrix(&v)?.ok_or_else(|| {
        NativeError::Core(Error::Type(format!(
            "expected a DomainMatrix, got {}",
            ctx.host.type_name(&v)
        )))
    })
}

#[inline(always)]
pub fn out(r: Rep) -> Value {
    Value::DomainMatrix(Arc::new(r))
}

fn rep_dom(r: &Rep) -> &Dom {
    r.dom()
}

pub fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        }),
    }
}

/// `DomainMatrix(rows, (nrows, ncols), K)` of a list of lists (a `DDM`).
fn from_rows(rows: Vec<Vec<Coef>>, nrows: usize, ncols: usize, k: Dom) -> Result<Rep> {
    if rows.len() != nrows || rows.iter().any(|r| r.len() != ncols) {
        return Err(bad_input("Inconsistent row-list/shape"));
    }
    Ok(Rep::Dense(DMat::new(rows, nrows, ncols, k)))
}

/// `DomainMatrix.from_list(rows, domain)`: elements made by `domain(e)`
/// (`domain(*e)` for a tuple).
fn build_from_list(ctx: &Ctx<'_>, rows: &Value, domain: &Value) -> Result<Value> {
    let k = dom(ctx, domain)?;
    let rows = items(ctx, rows)?;
    let nrows = rows.len();
    let mut out = Vec::with_capacity(nrows);
    let mut ncols = 0;
    for (i, r) in rows.iter().enumerate() {
        let r = items(ctx, r)?;
        if i == 0 {
            ncols = r.len();
        }
        let mut row = Vec::with_capacity(r.len());
        for e in &r {
            row.push(match e {
                Value::Tuple(xs) => elements::new_element(ctx, &k, xs)?,
                e => elements::new_element(ctx, &k, std::slice::from_ref(e))?,
            });
        }
        out.push(row);
    }
    Ok(out_rep(from_rows(out, nrows, ncols, k)?))
}

fn out_rep(r: Rep) -> Value {
    out(r)
}

/// `DM(rows, domain)`.
fn dm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    build_from_list(ctx, &a.value(0), &a.value(1))
}

fn from_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    build_from_list(ctx, &a.value(1), &a.value(2))
}

/// A shape: an `int` `n` is `(n, n)`.
fn shape2(ctx: &Ctx<'_>, v: &Value) -> Result<(usize, usize)> {
    let n = |v: &Value| -> Result<usize> {
        let i = ctx.host.int(v)?;
        i.to_i64()
            .and_then(|x| usize::try_from(x).ok())
            .ok_or_else(|| NativeError::Core(Error::InvalidArgument("negative dimension".into())))
    };
    match v {
        Value::Tuple(xs) | Value::List(xs) if xs.len() == 2 => Ok((n(&xs[0])?, n(&xs[1])?)),
        v => {
            let k = n(v)?;
            Ok((k, k))
        }
    }
}

/// `DomainMatrix.eye(shape, domain)` (sparse).
fn eye(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (m, n) = shape2(ctx, &a.value(1))?;
    let k = dom(ctx, &a.value(2))?;
    Ok(out(Rep::Sparse(SMat::eye(m, n, &k))))
}

/// `DomainMatrix.ones(shape, domain)` (dense).
fn ones(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (m, n) = shape2(ctx, &a.value(1)).map_err(|error| match &error {
        NativeError::Core(Error::InvalidArgument(message)) if message == "negative dimension" => {
            bad_input("Inconsistent row-list/shape")
        }
        _ => error,
    })?;
    let k = dom(ctx, &a.value(2))?;
    let rows = vec![vec![k.one(); n]; m];
    Ok(out(Rep::Dense(DMat::new(rows, m, n, k))))
}

fn to_sparse(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = this(ctx, a)?;
    if !r.is_dense() {
        return Ok(a.value(0));
    }
    Ok(out(Rep::Sparse(r.to_sparse())))
}

fn to_dense(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = this(ctx, a)?;
    if r.is_dense() {
        return Ok(a.value(0));
    }
    Ok(out(Rep::Dense(r.to_dense())))
}

fn transpose(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(out(this(ctx, a)?.transpose()))
}

/// Each element converted from `k0` into `k`.
fn convert_rep(ctx: &Ctx<'_>, r: &Rep, k: &Dom) -> Result<Rep> {
    let k0 = rep_dom(r).clone();
    // Source matrix conversion uses K.convert_from(element, K0), retaining
    // its element/domain context on a declined conversion, not a low-level
    // coefficient conversion error with that context stripped away.
    let conv = |a: &Coef| elements::convert_from(ctx, &Value::element(&k0, a.clone()), k, &k0);
    Ok(match r {
        Rep::Dense(d) => {
            let rows =
                d.a.iter()
                    .map(|row| row.iter().map(conv).collect::<Result<Vec<_>>>())
                    .collect::<Result<Vec<_>>>()?;
            Rep::Dense(DMat::new(rows, d.rows, d.cols, k.clone()))
        }
        Rep::Sparse(s) => {
            let mut a: BTreeMap<usize, SRow> = BTreeMap::new();
            for (i, row) in &s.a {
                let mut nr = SRow::new();
                for (j, c) in row {
                    let c = conv(c)?;
                    if !c.is_zero() {
                        nr.insert(*j, c);
                    }
                }
                if !nr.is_empty() {
                    a.insert(*i, nr);
                }
            }
            Rep::Sparse(SMat::new(a, s.rows, s.cols, k.clone()))
        }
    })
}

/// `A.convert_to(K)`.
fn convert_to(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = this(ctx, a)?;
    let kv = a.value(1);
    let Some(k) = ctx.domain(&kv)? else {
        // `K.convert_from(e, K0)` of each element.
        return Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'convert_from'",
            ctx.host.type_name(&kv)
        ))));
    };
    if &k == rep_dom(&r) {
        return Ok(Value::DomainMatrix(r));
    }
    Ok(out(convert_rep(ctx, &r, &k)?))
}

fn to_field(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = this(ctx, a)?;
    let k = rep_dom(&r).get_field();
    if &k == rep_dom(&r) {
        return Ok(Value::DomainMatrix(r));
    }
    Ok(out(convert_rep(ctx, &r, &k)?))
}

fn to_sympy(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = this(ctx, a)?;
    let k = ctx.core.domain_exraw();
    if &k == rep_dom(&r) {
        return Ok(Value::DomainMatrix(r));
    }
    Ok(out(convert_rep(ctx, &r, &k)?))
}

/// The dense rows of a representation.
fn dense_rows(r: &Rep) -> DMat {
    match r {
        Rep::Dense(d) => d.clone(),
        Rep::Sparse(s) => s.to_dense(),
    }
}

/// `A.to_Matrix()`: a `MutableDenseMatrix` of the elements as expressions.
fn to_matrix(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = dense_rows(&*this(ctx, a)?);
    let data =
        d.a.iter()
            .flatten()
            .map(|c| ctx.core.domain_to_sympy(c, &d.dom))
            .collect();
    let m = bela_core::matrix_data::Matrix::new(d.rows, d.cols, data);
    Ok(crate::owner::native_construct(
        "matrix.result",
        crate::owner::snapshot("matrix.storage-read", m),
        &[Value::str("MutableDense")],
    ))
}

fn to_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = dense_rows(&*this(ctx, a)?);
    Ok(Value::List(
        d.a.iter()
            .map(|r| {
                Value::List(
                    r.iter()
                        .map(|c| Value::element(&d.dom, c.clone()))
                        .collect(),
                )
            })
            .collect(),
    ))
}

fn to_list_flat(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = dense_rows(&*this(ctx, a)?);
    Ok(Value::List(
        d.a.iter()
            .flatten()
            .map(|c| Value::element(&d.dom, c.clone()))
            .collect(),
    ))
}

fn nnz(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::int(this(ctx, a)?.nnz() as i64))
}

pub static TO_DM: Op = Op::method(
    "RepMatrix.to_DM",
    "sympy.matrices.repmatrix.RepMatrix.to_DM",
    "RepMatrix",
    &[
        pos("self", Ty::Matrix),
        crate::op::opt("domain", Ty::Any, crate::op::Lit::None),
        crate::op::varkw("kwargs"),
    ],
    Ty::Any,
    to_dm,
);

/// With no domain options, plain integer nodes already determine both
/// the domain and which entries to store. Non-integer cells go through
/// the general truth, inference and conversion path.
fn integer_rep(m: &Matrix) -> Option<Rep> {
    let mut rows = BTreeMap::new();
    for (i, row) in m.data.chunks(m.cols.max(1)).enumerate() {
        let mut entries = SRow::new();
        for (j, e) in row.iter().enumerate() {
            let Some(Number::Integer(n)) = e.as_number() else {
                return None;
            };
            if !n.is_zero() {
                entries.insert(j, Coef::Int(n.to_big()));
            }
        }
        if !entries.is_empty() {
            rows.insert(i, entries);
        }
    }
    Some(Rep::Sparse(SMat::new(rows, m.rows, m.cols, Dom::ZZ)))
}

/// `M.to_DM(domain=None, **kwargs)`: the matrix as a sparse `DomainMatrix`
/// over `domain`, by default the domain `construct_domain` makes of its
/// nonzero entries (`EX` becoming `EXRAW`).
fn to_dm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let domain = a.value(1);
    if !domain.is_none() && !a.varkw.is_empty() {
        return Err(NativeError::Core(Error::Type(
            "Options cannot be used with domain parameter".into(),
        )));
    }
    let m = crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
        ctx.core,
        ctx.host,
        "matrix.data",
        &a.value(0),
    )?;
    if domain.is_none()
        && a.varkw.is_empty()
        && let Some(rep) = integer_rep(&m)
    {
        return Ok(out(rep));
    }
    let (rows, cols) = (m.rows, m.cols);
    let mut pos = vec![];
    let mut items = vec![];
    for i in 0..rows {
        for j in 0..cols {
            let e = &m.data[i * cols + j];
            if ctx.truthy(&Value::Expr(e.clone()))? {
                pos.push((i, j));
                items.push(e.clone());
            }
        }
    }
    let exraw = ctx.core.domain_exraw();
    let build = |k: &Dom, cs: Vec<Coef>| {
        let mut dod: BTreeMap<usize, SRow> = BTreeMap::new();
        for ((i, j), c) in pos.iter().zip(cs) {
            dod.entry(*i).or_default().insert(*j, c);
        }
        Rep::Sparse(SMat::new(dod, rows, cols, k.clone()))
    };
    if domain.is_none() {
        let opts = super::options::Options::build(ctx, &[], &a.varkw)?.poly_opts();
        let core = ctx.core;
        let (k, cs) = ctx.detached(|| core.construct_domain_opts(&items, &opts))?;
        let r = build(&k, cs);
        if k.is_ex() {
            return Ok(out(convert_rep(ctx, &r, &exraw)?));
        }
        return Ok(out(r));
    }
    let cs = items
        .iter()
        .map(|e| Coef::Ex(ctx.core.expr_ex_elem(e.clone())))
        .collect();
    let r = build(&exraw, cs);
    let Some(k) = ctx.domain(&domain)? else {
        return Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'convert_from'",
            ctx.host.type_name(&domain)
        ))));
    };
    if k == exraw {
        return Ok(out(r));
    }
    Ok(out(convert_rep(ctx, &r, &k)?))
}
