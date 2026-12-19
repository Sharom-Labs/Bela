//! `rs_series(expr, a, prec)`: the series of an expression in `a`, from
//! the series of its parts in rings whose generators are the expression's
//! non-numeric factors (SymPy's `sring(expr, series=True)`), with
//! rational exponents: SymPy's `PolyElement`s with rational monomials,
//! here [`RsPoly`].
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use num_traits::{One as _, Zero as _};
use bela_polys::domain::{Coef, Dom, PResult, PolyError};
use bela_polys::puiseux::{PuiseuxPoly, Q, QMonom};
use bela_polys::rings::{Gen, PolyRing};

use super::basic::{rs_pow, rs_pow_rational, rs_trunc};
use super::elementary::{rs_atan, rs_exp, rs_log};
use super::series::{Series, puiseux_as_expr};
use super::trig::{rs_cos, rs_cosh, rs_sin, rs_sinh, rs_tan, rs_tanh};
use crate::bridge::{expr_gen, from_sympy, ring_from_expr};
use crate::expr::{Expr, Node};
use crate::number::Number;

/// A series of `rs_series`: a polynomial with rational exponents whose
/// ring takes more generators (SymPy's `PolyElement`, with `R.add_gens`).
#[derive(Clone, PartialEq, Debug)]
pub struct RsPoly(PuiseuxPoly);

/// Public polynomial data, not a Puiseux parent. Rational and negative powers
/// remain legal dictionary keys; converting to `SPoly` would lose them.
pub struct SeriesPolynomial {
    pub ring: Arc<PolyRing>,
    pub terms: Vec<(Vec<SeriesExponent>, Coef)>,
}

#[derive(Debug, PartialEq)]
pub enum SeriesExponent {
    /// The zero monomial starts as a tuple of builtin integer zeros.
    Zero,
    /// Nonzero powers originate in the expression's symbolic exponents.
    Symbolic(Number),
}

impl Series for RsPoly {
    fn rational_exponents(&self) -> bool {
        true
    }
    fn ring(&self) -> &Arc<PolyRing> {
        &self.0.ring
    }
    fn from_qterms(&self, terms: Vec<(QMonom, Coef)>) -> PResult<Self> {
        Ok(RsPoly(PuiseuxPoly::from_terms(&self.0.ring, terms)))
    }
    fn qterms(&self) -> PResult<Vec<(QMonom, Coef)>> {
        Ok(self.0.ordered_terms())
    }
    fn zero(&self) -> Self {
        RsPoly(PuiseuxPoly::zero(&self.0.ring))
    }
    fn one(&self) -> Self {
        RsPoly(PuiseuxPoly::one(&self.0.ring))
    }
    fn ground(&self, c: Coef) -> Self {
        RsPoly(PuiseuxPoly::ground(&self.0.ring, c))
    }
    fn generator(&self, i: usize) -> Self {
        RsPoly(PuiseuxPoly::generator(&self.0.ring, i))
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn is_zero(&self) -> bool {
        self.0.is_zero()
    }
    fn is_one(&self) -> bool {
        self.0.is_one()
    }
    fn zm_coeff(&self) -> Option<Coef> {
        self.0.terms.get(&self.0.zero_monom()).cloned()
    }
    fn neg(&self) -> Self {
        RsPoly(self.0.neg())
    }
    fn add(&self, o: &Self) -> Self {
        RsPoly(self.0.add(&o.0))
    }
    fn sub(&self, o: &Self) -> Self {
        RsPoly(self.0.sub(&o.0))
    }
    fn mul(&self, o: &Self) -> Self {
        RsPoly(self.0.mul(&o.0))
    }
    fn mul_ground(&self, c: &Coef) -> Self {
        RsPoly(self.0.mul_ground(c))
    }
    fn quo_ground(&self, c: &Coef) -> PResult<Self> {
        Ok(RsPoly(self.0.quo_ground(c)?))
    }
    fn pow(&self, n: usize) -> Self {
        RsPoly(self.0.pow_pint(n))
    }
    fn diff_in(&self, i: usize) -> PResult<Self> {
        Ok(RsPoly(self.0.diff(i)?))
    }
    fn as_expr(&self) -> Expr {
        puiseux_as_expr(&self.0)
    }
    fn from_expr(&self, e: &Expr) -> PResult<Self> {
        elem(&self.0.ring, e)
    }
    fn add_gens(&self, gens: &[Gen]) -> PResult<Self> {
        self.set_ring(&compose(&self.0.ring, gens))
    }
}

impl RsPoly {
    /// Publish the owner-selected PolyElement family without exposing the
    /// internal Puiseux arithmetic representation to an adapter.
    pub fn into_polynomial(self) -> SeriesPolynomial {
        let terms = self
            .0
            .ordered_terms()
            .into_iter()
            .map(|(monomial, coefficient)| {
                let powers = monomial
                    .into_iter()
                    .map(|power| {
                        if power.is_zero() {
                            SeriesExponent::Zero
                        } else {
                            SeriesExponent::Symbolic(Number::from_big_rational(
                                num_rational::BigRational::new(
                                    (*power.numer()).into(),
                                    (*power.denom()).into(),
                                ),
                            ))
                        }
                    })
                    .collect();
                (powers, coefficient)
            })
            .collect();
        SeriesPolynomial {
            ring: self.0.ring,
            terms,
        }
    }

