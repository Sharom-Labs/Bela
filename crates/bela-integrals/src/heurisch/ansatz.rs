//! The candidate antiderivative of `heurisch` and its coefficients: the
//! splitting of denominators into special and normal parts
//! (`_splitter`, `_deflation`), the polynomial part, the logarithms and
//! arctangents of the irreducible factors (`_integrate`).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/heurisch.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::CoefficientDomainContext as _;
use bela_polytools::prelude::PolyApiArithmeticContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyApiTransformsContext as _;
use bela_polytools::prelude::PolyConversionContext as _;
use bela_polytools::prelude::PolyDomainsContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyGcdContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::order::ordered;

use super::super::has;
use super::grading::{Exponents, Field, Grading};
use super::size::{MOST_MONOMIALS, monomials};

/// What the candidate is built from: the variables `V` standing for the
/// terms, the substitution `mapping` (term to variable), the derivation's
/// coefficients `numers` over the common denominator `denom`.
pub(crate) struct Setup {
    pub symbol_index: i64,
    pub vs: Vec<Expr>,
    pub terms: Vec<Expr>,
    pub mapping: Vec<(Expr, Expr)>,
    pub numers: Vec<Expr>,
    pub denom: Expr,
}

impl Setup {
    /// All that [`HeurischAnsatzContextInternal::heurisch_solve`] depends on,
    /// for the integrand `f`, apart from the terms themselves.
    pub(super) fn problem(&self, c: &Context, f: &Expr, degree_offset: i64) -> Result<Expr> {
        let mut parts = vec![c.int(degree_offset), c.hsub(self, f)?, self.denom.clone()];
        for (term, numer) in self.terms.iter().zip(&self.numers) {
            parts.push(c.hsub(self, term)?);
            parts.push(numer.clone());
        }
        Ok(c.tuple_(parts))
    }
}

/// `_exponent(g)`: the degree of the ansatz a radical asks for (a Python
/// int: `y**(1/(2**64 + 1))` asks for `2**64 + 1`).
fn exponent(g: &Expr) -> Integer {
    match g.node() {
        Node::Pow([_, e]) => match e.as_number() {
            Some(Number::Rational(r)) => {
                let (p, q) = (r.numer(), r.denom());
                if p.is_negative() {
                    p.add(q).abs()
                } else {
                    p.add(q).sub(&Integer::ONE)
                }
            }
            _ => Integer::ONE,
        },
        _ => {
            let args = crate::order::sympy_args(g);
            args.iter()
                .map(exponent)
                .max_by(|a, b| a.to_big().cmp(&b.to_big()))
                .unwrap_or(Integer::ONE)
        }
    }
}

/// The work for one monomial of the ansatz: to make it, its unknown, and its
/// place in the order.
const MONOMIAL: usize = 200;

/// Whether `itermonomials(V, d)`, the monomials of total degree at most `d`, are
/// too many to make: many variables at a high degree have millions.
fn too_many(variables: usize, d: i64) -> bool {
    let degree = u64::try_from(d).unwrap_or(0);
    monomials(variables, degree).is_none_or(|n| n > MOST_MONOMIALS)
}

/// The monomials in `vs` of total degree at most `d` that the ansatz needs: each
/// is an unknown of the linear system. `None` for too many, and once the work is
/// used up.
fn itermonomials(
    c: &Context,
    vs: &[Expr],
    d: i64,
    needs: impl Fn(&Exponents) -> bool,
) -> Option<Vec<Expr>> {
    if too_many(vs.len(), d) {
        return None;
    }
    let made = |m: &Exponents| {
        bela_par::work::charge(MONOMIAL);
        let factors = vs.iter().zip(m).filter(|(_, k)| **k > 0);
        c.mul_(factors.map(|(v, k)| c.pow_(v, &c.int(*k as i64))).collect())
    };
    let mut out = vec![];
    let mut frontier = vec![(vec![0; vs.len()], 0usize)];
    for degree in 0..=d.max(0) {
        let mut next = vec![];
        for (m, start) in &frontier {
            if bela_par::work::stop() {
                return None;
            }
            if needs(m) {
                out.push(made(m));
            }
            for i in *start..vs.len() {
                if degree < d {
                    let mut m = m.clone();
                    m[i] += 1;
                    next.push((m, i));
                }
            }
        }
        frontier = next;
    }
    Some(out)
}

