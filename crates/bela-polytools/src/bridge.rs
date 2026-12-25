//! Expressions and the domains of `bela-polys`: generators, `K.from_sympy`
//! and `K.to_sympy`, `PolyRing.from_expr`, and the parts of `sring`. Used
//! by the bindings of SymPy's low-level polynomial modules
//! (`densebasic`, `rings`, `fields`, ...).
#[allow(unused_imports)]
use crate::prelude::*;

use num_rational::BigRational;
use num_traits::{One as _, Zero as _};
use std::sync::Arc;
use bela_polys::domain::{Coef, Dom, PResult, PolyError};
use bela_polys::ex::ExElem;
use bela_polys::fields::SFrac;
use bela_polys::rings::{Gen, PolyRing, SPoly};

use crate::display::to_str;
use crate::expr::{Context, Expr, Node};
use crate::number::{Integer, Number};
use crate::poly as bp;

/// An expression as a ring generator.
pub fn expr_gen(e: &Expr) -> Gen {
    bp::expr_gen(e)
}

/// The expression of a ring generator.
pub fn gen_expr(g: &Gen) -> Expr {
    bp::gen_expr(g)
}

/// `K.to_sympy(a)`.
pub fn to_sympy(c: &Context, a: &Coef) -> Expr {
    bp::coef_to_expr(c, a)
}

/// The `EX` domain.
pub fn ex_domain(c: &Context) -> Dom {
    c.ex_domain()
}

/// `EX(e)`: an expression as an element of `EX`, as is.
pub fn ex_elem(e: &Expr) -> ExElem {
    bp::ex_elem(e.clone())
}

/// The expression of an element of `EX`.
pub fn ex_expr(a: &ExElem) -> Expr {
    bp::ex_expr(a)
}

fn coercion(e: &Expr, k: &Dom) -> PolyError {
    PolyError::Other(format!(
        "CoercionFailed: expected an element of {}, got {}",
        k.name(),
        to_str(e)
    ))
}

/// `K.from_sympy(e)`, with SymPy's `CoercionFailed` as an error whose
/// message starts `"CoercionFailed: "`.
pub fn from_sympy(e: &Expr, k: &Dom) -> PResult<Coef> {
    let c = e.context();
    let rational = |e: &Expr| match e.as_number() {
        Some(Number::Integer(i)) => Some(BigRational::from_integer(i.to_big())),
        Some(Number::Rational(q)) => Some(BigRational::new(q.numer().to_big(), q.denom().to_big())),
        _ => None,
    };
    match k {
        Dom::ZZ => match e.as_number() {
            Some(Number::Integer(i)) => Ok(Coef::Int(i.to_big())),
            Some(n @ Number::Float(_)) => match n.to_big_rational() {
                Some(q) if q.denom().is_one() => Ok(Coef::Int(q.to_integer())),
                _ => Err(coercion(e, k)),
            },
            _ => Err(coercion(e, k)),
        },
        Dom::QQ => match rational(e) {
            Some(q) => Ok(Coef::Rat(q)),
            // `QQ.from_RealField(RR.from_sympy(a))`: the rational the float
            // approximates.
            None if matches!(e.as_number(), Some(Number::Float(_))) => {
                let r = bp::float_from_sympy(e, 53, false).ok_or_else(|| coercion(e, k))?;
                k.convert_from(&r, &Dom::RR(53))
            }
            None => Err(coercion(e, k)),
        },
        Dom::EX(_) => Ok(Coef::Ex(ex_elem(e))),
        Dom::FF(..) => match rational(e) {
            Some(q) if q.denom().is_one() => Ok(k.from_int(q.to_integer())),
            Some(q) => k.convert_from(&Coef::Rat(q), &Dom::QQ),
            None => Err(coercion(e, k)),
        },
        Dom::RR(p) => bp::float_from_sympy(e, *p, false).ok_or_else(|| coercion(e, k)),
        Dom::CC(p) => bp::float_from_sympy(e, *p, true).ok_or_else(|| coercion(e, k)),
        Dom::ZZ_I | Dom::QQ_I => {
            let (x, y) = match e.as_number() {
                Some(_) => (e.clone(), c.zero()),
                None => {
                    let (x, y) = c.pure_complex(e).ok_or_else(|| coercion(e, k))?;
                    (x.expr(&c), y.expr(&c))
                }
            };
            let (x, y) = (
                rational(&x).ok_or_else(|| coercion(e, k))?,
                rational(&y).ok_or_else(|| coercion(e, k))?,
            );
            if *k == Dom::ZZ_I {
                if !x.denom().is_one() || !y.denom().is_one() {
                    return Err(coercion(e, k));
                }
                Ok(Coef::GInt(Box::new((x.to_integer(), y.to_integer()))))
            } else {
                Ok(Coef::GRat(Box::new((x, y))))
            }
        }
        Dom::Poly(r) => ring_from_expr(e, r)
            .map(|p| Coef::Poly(Arc::new(p)))
            .or_else(|_| match c.domain_from_sympy(e, k) {
                Ok(value) if bela_polys::domain::wide::is_wide(&value) => Ok(value),
                _ => Err(coercion(e, k)),
            }),
        Dom::Frac(r) => field_from_expr(e, r)
            .map(|f| Coef::Frac(Arc::new(f)))
            .or_else(|_| match c.domain_from_sympy(e, k) {
                Ok(value) if bela_polys::domain::wide::is_wide(&value) => Ok(value),
                _ => Err(coercion(e, k)),
            }),
        Dom::Alg(_) | Dom::EXRAW(_) => c.domain_from_sympy(e, k).map_err(|_| coercion(e, k)),
        Dom::FinExt(x) => {
            let ring = PolyRing::new(vec![x.symbol.clone()], x.dom.clone());
            let p = ring_from_expr(e, &ring).map_err(|_| coercion(e, k))?;
            bela_polys::finext::convert_into(x, &Coef::Poly(Arc::new(p)), &Dom::Poly(ring))
        }
        Dom::Agca(r) => agca_from_sympy(e, k, r),
    }
}

