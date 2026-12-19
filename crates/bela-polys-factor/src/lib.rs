//! Exact factorization on the statically linked polynomial kernel.

pub mod algfactor;
pub mod factortools;
mod integer_backend;
pub mod lattice;

/// Register these algorithms as the factorization service of `bela-polys`
/// (idempotent and cheap), through which the expression layer calls them.
pub fn install() {
    bela_polys::factorization::register(bela_polys::factorization::FactorKernel {
        dup_factor_list: factortools::dup_factor_list,
        dmp_factor_list: factortools::dmp_factor_list_polling,
        dmp_factor_list_include: factortools::dmp_factor_list_include,
        dup_irreducible_p: factortools::dup_irreducible_p,
        dmp_irreducible_p: factortools::dmp_irreducible_p,
        dup_cyclotomic_p: factortools::dup_cyclotomic_p,
        dup_zz_cyclotomic_poly: factortools::dup_zz_cyclotomic_poly,
        dup_sqf_norm: algfactor::dup_sqf_norm,
        dmp_sqf_norm: algfactor::dmp_sqf_norm,
        dmp_norm: algfactor::dmp_norm,
        dmp_lift: algfactor::dmp_lift,
        dmp_alg_inject: algfactor::dmp_alg_inject,
        charpoly_factor_list: factortools::charpoly::charpoly_factor_list,
        lll: lattice::lll,
    });
}

#[cfg(test)]
pub(crate) use bela_polys::specialpolys;

pub(crate) use bela_polys::{
    anp, densearith, densebasic, densetools, domain, euclidtools, ff, galoistools, gfdomain,
    intgcd, matrices, polyconfig, primes, rings, sqfreetools, zmod,
};
