//! The expression side of SymPy's ground domains (`sympy/polys/domains/`):
//! converting elements to and from expressions where that needs more than
//! `bela-polys` knows (algebraic numbers).
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use bela_polys::anp::{AlgDom, Anp};
use bela_polys::domain::{Coef, Dom};
use bela_polys::ex::ExElem;
use bela_polys::rings::Gen;
use num_rational::BigRational;
use num_traits::Zero as _;

use crate::expr::{Context, Expr};
use crate::poly::{coef_to_expr, ex_expr};

/// The generator of an algebraic field as an expression (`K.ext.as_expr()`).
pub fn alg_gen_expr(k: &AlgDom) -> Expr {
    ex_expr(&k.generator)
}

/// `_make_converter(K)`: the algebraic terms of the expanded powers of
/// the generator and, per term, its rational coefficient in each power.
struct Converter {
    algebraics: Vec<Expr>,
    matrix: Vec<Vec<BigRational>>,
}

type ConverterCache = HashMap<AlgDom, Arc<Converter>>;
static CONVERTERS: Mutex<Option<ConverterCache>> = Mutex::new(None);

/// The powers `1, ext, ..., ext**(n-1)` of the generator, expanded. A sum
/// of algebraic numbers (a primitive element) has its powers reduced by
/// the minimal polynomials of its terms before they become expressions.
fn generator_powers(c: &Context, k: &AlgDom) -> Vec<Expr> {
    let g = alg_gen_expr(k);
    let n = k.degree();
    if !matches!(g.node(), crate::expr::Node::Add(_)) {
        let mut powers = vec![c.one()];
        for i in 1..n {
            let p = c.pow_(&g, &c.int(i as i64));
            powers.push(c.expand(&p).unwrap_or(p));
        }
        return powers;
    }
    match reduced_powers(c, &g, n) {
        Ok(powers) => powers
            .into_iter()
            .map(|p| c.expand(&p).unwrap_or(p))
            .collect(),
        Err(_) => (0..n)
            .map(|i| {
                let p = c.pow_(&g, &c.int(i as i64));
                c.expand(&p).unwrap_or(p)
            })
            .collect(),
    }
}

/// The `ext.is_Add` branch of `_make_converter`: `ext` as a linear
/// combination of `a_i` standing for its terms, its powers reduced modulo
/// the `a_i`'s minimal polynomials, then the terms put back.
fn reduced_powers(c: &Context, ext: &Expr, n: usize) -> crate::Result<Vec<Expr>> {
    use crate::bridge::{expr_gen, poly_as_expr, ring_from_expr};
    use bela_polys::rings::{PolyRing, SPoly};
    let terms: Vec<(Expr, Expr)> = c
        .make_add_args(ext)
        .iter()
        .map(|t| {
            let (coeff, rest) = c.as_coeff_mul(t);
            (rest, coeff.expr(c))
        })
        .collect();
    let syms = (0..terms.len())
        .map(|i| c.dummy(Some(&format!("a{i}")), &[], None))
        .collect::<crate::Result<Vec<_>>>()?;
    let ring = PolyRing::new(syms.iter().map(expr_gen).collect(), Dom::QQ);
    let lin = c.add_(
        terms
            .iter()
            .zip(&syms)
            .map(|((_, k), s)| c.mul_(vec![k.clone(), s.clone()]))
            .collect(),
    );
    let fail = |_| crate::Error::Unsupported("reduce the powers of the generator".into());
    let ext_poly = ring_from_expr(&lin, &ring).map_err(fail)?;
    let mut minpolys = vec![];
    for ((g, _), s) in terms.iter().zip(&syms) {
        let (m, _) = c.minimal_polynomial(g, Some(s), true, None)?;
        minpolys.push(ring_from_expr(&m, &ring).map_err(fail)?);
    }
    let mut powers = vec![SPoly::one(&ring), ext_poly.clone()];
    for _ in 2..n {
        let next = powers
            .last()
            .unwrap()
            .mul(&ext_poly)
            .rem_many(&minpolys)
            .map_err(fail)?;
        powers.push(next);
    }
    powers.truncate(n.max(1));
    let back: crate::hash::ExprMap<Expr> = syms
        .iter()
        .cloned()
        .zip(terms.iter().map(|(g, _)| g.clone()))
        .collect();
    Ok(powers
        .iter()
        .map(|p| c.xreplace_one(&poly_as_expr(p, &syms), &back))
        .collect())
}

