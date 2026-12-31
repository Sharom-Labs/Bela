//! Minimal polynomials of algebraic numbers, from
//! `sympy/polys/numberfields/minpoly.py` (SymPy 1.14, BSD-3-Clause):
//! `minimal_polynomial` with the composition algorithm
//! (`_minpoly_compose` and its helpers, `rs_compose_add` from
//! `ring_series.py` and `dup_chebyshevt` from `orthopolys.py`), and the
//! Groebner algorithm (`_minpoly_groebner`) up to its Groebner basis, for
//! which the composition algorithm stands in: both end with the same
//! irreducible factor.
//!
//! The ground domain is `QQ` or a fraction field `QQ(symbols)`.
//! `AlgebraicNumber`, `CRootOf` and algebraic-field domains aren't
//! supported.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_mp::Mpf;
use bela_polys::domain::{Coef, Dom};
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use super::poly::Poly;
use super::poly_api::{DomainSpec, Ground};
use crate::Result;
use crate::assume::{Fact, ask, commutes, is_number};
use crate::display::to_str;
use crate::error::Error;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::order::{sort_key, sympy_args};

pub mod algebraic_ops;
use algebraic_ops::MinpolyAlgebraicOpsLocalContextInternal as _;
pub mod composition;
pub mod elementary;
pub mod factor_selection;
pub mod groebner;
pub mod surds;

/// The ground domain of a minimal polynomial: `QQ` (no symbols) or
/// `FractionField(QQ, symbols)`.
#[derive(Clone, Debug, Default)]
pub struct MinpolyDomain {
    pub symbols: Vec<Expr>,
}

impl MinpolyDomain {
    fn is_qq(&self) -> bool {
        self.symbols.is_empty()
    }

    fn spec(&self) -> DomainSpec {
        if self.is_qq() {
            DomainSpec::Ground(Ground::QQ)
        } else {
            DomainSpec::Frac(Ground::QQ, self.symbols.clone())
        }
    }
}

/// The operation of `_minpoly_op_algebraic_element`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Add,
    Mul,
}

fn not_algebraic(ex: &Expr) -> Error {
    Error::Polynomial(format!(
        "NotAlgebraic: {} does not seem to be an algebraic element",
        to_str(ex)
    ))
}

fn not_impl(m: String) -> Error {
    Error::Unsupported(m)
}

pub use crate::ext::polys::is_not_algebraic_or_impl;

fn is_rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

fn fraction(e: &Expr) -> Option<(BigInt, BigInt)> {
    match e.as_number()? {
        Number::Integer(i) => Some((i.to_big(), BigInt::one())),
        Number::Rational(r) => Some((r.numer().to_big(), r.denom().to_big())),
        _ => None,
    }
}

// Upper bound on the number of distributed terms. Only positive integer
// powers of sums may expand; fractional powers must be of field generators.
fn radical_expansion_terms(e: &Expr, domain: &MinpolyDomain, nodes: &mut usize) -> Option<usize> {
    const MAX_TERMS: usize = 64;
    *nodes = nodes.checked_sub(1)?;
    let terms = match e.node() {
        Node::Symbol(_) if domain.symbols.contains(e) && commutes(e) => 1,
        Node::Add(_) => e.args().iter().try_fold(0usize, |n, a| {
            let next = n + radical_expansion_terms(a, domain, nodes)?;
            (next <= MAX_TERMS).then_some(next)
        })?,
        Node::Mul(_) => e.args().iter().try_fold(1usize, |n, a| {
            let next = n * radical_expansion_terms(a, domain, nodes)?;
            (next <= MAX_TERMS).then_some(next)
        })?,
        Node::Pow([base, exp]) => {
            let (p, q) = fraction(exp)?;
            if !p.is_positive() {
                return None;
            }
            let base_terms = radical_expansion_terms(base, domain, nodes)?;
            if matches!(base.node(), Node::Symbol(_)) {
                1
            } else if q.is_one() {
                // Reject large exponents even when the support estimate is
                // one: expanding large integer powers of coefficients is
                // itself expensive.
                let power = num_traits::ToPrimitive::to_u32(&p).filter(|&k| k <= 8)?;
                base_terms.checked_pow(power)?
            } else {
                return None;
            }
        }
        _ if is_rational(e) => 1,
        _ => return None,
    };
    (terms <= MAX_TERMS).then_some(terms)
}

