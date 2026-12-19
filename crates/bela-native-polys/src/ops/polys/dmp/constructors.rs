//! Common DMP constructors: conversion is distinct from trusted `new`.
use super::super::dense::basic;
use super::{apply, domain, from_rep, value};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Ty, pos};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{Op, Value};

macro_rules! from_list {
    ($id:ident, $name:literal, $sympy:literal) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[
                pos("cls", Ty::Any),
                pos("rep", Ty::Any),
                pos("lev", Ty::Any),
                pos("dom", Ty::Any),
            ],
            Ty::Any,
            |ctx, a| {
                let lev = super::calculus::integer(ctx, &a.value(2))?;
                let dom = domain(ctx, &a.value(3))?;
                let rep = if $sympy {
                    apply(
                        ctx,
                        &basic::DMP_FROM_SYMPY,
                        vec![a.value(1), Value::int(lev), Value::Domain(dom.clone())],
                    )?
                } else {
                    apply(
                        ctx,
                        &basic::DMP_CONVERT,
                        vec![
                            a.value(1),
                            Value::int(lev),
                            Value::None,
                            Value::Domain(dom.clone()),
                        ],
                    )?
                };
                let lev = usize::try_from(lev).map_err(|_| {
                    bela_core::Error::InvalidArgument("invalid polynomial level".into())
                })?;
                Ok(value(from_rep(ctx, rep, lev, dom)?))
            },
        )
        .classmethod();
    };
}
from_list!(FROM_LIST, "from_list", false);
from_list!(FROM_SYMPY_LIST, "from_sympy_list", true);
pub static FROM_DICT: Op = Op::method(
    "DMP.from_dict",
    "sympy.polys.polyclasses.DMP.from_dict",
    "DMP",
    &[
        pos("cls", Ty::Any),
        pos("rep", Ty::Any),
        pos("lev", Ty::Any),
        pos("dom", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let lev = super::calculus::integer(ctx, &a.value(2))?;
        let dom = domain(ctx, &a.value(3))?;
        let rep = apply(
            ctx,
            &basic::DMP_FROM_DICT,
            vec![a.value(1), Value::int(lev), Value::Domain(dom.clone())],
        )?;
        let lev = usize::try_from(lev)
            .map_err(|_| bela_core::Error::InvalidArgument("invalid polynomial level".into()))?;
        Ok(value(from_rep(ctx, rep, lev, dom)?))
    },
)
.classmethod();
macro_rules! constant {
    ($id:ident, $name:literal, $one:literal) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[
                pos("cls", Ty::Any),
                pos("lev", Ty::Any),
                pos("dom", Ty::Any),
            ],
            Ty::Any,
            |ctx, a| {
                let lev = super::calculus::integer(ctx, &a.value(1))?;
                let dom = domain(ctx, &a.value(2))?;
                let lev = usize::try_from(lev).map_err(|_| {
                    bela_core::Error::InvalidArgument("invalid polynomial level".into())
                })?;
                let mut rep = Value::List(if $one {
                    vec![Value::element(&dom, dom.one())]
                } else {
                    vec![]
                });
                for _ in 0..lev {
                    rep = Value::List(vec![rep]);
                }
                Ok(value(from_rep(ctx, rep, lev, dom)?))
            },
        )
        .classmethod();
    };
}
constant!(ZERO, "zero", false);
constant!(ONE, "one", true);
pub static FROM_MONOMS_COEFFS: Op = Op::method(
    "DMP.from_monoms_coeffs",
    "sympy.polys.polyclasses.DMP.from_monoms_coeffs",
    "DMP",
    &[
        pos("cls", Ty::Any),
        pos("monoms", Ty::Any),
        pos("coeffs", Ty::Any),
        pos("lev", Ty::Any),
        pos("dom", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        // Reference: cls(dict(list(zip(monoms, coeffs))), dom, lev).
        // Create both iterators first; zip consumes left, then right, one pair
        // at a time. Materialize all pairs before dictionary hashing begins.
        let monoms = ctx.host.iterator(&a.value(1))?;
        let coefficients = ctx.host.iterator(&a.value(2))?;
        let mut pairs = vec![];
        while let Some(monomial) = ctx.host.next_object(&monoms)? {
            let Some(coefficient) = ctx.host.next_object(&coefficients)? else {
                break;
            };
            pairs.push((monomial, coefficient));
        }
        let mapping = ctx.host.dictionary(pairs)?;
        if ctx
            .host
            .same_object(&a.value(0), &Value::Class("DMP".into()))
            || matches!(a.value(0), Value::Class(name) if name.as_ref() == "DMP_Python")
        {
            // Preserve the pinned default's list-only constructor failure.
            return Err(super::super::dense::poly_error(
                "CoercionFailed",
                "expected list, got <class 'dict'>".into(),
            ));
        }
        // A genuine caller-supplied class/factory, never the default Python
        // DMP method. Its allocation result and exception identity survive.
        ctx.host
            .call_object(&a.value(0), vec![mapping, a.value(4), a.value(3)])
    },
)
.classmethod()
.borrow_objects();
