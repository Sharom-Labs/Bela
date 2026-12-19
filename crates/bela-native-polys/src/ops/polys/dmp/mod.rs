//! Common DMP policy over owned level/domain-bearing dense values.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[path = "advanced.rs"]
pub mod advanced;
#[path = "algebra.rs"]
pub mod algebra;
#[path = "calculus.rs"]
pub mod calculus;
#[path = "comparison.rs"]
pub mod comparison;
#[path = "constructors.rs"]
pub mod constructors;
#[path = "ground.rs"]
pub mod ground;
#[path = "operators.rs"]
pub mod operators;
#[path = "presentation.rs"]
pub mod presentation;
#[path = "protocols.rs"]
pub mod protocols;
#[path = "python_backend.rs"]
pub mod python_backend;
#[path = "roots.rs"]
pub mod roots;
#[path = "shape.rs"]
pub mod shape;
#[path = "truth.rs"]
pub mod truth;

use super::dense::{dmp_in, perr};
use crate::dense_polynomial::DensePolynomialValue as Dense;
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::densebasic as db;
use bela_polys::{densearith as da, domain::Dom};

pub static NEW: Op = Op::method(
    "DMP.new",
    "sympy.polys.polyclasses.DMP.new",
    "DMP",
    &[
        pos("cls", Ty::Any),
        pos("rep", Ty::Any),
        pos("dom", Ty::Any),
        pos("lev", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let level = ctx.index(&a.value(3), "lev")?;
        let level = usize::try_from(level)
            .map_err(|_| Error::InvalidArgument("invalid polynomial level".into()))?;
        let domain = domain(ctx, &a.value(2))?;
        // `DMP.new` is the reference's trusted, non-normalizing constructor.
        // General DMP(...) validation/stripping is a separate consumer.
        Ok(value(from_rep(ctx, a.value(1), level, domain)?))
    },
)
.classmethod();

macro_rules! unary {
    ($id:ident, $name:literal, $body:expr, $dup:ident, $tree:ident) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let f = polynomial(&a.value(0))?;
                if f.lev == 0 {
                    let rep = apply(
                        ctx,
                        &super::dense::arith::$dup,
                        vec![f.representation(), Value::Domain(f.dom.clone())],
                    )?;
                    return Ok(value(from_rep(ctx, rep, 0, f.dom.clone())?));
                }
                if let Some(raw) = &f.raw_rep
                    && let Some(result) = super::dense::mirror::tree::run(
                        ctx,
                        &f.dom,
                        &[raw],
                        &[],
                        f.lev,
                        super::dense::mirror::tree::Operation::$tree,
                    )
                {
                    return Ok(value(from_rep(ctx, result?, f.lev, f.dom.clone())?));
                }
                let rep = ($body)(&f.rep, f.lev, &f.dom);
                Ok(value(Dense {
                    rep,
                    lev: f.lev,
                    dom: f.dom.clone(),
                    raw_rep: None,
                    source: None,
                }))
            },
        );
    };
}
unary!(NEG, "neg", da::dmp_neg, DUP_NEG, Neg);
unary!(ABS, "abs", da::dmp_abs, DUP_ABS, Abs);
unary!(SQR, "sqr", da::dmp_sqr, DUP_SQR, Sqr);
macro_rules! binary {
    ($id:ident, $name:literal, $body:expr, $dup:ident, $tree:ident) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any), pos("g", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let (f, g) = unify(ctx, &a.value(0), &a.value(1))?;
                if f.lev == 0 {
                    let rep = apply(
                        ctx,
                        &super::dense::arith::$dup,
                        vec![
                            f.representation(),
                            g.representation(),
                            Value::Domain(f.dom.clone()),
                        ],
                    )?;
                    return Ok(value(from_rep(ctx, rep, 0, f.dom.clone())?));
                }
                if f.raw_rep.is_some() || g.raw_rep.is_some() {
                    let (fr, gr) = (f.representation(), g.representation());
                    if let Some(result) = super::dense::mirror::tree::run(
                        ctx,
                        &f.dom,
                        &[&fr, &gr],
                        &[],
                        f.lev,
                        super::dense::mirror::tree::Operation::$tree,
                    ) {
                        return Ok(value(from_rep(ctx, result?, f.lev, f.dom.clone())?));
                    }
                }
                let rep = ($body)(&f.rep, &g.rep, f.lev, &f.dom);
                Ok(value(Dense {
                    rep,
                    lev: f.lev,
                    dom: f.dom.clone(),
                    raw_rep: None,
                    source: None,
                }))
            },
        );
    };
}
binary!(ADD, "add", da::dmp_add, DUP_ADD, Add);
binary!(SUB, "sub", da::dmp_sub, DUP_SUB, Sub);
binary!(MUL, "mul", da::dmp_mul, DUP_MUL, Mul);

