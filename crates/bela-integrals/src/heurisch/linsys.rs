//! The linear system of `heurisch`: the coefficients of the numerator, a
//! polynomial in the variables `V` over `K[coeffs]`, must vanish
//! (`solve_lin_sys(numer.coeffs(), coeff_ring)`).
//!
//! The equations come in the order of their monomials in `V` (lex,
//! largest first) and split into connected components by the unknowns
//! they share; each component is reduced by Gauss-Jordan elimination over
//! all the columns (`ddm_irref`), exactly as SymPy does it, since over `EX`
//! the order of the operations shows in the result. The free unknowns are
//! what SymPy's solution leaves symbolic; `heurisch` then sets them to
//! zero, so only the pivots' right-hand sides matter.
//!
//! An `EX` system whose coefficients lie in an algebraic function field
//! `QQ<alpha>(params)` is reduced over that field first (`field`): only its
//! nonzero pivots are then solved over `EX`, from a square system of
//! independent equations, so most of the `EX` work (a cancellation per
//! element operation) is skipped, and an inconsistent system is found
//! without any.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/heurisch.py`,
//! `sympy/polys/solvers.py`, `sympy/polys/matrices/dense.py`), Copyright
//! (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
use bela_polytools::prelude::PolyConversionContext as _;
use bela_polytools::prelude::PolyDomainsContext as _;
use bela_polytools::prelude::PolyExContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{DMat, Rep, rref};

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node, Special};
use crate::number::Number;
use bela_polytools::poly::coef_to_expr;
use bela_polytools::poly::monom_usize;
use bela_polytools::poly::poly_err;
use bela_polytools::poly_api::DomainSpec;
use bela_polytools::poly_api::Ground;

/// An equation: `sum(coeffs[j] * unknown_j) + rhs = 0`.
pub(crate) struct Eq {
    coeffs: Vec<(usize, Coef)>,
    rhs: Coef,
}

/// The unknowns from which a system is tried modulo a prime first; a smaller
/// one is solved as quickly.
const MODULAR_FROM: usize = 8;

type SparseTerms = Vec<(Vec<usize>, Expr)>;

/// Terms by the generators that occur in them, with their exponents: of hundreds
/// of unknowns a term has at most one.
type LinearTerms = Vec<(Vec<(usize, usize)>, Expr)>;

pub(super) fn occurring(exponents: &[usize]) -> Vec<(usize, usize)> {
    let each = exponents.iter().copied().enumerate();
    each.filter(|&(_, e)| e > 0).collect()
}

/// A sparse polynomial whose coefficient additions retain their original
/// order. The index is for lookup only: the table never orders operations.
#[derive(Default)]
struct SparseAccumulator {
    terms: SparseTerms,
    index: hashbrown::HashMap<Vec<usize>, usize, crate::hash::MixBuildHasher>,
}

impl SparseAccumulator {
    fn add(&mut self, c: &Context, m: Vec<usize>, k: Expr) {
        match self.index.entry_ref(m.as_slice()) {
            hashbrown::hash_map::EntryRef::Occupied(entry) => {
                let v = &mut self.terms[*entry.get()].1;
                *v = c.add_(vec![v.clone(), k]);
            }
            hashbrown::hash_map::EntryRef::Vacant(entry) => {
                entry.insert(self.terms.len());
                self.terms.push((m, k));
            }
        }
    }
}

struct Rebuild<'a> {
    c: &'a Context,
    gens: crate::hash::ExprMap<Option<usize>>,
    width: usize,
    remaining: usize,
}

fn rebuild_power(exponent: &Expr) -> Option<i64> {
    exponent
        .as_number()
        .and_then(Number::as_integer)
        .and_then(|n| n.to_i64())
        .filter(|&n| n > 1)
}

/// Syntactic degree in the formal unknowns, capped at two. Do not look
/// inside a rebuild leaf, even if it contains a generator as a subexpression.
fn unknown_degree(e: &Expr, gens: &crate::hash::ExprMap<Option<usize>>) -> Result<u8> {
    if let Some(column) = gens.get(e) {
        return Ok(u8::from(column.is_none()));
    }
    match e.node() {
        Node::Add(args) | Node::Mul(args) => {
            let mut degree = 0u8;
            for child in args.iter() {
                let d = crate::recursion::nested(|| unknown_degree(child, gens))??;
                degree = if matches!(e.node(), Node::Add(_)) {
                    degree.max(d)
                } else {
                    (degree + d).min(2)
                };
            }
            Ok(degree)
        }
        Node::Pow([base, exponent]) if rebuild_power(exponent).is_some() => {
            let degree = crate::recursion::nested(|| unknown_degree(base, gens))??;
            Ok((degree * 2).min(2))
        }
        _ => Ok(0),
    }
}