/// `from_sympy` of the old rings: `dict_from_basic` in the generators (of
/// the numerator and denominator for the local rings and the fraction
/// field), and the representative for a quotient ring.
pub fn agca_from_sympy(e: &Expr, k: &Dom, r: &bela_polys::agca::AgcaRing) -> PResult<Coef> {
    use bela_polys::agca::AgcaRing;
    match r {
        AgcaRing::Global(o) => {
            // Old PolynomialRing.from_sympy uses dict_from_basic, not the
            // PolyRing rebuild protocol: translate polynomial parse errors and
            // the ground domain's from_sympy error for each coefficient.
            let c = e.context();
            let gens = o.ring.symbols.iter().map(gen_expr).collect::<Vec<_>>();
            let (terms, _) =
                parallel_dict(&c, std::slice::from_ref(e), &gens, &CoeffMode::Greedy, true)
                    .map_err(|error| match error {
                        crate::Error::Polynomial(_) => PolyError::Other(format!(
                            "CoercionFailed: Cannot convert {} to type {}",
                            to_str(e),
                            k.name()
                        )),
                        crate::Error::Unsupported(ref message)
                            if message.starts_with("polynomial algorithm failed: ") =>
                        {
                            PolyError::Other(format!(
                                "CoercionFailed: Cannot convert {} to type {}",
                                to_str(e),
                                k.name()
                            ))
                        }
                        error => agca_core_error(error),
                    })?;
            let mut polynomial = SPoly::zero(&o.ring);
            for (monomial, coefficient) in &terms[0] {
                let monomial = monomial
                    .iter()
                    .map(|n| {
                        use num_traits::ToPrimitive;
                        n.to_big().to_usize().ok_or(PolyError::Memory)
                    })
                    .collect::<PResult<Vec<_>>>()?;
                let coefficient = c
                    .domain_from_sympy(coefficient, &o.ring.dom)
                    .map_err(agca_core_error)?;
                polynomial.iadd_term(monomial, coefficient);
            }
            Ok(Coef::Poly(Arc::new(polynomial)))
        }
        AgcaRing::Frac(o) => field_from_expr(e, &o.ring)
            .map(|f| Coef::Frac(Arc::new(f)))
            .map_err(|_| coercion(e, k)),
        AgcaRing::Local(o) => {
            let f = field_from_expr(e, &o.ring).map_err(|_| coercion(e, k))?;
            r.local_new(o, f)
        }
        AgcaRing::Quot(q) => {
            let b = from_sympy(e, &q.base)?;
            r.quot_new(q, b)
        }
    }
}

fn agca_core_error(error: crate::Error) -> PolyError {
    match error {
        crate::Error::Polynomial(message) => PolyError::Other(message),
        crate::Error::Type(message) => PolyError::Type(message),
        crate::Error::Memory => PolyError::Memory,
        crate::Error::Overflow(message) => PolyError::Overflow(message),
        error => PolyError::Other(error.to_string()),
    }
}