fn is_atom(e: &Expr) -> bool {
    e.args().is_empty() && !matches!(e.node(), Node::Func(..) | Node::Apply(..))
}

/// `expr.is_Pow and expr.exp is S.Half`.
fn is_sqrt(e: &Expr) -> bool {
    match e.node() {
        Node::Pow([_, x]) => fraction(x).is_some_and(|(p, q)| p.is_one() && q == BigInt::from(2)),
        _ => false,
    }
}

/// `dup_chebyshevt(n, ZZ)`: coefficients from the highest degree.
fn dup_chebyshevt(n: usize) -> Vec<BigInt> {
    if n < 1 {
        return vec![BigInt::one()];
    }
    let mut m2 = vec![BigInt::one()];
    let mut m1 = vec![BigInt::one(), BigInt::zero()];
    for _ in 2..=n {
        // 2*x*m1 - m2
        let mut next: Vec<BigInt> = m1.iter().map(|c| c * 2).collect();
        next.push(BigInt::zero());
        let off = next.len() - m2.len();
        for (i, c) in m2.iter().enumerate() {
            next[off + i] -= c;
        }
        m2 = std::mem::replace(&mut m1, next);
    }
    m1
}

/// Python's `itertools.combinations_with_replacement(range(n), k)`.
fn combinations_with_replacement(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = vec![];
    if k == 0 {
        return vec![vec![]];
    }
    if n == 0 {
        return out;
    }
    let mut idx = vec![0usize; k];
    loop {
        out.push(idx.clone());
        let Some(i) = (0..k).rev().find(|&i| idx[i] != n - 1) else {
            return out;
        };
        let v = idx[i] + 1;
        for slot in &mut idx[i..] {
            *slot = v;
        }
    }
}

// -- rs_compose_add ----------------------------------------------------------------------
//
// SymPy computes the composed sum with truncated power series over QQ: the
// Newton sums of both polynomials, their binomial convolution (through
// `rs_hadamard_exp`) and `rs_exp` back to a polynomial. The result is the
// primitive polynomial whose roots are the sums of the roots, so the same
// polynomial is computed here in integers: Newton sums of the roots scaled
// to algebraic integers, the binomial convolution, and Newton's identities
// back to the coefficients.

type Series = Vec<BigRational>;

fn strip(mut p: Series) -> Series {
    while p.last().is_some_and(Zero::is_zero) {
        p.pop();
    }
    p
}

/// A polynomial over QQ (from the constant term) with its denominators
/// cleared: integer coefficients from the highest degree.
fn clear_denoms(p: &Series) -> Vec<BigInt> {
    let den = p.iter().fold(BigInt::one(), |d, c| d.lcm(c.denom()));
    p.iter()
        .rev()
        .map(|c| (c * BigRational::from_integer(den.clone())).to_integer())
        .collect()
}

/// The power sums `sum(a*alpha)**k` for `k <= n`, over the roots `alpha`
/// of `c` (integers from the highest degree, with leading coefficient `a`).
fn scaled_power_sums(c: &[BigInt], n: usize) -> Vec<BigInt> {
    let d = c.len() - 1;
    let a = &c[0];
    // the monic polynomial with roots a*alpha: f_k = c_k * a**(k - 1)
    let mut f = vec![BigInt::one()];
    let mut ak = BigInt::one();
    for ck in &c[1..] {
        f.push(ck * &ak);
        ak *= a;
    }
    let mut ps = vec![BigInt::from(d)];
    for k in 1..=n {
        let mut s = BigInt::zero();
        for i in 1..=(k - 1).min(d) {
            s += &f[i] * &ps[k - i];
        }
        if k <= d {
            s += &f[k] * BigInt::from(k);
        }
        ps.push(-s);
    }
    ps
}

