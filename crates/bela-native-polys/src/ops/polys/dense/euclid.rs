//! `sympy.polys.euclidtools`: extended Euclid, polynomial remainder
//! sequences, resultants and discriminants, gcds and lcms.
#![allow(clippy::type_complexity)]

#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::densebasic::Dmp;
use bela_polys::domain::{Coef, Dom, PResult};
use bela_polys::euclidtools as eu;

use super::{Either, Lower, dfn, univariate};

fn l(f: &Dmp) -> &[Coef] {
    f.leaf()
}

fn wrap(r: PResult<(Vec<Coef>, Vec<Coef>, Vec<Coef>)>) -> PResult<(Dmp, Dmp, Dmp)> {
    r.map(|(a, b, c)| (Dmp::L(a), Dmp::L(b), Dmp::L(c)))
}

type Gcd = PResult<(Dmp, Dmp, Dmp)>;

/// A `dmp_*` gcd with its `dup_*` form for `u == 0`.
fn gcd3(
    f: &Dmp,
    g: &Dmp,
    u: usize,
    k: &Dom,
    dup: fn(&[Coef], &[Coef], &Dom) -> PResult<(Vec<Coef>, Vec<Coef>, Vec<Coef>)>,
    dmp: fn(&Dmp, &Dmp, usize, &Dom) -> Gcd,
) -> Gcd {
    if u == 0 {
        wrap(dup(l(f), l(g), k))
    } else {
        dmp(f, g, u, k)
    }
}

type Res = Either<Either<(Coef, Vec<Vec<Coef>>), (Dmp, Vec<Dmp>)>, Either<Coef, Dmp>>;

fn resultant(f: &Dmp, g: &Dmp, u: usize, k: &Dom, prs: bool) -> PResult<Res> {
    Ok(match (u, prs) {
        (0, true) => Either::A(Either::A(eu::dup_prs_resultant(l(f), l(g), k)?)),
        (0, false) => Either::B(Either::A(eu::dup_resultant(l(f), l(g), k)?)),
        (_, true) => Either::A(Either::B(eu::dmp_prs_resultant(f, g, u, k)?)),
        (_, false) => Either::B(Either::B(eu::dmp_resultant(f, g, u, k)?)),
    })
}

