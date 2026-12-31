//! Integration of rational functions (`sympy/integrals/rationaltools.py`):
//! `ratint` with the Horowitz-Ostrogradsky algorithm (`ratint_ratpart`),
//! the Lazard-Rioboo-Trager algorithm (`ratint_logpart`), and the
//! conversion of complex logarithms to real functions (`log_to_real`,
//! `log_to_atan`).
//!
//! A sum over the roots of an irreducible factor of degree three or more
//! is left as a `RootSum`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::IsolateApiContext as _;
use bela_polytools::prelude::PartfracContext as _;
use bela_polytools::prelude::PolyApiArithmeticContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyApiResultantsContext as _;
use bela_polytools::prelude::PolyApiTransformsContext as _;
use bela_polytools::prelude::PolyConversionContext as _;
use bela_polytools::prelude::PolyDomainsContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
use bela_polytools::prelude::RootsDictContext as _;
use bela_polytools::prelude::RootsumContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use bela_polys::sqfreetools as sq;
use num_bigint::BigInt;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::traverse::post_order;
use bela_polytools::poly::Poly;
use bela_polytools::poly::coef_to_expr;

/// The `(h, q)` pairs of `ratint_logpart`: polynomials in `x` (with `t` in
/// the coefficients) and in `t`.
pub type LogPart = Vec<(Poly, Poly)>;

pub(crate) struct RealRoots {
    roots: Vec<(Expr, usize)>,
    certified: bool,
}

/// The `symbol` and `real` flags of `ratint`.
#[derive(Clone, Debug, Default)]
pub struct RatintFlags {
    /// The variable of the `RootSum`s: a symbol (its `as_dummy()`) or a
    /// name for a new Dummy; `t` by default.
    pub symbol: Option<std::result::Result<Expr, String>>,
    /// Whether the coefficients are real; `None` decides it from the atoms.
    pub real: Option<bool>,
    /// Where the coefficients are taken from, see [`Coefficients`].
    pub(crate) coefficients: Coefficients,
}

/// The domain of coefficients with parameters.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Coefficients {
    /// Expressions, as SymPy has them. Their quotients don't always cancel,
    /// and they can grow without bound.
    #[default]
    Expressions,
    /// Rational functions of the parameters.
    Field,
    /// Whatever the coefficients have in common, for Floats.
    Inferred,
}

fn not_impl(m: &str) -> Error {
    Error::NotImplemented(m.into())
}

/// `e.atoms()`: the leaves of `e`.
fn leaves(e: &Expr) -> Vec<Expr> {
    post_order(std::slice::from_ref(e))
        .into_iter()
        .filter(|n| n.args().is_empty())
        .collect()
}

#[cfg(test)]
#[path = "rationaltools/completeness_tests.rs"]
mod completeness_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RationaltoolsContext {
    /// `ratint(f, x, **flags)`, with `f` an expression or a `(p, q)` pair.
    fn ratint(&self, f: &Expr, x: &Expr, flags: &RatintFlags) -> Result<Expr>;
    /// `ratint((p, q), x, **flags)` (`orig` is `f` itself when given as an
    /// expression).
    fn ratint_pq(
        &self,
        p: &Expr,
        q: &Expr,
        orig: Option<&Expr>,
        x: &Expr,
        flags: &RatintFlags,
    ) -> Result<Expr>;
    /// `ratint_ratpart(f, g, x)`: `(A, B)` with `f/g = A' + B` and `B`
    /// with a square-free denominator.
    fn ratint_ratpart(&self, f: &Poly, g: &Poly, x: &Expr) -> Result<(Expr, Expr)>;
    /// `ratint_logpart(f, g, x, t)`: the `(s_i, q_i)` with
    /// `f/g = d/dx sum_i sum_{a | q_i(a) = 0} a*log(s_i(a, x))`.
    fn ratint_logpart(&self, f: &Poly, g: &Poly, x: &Expr, t: Option<&Expr>) -> Result<LogPart>;
    /// `log_to_atan(f, g)`: a sum of arctangents `h` with
    /// `h' = d/dx I*log((f + I*g)/(f - I*g))`.
    fn log_to_atan(&self, f: &Poly, g: &Poly) -> Result<Expr>;
    /// `log_to_real(h, q, x, t)`: a real function whose derivative is
    /// `sum_{a | q(a) = 0} a*log(h(a, x))`, or `None`.
    fn log_to_real(&self, h: &Poly, q: &Poly, x: &Expr, t: &Expr) -> Result<Option<Expr>>;
}

/// The work an antiderivative of a rational function may take in one domain of
/// coefficients.
const RATIONAL_WORK: u64 = 4_000_000;

/// The work the real form of a logarithmic part may take. That for the
/// roots of a cubic, in `test_scaling_cubic_certification.py`, takes 921,000.
const REAL_FORM_WORK: u64 = 1_000_000;

/// The part of it for the logarithm of one pair of conjugate roots.
const AT_A_ROOT_WORK: u64 = 100_000;