/// The work of a sum of two algebraic numbers that isn't counted.
const USUAL: u64 = 2_000_000;

/// `rs_compose_add(p1, p2)`: `prod(p2(x - beta) for beta root of p1)`,
/// made primitive, for polynomials over QQ given from the constant term.
///
/// `None` once the work is used up.
fn rs_compose_add(p1: &Series, p2: &Series) -> Option<Series> {
    let (c1, c2) = (clear_denoms(p1), clear_denoms(p2));
    let (d1, d2) = (c1.len() - 1, c2.len() - 1);
    let n = d1 * d2;
    let (a, b) = (c1[0].clone(), c2[0].clone());
    let pa = scaled_power_sums(&c1, n);
    let pb = scaled_power_sums(&c2, n);
    // the power sums of delta = b*(a*alpha) + a*(b*beta) = a*b*(alpha + beta)
    let apow: Vec<BigInt> = (0..=n)
        .scan(BigInt::one(), |s, _| {
            let v = s.clone();
            *s *= &a;
            Some(v)
        })
        .collect();
    let bpow: Vec<BigInt> = (0..=n)
        .scan(BigInt::one(), |s, _| {
            let v = s.clone();
            *s *= &b;
            Some(v)
        })
        .collect();
    let mut sums = vec![BigInt::from(n)];
    // The time of `terms` products of two integers with so many bits together
    // is charged once the whole passes `USUAL`: the limits of the callers are
    // set for what is left without the usual ones.
    let mut spent = 0u64;
    let mut within = |terms: usize, bits: u64| {
        let products = (terms as u64).saturating_mul(bits.saturating_mul(bits) >> 21);
        spent = spent.saturating_add(products);
        if spent > USUAL {
            bela_par::work::charge(products as usize);
        }
        !bela_par::work::stop()
    };
    for m in 1..=n {
        if !within(m, pa[m].bits() + pb[m].bits()) {
            return None;
        }
        let mut s = BigInt::zero();
        let mut binom = BigInt::one();
        for k in 0..=m {
            s += &binom * &bpow[k] * &apow[m - k] * &pa[k] * &pb[m - k];
            binom = binom * BigInt::from(m - k) / BigInt::from(k + 1);
        }
        sums.push(s);
    }
    // Newton's identities: k*e_k = sum((-1)**(i - 1)*e_(k - i)*S_i)
    let mut e = vec![BigInt::one()];
    for k in 1..=n {
        if !within(k, sums[k].bits()) {
            return None;
        }
        let mut s = BigInt::zero();
        for i in 1..=k {
            let t = &e[k - i] * &sums[i];
            if i % 2 == 1 { s += t } else { s -= t }
        }
        e.push(s / BigInt::from(k));
    }
    // the roots alpha + beta = delta/(a*b): the coefficient of x**(n - k)
    // is (-1)**k * e_k * (a*b)**(n - k), up to the factor (a*b)**-n
    let ab = &a * &b;
    let abpow: Vec<BigInt> = (0..=n)
        .scan(BigInt::one(), |s, _| {
            let v = s.clone();
            *s *= &ab;
            Some(v)
        })
        .collect();
    let coeffs: Vec<BigInt> = e
        .iter()
        .enumerate()
        .map(|(k, ek)| {
            let c = ek * &abpow[n - k];
            if k % 2 == 1 { -c } else { c }
        })
        .collect();
    // primitive, with a positive leading coefficient
    let g = coeffs.iter().fold(BigInt::zero(), |g, c| g.gcd(c));
    let sign = if coeffs[0].is_negative() {
        -BigInt::one()
    } else {
        BigInt::one()
    };
    let primitive = |c: &BigInt| BigRational::from_integer(c / &g * &sign);
    Some(coeffs.iter().rev().map(primitive).collect())
}

