//! `roots` from `sympy/polys/polyroots.py`: the roots of a univariate
//! polynomial in radicals (linear, quadratic, binomial, cyclotomic, cubic
//! and quartic formulas, and Dummit's radicals of a solvable quintic in
//! `polys/quintic`), after preprocessing, factorization and functional
//! decomposition.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::domain::{Coef, Dom};
use num_bigint::BigInt;
use num_integer::Integer as IntegerTrait;
use num_traits::{Signed, ToPrimitive, Zero};

use super::poly::Poly;
use crate::Result;
use crate::build::expand::Hints;

use crate::error::Error;
use crate::expr::{Expr, Node};
use crate::hash::ExprMap;
use crate::number::{Integer, Number};

pub mod dict;
pub mod heuristics;
pub mod numerical;
pub mod preprocessing;
pub mod results;

pub mod formulas;
#[cfg(test)]
mod nonfinite_tests;
pub mod options;

pub use options::UNSOLVABLE_FACTOR;
pub use options::{RootPredicate, Roots};

/// The flags of `roots(f, auto, cubics, trig, quartics, quintics)`.
#[derive(Clone, Copy, Debug)]
pub struct RootsOpts {
    pub auto: bool,
    pub cubics: bool,
    pub trig: bool,
    pub quartics: bool,
    pub quintics: bool,
}

impl Default for RootsOpts {
    fn default() -> Self {
        RootsOpts {
            auto: true,
            cubics: true,
            trig: false,
            quartics: true,
            quintics: false,
        }
    }
}

/// What `roots` computes before its filters: the roots with multiplicities
/// (insertion order, as SymPy's dict), the zero roots added last, and the
/// rescaling and translation of the `EX` path.
pub struct RootsRaw {
    pub result: Vec<(Expr, usize)>,
    /// Python integer literals inserted by the +/-1 heuristic, not expressions.
    pub literal_integers: Vec<Expr>,
    pub zeros: Vec<(Expr, usize)>,
    pub rescale: Option<Expr>,
    pub translate: Option<Expr>,
    pub degree: i64,
}

fn unsupported(m: &str) -> Error {
    Error::Unsupported(m.into())
}

/// Python's exact-length coefficient unpacking in the closed root formulas.
fn unpack_coeffs<const N: usize>(cs: &[Expr]) -> Result<&[Expr; N]> {
    cs.try_into().map_err(|_| Error::Unpack {
        expected: N,
        got: cs.len(),
    })
}

/// `dict[key] += k` on an insertion-ordered list.
fn bump(d: &mut Vec<(Expr, usize)>, key: Expr, k: usize) {
    match d.iter_mut().find(|(r, _)| *r == key) {
        Some(e) => e.1 += k,
        None => d.push((key, k)),
    }
}

fn is_int(e: &Expr) -> Option<&Integer> {
    match e.as_number() {
        Some(Number::Integer(i)) => Some(i),
        _ => None,
    }
}

