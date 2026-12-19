//! `sympy.polys.puiseux`: Puiseux polynomials (truncated Puiseux series),
//! polynomials whose exponents may be negative or rational.
//!
//! SymPy keeps a polynomial with a monomial divisor and the exponents'
//! denominators (`poly`, `monom`, `ns`), normalized after each operation;
//! the terms are what that represents, so here they are kept directly, by
//! rational exponent. [`PuiseuxPoly::sympy_parts`] gives SymPy's
//! representation.
//!
//! Ported from SymPy 1.14 (`sympy/polys/puiseux.py`), Copyright (c) SymPy
//! Development Team, BSD-3-Clause.

use std::collections::BTreeMap;
use std::sync::Arc;

use num_integer::Integer as _;
use num_rational::Rational64;
use num_traits::{One as _, Signed as _, Zero as _};

use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::rings::{PolyRing, SPoly};

/// A rational exponent.
pub type Q = Rational64;

/// A monomial of rational exponents.
pub type QMonom = Vec<Q>;

/// A Puiseux polynomial over the `PolyRing` of its `PuiseuxRing`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PuiseuxPoly {
    pub ring: Arc<PolyRing>,
    pub terms: BTreeMap<QMonom, Coef>,
}

fn qmonom(m: &[usize]) -> QMonom {
    m.iter().map(|&e| Q::from_integer(e as i64)).collect()
}

/// `m` as nonnegative integers, if it is.
pub fn int_monom(m: &[Q]) -> Option<Vec<usize>> {
    m.iter()
        .map(|e| (e.is_integer() && !e.is_negative()).then(|| *e.numer() as usize))
        .collect()
}

impl PuiseuxPoly {
    /// `R(dict)`: the terms summed, zeros dropped.
    pub fn from_terms(
        ring: &Arc<PolyRing>,
        terms: impl IntoIterator<Item = (QMonom, Coef)>,
    ) -> Self {
        let k = &ring.dom;
        let mut out: BTreeMap<QMonom, Coef> = BTreeMap::new();
        for (m, c) in terms {
            match out.get_mut(&m) {
                Some(v) => *v = k.add(v, &c),
                None => {
                    out.insert(m, c);
                }
            }
        }
        out.retain(|_, c| !c.is_zero());
        PuiseuxPoly {
            ring: ring.clone(),
            terms: out,
        }
    }

    /// `PuiseuxPoly(poly, ring)`.
    pub fn from_poly(p: &SPoly) -> Self {
        PuiseuxPoly {
            ring: p.ring.clone(),
            terms: p
                .terms
                .iter()
                .map(|(m, c)| (qmonom(m), c.clone()))
                .collect(),
        }
    }

    pub fn zero(ring: &Arc<PolyRing>) -> Self {
        PuiseuxPoly {
            ring: ring.clone(),
            terms: BTreeMap::new(),
        }
    }

    pub fn ground(ring: &Arc<PolyRing>, c: Coef) -> Self {
        let zm = vec![Q::zero(); ring.ngens()];
        Self::from_terms(ring, [(zm, c)])
    }

    pub fn one(ring: &Arc<PolyRing>) -> Self {
        Self::ground(ring, ring.dom.one())
    }

    pub fn generator(ring: &Arc<PolyRing>, i: usize) -> Self {
        Self::from_poly(&SPoly::generator(ring, i))
    }

