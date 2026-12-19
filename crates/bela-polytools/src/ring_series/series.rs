//! The two kinds of series `ring_series` works on: `PolyElement`s
//! ([`SPoly`]) and `PuiseuxPoly`s, behind one interface ([`Series`]) that
//! gives their terms with rational exponents, as SymPy's functions see
//! them through `p.terms()` and `R(dict)`.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use num_traits::{Signed as _, Zero as _};
use bela_polys::domain::{Coef, Dom, PResult, PolyError};
use bela_polys::puiseux::{PuiseuxPoly, Q, QMonom, int_monom};
use bela_polys::rings::{Gen, Monom, PolyRing, SPoly};

use crate::bridge::{gen_expr, poly_as_expr, ring_from_expr};
use crate::expr::Expr;

/// A series: a polynomial of `ring_series`.
#[allow(clippy::len_without_is_empty, clippy::wrong_self_convention)]
pub trait Series: Clone + PartialEq + std::fmt::Debug + Sized {
    /// The polynomial ring (of a `PuiseuxRing`, its `poly_ring`).
    fn ring(&self) -> &Arc<PolyRing>;
    /// Puiseux monomials expose QQ scalars rather than Python integer powers.
    fn rational_exponents(&self) -> bool {
        false
    }
    fn ngens(&self) -> usize {
        self.ring().ngens()
    }
    fn dom(&self) -> &Dom {
        &self.ring().dom
    }
    /// `R(dict)` in `self`'s ring.
    fn from_qterms(&self, terms: Vec<(QMonom, Coef)>) -> PResult<Self>;
    /// `p.terms()`, in iteration order.
    fn qterms(&self) -> PResult<Vec<(QMonom, Coef)>>;
    fn zero(&self) -> Self;
    fn one(&self) -> Self;
    fn ground(&self, c: Coef) -> Self;
    fn generator(&self, i: usize) -> Self;
    fn len(&self) -> usize;
    fn is_zero(&self) -> bool;
    fn is_one(&self) -> bool;
    /// `p[zero_monom]`, when `zero_monom in p`.
    fn zm_coeff(&self) -> Option<Coef>;
    fn neg(&self) -> Self;
    fn add(&self, o: &Self) -> Self;
    fn sub(&self, o: &Self) -> Self;
    fn mul(&self, o: &Self) -> Self;
    fn mul_ground(&self, c: &Coef) -> Self;
    fn quo_ground(&self, c: &Coef) -> PResult<Self>;
    fn pow(&self, n: usize) -> Self;
    /// `p.diff(x_i)`.
    fn diff_in(&self, i: usize) -> PResult<Self>;
    /// `p.as_expr()`.
    fn as_expr(&self) -> Expr;
    /// `R(expr)`: `Err` (SymPy's `ValueError`) when it isn't an element.
    fn from_expr(&self, e: &Expr) -> PResult<Self>;
    /// `p.set_ring(R.add_gens(gens))`.
    fn add_gens(&self, gens: &[Gen]) -> PResult<Self>;

    /// `R(n)`.
    fn int(&self, n: i64) -> Self {
        self.ground(self.dom().from_int(n))
    }

    /// `rs_mul(self, o, x_i, prec)` natively, when the series has a
    /// faster way than through its rational terms.
    fn mul_trunc_fast(&self, _o: &Self, _i: usize, _prec: Q) -> Option<Self> {
        None
    }

    /// `rs_square(self, x_i, prec)` natively (see [`Series::mul_trunc_fast`]).
    fn square_trunc_fast(&self, _i: usize, _prec: Q) -> Option<Self> {
        None
    }

    /// `rs_trunc(p, x_i, prec)`.
    fn trunc(&self, i: usize, prec: Q) -> PResult<Self> {
        self.from_qterms(
            self.qterms()?
                .into_iter()
                .filter(|(m, _)| m[i] < prec)
                .collect(),
        )
    }
}

fn mono_mul(a: &[usize], b: &[usize]) -> Monom {
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}

/// The exponents as nonnegative integers, or SymPy's `PolyElement` with
/// negative or fractional exponents, which bela's polynomials can't hold.
fn spoly_monom(m: &[Q]) -> PResult<Vec<usize>> {
    int_monom(m).ok_or_else(|| {
        PolyError::NotImplemented(
            "a series with negative or fractional exponents (use puiseux_ring)".into(),
        )
    })
}

fn gens_of(ring: &Arc<PolyRing>) -> Vec<Expr> {
    ring.symbols.iter().map(gen_expr).collect()
}