/// `diff(e, v)` for an ansatz, a sum of up to thousands of unknowns times
/// monomials in symbols: the general derivative finds the free symbols of each
/// part first.
fn slope(c: &Context, e: &Expr, v: &Expr) -> Result<Expr> {
    if e == v {
        return Ok(c.one());
    }
    match e.node() {
        Node::Number(_) | Node::Symbol(_) => Ok(c.zero()),
        Node::Add(args) => {
            let slopes = args.iter().map(|a| slope(c, a, v));
            Ok(c.add_(slopes.collect::<Result<_>>()?))
        }
        Node::Mul(args) => {
            let mut products = vec![];
            for (i, a) in args.iter().enumerate() {
                let d = slope(c, a, v)?;
                if !d.is_zero() {
                    let mut factors = args.to_vec();
                    factors[i] = d;
                    products.push(c.mul_(factors));
                }
            }
            Ok(c.add_(products))
        }
        Node::Pow([b, n]) if matches!(n.as_number(), Some(Number::Integer(_))) => {
            let d = slope(c, b, v)?;
            if d.is_zero() {
                return Ok(d);
            }
            let less = c.sub_(n, &c.one());
            Ok(c.mul_(vec![n.clone(), c.pow_(b, &less), d]))
        }
        _ => c.mdiff(e, v),
    }
}

/// The monomials of a polynomial in the variables `vs`.
fn exponents(c: &Context, e: &Expr, vs: &[Expr]) -> Option<Vec<Exponents>> {
    let p = c.as_poly_opt(e, vs).ok()??;
    let constant = |k: &Expr| !vs.iter().any(|v| has(k, v));
    let terms = c.poly_terms(&p).into_iter().filter(|(_, k)| !k.is_zero());
    terms.map(|(m, k)| constant(&k).then_some(m)).collect()
}

/// The weights of the integrand `p/q` (see [`super::grading`]), for an ansatz with
/// the denominator `poly_denom` and the factors `reducibles`. Rounded coefficients
/// keep the whole ansatz.
fn grading(
    c: &Context,
    s: &Setup,
    (p, q): (&Expr, &Expr),
    poly_denom: &Expr,
    reducibles: &[Expr],
) -> Option<Grading> {
    let mut all = [p, q, poly_denom, &s.denom].into_iter().chain(&s.numers);
    if all.any(crate::traverse::has_float) {
        return None;
    }
    let of = |e: &Expr| exponents(c, e, &s.vs);
    let each = |es: &[Expr]| es.iter().map(of).collect::<Option<Vec<_>>>();
    Grading::new(&Field {
        derivatives: &each(&s.numers)?,
        denominator: &of(&s.denom)?,
        integrand: (&of(p)?, &of(q)?),
        below: &of(poly_denom)?,
        factors: &each(reducibles)?,
    })
}

/// What `_integrate` shares between its calls.
pub(crate) struct Parts<'a> {
    pub poly_part: &'a Expr,
    pub poly_denom: &'a Expr,
    pub reducibles: &'a [Expr],
    pub f: &'a Expr,
    /// Whether an antiderivative can have logarithms and arctangents.
    pub logarithms: bool,
}

/// The nodes of `e` in which one of the symbols `known` is free: the free
/// symbols of a sum, product, or power are those of its arguments, so one
/// pass finds them all.
fn holding(c: &crate::Context, e: &Expr, known: &crate::hash::ExprSet) -> crate::hash::ExprSet {
    let mut found = crate::hash::ExprSet::default();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        let holds = match n.node() {
            Node::Add(args) | Node::Mul(args) => args.iter().any(|a| found.contains(a)),
            Node::Pow(args) => args.iter().any(|a| found.contains(a)),
            _ => known.contains(&n) || c.free_symbols(&n).iter().any(|s| known.contains(s)),
        };
        if holds {
            found.insert(n);
        }
    }
    found
}

/// The leaves `PolyRing(V, PolyRing(coeffs, K)).from_expr(e)` hands to
/// the ground domain: `_rebuild` descends through sums, products and
/// powers with an integer exponent above 1, stopping at the generators.
pub(super) fn rebuild_leaves(e: &Expr, known: &crate::hash::ExprSet) -> crate::hash::ExprSet {
    let mut leaves = crate::hash::ExprSet::default();
    let mut pending = vec![e.clone()];
    while let Some(e) = pending.pop() {
        if known.contains(&e) {
            continue;
        }
        match e.node() {
            Node::Add(a) | Node::Mul(a) => pending.extend(a.iter().cloned()),
            Node::Pow([b, x])
                if matches!(x.as_number(), Some(Number::Integer(n))
                    if !n.is_negative() && !n.is_zero() && !n.is_one()) =>
            {
                pending.push(b.clone());
            }
            _ => {
                leaves.insert(e);
            }
        }
    }
    leaves
}

