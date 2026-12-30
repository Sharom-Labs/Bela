//! `RootSum(expr, Lambda(r, f(r)), gen)` (`sympy/polys/rootoftools.py`):
//! `f` summed over the roots of a univariate polynomial.
//!
//! The constructor splits the polynomial into irreducible factors: a
//! linear factor (or, with `quadratic`, a quadratic one) contributes `f`
//! at its roots, and the sum over the roots of another factor is a
//! rational function of its coefficients when `f` is rational (the trace
//! of `f(r)` in `K[r]/(factor)`), or else stays a `RootSum`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};
use crate::number::Integer;
use crate::per_node::PerNode;
use crate::poly::Poly;

pub use crate::ext::polys::rootsum_has_free_symbols as has_free_symbols;

/// Whether `e` is a `RootSum`.
pub fn is_rootsum(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::RootSum, _))
}

/// `e.is_rational_function(v)`.
fn is_rational_function(e: &Expr, v: &Expr) -> bool {
    if !has_free(e, v) {
        return !matches!(
            e.node(),
            Node::Special(
                Special::NaN
                    | Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
            )
        );
    }
    match e.node() {
        Node::Symbol(_) => true,
        Node::Add(a) | Node::Mul(a) => a.iter().all(|t| is_rational_function(t, v)),
        Node::Pow([b, x]) => {
            matches!(x.as_number(), Some(n) if n.as_integer().is_some())
                && is_rational_function(b, v)
        }
        _ => false,
    }
}