impl Rebuild<'_> {
    fn spend(&mut self, terms: usize) -> Option<()> {
        self.remaining = self
            .remaining
            .checked_sub(terms.max(1).checked_mul(self.width.max(1))?)?;
        Some(())
    }

    fn mul(&mut self, a: &SparseTerms, b: &SparseTerms) -> Option<SparseTerms> {
        self.spend(a.len().checked_mul(b.len())?)?;
        let mut out = SparseAccumulator::default();
        for (ma, ka) in a {
            for (mb, kb) in b {
                let m = ma.iter().zip(mb).map(|(x, y)| x + y).collect();
                out.add(self.c, m, self.c.mul_(vec![ka.clone(), kb.clone()]));
            }
        }
        Some(out.terms)
    }

    fn go(&mut self, e: &Expr) -> Result<Option<SparseTerms>> {
        if self.spend(1).is_none() {
            return Ok(None);
        }
        if let Some(&column) = self.gens.get(e) {
            let Some(i) = column else {
                return Ok(Some(vec![]));
            };
            let mut m = vec![0; self.width];
            m[i] = 1;
            return Ok(Some(vec![(m, self.c.one())]));
        }
        match e.node() {
            Node::Add(args) => {
                let mut out = SparseAccumulator::default();
                for a in args.iter() {
                    let Some(part) = crate::recursion::nested(|| self.go(a))?? else {
                        return Ok(None);
                    };
                    if self.spend(part.len()).is_none() {
                        return Ok(None);
                    }
                    for (m, k) in part {
                        out.add(self.c, m, k);
                    }
                }
                Ok(Some(out.terms))
            }
            Node::Mul(args) => {
                let mut out = vec![(vec![0; self.width], self.c.one())];
                for a in args.iter() {
                    let Some(part) = crate::recursion::nested(|| self.go(a))?? else {
                        return Ok(None);
                    };
                    let Some(product) = self.mul(&out, &part) else {
                        return Ok(None);
                    };
                    out = product;
                }
                Ok(Some(out))
            }
            Node::Pow([b, x]) => {
                let Some(n) = rebuild_power(x) else {
                    return Ok(Some(vec![(vec![0; self.width], e.clone())]));
                };
                let Some(base) = crate::recursion::nested(|| self.go(b))?? else {
                    return Ok(None);
                };
                let mut out = base.clone();
                for _ in 1..n {
                    let Some(product) = self.mul(&out, &base) else {
                        return Ok(None);
                    };
                    out = product;
                }
                Ok(Some(out))
            }
            _ => Ok(Some(vec![(vec![0; self.width], e.clone())])),
        }
    }
}

// Domain inference subsequently expands each coefficient's numerator and
// denominator. An opaque leaf is one term to the rebuild above but can hide
// a product or a power of sums. Price that second expansion separately.
fn opaque_coefficients_fit(c: &Context, coeffs: &[Expr]) -> bool {
    const EXPANSION_BUDGET: usize = 32_768;
    let parts: Vec<_> = coeffs
        .iter()
        .flat_map(|k| {
            let (n, d) = c.as_numer_denom(k);
            [n, d]
        })
        .collect();
    let mut counts = crate::hash::ExprMap::<usize>::default();
    let mut remaining = EXPANSION_BUDGET;
    for e in crate::traverse::post_order(&parts) {
        let count = match e.node() {
            Node::Add(args) => args.iter().fold(0usize, |n, a| n.saturating_add(counts[a])),
            Node::Mul(args) => args.iter().fold(1usize, |n, a| n.saturating_mul(counts[a])),
            Node::Pow([base, exponent]) if counts[base] > 1 => exponent
                .as_number()
                .and_then(Number::as_integer)
                .map_or(1, |n| {
                    let power = n.to_i64().map_or(u32::MAX, |i| {
                        u32::try_from(i.unsigned_abs()).unwrap_or(u32::MAX)
                    });
                    counts[base].saturating_pow(power)
                }),
            _ => 1,
        };
        let Some(left) = remaining.checked_sub(count) else {
            return false;
        };
        remaining = left;
        counts.insert(e, count);
    }
    true
}

/// Try the constant-in-unknowns slice before building all the columns.
/// Rebuild never uses negative monomial powers, so dropping the other
/// columns cannot change a surviving coefficient, including cancellations
/// and the order of its arithmetic. The existing budget charges each
/// distinct reachable node once, so failure on a subset implies failure on
/// the whole system. A nonlinear system must still take the original path
/// (where it can raise an error before the budget check).
fn rejects_opaque_constant_part(
    c: &Context,
    raw: &Expr,
    distinct: &[Expr],
    last: &[usize],
    nv: usize,
) -> bool {
    let mut width = 0;
    let gens = distinct
        .iter()
        .zip(last)
        .map(|(g, &i)| {
            let column = (i < nv).then(|| {
                let column = width;
                width += 1;
                column
            });
            (g.clone(), column)
        })
        .collect();
    if !matches!(unknown_degree(raw, &gens), Ok(0 | 1)) {
        return false;
    }
    let mut probe = Rebuild {
        c,
        gens,
        width,
        remaining: 32_768,
    };
    let Ok(Some(terms)) = probe.go(raw) else {
        return false;
    };
    let coeffs: Vec<_> = terms
        .into_iter()
        .map(|(_, k)| k)
        .filter(|k| !k.is_zero())
        .collect();
    !opaque_coefficients_fit(c, &coeffs)
}

fn find(parent: &mut [usize], i: usize) -> usize {
    let mut r = i;
    while parent[r] != r {
        r = parent[r];
    }
    let mut j = i;
    while parent[j] != r {
        let next = parent[j];
        parent[j] = r;
        j = next;
    }
    r
}