fn int_exp(x: &Expr) -> Option<i64> {
    match x.as_number() {
        Some(Number::Integer(i)) => i.to_i64(),
        _ => None,
    }
}

/// `ring._rebuild_expr(e)`: the generators map to the ring's generators,
/// sums, products and integer powers above one are rebuilt, and anything
/// else must be a ground element.
pub fn ring_from_expr(e: &Expr, ring: &Arc<PolyRing>) -> PResult<SPoly> {
    let c = e.context();
    if let Some(i) = ring.symbols.iter().position(|g| gen_expr(g) == *e) {
        return Ok(SPoly::generator(ring, i));
    }
    match e.node() {
        Node::Add(_) => {
            let mut acc = SPoly::zero(ring);
            for a in c.make_add_args(e) {
                // Consume each converted summand instead of copying the
                // accumulated polynomial on every addition. Preserve summand
                // and coefficient-operation order for all domains.
                for (m, coefficient) in ring_from_expr(&a, ring)?.terms {
                    acc.iadd_term(m, coefficient);
                }
            }
            return Ok(acc);
        }
        Node::Mul(_) => {
            let mut acc = SPoly::one(ring);
            for a in c.make_mul_args(e) {
                acc = acc.mul(&ring_from_expr(&a, ring)?);
            }
            return Ok(acc);
        }
        _ => {}
    }
    let (b, x) = c.as_base_exp(e);
    if let Some(n) = int_exp(&x).filter(|&n| n > 1) {
        return Ok(ring_from_expr(&b, ring)?.pow(n as usize));
    }
    Ok(SPoly::ground(ring, from_sympy(e, &ring.dom)?))
}

/// `field._rebuild_expr(e)`: as for rings, with quotients and integer
/// powers (also of generators that are powers themselves, `x**(1/3)` or
/// `exp(x)`), reciprocals of generators, and ground elements from the
/// ground domain's field when the domain is a ring.
pub fn field_from_expr(e: &Expr, ring: &Arc<PolyRing>) -> PResult<SFrac> {
    let c = e.context();
    let gens: Vec<Expr> = ring.symbols.iter().map(gen_expr).collect();
    let powers: Vec<(usize, Expr, Expr)> = gens
        .iter()
        .enumerate()
        .filter(|(_, g)| matches!(g.node(), Node::Pow(_) | Node::Func(crate::Func::Exp, _)))
        .map(|(i, g)| {
            let (b, x) = c.as_base_exp(g);
            (i, b, x)
        })
        .collect();
    rebuild_frac(e, ring, &gens, &powers)
}

fn gen_frac(ring: &Arc<PolyRing>, i: usize) -> PResult<SFrac> {
    SFrac::from_poly(SPoly::generator(ring, i))
}

fn frac_pow(base: SFrac, n: i64) -> PResult<SFrac> {
    let p = base.pow(n.unsigned_abs() as usize);
    if n < 0 {
        SFrac::one(&base.ring).div(&p)
    } else {
        Ok(p)
    }
}

fn rebuild_frac(
    e: &Expr,
    ring: &Arc<PolyRing>,
    gens: &[Expr],
    powers: &[(usize, Expr, Expr)],
) -> PResult<SFrac> {
    let c = e.context();
    if let Some(i) = gens.iter().position(|g| g == e) {
        return gen_frac(ring, i);
    }
    match e.node() {
        Node::Add(_) => {
            let mut acc = SFrac::zero(ring);
            for a in c.make_add_args(e) {
                acc = acc.add(&rebuild_frac(&a, ring, gens, powers)?)?;
            }
            return Ok(acc);
        }
        Node::Mul(_) => {
            let mut acc = SFrac::one(ring);
            for a in c.make_mul_args(e) {
                acc = acc.mul(&rebuild_frac(&a, ring, gens, powers)?)?;
            }
            return Ok(acc);
        }
        Node::Pow(_) | Node::Func(crate::Func::Exp, _) | Node::Special(crate::Special::E) => {
            let (b, x) = c.as_base_exp(e);
            for (i, bg, eg) in powers {
                if *bg == b {
                    if let Some(n) = int_exp(&c.div_(&x, eg)) {
                        return frac_pow(gen_frac(ring, *i)?, n);
                    }
                }
            }
            if let Some(n) = int_exp(&x).filter(|&n| n != 1) {
                return frac_pow(rebuild_frac(&b, ring, gens, powers)?, n);
            }
        }
        _ => {
            let inv = c.div_(&c.one(), e);
            if let Some(i) = gens.iter().position(|g| *g == inv) {
                return SFrac::one(ring).div(&gen_frac(ring, i)?);
            }
        }
    }
    let k = &ring.dom;
    let a = match from_sympy(e, k) {
        Ok(a) => a,
        Err(err) if !k.is_field() && k.has_assoc_field() => {
            let f = k.get_field();
            let a = from_sympy(e, &f).map_err(|_| err)?;
            let (n, d) = (f.numer(&a), f.denom(&a));
            let (n, d) = (k.convert_from(&n, &f)?, k.convert_from(&d, &f)?);
            return SFrac::new(SPoly::ground(ring, n), SPoly::ground(ring, d));
        }
        Err(err) => return Err(err),
    };
    SFrac::ground(ring, a)
}