/// The ring with `gens` added (those it lacks).
pub(super) fn ring_with(ring: &Arc<PolyRing>, gens: &[Gen]) -> Arc<PolyRing> {
    let mut syms = ring.symbols.clone();
    for g in gens {
        if !syms.contains(g) {
            syms.push(g.clone());
        }
    }
    PolyRing::with_order(syms, ring.dom.clone(), ring.order)
}

impl Series for SPoly {
    fn ring(&self) -> &Arc<PolyRing> {
        &self.ring
    }
    fn from_qterms(&self, terms: Vec<(QMonom, Coef)>) -> PResult<Self> {
        let terms = terms
            .into_iter()
            .map(|(m, c)| Ok((spoly_monom(&m)?, c)))
            .collect::<PResult<Vec<_>>>()?;
        Ok(SPoly::from_terms(&self.ring, terms))
    }
    fn qterms(&self) -> PResult<Vec<(QMonom, Coef)>> {
        self.terms
            .iter()
            .map(|(m, c)| {
                Ok((
                    m.iter()
                        .map(|&e| {
                            i64::try_from(e).map(Q::from_integer).map_err(|_| {
                                PolyError::NotImplemented(
                                    "series exponent exceeds Rational64".into(),
                                )
                            })
                        })
                        .collect::<PResult<Vec<_>>>()?,
                    c.clone(),
                ))
            })
            .collect()
    }
    fn zero(&self) -> Self {
        SPoly::zero(&self.ring)
    }
    fn one(&self) -> Self {
        SPoly::one(&self.ring)
    }
    fn ground(&self, c: Coef) -> Self {
        SPoly::ground(&self.ring, c)
    }
    fn generator(&self, i: usize) -> Self {
        SPoly::generator(&self.ring, i)
    }
    fn len(&self) -> usize {
        self.terms.len()
    }
    fn is_zero(&self) -> bool {
        SPoly::is_zero(self)
    }
    fn is_one(&self) -> bool {
        SPoly::is_one(self)
    }
    fn zm_coeff(&self) -> Option<Coef> {
        self.terms.get(&self.ring.zero_monom()).cloned()
    }
    fn neg(&self) -> Self {
        SPoly::neg(self)
    }
    fn add(&self, o: &Self) -> Self {
        SPoly::add(self, o)
    }
    fn sub(&self, o: &Self) -> Self {
        SPoly::sub(self, o)
    }
    fn mul(&self, o: &Self) -> Self {
        SPoly::mul(self, o)
    }
    fn mul_ground(&self, c: &Coef) -> Self {
        SPoly::mul_ground(self, c)
    }
    fn quo_ground(&self, c: &Coef) -> PResult<Self> {
        SPoly::quo_ground(self, c)
    }
    fn pow(&self, n: usize) -> Self {
        SPoly::pow(self, n)
    }
    fn diff_in(&self, i: usize) -> PResult<Self> {
        Ok(SPoly::diff_in(self, i))
    }
    fn as_expr(&self) -> Expr {
        poly_as_expr(self, &gens_of(&self.ring))
    }
    fn from_expr(&self, e: &Expr) -> PResult<Self> {
        ring_from_expr(e, &self.ring).map_err(|_| PolyError::Value("not in the ring".into()))
    }
    fn add_gens(&self, gens: &[Gen]) -> PResult<Self> {
        self.set_ring(&ring_with(&self.ring, gens))
    }
    fn mul_trunc_fast(&self, o: &Self, i: usize, prec: Q) -> Option<Self> {
        let k = &self.ring.dom;
        let mut items2: Vec<(&Monom, &Coef)> = o.terms.iter().collect();
        items2.sort_by_key(|(m, _)| m[i]);
        let mut out = SPoly::zero(&self.ring);
        for (e1, v1) in &self.terms {
            for (e2, v2) in &items2 {
                if Q::from_integer((e1[i] + e2[i]) as i64) < prec {
                    out.iadd_term(mono_mul(e1, e2), k.mul(v1, v2));
                } else {
                    break;
                }
            }
        }
        Some(out)
    }
    fn square_trunc_fast(&self, i: usize, prec: Q) -> Option<Self> {
        let k = &self.ring.dom;
        let mut items: Vec<(&Monom, &Coef)> = self.terms.iter().collect();
        items.sort_by_key(|(m, _)| m[i]);
        let mut cross = SPoly::zero(&self.ring);
        for a in 0..items.len() {
            let (e1, v1) = items[a];
            for (e2, v2) in &items[..a] {
                if Q::from_integer((e1[i] + e2[i]) as i64) < prec {
                    cross.iadd_term(mono_mul(e1, e2), k.mul(v1, v2));
                } else {
                    break;
                }
            }
        }
        let mut out = cross.mul_ground(&k.from_int(2));
        for (e, v) in &self.terms {
            if Q::from_integer((2 * e[i]) as i64) < prec {
                out.iadd_term(mono_mul(e, e), k.mul(v, v));
            }
        }
        Some(out)
    }
    fn trunc(&self, i: usize, prec: Q) -> PResult<Self> {
        Ok(SPoly::from_terms(
            &self.ring,
            self.terms
                .iter()
                .filter(|(m, _)| Q::from_integer(m[i] as i64) < prec)
                .map(|(m, c)| (m.clone(), c.clone())),
        ))
    }
}

