//! `sympy.polys.sqfreetools`: square-free decomposition.

#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::densebasic::Dmp;
use bela_polys::domain::Dom;
use bela_polys::sqfreetools as sq;

use super::{dfn, univariate};

dfn!(DUP_SQF_P, "sqfreetools", ctx, dup_sqf_p(f: dup[K], K: dom) => sq::dup_sqf_p(&f, &K));
dfn!(DMP_SQF_P, "sqfreetools", ctx, dmp_sqf_p(f: dmp[u, K], u: usize, K: dom) => sq::dmp_sqf_p(&f, u, &K));
dfn!(DUP_SQF_PART, "sqfreetools", ctx, dup_sqf_part(f: dup[K], K: dom) => sq::dup_sqf_part(&f, &K));
dfn!(DMP_SQF_PART, "sqfreetools", ctx, dmp_sqf_part(f: dmp[u, K], u: usize, K: dom) => sq::dmp_sqf_part(&f, u, &K));
dfn!(DUP_GF_SQF_PART, "sqfreetools", ctx, dup_gf_sqf_part(f: dup[K], K: dom) => bela_polys::gfdomain::dup_gf_sqf_part(&f, &K));
dfn!(DUP_GF_SQF_LIST, "sqfreetools", ctx, dup_gf_sqf_list(f: dup[K], K: dom, all: bool = false) =>
    bela_polys::gfdomain::dup_gf_sqf_list(&f, &K, all));
dfn!(DUP_SQF_LIST, "sqfreetools", ctx, dup_sqf_list(f: dup[K], K: dom, all: bool = false) => sq::dup_sqf_list(&f, &K, all));
dfn!(DUP_SQF_LIST_INCLUDE, "sqfreetools", ctx, dup_sqf_list_include(f: dup[K], K: dom, all: bool = false) => sq::dup_sqf_list_include(&f, &K, all));
dfn!(DMP_SQF_LIST, "sqfreetools", ctx, dmp_sqf_list(f: dmp[u, K], u: usize, K: dom, all: bool = false) => sq::dmp_sqf_list(&f, u, &K, all));
dfn!(DMP_SQF_LIST_INCLUDE, "sqfreetools", ctx, dmp_sqf_list_include(f: dmp[u, K], u: usize, K: dom, all: bool = false) =>
    sq::dmp_sqf_list_include(&f, u, &K, all));
dfn!(DUP_GFF_LIST, "sqfreetools", ctx, dup_gff_list(f: dup[K], K: dom) => sq::dup_gff_list(&f, &K));
dfn!(DMP_GFF_LIST, "sqfreetools", ctx, dmp_gff_list(f: dmp[u, K], u: usize, K: dom) => {
    univariate(u)?;
    sq::dup_gff_list(f.leaf(), &K).map(|v| v.into_iter().map(|(g, k)| (Dmp::L(g), k)).collect::<Vec<_>>())
});

/// The algebraic field `K`, else SymPy's `DomainError`.
pub fn alg_of(k: &Dom) -> bela_polys::domain::PResult<&std::sync::Arc<bela_polys::anp::AlgDom>> {
    match k {
        Dom::Alg(a) => Ok(a),
        _ => Err(bela_polys::domain::PolyError::Domain(
            "ground domain must be algebraic".into(),
        )),
    }
}

dfn!(DUP_SQF_NORM, "sqfreetools", ctx, dup_sqf_norm(f: dup[K], K: dom) =>
    alg_of(&K).and_then(|a| bela_polys::factorization::dup_sqf_norm(&f, a)));
dfn!(DMP_SQF_NORM, "sqfreetools", ctx, dmp_sqf_norm(f: dmp[u, K], u: usize, K: dom) =>
    alg_of(&K).and_then(|a| bela_polys::factorization::dmp_sqf_norm(&f, u, a)));
dfn!(DMP_NORM, "sqfreetools", ctx, dmp_norm(f: dmp[u, K], u: usize, K: dom) =>
    alg_of(&K).and_then(|a| bela_polys::factorization::dmp_norm(&f, u, a)));