/// `_inv_totient_estimate(m)`: `(L, U)` with `L <= phi^-1(m) <= U`.
pub(crate) fn inv_totient_estimate(m: u64) -> (u64, u64) {
    let mb = BigInt::from(m);
    let primes: Vec<u64> = bela_ntheory::divisors(&mb, false)
        .into_iter()
        .map(|d| d + 1)
        .filter(bela_ntheory::isprime)
        .map(|p| p.to_u64().unwrap())
        .collect();
    let (mut a, mut b) = (1f64, 1f64);
    for p in &primes {
        a *= *p as f64;
        b *= (*p - 1) as f64;
    }
    let l = m;
    let u = (m as f64 * (a / b)).ceil() as u64;
    let (mut big_p, mut p) = (2u64, 2u64);
    let mut ps = vec![];
    while big_p <= u {
        p = bela_ntheory::nextprime(&BigInt::from(p)).to_u64().unwrap();
        ps.push(p);
        big_p *= p;
    }
    big_p /= p;
    let mut b = 1f64;
    for q in &ps[..ps.len().saturating_sub(1)] {
        b *= (*q - 1) as f64;
    }
    let u = (m as f64 * (big_p as f64 / b)).ceil() as u64;
    (l, u)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsContext {
    fn r_pow_i(&self, a: &Expr, n: i64) -> Expr;
    /// `expand_2arg(e)`: distribute a number over a sum, bottom up.
    fn expand_2arg(&self, e: &Expr) -> Expr;
    /// `cyclotomic_poly(n, x)` as an expression.
    fn cyclotomic_poly_expr(&self, n: u64, x: &Expr) -> Result<Expr>;
    /// `cyclotomic_poly(n, x, polys=True)`.
    fn cyclotomic_poly(&self, n: u64, x: &Expr) -> Result<Poly>;
    /// `roots(f)` for a univariate poly, before the filters: the body of
    /// SymPy's `roots` from the dummy generators on.
    fn roots_raw(&self, f: &Poly, opts: RootsOpts) -> Result<RootsRaw>;
    /// Solve the *stored coefficient polynomial* formally before specializing
    /// nonfinite coefficients. EX inference must not turn equal coefficient
    /// slots into `nan - nan` during factorization or the +/-1 heuristic.
    /// This is representation compatibility, not a claim that NaN is a field
    /// element or that the specialized expressions are mathematical roots.
    fn roots_formal_nonfinite(
        &self,
        f: &Poly,
        opts: RootsOpts,
        real_only: bool,
    ) -> Result<Option<RootsRaw>>;
    /// `roots_raw`; with `real_only` (the caller keeps only the real roots,
    /// as `filter='R'`), irreducible rational factors without a real root
    /// are skipped: SymPy computes their roots (cubic and quartic formulas,
    /// decompositions, often nested complex radicals) only to drop them.
    fn roots_raw_with(&self, f: &Poly, opts: RootsOpts, real_only: bool) -> Result<RootsRaw>;
    /// `roots(f, *gens)` for an expression: the poly, SymPy's checks, and
    /// the binomial-with-a-power-constant rewrite. `None` for
    /// `GeneratorsNeeded`.
    fn roots_expr(&self, e: &Expr, gens: &[Expr], opts: RootsOpts) -> Result<Option<RootsRaw>>;
    /// `roots(F)` for a poly: SymPy's rewrite of a binomial whose constant
    /// is a power, then the main body (`rewrite = false` for a list of
    /// coefficients).
    fn roots_poly(&self, f: &Poly, opts: RootsOpts, rewrite: bool) -> Result<RootsRaw>;
    /// `roots(F, filter='R')` before the filter: `roots_poly(F, opts, true)`
    /// without the roots of rational factors that have no real root.
    fn roots_poly_real(&self, f: &Poly, opts: RootsOpts) -> Result<RootsRaw>;
}

impl RootsContext for crate::Context {
    fn r_pow_i(&self, a: &Expr, n: i64) -> Expr {
        self.pow_(a, &self.int(n))
    }
    fn expand_2arg(&self, e: &Expr) -> Expr {
        let args: Vec<Expr> = crate::order::sympy_args(e)
            .iter()
            .map(|a| crate::recursion::nested_or(|| a.clone(), || self.expand_2arg(a)))
            .collect();
        let e = if args.is_empty() || args.as_slice() == e.args() {
            e.clone()
        } else {
            self.rebuild_or_defer(e.node(), args)
        };
        if let Node::Mul(_) = e.node() {
            let (c, r) = self.as_coeff_mul_split(&e);
            if c.as_number().is_some() && matches!(r.node(), Node::Add(_)) {
                let terms = crate::order::sympy_args(&r)
                    .iter()
                    .map(|t| self.r_mul(&c, t))
                    .collect();
                return self.add_(terms);
            }
        }
        e
    }
    fn cyclotomic_poly_expr(&self, n: u64, x: &Expr) -> Result<Expr> {
        let p = self.cyclotomic_poly(n, x)?;
        Ok(self.poly_as_expr(&p))
    }
    fn cyclotomic_poly(&self, n: u64, x: &Expr) -> Result<Poly> {
        if n == 0 {
            return Err(Error::InvalidArgument(format!(
                "Cannot generate cyclotomic polynomial of order {n}"
            )));
        }
        let rep =
            bela_polys::factorization::dup_zz_cyclotomic_poly(n).map_err(super::poly::poly_err)?;
        Ok(Poly {
            rep: bela_polys::densebasic::Dmp::L(rep),
            gens: vec![x.clone()],
            dom: Dom::ZZ,
        })
    }
    fn roots_raw(&self, f: &Poly, opts: RootsOpts) -> Result<RootsRaw> {
        self.roots_raw_with(f, opts, false)
    }
    fn roots_formal_nonfinite(
        &self,
        f: &Poly,
        opts: RootsOpts,
        real_only: bool,
    ) -> Result<Option<RootsRaw>> {
        if !f.dom.is_ex() {
            return Ok(None);
        }
        let cs = self.poly_all_coeffs(f)?;
        let mut forward: ExprMap<Expr> = ExprMap::default();
        let mut back: ExprMap<Expr> = ExprMap::default();
        for atom in crate::traverse::post_order(&cs) {
            if !super::poly::nonfinite_coefficient(&atom) || forward.contains_key(&atom) {
                continue;
            }
            let negative = atom == self.neg_(&self.oo());
            let positive = if negative { self.oo() } else { atom.clone() };
            let dummy = if let Some(d) = forward.get(&positive) {
                d.clone()
            } else {
                let d = self.dummy(Some("coefficient"), &[], None)?;
                forward.insert(positive.clone(), d.clone());
                back.insert(d.clone(), positive);
                d
            };
            forward.insert(atom, if negative { self.neg_(&dummy) } else { dummy });
        }
        if back.is_empty() {
            return Ok(None);
        }
        let n = cs.len() - 1;
        let terms = cs
            .iter()
            .enumerate()
            .map(|(i, c)| {
                self.r_mul(
                    &self.xreplace_one(c, &forward),
                    &self.r_pow_i(&f.gens[0], (n - i) as i64),
                )
            })
            .collect();
        let lifted = self.poly_new(&self.add_(terms), &f.gens, None)?;
        // This compatibility route models the former formal coefficient
        // ring/field. If the lifted coefficients still need EX (for example
        // generators x and 0**x share a free symbol), no such field was
        // inferred even before the nonfinite-domain adoption. Keep the
        // ordinary EX validation path instead of manufacturing NaN roots.
        if lifted.dom.is_ex() {
            return Ok(None);
        }
        let (powers, lifted) = self.poly_terms_gcd(&lifted);
        let (scale, mut lifted) = self.preprocess_roots(&lifted)?;
        if opts.auto && !lifted.dom.is_field() {
            lifted = self.poly_to_field(&lifted)?;
        }
        let mut result = vec![];
        let mut literal_integers = vec![];
        // Do not reparse as_expr() for factor discovery: the original
        // coefficient array need not survive expression evaluation. The
        // degree-preserving decomposition/heuristic path is what 1.14 used
        // when that reparse collapsed to a constant.
        if !(real_only && self.rational_without_real_roots(&lifted)) {
            let independent = self
                .poly_all_coeffs(&lifted)?
                .iter()
                .all(|c| back.keys().all(|atom| !self.has_free(c, atom)));
            let roots = if independent {
                // Preprocessing may remove all lifted content (for example
                // nan*(x**3+x**2+x+1)). The remaining ordinary polynomial
                // must use ordinary factorization, not the +/-1 heuristic:
                // a linear factor produces Integer(-1), not a Python int.
                let raw = self.roots_raw_with(&lifted, opts, real_only)?;
                let (values, literals) = self.roots_merge_tagged(raw);
                values
                    .into_iter()
                    .map(|(root, count)| {
                        let literal = literals.contains(&root);
                        (root, literal, count)
                    })
                    .collect::<Vec<_>>()
            } else if self.deg(&lifted) == 2
                && (self.length(&lifted) == 2 || self.poly_factor_list(&lifted)?.1.len() == 1)
            {
                // The top-level quadratic fast path does not run the
                // heuristic's trailing cancel(). Retain its factored center.
                let formula = self.specialize_root_coefficients(&lifted, Some(&back))?;
                self.roots_quadratic_with_domain(&formula, &lifted.dom)?
                    .into_iter()
                    .map(|root| (root, false, 1))
                    .collect()
            } else {
                self.try_decompose_specialized(&lifted, opts, Some(&back))?
                    .into_iter()
                    .map(|(root, literal)| (root, literal, 1))
                    .collect()
            };
            for (root, literal, count) in roots {
                let root = self.xreplace_one(&self.r_mul(&scale, &root), &back);
                if literal && scale.is_one() && !literal_integers.contains(&root) {
                    literal_integers.push(root.clone());
                }
                bump(&mut result, root, count);
            }
        }
        // Literal tags originate in the actual heuristic on the lifted
        // polynomial. No tag is synthesized from the specialized value.
        Ok(Some(RootsRaw {
            result,
            literal_integers,
            zeros: if powers[0] == 0 {
                vec![]
            } else {
                vec![(self.zero(), powers[0])]
            },
            rescale: None,
            translate: None,
            degree: self.deg(&lifted),
        }))
    }
    fn roots_raw_with(&self, f: &Poly, opts: RootsOpts, real_only: bool) -> Result<RootsRaw> {
        if f.gens.len() > 1 {
            return Err(Error::Polynomial(
                "multivariate polynomials are not supported".into(),
            ));
        }
        if let Some(raw) = self.roots_formal_nonfinite(f, opts, real_only)? {
            return Ok(raw);
        }
        let x = self.dummy(Some("x0"), &[], None)?;
        let f = self.poly_with_gens(f, vec![x.clone()]);
        let (j, f) = self.poly_terms_gcd(&f);
        let mut zeros: Vec<(Expr, usize)> = vec![];
        if j[0] > 0 {
            zeros.push((self.zero(), j[0]));
        }
        let (coeff, mut f) = self.preprocess_roots(&f)?;
        if opts.auto && !f.dom.is_field() {
            f = self.poly_to_field(&f)?;
        }
        if f.dom == Dom::QQ_I {
            f = self.poly_set_domain(&f, &self.ex_domain())?;
        }
        let mut result: Vec<(Expr, usize)> = vec![];
        let mut literal_integers = vec![];
        let (mut rescale, mut translate) = (None, None);
        let update = |result: &mut Vec<(Expr, usize)>,
                      zeros: &mut Vec<(Expr, usize)>,
                      r: Expr,
                      literal: bool,
                      literals: &mut Vec<Expr>,
                      k: usize| {
            if literal && !result.iter().any(|(key, _)| *key == r) {
                literals.push(r.clone());
            }
            if r.is_zero() {
                bump(zeros, self.zero(), k);
            }
            bump(result, r, k);
        };
        if !self.is_ground(&f) {
            let dom = f.dom.clone();
            if !dom.is_exact() && dom.is_numerical() {
                for r in self.poly_nroots(&f, 15, 50, true)? {
                    update(&mut result, &mut zeros, r, false, &mut literal_integers, 1);
                }
            } else if self.deg(&f) == 1 {
                let r = self.roots_linear(&f)?.remove(0);
                update(&mut result, &mut zeros, r, false, &mut literal_integers, 1);
            } else if self.length(&f) == 2 {
                let rs = if self.deg(&f) == 2 {
                    self.roots_quadratic(&f)?
                } else {
                    self.roots_binomial(&f)?
                };
                for r in rs {
                    update(&mut result, &mut zeros, r, false, &mut literal_integers, 1);
                }
            } else {
                let auto = match self.poly_from_expr(&self.poly_as_expr(&f), &[])? {
                    Ok(p) => p,
                    Err(_) => unreachable!("f has a generator"),
                };
                let (_, factors) = self.poly_factor_list_pub(&auto)?;
                if factors.len() == 1 && self.deg(&f) == 2 {
                    for r in self.roots_quadratic(&f)? {
                        update(&mut result, &mut zeros, r, false, &mut literal_integers, 1);
                    }
                } else if factors.len() == 1 && factors[0].1 == 1 {
                    if f.dom.is_ex() {
                        use crate::torational::ToRational;
                        match self.to_rational_coeffs(&f)? {
                            Some(res) => {
                                let g = match res {
                                    ToRational::Translate(beta, g) => {
                                        translate = Some(beta);
                                        g
                                    }
                                    ToRational::Rescale(_, alpha, g) => {
                                        rescale = Some(alpha);
                                        g
                                    }
                                };
                                (result, literal_integers) = self
                                    .roots_merge_tagged(self.roots_raw(&g, RootsOpts::default())?);
                                if result.is_empty() {
                                    for (r, literal) in self.try_decompose(&g, opts)? {
                                        update(
                                            &mut result,
                                            &mut zeros,
                                            r,
                                            literal,
                                            &mut literal_integers,
                                            1,
                                        );
                                    }
                                }
                            }
                            None => {
                                for (r, literal) in self.try_heuristics(&f, opts)? {
                                    update(
                                        &mut result,
                                        &mut zeros,
                                        r,
                                        literal,
                                        &mut literal_integers,
                                        1,
                                    );
                                }
                            }
                        }
                    } else if !(real_only && self.rational_without_real_roots(&f)) {
                        for (r, literal) in self.try_decompose(&f, opts)? {
                            update(
                                &mut result,
                                &mut zeros,
                                r,
                                literal,
                                &mut literal_integers,
                                1,
                            );
                        }
                    }
                } else {
                    for (cf, k) in factors {
                        let g = self.poly_from_poly_field(&cf, &x)?;
                        if real_only && self.rational_without_real_roots(&g) {
                            continue;
                        }
                        for (r, literal) in self.try_heuristics(&g, opts)? {
                            update(
                                &mut result,
                                &mut zeros,
                                r,
                                literal,
                                &mut literal_integers,
                                k,
                            );
                        }
                    }
                }
            }
        }
        if !coeff.is_one() {
            literal_integers.clear();
            let mut scaled: Vec<(Expr, usize)> = vec![];
            for (r, k) in result {
                let key = self.r_mul(&coeff, &r);
                match scaled.iter_mut().find(|(s, _)| *s == key) {
                    Some(e) => e.1 = k,
                    None => scaled.push((key, k)),
                }
            }
            result = scaled;
        }
        Ok(RootsRaw {
            result,
            literal_integers,
            zeros,
            rescale,
            translate,
            degree: self.deg(&f),
        })
    }
    fn roots_expr(&self, e: &Expr, gens: &[Expr], opts: RootsOpts) -> Result<Option<RootsRaw>> {
        let f = match self.poly_from_expr(e, gens)? {
            Ok(p) => p,
            Err(_) => return Ok(None),
        };
        if !matches!(f.gens[0].node(), Node::Symbol(_)) {
            return Err(Error::Polynomial("generator must be a Symbol".into()));
        }
        self.roots_of_poly(&f, opts).map(Some)
    }
    fn roots_poly(&self, f: &Poly, opts: RootsOpts, rewrite: bool) -> Result<RootsRaw> {
        if rewrite {
            self.roots_of_poly(f, opts)
        } else {
            self.roots_raw(f, opts)
        }
    }
    fn roots_poly_real(&self, f: &Poly, opts: RootsOpts) -> Result<RootsRaw> {
        self.roots_of_poly_with(f, opts, true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootsContextInternal {
    fn r_rat(&self, p: i64, q: i64) -> Expr;
    fn r_mul(&self, a: &Expr, b: &Expr) -> Expr;
    fn r_add(&self, a: &Expr, b: &Expr) -> Expr;
    /// `sqrt(arg)`.
    fn sq(&self, a: &Expr) -> Expr;
    /// `root(arg, n)`: `arg**(1/n)`.
    fn r_root(&self, a: &Expr, n: i64) -> Expr;
    fn deg(&self, f: &Poly) -> i64;
    fn length(&self, f: &Poly) -> usize;
    fn is_ground(&self, f: &Poly) -> bool;
    fn coeffs(&self, f: &Poly) -> Result<Vec<Expr>>;
    fn nth0(&self, f: &Poly, n: usize) -> Expr;
    /// `Poly(e, x)`, and with `field=True`.
    fn poly_x(&self, e: &Expr, x: &Expr, field: bool) -> Result<Poly>;
    /// `Poly(g, x, field=True)` for a poly `g` (`Poly._from_poly`).
    fn poly_from_poly_field(&self, g: &Poly, x: &Expr) -> Result<Poly>;
    /// `roots(coeffs, multiple=True)` for a list of coefficients (highest
    /// first), over a field.
    fn roots_list(&self, cs: &[Expr], opts: RootsOpts) -> Result<Vec<Expr>>;
    /// `e.as_coeff_Mul()`.
    fn as_coeff_mul_split(&self, e: &Expr) -> (Expr, Expr);
    /// `_mexpand(e)`: `expand_mul(expand_multinomial(e))`.
    fn mexpand(&self, e: &Expr) -> Expr;
    fn expand_complex_(&self, e: &Expr) -> Expr;
    /// `simplify(expr)` or `factor(expr)` for a non-numerical domain, as
    /// `roots_linear` and `roots_quadratic` do.
    fn simplify_for(&self, dom: &Dom, e: &Expr) -> Result<Expr>;
    /// Whether `g`, a rational polynomial of degree three or more, has no
    /// real root (Sturm count): none of its roots can pass `filter='R'`.
    fn rational_without_real_roots(&self, g: &Poly) -> bool;
    /// `roots(F)` for a poly built from an expression.
    fn roots_of_poly(&self, f: &Poly, opts: RootsOpts) -> Result<RootsRaw>;
    fn roots_of_poly_with(&self, f: &Poly, opts: RootsOpts, real_only: bool) -> Result<RootsRaw>;
    /// `e.as_independent(*gens)` for a sum (or a single term): the terms
    /// free of `gens`, and the rest.
    fn as_independent_add(&self, e: &Expr, gens: &[Expr]) -> (Expr, Expr);
    fn numerical_expected(&self, f: &Poly) -> Error;
}

impl RootsContextInternal for crate::Context {
    fn r_rat(&self, p: i64, q: i64) -> Expr {
        self.rat(Integer::Small(p), Integer::Small(q))
    }
    fn r_mul(&self, a: &Expr, b: &Expr) -> Expr {
        self.mul_(vec![a.clone(), b.clone()])
    }
    fn r_add(&self, a: &Expr, b: &Expr) -> Expr {
        self.add_(vec![a.clone(), b.clone()])
    }
    fn sq(&self, a: &Expr) -> Expr {
        self.pow_(a, &self.r_rat(1, 2))
    }
    fn r_root(&self, a: &Expr, n: i64) -> Expr {
        self.pow_(a, &self.r_rat(1, n))
    }
    fn deg(&self, f: &Poly) -> i64 {
        self.poly_degree(f, 0).unwrap_or(-1)
    }
    fn length(&self, f: &Poly) -> usize {
        if self.poly_is_zero(f) {
            0
        } else {
            self.poly_terms(f).len()
        }
    }
    fn is_ground(&self, f: &Poly) -> bool {
        self.deg(f) <= 0
    }
    fn coeffs(&self, f: &Poly) -> Result<Vec<Expr>> {
        self.poly_all_coeffs(f)
    }
    fn nth0(&self, f: &Poly, n: usize) -> Expr {
        self.poly_nth(f, &[n])
    }
    fn poly_x(&self, e: &Expr, x: &Expr, field: bool) -> Result<Poly> {
        self.poly_new_opt(e, std::slice::from_ref(x), None, field)
    }
    fn poly_from_poly_field(&self, g: &Poly, x: &Expr) -> Result<Poly> {
        if g.gens.len() != 1 || g.gens[0] != *x {
            return self.poly_x(&self.poly_as_expr(g), x, true);
        }
        self.poly_to_field(g)
    }
    fn roots_list(&self, cs: &[Expr], opts: RootsOpts) -> Result<Vec<Expr>> {
        let x = self.dummy(Some("x"), &[], None)?;
        let n = cs.len() - 1;
        let terms: Vec<Expr> = cs
            .iter()
            .enumerate()
            .map(|(i, c)| self.r_mul(c, &self.r_pow_i(&x, (n - i) as i64)))
            .collect();
        let f = self.poly_x(&self.add_(terms), &x, true)?;
        let raw = self.roots_raw(&f, opts)?;
        Ok(self.roots_multiple(&self.roots_merge(raw)))
    }
    fn as_coeff_mul_split(&self, e: &Expr) -> (Expr, Expr) {
        if let Node::Mul(_) = e.node() {
            let args = crate::order::sympy_args(e);
            if args[0].as_number().is_some() {
                return (args[0].clone(), self.mul_(args[1..].to_vec()));
            }
        }
        (self.one(), e.clone())
    }
    fn mexpand(&self, e: &Expr) -> Expr {
        let only = |mul: bool| Hints {
            deep: true,
            power_base: false,
            power_exp: false,
            mul,
            log: false,
            multinomial: !mul,
            basic: false,
            complex: false,
            trig: false,
            force: false,
            factor: false,
        };
        let m = self.expand_with(e, &only(false));
        self.expand_with(&m, &only(true))
    }
    fn expand_complex_(&self, e: &Expr) -> Expr {
        self.expand_with(
            e,
            &Hints {
                complex: true,
                force: false,
                ..Hints::default()
            },
        )
    }
    fn simplify_for(&self, dom: &Dom, e: &Expr) -> Result<Expr> {
        if dom.is_composite() {
            return self.factor(e, &[]);
        }
        self.simplify(e, crate::build::simplify_settings::SimplifyOpts::default())
    }
    fn rational_without_real_roots(&self, g: &Poly) -> bool {
        matches!(g.dom, Dom::ZZ | Dom::QQ)
            && self.deg(g) >= 3
            && matches!(self.poly_count_roots(g, None, None), Ok(0))
    }
    fn roots_of_poly(&self, f: &Poly, opts: RootsOpts) -> Result<RootsRaw> {
        self.roots_of_poly_with(f, opts, false)
    }
    fn roots_of_poly_with(&self, f: &Poly, opts: RootsOpts, real_only: bool) -> Result<RootsRaw> {
        use crate::poly::hidden_zeros::HiddenZerosContext as _;
        let Some(f) = self.poly_without_hidden_lead(f)? else {
            // No formula may divide by the leading coefficient.
            return Ok(RootsRaw {
                result: vec![],
                literal_integers: vec![],
                zeros: vec![],
                rescale: None,
                translate: None,
                degree: self.deg(f),
            });
        };
        let f = &f;
        let n = self.deg(f);
        if self.length(f) == 2 && n > 2 {
            let (con, dep) = self.as_independent_add(&self.poly_as_expr(f), &f.gens);
            let fcon = self.neg_(&self.factor(&self.neg_(&con), &[])?);
            if fcon != con {
                let mut bases: Vec<(Expr, Expr)> = vec![];
                for i in self.make_mul_args(&fcon) {
                    if let Node::Pow([b, e]) = i.node()
                        && is_int(e).is_some()
                        && matches!(b.node(), Node::Add(_))
                    {
                        let d = self.dummy(None, &[(crate::assume::Fact::Positive, true)], None)?;
                        bases.push((b.clone(), d));
                    }
                }
                if !bases.is_empty() {
                    let map: ExprMap<Expr> = bases.iter().cloned().collect();
                    let g = self.xreplace_one(&self.r_add(&dep, &fcon), &map);
                    let gp = self.poly_new(&g, &f.gens, None)?;
                    let raw = self.roots_of_poly(&gp, opts)?;
                    let back: ExprMap<Expr> =
                        bases.iter().map(|(b, d)| (d.clone(), b.clone())).collect();
                    let merged = self.roots_merge(raw);
                    let result = merged
                        .into_iter()
                        .map(|(k, v)| {
                            (
                                self.factor_terms(
                                    &self.xreplace_one(&k, &back),
                                    false,
                                    false,
                                    true,
                                ),
                                v,
                            )
                        })
                        .collect();
                    return Ok(RootsRaw {
                        result,
                        literal_integers: vec![],
                        zeros: vec![],
                        rescale: None,
                        translate: None,
                        degree: n,
                    });
                }
            }
        }
        self.roots_raw_with(f, opts, real_only)
    }
    fn as_independent_add(&self, e: &Expr, gens: &[Expr]) -> (Expr, Expr) {
        let terms = self.make_add_args(e);
        let has = |t: &Expr| {
            let fs = self.free_symbols(t);
            gens.iter().any(|g| fs.contains(g))
        };
        let (dep, indep): (Vec<Expr>, Vec<Expr>) = terms.into_iter().partition(|t| has(t));
        (self.add_(indep), self.add_(dep))
    }
    fn numerical_expected(&self, f: &Poly) -> Error {
        Error::Polynomial(format!(
            "DomainError: Numerical domain expected, got {}",
            f.dom.name()
        ))
    }
}