    fn set_ring(&self, ring: &Arc<PolyRing>) -> PResult<Self> {
        Ok(RsPoly(self.0.set_ring(ring)?))
    }

    /// `p.degree(x_i)`: the largest exponent of `x_i` (`None` for zero).
    fn degree(&self, i: usize) -> Option<Q> {
        self.0.terms.keys().map(|m| m[i]).max()
    }
}

fn not_implemented(what: &str) -> PolyError {
    PolyError::NotImplemented(what.into())
}

/// The ring with the generators `gens` added (`R.compose`, `R.add_gens`).
fn compose(ring: &Arc<PolyRing>, gens: &[Gen]) -> Arc<PolyRing> {
    let mut syms = ring.symbols.clone();
    for g in gens {
        if !syms.contains(g) {
            syms.push(g.clone());
        }
    }
    if syms.len() == ring.symbols.len() {
        return ring.clone();
    }
    PolyRing::with_order(syms, ring.dom.clone(), ring.order)
}

/// `R(expr)`: the expression rebuilt from the ring's generators.
fn elem(ring: &Arc<PolyRing>, e: &Expr) -> PResult<RsPoly> {
    ring_from_expr(e, ring)
        .map(|p| RsPoly(PuiseuxPoly::from_poly(&p)))
        .map_err(|_| {
            PolyError::Value(format!(
                "expected an expression convertible to a polynomial in {}",
                ring.name()
            ))
        })
}

/// The index of `a` in the ring.
fn index(ring: &Arc<PolyRing>, a: &Expr) -> PResult<usize> {
    let g = expr_gen(a);
    ring.symbols
        .iter()
        .position(|s| *s == g)
        .ok_or_else(|| PolyError::Value("tuple.index(x): x not in tuple".into()))
}

/// `decompose_power_rat(factor)`: `(base, exponent)` with a rational
/// exponent.
fn decompose_power_rat(e: &Expr) -> (Expr, Q) {
    let c = e.context();
    let (base, exp) = c.as_base_exp(e);
    match exp.as_number() {
        Some(Number::Integer(i)) => match i.to_i64() {
            Some(n) => (base, Q::from_integer(n)),
            None => (e.clone(), Q::one()),
        },
        Some(Number::Rational(r)) => match (r.numer().to_i64(), r.denom().to_i64()) {
            (Some(p), Some(q)) => (base, Q::new(p, q)),
            _ => (e.clone(), Q::one()),
        },
        Some(_) => (e.clone(), Q::one()),
        None => {
            let (k, tail) = c.as_coeff_mul_rational(&exp);
            let k = k.expr(&c);
            match k.as_number().and_then(|k| match k {
                Number::Integer(i) => i.to_i64().map(|n| (n, 1)),
                Number::Rational(r) => r.numer().to_i64().zip(r.denom().to_i64()),
                _ => None,
            }) {
                Some((-1, 1)) => (c.pow_(&base, &tail), Q::from_integer(-1)),
                Some((1, 1)) | None => (e.clone(), Q::one()),
                Some((p, q)) => {
                    let one_over_q = c.number(Number::from_big_rational(
                        num_rational::BigRational::new(1.into(), q.into()),
                    ));
                    let t = c.mul_(vec![one_over_q, tail]);
                    (c.pow_(&base, &t), Q::from_integer(p))
                }
            }
        }
    }
}

/// `sring(expr, domain=QQ, expand=False, series=True)`: the generators
/// (the non-numeric factors of the terms, a power's base) and the series.
fn sring(e: &Expr) -> PResult<RsPoly> {
    let c = e.context();
    let mut gens: Vec<Gen> = vec![];
    let mut terms: Vec<(Vec<(Gen, Q)>, Expr)> = vec![];
    for term in c.make_add_args(e) {
        let mut coeff = vec![];
        let mut elements: Vec<(Gen, Q)> = vec![];
        for factor in c.make_mul_args(&term) {
            if matches!(factor.node(), Node::Number(_)) {
                coeff.push(factor);
                continue;
            }
            let (base, exp) = decompose_power_rat(&factor);
            let g = expr_gen(&base);
            match elements.iter_mut().find(|(x, _)| *x == g) {
                Some((_, q)) => *q += exp,
                None => elements.push((g.clone(), exp)),
            }
            if !gens.contains(&g) {
                gens.push(g);
            }
        }
        terms.push((elements, c.mul_(coeff)));
    }
    let ring = PolyRing::new(gens, Dom::QQ);
    let mut out = vec![];
    for (elements, k) in terms {
        let mut m = vec![Q::zero(); ring.ngens()];
        for (g, q) in elements {
            let i = ring
                .symbols
                .iter()
                .position(|s| *s == g)
                .expect("a generator");
            m[i] += q;
        }
        out.push((m, from_sympy(&k, &Dom::QQ)?));
    }
    Ok(RsPoly(PuiseuxPoly::from_terms(&ring, out)))
}

/// The generators `sring(expr, expand=False, series=True)` finds (numbers
/// are coefficients there).
fn sring_gens(e: &Expr) -> Vec<Gen> {
    let c = e.context();
    let mut gens = vec![];
    for term in c.make_add_args(e) {
        for factor in c.make_mul_args(&term) {
            if matches!(factor.node(), Node::Number(_))
                || factor == c.special(crate::Special::ImaginaryUnit)
            {
                continue;
            }
            let g = expr_gen(&decompose_power_rat(&factor).0);
            if !gens.contains(&g) {
                gens.push(g);
            }
        }
    }
    gens
}

/// `expr.has(Function)`.
fn has_function(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(..) | Node::Apply(..)) || e.args().iter().any(has_function)
}

