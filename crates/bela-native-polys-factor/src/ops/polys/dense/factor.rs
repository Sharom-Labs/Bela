//! `sympy.polys.factortools`: factorization over `ZZ` (Zassenhaus' and
//! Wang's algorithms) and over the other domains.
#![allow(clippy::type_complexity)]

#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_bigint::BigInt;
use bela_core::Error;
use bela_polys::densebasic::Dmp;
use bela_polys::domain::{Coef, Dom};
use bela_polys_factor::factortools as ft;

use super::{dfn, dmp_in, map_items};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::value::Value;
use bela_native_polys::ops::polys::dense::sqf::alg_of;

/// `[(t, k), ...]` with each `t` in `u + 1` variables.
fn factors_in(ctx: &Ctx<'_>, v: &Value, u: usize, k: &Dom) -> Result<Vec<(Dmp, usize)>> {
    map_items(ctx, v, |item| {
        let pair = map_items(ctx, item, |x| Ok(x.clone()))?;
        if pair.len() != 2 {
            return Err(NativeError::Core(Error::InvalidArgument(format!(
                "expected a (factor, multiplicity) pair, got {} items",
                pair.len()
            ))));
        }
        Ok((
            dmp_in(ctx, &pair[0], u, k)?,
            super::usize_arg(ctx, &pair[1], "k")?,
        ))
    })
}

fn big(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    match v {
        Value::Int(i) => Ok(i.to_big()),
        v => Ok(ctx.host.int(v)?.to_big()),
    }
}

fn ints(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<BigInt>> {
    map_items(ctx, v, |x| big(ctx, x))
}

fn coefs(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Vec<Coef>> {
    super::coefs_in(ctx, v, k)
}

fn dmps_in(ctx: &Ctx<'_>, v: &Value, u: usize, k: &Dom) -> Result<Vec<Dmp>> {
    map_items(ctx, v, |f| dmp_in(ctx, f, u, k))
}

/// The `zz` algorithms run over `ZZ` only. SymPy runs them on any domain's
/// elements, with a garbage result, an unrelated error or a correct one by
/// chance; bela refuses (see docs/known-differences.md).
fn zz_only(k: &Dom) -> Result<()> {
    if matches!(k, Dom::ZZ) {
        return Ok(());
    }
    Err(NativeError::Core(Error::NotImplemented(format!(
        "this algorithm works over ZZ only, got {}",
        k.name()
    ))))
}

dfn!(DUP_TRIAL_DIVISION, "factortools", ctx, dup_trial_division(f: dup[K], factors: dups[K], K: dom) => ft::dup_trial_division(&f, &factors, &K));
dfn!(DMP_TRIAL_DIVISION, "factortools", ctx, dmp_trial_division(f: dmp[u, K], factors: dmps[u, K], u: usize, K: dom) =>
    ft::dmp_trial_division(&f, &factors, u, &K));
dfn!(DUP_ZZ_MIGNOTTE_BOUND, "factortools", ctx, dup_zz_mignotte_bound(f: dup[K], K: dom) => { zz_only(&K)?;
    // SymPy's bound is a SymPy Integer (`_ceil(bound / 2) * 2` of binomials).
    Value::Expr(ctx.core.number(bela_core::Number::Integer(bela_core::Integer::from_big(ft::dup_zz_mignotte_bound(&f))))) });
dfn!(DMP_ZZ_MIGNOTTE_BOUND, "factortools", ctx, dmp_zz_mignotte_bound(f: dmp[u, K], u: usize, K: dom) => { zz_only(&K)?; ft::dmp_zz_mignotte_bound(&f, u) });
dfn!(DUP_ZZ_HENSEL_STEP, "factortools", ctx, dup_zz_hensel_step(m: obj, f: dup[K], g: dup[K], h: dup[K], s: dup[K], t: dup[K], K: dom) => { zz_only(&K)?;
    ft::dup_zz_hensel_step(&big(ctx, &m)?, &f, &g, &h, &s, &t) });
dfn!(DUP_ZZ_HENSEL_LIFT, "factortools", ctx, dup_zz_hensel_lift(p: obj, f: dup[K], f_list: dups[K], l: obj, K: dom) => { zz_only(&K)?;
    let signed = ctx.index(&p, "p")?;
    // Modulo either unit, the split sees only the zero residue. The
    // single-factor path still computes powers with the original sign.
    let modulus = if signed == -1 {
        1
    } else {
        usize::try_from(signed).map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))? as u64
    };
    let host = super::reversion::Host { context: ctx, domain: &K };
    let result = ft::hensel_source::lift(&host, modulus, &Value::int(signed), &f, &f_list, &l).map_err(|error| match error {
        ft::hensel_source::LiftError::Protocol(error) => error,
        ft::hensel_source::LiftError::Algebra(error) => super::perr(error),
    })?;
    Value::List(result.into_iter().map(Value::List).collect()) });
