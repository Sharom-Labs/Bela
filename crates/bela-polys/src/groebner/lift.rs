//! Optional provenance for the parent Buchberger engine.
use super::{GPoly, MonomOrder, complete, reduce_with};
use crate::domain::{Coef, Dom, PResult, PolyError};
use num_traits::{One, Zero};
use std::collections::HashMap;

const BUDGET: &str = "ideal membership work limit";
const MAX_EXP: u32 = 1_000_000;
const MAX_BITS: u64 = 4096;
const MAX_TERMS: usize = 2048;
pub const MAX_WORK: usize = 1_000_000;

/// Shared across input expansion, Buchberger completion, and exact checking.
#[derive(Default)]
pub struct Work(usize);
impl Work {
    pub fn new(limit: usize) -> Self {
        Self(limit.min(MAX_WORK))
    }
    pub fn exhausted() -> PolyError {
        PolyError::Overflow(BUDGET.into())
    }
    pub fn is_exhausted(error: &PolyError) -> bool {
        matches!(error, PolyError::Overflow(message) if message == BUDGET)
    }
    pub fn charge(&mut self, cost: usize) -> PResult<()> {
        self.0 = self.0.checked_sub(cost).ok_or_else(Self::exhausted)?;
        Ok(())
    }
    pub fn check(&self, p: &GPoly) -> PResult<()> {
        if p.terms.len() > MAX_TERMS
            || p.terms.iter().any(|(m, c)| {
                m.iter().any(|&e| e > MAX_EXP)
                    || match c {
                        Coef::Rat(q) => q.numer().bits().max(q.denom().bits()) > MAX_BITS,
                        Coef::Int(z) => z.bits() > MAX_BITS,
                        _ => false,
                    }
            })
        {
            return Err(Self::exhausted());
        }
        Ok(())
    }
}

pub(crate) type Row = Vec<GPoly>;
pub(super) fn zero_row(n: usize) -> Row {
    vec![GPoly { terms: vec![] }; n]
}

pub(super) fn subtract(
    out: &mut Row,
    src: &Row,
    m: &[u32],
    c: &Coef,
    order: MonomOrder,
    work: &mut Work,
) -> PResult<()> {
    work.charge(out.len())?;
    for (a, b) in out.iter_mut().zip(src) {
        if b.is_zero() {
            continue;
        }
        work.charge(a.terms.len() + b.terms.len())?;
        *a = a.sub_mul_term(b, m, c, &Dom::QQ, order);
        work.check(a)?;
    }
    Ok(())
}

/// Sparse exact expansion with the same work limit as lift. Inputs are
/// bounded before exponents are added. Accumulate incrementally to keep
/// rational coefficient sizes bounded even when many terms collide.
pub fn multiply(a: &GPoly, b: &GPoly, order: MonomOrder, work: &mut Work) -> PResult<GPoly> {
    work.check(a)?;
    work.check(b)?;
    let mut out = GPoly { terms: vec![] };
    for (m, c) in &a.terms {
        if b.is_zero() {
            break;
        }
        work.charge(out.terms.len() + b.terms.len())?;
        out = out.sub_mul_term(b, m, &Dom::QQ.neg(c), &Dom::QQ, order);
        work.check(&out)?;
    }
    Ok(out)
}

