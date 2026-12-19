//! `DFM` (`sympy.polys.matrices._dfm`): SymPy's dense format for `ZZ`, `QQ`
//! and prime `GF(p)` when its ground types are FLINT. SymPy wraps a
//! python-flint matrix; here a `DFM` keeps its rows like a `DDM` (a list of
//! row lists) and every algorithm is the engine's exact dense one, so no
//! FLINT library is needed. What differs from `DDM` is the interface SymPy
//! gives the format: which domains it accepts, its results stay `DFM`, it
//! equals only another `DFM`, and its `inv`, `lll` and `convert_to` checks.
use crate::ops::polys::matrixrep::more::{
    DDM_DIAG, DDM_EXTRACT, DDM_EYE, DDM_FFLU, DDM_FROM_DOD, DDM_FROM_DOK, DDM_FROM_FLAT_NZ,
    DDM_HSTACK, DDM_LU_SOLVE, DDM_NULLSPACE_FROM_RREF, DDM_ONES, DDM_QR, DDM_TO_FLAT_NZ,
    DDM_VSTACK, DDM_ZEROS,
};
use crate::Value;
use crate::bind::Args;
use crate::context::Ctx;
use crate::elements;
use crate::error::{NativeError, Result};
use crate::ops::polys::domainmatrix::{dm_err, items};
use crate::ops::polys::matrixrep::{binary, index, read, rows, shaped, text, unary};
use crate::op::{Op, Ty, pos};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::domain::Dom;
use bela_polys::matrices::{DMat, Rep};
use crate::bind::bind;
use crate::object::{
    attr, base,
    class::{ClassAttrs, ClassSpec, Layout, Property, Shape},
    instance, iter, slot,
};
use crate::op::{Lit, Param, opt, posonly, varargs, varkw};
use bela_polys::matrices::DMError;

const MODULE: &str = "sympy.polys.matrices._dfm";
const UNSUPPORTED: &str = "Only ZZ and QQ are supported by DFM";

/// Whether `DFM` represents matrices over `k` (SymPy's `_supports_domain`):
/// `ZZ`, `QQ`, and `GF(p)` for a prime `p` when the ground types are FLINT
/// (SymPy's `FiniteField._is_flint`).
pub fn supports(ctx: &Ctx<'_>, k: &Dom) -> bool {
    match k {
        Dom::ZZ | Dom::QQ => true,
        Dom::FF(ff) => ff.is_field() && ctx.host.flint_ground_types(),
        _ => false,
    }
}

/// The domains a `DFM` can be built over (SymPy's `_get_flint_func` and
/// `_check`): any finite field, not only the supported ones.
fn constructible(k: &Dom) -> bool {
    matches!(k, Dom::ZZ | Dom::QQ | Dom::FF(_))
}

fn domain_of(ctx: &Ctx<'_>, v: &Value) -> Result<Dom> {
    ctx.domain(v)?
        .ok_or_else(|| NativeError::Core(Error::Type("expected a domain".into())))
}

fn unsupported() -> NativeError {
    NativeError::Core(Error::NotImplemented(UNSUPPORTED.into()))
}

fn bad_input(c: &Ctx<'_>, message: String) -> NativeError {
    NativeError::raised(
        c,
        "sympy.polys.matrices.exceptions",
        "DMBadInputError",
        vec![Value::str(&message)],
    )
}

/// The runtime's `DFM` class (the module global, as SymPy reads it).
fn class(ctx: &Ctx<'_>) -> Result<Value> {
    let native = Value::ClassIdentity(CLASS.identity());
    Ok(match base::global_value(ctx, MODULE, "DFM", native.clone())? {
        // A host without the Python module (C) has only the native class.
        Value::None => native,
        cls => cls,
    })
}

/// A new `DFM` of an engine matrix.
pub fn new(ctx: &Ctx<'_>, m: &DMat) -> Result<Value> {
    base::construct(
        ctx,
        &class(ctx)?,
        vec![
            rows(&Rep::Dense(m.clone())),
            Value::Tuple(vec![index(m.rows), index(m.cols)]),
            Value::Domain(m.dom.clone()),
        ],
        vec![],
    )
}

/// A dense matrix value or a host `DDM` as a `DFM`.
fn adopt(ctx: &Ctx<'_>, v: Value) -> Result<Value> {
    if let Some(rep) = crate::models::transport::matrix_rep(&v) {
        return match &**rep {
            Rep::Dense(m) => new(ctx, m),
            Rep::Sparse(_) => Ok(v.clone()),
        };
    }
    match v {
        Value::Tuple(xs) => Ok(Value::Tuple(
            xs.into_iter()
                .map(|x| adopt(ctx, x))
                .collect::<Result<Vec<_>>>()?,
        )),
        v => Ok(v),
    }
}

