//! `DomainMatrix`'s arithmetic methods (which, unlike the operators, don't
//! unify domains or formats), stacking, unification and element views.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;

use bela_core::Error;
use bela_polys::domain::Dom;
use bela_polys::matrices::Rep;

use super::domainmatrix::{dm_err, out, this};
use crate::bind::Args;
use crate::context::Ctx;
use crate::elements;
use crate::error::{NativeError, Result};
use crate::op::{Kernel, Lit, Op, Param, Ty, kwonly, pos, varargs};
use crate::value::Value;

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
        )
        .borrow_objects();
    };
}

const A: &[Param] = &[pos("A", Ty::Any)];
const AB: &[Param] = &[pos("A", Ty::Any), pos("B", Ty::Any)];
const A_LOWER_B: &[Param] = &[pos("A", Ty::Any), pos("b", Ty::Any)];
const A_LAMDA: &[Param] = &[pos("A", Ty::Any), pos("lamda", Ty::Any)];
const A_STACK: &[Param] = &[pos("A", Ty::Any), varargs("B", Ty::Any)];
const SELF: &[Param] = &[pos("self", Ty::Any)];

dm_method!(ADD, "add", AB, add);
dm_method!(SUB, "sub", AB, sub);
dm_method!(NEG, "neg", A, neg);
dm_method!(MUL, "mul", A_LOWER_B, mul);
dm_method!(RMUL, "rmul", A_LOWER_B, rmul);
dm_method!(MATMUL, "matmul", AB, matmul);
dm_method!(SCALARMUL, "scalarmul", A_LAMDA, scalarmul);
dm_method!(RSCALARMUL, "rscalarmul", A_LAMDA, rscalarmul);
dm_method!(POW, "pow", &[pos("A", Ty::Any), pos("n", Ty::Any)], pow);
dm_method!(HSTACK, "hstack", A_STACK, hstack);
dm_method!(VSTACK, "vstack", A_STACK, vstack);
dm_method!(UNIFY_EQ, "unify_eq", AB, unify_eq);
dm_method!(
    UNIFY,
    "unify",
    &[
        pos("self", Ty::Any),
        varargs("others", Ty::Any),
        kwonly("fmt", Ty::Any, Lit::None)
    ],
    unify
);
dm_method!(COPY, "copy", SELF, copy);
dm_method!(FLAT, "flat", SELF, flat);
dm_method!(DIAGONAL, "diagonal", SELF, diagonal);
dm_method!(TO_DOD, "to_dod", SELF, to_dod);
dm_method!(TO_DOK, "to_dok", SELF, to_dok);

/// Another `DomainMatrix` argument.
fn other(ctx: &Ctx<'_>, v: &Value) -> Result<Arc<Rep>> {
    ctx.domain_matrix(v)?.ok_or_else(|| {
        NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'rep'",
            ctx.host.type_name(v)
        )))
    })
}

fn others(ctx: &Ctx<'_>, a: &Args) -> Result<Vec<Rep>> {
    a.varargs
        .iter()
        .map(|v| other(ctx, v).map(Arc::unwrap_or_clone))
        .collect()
}

fn add(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (this(ctx, a)?, other(ctx, &a.value(1))?);
    Ok(out(x.add(&y).map_err(dm_err)?))
}

fn sub(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (this(ctx, a)?, other(ctx, &a.value(1))?);
    Ok(out(x.sub(&y).map_err(dm_err)?))
}

fn neg(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(out(this(ctx, a)?.neg()))
}

fn matmul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (this(ctx, a)?, other(ctx, &a.value(1))?);
    Ok(out(x.matmul(&y).map_err(dm_err)?))
}

fn scalar(ctx: &Ctx<'_>, a: &Args, reverse: bool, zero_check: bool) -> Result<Value> {
    let m = this(ctx, a)?;
    let c = elements::elem(ctx, &a.value(1), m.dom())?;
    Ok(out(if zero_check {
        m.scalarmul(&c, reverse)
    } else {
        m.mul_scalar(&c, reverse)
    }))
}

fn mul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    scalar(ctx, a, false, false)
}

fn rmul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    scalar(ctx, a, true, false)
}

fn scalarmul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    scalar(ctx, a, false, true)
}

fn rscalarmul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    scalar(ctx, a, true, true)
}

fn pow(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let n = ctx.index(&a.value(1), "n")?;
    let (r, c) = m.shape();
    if n == 1 && r == c {
        return Ok(a.value(0));
    }
    Ok(out(m.pow(n).map_err(dm_err)?))
}

fn hstack(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    Ok(out(m.hstack(&others(ctx, a)?).map_err(dm_err)?))
}

fn vstack(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    Ok(out(m.vstack(&others(ctx, a)?).map_err(dm_err)?))
}

fn unify_eq(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (this(ctx, a)?, other(ctx, &a.value(1))?);
    if x.shape() != y.shape() {
        return Ok(Value::Bool(false));
    }
    let v = Rep::unify_domains(&[(*x).clone(), (*y).clone()]).map_err(dm_err)?;
    Ok(Value::Bool(v[0] == v[1]))
}

/// `A.unify(*others, fmt=None)`: the domains unified, then (when they
/// differ) the formats.
fn unify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    crate::ops::polys_dm_arithmetic75::unify(ctx, a)
}

fn copy(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(out((*this(ctx, a)?).clone()))
}

fn el(k: &Dom, c: &bela_polys::domain::Coef) -> Value {
    Value::element(k, c.clone())
}

fn flat(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let d = m.to_dense();
    Ok(Value::List(
        d.a.iter().flatten().map(|c| el(&d.dom, c)).collect(),
    ))
}

fn diagonal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let k = m.dom().clone();
    let cs = match &*m {
        Rep::Dense(d) => d.diagonal(),
        Rep::Sparse(s) => s.diagonal(),
    };
    Ok(Value::List(cs.iter().map(|c| el(&k, c)).collect()))
}

fn to_dod(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let s = m.to_sparse();
    Ok(Value::Dict(
        s.a.iter()
            .map(|(i, r)| {
                (
                    Value::int(*i as i64),
                    Value::Dict(
                        r.iter()
                            .map(|(j, c)| (Value::int(*j as i64), el(&s.dom, c)))
                            .collect(),
                    ),
                )
            })
            .collect(),
    ))
}

fn to_dok(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let s = m.to_sparse();
    let mut kv = vec![];
    for (i, r) in &s.a {
        for (j, c) in r {
            kv.push((
                Value::Tuple(vec![Value::int(*i as i64), Value::int(*j as i64)]),
                el(&s.dom, c),
            ));
        }
    }
    Ok(Value::Dict(kv))
}
