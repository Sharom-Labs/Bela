//! `sympy.polys.matrices.normalforms`: the Smith and Hermite normal forms
//! of a `DomainMatrix`.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::collections::BTreeMap;
use std::sync::Arc;

use bela_core::Error;
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{DMError, DMat, Rep, SMat, normalforms as nf};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, kwonly, pos};
use crate::value::Value;

use super::super::domains::perr;
use super::{dm_err, out};

const M: &[Param] = &[pos("m", Ty::Any)];

pub static SMITH_NORMAL_FORM: Op = Op::function(
    "dm_normalforms.smith_normal_form",
    "sympy.polys.matrices.normalforms.smith_normal_form",
    M,
    Ty::Any,
    smith_normal_form,
);
pub static IS_SMITH_NORMAL_FORM: Op = Op::function(
    "dm_normalforms.is_smith_normal_form",
    "sympy.polys.matrices.normalforms.is_smith_normal_form",
    M,
    Ty::Any,
    is_smith_normal_form,
);
pub static INVARIANT_FACTORS: Op = Op::function(
    "dm_normalforms.invariant_factors",
    "sympy.polys.matrices.normalforms.invariant_factors",
    M,
    Ty::Any,
    invariant_factors,
);
pub static SMITH_NORMAL_DECOMP: Op = Op::function(
    "dm_normalforms.smith_normal_decomp",
    "sympy.polys.matrices.normalforms.smith_normal_decomp",
    M,
    Ty::Any,
    smith_normal_decomp,
);
pub static HERMITE_NORMAL_FORM: Op = Op::function(
    "dm_normalforms.hermite_normal_form",
    "sympy.polys.matrices.normalforms.hermite_normal_form",
    &[
        pos("A", Ty::Any),
        kwonly("D", Ty::Any, Lit::None),
        kwonly("check_rank", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    hermite_normal_form,
);

/// The matrix argument (`m.domain` is the first thing SymPy reads).
fn matrix(ctx: &Ctx<'_>, v: &Value) -> Result<Arc<Rep>> {
    ctx.domain_matrix(v)?.ok_or_else(|| {
        NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'domain'",
            ctx.host.type_name(v)
        )))
    })
}

type Rows = Vec<Vec<Coef>>;

/// The invariant factors of the matrix and, when `full`, the
/// transformations `s` and `t`.
#[allow(clippy::type_complexity)]
fn snf(
    ctx: &Ctx<'_>,
    a: &Args,
    full: bool,
) -> Result<(Vec<Coef>, Option<(Rows, Rows)>, Dom, (usize, usize))> {
    let r = matrix(ctx, &a.value(0))?;
    let k = r.dom().clone();
    let (rows, cols) = r.shape();
    let mut m = r.to_dense().a;
    let (invs, st) = nf::smith_normal_decomp(&mut m, &k, rows, cols, full).map_err(dm_err)?;
    Ok((invs, st, k, (rows, cols)))
}

/// `DomainMatrix.diag(invs, domain, shape)`.
fn diagonal(invs: &[Coef], k: &Dom, (rows, cols): (usize, usize)) -> SMat {
    let mut s = SMat::zeros(rows, cols, k);
    for (i, v) in invs.iter().enumerate() {
        if !v.is_zero() {
            s.a.insert(i, BTreeMap::from([(i, v.clone())]));
        }
    }
    s
}

/// `smith_normal_form(m)`: the (sparse) Smith normal form.
fn smith_normal_form(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (invs, _, k, shape) = snf(ctx, a, false)?;
    Ok(out(Rep::Sparse(diagonal(&invs, &k, shape))))
}

/// `invariant_factors(m)`: the tuple of the diagonal of the Smith normal
/// form.
fn invariant_factors(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (invs, _, k, _) = snf(ctx, a, false)?;
    Ok(Value::Tuple(
        invs.into_iter().map(|c| Value::element(&k, c)).collect(),
    ))
}

/// `smith_normal_decomp(m)`: `(a, s, t)` with `a == s * m * t` (all
/// dense).
fn smith_normal_decomp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (invs, st, k, (rows, cols)) = snf(ctx, a, true)?;
    let (s, t) = st.expect("the transformations were asked for");
    let d = diagonal(&invs, &k, (rows, cols)).to_dense();
    Ok(Value::Tuple(vec![
        out(Rep::Dense(d)),
        out(Rep::Dense(DMat::new(s, rows, rows, k.clone()))),
        out(Rep::Dense(DMat::new(t, cols, cols, k))),
    ]))
}

/// `is_smith_normal_form(m)`: diagonal, each diagonal element dividing
/// the next.
#[allow(clippy::needless_range_loop)]
fn is_smith_normal_form(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = matrix(ctx, &a.value(0))?;
    let k = r.dom().clone();
    let (rows, cols) = r.shape();
    let m = r.to_dense().a;
    for i in 0..rows {
        for j in 0..cols {
            if i != j && !m[i][j].is_zero() {
                return Ok(Value::Bool(false));
            }
        }
    }
    for i in 1..rows.min(cols) {
        if m[i - 1][i - 1].is_zero() {
            if !m[i][i].is_zero() {
                return Ok(Value::Bool(false));
            }
        } else {
            let (_, rem) = k.div(&m[i][i], &m[i - 1][i - 1]).map_err(perr)?;
            if !rem.is_zero() {
                return Ok(Value::Bool(false));
            }
        }
    }
    Ok(Value::Bool(true))
}

fn domain_error(m: &str) -> NativeError {
    dm_err(DMError::Domain(m.into()))
}

/// `hermite_normal_form(A, *, D=None, check_rank=False)`: the Hermite
/// normal form of an integer matrix, by the modulo `D` algorithm when `D`
/// is given (and, with `check_rank`, the rank is the number of rows).
fn hermite_normal_form(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = matrix(ctx, &a.value(0))?;
    if *r.dom() != Dom::ZZ {
        return Err(domain_error("Matrix must be over domain ZZ."));
    }
    let d = a.value(1);
    let modular = !d.is_none()
        && (!ctx.truthy(&a.value(2))?
            || r.convert_to(&Dom::QQ)
                .map_err(dm_err)?
                .rank()
                .map_err(dm_err)?
                == r.shape().0);
    let h = if modular {
        let Value::Int(d) = &d else {
            return Err(domain_error(
                "Modulus D must be positive element of domain ZZ.",
            ));
        };
        nf::hermite_normal_form_modulo_d(&r, &d.to_big()).map_err(dm_err)?
    } else {
        nf::hermite_normal_form(&r).map_err(dm_err)?
    };
    Ok(out(Rep::Dense(h)))
}