/// A host `DDM` object (a computed result) as a `DFM`.
fn adopt_object(ctx: &Ctx<'_>, v: Value) -> Result<Value> {
    let shape = attr::get(ctx, &v, "shape")?;
    let domain = attr::get(ctx, &v, "domain")?;
    base::construct(ctx, &class(ctx)?, vec![v, shape, domain], vec![])
}

fn invoke(ctx: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Result<Value> {
    op.run(ctx, &bind(op, args, Vec::<(String, Value)>::new())?)
}

/// Run the `DDM` method `op` on the same arguments; dense results are `DFM`.
fn delegate(ctx: &Ctx<'_>, op: &'static Op, a: &Args, n: usize) -> Result<Value> {
    let mut args = (0..n).map(|i| a.value(i)).collect::<Vec<_>>();
    args.extend(a.varargs.iter().cloned());
    adopt(ctx, invoke(ctx, op, args)?)
}

/// The receiver's matrix (a `DFM` is always dense).
fn this(ctx: &Ctx<'_>, a: &Args) -> Result<DMat> {
    Ok(read(ctx, &a.value(0))?.to_dense())
}

fn dimension(ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
    usize::try_from(ctx.index(v, "dimension")?)
        .map_err(|_| bad_input(ctx, "Inconsistent row-list/shape".into()))
}

/// `DFM(rowslist, shape, domain)`. SymPy's `DFM.__new__`; the arguments
/// arrive through `__init__` because the rows are the object's storage.
fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if !a.varkw.is_empty() || a.varargs.len() != 3 {
        return Err(Error::Type(format!(
            "DFM.__new__() takes 4 positional arguments but {} were given",
            a.varargs.len() + 1
        ))
        .into());
    }
    let this = a.value(0);
    let (rowslist, shape, domain) = (&a.varargs[0], &a.varargs[1], &a.varargs[2]);
    let k = domain_of(c, domain)?;
    if !constructible(&k) {
        return Err(unsupported());
    }
    let [m, n] = crate::ops::polys::ddm_object10::unpack_shape(c, shape)?;
    let (m, n) = (dimension(c, &m)?, dimension(c, &n)?);
    let message = || format!("Input should be a list of list of {}", k.name());
    let entries = if m == 0 || n == 0 {
        // SymPy builds an empty FLINT matrix of the shape, whatever the rows.
        vec![vec![]; m]
    } else {
        let lists = items(c, rowslist).map_err(|_| bad_input(c, message()))?;
        let mut entries = Vec::with_capacity(lists.len());
        let mut width = None;
        for row in &lists {
            let row = items(c, row).map_err(|_| bad_input(c, message()))?;
            if *width.get_or_insert(row.len()) != row.len() {
                return Err(bad_input(c, message()));
            }
            entries.push(
                row.iter()
                    .map(|e| elements::convert(c, e, &k).map_err(|_| bad_input(c, message())))
                    .collect::<Result<Vec<_>>>()?,
            );
        }
        if (entries.len(), width.unwrap_or(0)) != (m, n) {
            return Err(bad_input(
                c,
                "Shape of rep does not match shape of DFM".into(),
            ));
        }
        entries
    };
    let matrix = Rep::Dense(DMat::new(entries, m, n, k));
    base::call_super(
        c,
        &this,
        base::Base::Native(&CLASS),
        "__init__",
        vec![rows(&matrix)],
        vec![],
    )?;
    attr::set(c, &this, "shape", Value::Tuple(vec![index(m), index(n)]))?;
    attr::set(c, &this, "rows", index(m))?;
    attr::set(c, &this, "cols", index(n))?;
    attr::set(c, &this, "domain", domain.clone())?;
    Ok(Value::None)
}

fn supports_domain(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(
        c.domain(&a.value(1))?.is_some_and(|k| supports(c, &k)),
    ))
}

/// The python-flint matrix class SymPy would use for the domain (the
/// module global `flint` of `_dfm`, `None` without python-flint).
fn get_flint_func(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = c.domain(&a.value(1))?;
    let name = match &k {
        Some(Dom::ZZ) => "fmpz_mat",
        Some(Dom::QQ) => "fmpq_mat",
        Some(Dom::FF(ff)) if ff.p.bits() <= 64 => "nmod_mat",
        Some(Dom::FF(_)) => "fmpz_mod_mat",
        _ => return Err(unsupported()),
    };
    let flint = base::global_value(c, MODULE, "flint", Value::None)?;
    attr::get(c, &flint, name)
}