fn has_free(e: &Expr, v: &Expr) -> bool {
    fn search(e: &Expr, v: &Expr, absent: &mut PerNode<()>) -> bool {
        if e == v {
            return true;
        }
        if e.is_constant() || absent.get(e).is_some() {
            return false;
        }
        let found = e.args().iter().any(|a| search(a, v, absent));
        if !found {
            absent.keep(e, &());
        }
        found
    }
    search(e, v, &mut PerNode::default())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsumContext {
    /// `RootSum(expr, func, x, auto, quadratic)`; `func` a `Lambda` (or
    /// `None` for the identity). With `rename`, the `Lambda`'s variable is
    /// a placeholder for the polynomial's generator (`Lambda(gen,
    /// func(gen))` of a function class).
    fn rootsum_new(
        &self,
        expr: &Expr,
        func: Option<&Expr>,
        x: Option<&Expr>,
        auto: bool,
        quadratic: bool,
        rename: bool,
    ) -> Result<Expr>;
    /// `RootSum._new(poly, func)`: the node, unevaluated.
    fn rootsum_raw(&self, poly: &Poly, func: &Expr) -> Expr;
    /// `RootSum.doit()`: the sum over the roots in radicals, when they are
    /// all found.
    fn rootsum_doit(&self, e: &Expr) -> Result<Expr>;
    /// `RootSum._eval_evalf(prec)`: the function summed over the numerical
    /// roots, or the sum itself when they can't be computed.
    fn rootsum_evalf(&self, e: &Expr, prec: i64) -> Option<Expr>;
}

impl RootsumContext for crate::Context {
    fn rootsum_new(
        &self,
        expr: &Expr,
        func: Option<&Expr>,
        x: Option<&Expr>,
        auto: bool,
        quadratic: bool,
        rename: bool,
    ) -> Result<Expr> {
        let gens: Vec<Expr> = x.into_iter().cloned().collect();
        let poly = self.poly_new(expr, &gens, None)?;
        let poly = if x.is_none() && poly.gens.len() > 1 {
            // greedy=False: numbers are coefficients
            let g: Vec<Expr> = poly
                .gens
                .iter()
                .filter(|g| !crate::assume::is_number(g))
                .cloned()
                .collect();
            self.poly_new(expr, &g, None)?
        } else {
            poly
        };
        let (coeff, poly) = self.preprocess_roots(&poly)?;
        if poly.gens.len() != 1 {
            return Err(Error::Polynomial(
                "MultivariatePolynomialError: only univariate polynomials are allowed".into(),
            ));
        }
        let generator = poly.gens[0].clone();
        let func = match func {
            None => self.lambda1(&generator, &generator)?,
            Some(f) if rename => {
                let (var, body) = self.lambda_var_body(f)?;
                let body = self.subs_(&body, &var, &generator)?;
                self.lambda1(&generator, &body)?
            }
            Some(f) => f.clone(),
        };
        let (var, mut body) = self.lambda_var_body(&func)?;
        if !coeff.is_one() {
            body = self.subs_(&body, &var, &self.mul_(vec![coeff, var.clone()]))?;
        }
        let deg = self.integer(Integer::from(self.poly_degree(&poly, 0).unwrap_or(0)));
        if !has_free(&body, &var) {
            return Ok(self.mul_(vec![deg, body]));
        }
        let (add_const, body) = if matches!(body.node(), Node::Add(_)) {
            self.as_independent_sym(&body, &var)
        } else {
            (self.zero(), body)
        };
        let (mul_const, body) = if matches!(body.node(), Node::Mul(_)) {
            self.as_independent_sym(&body, &var)
        } else {
            (self.one(), body)
        };
        let func = self.lambda1(&var, &body)?;
        let rational = is_rational_function(&body, &var);
        // bela: a coefficient domain too large to factor over densely
        // (see `dmp_inject_fits`) leaves the polynomial whole, still a
        // valid RootSum; SymPy runs out of memory there.
        let factors = match self.poly_factor_list(&poly) {
            Ok((_, factors)) => factors,
            Err(Error::Memory) => vec![(poly.clone(), 1)],
            Err(e) => return Err(e),
        };
        let mut terms = vec![];
        for (f, k) in factors {
            let d = self.poly_degree(&f, 0).unwrap_or(0);
            let term = if d == 1 {
                self.lambda_call1(&func, &self.roots_linear(&f)?[0])?
            } else if quadratic && d == 2 {
                let rs = self.roots_quadratic(&f)?;
                let vals = rs
                    .iter()
                    .map(|r| self.lambda_call1(&func, r))
                    .collect::<Result<Vec<_>>>()?;
                self.add_(vals)
            } else if !rational || !auto {
                self.rootsum_raw(&f, &func)
            } else {
                self.rootsum_rational_case(&f, &func)?
            };
            terms.push(self.mul_(vec![self.integer(Integer::from(k as i64)), term]));
        }
        let sum = self.mul_(vec![mul_const, self.add_(terms)]);
        Ok(self.add_(vec![sum, self.mul_(vec![deg, add_const])]))
    }
    fn rootsum_raw(&self, poly: &Poly, func: &Expr) -> Expr {
        crate::install();
        let expr = self.poly_as_expr(poly);
        let args = vec![expr, func.clone(), poly.gens[0].clone()];
        self.intern(Node::Compound(Compound::RootSum, args.into()))
    }
    fn rootsum_doit(&self, e: &Expr) -> Result<Expr> {
        let (poly, func) = self.rootsum_parts(e)?;
        let raw = self.roots_poly(&poly, crate::roots::RootsOpts::default(), true)?;
        let roots = self.roots_multiple(&self.roots_merge(raw));
        if (roots.len() as i64) < self.poly_degree(&poly, 0).unwrap_or(0) {
            return Ok(e.clone());
        }
        let vals = roots
            .iter()
            .map(|r| self.lambda_call1(&func, r))
            .collect::<Result<Vec<_>>>()?;
        Ok(self.add_(vals))
    }
    fn rootsum_evalf(&self, e: &Expr, prec: i64) -> Option<Expr> {
        let (poly, func) = self.rootsum_parts(e).ok()?;
        let n = crate::build::evalf::prec_to_dps(prec);
        let Ok(roots) = self.poly_nroots(&poly, n, 50, true) else {
            return Some(e.clone());
        };
        let vals = roots
            .iter()
            .map(|r| self.lambda_call1(&func, r))
            .collect::<Result<Vec<_>>>()
            .ok()?;
        Some(self.add_(vals))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootsumContextInternal {
    /// The variable and body of a one-variable `Lambda`.
    fn lambda_var_body(&self, f: &Expr) -> Result<(Expr, Expr)>;
    /// `RootSum.new(poly, func, auto)`.
    fn rootsum_new_raw(&self, poly: &Poly, func: &Expr) -> Result<Expr>;
    /// `(poly, func)` of a `RootSum` node.
    fn rootsum_parts(&self, e: &Expr) -> Result<(Poly, Expr)>;
    /// The sum of the rational function `func` over the roots of `poly`: the
    /// trace of its value in the polynomials modulo `poly`. `None` when a root
    /// is a pole, or the coefficients aren't in an exact field.
    fn rootsum_trace(&self, poly: &Poly, func: &Expr) -> Result<Option<Expr>>;
    /// `RootSum._rational_case(poly, func)`: `func` summed over symbolic
    /// roots `r0, r1, ...`, the numerator's and denominator's coefficients
    /// (in `QQ[roots]`) symmetrized and evaluated by Viete's formulas, the
    /// quotient factored.
    fn rootsum_rational_case(&self, poly: &Poly, func: &Expr) -> Result<Expr>;
    /// `RootSum._eval_derivative(x)`.
    fn rootsum_eval_derivative(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `RootSum(*args)`.
    fn rootsum_rebuild(&self, args: &[Expr]) -> Result<Expr>;
}

impl RootsumContextInternal for crate::Context {
    fn lambda_var_body(&self, f: &Expr) -> Result<(Expr, Expr)> {
        let vars = self.lambda_variables(f)?;
        if vars.len() != 1 {
            return Err(Error::InvalidArgument(format!(
                "expected a univariate function, got {f}"
            )));
        }
        Ok((vars[0].clone(), self.lambda_expr(f)?))
    }
    fn rootsum_new_raw(&self, poly: &Poly, func: &Expr) -> Result<Expr> {
        let (var, body) = self.lambda_var_body(func)?;
        if !has_free(&body, &var) {
            return Ok(body);
        }
        if is_rational_function(&body, &var) {
            self.rootsum_rational_case(poly, func)
        } else {
            Ok(self.rootsum_raw(poly, func))
        }
    }
    fn rootsum_parts(&self, e: &Expr) -> Result<(Poly, Expr)> {
        let a = e.args();
        let poly = self.poly_new(&a[0], std::slice::from_ref(&a[2]), None)?;
        Ok((poly, a[1].clone()))
    }
    fn rootsum_trace(&self, poly: &Poly, func: &Expr) -> Result<Option<Expr>> {
        let (var, body) = self.lambda_var_body(func)?;
        let gens = std::slice::from_ref(&var);
        if self
            .poly_all_coeffs(poly)?
            .iter()
            .any(|coeff| has_free(coeff, &var))
        {
            return Ok(None);
        }
        let poly = self.poly_with_gens(poly, gens.to_vec());
        let (p, q) = self.as_numer_denom(&self.together(&body)?);
        let (Ok(p), Ok(q)) = (self.poly_new(&p, gens, None), self.poly_new(&q, gens, None)) else {
            return Ok(None);
        };
        let usable = |f: &Poly| f.dom.is_exact() && !f.dom.is_ex() && f.gens.len() == 1;
        if ![&poly, &p, &q].into_iter().all(usable) {
            return Ok(None);
        }
        let lc = self.poly_lc(&poly);
        let mut monic = vec![];
        for coeff in &self.poly_all_coeffs(&poly)? {
            monic.push(self.div_(coeff, &lc));
        }
        let poly = self.poly_ground_op(&self.poly_to_field(&poly)?, "quo", &lc)?;
        let n = monic.len() - 1;
        // Newton's identities, between the coefficients of a monic polynomial
        // and the sums of the powers of its roots.
        let newton = |k: usize, first: Expr, a: &[Expr], b: &[Expr]| {
            let mut terms = vec![first];
            terms.extend((1..k).map(|i| self.mul_(vec![a[i].clone(), b[k - i].clone()])));
            self.neg_(&self.add_(terms))
        };
        let mut sums = vec![self.int(n as i64)];
        for k in 1..n {
            let first = self.mul_(vec![self.int(k as i64), monic[k].clone()]);
            sums.push(self.expand(&newton(k, first, &monic, &sums))?);
        }
        let trace = |f: &Poly| -> Result<Expr> {
            let mut coeffs = self.poly_all_coeffs(f)?;
            coeffs.reverse();
            let terms = coeffs.into_iter().zip(&sums);
            self.expand(&self.add_(terms.map(|(a, b)| self.mul_(vec![a, b.clone()])).collect()))
        };
        // The characteristic polynomial of `q` gives its inverse, as a
        // polynomial in `q`, without a division except by the norm.
        let mut power = self.poly_rem(&q, &poly)?;
        let q = power.clone();
        let mut weighted = self.poly_rem(&p, &poly)?;
        let mut traces = vec![self.int(n as i64)];
        let mut values = vec![trace(&weighted)?];
        let mut characteristic = vec![self.one()];
        for k in 1..=n {
            traces.push(trace(&power)?);
            let sum = newton(k, traces[k].clone(), &characteristic, &traces);
            characteristic.push(self.expand(&self.div_(&sum, &self.int(k as i64)))?);
            if k < n {
                power = self.poly_rem(&self.poly_mul(&power, &q)?, &poly)?;
                weighted = self.poly_rem(&self.poly_mul(&weighted, &q)?, &poly)?;
                values.push(trace(&weighted)?);
            }
        }
        let norm = self.cancel(&characteristic[n], &[])?;
        // A root is a pole.
        if norm.is_zero() {
            return Ok(None);
        }
        let terms =
            (0..n).map(|k| self.mul_(vec![characteristic[n - 1 - k].clone(), values[k].clone()]));
        let total = self.expand(&self.neg_(&self.add_(terms.collect())))?;
        Ok(Some(self.factor(&self.div_(&total, &norm), &[])?))
    }
    fn rootsum_rational_case(&self, poly: &Poly, func: &Expr) -> Result<Expr> {
        // With a denominator the symmetric functions below have a number of
        // terms that is exponential in the degree.
        if let Some(value) = self.rootsum_trace(poly, func)? {
            return Ok(value);
        }
        use crate::poly_api::{DomainSpec, Ground};
        let n = self.poly_degree(poly, 0).unwrap_or(0).max(0) as usize;
        // `symbols('r:%d' % poly.degree())`
        let roots: Vec<Expr> = (0..n).map(|i| self.symbol(&format!("r{i}"))).collect();
        let (var, expr) = self.lambda_var_body(func)?;
        let f = roots
            .iter()
            .map(|r| self.subs_(&expr, &var, r))
            .collect::<Result<Vec<_>>>()?;
        let f = self.add_(f);
        let (p, q) = self.as_numer_denom(&self.together(&f)?);
        let domain = self.domain_of(&DomainSpec::Poly(Ground::QQ, roots.clone()));
        let p = self.expand(&p)?;
        let q = self.expand(&q)?;
        let opts = crate::options::PolyOpts {
            domain: Some(domain),
            expand: false,
            ..Default::default()
        };
        // `Poly(p, domain=domain, expand=False)`, or the expression itself
        // as the only coefficient (`GeneratorsNeeded`).
        // (the Poly's monomials and coefficients, or None), the coefficients.
        type Terms = (Option<(Vec<Vec<usize>>, Vec<Expr>)>, Vec<Expr>);
        let terms_of = |e: &Expr| -> Result<Terms> {
            Ok(match self.poly_from_expr_opts(e, &opts)? {
                Ok(poly) => {
                    let (monoms, coeffs): (Vec<_>, Vec<_>) =
                        self.poly_terms(&poly).into_iter().unzip();
                    (Some((monoms, poly.gens)), coeffs)
                }
                Err(_) => (None, vec![e.clone()]),
            })
        };
        let (p_poly, p_coeff) = terms_of(&p)?;
        let (q_poly, q_coeff) = terms_of(&q)?;
        // `symmetrize(p_coeff + q_coeff, formal=True)`
        let all: Vec<Expr> = p_coeff.iter().chain(&q_coeff).cloned().collect();
        let (gens, dom, polys) = crate::bridge::sring_parts(self, &all, &[], false, None)?;
        let ring =
            bela_polys::rings::PolyRing::new(gens.iter().map(crate::poly::expr_gen).collect(), dom);
        let symbols: Vec<Expr> = (1..=gens.len())
            .map(|i| self.symbol(&format!("s{i}")))
            .collect();
        let mut coeffs = vec![];
        for terms in polys {
            let f = bela_polys::rings::SPoly::from_terms(&ring, terms);
            let (symmetric, _) = f.symmetrize();
            coeffs.push(crate::bridge::poly_as_expr(&symmetric, &symbols));
        }
        // `viete(poly, roots)`: `sign*(coeff/lc)` for the coefficients
        // after the leading one.
        let lc = self.poly_lc(poly);
        let all_coeffs = self.poly_all_coeffs(poly)?;
        let mut values = vec![];
        let mut sign = -1i64;
        for (s, coeff) in symbols.iter().zip(&all_coeffs[1..]) {
            let val = self.mul_(vec![self.int(sign), self.div_(coeff, &lc)]);
            values.push((s.clone(), val));
            sign = -sign;
        }
        for c in &mut coeffs {
            for (s, v) in &values {
                *c = self.subs_(c, s, v)?;
            }
        }
        let (p_coeff, q_coeff) = coeffs.split_at(p_coeff.len());
        // `Poly(dict(zip(monoms, coeffs)), *gens).as_expr()`
        let rebuild = |parts: Option<(Vec<Vec<usize>>, Vec<Expr>)>, cs: &[Expr]| -> Result<Expr> {
            let Some((monoms, gens)) = parts else {
                return Ok(cs[0].clone());
            };
            let (dom, cs) = self.construct_domain(cs)?;
            let terms: Vec<(Vec<usize>, bela_polys::domain::Coef)> =
                monoms.into_iter().zip(cs).collect();
            let rep = bela_polys::densebasic::dmp_from_dict(&terms, gens.len() - 1, &dom);
            Ok(self.poly_as_expr(&Poly { rep, gens, dom }))
        };
        let p = rebuild(p_poly, p_coeff)?;
        let q = rebuild(q_poly, q_coeff)?;
        self.factor(&self.div_(&p, &q), &[])
    }
    fn rootsum_eval_derivative(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        let (poly, func) = self.rootsum_parts(e)?;
        let (var, body) = self.lambda_var_body(&func)?;
        let d = self.diff1(&body, x)?;
        self.rootsum_new_raw(&poly, &self.lambda1(&var, &d)?)
    }
    fn rootsum_rebuild(&self, args: &[Expr]) -> Result<Expr> {
        self.rootsum_new(&args[0], Some(&args[1]), Some(&args[2]), true, false, false)
    }
}