/// Whether `PolyRing(V, PolyRing(coeffs, K)).from_expr(e)` reaches a leaf
/// that `Domain.convert` rejects (`_not_a_coeff`: `nan`, `oo`, `-oo`,
/// `zoo`). Both rings' `_rebuild` descend through sums, products and
/// powers with an integer exponent above 1, stopping at their generators.
fn rebuild_has_illegal(e: &Expr, vs: &[Expr], coeffs: &[Expr]) -> bool {
    // One set lookup per node rather than a scan of every unknown.
    let known: crate::hash::ExprSet = vs.iter().chain(coeffs).cloned().collect();
    has_illegal(e, &known)
}

fn has_illegal(e: &Expr, known: &crate::hash::ExprSet) -> bool {
    if known.contains(e) {
        return false;
    }
    match e.node() {
        Node::Add(args) | Node::Mul(args) => args.iter().any(|a| has_illegal(a, known)),
        Node::Pow([b, x])
            if matches!(x.as_number(), Some(Number::Integer(n))
                if !n.is_negative() && !n.is_zero() && !n.is_one()) =>
        {
            has_illegal(b, known)
        }
        Node::Special(
            Special::NaN | Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity,
        ) => true,
        _ => false,
    }
}

#[cfg(test)]
#[path = "ansatz/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HeurischAnsatzContextInternal {
    /// `_substitute(expr)`: the terms replaced by their variables.
    fn hsub(&self, s: &Setup, e: &Expr) -> Result<Expr>;
    /// `_derivation(h)`: `sum(d * h.diff(v))`.
    fn derivation(&self, s: &Setup, h: &Expr) -> Result<Expr>;
    /// `p.as_poly(y).<method>()`: `as_poly` gives None for a non-polynomial,
    /// which has no `method` (AttributeError).
    fn h_poly_in(&self, p: &Expr, y: &Expr, method: &str) -> Result<bela_polytools::poly::Poly>;
    /// `_deflation(p)`.
    fn deflation(&self, s: &Setup, p: &Expr) -> Result<Expr>;
    fn deflation_guarded(&self, s: &Setup, p: &Expr) -> Result<Expr>;
    /// `quo(f, g, y)` for expressions.
    fn quo_in(&self, f: &Expr, g: &Expr, y: &Expr) -> Result<Expr>;
    fn validation_gcd(&self, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr>;
    fn validation_lcm(&self, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr>;
    /// `_splitter(p)`: `(special, normal)` parts of `p`.
    fn splitter(&self, s: &Setup, p: &Expr) -> Result<(Expr, Expr)>;
    fn splitter_guarded(&self, s: &Setup, p: &Expr) -> Result<(Expr, Expr)>;
    /// The ansatz of `heurisch` for `f` and its solution, before the
    /// variables are replaced back by the terms; `None` when no candidate
    /// works.
    fn heurisch_solve(&self, s: &Setup, f: &Expr, degree_offset: i64) -> Result<Option<Expr>>;
    fn poly_total_degree_m(&self, p: &bela_polytools::poly::Poly) -> i64;
    /// `_integrate(field)`: `field_q` for `field='Q'` (the reducibles as
    /// they are), else each split into linear factors over the complex
    /// numbers.
    fn heurisch_integrate(
        &self,
        s: &Setup,
        parts: &Parts<'_>,
        poly_coeffs: &mut Vec<Expr>,
        field_q: bool,
    ) -> Result<Option<Expr>>;
    /// Whether `ring.from_expr(raw_numer)` converts the terms free of the
    /// unknowns and variables to the ground domain, `construct_domain` of
    /// the `non_syms` (with `field=True`). The ground domain is built from
    /// their expanded factors (`exp(r - 7)` gives `ZZ(E, exp(-1), exp(r))`)
    /// but `from_expr` does not expand, so such a term does not convert.
    /// `None` when it does not, else whether the ground domain is `EX`.
    fn heurisch_ground(&self, e: &Expr, vs: &[Expr], coeffs: &[Expr]) -> Result<Option<bool>>;
    /// `e` with the leaves `from_expr` hands to an `EX` ground (see
    /// [`rebuild_leaves`]) that are zero (`is_zero` is True) replaced by 0.
    fn rebuild_zero_leaves(&self, e: &Expr, known: &crate::hash::ExprSet) -> Result<Expr>;
    /// `find_non_syms(raw_numer)` succeeds: the expression is built from
    /// numbers, the unknowns and variables, and terms free of them by
    /// sums, products and powers.
    fn heurisch_polynomial_like(&self, e: &Expr, coeffs: &[Expr], vs: &[Expr]) -> bool;
    /// `root_factors(f, z)`: `f` as a polynomial in `z` split into the
    /// linear factors of its roots (and what is left), as expressions.
    fn root_factors(&self, f: &Expr, z: &Expr) -> Result<Vec<Expr>>;
    /// `roots(F)` without filters: `(root, multiplicity)`.
    fn roots_raw_poly(&self, p: &bela_polytools::poly::Poly) -> Result<Vec<(Expr, usize)>>;
    #[allow(dead_code)]
    fn heurisch_i(&self) -> Expr;
}

impl HeurischAnsatzContextInternal for crate::Context {
    fn hsub(&self, s: &Setup, e: &Expr) -> Result<Expr> {
        self.msubs_seq(e, &s.mapping)
    }
    fn derivation(&self, s: &Setup, h: &Expr) -> Result<Expr> {
        let mut terms = vec![];
        for (d, v) in s.numers.iter().zip(&s.vs) {
            terms.push(self.mul_(vec![d.clone(), slope(self, h, v)?]));
        }
        Ok(self.add_(terms))
    }
    fn h_poly_in(&self, p: &Expr, y: &Expr, method: &str) -> Result<bela_polytools::poly::Poly> {
        let p = self
            .as_poly_opt(p, std::slice::from_ref(y))?
            .ok_or_else(|| {
                Error::Attribute(format!("'NoneType' object has no attribute '{method}'"))
            })?;
        Ok(
            match self.formal_coefficient_validation(std::slice::from_ref(&p), false)? {
                Some(mut ps) => ps.remove(0),
                None => p,
            },
        )
    }
    fn deflation(&self, s: &Setup, p: &Expr) -> Result<Expr> {
        crate::recursion::nested(|| self.deflation_guarded(s, p))?
    }
    fn deflation_guarded(&self, s: &Setup, p: &Expr) -> Result<Expr> {
        for y in &s.vs {
            if !has(p, y) {
                continue;
            }
            if !self.derivation(s, p)?.is_zero() {
                let (c, q) = self.poly_primitive(&self.h_poly_in(p, y, "primitive")?)?;
                let dq = self.poly_diff(&q, 0, 1)?;
                let g = self.poly_as_expr(&self.poly_gcd2(&q, &dq)?);
                return Ok(self.mul_(vec![self.deflation(s, &c)?, g]));
            }
        }
        Ok(p.clone())
    }
    fn quo_in(&self, f: &Expr, g: &Expr, y: &Expr) -> Result<Expr> {
        let ps = self
            .parallel_polys(&[f.clone(), g.clone()], std::slice::from_ref(y))?
            .ok_or_else(|| Error::Polynomial("quo".into()))?;
        let ps = self
            .formal_coefficient_validation(&ps, false)?
            .unwrap_or(ps);
        Ok(self.poly_as_expr(&self.poly_quo(&ps[0], &ps[1])?))
    }
    fn validation_gcd(&self, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr> {
        if !bela_polytools::coefficient_domain::coefficient_validation_active() {
            return self.poly_gcd(f, g, gens);
        }
        if let Some(ps) = self.parallel_polys(&[f.clone(), g.clone()], gens)?
            && let Some(ps) = self.formal_coefficient_validation(&ps, false)?
        {
            return Ok(self.poly_as_expr(&self.poly_gcd2(&ps[0], &ps[1])?));
        }
        self.poly_gcd(f, g, gens)
    }
    fn validation_lcm(&self, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr> {
        if bela_polytools::coefficient_domain::coefficient_validation_active()
            && let Some(ps) = self.parallel_polys(&[f.clone(), g.clone()], gens)?
            && let Some(ps) = self.formal_coefficient_validation(&ps, false)?
        {
            return Ok(self.poly_as_expr(&self.poly_lcm2(&ps[0], &ps[1])?));
        }
        self.poly_lcm(f, g, gens)
    }
    fn splitter(&self, s: &Setup, p: &Expr) -> Result<(Expr, Expr)> {
        // Non-finite coefficients can make the recursive quotient equal to
        // its input. SymPy reaches its recursion limit in this same splitter;
        // grow/bound the native stack rather than letting it overflow.
        crate::recursion::nested(|| self.splitter_guarded(s, p))?
    }
    fn splitter_guarded(&self, s: &Setup, p: &Expr) -> Result<(Expr, Expr)> {
        for y in &s.vs {
            if !has(p, y) {
                continue;
            }
            if !self.derivation(s, y)?.is_zero() {
                let (c, q) = self.poly_primitive(&self.h_poly_in(p, y, "primitive")?)?;
                let q = self.poly_as_expr(&q);
                let ys = std::slice::from_ref(y);
                let h = self.validation_gcd(&q, &self.derivation(s, &q)?, ys)?;
                let g = self.validation_gcd(&q, &self.mdiff(&q, y)?, ys)?;
                let sp = self.quo_in(&h, &g, y)?;
                let c_split = self.splitter(s, &c)?;
                if self.poly_degree(&self.h_poly_in(&sp, y, "degree")?, 0) == Some(0) {
                    return Ok((c_split.0, self.mul_(vec![q, c_split.1])));
                }
                let q_split = self.splitter(s, &self.mcancel(&self.div_(&q, &sp))?)?;
                return Ok((
                    self.mul_(vec![c_split.0, q_split.0, sp]),
                    self.mul_(vec![c_split.1, q_split.1]),
                ));
            }
        }
        Ok((self.one(), p.clone()))
    }
    fn heurisch_solve(&self, s: &Setup, f: &Expr, degree_offset: i64) -> Result<Option<Expr>> {
        let vs = &s.vs;
        let mut special: Vec<(Expr, bool)> = vec![];
        let mut put = |k: Expr, v: bool| match special.iter_mut().find(|(e, _)| *e == k) {
            Some(p) => p.1 = v,
            None => special.push((k, v)),
        };
        for term in &s.terms {
            match term.node() {
                Node::Func(Func::Tan, _) => {
                    let t = self.hsub(s, term)?;
                    put(
                        self.add_(vec![self.one(), self.pow_(&t, &self.int(2))]),
                        false,
                    );
                }
                Node::Func(Func::Tanh, _) => {
                    let t = self.hsub(s, term)?;
                    put(self.add_(vec![self.one(), t.clone()]), false);
                    put(self.sub_(&self.one(), &t), false);
                }
                Node::Func(Func::LambertW, _) => {
                    put(self.hsub(s, term)?, true);
                }
                _ => {}
            }
        }
        let ff = self.hsub(s, f)?;
        let (p, q) = self.as_numer_denom(&ff);
        let u_split = self.splitter(s, &s.denom)?;
        let v_split = self.splitter(s, &q)?;
        let mut polys: Vec<Expr> = vec![];
        for e in [v_split.0.clone(), v_split.1.clone(), u_split.0.clone()]
            .into_iter()
            .chain(special.iter().map(|(k, _)| k.clone()))
        {
            if !polys.contains(&e) {
                polys.push(e);
            }
        }
        let mut sp = vec![u_split.0.clone()];
        sp.extend(special.iter().filter(|(_, v)| *v).map(|(k, _)| k.clone()));
        let sp = self.mul_(sp);
        let mut degs = vec![];
        for e in [&sp, &p, &q] {
            match self.as_poly_opt(e, vs)? {
                Some(pl) => degs.push(self.poly_total_degree_m(&pl)),
                None => return Ok(None),
            }
        }
        let (a, b, c) = (degs[0], degs[1], degs[2]);
        let poly_denom = self.mul_(vec![
            sp.clone(),
            v_split.0.clone(),
            self.deflation(s, &v_split.1)?,
        ]);
        let (big_a, big_b) = (exponent(f), a + b.max(c));
        let d = big_a.to_big() + big_b + degree_offset;
        let d = if big_a.to_big() > 1.into() && big_b > 1 {
            d - 1
        } else {
            d
        };
        // `combinations_with_replacement(variables, max_degree)` takes a
        // C ssize_t.
        let Some(d) = num_traits::ToPrimitive::to_i64(&d) else {
            return Err(Error::Overflow(
                "Python int too large to convert to C ssize_t".into(),
            ));
        };
        if too_many(vs.len(), d) {
            return Ok(None);
        }
        // The derivative of `sinh` has `cosh`, which can be no variable. The ansatz
        // has each variable, so its equations would have `cosh` too, and aren't
        // polynomial.
        let polynomial = |e| self.heurisch_polynomial_like(e, &[], vs);
        if d >= 1 && !s.numers.iter().all(polynomial) {
            return Ok(None);
        }
        let mut reducibles: Vec<Expr> = vec![];
        let mut sorted_polys = polys.clone();
        ordered(&mut sorted_polys);
        for pl in &sorted_polys {
            // Logarithmic bases need exact algebraic dependencies. Public
            // factorization restores RR(parameter) coefficients, but using
            // approximate complex roots here can destroy those dependencies.
            // Lift only real inexact composite coefficient domains to their
            // associated exact domain for this internal symbolic factorization.
            let mut factor_input = pl.clone();
            if let Ok(Ok(poly)) = self.poly_from_expr_full(pl, vs, false, None)
                && !poly.dom.is_exact()
                && matches!(
                    poly.dom,
                    bela_polys::domain::Dom::Poly(_) | bela_polys::domain::Dom::Frac(_)
                )
            {
                let mut ground = &poly.dom;
                while let bela_polys::domain::Dom::Poly(r) | bela_polys::domain::Dom::Frac(r) =
                    ground
                {
                    ground = &r.dom;
                }
                if matches!(ground, bela_polys::domain::Dom::RR(_)) {
                    factor_input = self.poly_as_expr(&self.poly_to_exact(&poly)?);
                }
            }
            let (coeff, factors) = self.factor_list(&factor_input, vs)?;
            for e in std::iter::once(coeff).chain(factors.into_iter().map(|(f, _)| f)) {
                if !reducibles.contains(&e) {
                    reducibles.push(e);
                }
            }
        }
        let grading = grading(self, s, (&p, &q), &poly_denom, &reducibles);
        let needs = |m: &Exponents| grading.as_ref().is_none_or(|g| g.needs(m));
        let Some(mut monoms) = itermonomials(self, vs, d, needs) else {
            return Ok(None);
        };
        let logarithms = grading.as_ref().is_none_or(|g| g.logarithms);
        if monoms.is_empty() && !logarithms {
            return Ok(None);
        }
        ordered(&mut monoms);
        let mut poly_coeffs = self.heurisch_symbols("A", monoms.len(), s.symbol_index)?;
        let poly_part = self.add_(
            poly_coeffs
                .iter()
                .zip(&monoms)
                .map(|(k, m)| self.mul_(vec![k.clone(), m.clone()]))
                .collect(),
        );
        let parts = Parts {
            poly_part: &poly_part,
            poly_denom: &poly_denom,
            reducibles: &reducibles,
            f: &ff,
            logarithms,
        };
        let more_free = self.free_symbols(&ff).iter().any(|e| !vs.contains(e));
        if !more_free {
            // all free generators are identified in V
            if let Some(r) = self.heurisch_integrate(s, &parts, &mut poly_coeffs, true)? {
                return Ok(Some(r));
            }
        }
        self.heurisch_integrate(s, &parts, &mut poly_coeffs, false)
    }
    fn poly_total_degree_m(&self, p: &bela_polytools::poly::Poly) -> i64 {
        self.poly_terms(p)
            .iter()
            .map(|(m, _)| m.iter().sum::<usize>() as i64)
            .max()
            .unwrap_or(0)
    }
    fn heurisch_integrate(
        &self,
        s: &Setup,
        parts: &Parts<'_>,
        poly_coeffs: &mut Vec<Expr>,
        field_q: bool,
    ) -> Result<Option<Expr>> {
        let vs = &s.vs;
        let mut irreducibles: Vec<Expr> = vec![];
        let push = |v: &mut Vec<Expr>, e: Expr| {
            if !v.contains(&e) {
                v.push(e);
            }
        };
        if !parts.logarithms {
            // Nothing to factor.
        } else if field_q {
            for r in parts.reducibles {
                push(&mut irreducibles, r.clone());
            }
        } else {
            let mut sorted = parts.reducibles.to_vec();
            ordered(&mut sorted);
            for pl in &sorted {
                let fs = self.free_symbols(pl);
                let mut zv: Vec<Expr> = vs.iter().filter(|v| fs.contains(v)).cloned().collect();
                ordered(&mut zv);
                if let Some(z) = zv.first() {
                    for r in self.root_factors(pl, z)? {
                        push(&mut irreducibles, r);
                    }
                }
            }
        }
        let i = self.imaginary_unit();
        let mut sorted_irr = irreducibles.clone();
        ordered(&mut sorted_irr);
        let mut pairs: Vec<(Expr, Expr)> = vec![];
        for pl in &sorted_irr {
            let m = match self.collect(pl, std::slice::from_ref(&i), false, Some(false))? {
                Err(m) => m,
                Ok(_) => continue,
            };
            let get = |k: &Expr| m.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
            let y = get(&i).unwrap_or_else(|| self.zero());
            if y.is_zero() {
                continue;
            }
            let xr = get(&self.one()).unwrap_or_else(|| self.zero());
            if has(&xr, &i) || has(&y, &i) {
                continue; // nontrivial x + I*y
            }
            if !pairs.contains(&(xr.clone(), y.clone())) {
                pairs.push((xr, y));
            }
            irreducibles.retain(|e| e != pl);
        }
        let mut atans: Vec<Expr> = vec![];
        while let Some((xr, y)) = pairs.pop() {
            let ny = self.neg_(&y);
            if let Some(k) = pairs.iter().position(|(a, b)| *a == xr && *b == ny) {
                pairs.remove(k);
                // Choosing b with no minus sign
                let y = if self.could_extract_minus_sign(&y) {
                    ny
                } else {
                    y
                };
                push(
                    &mut irreducibles,
                    self.add_(vec![
                        self.mul_(vec![xr.clone(), xr.clone()]),
                        self.mul_(vec![y.clone(), y.clone()]),
                    ]),
                );
                let at = self.mf(Func::Atan, &self.div_(&xr, &y));
                if !atans.contains(&at) {
                    atans.push(at);
                }
            } else {
                push(
                    &mut irreducibles,
                    self.add_(vec![xr, self.mul_(vec![i.clone(), y])]),
                );
            }
        }
        let bs = self.heurisch_symbols("B", irreducibles.len(), s.symbol_index)?;
        let cs = self.heurisch_symbols("C", atans.len(), s.symbol_index)?;
        let mut log_part = vec![];
        let mut atan_part = vec![];
        ordered(&mut irreducibles);
        for (pl, b) in irreducibles.iter().zip(&bs).rev() {
            if vs.iter().any(|v| has(pl, v)) {
                poly_coeffs.push(b.clone());
                log_part.push(self.mul_(vec![b.clone(), self.mf(Func::Log, pl)]));
            }
        }
        ordered(&mut atans);
        for (pl, c) in atans.iter().zip(&cs).rev() {
            if vs.iter().any(|v| has(pl, v)) {
                poly_coeffs.push(c.clone());
                atan_part.push(self.mul_(vec![c.clone(), pl.clone()]));
            }
        }
        let candidate = self.add_(vec![
            self.div_(parts.poly_part, parts.poly_denom),
            self.add_(log_part),
            self.add_(atan_part),
        ]);
        let h = self.sub_(
            parts.f,
            &self.div_(&self.derivation(s, &candidate)?, &s.denom),
        );
        let (raw_numer, _) = self.as_numer_denom(&h);
        if !self.heurisch_polynomial_like(&raw_numer, poly_coeffs, vs) {
            return Ok(None);
        }
        // `ring.from_expr(raw_numer)` raises ValueError (re-raised as
        // PolynomialError) for a coefficient `_not_a_coeff` rejects.
        if rebuild_has_illegal(&raw_numer, vs, poly_coeffs) {
            return Err(Error::Polynomial(String::new()));
        }
        let raw_numer = match self.heurisch_ground(&raw_numer, vs, poly_coeffs)? {
            None => return Err(Error::Polynomial(String::new())),
            // Over `EX` a leaf is a nonzero coefficient only if
            // `not leaf.is_zero` (`ground_new` drops a zero coefficient),
            // so a leaf such as `beta(-5/6, -1)` (`is_zero` is True)
            // rebuilds as zero, and with it every product it divides.
            Some(true) => {
                let known: crate::hash::ExprSet =
                    poly_coeffs.iter().chain(vs.iter()).cloned().collect();
                self.rebuild_zero_leaves(&raw_numer, &known)?
            }
            Some(false) => raw_numer,
        };
        let Some(solution) = self.heurisch_linsys(&raw_numer, vs, poly_coeffs)? else {
            return Ok(None);
        };
        let r = self.mxreplace(&candidate, &solution)?;
        let zeros: Vec<(Expr, Expr)> = poly_coeffs
            .iter()
            .map(|k| (k.clone(), self.zero()))
            .collect();
        Ok(Some(self.mxreplace(&r, &zeros)?))
    }
    fn heurisch_ground(&self, e: &Expr, vs: &[Expr], coeffs: &[Expr]) -> Result<Option<bool>> {
        let known: crate::hash::ExprSet = coeffs.iter().chain(vs).cloned().collect();
        let holding = holding(self, e, &known);
        // find_non_syms: the maximal terms free of the unknowns and variables
        let mut non_syms: Vec<Expr> = vec![];
        let mut seen = crate::hash::ExprSet::default();
        let mut pending = vec![e.clone()];
        while let Some(e) = pending.pop() {
            if matches!(
                e.node(),
                Node::Number(Number::Integer(_) | Number::Rational(_))
            ) || known.contains(&e)
                || !seen.insert(e.clone())
            {
                continue;
            }
            if !holding.contains(&e) {
                non_syms.push(e);
            } else if let Node::Add(a) | Node::Mul(a) = e.node() {
                pending.extend(a.iter().cloned());
            } else if let Node::Pow(a) = e.node() {
                pending.extend(a.iter().cloned());
            }
        }
        // _rebuild_expr: sums, products and integer powers > 1 are rebuilt;
        // the other terms go to the ground domain.
        let leaves = rebuild_leaves(e, &known);
        // A leaf in the unknowns or variables (`B**_x4`, a power with a
        // symbolic exponent) goes to the ground domain too, which only
        // `EX` accepts.
        let opaque = leaves.iter().any(|l| holding.contains(l));
        if non_syms.is_empty() {
            return Ok((!opaque).then_some(false));
        }
        non_syms.sort_by_cached_key(crate::order::sort_key);
        let Ok((ground, _)) = self.construct_domain_opt(&non_syms, true, None) else {
            return Ok(Some(false));
        };
        if ground.is_ex() {
            return Ok(Some(true));
        }
        if opaque {
            return Ok(None);
        }
        if !matches!(
            ground,
            bela_polys::domain::Dom::Poly(_) | bela_polys::domain::Dom::Frac(_)
        ) {
            return Ok(Some(false));
        }
        for leaf in leaves {
            if self.domain_convert_expr(&leaf, &ground).is_err() {
                return Ok(None);
            }
        }
        Ok(Some(false))
    }
    fn rebuild_zero_leaves(&self, e: &Expr, known: &crate::hash::ExprSet) -> Result<Expr> {
        if known.contains(e) {
            return Ok(e.clone());
        }
        match e.node() {
            Node::Add(a) | Node::Mul(a) => {
                let new: Vec<Expr> = a
                    .iter()
                    .map(|x| crate::recursion::nested(|| self.rebuild_zero_leaves(x, known))?)
                    .collect::<Result<_>>()?;
                if new.iter().eq(a.iter()) {
                    return Ok(e.clone());
                }
                Ok(match e.node() {
                    Node::Add(_) => self.add_(new),
                    _ => self.mul_(new),
                })
            }
            Node::Pow([b, x])
                if matches!(x.as_number(), Some(Number::Integer(n))
                    if !n.is_negative() && !n.is_zero() && !n.is_one()) =>
            {
                let nb = crate::recursion::nested(|| self.rebuild_zero_leaves(b, known))??;
                Ok(if nb == *b {
                    e.clone()
                } else {
                    self.pow_(&nb, x)
                })
            }
            _ if matches!(e.node(), Node::Number(_)) => Ok(e.clone()),
            _ => Ok(
                if crate::assume::ask(e, crate::assume::Fact::Zero) == Some(true) {
                    self.zero()
                } else {
                    e.clone()
                },
            ),
        }
    }
    fn heurisch_polynomial_like(&self, e: &Expr, coeffs: &[Expr], vs: &[Expr]) -> bool {
        if matches!(e.node(), Node::Number(_) | Node::Special(_))
            || coeffs.contains(e)
            || vs.contains(e)
            || (coeffs.is_empty() && vs.is_empty())
        {
            return true;
        }
        let known: crate::hash::ExprSet = coeffs.iter().chain(vs).cloned().collect();
        let mut seen = crate::hash::ExprSet::default();
        let mut pending = vec![e];
        while let Some(e) = pending.pop() {
            if matches!(e.node(), Node::Number(_) | Node::Special(_))
                || known.contains(e)
                || !seen.insert(e.clone())
            {
                continue;
            }
            // Add/Mul/Pow free symbols are the union of their children's.
            // Inspect their DAG edges directly: neither repeated whole-subtree
            // free-symbol computation nor Python-compatible args sorting is
            // needed for this order-independent predicate.
            match e.node() {
                Node::Add(args) | Node::Mul(args) => pending.extend(args.iter()),
                Node::Pow(args) => pending.extend(args.iter()),
                _ => {
                    // Keep binder and custom-class free-symbol semantics.
                    if self.free_symbols(e).iter().any(|s| known.contains(s)) {
                        return false;
                    }
                }
            }
        }
        true
    }
    fn root_factors(&self, f: &Expr, z: &Expr) -> Result<Vec<Expr>> {
        let zs = std::slice::from_ref(z);
        let Some(p) = self.as_poly_opt(f, zs)? else {
            return Ok(vec![f.clone()]);
        };
        let raw = self.roots_raw_poly(&p)?;
        if raw.is_empty() {
            return Ok(vec![self.poly_as_expr(&p)]);
        }
        let mut keyed: Vec<Expr> = raw
            .iter()
            .map(|(r, n)| self.tuple_(vec![r.clone(), self.int(*n as i64)]))
            .collect();
        ordered(&mut keyed);
        let mut factors = vec![];
        let mut n_total = 0usize;
        for k in &keyed {
            let r = &k.args()[0];
            let n = crate::manual::util::int_value(&k.args()[1])
                .and_then(|i| i.to_i64())
                .unwrap_or(1) as usize;
            let lin = self
                .as_poly_opt(&self.sub_(z, r), zs)?
                .ok_or_else(|| Error::Polynomial("root_factors".into()))?;
            for _ in 0..n {
                factors.push(lin.clone());
            }
            n_total += n;
        }
        if (n_total as i64) < self.poly_degree(&p, 0).unwrap_or(0) {
            let mut g = factors[0].clone();
            for h in &factors[1..] {
                g = self.poly_mul2(&g, h)?;
            }
            factors.push(self.poly_quo(&p, &g)?);
        }
        Ok(factors.iter().map(|f| self.poly_as_expr(f)).collect())
    }
    fn roots_raw_poly(&self, p: &bela_polytools::poly::Poly) -> Result<Vec<(Expr, usize)>> {
        let raw = self.roots_raw(p, Default::default())?;
        Ok(self.roots_merge(raw))
    }
    #[allow(dead_code)]
    fn heurisch_i(&self) -> Expr {
        self.special(Special::ImaginaryUnit)
    }
}