/// `str` is a `DDM`'s; `repr` names the class `DFM`.
fn show(c: &Ctx<'_>, a: &Args, repr: bool) -> Result<Value> {
    let shown = text(&Rep::Dense(this(c, a)?), repr)?;
    Ok(Value::str(&match shown.strip_prefix("DDM") {
        Some(rest) if repr => format!("DFM{rest}"),
        _ => shown,
    }))
}

fn is_dfm(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    if c.host.exports_containers() {
        let cls = class(c)?;
        c.host.instance_of(v, &cls)
    } else if let Some(state) = instance::of(v) {
        Ok(crate::object::class::mro(instance::spec(&state)?).any(|s| std::ptr::eq(s, &CLASS)))
    } else {
        Ok(false)
    }
}

/// SymPy compares the domains first: a `ZZ` and a `QQ` matrix with the same
/// entries differ. Anything but a `DFM` is `NotImplemented`.
fn equal(c: &Ctx<'_>, a: &Args) -> Result<Option<bool>> {
    let (this, other) = (a.value(0), a.value(1));
    if !is_dfm(c, &other)? {
        return Ok(None);
    }
    let domains = c.host.rich_compare(
        "==",
        &attr::get(c, &this, "domain")?,
        &attr::get(c, &other, "domain")?,
    )?;
    if !c.host.truthy(&domains)? {
        return Ok(Some(false));
    }
    let (x, y) = (read(c, &this)?, read(c, &other)?);
    Ok(Some(x.to_dense().a == y.to_dense().a))
}

fn eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(equal(c, a)?.map_or(Value::NotImplemented, Value::Bool))
}

fn ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(equal(c, a)?.map_or(Value::NotImplemented, |e| Value::Bool(!e)))
}

/// `M[i, j]` reads an entry as on a FLINT matrix (the `rep` interface);
/// any other key indexes the row list.
fn getitem_dunder(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let key = a.value(1);
    let pair = match &key {
        Value::Tuple(xs) => Some(xs.clone()),
        v if c.host.type_name(v) == "tuple" => Some(items(c, v)?),
        _ => None,
    };
    if let Some(key) = pair
        && let [i, j] = key.as_slice()
    {
        let m = this(c, a)?;
        let (i, j) = (c.index(i, "index")?, c.index(j, "index")?);
        let inside = |x: i64, n: usize| usize::try_from(x).ok().filter(|&x| x < n);
        return match (inside(i, m.rows), inside(j, m.cols)) {
            (Some(i), Some(j)) => Ok(Value::element(&m.dom, m.a[i][j].clone())),
            _ => Err(Error::InvalidArgument(format!("index {i}, {j} is out of range")).into()),
        };
    }
    base::call_super(
        c,
        &a.value(0),
        base::Base::Native(&CLASS),
        "__getitem__",
        vec![a.value(1)],
        vec![],
    )
}

/// The position of `(i, j)` with negative indices from the end, or SymPy's
/// `IndexError`.
fn position(c: &Ctx<'_>, a: &Args, m: usize, n: usize) -> Result<(usize, usize)> {
    let (i, j) = (c.index(&a.value(1), "index")?, c.index(&a.value(2), "index")?);
    let wrap = |x: i64, n: usize| if x < 0 { x + n as i64 } else { x };
    let (p, q) = (wrap(i, m), wrap(j, n));
    match (
        usize::try_from(p).ok().filter(|&p| p < m),
        usize::try_from(q).ok().filter(|&q| q < n),
    ) {
        (Some(p), Some(q)) => Ok((p, q)),
        _ => Err(Error::Index(format!(
            "Invalid indices ({p}, {q}) for Matrix of shape ({m}, {n})"
        ))
        .into()),
    }
}

fn getitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(c, a)?;
    let (i, j) = position(c, a, m.rows, m.cols)?;
    Ok(Value::element(&m.dom, m.a[i][j].clone()))
}

fn setitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(c, a)?;
    let (i, j) = position(c, a, m.rows, m.cols)?;
    let value = Value::element(&m.dom, elements::convert(c, &a.value(3), &m.dom)?);
    let row = slot::get_item(c, &a.value(0), &index(i))?;
    if c.host.exports_containers() {
        // The row is the runtime's own list: change it in place.
        slot::set_item(c, &row, index(j), value)?;
    } else {
        // Natively a row is a value: store the changed row.
        let mut entries = items(c, &row)?;
        entries[j] = value;
        slot::set_item(c, &a.value(0), index(i), Value::List(entries))?;
    }
    Ok(Value::None)
}

fn from_list(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    base::construct(
        c,
        &a.value(0),
        vec![a.value(1), a.value(2), a.value(3)],
        vec![],
    )
}