/// `ddm_irref(a)`: the reduced row echelon form in place; the pivot
/// columns.
fn ddm_irref(a: &mut [Vec<Coef>], dom: &Dom) -> Result<Vec<usize>> {
    if !dom.is_ex() && !a.is_empty() {
        // `DomainMatrix.rref()` as `_solve_lin_sys_component` calls it: the
        // method and format chosen by `_dm_rref_choose_method`. Over QQ the
        // density/denominator-aware algorithms; over a fraction field such
        // as `RR(p)` sparse Gauss-Jordan (`sdm_irref`), whose elimination
        // order shows in inexact coefficients; over RR/CC dense
        // Gauss-Jordan with partial pivoting. EX keeps the dense
        // elimination below (`ddm_irref`, as SymPy chooses for it).
        let matrix = Rep::Dense(DMat::new(a.to_vec(), a.len(), a[0].len(), dom.clone()));
        let (reduced, pivots) = rref::rref(&matrix, "auto").map_err(|e| match e {
            // Domain arithmetic errors (an `OverflowError` of a huge
            // fraction-field element) keep their kind.
            bela_polys::matrices::DMError::Poly(e) => poly_err(e),
            e => Error::Polynomial(e.to_string()),
        })?;
        a.clone_from_slice(&reduced.to_dense().a);
        return Ok(pivots);
    }
    ddm_irref_gj(a, dom)
}

fn ddm_irref_gj(a: &mut [Vec<Coef>], dom: &Dom) -> Result<Vec<usize>> {
    let m = a.len();
    if m == 0 {
        return Ok(vec![]);
    }
    let n = a[0].len();
    // `DDM.rref` pivots partially over `RR` and `CC`.
    let partial_pivot = dom.is_float();
    if matches!(dom, Dom::CC(_)) {
        return Err(Error::Unsupported(
            "heurisch: partial pivoting over CC".into(),
        ));
    }
    let mut i = 0;
    let mut pivots = vec![];
    for j in 0..n {
        if partial_pivot {
            // max(range(i, m), key=abs): the first of the largest
            let mut ip = i;
            for r in i + 1..m {
                if dom.lt(&dom.abs(&a[ip][j]), &dom.abs(&a[r][j])) {
                    ip = r;
                }
            }
            a.swap(i, ip);
        }
        if a[i][j].is_zero() {
            match (i + 1..m).find(|&ip| !a[ip][j].is_zero()) {
                Some(ip) => a.swap(i, ip),
                None => continue,
            }
        }
        let aij = a[i][j].clone();
        let inv = dom.quo(&dom.one(), &aij).map_err(poly_err)?;
        for v in a[i][j..n].iter_mut() {
            *v = dom.try_mul(v, &inv).map_err(poly_err)?;
        }
        let ai = a[i].clone();
        // In a fraction field, ak[l] - akj*0 is ak[l] itself (floats and
        // EX, which rounds or re-simplifies, keep every operation).
        let skip_zeros = matches!(dom, Dom::Frac(_));
        for (k, ak) in a.iter_mut().enumerate() {
            if k == i || ak[j].is_zero() {
                continue;
            }
            let akj = ak[j].clone();
            ak[j] = dom.try_sub(&ak[j], &akj).map_err(poly_err)?;
            for l in j + 1..n {
                if skip_zeros && ai[l].is_zero() {
                    continue;
                }
                let product = dom.try_mul(&akj, &ai[l]).map_err(poly_err)?;
                ak[l] = dom.try_sub(&ak[l], &product).map_err(poly_err)?;
            }
        }
        pivots.push(j);
        i += 1;
        if i >= m {
            break;
        }
    }
    Ok(pivots)
}

#[path = "linsys/field.rs"]
mod field;

#[cfg(test)]
#[path = "linsys/tests.rs"]
mod tests;