// Set while the assumption system computes a minimal polynomial, so
// that the queries it makes don't start another one.
use crate::build::memo::MINPOLY_HOOK as IN_HOOK;

trait ToUsize {
    fn to_usize(&self) -> Option<usize>;
    fn to_u64(&self) -> Option<u64>;
    fn to_i64(&self) -> Option<i64>;
}

impl ToUsize for BigInt {
    fn to_usize(&self) -> Option<usize> {
        num_traits::ToPrimitive::to_usize(self)
    }
    fn to_u64(&self) -> Option<u64> {
        num_traits::ToPrimitive::to_u64(self)
    }
    fn to_i64(&self) -> Option<i64> {
        num_traits::ToPrimitive::to_i64(self)
    }
}

#[cfg(test)]
#[path = "minpoly/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MinpolyContext {
    // The operands have separate optional precomputed minimal polynomials.
    #[allow(clippy::too_many_arguments)]
    fn minpoly_op_algebraic_element(
        &self,
        add: bool,
        ex1: &Expr,
        ex2: &Expr,
        x: &Expr,
        dom: &MinpolyDomain,
        mp1: Option<Expr>,
        mp2: Option<Expr>,
    ) -> Result<Expr>;
    /// `_minpoly_groebner(ex, x, cls)`.
    fn minpoly_groebner(&self, ex: &Expr, x: &Expr) -> Result<Expr>;
    /// `minimal_polynomial(ex, x, compose, domain=domain)`: the polynomial
    /// as an expression and its variable (a new `Dummy('x')` when `x` is
    /// `None`). The domain is `QQ` or `QQ(symbols)`; by default it is
    /// made of the free symbols of `ex`.
    fn minimal_polynomial(
        &self,
        ex: &Expr,
        x: Option<&Expr>,
        compose: bool,
        domain: Option<MinpolyDomain>,
    ) -> Result<(Expr, Expr)>;
    /// `minimal_polynomial(ex, x, domain=K)` over an algebraic field `K`:
    /// the factor over `K` of the minimal polynomial over `QQ` with the
    /// root `ex`, made primitive.
    fn minimal_polynomial_in_field(
        &self,
        ex: &Expr,
        x: Option<&Expr>,
        k: &std::sync::Arc<bela_polys::anp::AlgDom>,
    ) -> Result<(Expr, Expr)>;
}