fn from_list_flat(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if !constructible(&domain_of(c, &a.value(3))?) {
        return Err(unsupported());
    }
    if let [m, n] = items(c, &a.value(2))?.as_slice() {
        let count = dimension(c, m)?.checked_mul(dimension(c, n)?);
        if count != Some(items(c, &a.value(1))?.len()) {
            let shape = c.host.to_str(&a.value(2))?;
            return Err(bad_input(
                c,
                format!("Incorrect number of elements for shape {shape}"),
            ));
        }
    }
    adopt(c, crate::ops::polys::matrixrep::from_list(c, a, true, true)?)
}

fn from_ddm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = read(c, &a.value(1))?.to_dense();
    if !constructible(&m.dom) {
        return Err(unsupported());
    }
    new(c, &m)
}

/// The `DDM` constructor `op`, its result as a `DFM`.
fn construct_via(c: &Ctx<'_>, a: &Args, op: &'static Op, domain: usize, n: usize) -> Result<Value> {
    if !constructible(&domain_of(c, &a.value(domain))?) {
        return Err(unsupported());
    }
    delegate(c, op, a, n)
}

fn iterate(c: &Ctx<'_>, a: &Args, items: bool) -> Result<Value> {
    let m = this(c, a)?;
    let mut out = vec![];
    for (i, row) in m.a.iter().enumerate() {
        for (j, e) in row.iter().enumerate() {
            if !e.is_zero() {
                let e = Value::element(&m.dom, e.clone());
                out.push(if items {
                    Value::Tuple(vec![Value::Tuple(vec![index(i), index(j)]), e])
                } else {
                    e
                });
            }
        }
    }
    iter::of(c, &Value::List(out))
}

fn convert_to(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = domain_of(c, &a.value(1))?;
    let m = this(c, a)?;
    if k == m.dom {
        return new(c, &m);
    }
    if !supports(c, &k) {
        return Err(unsupported());
    }
    adopt(c, binary(c, a, "convert_to")?)
}

fn applyfunc(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ddm = shaped(this(c, a)?, true);
    let result = attr::call(c, &ddm, "applyfunc", vec![a.value(1), a.value(2)])?;
    adopt_object(c, result)
}

fn extract_slice(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ddm = shaped(this(c, a)?, true);
    let result = attr::call(c, &ddm, "extract_slice", vec![a.value(1), a.value(2)])?;
    adopt_object(c, result)
}

fn inv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(c, a)?;
    if m.rows != m.cols {
        return Err(dm_err(DMError::NonSquare(
            "cannot invert a non-square matrix".into(),
        )));
    }
    if m.dom == Dom::ZZ {
        return Err(dm_err(DMError::Domain("field expected, got ZZ".into())));
    }
    match m.inv() {
        Ok(inverse) => new(c, &inverse),
        Err(DMError::NonInvertible(_) | DMError::ZeroDivision(_)) => Err(dm_err(
            DMError::NonInvertible("matrix is not invertible".into()),
        )),
        Err(error) => Err(dm_err(error)),
    }
}

fn lu_solve(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (m, rhs) = (this(c, a)?, read(c, &a.value(1))?.to_dense());
    if m.dom != rhs.dom {
        return Err(dm_err(DMError::Domain(format!(
            "Domains must match: {} != {}",
            m.dom.name(),
            rhs.dom.name()
        ))));
    }
    if !m.dom.is_field() {
        return Err(dm_err(DMError::Domain(format!(
            "Field expected, got {}",
            m.dom.name()
        ))));
    }
    if m.rows != rhs.rows {
        return Err(dm_err(DMError::Shape(format!(
            "Matrix size mismatch: {} * {} vs {} * {}",
            m.rows, m.cols, rhs.rows, rhs.cols
        ))));
    }
    if m.rows == m.cols {
        return match m.lu_solve(&rhs) {
            Ok(solution) => new(c, &solution),
            Err(DMError::NonInvertible(_) | DMError::ZeroDivision(_)) => Err(dm_err(
                DMError::NonInvertible("Matrix det == 0; not invertible.".into()),
            )),
            Err(error) => Err(dm_err(error)),
        };
    }
    delegate(c, &DDM_LU_SOLVE, a, 2)
}