/// `expr.has(a)`.
fn has(e: &Expr, a: &Expr) -> bool {
    e == a || e.args().iter().any(|x| has(x, a))
}

/// `ceiling(q)`.
fn ceiling(q: Q) -> Q {
    q.ceil()
}

/// `rs_min_pow(expr, series_rs, a)`: the least exponent of `a` in the
/// series of `expr`.
fn rs_min_pow(e: &Expr, series_rs: &RsPoly, a: &Expr) -> PResult<Q> {
    let mut n = 2i64;
    loop {
        let series = rs_series_inner(e, series_rs, a, Q::from_integer(n))?;
        if !series.is_zero() {
            let i = index(series.ring(), a)?;
            return Ok(series.0.terms.keys().map(|m| m[i]).min().expect("nonzero"));
        }
        n = n
            .checked_mul(2)
            .ok_or_else(|| PolyError::Value("the series of the expression is zero".into()))?;
    }
}

/// `_rs_series(expr, series_rs, a, prec)`.
fn rs_series_inner(e: &Expr, series_rs: &RsPoly, a: &Expr, prec: Q) -> PResult<RsPoly> {
    crate::recursion::nested(|| rs_series_step(e, series_rs, a, prec))
        .map_err(|_| PolyError::Other("RecursionError: maximum recursion depth exceeded".into()))?
}