    pub fn k(&self) -> &Dom {
        &self.ring.dom
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn len(&self) -> usize {
        self.terms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// `p.is_term`: a single term.
    pub fn is_term(&self) -> bool {
        self.terms.len() == 1
    }

    pub fn zero_monom(&self) -> QMonom {
        vec![Q::zero(); self.ring.ngens()]
    }

    pub fn is_one(&self) -> bool {
        self.terms.len() == 1
            && self
                .terms
                .get(&self.zero_monom())
                .is_some_and(|c| self.k().is_one(c))
    }

    /// Borrow the terms in SymPy's iteration order (decreasing monomial).
    pub fn ordered_terms_ref(
        &self,
    ) -> impl DoubleEndedIterator<Item = (&QMonom, &Coef)> + ExactSizeIterator {
        self.terms.iter().rev()
    }

    /// The terms in SymPy's iteration order (by decreasing monomial).
    pub fn ordered_terms(&self) -> Vec<(QMonom, Coef)> {
        self.ordered_terms_ref()
            .map(|(m, c)| (m.clone(), c.clone()))
            .collect()
    }

    /// The polynomial with the same terms, when the exponents are
    /// nonnegative integers.
    pub fn to_poly(&self) -> Option<SPoly> {
        let terms = self
            .terms
            .iter()
            .map(|(m, c)| Some((int_monom(m)?, c.clone())))
            .collect::<Option<Vec<_>>>()?;
        Some(SPoly::from_terms(&self.ring, terms))
    }

    fn map_coeffs(&self, f: impl Fn(&Coef) -> PResult<Coef>) -> PResult<Self> {
        let terms = self
            .terms
            .iter()
            .map(|(m, c)| Ok((m.clone(), f(c)?)))
            .collect::<PResult<Vec<_>>>()?;
        Ok(Self::from_terms(&self.ring, terms))
    }

    pub fn neg(&self) -> Self {
        let k = self.k();
        PuiseuxPoly {
            ring: self.ring.clone(),
            terms: self
                .terms
                .iter()
                .map(|(m, c)| (m.clone(), k.neg(c)))
                .collect(),
        }
    }

    pub fn add(&self, o: &Self) -> Self {
        let mut terms: Vec<(QMonom, Coef)> = self.terms.clone().into_iter().collect();
        terms.extend(o.terms.iter().map(|(m, c)| (m.clone(), c.clone())));
        Self::from_terms(&self.ring, terms)
    }

    pub fn sub(&self, o: &Self) -> Self {
        self.add(&o.neg())
    }

    pub fn mul(&self, o: &Self) -> Self {
        let k = self.k();
        let mut terms = vec![];
        for (m1, c1) in &self.terms {
            for (m2, c2) in &o.terms {
                let m = m1.iter().zip(m2).map(|(a, b)| a + b).collect();
                terms.push((m, k.mul(c1, c2)));
            }
        }
        Self::from_terms(&self.ring, terms)
    }

    pub fn mul_ground(&self, x: &Coef) -> Self {
        let k = self.k();
        self.map_coeffs(|c| Ok(k.mul(c, x))).expect("infallible")
    }

    /// `p / x` for a ground `x` (`PolyElement.quo_ground`: over a ring,
    /// only the terms `x` divides).
    pub fn quo_ground(&self, x: &Coef) -> PResult<Self> {
        let k = self.k();
        if x.is_zero() {
            return Err(PolyError::ZeroDivision);
        }
        let mut terms = vec![];
        for (m, c) in &self.terms {
            if k.is_field() || k.rem(c, x)?.is_zero() {
                terms.push((m.clone(), k.quo(c, x)?));
            }
        }
        Ok(Self::from_terms(&self.ring, terms))
    }

    /// `p**n` for `n >= 0`.
    pub fn pow_pint(&self, n: usize) -> Self {
        let mut r = Self::one(&self.ring);
        let mut b = self.clone();
        let mut n = n;
        while n > 0 {
            if n & 1 == 1 {
                r = r.mul(&b);
            }
            n >>= 1;
            if n > 0 {
                b = b.mul(&b);
            }
        }
        r
    }

    /// `p._inv()`: the inverse of a term.
    pub fn inv(&self) -> PResult<Self> {
        if !self.is_term() {
            return Err(PolyError::Value("Only terms can be inverted".into()));
        }
        let (m, c) = self.terms.iter().next().unwrap();
        let k = self.k();
        if !k.is_field() && !k.is_one(c) {
            return Err(PolyError::Value(
                "Cannot invert non-unit coefficient".into(),
            ));
        }
        let c = if k.is_one(c) {
            k.one()
        } else {
            k.quo(&k.one(), c)?
        };
        let m = m.iter().map(|e| -e).collect();
        Ok(Self::from_terms(&self.ring, [(m, c)]))
    }

    /// `p**n` for an integer `n`.
    pub fn pow_int(&self, n: i64) -> PResult<Self> {
        if n >= 0 {
            Ok(self.pow_pint(n as usize))
        } else {
            Ok(self.inv()?.pow_pint(n.unsigned_abs() as usize))
        }
    }

    /// `p**q` for a rational `q`: a monomial with coefficient one only.
    pub fn pow_rational(&self, q: Q) -> PResult<Self> {
        let err = || PolyError::Value("Only monomials can be raised to a rational power".into());
        if !self.is_term() {
            return Err(err());
        }
        let (m, c) = self.terms.iter().next().unwrap();
        if !self.k().is_one(c) {
            return Err(err());
        }
        let m = m.iter().map(|e| e * q).collect();
        Ok(Self::from_terms(&self.ring, [(m, self.k().one())]))
    }

    /// `p.diff(x_i)`.
    pub fn diff(&self, i: usize) -> PResult<Self> {
        let k = self.k();
        let mut terms = vec![];
        for (m, c) in self.terms.iter().filter(|(m, _)| !m[i].is_zero()) {
            let mut e = m.clone();
            e[i] -= Q::one();
            let coefficient = match (k, c) {
                (Dom::ZZ, Coef::Int(c)) if !m[i].is_integer() => {
                    // Multiply before converting: 2*x**(1/2) differentiates
                    // over ZZ even though the exponent itself is not in ZZ.
                    let q = num_rational::BigRational::new(
                        c * num_bigint::BigInt::from(*m[i].numer()),
                        num_bigint::BigInt::from(*m[i].denom()),
                    );
                    if !q.is_integer() {
                        return Err(PolyError::Other(format!(
                            "CoercionFailed: expected an integer, got {q}"
                        )));
                    }
                    Coef::Int(q.to_integer())
                }
                (Dom::FF(f), _) if !m[i].is_integer() => {
                    return Err(PolyError::Type(format!(
                        "unsupported operand type(s) for *: 'SymmetricModularIntegerMod{}' and 'PythonMPQ'",
                        f.p
                    )));
                }
                _ => k.mul(c, &q_coef(k, m[i])?),
            };
            terms.push((e, coefficient));
        }
        Ok(Self::from_terms(&self.ring, terms))
    }

    /// `p.set_ring(ring)` for a ring with the same symbols in another
    /// domain or more symbols.
    pub fn set_ring(&self, ring: &Arc<PolyRing>) -> PResult<Self> {
        let idx: Vec<usize> = self
            .ring
            .symbols
            .iter()
            .map(|s| {
                ring.symbols
                    .iter()
                    .position(|t| t == s)
                    .ok_or_else(|| PolyError::Other("Cannot set ring".into()))
            })
            .collect::<PResult<_>>()?;
        let mut terms = vec![];
        for (m, c) in &self.terms {
            let mut nm = vec![Q::zero(); ring.ngens()];
            for (j, e) in idx.iter().zip(m) {
                nm[*j] = *e;
            }
            terms.push((nm, ring.dom.convert_from(c, &self.ring.dom)?));
        }
        Ok(Self::from_terms(ring, terms))
    }

    /// SymPy's representation `(poly, monom, ns)`: the polynomial in
    /// `x_i**(1/ns_i)`, divided by the monomial `monom` (`PuiseuxPoly.
    /// from_dict` then `_normalize`).
    #[allow(clippy::type_complexity)]
    pub fn sympy_parts(&self) -> (SPoly, Option<Vec<i64>>, Option<Vec<i64>>) {
        let n = self.ring.ngens();
        let mut ns = vec![1i64; n];
        let mut mon = vec![Q::zero(); n];
        for m in self.terms.keys() {
            for (i, e) in m.iter().enumerate() {
                ns[i] = ns[i].lcm(e.denom());
                if *e < mon[i] {
                    mon[i] = *e;
                }
            }
        }
        let monom: Option<Vec<i64>> = mon.iter().any(|m| !m.is_zero()).then(|| {
            mon.iter()
                .zip(&ns)
                .map(|(m, n)| -(m * n).to_integer())
                .collect()
        });
        let ns_final = ns.iter().any(|&n| n != 1).then(|| ns.clone());
        let toint = |m: &[Q]| -> Vec<usize> {
            m.iter()
                .enumerate()
                .map(|(i, e)| {
                    let d = monom.as_ref().map_or(0, |d| d[i]);
                    let v = (e * ns[i]).to_integer() + d;
                    v as usize
                })
                .collect()
        };
        let poly = SPoly::from_terms(
            &self.ring,
            self.terms.iter().map(|(m, c)| (toint(m), c.clone())),
        );
        normalize(poly, monom, ns_final)
    }
}

/// A rational exponent as an element of `k` (`coeff * n` in SymPy).
pub fn q_coef(k: &Dom, n: Q) -> PResult<Coef> {
    if n.is_integer() {
        return Ok(k.from_int(*n.numer()));
    }
    let q = Coef::Rat(num_rational::BigRational::new(
        (*n.numer()).into(),
        (*n.denom()).into(),
    ));
    k.convert_from(&q, &Dom::QQ)
}

/// `_div_poly_monom(poly, monom)`.
fn div_poly_monom(p: &SPoly, monom: &[i64]) -> SPoly {
    SPoly::from_terms(
        &p.ring,
        p.terms.iter().map(|(m, c)| {
            (
                m.iter()
                    .zip(monom)
                    .map(|(a, b)| (*a as i64 - b) as usize)
                    .collect(),
                c.clone(),
            )
        }),
    )
}

/// `PuiseuxPoly._normalize(poly, monom, ns)`.
#[allow(clippy::type_complexity)]
fn normalize(
    mut poly: SPoly,
    mut monom: Option<Vec<i64>>,
    ns: Option<Vec<i64>>,
) -> (SPoly, Option<Vec<i64>>, Option<Vec<i64>>) {
    if monom.is_none() && ns.is_none() {
        return (poly, None, None);
    }
    if let Some(m) = monom.clone() {
        let degs: Vec<i64> = match poly.tail_degrees() {
            Some(t) => t.into_iter().map(|d| d as i64).collect(),
            None => vec![0; m.len()],
        };
        if degs.iter().zip(&m).all(|(d, mi)| d >= mi) {
            poly = div_poly_monom(&poly, &m);
            monom = None;
        } else if degs.iter().any(|&d| d != 0) {
            poly = div_poly_monom(&poly, &degs);
            monom = Some(m.iter().zip(&degs).map(|(a, b)| a - b).collect());
        }
    }
    let Some(ns) = ns else {
        return (poly, monom, None);
    };
    let (factors, deflated, _) = poly.deflate(&SPoly::zero(&poly.ring));
    let degrees: Vec<i64> = match poly.degrees() {
        Some(d) => d.into_iter().map(|d| d as i64).collect(),
        None => vec![i64::MIN; ns.len()],
    };
    let monom_d = monom.clone().unwrap_or_else(|| vec![0; degrees.len()]);
    let (mut ns_new, mut monom_new, mut inflations) = (vec![], vec![], vec![]);
    for (((fi, ni), di), mi) in factors.iter().zip(&ns).zip(&degrees).zip(&monom_d) {
        let fi = *fi as i64;
        let g = if *di == 0 {
            ni.gcd(mi)
        } else {
            fi.gcd(ni).gcd(mi)
        };
        ns_new.push(ni / g);
        monom_new.push(mi / g);
        inflations.push(fi / g);
    }
    let mut poly_d = deflated;
    if inflations.iter().any(|&i| i > 1) {
        let infl: Vec<usize> = inflations.iter().map(|&i| i as usize).collect();
        poly_d = poly_d.inflate(&infl);
    }
    let monom = monom.map(|_| monom_new);
    let ns = (!ns_new.iter().all(|&n| n == 1)).then_some(ns_new);
    (poly_d, monom, ns)
}