pub static DUP_HALF_GCDEX: crate::Op = raw_binary(
    "dup_half_gcdex",
    "sympy.polys.euclidtools.dup_half_gcdex",
    |c, a| {
        use super::IntoVal;
        let (k, f, g) = binary_inputs(c, a)?;
        let (s, h) = eu::dup_half_gcdex(&f, &g, &k).map_err(super::perr)?;
        let source = if g.is_empty() && f.first().is_some_and(|lc| k.is_one(lc)) {
            Some(a.value(0))
        } else if f.is_empty() && g.first().is_some_and(|lc| k.is_one(lc)) {
            Some(a.value(1))
        } else {
            None
        };
        Ok(crate::Value::Tuple(vec![
            s.val(c, Some(&k))?,
            source.unwrap_or(h.val(c, Some(&k))?),
        ]))
    },
);
dfn!(DMP_HALF_GCDEX, "euclidtools", ctx, dmp_half_gcdex(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => {
    univariate(u)?;
    eu::dup_half_gcdex(l(&f), l(&g), &K)
});
dfn!(DUP_GCDEX, "euclidtools", ctx, dup_gcdex(f: dup[K], g: dup[K], K: dom) => eu::dup_gcdex(&f, &g, &K));
dfn!(DMP_GCDEX, "euclidtools", ctx, dmp_gcdex(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => {
    univariate(u)?;
    eu::dup_gcdex(l(&f), l(&g), &K)
});
dfn!(DUP_INVERT, "euclidtools", ctx, dup_invert(f: dup[K], g: dup[K], K: dom) => eu::dup_invert(&f, &g, &K));
dfn!(DMP_INVERT, "euclidtools", ctx, dmp_invert(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => {
    univariate(u)?;
    eu::dup_invert(l(&f), l(&g), &K)
});
pub static DUP_EUCLIDEAN_PRS: crate::Op = raw_binary(
    "dup_euclidean_prs",
    "sympy.polys.euclidtools.dup_euclidean_prs",
    |c, a| prs_with_origins(c, a, eu::dup_euclidean_prs),
);
fn borrowed_dup(c: &crate::Ctx<'_>, value: &crate::Value, k: &Dom) -> crate::Result<Vec<Coef>> {
    crate::object::iter::items(c, value)?
        .iter()
        .map(|v| super::coef_in(c, v, k))
        .collect()
}
fn binary_inputs(
    c: &crate::Ctx<'_>,
    a: &crate::Args,
) -> crate::Result<(Dom, Vec<Coef>, Vec<Coef>)> {
    let k = crate::ops::polys::domains::dom(c, &a.value(2))?;
    let f = borrowed_dup(c, &a.value(0), &k)?;
    let g = borrowed_dup(c, &a.value(1), &k)?;
    Ok((k, f, g))
}
fn prs_with_origins(
    c: &crate::Ctx<'_>,
    a: &crate::Args,
    compute: fn(&[Coef], &[Coef], &Dom) -> PResult<Vec<Vec<Coef>>>,
) -> crate::Result<crate::Value> {
    let (k, f, g) = binary_inputs(c, a)?;
    let prs = compute(&f, &g, &k).map_err(super::perr)?;
    // The two starting rows are the supplied sequences, not new coefficients.
    prs_rows(c, a, prs, &k, 0)
}
fn prs_rows(
    c: &crate::Ctx<'_>,
    a: &crate::Args,
    prs: Vec<Vec<Coef>>,
    k: &Dom,
    first: usize,
) -> crate::Result<crate::Value> {
    use super::IntoVal;
    let mut rows = Vec::with_capacity(prs.len());
    for (index, poly) in prs.into_iter().enumerate() {
        rows.push(match index {
            0 => a.value(first),
            1 => a.value(1 - first),
            _ => poly.val(c, Some(k))?,
        });
    }
    Ok(crate::Value::List(rows))
}
const RAW_BINARY_PARAMS: &[crate::op::Param] = &[
    crate::op::pos("f", crate::Ty::Any),
    crate::op::pos("g", crate::Ty::Any),
    crate::op::pos("K", crate::Ty::Any),
];
pub(super) const fn raw_binary(
    name: &'static str,
    home: &'static str,
    kernel: crate::op::Kernel,
) -> crate::Op {
    crate::Op::function(name, home, RAW_BINARY_PARAMS, crate::Ty::Any, kernel).borrow_objects()
}
dfn!(DMP_EUCLIDEAN_PRS, "euclidtools", ctx, dmp_euclidean_prs(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => {
    univariate(u)?;
    eu::dup_euclidean_prs(l(&f), l(&g), &K)
});
pub static DUP_PRIMITIVE_PRS: crate::Op = raw_binary(
    "dup_primitive_prs",
    "sympy.polys.euclidtools.dup_primitive_prs",
    |c, a| prs_with_origins(c, a, eu::dup_primitive_prs),
);
dfn!(DMP_PRIMITIVE_PRS, "euclidtools", ctx, dmp_primitive_prs(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => {
    univariate(u)?;
    eu::dup_primitive_prs(l(&f), l(&g), &K)
});
pub static DUP_INNER_SUBRESULTANTS: crate::Op = raw_binary(
    "dup_inner_subresultants",
    "sympy.polys.euclidtools.dup_inner_subresultants",
    |c, a| {
        use super::IntoVal;
        let (k, f, g) = binary_inputs(c, a)?;
        let (prs, scalars) = eu::dup_inner_subresultants(&f, &g, &k).map_err(super::perr)?;
        Ok(crate::Value::Tuple(vec![
            prs_rows(c, a, prs, &k, usize::from(f.len() < g.len()))?,
            scalars.val(c, Some(&k))?,
        ]))
    },
);
dfn!(DMP_INNER_SUBRESULTANTS, "euclidtools", ctx, dmp_inner_subresultants(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => {
    if u == 0 {
        eu::dup_inner_subresultants(l(&f), l(&g), &K)
            .map(|(r, s)| (r.into_iter().map(Dmp::L).collect::<Vec<_>>(), s.into_iter().map(Lower::Ground).collect::<Vec<_>>()))
    } else {
        eu::dmp_inner_subresultants(&f, &g, u, &K)
            .map(|(r, s)| (r, s.into_iter().map(Lower::Poly).collect::<Vec<_>>()))
    }
});
pub static DUP_SUBRESULTANTS: crate::Op = raw_binary(
    "dup_subresultants",
    "sympy.polys.euclidtools.dup_subresultants",
    |c, a| {
        let (k, f, g) = binary_inputs(c, a)?;
        let prs = eu::dup_subresultants(&f, &g, &k).map_err(super::perr)?;
        prs_rows(c, a, prs, &k, usize::from(f.len() < g.len()))
    },
);
dfn!(DMP_SUBRESULTANTS, "euclidtools", ctx, dmp_subresultants(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => {
    if u == 0 {
        eu::dup_subresultants(l(&f), l(&g), &K).map(|v| v.into_iter().map(Dmp::L).collect::<Vec<_>>())
    } else {
        eu::dmp_subresultants(&f, &g, u, &K)
    }
});
pub static DUP_PRS_RESULTANT: crate::Op = raw_binary(
    "dup_prs_resultant",
    "sympy.polys.euclidtools.dup_prs_resultant",
    |c, a| {
        use super::IntoVal;
        let (k, f, g) = binary_inputs(c, a)?;
        let (res, prs) = eu::dup_prs_resultant(&f, &g, &k).map_err(super::perr)?;
        Ok(crate::Value::Tuple(vec![
            res.val(c, Some(&k))?,
            prs_rows(c, a, prs, &k, usize::from(f.len() < g.len()))?,
        ]))
    },
);
dfn!(DMP_PRS_RESULTANT, "euclidtools", ctx, dmp_prs_resultant(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => resultant(&f, &g, u, &K, true));
dfn!(DUP_RESULTANT, "euclidtools", ctx, dup_resultant(f: dup[K], g: dup[K], K: dom, includePRS: bool = false) =>
    resultant(&Dmp::L(f), &Dmp::L(g), 0, &K, includePRS));
dfn!(DMP_RESULTANT, "euclidtools", ctx, dmp_resultant(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom, includePRS: bool = false) =>
    resultant(&f, &g, u, &K, includePRS));
// `dmp_zz_collins_resultant` and `dmp_qq_collins_resultant`: SymPy's
// modular (Collins) resultant over `ZZ` and `QQ`; the resultant is the
// same however it's computed, so these take the subresultant PRS's.
dfn!(DMP_ZZ_COLLINS_RESULTANT, "euclidtools", ctx, dmp_zz_collins_resultant(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) =>
    resultant(&f, &g, u, &K, false));
dfn!(DMP_QQ_COLLINS_RESULTANT, "euclidtools", ctx, dmp_qq_collins_resultant(f: dmp[u, K0], g: dmp[u, K0], u: usize, K0: dom) =>
    resultant(&f, &g, u, &K0, false));
dfn!(DUP_DISCRIMINANT, "euclidtools", ctx, dup_discriminant(f: dup[K], K: dom) => eu::dup_discriminant(&f, &K));
dfn!(DMP_DISCRIMINANT, "euclidtools", ctx, dmp_discriminant(f: dmp[u, K], u: usize, K: dom) => {
    if u == 0 {
        eu::dup_discriminant(l(&f), &K).map(Lower::Ground)
    } else {
        eu::dmp_discriminant(&f, u, &K).map(Lower::Poly)
    }
});
pub static DUP_RR_PRS_GCD: crate::Op = raw_binary(
    "dup_rr_prs_gcd",
    "sympy.polys.euclidtools.dup_rr_prs_gcd",
    |c, a| gcd_with_origins(c, a, eu::dup_rr_prs_gcd, GcdOrigins::Ring, false),
);
pub static DUP_FF_PRS_GCD: crate::Op = raw_binary(
    "dup_ff_prs_gcd",
    "sympy.polys.euclidtools.dup_ff_prs_gcd",
    |c, a| gcd_with_origins(c, a, eu::dup_ff_prs_gcd, GcdOrigins::Field, false),
);
dfn!(DMP_RR_PRS_GCD, "euclidtools", ctx, dmp_rr_prs_gcd(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) =>
    gcd3(&f, &g, u, &K, eu::dup_rr_prs_gcd, eu::dmp_rr_prs_gcd));
dfn!(DMP_FF_PRS_GCD, "euclidtools", ctx, dmp_ff_prs_gcd(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) =>
    gcd3(&f, &g, u, &K, eu::dup_ff_prs_gcd, eu::dmp_ff_prs_gcd));
pub static DUP_ZZ_HEU_GCD: crate::Op = raw_binary(
    "dup_zz_heu_gcd",
    "sympy.polys.euclidtools.dup_zz_heu_gcd",
    |c, a| {
        use super::IntoVal;
        let k = crate::ops::polys::domains::dom(c, &a.value(2))?;
        let f = borrowed_dup(c, &a.value(0), &k)?;
        let g = borrowed_dup(c, &a.value(1), &k)?;
        let (h, cff, cfg) = eu::dup_zz_heu_gcd(&f, &g, &k).map_err(super::perr)?;
        // The trivial ring GCD returns a nonnegative input as-is, but
        // computes new coefficients when it normalizes a negative input.
        let h = match (f.first(), g.first()) {
            (Some(lc), None) if k.is_nonnegative(lc) => a.value(0),
            (None, Some(lc)) if k.is_nonnegative(lc) => a.value(1),
            _ => h.val(c, Some(&k))?,
        };
        Ok(crate::Value::Tuple(vec![
            h,
            cff.val(c, Some(&k))?,
            cfg.val(c, Some(&k))?,
        ]))
    },
);
dfn!(DMP_ZZ_HEU_GCD, "euclidtools", ctx, dmp_zz_heu_gcd(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) =>
    gcd3(&f, &g, u, &K, eu::dup_zz_heu_gcd, eu::dmp_zz_heu_gcd));
dfn!(DUP_QQ_HEU_GCD, "euclidtools", ctx, dup_qq_heu_gcd(f: dup[K0], g: dup[K0], K0: dom) => eu::dup_qq_heu_gcd(&f, &g, &K0));
dfn!(DMP_QQ_HEU_GCD, "euclidtools", ctx, dmp_qq_heu_gcd(f: dmp[u, K0], g: dmp[u, K0], u: usize, K0: dom) =>
    gcd3(&f, &g, u, &K0, eu::dup_qq_heu_gcd, eu::dmp_qq_heu_gcd));
pub static DUP_INNER_GCD: crate::Op = raw_binary(
    "dup_inner_gcd",
    "sympy.polys.euclidtools.dup_inner_gcd",
    |c, a| gcd_with_origins(c, a, eu::dup_inner_gcd, GcdOrigins::Domain, false),
);
#[derive(Clone, Copy)]
enum GcdOrigins {
    Domain,
    Ring,
    Field,
}
fn gcd_with_origins(
    c: &crate::Ctx<'_>,
    a: &crate::Args,
    compute: fn(&[Coef], &[Coef], &Dom) -> PResult<eu::Gcd<Vec<Coef>>>,
    origins: GcdOrigins,
    only_gcd: bool,
) -> crate::Result<crate::Value> {
    use super::IntoVal;
    let (k, f, g) = binary_inputs(c, a)?;
    let (h, cff, cfg) = compute(&f, &g, &k).map_err(super::perr)?;
    let (field, can_borrow) = match origins {
        GcdOrigins::Domain => (k.is_field(), !k.is_float()),
        GcdOrigins::Ring => (false, true),
        GcdOrigins::Field => (true, true),
    };
    // Trivial ring gcd returns the nonnegative input unchanged; monic
    // normalization over a field also returns an already monic input.
    // Float domains explicitly convert through the exact domain and back.
    let original = if can_borrow && (f.is_empty() != g.is_empty()) {
        let (source, poly) = if f.is_empty() {
            (a.value(1), &g)
        } else {
            (a.value(0), &f)
        };
        let unchanged = if field {
            k.is_one(&poly[0])
        } else {
            k.is_nonnegative(&poly[0])
        };
        unchanged.then_some(source)
    } else {
        None
    };
    let h = original.unwrap_or(h.val(c, Some(&k))?);
    if only_gcd {
        return Ok(h);
    }
    let mut result = vec![h, cff.val(c, Some(&k))?, cfg.val(c, Some(&k))?];
    if field && can_borrow && (f.is_empty() != g.is_empty()) {
        let (index, input) = if f.is_empty() {
            (2, a.value(1))
        } else {
            (1, a.value(0))
        };
        result[index] = crate::Value::List(vec![crate::object::slot::get_item(
            c,
            &input,
            &crate::Value::int(0),
        )?]);
    }
    Ok(crate::Value::Tuple(result))
}
dfn!(DMP_INNER_GCD, "euclidtools", ctx, dmp_inner_gcd(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) =>
    gcd3(&f, &g, u, &K, eu::dup_inner_gcd, eu::dmp_inner_gcd));
pub static DUP_GCD: crate::Op = raw_binary("dup_gcd", "sympy.polys.euclidtools.dup_gcd", |c, a| {
    gcd_with_origins(c, a, eu::dup_inner_gcd, GcdOrigins::Domain, true)
});
const SOURCE_BINARY_PARAMS: &[crate::op::Param] = &[
    crate::op::pos("f", crate::Ty::Any),
    crate::op::pos("g", crate::Ty::Any),
    crate::op::pos("u", crate::Ty::Any),
    crate::op::pos("K", crate::Ty::Any),
];
pub static DMP_GCD: crate::Op = crate::Op::function(
    "dmp_gcd",
    "sympy.polys.euclidtools.dmp_gcd",
    SOURCE_BINARY_PARAMS,
    crate::Ty::Any,
    |c, a| {
        let level = c.index(&a.value(2), "u")?;
        let k = crate::ops::polys::domains::dom(c, &a.value(3))?;
        super::primitive_source::gcd(c, &a.value(0), &a.value(1), level, &k)
    },
)
.borrow_objects();
dfn!(DUP_LCM, "euclidtools", ctx, dup_lcm(f: dup[K], g: dup[K], K: dom) => eu::dup_lcm(&f, &g, &K));
dfn!(DUP_RR_LCM, "euclidtools", ctx, dup_rr_lcm(f: dup[K], g: dup[K], K: dom) => eu::dup_rr_lcm(&f,&g,&K));
dfn!(DUP_FF_LCM, "euclidtools", ctx, dup_ff_lcm(f: dup[K], g: dup[K], K: dom) => eu::dup_ff_lcm(&f, &g, &K));
dfn!(DMP_RR_LCM, "euclidtools", ctx, dmp_rr_lcm(f: dmp[u,K], g: dmp[u,K], u: usize, K: dom) => eu::dmp_rr_lcm(&f,&g,u,&K));
pub static DMP_FF_LCM: crate::Op = crate::Op::function(
    "dmp_ff_lcm",
    "sympy.polys.euclidtools.dmp_ff_lcm",
    SOURCE_BINARY_PARAMS,
    crate::Ty::Any,
    |c, a| {
        let level = c.index(&a.value(2), "u")?;
        let k = crate::ops::polys::domains::dom(c, &a.value(3))?;
        super::primitive_source::field_lcm(c, &a.value(0), &a.value(1), level, &k)
    },
)
.borrow_objects();
dfn!(DMP_LCM, "euclidtools", ctx, dmp_lcm(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom) => eu::dmp_lcm(&f, &g, u, &K));
const SOURCE_UNARY_PARAMS: &[crate::op::Param] = &[
    crate::op::pos("f", crate::Ty::Any),
    crate::op::pos("u", crate::Ty::Any),
    crate::op::pos("K", crate::Ty::Any),
];
pub static DMP_CONTENT: crate::Op = crate::Op::function(
    "dmp_content",
    "sympy.polys.euclidtools.dmp_content",
    SOURCE_UNARY_PARAMS,
    crate::Ty::Any,
    |c, a| {
        let level = c.index(&a.value(1), "u")?;
        let k = crate::ops::polys::domains::dom(c, &a.value(2))?;
        super::primitive_source::content(c, &a.value(0), level, &k)
    },
)
.borrow_objects();
pub static DMP_PRIMITIVE: crate::Op = crate::Op::function(
    "dmp_primitive",
    "sympy.polys.euclidtools.dmp_primitive",
    SOURCE_UNARY_PARAMS,
    crate::Ty::Any,
    |c, a| {
        let level = c.index(&a.value(1), "u")?;
        let k = crate::ops::polys::domains::dom(c, &a.value(2))?;
        super::primitive_source::primitive(c, &a.value(0), level, &k)
    },
)
.borrow_objects();
dfn!(DUP_CANCEL, "euclidtools", ctx, dup_cancel(f: dup[K], g: dup[K], K: dom, include: bool = true) =>
    cancel(&Dmp::L(f), &Dmp::L(g), 0, &K, include));
dfn!(DMP_CANCEL, "euclidtools", ctx, dmp_cancel(f: dmp[u, K], g: dmp[u, K], u: usize, K: dom, include: bool = true) =>
    cancel(&f, &g, u, &K, include));

fn cancel(
    f: &Dmp,
    g: &Dmp,
    u: usize,
    k: &Dom,
    include: bool,
) -> PResult<Either<(Dmp, Dmp), (Coef, Coef, Dmp, Dmp)>> {
    Ok(if include {
        Either::A(eu::dmp_cancel(f, g, u, k)?)
    } else {
        Either::B(eu::dmp_cancel_parts(f, g, u, k)?)
    })
}

dfn!(DMP_ZZ_MODULAR_RESULTANT, "euclidtools", ctx, dmp_zz_modular_resultant(f: dmp[u, K], g: dmp[u, K], p: coef[K], u: usize, K: dom) => {
    if K!=bela_polys::domain::Dom::ZZ{return Err(super::poly_error("DomainError","modular ZZ resultant requires ZZ".into()));}
    if u==0 && p.is_zero(){return Err(crate::NativeError::Core(bela_core::Error::ZeroDivision("integer modulo by zero".into())));}
    let (f, g) = if u == 0 {
        (bela_polys::densebasic::dmp_strip(f, u), bela_polys::densebasic::dmp_strip(g, u))
    } else {
        (f, g)
    };
    match eu::dmp_zz_modular_resultant(&f,&g,p.as_int(),u,&K){
        Ok(r)=>Ok(if u==0{Lower::Ground(r.leaf().first().cloned().unwrap_or_else(||K.zero()))}else{Lower::Poly(r)}),
        Err(bela_polys::domain::PolyError::Other(message)) if message=="HomomorphismFailed: no luck"=>Err(super::poly_error("HomomorphismFailed","no luck".into())),
        Err(error)=>Err(super::perr(error)),
    }
});