fn rs_series_step(e: &Expr, series_rs: &RsPoly, a: &Expr, prec: Q) -> PResult<RsPoly> {
    let c = e.context();
    let args = e.args();
    let is_function = matches!(e.node(), Node::Func(..) | Node::Apply(..));
    if !args.iter().any(has_function) && !is_function {
        return Ok(series_rs.clone());
    }
    if !has(e, a) {
        return Ok(series_rs.clone());
    }
    let mut ring = series_rs.ring().clone();
    match e.node() {
        Node::Func(f, fargs) => {
            if fargs.len() > 1 {
                return Err(not_implemented(
                    "rs_series of a function of several arguments",
                ));
            }
            let arg = &fargs[0];
            let series = sring(arg)?;
            let inner = rs_series_inner(arg, &series, a, prec)?;
            ring = compose(&ring, &series.ring().symbols);
            ring = compose(&ring, &inner.ring().symbols);
            ring = compose(&ring, &[expr_gen(a)]);
            let inner = inner.set_ring(&ring)?;
            let i = index(&ring, a)?;
            match f.name() {
                "sin" => rs_sin(&inner, i, prec),
                "cos" => rs_cos(&inner, i, prec),
                "exp" => rs_exp(&inner, i, prec),
                "tan" => rs_tan(&inner, i, prec),
                "log" => rs_log(&inner, i, prec),
                "atan" => rs_atan(&inner, i, prec),
                "sinh" => rs_sinh(&inner, i, prec),
                "cosh" => rs_cosh(&inner, i, prec),
                "tanh" => rs_tanh(&inner, i, prec),
                name => Err(PolyError::Other(format!("KeyError: '{name}'"))),
            }
        }
        Node::Apply(..) => Err(PolyError::Other(format!(
            "KeyError: '{}'",
            crate::display::to_str(e)
        ))),
        Node::Mul(_) => {
            for arg in args {
                if !matches!(arg.node(), Node::Number(_)) {
                    ring = compose(&ring, &sring_gens(arg));
                }
            }
            let mut min_pows = vec![];
            for arg in args {
                min_pows.push(rs_min_pow(arg, &elem(&ring, arg)?, a)?);
            }
            let sum_pows: Q = min_pows.iter().copied().sum();
            let mut series = elem(&ring, &c.one())?;
            for (arg, mp) in args.iter().zip(&min_pows) {
                let s = rs_series_inner(arg, &elem(&ring, arg)?, a, ceiling(prec - sum_pows + mp))?;
                ring = compose(&ring, &s.ring().symbols);
                let s = s.set_ring(&ring)?;
                series = series.set_ring(&ring)?.mul(&s);
            }
            let i = index(&ring, a)?;
            rs_trunc(&series, i, prec)
        }
        Node::Add(_) => {
            let mut series = elem(&ring, &c.zero())?;
            for arg in args {
                let s = rs_series_inner(arg, &elem(&ring, arg)?, a, prec)?;
                ring = compose(&ring, &s.ring().symbols);
                let s = s.set_ring(&ring)?;
                series = series.set_ring(&ring)?.add(&s);
            }
            Ok(series)
        }
        Node::Pow([base, exp]) => {
            ring = compose(&ring, &sring(base)?.ring().symbols);
            let inner = rs_series_inner(base, &elem(&ring, base)?, a, prec)?;
            let i = index(inner.ring(), a)?;
            match exp.as_number() {
                Some(Number::Integer(n)) => {
                    let n = n
                        .to_i64()
                        .ok_or_else(|| not_implemented("rs_pow of a huge exponent"))?;
                    rs_pow(&inner, n, i, prec)
                }
                Some(Number::Rational(r)) => {
                    let (p, q) = r
                        .numer()
                        .to_i64()
                        .zip(r.denom().to_i64())
                        .ok_or_else(|| not_implemented("rs_pow of a huge exponent"))?;
                    rs_pow_rational(&inner, Q::new(p, q), i, prec)
                }
                _ => Err(PolyError::Value(format!(
                    "{} is not an integer",
                    crate::display::to_str(exp)
                ))),
            }
        }
        _ if e.is_constant() => sring(e),
        _ => Err(not_implemented("rs_series of the expression")),
    }
}

/// Neutral source structure, before expression projection. Sequences are
/// accepted by `sring`, but do not themselves have `set_ring`.
pub enum SeriesSource<T> {
    Null,
    Boolean(bool),
    Mapping,
    Sequence(Vec<Self>),
    Scalar(T),
}

fn missing_source_attribute(owner: &str, attribute: &str) -> PolyError {
    PolyError::Other(format!(
        "AttributeError: '{owner}' object has no attribute '{attribute}'"
    ))
}