/// SymPy's checks before FLINT's LLL, which needs a full row rank `ZZ`
/// matrix with no more rows than columns.
fn lll(c: &Ctx<'_>, a: &Args, transform: bool) -> Result<Value> {
    let m = this(c, a)?;
    if m.dom != Dom::ZZ {
        return Err(dm_err(DMError::Domain(format!(
            "ZZ expected, got {}",
            m.dom.name()
        ))));
    }
    if m.rows > m.cols {
        return Err(dm_err(DMError::Shape(
            "Matrix must not have more rows than columns.".into(),
        )));
    }
    let delta = crate::ops::polys::dm_algos::delta(c, a)?;
    let (quarter, one) = (
        num_rational::BigRational::new(1.into(), 4.into()),
        num_rational::BigRational::from_integer(1.into()),
    );
    if delta <= quarter || delta >= one {
        return Err(dm_err(DMError::Value(
            "delta must be between 0.25 and 1".into(),
        )));
    }
    let matrix = Rep::Dense(m.clone());
    if matrix.rank().map_err(dm_err)? != m.rows {
        return Err(dm_err(DMError::Rank(
            "Matrix must have full row rank for Flint LLL.".into(),
        )));
    }
    let (basis, change) = bela_polys::matrices::lll::lll(&m, &delta, transform).map_err(dm_err)?;
    let basis = new(c, &basis)?;
    Ok(match change {
        Some(change) => Value::Tuple(vec![basis, new(c, &change)?]),
        None => basis,
    })
}