pub fn add(a: GPoly, b: GPoly, order: MonomOrder, work: &mut Work) -> PResult<GPoly> {
    work.charge(a.terms.len() + b.terms.len())?;
    let out = GPoly::new(
        a.terms.into_iter().chain(b.terms).collect(),
        &Dom::QQ,
        order,
    );
    work.check(&out)?;
    Ok(out)
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Member(Vec<GPoly>),
    NotMember,
    Unknown(&'static str),
}

/// Exact ideal membership with cofactors in input order (including zero and
/// duplicate generators). Monomials must share one dimension. For `ZZ`, only
/// integral certificates are accepted; a fractional lift is inconclusive.
pub fn lift(
    hypotheses: &[GPoly],
    goal: &GPoly,
    dom: &Dom,
    order: MonomOrder,
    work: &mut Work,
) -> PResult<Outcome> {
    match lift_inner(hypotheses, goal, dom, order, work) {
        Err(e) if Work::is_exhausted(&e) => Ok(Outcome::Unknown("budget")),
        answer => answer,
    }
}

fn lift_inner(
    hypotheses: &[GPoly],
    goal: &GPoly,
    dom: &Dom,
    order: MonomOrder,
    work: &mut Work,
) -> PResult<Outcome> {
    if !matches!(dom, Dom::QQ | Dom::ZZ) {
        return Err(PolyError::Domain("expected QQ or ZZ".into()));
    }
    let terms = || hypotheses.iter().chain([goal]).flat_map(|p| &p.terms);
    let dim = terms().next().map_or(0, |(m, _)| m.len());
    if dim > 64 || hypotheses.len() > 128 {
        return Err(Work::exhausted());
    }
    for p in hypotheses.iter().chain([goal]) {
        work.check(p)?;
    }
    let normalize = |p: &GPoly, work: &mut Work| -> PResult<GPoly> {
        work.charge(p.terms.len() + 1)?;
        let mut terms = Vec::with_capacity(p.terms.len());
        for (m, c) in &p.terms {
            let q = match c {
                Coef::Int(z) => Dom::QQ.convert_from(&Coef::Int(z.clone()), &Dom::ZZ)?,
                Coef::Rat(q) if *dom == Dom::QQ || q.denom().is_one() => c.clone(),
                _ => {
                    return Err(PolyError::Domain(
                        "coefficient outside requested domain".into(),
                    ));
                }
            };
            if m.len() != dim {
                return Err(PolyError::Value("inconsistent monomial dimension".into()));
            }
            terms.push((m.clone(), q));
        }
        let p = GPoly::new(terms, &Dom::QQ, order);
        work.check(&p)?;
        Ok(p)
    };
    let hyps = hypotheses
        .iter()
        .map(|p| normalize(p, work))
        .collect::<PResult<Vec<_>>>()?;
    let goal = normalize(goal, work)?;
    let mut coeffs = zero_row(hyps.len());
    if !goal.is_zero() {
        let (basis, rows) = complete::<true>(&hyps, &Dom::QQ, order, work)?;
        let remainder =
            reduce_with::<true>(&goal, &basis, &Dom::QQ, order, work, |i, m, c, work| {
                subtract(&mut coeffs, &rows[i], m, &Dom::QQ.neg(c), order, work)
            })?;
        if !remainder.is_zero() {
            return Ok(Outcome::NotMember);
        }
    }
    if *dom == Dom::ZZ
        && coeffs
            .iter()
            .flat_map(|p| &p.terms)
            .any(|(_, c)| !c.as_rat().denom().is_one())
    {
        return Ok(Outcome::Unknown("fractional_cofactors"));
    }
    // Verify the expanded identity independently of quotient tracking and
    // leading-term cancellation. Compare each exact monomial coefficient.
    let mut expanded = HashMap::<Vec<u32>, num_rational::BigRational>::new();
    for (h, c) in hyps.iter().zip(&coeffs) {
        for (hm, hc) in &h.terms {
            for (cm, cc) in &c.terms {
                work.charge(1)?;
                let monomial = hm.iter().zip(cm).map(|(a, b)| a + b).collect();
                let value = expanded.entry(monomial).or_default();
                *value += hc.as_rat() * cc.as_rat();
                if value.numer().bits().max(value.denom().bits()) > MAX_BITS {
                    return Err(Work::exhausted());
                }
                if expanded.len() > MAX_TERMS * 4 {
                    return Err(Work::exhausted());
                }
            }
        }
    }
    expanded.retain(|_, c| !c.is_zero());
    if expanded.len() != goal.terms.len()
        || goal
            .terms
            .iter()
            .any(|(m, c)| expanded.get(m) != Some(c.as_rat()))
    {
        return Err(PolyError::Other(
            "ideal membership certificate failed exact verification".into(),
        ));
    }
    if *dom == Dom::ZZ {
        for (_, c) in coeffs.iter_mut().flat_map(|p| &mut p.terms) {
            *c = c.to_ring();
        }
    }
    Ok(Outcome::Member(coeffs))
}

#[cfg(test)]
#[path = "lift/tests.rs"]
mod tests;