fn source_scalar<T, E>(
    source: &SeriesSource<T>,
    expression: &impl Fn(&T) -> Result<Expr, E>,
    error: &impl Fn(PolyError) -> E,
) -> Result<(Expr, RsPoly), E> {
    let failure = match source {
        SeriesSource::Null => Some(("NoneType", "is_commutative")),
        SeriesSource::Boolean(true) => Some(("BooleanTrue", "as_base_exp")),
        SeriesSource::Boolean(false) => Some(("BooleanFalse", "as_base_exp")),
        SeriesSource::Mapping => Some(("Dict", "as_base_exp")),
        SeriesSource::Sequence(_) => Some(("list", "is_commutative")),
        SeriesSource::Scalar(_) => None,
    };
    if let Some((owner, attribute)) = failure {
        return Err(error(missing_source_attribute(owner, attribute)));
    }
    let SeriesSource::Scalar(value) = source else {
        unreachable!()
    };
    let expr = expression(value)?;
    if let Node::Special(special @ (crate::expr::Special::True | crate::expr::Special::False)) =
        expr.node()
    {
        let owner = if *special == crate::expr::Special::True {
            "BooleanTrue"
        } else {
            "BooleanFalse"
        };
        return Err(error(missing_source_attribute(owner, "as_base_exp")));
    }
    let series = sring(&expr).map_err(error)?;
    Ok((expr, series))
}

/// Preserve the source expression through ring construction: `sring`
/// sympifies its input, but `_rs_series` subsequently traverses the original
/// object's `args`. Neither that traversal nor precision parsing may hide a
/// failure from ring construction.
pub struct SeriesInput {
    expression: Expr,
    variable: Expr,
    series: RsPoly,
}

impl SeriesInput {
    pub fn expand(self, precision: Q) -> PResult<RsPoly> {
        finish_series(&self.expression, &self.variable, self.series, precision)
    }
}

pub fn prepare_series_source<T, E>(
    source: &SeriesSource<T>,
    expression: impl Fn(&T) -> Result<Expr, E>,
    variable: impl FnOnce() -> Result<Expr, E>,
    arguments: impl FnOnce() -> Result<(), E>,
    error: impl Fn(PolyError) -> E,
) -> Result<SeriesInput, E> {
    if let SeriesSource::Sequence(values) = source {
        for value in values {
            source_scalar(value, &expression, &error)?;
        }
        return Err(error(missing_source_attribute("list", "set_ring")));
    }
    let (e, series) = source_scalar(source, &expression, &error)?;
    let a = variable()?;
    let ring = compose(series.ring(), &[expr_gen(&a)]);
    let series = series.set_ring(&ring).map_err(&error)?;
    arguments()?;
    Ok(SeriesInput {
        expression: e,
        variable: a,
        series,
    })
}

/// `rs_series(expr, a, prec)`: the series of `expr` in `a` up to
/// `O(a**prec)`.
pub fn rs_series(e: &Expr, a: &Expr, prec: Q) -> PResult<RsPoly> {
    let mut series = sring(e)?;
    let ring = compose(series.ring(), &[expr_gen(a)]);
    series = series.set_ring(&ring)?;
    finish_series(e, a, series, prec)
}

fn finish_series(e: &Expr, a: &Expr, series: RsPoly, prec: Q) -> PResult<RsPoly> {
    let series = rs_series_inner(e, &series, a, prec)?;
    let gi = index(series.ring(), a)?;
    let degree = |p: &RsPoly, a: &Expr| -> PResult<Option<Q>> { Ok(p.degree(index(p.ring(), a)?)) };
    // `-oo + 1` for a zero series, below any precision.
    let prec_got = series.degree(gi).map(|d| d + Q::one());
    if prec_got.is_some_and(|g| g >= prec) {
        return rs_trunc(&series, gi, prec);
    }
    let more = Q::one();
    let p1 = rs_series_inner(e, &series, a, prec + more)?;
    let new_prec = degree(&p1, a)?.map(|d| d + Q::one());
    let p1 = if new_prec != prec_got {
        let (Some(pg), Some(np)) = (prec_got, new_prec) else {
            return Err(PolyError::Value(format!(
                "Could not calculate {prec} terms for {}",
                crate::display::to_str(e)
            )));
        };
        let mut prec_do = ceiling(prec + (prec - pg) * more / (np - pg));
        let mut p1 = rs_series_inner(e, &series, a, prec_do)?;
        while degree(&p1, a)?.is_none_or(|d| d + Q::one() < prec) {
            p1 = rs_series_inner(e, &series, a, prec_do)?;
            prec_do *= Q::from_integer(2);
        }
        p1
    } else {
        p1
    };
    let gi = index(p1.ring(), a)?;
    rs_trunc(&p1, gi, prec)
}

#[cfg(test)]
#[path = "rs_series/polynomial_publication_tests.rs"]
mod polynomial_publication_tests;

#[cfg(test)]
#[path = "rs_series/expression_input_tests.rs"]
mod expression_input_tests;