// Outer None: no usable coefficient field. Inner None: no solution.
type FieldSolution = Option<Option<Vec<(Expr, Expr)>>>;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HeurischLinsysContextInternal {
    /// Rebuild a rational polynomial directly in sparse coefficient space.
    /// Do not materialize its potentially enormous expanded Expr first.
    fn heurisch_exact_numer(&self, raw: &Expr, gens: &[Expr]) -> Option<LinearTerms>;
    /// `ring.from_expr(e)` over `EX`: sums, products and integer powers
    /// above 1 rebuilt in the generators `gens`, every other leaf a
    /// constant. Declines an oversized opaque-coefficient system rather
    /// than expanding the same numerator through another route.
    fn heurisch_rebuild_numer(&self, e: &Expr, gens: &[Expr]) -> Result<Option<SparseTerms>>;
    /// `heurisch_exact_numer` for a numerator whose rational coefficients
    /// also involve commutative symbols other than `gens` (parameters of
    /// the integrand): it is converted over `QQ[gens, params]` and the
    /// parameter part of each term collected back into an expression, which
    /// is the coefficient that full expansion and term collection over
    /// `gens` would give (exact rational terms, combined canonically).
    fn heurisch_param_numer(&self, raw: &Expr, gens: &[Expr]) -> Option<LinearTerms>;
    /// [`heurisch_param_numer`](Self::heurisch_param_numer)'s terms, in
    /// the distinct generators `distinct` (`vs`, then the distinct
    /// unknowns), for a numerator linear in the unknowns, from the packed
    /// conversion: each term carries one unknown at most, so its monomials
    /// are not as wide as `QQ[V, coeffs, params]`'s. The imaginary unit is
    /// a parameter here too (`I**2 = -1`). The coefficients are the same
    /// canonical sums of rational multiples of parameter monomials.
    fn heurisch_linear_param_terms(
        &self,
        raw: &Expr,
        vs: &[Expr],
        coeffs: &[Expr],
        distinct: &[Expr],
    ) -> Option<LinearTerms>;
    /// The values of the pivot unknowns (the others zero) making
    /// `raw_numer` vanish identically in `vs`, or `None` when the system is
    /// inconsistent.
    fn heurisch_linsys(
        &self,
        raw_numer: &Expr,
        vs: &[Expr],
        coeffs: &[Expr],
    ) -> Result<Option<Vec<(Expr, Expr)>>>;
    /// Solve the equations, one per monomial `keys[r]` in V, as SymPy's
    /// `solve_lin_sys` does.
    fn heurisch_solve_eqs(
        &self,
        keys: &[Vec<usize>],
        eqs: Vec<Eq>,
        dom: &Dom,
        coeffs: &[Expr],
    ) -> Result<Option<Vec<(Expr, Expr)>>>;
    /// The components over `QQ` (or `ZZ`, reduced over its field), each as
    /// a sparse matrix of only its own unknowns' columns. The reduced row
    /// echelon form over a field is unique, so neither the dropped zero
    /// columns nor the elimination method (sparse Gauss-Jordan) change
    /// the pivots or their right-hand sides.
    fn heurisch_solve_rational(
        &self,
        kept: Vec<Eq>,
        parent: &mut [usize],
        dom: &Dom,
        coeffs: &[Expr],
    ) -> Result<Option<Vec<(Expr, Expr)>>>;
    /// The system over `EX` whose coefficients lie in an algebraic
    /// function field (see `field`): each component reduced over that
    /// field, then only its nonzero pivots solved over `EX`, from as many
    /// independent equations. The terms are `(row, unknown, coefficient)`
    /// as `heurisch_linsys` collects them; only the coefficients of that
    /// small system are simplified as `EX` elements. `None` when the
    /// coefficients are not in such a field.
    fn heurisch_solve_by_field(
        &self,
        keys: &[Vec<usize>],
        terms: &[(usize, Option<usize>, Expr)],
        coeffs: &[Expr],
    ) -> Result<FieldSolution>;
}