pub static TO_LIST: Op = Op::method(
    "DMP.to_list",
    "sympy.polys.polyclasses.DMP.to_list",
    "DMP",
    &[pos("f", Ty::Any)],
    Ty::Any,
    |_, a| Ok(polynomial(&a.value(0))?.to_list()),
);
pub static CONVERT: Op = Op::method(
    "DMP.convert",
    "sympy.polys.polyclasses.DMP.convert",
    "DMP",
    &[pos("f", Ty::Any), pos("dom", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        Ok(value(convert(&f, &domain(ctx, &a.value(1))?)))
    },
);
pub static UNIFY: Op = Op::method(
    "DMP.unify_DMP",
    "sympy.polys.polyclasses.DMP.unify_DMP",
    "DMP",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (f, g) = unify(ctx, &a.value(0), &a.value(1))?;
        Ok(Value::Tuple(vec![value(f), value(g)]))
    },
);

pub fn value(f: Dense) -> Value {
    Value::DensePolynomial(Arc::new(f))
}
fn polynomial(value: &Value) -> Result<Arc<Dense>> {
    match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let f = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(f.clone())
        }
        _ => Err(Error::Type("dense polynomial expected".into()).into()),
    }
}
fn domain(ctx: &Ctx<'_>, value: &Value) -> Result<Dom> {
    ctx.domain(value)?
        .ok_or_else(|| Error::Type("polynomial domain expected".into()).into())
}
fn convert(f: &Dense, domain: &Dom) -> Dense {
    if &f.dom == domain {
        return f.clone();
    }
    Dense {
        rep: if &f.dom == domain {
            f.rep.clone()
        } else {
            db::dmp_convert(&f.rep, f.lev, &f.dom, domain)
        },
        lev: f.lev,
        dom: domain.clone(),
        raw_rep: None,
        source: None,
    }
}
fn unify(ctx: &Ctx<'_>, first: &Value, second: &Value) -> Result<(Dense, Dense)> {
    let f = polynomial(first)?;
    let g = match second {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let g = crate::models::transport::DENSE_POLYNOMIAL
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    g.lev == f.lev
                } =>
        {
            let g = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            g
        }
        _ => {
            return Err(super::dense::poly_error(
                "UnificationFailed",
                format!(
                    "Cannot unify {} with {}",
                    f.py_repr()?,
                    ctx.host.repr(second)?
                ),
            ));
        }
    };
    let domain = f.dom.unify(&g.dom, None).map_err(perr)?;
    Ok((convert(&f, &domain), convert(g, &domain)))
}

/// Compose common operations by descriptor, never via frozen by-name dispatch.
fn apply(ctx: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Result<Value> {
    op.run(
        ctx,
        &crate::bind(op, values, Vec::<(String, Value)>::new())?,
    )
}
pub fn from_rep(ctx: &Ctx<'_>, raw: Value, lev: usize, dom: Dom) -> Result<Dense> {
    Ok(Dense {
        rep: dmp_in(
            ctx,
            &crate::object::argument::adapt(ctx, raw.clone())?,
            lev,
            &dom,
        )?,
        lev,
        dom,
        raw_rep: Some(raw),
        source: None,
    })
}