impl MinpolyContext for crate::Context {
    // -- _choose_factor ---------------------------------------------------------------------
    fn minpoly_op_algebraic_element(
        &self,
        add: bool,
        ex1: &Expr,
        ex2: &Expr,
        x: &Expr,
        dom: &MinpolyDomain,
        mp1: Option<Expr>,
        mp2: Option<Expr>,
    ) -> Result<Expr> {
        let op = if add { Op::Add } else { Op::Mul };
        self.mp_op_algebraic_element(op, ex1, ex2, x, dom, mp1, mp2)
    }
    fn minpoly_groebner(&self, ex: &Expr, x: &Expr) -> Result<Expr> {
        self.mp_groebner(ex, x)
    }
    fn minimal_polynomial(
        &self,
        ex: &Expr,
        x: Option<&Expr>,
        compose: bool,
        domain: Option<MinpolyDomain>,
    ) -> Result<(Expr, Expr)> {
        self.check(ex)?;
        let mut ex = ex.clone();
        if is_number(&ex) {
            ex = self.mp_mexpand(&ex, true);
        }
        let x = match x {
            Some(x) => x.clone(),
            None => self.dummy(Some("x"), &[], None)?,
        };
        let domain = match domain {
            Some(d) => d,
            None => {
                let mut syms: Vec<Expr> = self.free_symbols(&ex).into_iter().collect();
                syms.sort_by_key(sort_key);
                MinpolyDomain { symbols: syms }
            }
        };
        if domain.symbols.contains(&x) {
            return Err(Error::Polynomial(format!(
                "GeneratorsError: the variable {} is an element of the ground domain {}",
                to_str(&x),
                self.mp_domain_name(&domain)
            )));
        }
        if compose {
            // Substituting an algebraic element in a polynomial can leave
            // small, unexpanded powers that cancel exactly. On a bounded
            // fraction-field polynomial, prove zero by expansion before
            // constructing resultants for the summands as separate elements.
            if !domain.is_qq()
                && matches!(ex.node(), Node::Add(_))
                && radical_expansion_terms(&ex, &domain, &mut 64).is_some()
                && self.mexpand_(&ex).is_zero()
            {
                return Ok((x.clone(), x));
            }
            let result = self.mp_compose(&ex, &x, &domain)?;
            let mut result = self.mp_primitive(&result).1;
            let deg = self.mp_degree(&result, &x)?;
            let c = self.expr_coeff(&result, &self.pow_(&x, &self.int(deg)));
            if ask(&c, Fact::Negative) == Some(true) {
                result = self.expand_mul_deep(&self.neg_(&result));
            }
            return Ok((self.mp_collect(&result, &x)?, x));
        }
        if !domain.is_qq() {
            return Err(not_impl("groebner method only works for QQ".into()));
        }
        let result = self.mp_groebner(&ex, &x)?;
        Ok((self.mp_collect(&result, &x)?, x))
    }
    fn minimal_polynomial_in_field(
        &self,
        ex: &Expr,
        x: Option<&Expr>,
        k: &std::sync::Arc<bela_polys::anp::AlgDom>,
    ) -> Result<(Expr, Expr)> {
        let qq = MinpolyDomain { symbols: vec![] };
        let (p, x) = self.minimal_polynomial(ex, x, true, Some(qq.clone()))?;
        let kd = Dom::Alg(k.clone());
        let coeffs = self.nf_qq_coeffs(&p, &x)?;
        let f: Vec<Coef> = coeffs
            .into_iter()
            .map(|q| kd.convert_from(&Coef::Rat(q), &Dom::QQ).expect("rational"))
            .collect();
        let (_, factors) =
            bela_polys::factorization::dup_factor_list(&f, &kd).map_err(super::poly::poly_err)?;
        let exprs: Vec<Expr> = factors
            .iter()
            .map(|(g, _)| {
                let n = g.len();
                let terms = g
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| !a.is_zero())
                    .map(|(i, a)| {
                        self.mul_(vec![
                            super::poly::dom_coef_to_expr(self, a, &kd),
                            self.pow_(&x, &self.int((n - 1 - i) as i64)),
                        ])
                    })
                    .collect();
                self.add_(terms)
            })
            .collect();
        let i = self.minpoly_choose_factor(&exprs, &x, ex, &qq)?;
        let mut result = self.mp_primitive(&exprs[i]).1;
        let deg = self.mp_degree(&result, &x)?;
        let c = self.expr_coeff(&result, &self.pow_(&x, &self.int(deg)));
        if ask(&c, Fact::Negative) == Some(true) {
            result = self.expand_mul_deep(&self.neg_(&result));
        }
        Ok((self.mp_collect(&result, &x)?, x))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MinpolyContextInternal {
    fn mp_int(&self, n: impl Into<BigInt>) -> Expr;
    fn mp_q(&self, q: &BigRational) -> Expr;
    fn mp_powi(&self, x: &Expr, k: usize) -> Expr;
    fn mp_m2(&self, a: &Expr, b: &Expr) -> Expr;
    fn mp_a2(&self, a: &Expr, b: &Expr) -> Expr;
    /// `expr.subs({old: new})`.
    fn mp_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr>;
    /// `_mexpand(expr, recursive)`.
    fn mp_mexpand(&self, e: &Expr, recursive: bool) -> Expr;
    /// `Expr.primitive()`.
    fn mp_primitive(&self, e: &Expr) -> (Expr, Expr);
    /// `degree(f, x)` of an expression.
    fn mp_degree(&self, f: &Expr, x: &Expr) -> Result<i64>;
    /// `poly_from_expr(f, *gens)[0]`.
    fn mp_poly_auto(&self, f: &Expr, gens: &[Expr]) -> Result<Poly>;
    /// `factor_list(f)[1]` as expressions.
    fn mp_factor_list(&self, f: &Expr) -> Result<Vec<Expr>>;
    /// `Poly(r, x, domain=dom).factor_list()[1]`, as expressions.
    fn mp_factor_over(&self, r: &Expr, x: &Expr, dom: &MinpolyDomain) -> Result<Vec<Expr>>;
    /// `resultant(f, g, gens=gens)` as an expression.
    fn mp_resultant(&self, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr>;
    /// `Add(*[c*x**k for k, c in coeffs])` from coefficients given from the
    /// constant term.
    fn mp_from_series(&self, s: &Series, x: &Expr) -> Expr;
    /// The coefficients of a polynomial in `x` over QQ, from the constant
    /// term (`R(dict_from_expr(p)[0])`).
    fn mp_series_of(&self, p: &Expr) -> Result<Series>;
    /// `Poly(p).degree(x)`.
    fn mp_degree_any(&self, p: &Expr, x: &Expr) -> Result<i64>;
    /// `minimal_polynomial(ex, x)` with the default options.
    fn minimal_polynomial_x(&self, ex: &Expr, x: &Expr) -> Result<Expr>;
    fn mp_domain_name(&self, d: &MinpolyDomain) -> String;
    /// `minimal_polynomial(self).is_Symbol` for the assumption system:
    /// `Some(true)` when `e` is proved zero, `Some(false)` when not, `None`
    /// on `NotAlgebraic` or `NotImplementedError` (or a nested call).
    fn minpoly_is_zero(&self, e: &Expr) -> Option<bool>;
}

impl MinpolyContextInternal for crate::Context {
    fn mp_int(&self, n: impl Into<BigInt>) -> Expr {
        self.number(Number::Integer(Integer::from_big(n.into())))
    }
    fn mp_q(&self, q: &BigRational) -> Expr {
        self.rat(
            Integer::from_big(q.numer().clone()),
            Integer::from_big(q.denom().clone()),
        )
    }
    fn mp_powi(&self, x: &Expr, k: usize) -> Expr {
        self.pow_(x, &self.int(k as i64))
    }
    fn mp_m2(&self, a: &Expr, b: &Expr) -> Expr {
        self.mul_(vec![a.clone(), b.clone()])
    }
    fn mp_a2(&self, a: &Expr, b: &Expr) -> Expr {
        self.add_(vec![a.clone(), b.clone()])
    }
    fn mp_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        self.subs(e, old, new)
    }
    fn mp_mexpand(&self, e: &Expr, recursive: bool) -> Expr {
        let mut e = e.clone();
        loop {
            let next = self.mexpand_(&e);
            if next == e || !recursive {
                return next;
            }
            e = next;
        }
    }
    fn mp_primitive(&self, e: &Expr) -> (Expr, Expr) {
        if e.is_zero() {
            return (self.one(), self.zero());
        }
        if let Node::Add(_) = e.node() {
            let (c, r) = self.primitive(e);
            return (self.number(c), r);
        }
        let (c, r) = self.as_coeff_mul_rational(e);
        if c.is_negative() {
            (c.neg().expr(self), self.neg_(&r))
        } else {
            (c.expr(self), r)
        }
    }
    fn mp_degree(&self, f: &Expr, x: &Expr) -> Result<i64> {
        let p = self.mp_poly_auto(f, std::slice::from_ref(x))?;
        Ok(self.poly_degree(&p, 0).unwrap_or(-1))
    }
    fn mp_poly_auto(&self, f: &Expr, gens: &[Expr]) -> Result<Poly> {
        match self.poly_from_expr(f, gens)? {
            Ok(p) => Ok(p),
            Err(_) => Err(Error::Polynomial(format!(
                "PolificationFailed: can't construct a polynomial from {}",
                to_str(f)
            ))),
        }
    }
    fn mp_factor_list(&self, f: &Expr) -> Result<Vec<Expr>> {
        let (_, fs) = self.factor_list(f, &[])?;
        Ok(fs.into_iter().map(|(g, _)| g).collect())
    }
    fn mp_factor_over(&self, r: &Expr, x: &Expr, dom: &MinpolyDomain) -> Result<Vec<Expr>> {
        let p = self.poly_new(r, std::slice::from_ref(x), Some(&dom.spec()))?;
        let (_, fs) = self.poly_factor_list_pub(&p)?;
        Ok(fs.iter().map(|(g, _)| self.poly_as_expr(g)).collect())
    }
    fn mp_resultant(&self, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr> {
        let polys = match self.parallel_poly_from_expr(&[f.clone(), g.clone()], gens)? {
            Ok(p) => p,
            Err(_) => {
                return Err(Error::Polynomial(
                    "PolificationFailed: can't construct polynomials".into(),
                ));
            }
        };
        // Elimination here only determines a polynomial up to a unit, but
        // later canonicalization can expose its leading coefficient in a
        // symbolic sign-comparison error. Preserve the historical
        // descending-degree representative, not the public resultant order.
        let (f, g) = (&polys[0], &polys[1]);
        let (f, g) = if self.poly_degree(f, 0) < self.poly_degree(g, 0) {
            (g, f)
        } else {
            (f, g)
        };
        Ok(match self.poly_resultant(f, g)? {
            Ok(p) => self.poly_as_expr(&p),
            Err(e) => e,
        })
    }
    fn mp_from_series(&self, s: &Series, x: &Expr) -> Expr {
        let terms = s
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(k, c)| self.mp_m2(&self.mp_q(c), &self.mp_powi(x, k)))
            .collect();
        self.add_(terms)
    }
    fn mp_series_of(&self, p: &Expr) -> Result<Series> {
        let poly = self.mp_poly_auto(p, &[])?;
        if poly.gens.len() != 1 {
            return Err(not_impl(format!(
                "minimal_polynomial: {} is not univariate",
                to_str(p)
            )));
        }
        let mut out: Series = vec![];
        for (m, c) in self.poly_terms(&poly) {
            let q = match fraction(&c) {
                Some((n, d)) => BigRational::new(n, d),
                None => {
                    return Err(not_impl(format!(
                        "minimal_polynomial: coefficient {} is not rational",
                        to_str(&c)
                    )));
                }
            };
            let k = m[0];
            if out.len() <= k {
                out.resize(k + 1, BigRational::zero());
            }
            out[k] = q;
        }
        Ok(strip(out))
    }
    fn mp_degree_any(&self, p: &Expr, x: &Expr) -> Result<i64> {
        let poly = self.mp_poly_auto(p, &[])?;
        let i = poly.gens.iter().position(|g| g == x).ok_or_else(|| {
            Error::Polynomial(format!("{} doesn't contain {}", to_str(p), to_str(x)))
        })?;
        Ok(self.poly_degree(&poly, i).unwrap_or(-1))
    }
    fn minimal_polynomial_x(&self, ex: &Expr, x: &Expr) -> Result<Expr> {
        self.minimal_polynomial(ex, Some(x), true, None)
            .map(|r| r.0)
    }
    fn mp_domain_name(&self, d: &MinpolyDomain) -> String {
        if d.is_qq() {
            return "QQ".into();
        }
        let s: Vec<String> = d.symbols.iter().map(to_str).collect();
        format!("QQ({})", s.join(", "))
    }
    fn minpoly_is_zero(&self, e: &Expr) -> Option<bool> {
        if IN_HOOK.get() {
            return None;
        }
        IN_HOOK.set(true);
        let r = {
            let _scope = crate::unwind::OnDrop(|| IN_HOOK.set(false));
            self.minimal_polynomial(e, None, true, None)
        };
        match r {
            Ok((p, _)) => Some(matches!(p.node(), Node::Symbol(_))),
            Err(_) => None,
        }
    }
}