impl Series for PuiseuxPoly {
    fn rational_exponents(&self) -> bool {
        true
    }
    fn ring(&self) -> &Arc<PolyRing> {
        &self.ring
    }
    fn from_qterms(&self, terms: Vec<(QMonom, Coef)>) -> PResult<Self> {
        Ok(PuiseuxPoly::from_terms(&self.ring, terms))
    }
    fn qterms(&self) -> PResult<Vec<(QMonom, Coef)>> {
        Ok(self.ordered_terms())
    }
    fn zero(&self) -> Self {
        PuiseuxPoly::zero(&self.ring)
    }
    fn one(&self) -> Self {
        PuiseuxPoly::one(&self.ring)
    }
    fn ground(&self, c: Coef) -> Self {
        PuiseuxPoly::ground(&self.ring, c)
    }
    fn generator(&self, i: usize) -> Self {
        PuiseuxPoly::generator(&self.ring, i)
    }
    fn len(&self) -> usize {
        PuiseuxPoly::len(self)
    }
    fn is_zero(&self) -> bool {
        PuiseuxPoly::is_zero(self)
    }
    fn is_one(&self) -> bool {
        PuiseuxPoly::is_one(self)
    }
    fn zm_coeff(&self) -> Option<Coef> {
        self.terms.get(&self.zero_monom()).cloned()
    }
    fn neg(&self) -> Self {
        PuiseuxPoly::neg(self)
    }
    fn add(&self, o: &Self) -> Self {
        PuiseuxPoly::add(self, o)
    }
    fn sub(&self, o: &Self) -> Self {
        PuiseuxPoly::sub(self, o)
    }
    fn mul(&self, o: &Self) -> Self {
        PuiseuxPoly::mul(self, o)
    }
    fn mul_ground(&self, c: &Coef) -> Self {
        PuiseuxPoly::mul_ground(self, c)
    }
    fn quo_ground(&self, c: &Coef) -> PResult<Self> {
        PuiseuxPoly::quo_ground(self, c)
    }
    fn pow(&self, n: usize) -> Self {
        self.pow_pint(n)
    }
    fn diff_in(&self, i: usize) -> PResult<Self> {
        self.diff(i)
    }
    fn as_expr(&self) -> Expr {
        puiseux_as_expr(self)
    }
    fn from_expr(&self, e: &Expr) -> PResult<Self> {
        // `R(arg)`: `from_poly(poly_ring(arg))`.
        ring_from_expr(e, &self.ring)
            .map(|p| PuiseuxPoly::from_poly(&p))
            .map_err(|_| PolyError::Value("not in the ring".into()))
    }
    fn add_gens(&self, _gens: &[Gen]) -> PResult<Self> {
        Err(PolyError::Other(
            "AttributeError: 'PuiseuxRing' object has no attribute 'add_gens'".into(),
        ))
    }
}

/// `p.as_expr()` of a Puiseux polynomial: `Add(*[Mul(coeff, *[x_i**e_i])])`.
pub fn puiseux_as_expr(p: &PuiseuxPoly) -> Expr {
    let c = crate::Context::global();
    let gens = gens_of(&p.ring);
    let terms = p
        .ordered_terms()
        .into_iter()
        .map(|(m, k)| {
            let mut t = vec![crate::poly::dom_coef_to_expr(c, &k, &p.ring.dom)];
            for (g, e) in gens.iter().zip(&m) {
                let e = if e.is_integer() {
                    c.int(*e.numer())
                } else {
                    c.number(crate::Number::from_big_rational(
                        num_rational::BigRational::new((*e.numer()).into(), (*e.denom()).into()),
                    ))
                };
                t.push(c.pow_(g, &e));
            }
            c.mul_(t)
        })
        .collect();
    c.add_(terms)
}

/// `e < prec` and friends for an exponent.
pub fn q(n: i64) -> Q {
    Q::from_integer(n)
}

/// Whether a rational is negative.
pub fn is_neg(e: &Q) -> bool {
    e.is_negative()
}

/// Whether a rational is zero.
pub fn is_zero_q(e: &Q) -> bool {
    e.is_zero()
}