/// The generators and terms of `sring(exprs, *gens)`: the expressions'
/// dictionaries (with the generators found when none are given) and the
/// coefficients' domain (`construct_domain` with `field`), or `domain` when
/// given.
#[allow(clippy::type_complexity)]
pub fn sring_parts(
    c: &Context,
    exprs: &[Expr],
    gens: &[Expr],
    field: bool,
    domain: Option<&Dom>,
) -> crate::Result<(Vec<Expr>, Dom, Vec<Vec<(Vec<usize>, Coef)>>)> {
    let exprs: Vec<Expr> = exprs.iter().map(|e| c.expand_(e)).collect();
    let (reps, gens) = if gens.is_empty() {
        c.parallel_dict_no_gens(&exprs)
    } else {
        (c.parallel_dict_if_gens_dense(&exprs, gens)?, gens.to_vec())
    };
    let all: Vec<Expr> = reps
        .iter()
        .flat_map(|r| r.iter().map(|(_, c)| c.clone()))
        .collect();
    let (dom, coeffs) = match domain {
        Some(k) => {
            let cs = all
                .iter()
                .map(|e| from_sympy(e, k))
                .collect::<PResult<Vec<_>>>()
                .map_err(bp::poly_err)?;
            (k.clone(), cs)
        }
        None => c.construct_domain_opt(&all, field, None)?,
    };
    let mut it = coeffs.into_iter();
    let polys = reps
        .into_iter()
        .map(|rep| {
            rep.into_iter()
                .map(|(m, _)| (bp::monom_usize(&m), it.next().unwrap()))
                .filter(|(_, c)| !c.is_zero())
                .collect()
        })
        .collect();
    Ok((gens, dom, polys))
}

/// [`sring_parts`] under the polynomial options (`sring(exprs, *gens,
/// **options)`: `extension`, `greedy`, the generators' order, ...).
#[allow(clippy::type_complexity)]
pub fn sring_parts_opts(
    c: &Context,
    exprs: &[Expr],
    opts: &crate::options::PolyOpts,
) -> crate::Result<(Vec<Expr>, Dom, Vec<Vec<(Vec<usize>, Coef)>>)> {
    let exprs: Vec<Expr> = if opts.expand {
        exprs.iter().map(|e| c.expand_(e)).collect()
    } else {
        exprs.to_vec()
    };
    let (reps, gens) = c.dicts_opts(&exprs, opts)?;
    let all: Vec<Expr> = reps
        .iter()
        .flat_map(|r| r.iter().map(|(_, c)| c.clone()))
        .collect();
    let (dom, coeffs) = c.construct_domain_opts(&all, opts)?;
    let mut it = coeffs.into_iter();
    let polys = reps
        .into_iter()
        .map(|rep| {
            rep.into_iter()
                .map(|(m, _)| (bp::monom_usize(&m), it.next().unwrap()))
                .filter(|(_, c)| !c.is_zero())
                .collect()
        })
        .collect();
    Ok((gens, dom, polys))
}

/// `Integer(n)` as an expression.
pub fn int_expr(c: &Context, n: &num_bigint::BigInt) -> Expr {
    c.number(Number::Integer(Integer::from(n.clone())))
}

/// Whether `e` is the integer zero.
pub fn is_zero_expr(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(i)) if i.to_big().is_zero())
}

