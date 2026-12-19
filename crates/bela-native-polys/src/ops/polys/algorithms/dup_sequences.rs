//! The low-level generators of the named polynomial sequences
//! (`sympy.polys.orthopolys` and `sympy.polys.appellseqs`' `dup_*`): the
//! dense coefficient list of the `n`-th polynomial over a domain `K`.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::domain::{Coef, Dom, PResult};
use bela_polys::{appellseqs as appell, orthopolys as ortho};

use super::dense::{coef_in, perr};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// The index `n` (SymPy's recurrences start at `n < 1`) and the domain,
/// the last argument.
fn signed_parts(ctx: &Ctx<'_>, a: &Args, domain: usize) -> Result<(i64, Dom)> {
    let n = ctx.index(&a.value(0), "n")?;
    let k = ctx
        .domain(&a.value(domain))?
        .ok_or_else(|| Error::Type("polynomial domain expected".into()))?;
    Ok((n, k))
}

fn parts(ctx: &Ctx<'_>, a: &Args, domain: usize) -> Result<(usize, Dom)> {
    let (n, k) = signed_parts(ctx, a, domain)?;
    Ok((usize::try_from(n).unwrap_or(0), k))
}

fn list(k: &Dom, f: Vec<Coef>) -> Value {
    Value::List(f.into_iter().map(|c| Value::element(k, c)).collect())
}

/// `f(n, K)`.
fn plain(ctx: &Ctx<'_>, a: &Args, f: fn(usize, &Dom) -> PResult<Vec<Coef>>) -> Result<Value> {
    let (n, k) = parts(ctx, a, 1)?;
    Ok(list(&k, f(n, &k).map_err(perr)?))
}

/// `f(n, a, K)`.
fn with_parameter(
    ctx: &Ctx<'_>,
    a: &Args,
    f: fn(usize, &Coef, &Dom) -> PResult<Vec<Coef>>,
) -> Result<Value> {
    let (n, k) = parts(ctx, a, 2)?;
    let parameter = coef_in(ctx, &a.value(1), &k)?;
    Ok(list(&k, f(n, &parameter, &k).map_err(perr)?))
}

macro_rules! sequence {
    ($stat:ident, $name:literal, $module:literal, [$($param:literal),*], $kernel:expr) => {
        pub static $stat: Op = Op::function(
            $name,
            concat!("sympy.polys.", $module, ".", $name),
            &[$(pos($param, Ty::Any)),*],
            Ty::Any,
            $kernel,
        );
    };
}
/// `f(n, K)` of an engine function that cannot fail.
macro_rules! total {
    ($stat:ident, $name:literal, $module:literal, $f:path) => {
        sequence!($stat, $name, $module, ["n", "K"], |ctx, a| plain(
            ctx,
            a,
            |n, k| Ok($f(n, k))
        ));
    };
}
/// `f(n, K)` of an engine function over a field.
macro_rules! partial {
    ($stat:ident, $name:literal, $module:literal, $f:path) => {
        sequence!($stat, $name, $module, ["n", "K"], |ctx, a| plain(
            ctx, a, $f
        ));
    };
}

sequence!(
    DUP_JACOBI,
    "dup_jacobi",
    "orthopolys",
    ["n", "a", "b", "K"],
    |ctx, a| {
        let (n, k) = parts(ctx, a, 3)?;
        let p = coef_in(ctx, &a.value(1), &k)?;
        let q = coef_in(ctx, &a.value(2), &k)?;
        Ok(list(&k, ortho::dup_jacobi(n, &p, &q, &k).map_err(perr)?))
    }
);
sequence!(
    DUP_GEGENBAUER,
    "dup_gegenbauer",
    "orthopolys",
    ["n", "a", "K"],
    |ctx, a| with_parameter(ctx, a, ortho::dup_gegenbauer)
);
total!(
    DUP_CHEBYSHEVT,
    "dup_chebyshevt",
    "orthopolys",
    ortho::dup_chebyshevt
);
total!(
    DUP_CHEBYSHEVU,
    "dup_chebyshevu",
    "orthopolys",
    ortho::dup_chebyshevu
);
total!(DUP_HERMITE, "dup_hermite", "orthopolys", ortho::dup_hermite);
total!(
    DUP_HERMITE_PROB,
    "dup_hermite_prob",
    "orthopolys",
    ortho::dup_hermite_prob
);
partial!(
    DUP_LEGENDRE,
    "dup_legendre",
    "orthopolys",
    ortho::dup_legendre
);
sequence!(
    DUP_LAGUERRE,
    "dup_laguerre",
    "orthopolys",
    ["n", "alpha", "K"],
    |ctx, a| with_parameter(ctx, a, ortho::dup_laguerre)
);
total!(
    DUP_SPHERICAL_BESSEL_FN,
    "dup_spherical_bessel_fn",
    "orthopolys",
    ortho::dup_spherical_bessel_fn
);
total!(
    DUP_SPHERICAL_BESSEL_FN_MINUS,
    "dup_spherical_bessel_fn_minus",
    "orthopolys",
    ortho::dup_spherical_bessel_fn_minus
);

partial!(
    DUP_BERNOULLI,
    "dup_bernoulli",
    "appellseqs",
    appell::dup_bernoulli
);
partial!(
    DUP_BERNOULLI_C,
    "dup_bernoulli_c",
    "appellseqs",
    appell::dup_bernoulli_c
);
partial!(
    DUP_GENOCCHI,
    "dup_genocchi",
    "appellseqs",
    appell::dup_genocchi
);
sequence!(
    DUP_EULER,
    "dup_euler",
    "appellseqs",
    ["n", "K"],
    |ctx, a| {
        let (n, k) = signed_parts(ctx, a, 1)?;
        let n = usize::try_from(n).map_err(|_| {
            Error::InvalidArgument("Euler polynomial degree must be nonnegative".into())
        })?;
        Ok(list(&k, appell::dup_euler(n, &k).map_err(perr)?))
    }
);
partial!(DUP_ANDRE, "dup_andre", "appellseqs", appell::dup_andre);
