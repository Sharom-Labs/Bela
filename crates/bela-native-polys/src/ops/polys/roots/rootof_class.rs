//! The root classes' constructors and class methods
//! (`sympy.polys.rootoftools`): `RootOf.__new__`, `ComplexRootOf.__new__`,
//! `ComplexRootOf.real_roots`/`all_roots`/`clear_cache` and
//! `RootSum.__new__`, over the engine's root isolation
//! (`bela_polytools::rootof`) and `RootSum` constructor.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::RootofRootsContext as _;
use bela_polytools::prelude::RootsumContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::{Error, Expr};

use super::polyroots::crootof;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

const CROOTOF_PARAMS: [crate::op::Param; 6] = [
    pos("cls", Ty::Any),
    pos("f", Ty::Any),
    pos("x", Ty::Expr),
    opt("index", Ty::Any, Lit::None),
    opt("radicals", Ty::Truthy, Lit::Bool(false)),
    opt("expand", Ty::Truthy, Lit::Bool(true)),
];

/// `RootOf(f, x, index=None, radicals=True, expand=True)`: SymPy's
/// `rootof(...)`.
pub static ROOTOF_NEW: Op = Op::method(
    "RootOf.__new__",
    "sympy.polys.rootoftools.RootOf.__new__",
    "RootOf",
    &[
        pos("cls", Ty::Any),
        pos("f", Ty::Any),
        pos("x", Ty::Expr),
        opt("index", Ty::Any, Lit::None),
        opt("radicals", Ty::Truthy, Lit::Bool(true)),
        opt("expand", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    crootof_new,
);

/// `ComplexRootOf(f, x, index=None, radicals=False, expand=True)`.
pub static CROOTOF_NEW: Op = Op::method(
    "ComplexRootOf.__new__",
    "sympy.polys.rootoftools.ComplexRootOf.__new__",
    "ComplexRootOf",
    &CROOTOF_PARAMS,
    Ty::Any,
    crootof_new,
);

fn crootof_new(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    crootof(
        ctx,
        &a.value(1),
        a.expr(ctx, 2)?,
        a.value(3),
        a.truthy(ctx, 4)?,
    )
}

const ROOTS_PARAMS: [crate::op::Param; 3] = [
    pos("cls", Ty::Any),
    pos("poly", Ty::Any),
    opt("radicals", Ty::Truthy, Lit::Bool(true)),
];

/// `ComplexRootOf.real_roots(poly, radicals=True)`.
pub static CROOTOF_REAL_ROOTS: Op = Op::method(
    "ComplexRootOf.real_roots",
    "sympy.polys.rootoftools.ComplexRootOf.real_roots",
    "ComplexRootOf",
    &ROOTS_PARAMS,
    Ty::Any,
    |ctx, a| roots(ctx, a, false),
)
.classmethod();

/// `ComplexRootOf.all_roots(poly, radicals=True)`.
pub static CROOTOF_ALL_ROOTS: Op = Op::method(
    "ComplexRootOf.all_roots",
    "sympy.polys.rootoftools.ComplexRootOf.all_roots",
    "ComplexRootOf",
    &ROOTS_PARAMS,
    Ty::Any,
    |ctx, a| roots(ctx, a, true),
)
.classmethod();

/// `cls._get_roots(method, poly, radicals)`: `poly` a `Poly` (SymPy reads
/// `poly.is_univariate` first).
fn roots(ctx: &Ctx<'_>, a: &Args, all: bool) -> Result<Value> {
    let poly = a.value(1);
    let Some((p, _)) = ctx.poly_of(&poly)? else {
        return Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'is_univariate'",
            ctx.host.type_name(&poly)
        ))));
    };
    let radicals = a.truthy(ctx, 2)?;
    let core = ctx.core;
    let rs = ctx.detached(|| {
        if all {
            core.rootof_all_roots(&p, radicals)
        } else {
            core.rootof_real_roots(&p, radicals)
        }
    })?;
    Ok(Value::List(rs.into_iter().map(Value::Expr).collect()))
}

/// `ComplexRootOf.clear_cache()`: the isolating intervals of every root
/// are forgotten.
pub static CROOTOF_CLEAR_CACHE: Op = Op::method(
    "ComplexRootOf.clear_cache",
    "sympy.polys.rootoftools.ComplexRootOf.clear_cache",
    "ComplexRootOf",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |ctx, _| {
        ctx.core.rootof_clear_cache();
        Ok(Value::None)
    },
)
.classmethod();

/// `RootSum(expr, func=None, x=None, auto=True, quadratic=False)`.
pub static ROOTSUM_NEW: Op = Op::method(
    "RootSum.__new__",
    "sympy.polys.rootoftools.RootSum.__new__",
    "RootSum",
    &[
        pos("cls", Ty::Any),
        pos("expr", Ty::Any),
        opt("func", Ty::Any, Lit::None),
        opt("x", Ty::Any, Lit::None),
        opt("auto", Ty::Truthy, Lit::Bool(true)),
        opt("quadratic", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    rootsum_new,
);

fn rootsum_new(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let func = a.value(2);
    // SymPy: a `Lambda`, else `Lambda(poly.gen, func(poly.gen))` of a
    // function of one argument (`is_Function` and `1 in func.nargs`); the
    // engine puts the generator for the placeholder variable (`rename`).
    let (func, rename) = match &func {
        Value::None => (None, false),
        Value::Expr(e) if bela_core::lambda::is_lambda(e) => (Some(e.clone()), false),
        f if is_function_class(ctx, f) => {
            let d = ctx.core.dummy(Some("x"), &[], None)?;
            let body = ctx.call_value(f, vec![Value::Expr(d.clone())])?;
            let body = ctx.sympify_expr(&body)?;
            (Some(ctx.core.lambda1(&d, &body)?), true)
        }
        f => {
            return Err(NativeError::Core(Error::InvalidArgument(format!(
                "expected a univariate function, got {}",
                ctx.host.to_str(f)?
            ))));
        }
    };
    let expr = a.value(1);
    let expr = match ctx.poly_of(&expr)? {
        Some((p, _)) => ctx.core.poly_as_expr(&p),
        None => ctx.sympify_expr(&expr)?,
    };
    let x: Option<Expr> = match a.value(3) {
        Value::None => None,
        v => Some(ctx.sympify_expr(&v)?),
    };
    let (auto, quadratic) = (a.truthy(ctx, 4)?, a.truthy(ctx, 5)?);
    let core = ctx.core;
    let r = ctx
        .detached(|| core.rootsum_new(&expr, func.as_ref(), x.as_ref(), auto, quadratic, rename))?;
    Ok(Value::Expr(r))
}

/// `getattr(func, 'is_Function', False)` with one argument accepted: a
/// built-in function class natively (`bela_val_class("sin")`), the host's
/// flag otherwise.
fn is_function_class(ctx: &Ctx<'_>, f: &Value) -> bool {
    match f {
        Value::Class(name) => bela_core::Func::from_name(name)
            .is_some_and(|func| func.arity() <= 1 && 1 <= func.max_arity()),
        _ => ctx.host.flag(f, "is_Function"),
    }
}