dfn!(DUP_ZZ_ZASSENHAUS, "factortools", ctx, dup_zz_zassenhaus(f: dup[K], K: dom) => { zz_only(&K)?; ft::dup_zz_zassenhaus(&f) });
dfn!(DUP_ZZ_I_FACTOR, "factortools", ctx, dup_zz_i_factor(f: dup[K0], K0: dom) => gaussian(&Dmp::L(f), 0, &K0, Dom::ZZ_I, ft::dmp_zz_i_factor));
dfn!(DMP_ZZ_I_FACTOR, "factortools", ctx, dmp_zz_i_factor(f: dmp[u, K0], u: usize, K0: dom) => gaussian(&f, u, &K0, Dom::ZZ_I, ft::dmp_zz_i_factor));
dfn!(DUP_QQ_I_FACTOR, "factortools", ctx, dup_qq_i_factor(f: dup[K0], K0: dom) => gaussian(&Dmp::L(f), 0, &K0, Dom::QQ_I, ft::dmp_qq_i_factor));
dfn!(DMP_QQ_I_FACTOR, "factortools", ctx, dmp_qq_i_factor(f: dmp[u, K0], u: usize, K0: dom) => gaussian(&f, u, &K0, Dom::QQ_I, ft::dmp_qq_i_factor));
dfn!(DUP_GF_FACTOR, "factortools", ctx, dup_gf_factor(f: dup[K], K: dom) => bela_polys::gfdomain::dup_gf_factor(&f, &K));
dfn!(DUP_EXT_FACTOR, "factortools", ctx, dup_ext_factor(f: dup[K], K: dom) =>
    alg_of(&K).and_then(|a| bela_polys_factor::algfactor::dup_ext_factor(&f, a)));
dfn!(DMP_EXT_FACTOR, "factortools", ctx, dmp_ext_factor(f: dmp[u, K], u: usize, K: dom) =>
    alg_of(&K).and_then(|a| bela_polys_factor::algfactor::dmp_ext_factor(&f, u, a)));
dfn!(DUP_ZZ_IRREDUCIBLE_P, "factortools", ctx, dup_zz_irreducible_p(f: dup[K], K: dom) => { zz_only(&K)?; ft::dup_zz_irreducible_p(&f).then_some(true) });
dfn!(DUP_CYCLOTOMIC_P, "factortools", ctx, dup_cyclotomic_p(f: dup[K], K: dom, irreducible: bool = false) => ft::dup_cyclotomic_p(&f, &K, irreducible));
dfn!(DUP_ZZ_CYCLOTOMIC_POLY, "factortools", ctx, dup_zz_cyclotomic_poly(n: obj, K: dom) => {
    let not_integer = || -> Result<NativeError> {
        Ok(Error::InvalidArgument(format!("{} is not an integer", ctx.host.to_str(&n)?)).into())
    };
    if ctx.host.builtin_type_is(&n, "bool", true)? {
        return Err(not_integer()?);
    }
    let n = match ctx.index(&n, "n") {
        Ok(n) => n,
        Err(NativeError::Core(Error::Type(_))) => return Err(not_integer()?),
        Err(error) => return Err(error),
    };
    if n <= 0 {
        return Err(Error::Index(format!("'m' must be positive, got {n}")).into());
    }
    ft::dup_zz_cyclotomic_poly(n as u64)
});
dfn!(DUP_ZZ_CYCLOTOMIC_FACTOR, "factortools", ctx, dup_zz_cyclotomic_factor(f: dup[K], K: dom) => { zz_only(&K)?; ft::dup_zz_cyclotomic_factor(&f) });
dfn!(DUP_ZZ_FACTOR_SQF, "factortools", ctx, dup_zz_factor_sqf(f: dup[K], K: dom) => { zz_only(&K)?; ft::dup_zz_factor_sqf(&f) });
dfn!(DUP_ZZ_FACTOR, "factortools", ctx, dup_zz_factor(f: obj, K: dom) => super::factor_entry::factor(ctx, &f, &K)?);