/// `expr_from_dict(f.as_expr_dict(), *gens)`: a polynomial's expression in
/// the given generators, its terms in the ring's order.
pub fn poly_as_expr(p: &SPoly, gens: &[Expr]) -> Expr {
    // Generators can belong to an independent session (not the bindings'
    // global context), notably algebraic-field converter dummies.
    let context = gens
        .first()
        .map(Expr::context)
        .unwrap_or_else(|| crate::Context::global().clone());
    let c = &context;
    let terms = p
        .ordered_terms()
        .into_iter()
        .map(|(m, k)| {
            let mut t = vec![crate::poly::dom_coef_to_expr(c, &k, &p.ring.dom)];
            for (g, &e) in gens.iter().zip(&m) {
                if e != 0 {
                    t.push(c.pow_(g, &c.int(e as i64)));
                }
            }
            c.mul_(t)
        })
        .collect();
    c.add_(terms)
}

/// A sparse polynomial's expression without narrowing its monomials.
pub fn big_poly_as_expr(p: &bela_polys::rings::big::BigPoly, gens: &[Expr]) -> Expr {
    let context = gens
        .first()
        .map(Expr::context)
        .unwrap_or_else(|| crate::Context::global().clone());
    let c = &context;
    let terms = p
        .ordered_terms()
        .into_iter()
        .map(|(m, k)| {
            let mut factors = vec![bp::dom_coef_to_expr(c, &k, &p.ring.dom)];
            for (g, exponent) in gens.iter().zip(m) {
                if !exponent.is_zero() {
                    factors.push(c.pow_(g, &c.integer(Integer::from_big(exponent))));
                }
            }
            c.mul_(factors)
        })
        .collect();
    c.add_(terms)
}

/// `b**e`.
pub fn pow_expr(b: &Expr, e: &Expr) -> Expr {
    b.context().pow_(b, e)
}

/// Which factors `dict_from_expr` takes as coefficients (SymPy's
/// `_is_coeff` for the options): besides the numbers, `I` (the default,
/// `greedy`), every number (`greedy=False`), the algebraic numbers
/// (`extension=True`), or the elements of a domain.
pub enum CoeffMode {
    Greedy,
    Number,
    Algebraic,
    Domain(Dom),
}

/// The terms of each expression (`_parallel_dict_from_expr`, after
/// expansion): `(monomial, coefficient)` pairs and the generators, found
/// when none are given.
#[allow(clippy::type_complexity)]
pub fn parallel_dict(
    c: &Context,
    exprs: &[Expr],
    gens: &[Expr],
    mode: &CoeffMode,
    expand: bool,
) -> crate::Result<(Vec<Vec<(Vec<Integer>, Expr)>>, Vec<Expr>)> {
    let exprs: Vec<Expr> = exprs
        .iter()
        .map(|e| if expand { c.poly_expand(e) } else { e.clone() })
        .collect();
    c.poly_nc_exprs(&exprs)?;
    if !gens.is_empty() {
        return Ok((c.parallel_dict_if_gens_dense(&exprs, gens)?, gens.to_vec()));
    }
    Ok(c.parallel_dict_no_gens_with(&exprs, &|f| mode.is_coeff(f)))
}

impl CoeffMode {
    /// Whether `f` (a factor of a term, or the product of a term's
    /// symbol-free factors) is a coefficient rather than a generator.
    /// Under `extension=True` only numbers count: an algebraic symbol
    /// (`Symbol('t', algebraic=True)`) has no minimal polynomial, so it is
    /// a generator.
    pub fn is_coeff(&self, f: &Expr) -> bool {
        match self {
            CoeffMode::Greedy => matches!(f.node(), Node::Special(crate::Special::ImaginaryUnit)),
            CoeffMode::Number => crate::assume::is_number(f),
            CoeffMode::Algebraic => {
                crate::assume::is_number(f)
                    && crate::assume::ask(f, crate::assume::Fact::Algebraic) == Some(true)
            }
            // `factor in opt.domain`
            CoeffMode::Domain(k) => {
                !crate::options::construct::not_a_coeff(f) && from_sympy(f, k).is_ok()
            }
        }
    }
}

/// `_gens_order[name]`: the rank `_sort_gens` gives a one-letter name.
pub fn gens_rank(name: &str) -> Option<i64> {
    bp::gens_order(name)
}

/// `construct_domain(coeffs, field=field, composite=composite)`.
pub fn construct_domain(
    c: &Context,
    coeffs: &[Expr],
    field: bool,
    composite: Option<bool>,
) -> crate::Result<(Dom, Vec<Coef>)> {
    c.construct_domain_opt(coeffs, field, composite)
}

#[cfg(test)]
#[path = "bridge/context_tests.rs"]
mod context_tests;