fn make_converter(c: &Context, k: &AlgDom) -> Converter {
    let powers = generator_powers(c, k);
    let mut algebraics: Vec<Expr> = vec![];
    let mut matrix: Vec<Vec<BigRational>> = vec![];
    for (j, p) in powers.iter().enumerate() {
        for t in c.make_add_args(p) {
            let (coeff, rest) = c.as_coeff_mul(&t);
            let q = coeff_rational(&coeff.expr(c));
            let i = match algebraics.iter().position(|x| *x == rest) {
                Some(i) => i,
                None => {
                    algebraics.push(rest);
                    matrix.push(vec![BigRational::zero(); powers.len()]);
                    algebraics.len() - 1
                }
            };
            matrix[i][j] = q;
        }
    }
    Converter { algebraics, matrix }
}

/// The field's converter, made once per field (as SymPy keeps it on the
/// domain).
fn converter(c: &Context, k: &AlgDom) -> Arc<Converter> {
    let mut cache = CONVERTERS.lock().unwrap();
    let map = cache.get_or_insert_with(HashMap::new);
    if let Some(conv) = map.get(k) {
        if conv.algebraics.iter().all(|e| c.owns(e)) {
            return conv.clone();
        }
    }
    drop(cache);
    let conv = Arc::new(make_converter(c, k));
    CONVERTERS
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(k.clone(), conv.clone());
    conv
}

/// `AlgebraicField.to_sympy(a)`: the coefficients of `a` through the
/// field's converter, a sum of rational multiples of algebraic terms.
pub(crate) fn alg_to_sympy(c: &Context, a: &Anp, k: &AlgDom) -> Expr {
    let conv = converter(c, k);
    let ai: Vec<&BigRational> = a.iter().rev().collect();
    let terms = conv
        .algebraics
        .iter()
        .zip(&conv.matrix)
        .map(|(alg, row)| {
            let s: BigRational = row.iter().zip(&ai).map(|(m, x)| m * *x).sum();
            c.mul_(vec![coef_to_expr(c, &Coef::Rat(s)), alg.clone()])
        })
        .collect();
    c.add_(terms)
}

fn coeff_rational(e: &Expr) -> BigRational {
    match e.as_number() {
        Some(crate::number::Number::Integer(i)) => BigRational::from_integer(i.to_big()),
        Some(crate::number::Number::Rational(q)) => {
            BigRational::new(q.numer().to_big(), q.denom().to_big())
        }
        _ => BigRational::zero(),
    }
}

/// `K([...] of to_number_field(a, K.ext).native_coeffs())`: `a` as an
/// element of the field, or `None` when it isn't one.
pub(crate) fn alg_from_sympy(c: &Context, a: &Expr, k: &AlgDom) -> Option<Coef> {
    let theta = c.field_algnum(k);
    let an = c
        .nf_to_number_field(std::slice::from_ref(a), Some(theta), None)
        .ok()?;
    Some(Coef::Alg(std::sync::Arc::new(an.rep)))
}