/// Opt-in integer-domain contract; the SymPy entry retains its source-domain
/// coercions and errors for compatibility.
pub static DUP_ZZ_FACTOR_NATIVE: crate::op::Op = crate::op::Op::function(
    "dup_zz_factor_native",
    "sympy_bela.polys.factortools.dup_zz_factor_native",
    &[
        crate::op::pos("f", crate::op::Ty::Any),
        crate::op::pos("K", crate::op::Ty::Any),
    ],
    crate::op::Ty::Any,
    |ctx, args| {
        let domain = super::super::domains::dom(ctx, &args.value(1))?;
        zz_only(&domain)?;
        super::factor_entry::factor(ctx, &args.value(0), &domain)
    },
);

dfn!(DMP_ZZ_WANG_NON_DIVISORS, "factortools", ctx, dmp_zz_wang_non_divisors(E: obj, cs: obj, ct: obj, K: dom) =>
    ft::dmp_zz_wang_non_divisors(&ints(ctx, &E)?, &big(ctx, &cs)?, &big(ctx, &ct)?));
dfn!(DMP_ZZ_WANG_TEST_POINTS, "factortools", ctx, dmp_zz_wang_test_points(f: dmp[u, K], T: obj, ct: obj, A: obj, u: usize, K: dom) => {
    zz_only(&K)?;
    let t = factors_in(ctx, &T, u.saturating_sub(1), &K)?;
    ft::dmp_zz_wang_test_points(&f, &t, &big(ctx, &ct)?, &coefs(ctx, &A, &K)?, u)
});
dfn!(DMP_ZZ_WANG_LEAD_COEFFS, "factortools", ctx, dmp_zz_wang_lead_coeffs(f: dmp[u, K], T: obj, cs: obj, E: obj, H: dups[K], A: obj, u: usize, K: dom) => {
    zz_only(&K)?;
    let t = factors_in(ctx, &T, u.saturating_sub(1), &K)?;
    ft::dmp_zz_wang_lead_coeffs(&f, &t, &big(ctx, &cs)?, &ints(ctx, &E)?, &H, &coefs(ctx, &A, &K)?, u)
});
dfn!(DUP_ZZ_DIOPHANTINE, "factortools", ctx, dup_zz_diophantine(F: dups[K], m: usize, p: obj, K: dom) => { zz_only(&K)?; ft::dup_zz_diophantine(&F, m, &big(ctx, &p)?) });
dfn!(DMP_ZZ_DIOPHANTINE, "factortools", ctx, dmp_zz_diophantine(F: dmps[u, K], c: dmp[u, K], A: obj, d: usize, p: obj, u: usize, K: dom) => {
    zz_only(&K)?;
    let a = coefs(ctx, &A, &K)?;
    if a.is_empty() && u > 0 {
        return Err(NativeError::Core(Error::InvalidArgument(
            "univariate diophantine equations need univariate polynomials".into(),
        )));
    }
    ft::dmp_zz_diophantine(&F, &c, &a, d, &big(ctx, &p)?, u)
});
dfn!(DMP_ZZ_WANG_HENSEL_LIFTING, "factortools", ctx, dmp_zz_wang_hensel_lifting(f: dmp[u, K], H: dups[K], LC: obj, A: obj, p: obj, u: usize, K: dom) => {
    zz_only(&K)?;
    let lc = dmps_in(ctx, &LC, u.saturating_sub(1), &K)?;
    ft::dmp_zz_wang_hensel_lifting(&f, &H, &lc, &coefs(ctx, &A, &K)?, &big(ctx, &p)?, u)
});
// `dmp_zz_wang(f, u, K, mod=None, seed=None)`: by hand (`mod` is a Rust
// keyword, which `dfn!` can't name).
pub static DMP_ZZ_WANG: crate::op::Op = crate::op::Op::function(
    "dmp_zz_wang",
    "sympy.polys.factortools.dmp_zz_wang",
    &[
        crate::op::pos("f", crate::op::Ty::Any),
        crate::op::pos("u", crate::op::Ty::Any),
        crate::op::pos("K", crate::op::Ty::Any),
        crate::op::opt("mod", crate::op::Ty::Any, crate::op::Lit::None),
        crate::op::opt("seed", crate::op::Ty::Any, crate::op::Lit::None),
    ],
    crate::op::Ty::Any,
    dmp_zz_wang,
);

