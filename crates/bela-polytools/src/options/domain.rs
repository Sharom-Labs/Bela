//! `Domain.preprocess` of a domain named by a string (`'QQ'`, `'RR_80'`,
//! `'GF(7)'`, `'ZZ[x,y]'`, `'QQ(t)'`, `'QQ<sqrt(2)>'`): SymPy's regular
//! expressions over its names; the generators are sympified.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use bela_polys::domain::Dom;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::poly_api::{DomainSpec, Ground};

fn option_error(d: &str) -> Error {
    Error::Polynomial(format!(
        "OptionError: expected a valid domain specification, got {d}"
    ))
}

fn ground(name: &str) -> Option<Ground> {
    Some(match name {
        "Z" | "ZZ" => Ground::ZZ,
        "Q" | "QQ" => Ground::QQ,
        "ZZ_I" => Ground::ZZ_I,
        "QQ_I" => Ground::QQ_I,
        "R" | "RR" => Ground::RR(53),
        "C" | "CC" => Ground::CC(53),
        _ => return None,
    })
}

/// `^(names)(_(\d+))?$`: Some(precision) (None for none).
fn float_name(d: &str, names: [&str; 2]) -> Option<Option<i64>> {
    for n in names {
        if d == n {
            return Some(None);
        }
        if let Some(p) = d.strip_prefix(n).and_then(|r| r.strip_prefix('_'))
            && !p.is_empty()
            && p.bytes().all(|b| b.is_ascii_digit())
        {
            return p.parse().ok().map(Some);
        }
    }
    None
}

/// `^(grounds)<open>(.+)<close>$`.
fn composite<'a>(
    d: &'a str,
    grounds: &[&str],
    open: char,
    close: char,
) -> Option<(&'a str, &'a str)> {
    let inner = d.strip_suffix(close)?;
    let i = inner.find(open)?;
    let (g, rest) = (&inner[..i], &inner[i + 1..]);
    (grounds.contains(&g) && !rest.is_empty()).then_some((g, rest))
}

/// `list(map(sympify, gens.split(',')))`.
fn sympify_gens(c: &Context, gens: &str) -> Result<Vec<Expr>> {
    gens.split(',')
        .map(|g| crate::ext::sympify::sympify(c, g))
        .collect()
}

/// The domain a string names (`Domain.preprocess(str)`), or SymPy's
/// `OptionError`.
pub fn domain_from_name(c: &Context, d: &str) -> Result<Dom> {
    if let Some(g) = ground(d)
        && !matches!(d, "R" | "RR" | "C" | "CC")
    {
        return Ok(c.domain_of(&DomainSpec::Ground(g)));
    }
    if d == "EX" {
        return Ok(c.ex_domain());
    }
    if let Some(p) = float_name(d, ["R", "RR"]) {
        return Ok(c.domain_of(&DomainSpec::Ground(Ground::RR(p.unwrap_or(53)))));
    }
    if let Some(p) = float_name(d, ["C", "CC"]) {
        return Ok(c.domain_of(&DomainSpec::Ground(Ground::CC(p.unwrap_or(53)))));
    }
    for prefix in ["FF(", "GF("] {
        if let Some(p) = d.strip_prefix(prefix).and_then(|r| r.strip_suffix(')'))
            && !p.is_empty()
            && p.bytes().all(|b| b.is_ascii_digit())
        {
            let p: u64 = p.parse().map_err(|_| option_error(d))?;
            return Ok(Dom::FF(Arc::new(bela_polys::ff::FFDom::new(
                p.into(),
                true,
            ))));
        }
    }
    let rings = ["Z", "ZZ", "Q", "QQ", "ZZ_I", "QQ_I", "R", "RR", "C", "CC"];
    if let Some((g, gens)) = composite(d, &rings, '[', ']') {
        let gens = sympify_gens(c, gens)?;
        return Ok(c.domain_of(&DomainSpec::Poly(ground(g).expect("listed"), gens)));
    }
    if let Some((g, gens)) = composite(d, &["Z", "ZZ", "Q", "QQ"], '(', ')') {
        let gens = sympify_gens(c, gens)?;
        return Ok(c.domain_of(&DomainSpec::Frac(ground(g).expect("listed"), gens)));
    }
    if let Some((_, gens)) = composite(d, &["Q", "QQ"], '<', '>') {
        let gens = sympify_gens(c, gens)?;
        return Ok(Dom::Alg(c.nf_algebraic_field(&gens, None)?));
    }
    Err(option_error(d))
}