macro_rules! dfm_method {
    ($stat:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $stat: Op = Op::method(
            concat!("DFM.", $name),
            concat!("sympy.polys.matrices._dfm.DFM.", $name),
            "DFM",
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
    ($stat:ident, $name:literal, $params:expr, $kernel:expr, classmethod) => {
        pub static $stat: Op = Op::method(
            concat!("DFM.", $name),
            concat!("sympy.polys.matrices._dfm.DFM.", $name),
            "DFM",
            $params,
            Ty::Any,
            $kernel,
        )
        .classmethod()
        .borrow_objects();
    };
    // Arguments converted to engine values, as the `DDM` method receives them.
    ($stat:ident, $name:literal, $params:expr, $kernel:expr, classmethod, owned) => {
        pub static $stat: Op = Op::method(
            concat!("DFM.", $name),
            concat!("sympy.polys.matrices._dfm.DFM.", $name),
            "DFM",
            $params,
            Ty::Any,
            $kernel,
        )
        .classmethod();
    };
}

const SELF: &[Param] = &[pos("self", Ty::Any)];
const SELF_OTHER: &[Param] = &[pos("self", Ty::Any), pos("other", Ty::Any)];
const CLS_DOMAIN: &[Param] = &[pos("cls", Ty::Any), pos("domain", Ty::Any)];
const CLS_SHAPE: &[Param] = &[
    pos("cls", Ty::Any),
    pos("shape", Ty::Any),
    pos("domain", Ty::Any),
];
const DUNDER_COMPARE: &[Param] = &[posonly("self", Ty::Any), posonly("value", Ty::Any)];
const LLL: &[Param] = &[pos("self", Ty::Any), opt("delta", Ty::Any, Lit::Float(0.75))];

dfm_method!(
    DFM_INIT,
    "__init__",
    &[posonly("self", Ty::Any), varargs("args", Ty::Any), varkw("kwargs")],
    init
);
dfm_method!(DFM_SUPPORTS_DOMAIN, "_supports_domain", CLS_DOMAIN, supports_domain, classmethod);
dfm_method!(DFM_GET_FLINT_FUNC, "_get_flint_func", CLS_DOMAIN, get_flint_func, classmethod);
dfm_method!(DFM_STR, "__str__", SELF, |c, a| show(c, a, false));
dfm_method!(DFM_REPR, "__repr__", SELF, |c, a| show(c, a, true));
dfm_method!(DFM_EQ, "__eq__", SELF_OTHER, eq);
dfm_method!(DFM_NE, "__ne__", DUNDER_COMPARE, ne);
dfm_method!(
    DFM_GETITEM_DUNDER,
    "__getitem__",
    &[pos("self", Ty::Any), pos("key", Ty::Any)],
    getitem_dunder
);
dfm_method!(
    DFM_FROM_LIST,
    "from_list",
    &[
        pos("cls", Ty::Any),
        pos("rowslist", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    from_list,
    classmethod
);
dfm_method!(DFM_TO_LIST, "to_list", SELF, |c, a| unary(c, a, "to_list"));
dfm_method!(DFM_COPY, "copy", SELF, |c, a| new(c, &this(c, a)?));
dfm_method!(DFM_TO_DDM, "to_ddm", SELF, |c, a| Ok(shaped(this(c, a)?, true)));
dfm_method!(DFM_TO_SDM, "to_sdm", SELF, |c, a| Ok(shaped(this(c, a)?, false)));
dfm_method!(DFM_TO_DFM, "to_dfm", SELF, |_, a| Ok(a.value(0)));
dfm_method!(DFM_TO_DFM_OR_DDM, "to_dfm_or_ddm", SELF, |_, a| Ok(a.value(0)));
dfm_method!(
    DFM_FROM_DDM,
    "from_ddm",
    &[pos("cls", Ty::Any), pos("ddm", Ty::Any)],
    from_ddm,
    classmethod
);
dfm_method!(
    DFM_FROM_LIST_FLAT,
    "from_list_flat",
    &[
        pos("cls", Ty::Any),
        pos("elements", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    from_list_flat,
    classmethod
);
dfm_method!(DFM_TO_LIST_FLAT, "to_list_flat", SELF, |c, a| unary(
    c,
    a,
    "to_list_flat"
));
dfm_method!(DFM_TO_FLAT_NZ, "to_flat_nz", SELF, |c, a| delegate(
    c,
    &DDM_TO_FLAT_NZ,
    a,
    1
));
dfm_method!(
    DFM_FROM_FLAT_NZ,
    "from_flat_nz",
    &[
        pos("cls", Ty::Any),
        pos("elements", Ty::Any),
        pos("data", Ty::Any),
        pos("domain", Ty::Any)
    ],
    |c, a| construct_via(c, a, &DDM_FROM_FLAT_NZ, 3, 4),
    classmethod, owned
);
dfm_method!(DFM_TO_DOD, "to_dod", SELF, |c, a| unary(c, a, "to_dod"));
dfm_method!(
    DFM_FROM_DOD,
    "from_dod",
    &[
        pos("cls", Ty::Any),
        pos("dod", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    |c, a| construct_via(c, a, &DDM_FROM_DOD, 3, 4),
    classmethod, owned
);
dfm_method!(DFM_TO_DOK, "to_dok", SELF, |c, a| unary(c, a, "to_dok"));
dfm_method!(
    DFM_FROM_DOK,
    "from_dok",
    &[
        pos("cls", Ty::Any),
        pos("dok", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    |c, a| construct_via(c, a, &DDM_FROM_DOK, 3, 4),
    classmethod, owned
);
dfm_method!(DFM_ITER_VALUES, "iter_values", SELF, |c, a| iterate(c, a, false));
dfm_method!(DFM_ITER_ITEMS, "iter_items", SELF, |c, a| iterate(c, a, true));
dfm_method!(
    DFM_CONVERT_TO,
    "convert_to",
    &[pos("self", Ty::Any), pos("domain", Ty::Any)],
    convert_to
);
dfm_method!(
    DFM_GETITEM,
    "getitem",
    &[pos("self", Ty::Any), pos("i", Ty::Any), pos("j", Ty::Any)],
    getitem
);
dfm_method!(
    DFM_SETITEM,
    "setitem",
    &[
        pos("self", Ty::Any),
        pos("i", Ty::Any),
        pos("j", Ty::Any),
        pos("value", Ty::Any)
    ],
    setitem
);
dfm_method!(
    DFM_EXTRACT,
    "extract",
    &[
        pos("self", Ty::Any),
        pos("rowslist", Ty::Any),
        pos("colslist", Ty::Any)
    ],
    |c, a| delegate(c, &DDM_EXTRACT, a, 3)
);
dfm_method!(
    DFM_EXTRACT_SLICE,
    "extract_slice",
    &[
        pos("self", Ty::Any),
        pos("rowslice", Ty::Any),
        pos("colslice", Ty::Any)
    ],
    extract_slice
);
dfm_method!(DFM_NEG, "neg", SELF, |c, a| adopt(c, unary(c, a, "neg")?));
dfm_method!(DFM_DUNDER_NEG, "__neg__", SELF, |c, a| adopt(
    c,
    unary(c, a, "neg")?
));
dfm_method!(DFM_ADD, "add", SELF_OTHER, |c, a| adopt(c, binary(c, a, "add")?));
dfm_method!(DFM_SUB, "sub", SELF_OTHER, |c, a| adopt(c, binary(c, a, "sub")?));
dfm_method!(DFM_MUL, "mul", SELF_OTHER, |c, a| adopt(c, binary(c, a, "mul")?));
dfm_method!(DFM_RMUL, "rmul", SELF_OTHER, |c, a| adopt(
    c,
    binary(c, a, "rmul")?
));
dfm_method!(DFM_MUL_ELEMENTWISE, "mul_elementwise", SELF_OTHER, |c, a| {
    adopt(c, binary(c, a, "mul_elementwise")?)
});
dfm_method!(DFM_MATMUL, "matmul", SELF_OTHER, |c, a| adopt(
    c,
    binary(c, a, "matmul")?
));
dfm_method!(
    DFM_ZEROS,
    "zeros",
    CLS_SHAPE,
    |c, a| construct_via(c, a, &DDM_ZEROS, 2, 3),
    classmethod, owned
);
dfm_method!(
    DFM_ONES,
    "ones",
    CLS_SHAPE,
    |c, a| construct_via(c, a, &DDM_ONES, 2, 3),
    classmethod, owned
);
dfm_method!(
    DFM_EYE,
    "eye",
    &[pos("cls", Ty::Any), pos("n", Ty::Any), pos("domain", Ty::Any)],
    |c, a| construct_via(c, a, &DDM_EYE, 2, 3),
    classmethod, owned
);
dfm_method!(
    DFM_DIAG,
    "diag",
    &[
        pos("cls", Ty::Any),
        pos("elements", Ty::Any),
        pos("domain", Ty::Any)
    ],
    |c, a| construct_via(c, a, &DDM_DIAG, 2, 3),
    classmethod, owned
);
dfm_method!(
    DFM_APPLYFUNC,
    "applyfunc",
    &[
        pos("self", Ty::Any),
        pos("func", Ty::Any),
        pos("domain", Ty::Any)
    ],
    applyfunc
);
dfm_method!(DFM_TRANSPOSE, "transpose", SELF, |c, a| adopt(
    c,
    unary(c, a, "transpose")?
));
dfm_method!(
    DFM_HSTACK,
    "hstack",
    &[pos("self", Ty::Any), varargs("others", Ty::Any)],
    |c, a| delegate(c, &DDM_HSTACK, a, 1)
);
dfm_method!(
    DFM_VSTACK,
    "vstack",
    &[pos("self", Ty::Any), varargs("others", Ty::Any)],
    |c, a| delegate(c, &DDM_VSTACK, a, 1)
);
dfm_method!(DFM_DIAGONAL, "diagonal", SELF, |c, a| unary(c, a, "diagonal"));
dfm_method!(DFM_IS_UPPER, "is_upper", SELF, |c, a| unary(c, a, "is_upper"));
dfm_method!(DFM_IS_LOWER, "is_lower", SELF, |c, a| unary(c, a, "is_lower"));
dfm_method!(DFM_IS_DIAGONAL, "is_diagonal", SELF, |c, a| unary(
    c,
    a,
    "is_diagonal"
));
dfm_method!(DFM_IS_ZERO_MATRIX, "is_zero_matrix", SELF, |c, a| unary(
    c,
    a,
    "is_zero_matrix"
));
dfm_method!(DFM_NNZ, "nnz", SELF, |c, a| unary(c, a, "nnz"));
dfm_method!(DFM_SCC, "scc", SELF, |c, a| unary(c, a, "scc"));
dfm_method!(DFM_DET, "det", SELF, |c, a| unary(c, a, "det"));
dfm_method!(DFM_CHARPOLY, "charpoly", SELF, |c, a| unary(c, a, "charpoly"));
dfm_method!(DFM_INV, "inv", SELF, inv);
dfm_method!(DFM_LU, "lu", SELF, |c, a| adopt(c, unary(c, a, "lu")?));
dfm_method!(DFM_QR, "qr", SELF, |c, a| delegate(c, &DDM_QR, a, 1));
dfm_method!(
    DFM_LU_SOLVE,
    "lu_solve",
    &[pos("self", Ty::Any), pos("rhs", Ty::Any)],
    lu_solve
);
dfm_method!(DFM_FFLU, "fflu", SELF, |c, a| delegate(c, &DDM_FFLU, a, 1));
dfm_method!(DFM_NULLSPACE, "nullspace", SELF, |c, a| adopt(
    c,
    unary(c, a, "nullspace")?
));
dfm_method!(
    DFM_NULLSPACE_FROM_RREF,
    "nullspace_from_rref",
    &[pos("self", Ty::Any), opt("pivots", Ty::Any, Lit::None)],
    |c, a| delegate(c, &DDM_NULLSPACE_FROM_RREF, a, 2)
);
dfm_method!(DFM_PARTICULAR, "particular", SELF, |c, a| adopt(
    c,
    unary(c, a, "particular")?
));
dfm_method!(DFM_LLL, "lll", LLL, |c, a| lll(c, a, false));
dfm_method!(DFM_LLL_TRANSFORM, "lll_transform", LLL, |c, a| lll(c, a, true));

crate::register_ops! {
    DFM_INIT,
    DFM_SUPPORTS_DOMAIN,
    DFM_GET_FLINT_FUNC,
    DFM_STR,
    DFM_REPR,
    DFM_EQ,
    DFM_NE,
    DFM_GETITEM_DUNDER,
    DFM_FROM_LIST,
    DFM_TO_LIST,
    DFM_COPY,
    DFM_TO_DDM,
    DFM_TO_SDM,
    DFM_TO_DFM,
    DFM_TO_DFM_OR_DDM,
    DFM_FROM_DDM,
    DFM_FROM_LIST_FLAT,
    DFM_TO_LIST_FLAT,
    DFM_TO_FLAT_NZ,
    DFM_FROM_FLAT_NZ,
    DFM_TO_DOD,
    DFM_FROM_DOD,
    DFM_TO_DOK,
    DFM_FROM_DOK,
    DFM_ITER_VALUES,
    DFM_ITER_ITEMS,
    DFM_CONVERT_TO,
    DFM_GETITEM,
    DFM_SETITEM,
    DFM_EXTRACT,
    DFM_EXTRACT_SLICE,
    DFM_NEG,
    DFM_DUNDER_NEG,
    DFM_ADD,
    DFM_SUB,
    DFM_MUL,
    DFM_RMUL,
    DFM_MUL_ELEMENTWISE,
    DFM_MATMUL,
    DFM_ZEROS,
    DFM_ONES,
    DFM_EYE,
    DFM_DIAG,
    DFM_APPLYFUNC,
    DFM_TRANSPOSE,
    DFM_HSTACK,
    DFM_VSTACK,
    DFM_DIAGONAL,
    DFM_IS_UPPER,
    DFM_IS_LOWER,
    DFM_IS_DIAGONAL,
    DFM_IS_ZERO_MATRIX,
    DFM_NNZ,
    DFM_SCC,
    DFM_DET,
    DFM_CHARPOLY,
    DFM_INV,
    DFM_LU,
    DFM_QR,
    DFM_LU_SOLVE,
    DFM_FFLU,
    DFM_NULLSPACE,
    DFM_NULLSPACE_FROM_RREF,
    DFM_PARTICULAR,
    DFM_LLL,
    DFM_LLL_TRANSFORM,
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.matrices._dfm.DFM",
    name: "DFM",
    module: MODULE,
    properties: &[Property {
        name: "rep",
        // The FLINT matrix SymPy wraps; here the rows themselves, which
        // also answer `rep[i, j]`.
        get: |_, this| Ok(this.clone()),
        set: None,
    }],
    methods: &[
        &DFM_INIT,
        &DFM_SUPPORTS_DOMAIN,
        &DFM_GET_FLINT_FUNC,
        &DFM_STR,
        &DFM_REPR,
        &DFM_EQ,
        &DFM_NE,
        &DFM_GETITEM_DUNDER,
        &DFM_FROM_LIST,
        &DFM_TO_LIST,
        &DFM_COPY,
        &DFM_TO_DDM,
        &DFM_TO_SDM,
        &DFM_TO_DFM,
        &DFM_TO_DFM_OR_DDM,
        &DFM_FROM_DDM,
        &DFM_FROM_LIST_FLAT,
        &DFM_TO_LIST_FLAT,
        &DFM_TO_FLAT_NZ,
        &DFM_FROM_FLAT_NZ,
        &DFM_TO_DOD,
        &DFM_FROM_DOD,
        &DFM_TO_DOK,
        &DFM_FROM_DOK,
        &DFM_ITER_VALUES,
        &DFM_ITER_ITEMS,
        &DFM_CONVERT_TO,
        &DFM_GETITEM,
        &DFM_SETITEM,
        &DFM_EXTRACT,
        &DFM_EXTRACT_SLICE,
        &DFM_NEG,
        &DFM_DUNDER_NEG,
        &DFM_ADD,
        &DFM_SUB,
        &DFM_MUL,
        &DFM_RMUL,
        &DFM_MUL_ELEMENTWISE,
        &DFM_MATMUL,
        &DFM_ZEROS,
        &DFM_ONES,
        &DFM_EYE,
        &DFM_DIAG,
        &DFM_APPLYFUNC,
        &DFM_TRANSPOSE,
        &DFM_HSTACK,
        &DFM_VSTACK,
        &DFM_DIAGONAL,
        &DFM_IS_UPPER,
        &DFM_IS_LOWER,
        &DFM_IS_DIAGONAL,
        &DFM_IS_ZERO_MATRIX,
        &DFM_NNZ,
        &DFM_SCC,
        &DFM_DET,
        &DFM_CHARPOLY,
        &DFM_INV,
        &DFM_LU,
        &DFM_QR,
        &DFM_LU_SOLVE,
        &DFM_FFLU,
        &DFM_NULLSPACE,
        &DFM_NULLSPACE_FROM_RREF,
        &DFM_PARTICULAR,
        &DFM_LLL,
        &DFM_LLL_TRANSFORM,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::ListSubclass,
    mro: &[],
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[
        ("__hash__", || Value::None),
        ("fmt", || Value::str("dense")),
        ("is_DFM", || Value::Bool(true)),
        ("is_DDM", || Value::Bool(false)),
    ],
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_class_attrs! { ATTRS, }