impl RationaltoolsContext for crate::Context {
    fn ratint(&self, f: &Expr, x: &Expr, flags: &RatintFlags) -> Result<Expr> {
        // The logarithmic part tests resultants for zero, which rounding
        // errors make impossible: whole logarithms were lost with Floats.
        if let Some(decimals) = crate::decimals::exact(self, f, x) {
            let (answer, used) = bela_par::work::limited(crate::decimals::WORK, || {
                self.ratint(&decimals.exact, x, flags)
            });
            if let Ok(answer) = answer
                && used.is_some()
                && let Some(answer) = decimals.rounded(self, &answer)
            {
                return Ok(decimals.whole(self, answer));
            }
            let _ = crate::build::take_pending_error();
        }
        let (p, q) = self.as_numer_denom(f);
        let within = |method: &dyn Fn() -> Result<Expr>| {
            crate::rule_based::within(RATIONAL_WORK, method)
                .unwrap_or_else(|| Err(not_impl("ratint: work limit reached")))
        };
        let error = match within(&|| self.ratint_pq(&p, &q, Some(f), x, flags)) {
            Err(Error::Polynomial(m)) if bela_polytools::poly::is_polynomial_error(&m) => {
                let split = within(&|| match self.ratint_split_constants(&p, &q, x, flags)? {
                    Some(r) => Ok(r),
                    None => Err(Error::Polynomial(m.clone())),
                });
                match split {
                    Err(e) => e,
                    r => return r,
                }
            }
            Err(e @ Error::NotImplemented(_)) => e,
            r => return r,
        };
        // Exact arithmetic with the parameters, whose quotients cancel.
        let field = RatintFlags {
            coefficients: Coefficients::Field,
            ..flags.clone()
        };
        within(&|| self.ratint_pq(&p, &q, Some(f), x, &field)).map_err(|_| error)
    }
    fn ratint_pq(
        &self,
        p: &Expr,
        q: &Expr,
        orig: Option<&Expr>,
        x: &Expr,
        flags: &RatintFlags,
    ) -> Result<Expr> {
        let gens = std::slice::from_ref(x);
        let inexact = post_order(&[p.clone(), q.clone()])
            .iter()
            .any(|e| matches!(e.node(), Node::Number(crate::number::Number::Float(_))));
        let coefficients = if inexact {
            Coefficients::Inferred
        } else {
            flags.coefficients
        };
        let (pp, qp) = (
            self.ratint_poly(p, gens, true, coefficients)?,
            self.ratint_poly(q, gens, true, coefficients)?,
        );
        if (!pp.dom.is_exact() || !qp.dom.is_exact()) && !pp.dom.is_ex() && !qp.dom.is_ex() {
            let denominator = self.poly_terms(&qp);
            if let [(degree, coefficient)] = denominator.as_slice() {
                // A monomial denominator gives a Laurent polynomial. Its
                // coefficients need no content extraction, factorization or
                // residue solve: those steps can round a coefficient and its
                // reciprocal independently in an inexact parameter domain.
                let mut terms = vec![];
                for (power, numerator) in self.poly_terms(&pp) {
                    let exponent = BigInt::from(power[0]) - BigInt::from(degree[0]);
                    let primitive = if exponent == BigInt::from(-1) {
                        self.func_(Func::Log, vec![x.clone()])
                    } else {
                        let degree = self.integer(exponent + 1);
                        self.div_(&self.pow_(x, &degree), &degree)
                    };
                    terms.push(self.mul_(vec![self.div_(&numerator, coefficient), primitive]));
                }
                return Ok(self.add_(terms));
            }
        }
        let (coeff, pp, qp) = self.poly_cancel_pair(&pp, &qp)?;
        let (polyq, pr) = self.poly_div(&pp, &qp)?;
        let mut result = self.poly_as_expr(&self.poly_integrate(&polyq, 0, 1)?);
        if self.poly_is_zero(&pr) {
            return Ok(self.mul_(vec![coeff, result]));
        }
        let (g, h) = self.ratint_ratpart(&pr, &qp, x)?;
        let (hp, hq) = self.as_numer_denom(&h);
        let (big_p, big_q) = (self.rat_poly_x(&hp, x)?, self.rat_poly_x(&hq, x)?);
        let (qq, r) = self.poly_div(&big_p, &big_q)?;
        let qi = self.poly_as_expr(&self.poly_integrate(&qq, 0, 1)?);
        result = self.add_(vec![result, self.add_(vec![g, qi])]);
        if !self.poly_is_zero(&r) {
            let t = match &flags.symbol {
                None => self.dummy(Some("t"), &[], None)?,
                Some(Err(name)) => self.dummy(Some(name), &[], None)?,
                Some(Ok(s)) => self.as_dummy_symbol(s)?,
            };
            let l = self.log_part_over(flags.coefficients, &r, &big_q, x, Some(&t))?;
            let real = match flags.real {
                Some(r) => r,
                None => {
                    let atoms: Vec<Expr> = match orig {
                        Some(f) => leaves(f),
                        None => {
                            let mut a = leaves(p);
                            a.extend(leaves(q));
                            a
                        }
                    };
                    atoms
                        .iter()
                        .filter(|a| *a != x)
                        .all(|a| facts(a).extended_real() == Some(true))
                }
            };
            let mut eps = vec![];
            for (h, q) in &l {
                let (_, h) = self.poly_primitive(h)?;
                eps.push(self.log_part(&h, q, x, &t, real)?);
            }
            result = self.add_(vec![result, self.add_(eps)]);
        }
        Ok(self.mul_(vec![coeff, result]))
    }
    fn ratint_ratpart(&self, f: &Poly, g: &Poly, x: &Expr) -> Result<(Expr, Expr)> {
        let f = self.poly_in(f, x)?;
        let g = self.poly_in(g, x)?;
        let (u, v, _) = self.poly_cofactors(&g, &self.poly_diff(&g, 0, 1)?)?;
        let n = self.poly_deg(&u).max(0) as usize;
        let m = self.poly_deg(&v).max(0) as usize;
        let mut a_coeffs = vec![];
        for i in 0..n {
            a_coeffs.push(self.dummy(Some(&format!("a{}", n - i)), &[], None)?);
        }
        let mut b_coeffs = vec![];
        for i in 0..m {
            b_coeffs.push(self.dummy(Some(&format!("b{}", m - i)), &[], None)?);
        }
        let c_coeffs: Vec<Expr> = a_coeffs.iter().chain(&b_coeffs).cloned().collect();
        // `Poly(coeffs, x)`: the coefficients highest degree first.
        let from_coeffs = |cs: &[Expr]| -> Expr {
            let k = cs.len();
            self.add_(
                cs.iter()
                    .enumerate()
                    .map(|(i, c)| {
                        self.mul_(vec![c.clone(), self.pow_(x, &self.int((k - 1 - i) as i64))])
                    })
                    .collect(),
            )
        };
        let a_expr = from_coeffs(&a_coeffs);
        let b_expr = from_coeffs(&b_coeffs);
        let ap = self.rat_poly_x(&a_expr, x)?;
        let bp = self.rat_poly_x(&b_expr, x)?;
        // H = f - A.diff()*v + A*(u.diff()*v).quo(u) - B*u
        let t1 = self.poly_mul2(&self.poly_diff(&ap, 0, 1)?, &v)?;
        let w = self.poly_quo(&self.poly_mul2(&self.poly_diff(&u, 0, 1)?, &v)?, &u)?;
        let t2 = self.poly_mul2(&ap, &w)?;
        let t3 = self.poly_mul2(&bp, &u)?;
        let h = self.poly_sub(&self.poly_add(&self.poly_sub(&f, &t1)?, &t2)?, &t3)?;
        let eqs: Vec<Expr> = self
            .poly_terms(&h)
            .into_iter()
            .map(|(_, c)| c)
            .filter(|c| !c.is_zero())
            .collect();
        let sol = if c_coeffs.is_empty() {
            ExprMap::default()
        } else {
            // Horowitz-Ostrogradsky calls solve(H.coeffs(), C_coeffs),
            // including its Float rationalization and nfloat restoration.
            // Solving directly over the coefficient field skips those steps.
            match self.solve(
                eqs,
                false,
                c_coeffs,
                true,
                bela_solvers::solve::SolveFlags::default(),
            )? {
                bela_solvers::solve::SolveOutput::Dict(solution) => solution.into_iter().collect(),
                _ => return Err(not_impl("ratint coefficient system has no unique solution")),
            }
        };
        let a_val = self.xreplace_one(&a_expr, &sol);
        let b_val = self.xreplace_one(&b_expr, &sol);
        let gens = std::slice::from_ref(x);
        let rat = self.cancel(&self.div_(&a_val, &self.poly_as_expr(&u)), gens)?;
        let log = self.cancel(&self.div_(&b_val, &self.poly_as_expr(&v)), gens)?;
        Ok((rat, log))
    }
    fn ratint_logpart(&self, f: &Poly, g: &Poly, x: &Expr, t: Option<&Expr>) -> Result<LogPart> {
        self.log_part_over(Coefficients::Expressions, f, g, x, t)
    }
    fn log_to_atan(&self, f: &Poly, g: &Poly) -> Result<Expr> {
        let (f, g) = if self.poly_deg(f) < self.poly_deg(g) {
            (self.poly_neg(g), f.clone())
        } else {
            (f.clone(), g.clone())
        };
        let f = self.poly_to_field(&f)?;
        let g = self.poly_to_field(&g)?;
        let (p, q) = self.poly_div(&f, &g)?;
        let two = self.int(2);
        if self.poly_is_zero(&q) {
            return Ok(self.mul_(vec![
                two,
                self.func_(Func::Atan, vec![self.poly_as_expr(&p)]),
            ]));
        }
        let (s, t, h) = self.poly_gcdex(&g, &self.poly_neg(&f))?;
        let u = self.poly_quo(
            &self.poly_add(&self.poly_mul2(&f, &s)?, &self.poly_mul2(&g, &t)?)?,
            &h,
        )?;
        let a = self.mul_(vec![
            two,
            self.func_(Func::Atan, vec![self.poly_as_expr(&u)]),
        ]);
        Ok(self.add_(vec![a, self.log_to_atan(&s, &t)?]))
    }
    fn log_to_real(&self, h: &Poly, q: &Poly, x: &Expr, t: &Expr) -> Result<Option<Expr>> {
        let u = self.dummy(Some("u"), &[], None)?;
        let v = self.dummy(Some("v"), &[], None)?;
        let i = self.special(Special::ImaginaryUnit);
        let uv = self.add_(vec![u.clone(), self.mul_(vec![i.clone(), v.clone()])]);
        let tm: ExprMap<Expr> = [(t.clone(), uv)].into_iter().collect();
        let hh = self.expand_(&self.xreplace_one(&self.poly_as_expr(h), &tm));
        let qq = self.expand_(&self.xreplace_one(&self.poly_as_expr(q), &tm));
        let parts = |e: &Expr| -> Result<(Expr, Expr)> {
            let m = match self.collect(e, std::slice::from_ref(&i), false, Some(false))? {
                Ok(e) => vec![(self.one(), e)],
                Err(m) => m,
            };
            let get = |k: &Expr| {
                m.iter()
                    .find(|(kk, _)| kk == k)
                    .map_or_else(|| self.zero(), |(_, v)| v.clone())
            };
            Ok((get(&self.one()), get(&i)))
        };
        let (a, b) = parts(&hh)?;
        let (c, mut d) = parts(&qq)?;
        let original_d = d.clone();
        let vs = std::slice::from_ref(&v);
        let us = std::slice::from_ref(&u);
        let res = self.expr_resultant(&c, &d, &v)?;
        let rp = self.poly_new(&res, us, None)?;
        let Some(r_u) = self.get_real_roots(&rp)? else {
            return Ok(None);
        };
        let components = [u.clone(), v.clone(), a.clone(), b.clone()];
        let mut uncertified = !r_u.certified;
        let mut exact_complex_roots = 0;
        let mut candidate_pairs = vec![];
        for (r_u, _) in r_u.roots {
            let um: ExprMap<Expr> = [(u.clone(), r_u.clone())].into_iter().collect();
            let mut cp = self.poly_new(&self.xreplace_one(&c, &um), vs, None)?;
            if self.poly_is_zero(&cp) {
                cp = self.poly_new(&self.xreplace_one(&d, &um), vs, None)?;
                d = self.zero();
            }
            let Some(r_v) = self.get_real_roots(&cp)? else {
                return Ok(None);
            };
            uncertified |= !r_v.certified;
            let mut paired: Vec<Expr> = vec![];
            for (r_v, _) in r_v.roots {
                let neg = self.neg_(&r_v);
                if paired.contains(&r_v) || paired.contains(&neg) {
                    continue;
                }
                if facts(&r_v).negative() == Some(true) || self.could_extract_minus_sign(&r_v) {
                    paired.push(neg);
                } else if facts(&r_v).zero() != Some(true) {
                    paired.push(r_v);
                }
            }
            for r_v in paired {
                let m: ExprMap<Expr> = [(u.clone(), r_u.clone()), (v.clone(), r_v.clone())]
                    .into_iter()
                    .collect();
                let dd = self.xreplace_one(&d, &m);
                if !self.evalf_chop_is_zero(&dd)? {
                    continue;
                }
                if self.xreplace_one(&original_d, &m).is_zero() {
                    // C vanishes by construction, and exact D=0 proves both
                    // conjugate points are roots. A chopped approximation is
                    // not a completeness certificate.
                    exact_complex_roots += 2;
                }
                candidate_pairs.push((r_u.clone(), r_v));
            }
        }
        let Some(r_q) = self.get_real_roots(q)? else {
            return Ok(None);
        };
        uncertified |= !r_q.certified;
        if uncertified {
            let distinct_degree = self.poly_deg(&self.poly_sqf_part(q)?);
            if exact_complex_roots + r_q.roots.len() as i64 != distinct_degree {
                return self.log_to_real_complete(h, q, x, t, &components);
            }
        }
        // Certification can discard the entire filtered construction. In
        // particular, a chopped numerical zero may only be an apparent
        // conjugate pair. Do not expand its enormous radical coefficients
        // into x-polynomials until we know this construction will be used.
        let mut result = vec![];
        for (r_u, r_v) in candidate_pairs {
            let m: ExprMap<Expr> = [(u.clone(), r_u.clone()), (v.clone(), r_v.clone())]
                .into_iter()
                .collect();
            let (pair, used) = bela_par::work::limited(AT_A_ROOT_WORK, || -> Result<_> {
                Ok((
                    self.rat_poly_x(&self.xreplace_one(&a, &m), x)?,
                    self.rat_poly_x(&self.xreplace_one(&b, &m), x)?,
                ))
            });
            if used.is_none() {
                // The rest would take far longer still.
                bela_par::work::charge(REAL_FORM_WORK as usize);
                return Ok(None);
            }
            let (ap, bp) = pair?;
            let ab = self.poly_add(&self.poly_pow(&ap, 2), &self.poly_pow(&bp, 2))?;
            let ab = self.poly_as_expr(&ab);
            result.push(self.mul_(vec![r_u, self.func_(Func::Log, vec![ab])]));
            result.push(self.mul_(vec![r_v, self.log_to_atan(&ap, &bp)?]));
        }
        let he = self.poly_as_expr(h);
        for (r, _) in r_q.roots {
            let hr = self.subs_(&he, t, &r)?;
            result.push(self.mul_(vec![r, self.func_(Func::Log, vec![hr])]));
        }
        Ok(Some(self.add_(result)))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RationaltoolsContextInternal {
    fn rat_poly_x(&self, e: &Expr, x: &Expr) -> Result<Poly>;
    /// `Poly(f, x)` of a poly: itself when it is already in `x` alone.
    fn poly_in(&self, f: &Poly, x: &Expr) -> Result<Poly>;
    fn poly_deg(&self, p: &Poly) -> i64;
    /// Use coefficient rings/fields for rational parameters, rather than
    /// forcing them through EX. Opaque coefficient generators keep the
    /// established EX path: treating e.g. asec(1/2) as an indeterminate can
    /// turn its exact logarithmic residue into a rounded numeric constant.
    fn ratint_poly(
        &self,
        e: &Expr,
        gens: &[Expr],
        field: bool,
        coefficients: Coefficients,
    ) -> Result<Poly>;
    /// `ratint_logpart` with the resultant over `coefficients`.
    fn log_part_over(
        &self,
        coefficients: Coefficients,
        f: &Poly,
        g: &Poly,
        x: &Expr,
        t: Option<&Expr>,
    ) -> Result<LogPart>;
    /// bela correction (not in SymPy 1.14): `ratint` of `p/q` with `q`
    /// rational over QQ and `p` a combination `sum_j c_j*p_j(x)` of
    /// rational polynomials with distinct non-rational constants `c_j`, as
    /// `sum_j c_j*ratint(p_j/q)`, or None when `p/q` is not of that form.
    /// SymPy's Lazard-Rioboo-Trager step works in the `EX` domain there,
    /// whose subresultant divisions do not cancel exactly
    /// (`(3 - 2*sqrt(3) + (sqrt(3) - 3)*x**4)/(x**8 - x**4 + 1)`, Rubi
    /// 1.2.3.3 #33: the resultant comes out as `1/(...)` and `Poly` raises
    /// `PolynomialError`); each `p_j/q` stays in QQ.
    fn ratint_split_constants(
        &self,
        p: &Expr,
        q: &Expr,
        x: &Expr,
        flags: &RatintFlags,
    ) -> Result<Option<Expr>>;
    /// `symbol.as_dummy()`: a Dummy with the name and assumptions of `s`.
    fn as_dummy_symbol(&self, s: &Expr) -> Result<Expr>;
    /// The sum of `t*log(h)` over the roots `t` of `q`, in real functions if
    /// `real` and if that form isn't too large.
    fn log_part(&self, h: &Poly, q: &Poly, x: &Expr, t: &Expr, real: bool) -> Result<Expr>;
    /// `RootSum(q, Lambda(t, t*log(h)), quadratic=True)`.
    fn ratint_rootsum(&self, q: &Poly, h: &Poly, t: &Expr) -> Result<Expr>;
    /// `_include_sign(c, sqf)`: a negative real content goes into the first
    /// factor.
    fn include_sign(&self, c: &Expr, sqf: &mut [(Poly, usize)]) -> Result<()>;
    /// `_get_real_roots(f, x)`: the real roots, or `None` when they aren't
    /// all found.
    fn get_real_roots(&self, f: &Poly) -> Result<Option<RealRoots>>;
    /// PR #28189's complete-root construction. Keep the certified 1.14
    /// path above for its existing forms; never trust its DomainError fallback.
    fn log_to_real_complete(
        &self,
        h: &Poly,
        q: &Poly,
        x: &Expr,
        t: &Expr,
        components: &[Expr; 4],
    ) -> Result<Option<Expr>>;
    /// `D.evalf(chop=True) != 0` negated: whether `e` is zero numerically.
    fn evalf_chop_is_zero(&self, e: &Expr) -> Result<bool>;
    /// `resultant(f, g, v)` of expressions, as an expression.
    fn expr_resultant(&self, f: &Expr, g: &Expr, v: &Expr) -> Result<Expr>;
}

impl RationaltoolsContextInternal for crate::Context {
    fn rat_poly_x(&self, e: &Expr, x: &Expr) -> Result<Poly> {
        self.poly_new(e, std::slice::from_ref(x), None)
    }
    fn poly_in(&self, f: &Poly, x: &Expr) -> Result<Poly> {
        if f.gens.len() == 1 && f.gens[0] == *x {
            return Ok(f.clone());
        }
        self.rat_poly_x(&self.poly_as_expr(f), x)
    }
    fn poly_deg(&self, p: &Poly) -> i64 {
        self.poly_degree(p, 0).unwrap_or(-1)
    }
    fn log_part_over(
        &self,
        coefficients: Coefficients,
        f: &Poly,
        g: &Poly,
        x: &Expr,
        t: Option<&Expr>,
    ) -> Result<LogPart> {
        let f = self.poly_in(f, x)?;
        let g = self.poly_in(g, x)?;
        let t = crate::given_or_dummy(self, t, "t")?;
        let tx = self.rat_poly_x(&t, x)?;
        let a = g.clone();
        let b = self.poly_sub(&f, &self.poly_mul2(&self.poly_diff(&g, 0, 1)?, &tx)?)?;
        let (a, b) = self.poly_unify(&a, &b)?;
        let res = match self.poly_resultant(&a, &b)? {
            Ok(p) => self.poly_as_expr(&p),
            Err(e) => e,
        };
        let prs = self.poly_subresultants(&a, &b)?;
        let ts = std::slice::from_ref(&t);
        let coefficients = if !f.dom.is_exact() || !g.dom.is_exact() {
            Coefficients::Inferred
        } else {
            coefficients
        };
        let res = self.ratint_poly(&res, ts, false, coefficients)?;
        let mut r_map: Vec<(i64, Poly)> = vec![];
        for r in prs {
            let d = self.poly_deg(&r);
            r_map.retain(|(k, _)| *k != d);
            r_map.push((d, r));
        }
        let (c, mut res_sqf) = self.poly_sqf_list(&res)?;
        self.include_sign(&c, &mut res_sqf)?;
        let mut out = vec![];
        for (q, i) in res_sqf {
            let (_, q) = self.poly_primitive(&q)?;
            if self.poly_deg(&g) == i as i64 {
                out.push((g.clone(), q));
                continue;
            }
            let mut h = r_map
                .iter()
                .find(|(k, _)| *k == i as i64)
                .map(|(_, r)| r.clone())
                .ok_or_else(|| not_impl("ratint_logpart: no subresultant of that degree"))?;
            let h_lc = self.poly_new_opt(&self.poly_lc(&h), ts, None, true)?;
            let (c, fs) = sq::dmp_sqf_list(&h_lc.rep, 0, &h_lc.dom, true)
                .map_err(bela_polytools::poly::poly_err)?;
            let c = coef_to_expr(self, &c);
            let mut h_lc_sqf: Vec<(Poly, usize)> = fs
                .into_iter()
                .map(|(g, k)| (self.poly_per(&h_lc, g), k))
                .collect();
            self.include_sign(&c, &mut h_lc_sqf)?;
            for (a, j) in &h_lc_sqf {
                let gg = self.poly_gcd2(a, &q)?;
                let d = self.pow_(&self.poly_as_expr(&gg), &self.int(*j as i64));
                h = self.poly_quo(&h, &self.rat_poly_x(&d, x)?)?;
            }
            let inv = self.poly_invert(&h_lc, &q)?;
            let terms = self.poly_terms(&h);
            let mut new_terms = vec![];
            for (k, (m, coeff)) in terms.into_iter().enumerate() {
                if k == 0 {
                    new_terms.push((m, self.one()));
                    continue;
                }
                let cp = self.poly_new(&coeff, &inv.gens, None)?;
                let tt = self.poly_rem(&self.poly_mul2(&inv, &cp)?, &q)?;
                new_terms.push((m, self.poly_as_expr(&tt)));
            }
            // `Poly(dict(zip(h.monoms(), coeffs)), x)`: the domain is
            // constructed from the coefficients as they are (unexpanded).
            let (monoms, coeffs): (Vec<_>, Vec<_>) = new_terms.into_iter().unzip();
            let (dom, coeffs) = self.construct_domain(&coeffs)?;
            let terms: Vec<(Vec<usize>, bela_polys::domain::Coef)> =
                monoms.into_iter().map(|m| vec![m[0]]).zip(coeffs).collect();
            let rep = bela_polys::densebasic::dmp_from_dict(&terms, 0, &dom);
            out.push((
                Poly {
                    rep,
                    gens: vec![x.clone()],
                    dom,
                },
                q,
            ));
        }
        Ok(out)
    }
    fn ratint_poly(
        &self,
        e: &Expr,
        gens: &[Expr],
        field: bool,
        coefficients: Coefficients,
    ) -> Result<Poly> {
        // Exact coefficient-field normal forms are a separate 1.15 retarget.
        // Infer jointly for inexact numerator/denominator pairs, so their
        // otherwise exact symbol parameters can share the same domain.
        let composite = (coefficients == Coefficients::Expressions).then_some(false);
        let p = match self.poly_from_expr_full(e, gens, field, composite)? {
            Ok(p) => p,
            Err(_) => return Err(Error::Polynomial("GeneratorsNeeded".into())),
        };
        if let bela_polys::domain::Dom::Poly(r) | bela_polys::domain::Dom::Frac(r) = &p.dom {
            let constants: Vec<Expr> = r
                .symbols
                .iter()
                .map(bela_polytools::poly::gen_expr)
                .filter(|g| !matches!(g.node(), Node::Symbol(_)))
                .collect();
            // One `log(5)` is as good as a symbol. A root or two constants may
            // satisfy an equation that the field doesn't know.
            let independent = coefficients == Coefficients::Field
                && constants.len() == 1
                && facts(&constants[0]).algebraic() != Some(true)
                && !matches!(constants[0].node(), Node::Pow([_, k]) if k.as_number().is_some());
            if !constants.is_empty() && !independent {
                return match self.poly_from_expr_full(e, gens, field, Some(false))? {
                    Ok(p) => Ok(p),
                    Err(_) => Err(Error::Polynomial("GeneratorsNeeded".into())),
                };
            }
        }
        Ok(p)
    }
    fn ratint_split_constants(
        &self,
        p: &Expr,
        q: &Expr,
        x: &Expr,
        flags: &RatintFlags,
    ) -> Result<Option<Expr>> {
        let rational_poly = |e: &Expr| {
            self.free_symbols(e).iter().all(|s| s == x)
                && post_order(std::slice::from_ref(e))
                    .iter()
                    .all(|n| match n.node() {
                        Node::Number(k) => !matches!(k, crate::number::Number::Float(_)),
                        Node::Symbol(_) | Node::Add(_) | Node::Mul(_) => true,
                        Node::Pow([_, k]) => {
                            matches!(k.as_number(), Some(crate::number::Number::Integer(_)))
                        }
                        _ => false,
                    })
        };
        if !rational_poly(q) {
            return Ok(None);
        }
        let mut groups: Vec<(Expr, Vec<Expr>)> = vec![];
        for term in self.make_add_args(&self.expand(p)?) {
            let mut constant = vec![];
            let mut part = vec![];
            for factor in self.make_mul_args(&term) {
                if super::has(&factor, x) || matches!(factor.node(), Node::Number(_)) {
                    part.push(factor);
                } else {
                    constant.push(factor);
                }
            }
            let constant = self.mul_(constant);
            let part = self.mul_(part);
            match groups.iter_mut().find(|(c, _)| *c == constant) {
                Some((_, parts)) => parts.push(part),
                None => groups.push((constant, vec![part])),
            }
        }
        if groups.len() < 2 && groups.first().is_none_or(|(c, _)| c.is_one()) {
            return Ok(None);
        }
        let mut out = vec![];
        for (constant, parts) in groups {
            let pj = self.add_(parts);
            if !rational_poly(&pj) {
                return Ok(None);
            }
            let r = self.ratint_pq(&pj, q, None, x, flags)?;
            out.push(self.mul_(vec![constant, r]));
        }
        Ok(Some(self.add_(out)))
    }
    fn as_dummy_symbol(&self, s: &Expr) -> Result<Expr> {
        match s.node() {
            Node::Symbol(sym) => self.dummy(Some(sym.name()), sym.given(), None),
            _ => Err(Error::InvalidArgument(format!("{s} is not a symbol"))),
        }
    }
    fn log_part(&self, h: &Poly, q: &Poly, x: &Expr, t: &Expr, real: bool) -> Result<Expr> {
        if !real {
            return self.ratint_rootsum(q, h, t);
        }
        // Residues in nested radicals can make the real form so large that
        // it is never done.
        let (form, used) = bela_par::work::limited(REAL_FORM_WORK, || self.log_to_real(h, q, x, t));
        if used.is_some() {
            return match form? {
                Some(form) => Ok(form),
                None => self.ratint_rootsum(q, h, t),
            };
        }
        let _ = crate::build::take_pending_error();
        // The roots of each factor alone may have a short form.
        let (_, factors) = self.poly_factor_list_pub(q)?;
        if factors.len() < 2 {
            return self.ratint_rootsum(q, h, t);
        }
        let mut parts = vec![];
        for (factor, _) in &factors {
            let mut terms = vec![];
            for (m, c) in self.poly_terms(h) {
                let c = self.poly_rem(&self.poly_new(&c, &q.gens, None)?, factor)?;
                let power = self.pow_(x, &self.int(m[0] as i64));
                terms.push(self.mul_(vec![self.poly_as_expr(&c), power]));
            }
            let h = self.rat_poly_x(&self.add_(terms), x)?;
            parts.push(self.log_part(&h, factor, x, t, real)?);
        }
        Ok(self.add_(parts))
    }
    fn ratint_rootsum(&self, q: &Poly, h: &Poly, t: &Expr) -> Result<Expr> {
        let body = self.mul_(vec![
            t.clone(),
            self.func_(Func::Log, vec![self.poly_as_expr(h)]),
        ]);
        let lambda = self.lambda1(t, &body)?;
        let qe = self.poly_as_expr(q);
        self.rootsum_new(&qe, Some(&lambda), Some(&q.gens[0]), true, true, false)
    }
    fn include_sign(&self, c: &Expr, sqf: &mut [(Poly, usize)]) -> Result<()> {
        if facts(c).extended_real() == Some(true)
            && self.is_lt(c, &self.zero()) == Some(true)
            && !sqf.is_empty()
        {
            let (h, k) = sqf[0].clone();
            let cp = self.poly_new(c, &h.gens, None)?;
            sqf[0] = (self.poly_mul2(&h, &cp)?, k);
        }
        Ok(())
    }
    fn get_real_roots(&self, f: &Poly) -> Result<Option<RealRoots>> {
        let rs = self.roots_dict(f, true)?;
        // Rational roots whose multiplicities add up to the degree are all
        // the roots, so they are all the distinct real ones and
        // `count_roots` (the Sturm sequence, whose rational coefficients
        // explode for the resultants of `log_to_real`) can only agree.
        if matches!(
            f.dom,
            bela_polys::domain::Dom::ZZ | bela_polys::domain::Dom::QQ
        ) && rs.iter().all(|(r, _)| {
            matches!(
                r.as_number(),
                Some(crate::number::Number::Integer(_) | crate::number::Number::Rational(_))
            )
        }) && rs.iter().map(|(_, m)| *m as i64).sum::<i64>() == self.poly_deg(f)
        {
            return Ok(Some(RealRoots {
                roots: rs,
                certified: true,
            }));
        }
        // `f.count_roots()` over any domain: the Sturm sequence over RR(k),
        // say, can fail to reduce; a `DomainError` (no sign variation
        // counting over the domain) keeps `rs`.
        let n = match self.poly_count_roots(f, None, None) {
            Ok(n) => n as usize,
            Err(crate::error::Error::Polynomial(m)) if m.starts_with("DomainError: ") => {
                // PR #28189: an unsupported Sturm domain is not evidence
                // that filtering found every real root. Unknown-real roots
                // used to disappear here, even yielding a zero antiderivative.
                // If the filtered roots already exhaust the degree, no
                // non-real or unknown-real roots can have been discarded.
                let certified = rs.iter().map(|(_, m)| *m as i64).sum::<i64>() == self.poly_deg(f);
                return Ok(Some(RealRoots {
                    roots: rs,
                    certified,
                }));
            }
            Err(e) => return Err(e),
        };
        Ok((rs.len() == n).then_some(RealRoots {
            roots: rs,
            certified: true,
        }))
    }
    fn log_to_real_complete(
        &self,
        h: &Poly,
        q: &Poly,
        x: &Expr,
        t: &Expr,
        components: &[Expr; 4],
    ) -> Result<Option<Expr>> {
        let roots = self.roots_dict(q, false)?;
        if roots.iter().map(|(_, m)| *m as i64).sum::<i64>() != self.poly_deg(q) {
            return Ok(None);
        }
        let mut remaining = roots.clone();
        let mut reals = vec![];
        let mut complexes = vec![];
        while let Some((r, m)) = remaining.pop() {
            let conjugate = self.conjugate_(&r);
            if conjugate != r {
                if let Some(index) = remaining.iter().position(|(s, _)| *s == conjugate) {
                    let (_, other_m) = remaining.remove(index);
                    if m != other_m {
                        return Err(Error::Assertion(String::new()));
                    }
                    let re = self.re_(&r);
                    let im = self.im_(&r);
                    let mut signs = [im.clone(), self.neg_(&im)];
                    crate::order::ordered(&mut signs);
                    complexes.push((re, signs[1].clone()));
                    continue;
                }
            }
            // As upstream: unpaired roots contribute their complex logs;
            // unknown reality is not permission to discard the root.
            reals.push(r);
        }
        let [u, v, a, b] = components;
        let mut result = vec![];
        for (re, im) in complexes {
            let substitutions: ExprMap<Expr> = [(u.clone(), re.clone()), (v.clone(), im.clone())]
                .into_iter()
                .collect();
            let ap = self.rat_poly_x(&self.xreplace_one(a, &substitutions), x)?;
            let bp = self.rat_poly_x(&self.xreplace_one(b, &substitutions), x)?;
            let ab = self.poly_add(&self.poly_pow(&ap, 2), &self.poly_pow(&bp, 2))?;
            result.push(self.mul_(vec![
                re,
                self.func_(Func::Log, vec![self.poly_as_expr(&ab)]),
            ]));
            result.push(self.mul_(vec![im, self.log_to_atan(&ap, &bp)?]));
        }
        let he = self.poly_as_expr(h);
        for root in reals {
            let hr = self.subs_(&he, t, &root)?;
            result.push(self.mul_(vec![root, self.func_(Func::Log, vec![hr])]));
        }
        Ok(Some(self.add_(result)))
    }
    fn evalf_chop_is_zero(&self, e: &Expr) -> Result<bool> {
        if e.is_zero() {
            return Ok(true);
        }
        let opts = crate::EvalfOptions {
            chop: crate::Chop::On,
            ..Default::default()
        };
        match self.evalf(e, 15, &opts) {
            Ok(r) => Ok(r.is_zero()),
            Err(_) => Ok(false),
        }
    }
    fn expr_resultant(&self, f: &Expr, g: &Expr, v: &Expr) -> Result<Expr> {
        let vs = std::slice::from_ref(v);
        let polys = self
            .parallel_polys(&[f.clone(), g.clone()], vs)?
            .ok_or_else(|| Error::Polynomial("resultant: not polynomials".into()))?;
        Ok(match self.poly_resultant(&polys[0], &polys[1])? {
            Ok(p) => self.poly_as_expr(&p),
            Err(e) => e,
        })
    }
}