/// The public face of the domain conversions, for the bindings.
///
/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DomainsContext {
    /// `EX` over this context.
    fn domain_ex(&self) -> Dom;
    /// `EXRAW` over this context.
    fn domain_exraw(&self) -> Dom;
    /// `K.from_sympy(a)`.
    fn domain_from_sympy(&self, a: &Expr, k: &Dom) -> crate::Result<Coef>;
    /// `construct_domain(coeffs, field=field, composite=composite)`.
    fn domain_construct(
        &self,
        coeffs: &[Expr],
        field: bool,
        composite: Option<bool>,
    ) -> crate::Result<(Dom, Vec<Coef>)>;
    /// `K0.unify(K1, symbols)`, algebraic fields (and the Gaussian
    /// domains with them) unified in the field of a primitive element of
    /// both extensions.
    fn domain_unify(
        &self,
        k0: &Dom,
        k1: &Dom,
        symbols: Option<&[Gen]>,
    ) -> bela_polys::domain::PResult<Dom>;
    /// The algebraic field of the extensions of `k0` and `k1` (`QQ<I>` for
    /// a Gaussian domain).
    fn unify_algebraic(&self, k0: &Dom, k1: &Dom) -> bela_polys::domain::PResult<Dom>;
    /// `K1.convert_from(a, K0)`; into or out of an algebraic field whose
    /// conversion needs the host, through the expression
    /// (`K1.from_sympy(K0.to_sympy(a))`).
    fn domain_convert(&self, a: &Coef, k0: &Dom, k1: &Dom) -> bela_polys::domain::PResult<Coef>;
    /// `K.to_sympy(a)`.
    fn domain_to_sympy(&self, a: &Coef, k: &Dom) -> Expr;
    /// The expression of an `EX` element.
    fn ex_elem_expr(&self, a: &ExElem) -> Expr;
    /// An `EX` element of an expression, unsimplified.
    fn expr_ex_elem(&self, e: Expr) -> ExElem;
    /// A polynomial ring generator of an expression.
    fn expr_gen(&self, e: &Expr) -> Gen;
    /// The expression of a polynomial ring generator.
    fn gen_expr(&self, g: &Gen) -> Expr;
}

impl DomainsContext for crate::Context {
    fn domain_ex(&self) -> Dom {
        self.ex_domain()
    }
    fn domain_exraw(&self) -> Dom {
        match self.ex_domain() {
            Dom::EX(d) => Dom::EXRAW(d),
            _ => unreachable!("EX"),
        }
    }
    fn domain_from_sympy(&self, a: &Expr, k: &Dom) -> crate::Result<Coef> {
        self.sympy_to_coef(a, k)
    }
    fn domain_construct(
        &self,
        coeffs: &[Expr],
        field: bool,
        composite: Option<bool>,
    ) -> crate::Result<(Dom, Vec<Coef>)> {
        self.construct_domain_opt(coeffs, field, composite)
    }
    fn domain_unify(
        &self,
        k0: &Dom,
        k1: &Dom,
        symbols: Option<&[Gen]>,
    ) -> bela_polys::domain::PResult<Dom> {
        k0.unify_with(k1, symbols, &|k0: &Dom, k1: &Dom| {
            self.unify_algebraic(k0, k1)
        })
    }
    fn unify_algebraic(&self, k0: &Dom, k1: &Dom) -> bela_polys::domain::PResult<Dom> {
        let orig = |k: &Dom| -> Vec<Expr> {
            match k {
                Dom::Alg(a) => self.field_orig_ext(a),
                _ => vec![self.special(crate::expr::Special::ImaginaryUnit)],
            }
        };
        let gens = self.nf_unify_gens(&orig(k0), &orig(k1));
        self.nf_algebraic_field(&gens, None)
            .map(Dom::Alg)
            .map_err(|e| {
                bela_polys::domain::PolyError::Other(format!(
                    "Cannot unify {} with {}: {e}",
                    k0.name(),
                    k1.name()
                ))
            })
    }
    fn domain_convert(&self, a: &Coef, k0: &Dom, k1: &Dom) -> bela_polys::domain::PResult<Coef> {
        match k1.convert_from(a, k0) {
            Err(e) if matches!(k0, Dom::Alg(_)) || matches!(k1, Dom::Alg(_)) => {
                let x = crate::poly::dom_coef_to_expr(self, a, k0);
                self.sympy_to_coef(&x, k1).map_err(|_| e)
            }
            r => r,
        }
    }
    fn domain_to_sympy(&self, a: &Coef, k: &Dom) -> Expr {
        crate::poly::dom_coef_to_expr(self, a, k)
    }
    fn ex_elem_expr(&self, a: &ExElem) -> Expr {
        ex_expr(a)
    }
    fn expr_ex_elem(&self, e: Expr) -> ExElem {
        crate::poly::ex_elem(e)
    }
    fn expr_gen(&self, e: &Expr) -> Gen {
        crate::poly::expr_gen(e)
    }
    fn gen_expr(&self, g: &Gen) -> Expr {
        crate::poly::gen_expr(g)
    }
}