fn dmp_zz_wang(ctx: &Ctx<'_>, a: &crate::bind::Args) -> Result<Value> {
    let u = super::usize_arg(ctx, &a.value(1), "u")?;
    let k = super::super::domains::dom(ctx, &a.value(2))?;
    let f = dmp_in(ctx, &a.value(0), u, &k)?;
    zz_only(&k)?;
    let m = a.value(3);
    let modulus = if m.is_none() {
        None
    } else {
        Some(ctx.index(&m, "mod")?)
    };
    super::IntoVal::val(ft::dmp_zz_wang(&f, u, modulus), ctx, Some(&k))
}
dfn!(DMP_ZZ_FACTOR, "factortools", ctx, dmp_zz_factor(f: dmp[u, K], u: usize, K: dom) => { zz_only(&K)?; ft::dmp_zz_factor(&f, u) });
dfn!(DUP_FACTOR_LIST, "factortools", ctx, dup_factor_list(f: dup[K0], K0: dom) => ft::dup_factor_list(&f, &K0));
dfn!(DUP_FACTOR_LIST_INCLUDE, "factortools", ctx, dup_factor_list_include(f: dup[K], K: dom) => ft::dup_factor_list_include(&f, &K));
dfn!(DMP_FACTOR_LIST, "factortools", ctx, dmp_factor_list(f: dmp[u, K0], u: usize, K0: dom) => ft::dmp_factor_list(&f, u, &K0));
dfn!(DMP_FACTOR_LIST_INCLUDE, "factortools", ctx, dmp_factor_list_include(f: dmp[u, K], u: usize, K: dom) => ft::dmp_factor_list_include(&f, u, &K));
dfn!(DUP_IRREDUCIBLE_P, "factortools", ctx, dup_irreducible_p(f: dup[K], K: dom) => ft::dup_irreducible_p(&f, &K));
dfn!(DMP_IRREDUCIBLE_P, "factortools", ctx, dmp_irreducible_p(f: dmp[u, K], u: usize, K: dom) => ft::dmp_irreducible_p(&f, u, &K));

fn gaussian(
    f: &Dmp,
    u: usize,
    k: &Dom,
    want: Dom,
    factor: fn(&Dmp, usize) -> bela_polys::domain::PResult<(Coef, ft::Factors<Dmp>)>,
) -> bela_polys::domain::PResult<(Coef, ft::Factors<Dmp>)> {
    if *k != want {
        return Err(bela_polys::domain::PolyError::Domain(format!(
            "expected {}, got {}",
            want.name(),
            k.name()
        )));
    }
    factor(f, u)
}