impl HeurischLinsysContextInternal for crate::Context {
    fn heurisch_exact_numer(&self, raw: &Expr, gens: &[Expr]) -> Option<LinearTerms> {
        if gens.is_empty()
            || gens.iter().any(|g| {
                !matches!(g.node(), Node::Symbol(_))
                    || crate::assume::ask(g, crate::assume::Fact::Commutative) != Some(true)
            })
        {
            return None;
        }
        let generators: crate::hash::ExprSet = gens.iter().cloned().collect();
        if generators.len() != gens.len() {
            return None;
        }
        let mut seen: crate::hash::ExprSet = Default::default();
        let mut pending = vec![raw.clone()];
        // Preflight once over the DAG so an unsupported coefficient does not
        // cause a large partial conversion followed by the original expansion.
        while let Some(e) = pending.pop() {
            if generators.contains(&e) || !seen.insert(e.clone()) {
                continue;
            }
            match e.node() {
                Node::Number(Number::Integer(_) | Number::Rational(_)) => {}
                Node::Add(args) | Node::Mul(args) => pending.extend(args.iter().cloned()),
                Node::Pow([base, exponent])
                    if matches!(exponent.as_number(),
                    Some(Number::Integer(n)) if n.to_i64().is_some_and(|n| n > 1 && usize::try_from(n).is_ok())) =>
                {
                    pending.push(base.clone());
                }
                _ => return None,
            }
        }
        let ring = self.domain_of(&DomainSpec::Poly(Ground::QQ, gens.to_vec()));
        let Coef::Poly(poly) = self.sympy_to_coef(raw, &ring).ok()? else {
            return None;
        };
        Some(
            poly.terms
                .iter()
                .map(|(m, c)| (occurring(m), coef_to_expr(self, c)))
                .collect(),
        )
    }
    fn heurisch_rebuild_numer(&self, e: &Expr, gens: &[Expr]) -> Result<Option<SparseTerms>> {
        // This last-resort EX path can expand an opaque generator inside a
        // coefficient into a huge formal polynomial, e.g. with inverse trig
        // applied to an algebraic function. Price the intermediate monomial
        // work, not only the final (possibly heavily cancelled) result.
        let mut rebuild = Rebuild {
            c: self,
            gens: gens.iter().cloned().zip((0..).map(Some)).collect(),
            width: gens.len(),
            remaining: 8_000_000,
        };
        Ok(rebuild
            .go(e)?
            .map(|terms| terms.into_iter().filter(|(_, k)| !k.is_zero()).collect()))
    }
    fn heurisch_param_numer(&self, raw: &Expr, gens: &[Expr]) -> Option<LinearTerms> {
        if gens.is_empty()
            || gens.iter().any(|g| {
                !matches!(g.node(), Node::Symbol(_))
                    || crate::assume::ask(g, crate::assume::Fact::Commutative) != Some(true)
            })
        {
            return None;
        }
        let generators: crate::hash::ExprSet = gens.iter().cloned().collect();
        if generators.len() != gens.len() {
            return None;
        }
        let mut params: Vec<Expr> = vec![];
        let mut seen: crate::hash::ExprSet = Default::default();
        let mut pending = vec![raw.clone()];
        while let Some(e) = pending.pop() {
            if generators.contains(&e) || !seen.insert(e.clone()) {
                continue;
            }
            match e.node() {
                Node::Number(Number::Integer(_) | Number::Rational(_)) => {}
                Node::Symbol(_)
                    if crate::assume::ask(&e, crate::assume::Fact::Commutative) == Some(true) =>
                {
                    params.push(e.clone());
                }
                Node::Special(
                    Special::Pi
                    | Special::EulerGamma
                    | Special::Catalan
                    | Special::GoldenRatio
                    | Special::TribonacciConstant,
                ) => params.push(e.clone()),
                Node::Add(args) | Node::Mul(args) => pending.extend(args.iter().cloned()),
                Node::Pow([base, exponent])
                    if matches!(exponent.as_number(),
                    Some(Number::Integer(n)) if n.to_i64().is_some_and(|n| n > 1 && usize::try_from(n).is_ok())) =>
                {
                    pending.push(base.clone());
                }
                // A function of the parameters alone (`exp(100**(-q))`):
                // expansion leaves it as it is and multiplies it like a
                // symbol.
                Node::Func(..) | Node::Apply(..)
                    if !bela_solvers::util::has_where(&e, |a| generators.contains(a))
                        && crate::assume::ask(&e, crate::assume::Fact::Commutative)
                            == Some(true)
                        && self.expand(&e).ok().as_ref() == Some(&e) =>
                {
                    params.push(e.clone());
                }
                _ => return None,
            }
        }
        if params.is_empty() {
            return None;
        }
        let nv = gens.len();
        let mut all = gens.to_vec();
        all.extend(params.iter().cloned());
        let ring = self.domain_of(&DomainSpec::Poly(Ground::QQ, all));
        let Coef::Poly(poly) = self.sympy_to_coef(raw, &ring).ok()? else {
            return None;
        };
        let mut keys: Vec<Vec<usize>> = vec![];
        let mut parts: Vec<Vec<Expr>> = vec![];
        let mut index: std::collections::HashMap<Vec<usize>, usize> = Default::default();
        for (m, c) in poly.terms.iter() {
            let key = m[..nv].to_vec();
            let mut factors = vec![coef_to_expr(self, c)];
            for (p, &k) in params.iter().zip(&m[nv..]) {
                if k > 0 {
                    factors.push(self.pow_(p, &self.int(k as i64)));
                }
            }
            let term = self.mul_(factors);
            let i = *index.entry(key.clone()).or_insert_with(|| {
                keys.push(key);
                parts.push(vec![]);
                keys.len() - 1
            });
            parts[i].push(term);
        }
        Some(
            keys.into_iter()
                .zip(parts)
                .map(|(k, ts)| (occurring(&k), self.add_(ts)))
                .collect(),
        )
    }
    fn heurisch_linear_param_terms(
        &self,
        raw: &Expr,
        vs: &[Expr],
        coeffs: &[Expr],
        distinct: &[Expr],
    ) -> Option<LinearTerms> {
        let (p, params) = self.heurisch_linear_param_numer(raw, vs, coeffs)?;
        let nv = vs.len();
        let column: Vec<usize> = coeffs
            .iter()
            .map(|k| distinct.iter().position(|d| d == k))
            .collect::<Option<_>>()?;
        let mut groups: std::collections::BTreeMap<(u64, u32), Vec<Expr>> = Default::default();
        for (k, c) in &p.terms {
            let mut factors = vec![coef_to_expr(self, &c.to_coef())];
            for (i, q) in params.iter().enumerate() {
                let e = p.pexponent(k.pmonom, i);
                if e > 0 {
                    factors.push(self.pow_(q, &self.int(e as i64)));
                }
            }
            groups
                .entry((k.monom, k.slot))
                .or_default()
                .push(self.mul_(factors));
        }
        Some(
            groups
                .into_iter()
                .map(|((monom, slot), ts)| {
                    let exponents = (0..nv).map(|i| (i, p.exponent(monom, i)));
                    let mut m: Vec<_> = exponents.filter(|&(_, e)| e > 0).collect();
                    if slot > 0 {
                        m.push((column[slot as usize - 1], 1));
                    }
                    (m, self.add_(ts))
                })
                .collect(),
        )
    }
    fn heurisch_linsys(
        &self,
        raw_numer: &Expr,
        vs: &[Expr],
        coeffs: &[Expr],
    ) -> Result<Option<Vec<(Expr, Expr)>>> {
        use super::modular::{Verdict, verdict};
        if coeffs.len() >= MODULAR_FROM && verdict(raw_numer, vs, coeffs) == Verdict::Inconsistent {
            return Ok(None);
        }
        let nv = vs.len();
        if let Some(p) = self.heurisch_linear_numer(raw_numer, vs, coeffs) {
            // Linear over `QQ`: the equations straight from the terms, with
            // no expression per coefficient.
            let mut keys: Vec<Vec<usize>> = vec![];
            let mut rows: hashbrown::HashMap<u64, usize, crate::hash::MixBuildHasher> =
                Default::default();
            let mut eqs: Vec<Eq> = vec![];
            for (k, c) in &p.terms {
                let row = *rows.entry(k.monom).or_insert_with(|| {
                    keys.push((0..nv).map(|i| p.exponent(k.monom, i)).collect());
                    eqs.push(Eq {
                        coeffs: vec![],
                        rhs: Dom::QQ.zero(),
                    });
                    keys.len() - 1
                });
                match k.slot {
                    0 => eqs[row].rhs = c.to_coef(),
                    j => eqs[row].coeffs.push((j as usize - 1, c.to_coef())),
                }
            }
            if keys.is_empty() {
                return Ok(Some(vec![]));
            }
            return self.heurisch_solve_eqs(&keys, eqs, &Dom::QQ, coeffs);
        }
        let mut gens = vs.to_vec();
        gens.extend(coeffs.iter().cloned());
        let known: crate::hash::ExprSet = gens.iter().cloned().collect();
        let opaque = || {
            super::ansatz::rebuild_leaves(raw_numer, &known)
                .iter()
                .any(|l| self.free_symbols(l).iter().any(|s| known.contains(s)))
        };
        // Repeated unknowns (SymPy's `PolyRing` of `poly_coeffs` may list
        // one twice) take the exponent at their last position: `from_expr`
        // maps each symbol through `dict(zip(self.symbols, self.gens))`.
        let mut last: Vec<usize> = vec![];
        let mut distinct: Vec<Expr> = vec![];
        for (i, g) in gens.iter().enumerate() {
            match distinct.iter().position(|d| d == g) {
                Some(k) => last[k] = i,
                None => {
                    distinct.push(g.clone());
                    last.push(i);
                }
            }
        }
        let direct = self
            .heurisch_exact_numer(raw_numer, &distinct)
            .or_else(|| self.heurisch_linear_param_terms(raw_numer, vs, coeffs, &distinct))
            .or_else(|| self.heurisch_param_numer(raw_numer, &distinct));
        let mut rebuilt_opaque = false;
        let rep = match direct {
            Some(rep) => rep,
            // A leaf in the generators (`B**_x4`) is an `EX` constant of
            // `from_expr`, which rebuilds sums and products without
            // expanding the leaves.
            None if opaque() => {
                if rejects_opaque_constant_part(self, raw_numer, &distinct, &last, nv) {
                    return Ok(None);
                }
                let Some(terms) = self.heurisch_rebuild_numer(raw_numer, &distinct)? else {
                    return Ok(None);
                };
                rebuilt_opaque = true;
                terms.into_iter().map(|(m, c)| (occurring(&m), c)).collect()
            }
            None => {
                // Preserve full expansion and coefficient-operation order for
                // EX, algebraic parameters and inexact ground coefficients.
                let expanded = self.expand(raw_numer)?;
                self.sparse_dict_if_gens(&expanded, &distinct)
                    // `except ValueError: raise PolynomialError` (no message)
                    .map_err(|e| match e {
                        e if bela_par::work::stop() => e,
                        _ => Error::Polynomial(String::new()),
                    })?
                    .into_iter()
                    .map(|(m, c)| {
                        let (places, exponents): (Vec<_>, Vec<_>) = m.into_iter().unzip();
                        let exponents = monom_usize(&exponents);
                        (places.into_iter().zip(exponents).collect(), c)
                    })
                    .collect()
            }
        };
        // Each term's coefficient becomes several expressions of a kilobyte.
        bela_par::work::charge(500 * rep.len());
        if bela_par::work::stop() {
            return Ok(None);
        }
        // The terms by their monomial in V: one equation each.
        let mut keys: Vec<Vec<usize>> = vec![];
        // Each key's row, for a lookup that doesn't scan every key.
        let mut rows: hashbrown::HashMap<Vec<usize>, usize, crate::hash::MixBuildHasher> =
            Default::default();
        let mut terms: Vec<(usize, Option<usize>, Expr)> = vec![];
        for (exponents, c) in rep {
            let mut m = vec![0; gens.len()];
            for (k, e) in exponents {
                m[last[k]] = e;
            }
            let unknown = match m[nv..].iter().sum::<usize>() {
                0 => None,
                1 => m[nv..].iter().position(|&e| e == 1),
                _ => {
                    return Err(Error::Polynomial(
                        "Nonlinear term encountered in solve_lin_sys".into(),
                    ));
                }
            };
            let row = match rows.entry_ref(&m[..nv]) {
                hashbrown::hash_map::EntryRef::Occupied(entry) => *entry.get(),
                hashbrown::hash_map::EntryRef::Vacant(entry) => {
                    keys.push(m[..nv].to_vec());
                    *entry.insert(keys.len() - 1)
                }
            };
            terms.push((row, unknown, c));
        }
        if terms.is_empty() {
            return Ok(Some(vec![]));
        }
        let all: Vec<Expr> = terms.iter().map(|(_, _, c)| c.clone()).collect();
        if rebuilt_opaque && !opaque_coefficients_fit(self, &all) {
            return Ok(None);
        }
        let (mut dom, mut cs) = self.construct_domain_opt(&all, true, None)?;
        if dom.is_ex()
            && let Some(sol) = self.heurisch_solve_by_field(&keys, &terms, coeffs)?
        {
            return Ok(sol);
        }
        if dom.is_ex() {
            // `ring.from_expr` builds the coefficients by `EX` arithmetic,
            // which simplifies each.
            let simplified: Vec<Expr> = all
                .iter()
                .map(|c| Ok(self.expand_mul_top(&self.mcancel(c)?)))
                .collect::<Result<_>>()?;
            (dom, cs) = self.construct_domain_opt(&simplified, true, None)?;
        }
        let mut eqs: Vec<Eq> = keys
            .iter()
            .map(|_| Eq {
                coeffs: vec![],
                rhs: dom.zero(),
            })
            .collect();
        for ((row, unknown, _), c) in terms.iter().zip(cs) {
            if c.is_zero() {
                continue;
            }
            match unknown {
                Some(j) => eqs[*row].coeffs.push((*j, c)),
                None => eqs[*row].rhs = c,
            }
        }
        self.heurisch_solve_eqs(&keys, eqs, &dom, coeffs)
    }
    fn heurisch_solve_eqs(
        &self,
        keys: &[Vec<usize>],
        mut eqs: Vec<Eq>,
        dom: &Dom,
        coeffs: &[Expr],
    ) -> Result<Option<Vec<(Expr, Expr)>>> {
        // `numer.coeffs()`: the monomials in lex order, largest first.
        let mut order: Vec<usize> = (0..keys.len()).collect();
        order.sort_by(|&a, &b| keys[b].cmp(&keys[a]));
        let mut kept: Vec<Eq> = vec![];
        for r in order {
            let mut e = std::mem::replace(
                &mut eqs[r],
                Eq {
                    coeffs: vec![],
                    rhs: dom.zero(),
                },
            );
            if e.coeffs.is_empty() {
                if e.rhs.is_zero() {
                    continue;
                }
                return Ok(None);
            }
            e.coeffs.sort_by_key(|(j, _)| *j);
            kept.push(e);
        }
        // Connected components of the unknowns.
        let mut parent: Vec<usize> = (0..coeffs.len()).collect();
        for e in &kept {
            for w in e.coeffs.windows(2) {
                let (a, b) = (find(&mut parent, w[0].0), find(&mut parent, w[1].0));
                parent[a] = b;
            }
        }
        if matches!(dom, Dom::QQ | Dom::ZZ) {
            return self.heurisch_solve_rational(kept, &mut parent, dom, coeffs);
        }
        // Per component: its equations, and its unknowns in order. The columns
        // of the others are 0 in all its rows.
        let mut comps: Vec<(usize, Vec<&Eq>, Vec<usize>)> = vec![];
        for e in &kept {
            let root = find(&mut parent, e.coeffs[0].0);
            let k = comps
                .iter()
                .position(|(r, ..)| *r == root)
                .unwrap_or_else(|| {
                    comps.push((root, vec![], vec![]));
                    comps.len() - 1
                });
            comps[k].1.push(e);
            comps[k].2.extend(e.coeffs.iter().map(|(j, _)| *j));
        }
        let mut sol = vec![];
        for (_, eqs, mut columns) in comps {
            columns.sort_unstable();
            columns.dedup();
            let n = columns.len();
            // Every row has all columns.
            bela_par::work::charge(eqs.len() * (n + 1) / 8);
            if bela_par::work::stop() {
                return Ok(None);
            }
            let mut rows: Vec<Vec<Coef>> = eqs
                .iter()
                .map(|e| {
                    let mut row = vec![dom.zero(); n + 1];
                    for (j, c) in &e.coeffs {
                        let column = columns.binary_search(j).expect("a column of its own");
                        row[column] = c.clone();
                    }
                    row[n] = dom.neg(&e.rhs);
                    row
                })
                .collect();
            let pivots = ddm_irref(&mut rows, dom)?;
            if pivots.last() == Some(&n) {
                return Ok(None);
            }
            for (i, p) in pivots.into_iter().enumerate() {
                sol.push((coeffs[columns[p]].clone(), coef_to_expr(self, &rows[i][n])));
            }
        }
        Ok(Some(sol))
    }
    fn heurisch_solve_rational(
        &self,
        kept: Vec<Eq>,
        parent: &mut [usize],
        dom: &Dom,
        coeffs: &[Expr],
    ) -> Result<Option<Vec<(Expr, Expr)>>> {
        // Per component: its equations and its unknowns.
        let mut comps: Vec<(usize, Vec<Eq>, Vec<usize>)> = vec![];
        let mut index: std::collections::HashMap<usize, usize> = Default::default();
        for e in kept {
            let root = find(parent, e.coeffs[0].0);
            let k = *index.entry(root).or_insert_with(|| {
                comps.push((root, vec![], vec![]));
                comps.len() - 1
            });
            comps[k].2.extend(e.coeffs.iter().map(|(j, _)| *j));
            comps[k].1.push(e);
        }
        let mut sol = vec![];
        for (_, eqs, mut cols) in comps {
            cols.sort_unstable();
            cols.dedup();
            let width = cols.len();
            let col_of: std::collections::HashMap<usize, usize> =
                cols.iter().enumerate().map(|(i, &j)| (j, i)).collect();
            let mut a = std::collections::BTreeMap::new();
            for (r, e) in eqs.into_iter().enumerate() {
                let mut row: bela_polys::matrices::SRow =
                    e.coeffs.into_iter().map(|(j, c)| (col_of[&j], c)).collect();
                if !e.rhs.is_zero() {
                    row.insert(width, dom.neg(&e.rhs));
                }
                a.insert(r, row);
            }
            let matrix = Rep::Sparse(bela_polys::matrices::SMat {
                rows: a.len(),
                cols: width + 1,
                dom: dom.clone(),
                a,
            });
            // Sparse Gauss-Jordan over QQ: these systems have a few
            // entries per row, and the fraction-free elimination `auto`
            // picks for the denser ones grows every row's integers (exact
            // bigint quotients were most of FriCAS 173 and 292). The form
            // is unique, so the method does not change the solution.
            let (reduced, pivots) = rref::rref(&matrix, "GJ").map_err(|e| match e {
                bela_polys::matrices::DMError::Poly(e) => poly_err(e),
                e => Error::Polynomial(e.to_string()),
            })?;
            if pivots.last() == Some(&width) {
                return Ok(None);
            }
            for (i, p) in pivots.into_iter().enumerate() {
                sol.push((
                    coeffs[cols[p]].clone(),
                    coef_to_expr(self, &reduced.getitem(i, width)),
                ));
            }
        }
        Ok(Some(sol))
    }
    fn heurisch_solve_by_field(
        &self,
        keys: &[Vec<usize>],
        terms: &[(usize, Option<usize>, Expr)],
        coeffs: &[Expr],
    ) -> Result<FieldSolution> {
        let all: Vec<Expr> = terms.iter().map(|(_, _, c)| c.clone()).collect();
        let Some(k) = field::Field::of(self, &all) else {
            return Ok(None);
        };
        // Each row's entries over the field, with the index of their term.
        struct Row {
            coeffs: Vec<(usize, Coef, usize)>,
            rhs: Option<(Coef, usize)>,
        }
        let empty = || Row {
            coeffs: vec![],
            rhs: None,
        };
        let mut rows: Vec<Row> = keys.iter().map(|_| empty()).collect();
        for (t, (row, unknown, c)) in terms.iter().enumerate() {
            let Some(x) = k.element(c) else {
                return Ok(None);
            };
            if x.is_zero() {
                continue;
            }
            match unknown {
                Some(j) => rows[*row].coeffs.push((*j, x, t)),
                None => rows[*row].rhs = Some((x, t)),
            }
        }
        // `numer.coeffs()`: the monomials in lex order, largest first.
        let mut order: Vec<usize> = (0..keys.len()).collect();
        order.sort_by(|&a, &b| keys[b].cmp(&keys[a]));
        let mut kept: Vec<Row> = vec![];
        for r in order {
            let mut e = std::mem::replace(&mut rows[r], empty());
            if e.coeffs.is_empty() {
                if e.rhs.is_none() {
                    continue;
                }
                return Ok(Some(None));
            }
            e.coeffs.sort_by_key(|(j, _, _)| *j);
            kept.push(e);
        }
        let mut parent: Vec<usize> = (0..coeffs.len()).collect();
        for e in &kept {
            for w in e.coeffs.windows(2) {
                let (a, b) = (find(&mut parent, w[0].0), find(&mut parent, w[1].0));
                parent[a] = b;
            }
        }
        let mut comps: Vec<Vec<&Row>> = vec![];
        let mut index: std::collections::HashMap<usize, usize> = Default::default();
        for e in &kept {
            let root = find(&mut parent, e.coeffs[0].0);
            let i = *index.entry(root).or_insert_with(|| {
                comps.push(vec![]);
                comps.len() - 1
            });
            comps[i].push(e);
        }
        let ex = self.ex_domain();
        // `ring.from_expr` builds the coefficients by `EX` arithmetic, which
        // simplifies each.
        let ex_entry = |t: usize| -> Result<Coef> {
            let e = self.expand_mul_top(&self.mcancel(&terms[t].2)?);
            bela_polytools::poly::expr_to_coef(&e, &ex)
        };
        let mut sol = vec![];
        for eqs in comps {
            let mut cols: Vec<usize> = eqs
                .iter()
                .flat_map(|e| e.coeffs.iter().map(|(j, _, _)| *j))
                .collect();
            cols.sort_unstable();
            cols.dedup();
            let width = cols.len();
            let col_of: std::collections::HashMap<usize, usize> =
                cols.iter().enumerate().map(|(i, &j)| (j, i)).collect();
            let rows: Vec<bela_polys::matrices::SRow> = eqs
                .iter()
                .map(|e| {
                    let mut row: bela_polys::matrices::SRow = e
                        .coeffs
                        .iter()
                        .map(|(j, x, _)| (col_of[j], x.clone()))
                        .collect();
                    if let Some((x, _)) = &e.rhs {
                        row.insert(width, k.dom.neg(x));
                    }
                    row
                })
                .collect();
            let structure = match field::structure(&rows, width, &k.dom) {
                None => return Ok(None),
                Some(field::Outcome::Inconsistent) => return Ok(Some(None)),
                Some(field::Outcome::Solvable(s)) => s,
            };
            if structure.nonzero.is_empty() {
                continue;
            }
            // The square system of the nonzero pivots over `EX`.
            let n = structure.nonzero.len();
            let mut a: Vec<Vec<Coef>> = vec![];
            for &r in &structure.rows {
                let e = eqs[r];
                let mut row = vec![ex.zero(); n + 1];
                for (i, &p) in structure.nonzero.iter().enumerate() {
                    if let Some(&(_, _, t)) = e.coeffs.iter().find(|(j, _, _)| col_of[j] == p) {
                        row[i] = ex_entry(t)?;
                    }
                }
                if let Some(&(_, t)) = e.rhs.as_ref() {
                    row[n] = ex.neg(&ex_entry(t)?);
                }
                a.push(row);
            }
            let pivots = ddm_irref_gj(&mut a, &ex)?;
            if pivots != (0..n).collect::<Vec<_>>() {
                // `EX` disagrees about a zero: decline to the full system.
                return Ok(None);
            }
            for (i, &p) in structure.nonzero.iter().enumerate() {
                sol.push((coeffs[cols[p]].clone(), coef_to_expr(self, &a[i][n])));
            }
        }
        Ok(Some(Some(sol)))
    }
}
