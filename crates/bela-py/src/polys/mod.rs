//! Bindings for SymPy's polynomial modules (`sympy_bela._sympy_bela.polys.*`), one
//! submodule per SymPy module: the domains and their elements, the dense
//! representation (`densebasic`, ...), sparse rings and fields, monomial
//! orders, matrices and number fields. The algorithms are `bela-polys`'.

// The bindings mirror SymPy's signatures and names (`K.from_dict`,
// `R.new`, functions of many arguments) and its nested result types.
#![allow(
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::wrong_self_convention,
    clippy::new_ret_no_self,
    clippy::only_used_in_recursion
)]

use pyo3::prelude::*;
use bela_polys::domain::Dom;

pub mod agca;
pub mod constructor;
pub mod conv;
pub mod dense;
pub mod densebasic;
pub mod distributedmodules;
pub(crate) mod domains;
pub mod errors;
pub mod extensions;
pub mod fields;
mod functions;
pub mod galois;
pub mod groebner;
pub mod heuristicgcd;
pub(crate) mod matrices;
pub mod modulargcd;
pub mod monomial_ops;
pub mod monomials;
pub mod multivariate_resultants;
pub(crate) mod numberfields;
pub mod orderings;
pub(crate) mod parent_attributes;
pub mod partfrac;
pub mod polyclasses;
pub mod polyconfig;
pub mod polyfuncs;
pub mod polyoptions;
pub mod polytools;
pub mod polyutils;
pub mod puiseux;
pub mod ring_series;
pub mod rings;
pub mod solvers;
pub mod specialpolys;

use crate::submodule::add;

/// `K.algebraic_field(*ext, alias=alias)` (and `AlgebraicField(K, ...)`).
pub(crate) fn algebraic_field(
    k: &Dom,
    ext: &[Bound<'_, PyAny>],
    alias: Option<&Bound<'_, PyAny>>,
) -> PyResult<Dom> {
    match k {
        Dom::QQ | Dom::ZZ => numberfields::subfield::algebraic_field(ext, alias),
        Dom::Alg(a) => {
            let py = ext.first().map(|e| e.py());
            let Some(py) = py else {
                return Ok(k.clone());
            };
            let mut all = vec![numberfields::subfield::field_ext(py, a)?];
            all.extend(ext.iter().cloned());
            numberfields::subfield::algebraic_field(&all, alias)
        }
        _ => Err(domains::errors::domain_error(format!(
            "Cannot create algebraic field over {}",
            k.name()
        ))),
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let pkg = add(m, "polys", |_| Ok(()))?;
    add(&pkg, "polys.domains", domains::register)?;
    matrices::register(&pkg)?;
    numberfields::register(&pkg)?;
    add(&pkg, "polys.polyerrors", errors::register)?;
    add(&pkg, "polys.extensions", extensions::register)?;
    add(&pkg, "polys.constructor", constructor::register)?;
    add(&pkg, "polys.densebasic", densebasic::register)?;
    add(&pkg, "polys.densearith", dense::arith::register)?;
    add(&pkg, "polys.densetools", dense::tools::register)?;
    add(&pkg, "polys.euclidtools", dense::euclid::register)?;
    add(&pkg, "polys.sqfreetools", dense::sqf::register)?;
    add(&pkg, "polys.factortools", dense::factor::register)?;
    add(&pkg, "polys.rootisolation", dense::roots::register)?;
    add(&pkg, "polys.specialpolys", specialpolys::register)?;
    add(&pkg, "polys.galoistools", galois::register)?;
    add(
        &pkg,
        "polys.groebnertools",
        groebner::register_groebnertools,
    )?;
    add(&pkg, "polys.fglmtools", groebner::register_fglmtools)?;
    add(&pkg, "polys.heuristicgcd", heuristicgcd::register)?;
    add(&pkg, "polys.modulargcd", modulargcd::register)?;
    add(&pkg, "polys.agca", agca::register)?;
    add(
        &pkg,
        "polys.distributedmodules",
        distributedmodules::register,
    )?;
    add(&pkg, "polys.orderings", orderings::register)?;
    add(&pkg, "polys.partfrac", partfrac::register)?;
    add(&pkg, "polys.polyroots", |m| {
        crate::native::add_functions(m, &["roots"])
    })?;
    add(&pkg, "polys.monomials", monomials::register)?;
    add(
        &pkg,
        "polys.multivariate_resultants",
        multivariate_resultants::register,
    )?;
    add(&pkg, "polys.polyclasses", polyclasses::register)?;
    add(&pkg, "polys.polyconfig", polyconfig::register)?;
    add(&pkg, "polys.polyfuncs", polyfuncs::register)?;
    add(&pkg, "polys.polyoptions", polyoptions::register)?;
    add(&pkg, "polys.polyutils", |m| {
        polyutils::register(m)?;
        crate::native::add_functions(
            m,
            &[
                "dict_from_expr",
                "parallel_dict_from_expr",
                "expr_from_dict",
            ],
        )
    })?;
    add(&pkg, "polys.polytools", |m| {
        polytools::register(m)?;
        functions::register(m)?;
        crate::native::add_functions(
            m,
            &[
                "poly",
                "minimal_polynomial",
                "minpoly",
                "factor",
                "sqf",
                "factor_list",
                "sqf_list",
                "pdiv",
                "prem",
                "pquo",
                "pexquo",
                "div",
                "rem",
                "quo",
                "exquo",
                "compose",
                "subresultants",
                "monic",
                "content",
                "primitive",
                "sqf_part",
                "decompose",
                "sturm",
                "gff_list",
                "degree_list",
                "discriminant",
                "trunc",
                "terms_gcd",
                "sqf_norm",
                "gcd",
                "lcm",
                "gcd_list",
                "lcm_list",
                "cofactors",
                "gcdex",
                "half_gcdex",
                "invert",
                "resultant",
                "cancel",
                "together",
                "LC",
                "LM",
                "LT",
                "degree",
                "total_degree",
                "count_roots",
                "real_roots",
                "all_roots",
                "nroots",
                "refine_root",
                "ground_roots",
                "nth_power_roots_poly",
                "reduced",
                "is_zero_dimensional",
            ],
        )
    })?;
    add(&pkg, "polys.rings", rings::register)?;
    add(&pkg, "polys.fields", fields::register)?;
    add(&pkg, "polys.solvers", solvers::register)?;
    add(&pkg, "polys.puiseux", puiseux::register)?;
    add(&pkg, "polys.ring_series", ring_series::register)?;
    Ok(())
}

/// The `AttributeError` of a missing attribute `name` of a polys element,
/// named as SymPy's (its class's bare name, or `cls`), not by the native
/// type's dotted path.
pub(crate) fn no_attribute(obj: &Bound<'_, PyAny>, name: &str, cls: Option<&str>) -> PyErr {
    let cls = match cls {
        Some(c) => c.to_string(),
        None => obj
            .get_type()
            .name()
            .map_or_else(|_| "object".to_string(), |n| n.to_string()),
    };
    pyo3::exceptions::PyAttributeError::new_err(format!("'{cls}' object has no attribute '{name}'"))
}
