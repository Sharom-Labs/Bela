//! `DomainMatrix`'s element access and its constructors from flat lists,
//! dictionaries and expressions.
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

use bela_core::{Error, Expr};
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{DMat, Rep, SMat, SRow};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::elements;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varkw};
use crate::value::Value;

use super::super::domains::dom;
use super::super::options::Options;
use super::{SELF, bad_input, dm_err, items, method, out, this};

dm_method!(
    GETITEM_SYMPY,
    "getitem_sympy",
    &[pos("self", Ty::Any), pos("i", Ty::Any), pos("j", Ty::Any)],
    getitem_sympy
);
dm_method!(
    EXTRACT,
    "extract",
    &[
        pos("self", Ty::Any),
        pos("rowslist", Ty::Any),
        pos("colslist", Ty::Any)
    ],
    extract
);
dm_method!(
    FROM_LIST_FLAT,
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
dm_method!(TO_FLAT_NZ, "to_flat_nz", SELF, to_flat_nz);
dm_method!(
    FROM_FLAT_NZ,
    "from_flat_nz",
    &[
        pos("self", Ty::Any),
        pos("elements", Ty::Any),
        pos("data", Ty::Any),
        pos("domain", Ty::Any)
    ],
    from_flat_nz
);
dm_method!(
    FROM_DOD,
    "from_dod",
    &[
        pos("cls", Ty::Any),
        pos("dod", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    from_dod,
    classmethod
);
dm_method!(
    FROM_DOD_LIKE,
    "from_dod_like",
    &[
        pos("self", Ty::Any),
        pos("dod", Ty::Any),
        opt("domain", Ty::Any, Lit::None)
    ],
    from_dod_like
);
dm_method!(
    FROM_DOK,
    "from_dok",
    &[
        pos("cls", Ty::Any),
        pos("dok", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    from_dok,
    classmethod
);
dm_method!(
    MUL_ELEMENTWISE,
    "mul_elementwise",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    mul_elementwise
);
dm_method!(
    DIAG,
    "diag",
    &[
        pos("cls", Ty::Any),
        pos("diagonal", Ty::Any),
        pos("domain", Ty::Any),
        opt("shape", Ty::Any, Lit::None)
    ],
    diag,
    classmethod
);
dm_method!(
    ZEROS,
    "zeros",
    &[
        pos("cls", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any),
        kwonly("fmt", Ty::Any, Lit::Str("sparse"))
    ],
    zeros,
    classmethod
);
dm_method!(
    FROM_LIST_SYMPY,
    "from_list_sympy",
    &[
        pos("cls", Ty::Any),
        pos("nrows", Ty::Any),
        pos("ncols", Ty::Any),
        pos("rows", Ty::Any),
        varkw("kwargs")
    ],
    from_list_sympy,
    classmethod
);
dm_method!(
    FROM_DICT_SYMPY,
    "from_dict_sympy",
    &[
        pos("cls", Ty::Any),
        pos("nrows", Ty::Any),
        pos("ncols", Ty::Any),
        pos("elemsdict", Ty::Any),
        varkw("kwargs")
    ],
    from_dict_sympy,
    classmethod
);
dm_method!(
    FROM_MATRIX,
    "from_Matrix",
    &[
        pos("cls", Ty::Any),
        pos("M", Ty::Any),
        opt("fmt", Ty::Any, Lit::Str("sparse")),
        varkw("kwargs")
    ],
    from_matrix,
    classmethod
);
dm_method!(
    GET_DOMAIN,
    "get_domain",
    &[
        pos("cls", Ty::Any),
        pos("items_sympy", Ty::Any),
        varkw("kwargs")
    ],
    get_domain,
    classmethod
);
dm_method!(
    CHOOSE_DOMAIN,
    "choose_domain",
    &[pos("self", Ty::Any), varkw("opts")],
    choose_domain
);

fn index_error(m: &str) -> NativeError {
    NativeError::Core(Error::Index(m.into()))
}

fn assertion() -> NativeError {
    NativeError::Core(Error::Assertion(String::new()))
}

fn int(n: usize) -> Value {
    Value::int(n as i64)
}

/// A Python index into a sequence of `n` items.
fn wrap(i: i64, n: usize) -> Option<usize> {
    let n = n as i64;
    (-n <= i && i < n).then(|| (if i < 0 { i + n } else { i }) as usize)
}

/// `m, n = shape`.
fn shape_of(ctx: &Ctx<'_>, v: &Value) -> Result<(usize, usize)> {
    let dim = |v: &Value| -> Result<usize> {
        let i = ctx.index(v, "shape")?;
        usize::try_from(i).map_err(|_| bad_input("Row out of range"))
    };
    match v {
        Value::Tuple(xs) | Value::List(xs) => match xs.as_slice() {
            [m, n] => Ok((dim(m)?, dim(n)?)),
            xs if xs.len() < 2 => Err(NativeError::Core(Error::InvalidArgument(format!(
                "not enough values to unpack (expected 2, got {})",
                xs.len()
            )))),
            _ => Err(NativeError::Core(Error::InvalidArgument(
                "too many values to unpack (expected 2)".into(),
            ))),
        },
        v => Err(NativeError::Core(Error::Type(format!(
            "cannot unpack non-iterable {} object",
            ctx.host.type_name(v)
        )))),
    }
}

/// The items of a dictionary.
fn mapping(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<(Value, Value)>> {
    match ctx.items(v)? {
        Some(Items::Mapping(kv)) => Ok(kv),
        _ => Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'items'",
            ctx.host.type_name(v)
        )))),
    }
}

/// The `(i, j)` of a key of a dictionary of keys.
fn pair_with<T>(
    ctx: &Ctx<'_>,
    v: &Value,
    read: impl Fn(&Value, &str) -> Result<T>,
) -> Result<(T, T)> {
    match items(ctx, v)?.as_slice() {
        [i, j] => Ok((read(i, "i")?, read(j, "j")?)),
        xs if xs.len() < 2 => Err(NativeError::Core(Error::InvalidArgument(format!(
            "not enough values to unpack (expected 2, got {})",
            xs.len()
        )))),
        _ => Err(NativeError::Core(Error::InvalidArgument(
            "too many values to unpack (expected 2)".into(),
        ))),
    }
}

fn pair(ctx: &Ctx<'_>, v: &Value) -> Result<(i64, i64)> {
    pair_with(ctx, v, |coordinate, name| ctx.index(coordinate, name))
}

/// `SDM(elemsdict, shape, domain)` of the entries (later ones replacing
/// earlier ones at the same place).
fn sparse(entries: Vec<((i64, i64), Coef)>, m: usize, n: usize, k: &Dom) -> Result<SMat> {
    let mut at: BTreeMap<(i64, i64), Coef> = BTreeMap::new();
    for (ij, c) in entries {
        at.insert(ij, c);
    }
    if at.keys().any(|&(i, _)| i < 0 || i >= m as i64) {
        return Err(bad_input("Row out of range"));
    }
    if at.keys().any(|&(_, j)| j < 0 || j >= n as i64) {
        return Err(bad_input("Column out of range"));
    }
    let mut a: BTreeMap<usize, SRow> = BTreeMap::new();
    for ((i, j), c) in at {
        a.entry(i as usize).or_default().insert(j as usize, c);
    }
    Ok(SMat::new(a, m, n, k.clone()))
}

/// The nonzero entries (`if e`).
fn nonzero(entries: Vec<((i64, i64), Coef)>) -> Vec<((i64, i64), Coef)> {
    let mut at: BTreeMap<(i64, i64), Coef> = BTreeMap::new();
    for (ij, c) in entries {
        at.insert(ij, c);
    }
    at.into_iter().filter(|(_, c)| !c.is_zero()).collect()
}

/// The entries of a dictionary of dictionaries of elements of `k`.
fn dod_entries(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Vec<((i64, i64), Coef)>> {
    let mut out = vec![];
    for (i, row) in mapping(ctx, v)? {
        let i = ctx.index(&i, "i")?;
        for (j, e) in mapping(ctx, &row)? {
            out.push(((i, ctx.index(&j, "j")?), elements::elem(ctx, &e, k)?));
        }
    }
    Ok(out)
}

/// `A.getitem_sympy(i, j)`: the element as an expression.
fn getitem_sympy(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = this(ctx, a)?;
    let (m, n) = r.shape();
    let i = ctx.index(&a.value(1), "i")?;
    let j = ctx.index(&a.value(2), "j")?;
    let (Some(i), Some(j)) = (wrap(i, m), wrap(j, n)) else {
        return Err(index_error(if r.is_dense() {
            "list index out of range"
        } else {
            "index out of range"
        }));
    };
    let c = match &*r {
        Rep::Dense(d) => d.a[i][j].clone(),
        Rep::Sparse(s) => {
            s.a.get(&i)
                .and_then(|row| row.get(&j))
                .cloned()
                .unwrap_or_else(|| s.dom.zero())
        }
    };
    Ok(Value::Expr(ctx.core.domain_to_sympy(&c, r.dom())))
}

fn indices(ctx: &Ctx<'_>, v: &Value, name: &str) -> Result<Vec<i64>> {
    items(ctx, v)?.iter().map(|i| ctx.index(i, name)).collect()
}

/// `A.extract(rowslist, colslist)`: the submatrix of those rows and
/// columns (negative indices counting from the end).
fn extract(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = this(ctx, a)?;
    let (m, n) = r.shape();
    let rows = indices(ctx, &a.value(1), "rowslist")?;
    let cols = indices(ctx, &a.value(2), "colslist")?;
    let k = r.dom();
    match &*r {
        Rep::Dense(d) => {
            let bad = || index_error("list index out of range");
            let rs = rows
                .iter()
                .map(|&i| wrap(i, m))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(bad)?;
            if rs.is_empty() {
                return Ok(out(Rep::Dense(DMat::new(vec![], 0, cols.len(), k.clone()))));
            }
            let cs = cols
                .iter()
                .map(|&j| wrap(j, n))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(bad)?;
            Ok(out(Rep::Dense(d.extract(&rs, &cs))))
        }
        Rep::Sparse(s) => {
            if s.a.is_empty() || rows.is_empty() || cols.is_empty() {
                return Ok(out(Rep::Sparse(SMat::zeros(rows.len(), cols.len(), k))));
            }
            if rows.iter().any(|&i| wrap(i, m).is_none()) {
                return Err(index_error("Row index out of range"));
            }
            if cols.iter().any(|&j| wrap(j, n).is_none()) {
                return Err(index_error("Column index out of range"));
            }
            let rs: Vec<usize> = rows.iter().filter_map(|&i| wrap(i, m)).collect();
            let cs: Vec<usize> = cols.iter().filter_map(|&j| wrap(j, n)).collect();
            Ok(out(Rep::Sparse(s.extract(&rs, &cs))))
        }
    }
}

/// `DomainMatrix.from_list_flat(elements, shape, domain)` (dense).
fn from_list_flat(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let els = items(ctx, &a.value(1))?;
    let (m, n) = shape_of(ctx, &a.value(2))?;
    let k = dom(ctx, &a.value(3))?;
    if els.len() != m * n {
        return Err(bad_input("Inconsistent flat-list shape"));
    }
    let cs = els
        .iter()
        .map(|e| elements::elem(ctx, e, &k))
        .collect::<Result<Vec<_>>>()?;
    let rows = (0..m).map(|i| cs[i * n..(i + 1) * n].to_vec()).collect();
    Ok(out(Rep::Dense(DMat::new(rows, m, n, k))))
}

/// `A.to_flat_nz()`: `(elements, (indices, shape))` of the nonzero
/// elements.
fn to_flat_nz(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = this(ctx, a)?;
    let (els, idx) = r.flat_nz();
    let (m, n) = r.shape();
    let k = r.dom();
    Ok(Value::Tuple(vec![
        Value::List(els.into_iter().map(|c| Value::element(k, c)).collect()),
        Value::Tuple(vec![
            Value::Tuple(
                idx.iter()
                    .map(|&(i, j)| Value::Tuple(vec![int(i), int(j)]))
                    .collect(),
            ),
            Value::Tuple(vec![int(m), int(n)]),
        ]),
    ]))
}

/// `A.from_flat_nz(elements, data, domain)`: the inverse of
/// `to_flat_nz`, in the format of `A`.
fn from_flat_nz(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = this(ctx, a)?;
    let els = items(ctx, &a.value(1))?;
    let data = items(ctx, &a.value(2))?;
    let [idx, shape] = data.as_slice() else {
        return Err(NativeError::Core(Error::InvalidArgument(
            if data.len() < 2 {
                format!(
                    "not enough values to unpack (expected 2, got {})",
                    data.len()
                )
            } else {
                "too many values to unpack (expected 2)".into()
            },
        )));
    };
    let k = dom(ctx, &a.value(3))?;
    use num_traits::ToPrimitive as _;
    let mut entries = BTreeMap::new();
    for (ij, e) in items(ctx, idx)?.iter().zip(&els) {
        // Retain exact keys until duplicate entries have been resolved.
        let key = pair_with(ctx, ij, |coordinate, name| ctx.index_big(coordinate, name))?;
        entries.insert(key, elements::elem(ctx, e, &k)?);
    }
    let (m, n) = shape_of(ctx, shape)?;
    let entries = entries
        .into_iter()
        .filter(|(_, value)| !value.is_zero())
        .map(|((i, j), value)| {
            let i = i.to_i64().ok_or_else(|| bad_input("Row out of range"))?;
            let j = j.to_i64().ok_or_else(|| bad_input("Column out of range"))?;
            Ok(((i, j), value))
        })
        .collect::<Result<Vec<_>>>()?;
    let s = sparse(entries, m, n, &k)?;
    Ok(out(if r.is_dense() {
        Rep::Dense(s.to_dense())
    } else {
        Rep::Sparse(s)
    }))
}

/// `DomainMatrix.from_dod(dod, shape, domain)` (sparse).
fn from_dod(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = dom(ctx, &a.value(3))?;
    let entries = dod_entries(ctx, &a.value(1), &k)?;
    let (m, n) = shape_of(ctx, &a.value(2))?;
    Ok(out(Rep::Sparse(sparse(nonzero(entries), m, n, &k)?)))
}

/// `A.from_dod_like(dod, domain=None)`: a matrix of the shape and format
/// of `A`.
fn from_dod_like(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = this(ctx, a)?;
    let kv = a.value(2);
    let k = if kv.is_none() {
        r.dom().clone()
    } else {
        dom(ctx, &kv)?
    };
    let (m, n) = r.shape();
    let entries = dod_entries(ctx, &a.value(1), &k)?;
    if !r.is_dense() {
        return Ok(out(Rep::Sparse(sparse(nonzero(entries), m, n, &k)?)));
    }
    let mut d = DMat::zeros(m, n, &k);
    for ((i, j), c) in entries {
        let (Some(i), Some(j)) = (wrap(i, m), wrap(j, n)) else {
            return Err(index_error("list assignment index out of range"));
        };
        d.a[i][j] = c;
    }
    Ok(out(Rep::Dense(d)))
}

/// `DomainMatrix.from_dok(dok, shape, domain)` (sparse).
fn from_dok(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = dom(ctx, &a.value(3))?;
    let mut entries = vec![];
    for (ij, e) in mapping(ctx, &a.value(1))? {
        entries.push((pair(ctx, &ij)?, elements::elem(ctx, &e, &k)?));
    }
    let (m, n) = shape_of(ctx, &a.value(2))?;
    Ok(out(Rep::Sparse(sparse(nonzero(entries), m, n, &k)?)))
}

/// Dense DDM constructors index a row list directly. Unlike the sparse
/// constructor, out-of-bounds coordinates are list errors rather than shape
/// validation errors. Check the coordinates before allocating the matrix.
pub(crate) fn dense_from_mapping(ctx: &Ctx<'_>, a: &Args, nested: bool) -> Result<DMat> {
    let k = dom(ctx, &a.value(3))?;
    let (m, n) = shape_of(ctx, &a.value(2))?;
    let entries = if nested {
        dod_entries(ctx, &a.value(1), &k)?
    } else {
        mapping(ctx, &a.value(1))?
            .into_iter()
            .map(|(ij, e)| Ok((pair(ctx, &ij)?, elements::elem(ctx, &e, &k)?)))
            .collect::<Result<Vec<_>>>()?
    };
    let entries = entries
        .into_iter()
        .map(|((i, j), c)| {
            let i = usize::try_from(i)
                .ok()
                .filter(|&i| i < m)
                .ok_or_else(|| index_error("list index out of range"))?;
            let j = usize::try_from(j)
                .ok()
                .filter(|&j| j < n)
                .ok_or_else(|| index_error("list assignment index out of range"))?;
            Ok((i, j, c))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut result = DMat::zeros(m, n, &k);
    for (i, j, coefficient) in entries {
        result.a[i][j] = coefficient;
    }
    Ok(result)
}

/// `A.mul_elementwise(B)`.
fn mul_elementwise(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = this(ctx, a)?;
    let bv = a.value(1);
    let Some(y) = ctx.domain_matrix(&bv)? else {
        return Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'domain'",
            ctx.host.type_name(&bv)
        ))));
    };
    if x.dom() != y.dom() {
        return Err(assertion());
    }
    match (&*x, &*y) {
        (Rep::Dense(p), Rep::Dense(q)) => {
            if p.rows != q.rows || p.cols != q.cols {
                return Err(assertion());
            }
            Ok(out(Rep::Dense(p.mul_elementwise(q))))
        }
        (Rep::Sparse(p), Rep::Sparse(q)) => {
            Ok(out(Rep::Sparse(p.mul_elementwise(q).map_err(dm_err)?)))
        }
        (Rep::Dense(p), Rep::Sparse(q)) => {
            if p.rows != q.rows || p.cols != q.cols {
                return Err(assertion());
            }
            Ok(out(Rep::Dense(p.mul_elementwise(&q.to_dense()))))
        }
        (Rep::Sparse(p), Rep::Dense(_)) => Ok(out(Rep::Sparse(
            p.mul_elementwise(&y.to_sparse()).map_err(dm_err)?,
        ))),
    }
}

/// `DomainMatrix.diag(diagonal, domain, shape=None)` (sparse).
fn diag(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let els = items(ctx, &a.value(1))?;
    let k = dom(ctx, &a.value(2))?;
    let shape = a.value(3);
    let (m, n) = if shape.is_none() {
        (els.len(), els.len())
    } else {
        shape_of(ctx, &shape)?
    };
    let mut entries = vec![];
    for (i, e) in els.iter().enumerate() {
        entries.push(((i as i64, i as i64), elements::elem(ctx, e, &k)?));
    }
    Ok(out(Rep::Sparse(sparse(nonzero(entries), m, n, &k)?)))
}

/// `DomainMatrix.zeros(shape, domain, *, fmt='sparse')` (sparse whatever
/// `fmt`).
fn zeros(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (m, n) = shape_of(ctx, &a.value(1))?;
    let k = dom(ctx, &a.value(2))?;
    Ok(out(Rep::Sparse(SMat::zeros(m, n, &k))))
}

/// `construct_domain(items, **kwargs)`.
fn construct(ctx: &Ctx<'_>, a: &Args, exprs: &[Expr]) -> Result<(Dom, Vec<Coef>)> {
    let opts = Options::build(ctx, &[], &a.varkw)?.poly_opts();
    let core = ctx.core;
    Ok(ctx.detached(|| core.construct_domain_opts(exprs, &opts))?)
}

fn dimension(ctx: &Ctx<'_>, v: &Value, name: &str) -> Result<i64> {
    ctx.index(v, name)
}

/// The dense matrix of `rows` of expressions over the domain
/// `construct_domain` makes of them.
fn list_sympy(
    ctx: &Ctx<'_>,
    a: &Args,
    nrows: i64,
    ncols: i64,
    rows: &[Vec<Value>],
) -> Result<Value> {
    if rows.len() as i64 != nrows || rows.iter().any(|r| r.len() as i64 != ncols) {
        return Err(assertion());
    }
    let exprs = rows
        .iter()
        .flatten()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let (k, cs) = construct(ctx, a, &exprs)?;
    let (m, n) = (rows.len(), ncols.max(0) as usize);
    let rows = (0..m).map(|i| cs[i * n..(i + 1) * n].to_vec()).collect();
    Ok(out(Rep::Dense(DMat::new(rows, m, n, k))))
}

/// `DomainMatrix.from_list_sympy(nrows, ncols, rows, **kwargs)`.
fn from_list_sympy(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let list_dimension = |v: &Value, name: &str| {
        dimension(ctx, v, name).map_err(|error| match error {
            NativeError::Core(Error::Overflow(_)) => assertion(),
            other => other,
        })
    };
    let nrows = list_dimension(&a.value(1), "nrows")?;
    let ncols = list_dimension(&a.value(2), "ncols")?;
    let rows = items(ctx, &a.value(3))?
        .iter()
        .map(|r| items(ctx, r))
        .collect::<Result<Vec<_>>>()?;
    list_sympy(ctx, a, nrows, ncols, &rows)
}

/// The sparse matrix of the entries (expressions, zeros kept) over the
/// domain `construct_domain` makes of them.
fn dict_sympy(
    ctx: &Ctx<'_>,
    a: &Args,
    nrows: i64,
    ncols: i64,
    entries: &[((i64, i64), Value)],
) -> Result<Value> {
    if entries.iter().any(|&((i, _), _)| i < 0 || i >= nrows) {
        return Err(bad_input("Row out of range"));
    }
    if entries.iter().any(|&((_, j), _)| j < 0 || j >= ncols) {
        return Err(bad_input("Column out of range"));
    }
    let exprs = entries
        .iter()
        .map(|(_, v)| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let (k, cs) = construct(ctx, a, &exprs)?;
    let placed = entries.iter().map(|(ij, _)| *ij).zip(cs).collect();
    let (m, n) = (nrows.max(0) as usize, ncols.max(0) as usize);
    Ok(out(Rep::Sparse(sparse(placed, m, n, &k)?)))
}

/// `DomainMatrix.from_dict_sympy(nrows, ncols, elemsdict, **kwargs)`.
fn from_dict_sympy(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let nrows = dimension(ctx, &a.value(1), "nrows")?;
    let ncols = dimension(ctx, &a.value(2), "ncols")?;
    let mut entries = vec![];
    for (i, row) in mapping(ctx, &a.value(3))? {
        let i = ctx.index(&i, "i")?;
        for (j, e) in mapping(ctx, &row)? {
            entries.push(((i, ctx.index(&j, "j")?), e));
        }
    }
    dict_sympy(ctx, a, nrows, ncols, &entries)
}

/// `DomainMatrix.from_Matrix(M, fmt='sparse', **kwargs)`.
fn from_matrix(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
        ctx.core,
        ctx.host,
        "matrix.data",
        &a.value(1),
    )?;
    let (rows, cols) = (m.rows, m.cols);
    let dense = ctx.string_value(&a.value(2)).as_deref() == Some("dense");
    if dense {
        let lists: Vec<Vec<Value>> = (0..rows)
            .map(|i| {
                (0..cols)
                    .map(|j| Value::Expr(m.data[i * cols + j].clone()))
                    .collect()
            })
            .collect();
        return list_sympy(ctx, a, rows as i64, cols as i64, &lists);
    }
    let mut entries = vec![];
    for i in 0..rows {
        for j in 0..cols {
            let e = Value::Expr(m.data[i * cols + j].clone());
            if ctx.truthy(&e)? {
                entries.push(((i as i64, j as i64), e));
            }
        }
    }
    dict_sympy(ctx, a, rows as i64, cols as i64, &entries)
}

/// `DomainMatrix.get_domain(items_sympy, **kwargs)`: `(K, items_K)` of
/// `construct_domain`.
fn get_domain(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let obj = a.value(1);
    let (keys, vals): (Option<Vec<Value>>, Vec<Value>) = match ctx.items(&obj)? {
        Some(Items::Mapping(kv)) => {
            let (ks, vs) = kv.into_iter().unzip();
            (Some(ks), vs)
        }
        Some(Items::Set(xs) | Items::Sequence(xs)) => (None, xs),
        None => {
            let e = ctx.sympify_expr(&obj)?;
            let (k, cs) = construct(ctx, a, &[e])?;
            let c = cs.into_iter().next().expect("one coefficient");
            let c = Value::element(&k, c);
            return Ok(Value::Tuple(vec![Value::Domain(k), c]));
        }
    };
    let exprs = vals
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let (k, cs) = construct(ctx, a, &exprs)?;
    let els: Vec<Value> = cs.into_iter().map(|c| Value::element(&k, c)).collect();
    let els = match keys {
        Some(ks) => Value::Dict(ks.into_iter().zip(els).collect()),
        None => Value::List(els),
    };
    Ok(Value::Tuple(vec![Value::Domain(k), els]))
}

/// `A.choose_domain(**opts)`: over the domain `construct_domain` makes
/// of the nonzero elements.
fn choose_domain(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r: Arc<Rep> = this(ctx, a)?;
    let (els, idx) = r.flat_nz();
    let k0 = r.dom();
    let exprs: Vec<Expr> = els
        .iter()
        .map(|c| ctx.core.domain_to_sympy(c, k0))
        .collect();
    let (k, cs) = construct(ctx, a, &exprs)?;
    Ok(out(r.from_flat_nz(cs, &idx, &k)))
}
