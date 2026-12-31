//! The old polynomial rings of `sympy.polys.domains.old_polynomialring`
//! (`GlobalPolynomialRing`, and `GeneralizedPolynomialRing`: the ring
//! localised at the monomials a local order makes units), the old fraction
//! field (`old_fractionfield.FractionField`) and the quotient rings
//! `R/I` (`quotientring.QuotientRing`), as the domain `Dom::Agca`.
//!
//! A global ring's elements are `Coef::Poly`, a local ring's and the
//! fraction field's `Coef::Frac` (in lowest terms, as SymPy's `DMF`), all
//! over the lex ring of the generators; a quotient ring's are
//! `Coef::Quot` of an element of the ring it is a quotient of, reduced
//! modulo the ideal.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use super::module::{Module, Vector};
use super::order::Order;
use crate::distributedmodules::{Sdm, sdm_from_dict};
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::fields::SFrac;
use crate::rings::{Gen, PolyRing, SPoly};

/// `K[x_1, ..., x_n]` with a monomial order (an old polynomial ring) or
/// `K(x_1, ..., x_n)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OldRing {
    pub dom: Dom,
    pub order: Order,
    /// The lex ring of the generators the elements' polynomials are in.
    pub ring: Arc<PolyRing>,
}

/// `R/I` for an ideal `I` of `R`.
#[derive(Clone, Debug)]
pub struct QuotRing {
    /// `R`, an old polynomial ring.
    pub base: Dom,
    /// `I`, as a submodule of `R**1`.
    pub ideal: Arc<Module>,
    /// `str(R/I)`, made by the caller (it prints the ideal's generators as
    /// expressions).
    pub name: String,
}

impl PartialEq for QuotRing {
    fn eq(&self, o: &QuotRing) -> bool {
        self.base == o.base && self.ideal.equals(&o.ideal).unwrap_or(false)
    }
}

impl Eq for QuotRing {}

impl Hash for QuotRing {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.base.hash(h);
    }
}

/// The rings of `Dom::Agca`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AgcaRing {
    /// `GlobalPolynomialRing`.
    Global(OldRing),
    /// `GeneralizedPolynomialRing`.
    Local(OldRing),
    /// The old `FractionField`.
    Frac(OldRing),
    /// `QuotientRing`.
    Quot(QuotRing),
}

fn coercion(msg: String) -> PolyError {
    PolyError::Other(format!("CoercionFailed: {msg}"))
}

fn pc(p: SPoly) -> Coef {
    Coef::Poly(Arc::new(p))
}

fn fc(f: SFrac) -> Coef {
    Coef::Frac(Arc::new(f))
}

/// `K.old_poly_ring(*gens, order=order)`: a global ring for a global
/// order, else a local one.
pub fn old_poly_ring(dom: Dom, symbols: Vec<Gen>, order: Order) -> PResult<Dom> {
    if symbols.is_empty() {
        return Err(PolyError::Other(
            "GeneratorsNeeded: generators not specified".into(),
        ));
    }
    let ring = PolyRing::new(symbols, dom.clone());
    let r = OldRing { dom, order, ring };
    Ok(Dom::Agca(Arc::new(if r.order.is_global() == Some(true) {
        AgcaRing::Global(r)
    } else {
        AgcaRing::Local(r)
    })))
}

/// `K.old_frac_field(*gens)`.
pub fn old_frac_field(dom: Dom, symbols: Vec<Gen>) -> PResult<Dom> {
    if symbols.is_empty() {
        return Err(PolyError::Other(
            "GeneratorsNeeded: generators not specified".into(),
        ));
    }
    let ring = PolyRing::new(symbols, dom.clone());
    Ok(Dom::Agca(Arc::new(AgcaRing::Frac(OldRing {
        dom,
        order: Order::Mono(crate::orderings::MonomialOrder::Grevlex),
        ring,
    }))))
}

/// The order old rings take without one.
pub fn default_order() -> Order {
    Order::Mono(crate::orderings::MonomialOrder::Grevlex)
}

impl OldRing {
    pub fn ngens(&self) -> usize {
        self.ring.ngens()
    }

    pub fn symbols(&self) -> &[Gen] {
        &self.ring.symbols
    }

    fn gens_str(&self) -> String {
        let s: Vec<String> = self.symbols().iter().map(|g| g.0.name()).collect();
        s.join(",")
    }

    /// The same ring over `dom`.
    fn with_dom(&self, dom: Dom) -> OldRing {
        OldRing {
            ring: PolyRing::new(self.symbols().to_vec(), dom.clone()),
            dom,
            order: self.order.clone(),
        }
    }

    /// `f.denom()` has a nonzero constant term: the leading monomial of the
    /// denominator under the ring's order is `1`.
    fn admits(&self, f: &SFrac) -> bool {
        let o = &self.order;
        f.denom
            .terms
            .keys()
            .max_by(|a, b| o.key_of(a).cmp(&o.key_of(b)))
            .is_some_and(|m| m.iter().all(|&e| e == 0))
    }
}

impl AgcaRing {
    /// The old polynomial ring or fraction field (not a quotient ring).
    pub fn old(&self) -> Option<&OldRing> {
        match self {
            AgcaRing::Global(r) | AgcaRing::Local(r) | AgcaRing::Frac(r) => Some(r),
            AgcaRing::Quot(_) => None,
        }
    }

    /// `str(K)`.
    pub fn name(&self) -> String {
        match self {
            AgcaRing::Global(r) | AgcaRing::Local(r) => {
                let o = r.order.name();
                let ostr = if o == "grevlex" {
                    String::new()
                } else {
                    format!(" order={o}")
                };
                format!("{}[{}{}]", r.dom.name(), r.gens_str(), ostr)
            }
            AgcaRing::Frac(r) => format!("{}({})", r.dom.name(), r.gens_str()),
            AgcaRing::Quot(q) => q.name.clone(),
        }
    }

    pub fn is_field(&self) -> bool {
        matches!(self, AgcaRing::Frac(_))
    }

    pub fn zero(&self) -> Coef {
        match self {
            AgcaRing::Global(r) => pc(SPoly::zero(&r.ring)),
            AgcaRing::Local(r) | AgcaRing::Frac(r) => fc(SFrac::zero(&r.ring)),
            AgcaRing::Quot(q) => Coef::Quot(Arc::new(q.base.zero())),
        }
    }

    pub fn one(&self) -> Coef {
        match self {
            AgcaRing::Global(r) => pc(SPoly::one(&r.ring)),
            AgcaRing::Local(r) | AgcaRing::Frac(r) => fc(SFrac::one(&r.ring)),
            AgcaRing::Quot(q) => {
                let one = q.base.one();
                crate::domain::or_stopped(self.quot_new(q, one.clone()), || {
                    Coef::Quot(Arc::new(one))
                })
            }
        }
    }

    /// An element of the ground domain.
    pub fn ground(&self, c: Coef) -> PResult<Coef> {
        Ok(match self {
            AgcaRing::Global(r) => pc(SPoly::ground(&r.ring, c)),
            AgcaRing::Local(r) | AgcaRing::Frac(r) => fc(SFrac::ground(&r.ring, c)?),
            AgcaRing::Quot(q) => {
                let b = q.base.agca().expect("an old ring").ground(c)?;
                self.quot_new(q, b)?
            }
        })
    }

    /// `K.set_domain(dom)`.
    pub fn set_domain(&self, dom: Dom) -> PResult<Dom> {
        Ok(Dom::Agca(Arc::new(match self {
            AgcaRing::Global(r) => AgcaRing::Global(r.with_dom(dom)),
            AgcaRing::Local(r) => AgcaRing::Local(r.with_dom(dom)),
            AgcaRing::Frac(r) => AgcaRing::Frac(r.with_dom(dom)),
            AgcaRing::Quot(_) => {
                return Err(PolyError::NotImplemented(
                    "set_domain of a quotient ring".into(),
                ));
            }
        })))
    }

    /// `K.get_field()`.
    pub fn get_field(&self) -> PResult<Dom> {
        match self {
            AgcaRing::Global(r) | AgcaRing::Local(r) => {
                old_frac_field(r.dom.clone(), r.symbols().to_vec())
            }
            AgcaRing::Frac(_) => Ok(Dom::Agca(Arc::new(self.clone()))),
            AgcaRing::Quot(_) => Err(PolyError::Domain(format!(
                "there is no field associated with {}",
                self.name()
            ))),
        }
    }

    /// `K.get_ring()` of the fraction field: the global ring.
    pub fn get_ring(&self) -> PResult<Dom> {
        match self {
            AgcaRing::Frac(r) => {
                old_poly_ring(r.dom.clone(), r.symbols().to_vec(), default_order())
            }
            _ => Ok(Dom::Agca(Arc::new(self.clone()))),
        }
    }

    pub fn ground_dom(&self) -> &Dom {
        match self {
            AgcaRing::Global(r) | AgcaRing::Local(r) | AgcaRing::Frac(r) => &r.dom,
            AgcaRing::Quot(q) => q.base.agca().expect("an old ring").ground_dom(),
        }
    }

    /// A local ring's element of a fraction, or `CoercionFailed`
    /// (`GeneralizedPolynomialRing.new`).
    pub fn local_new(&self, r: &OldRing, f: SFrac) -> PResult<Coef> {
        if r.admits(&f) {
            Ok(fc(f))
        } else {
            Err(coercion(format!(
                "denominator not allowed in {}",
                self.name()
            )))
        }
    }

    /// `QuotientRing.new`: the element reduced modulo the ideal.
    pub fn quot_new(&self, q: &QuotRing, a: Coef) -> PResult<Coef> {
        let r = q.ideal.reduce_element(&vec![a], None)?;
        Ok(Coef::Quot(Arc::new(r.into_iter().next().expect("rank 1"))))
    }

    /// The element of the ring a quotient ring is a quotient of.
    pub fn quot_data(a: &Coef) -> &Coef {
        match a {
            Coef::Quot(d) => d,
            _ => a,
        }
    }

    // -- arithmetic -------------------------------------------------------

    pub fn add(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        match self {
            AgcaRing::Quot(q) => {
                let s = q.base.add(Self::quot_data(a), Self::quot_data(b));
                self.quot_new(q, s)
            }
            _ => Ok(self.ground_ops().add(a, b)),
        }
    }

    pub fn sub(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        match self {
            AgcaRing::Quot(q) => {
                let s = q.base.sub(Self::quot_data(a), Self::quot_data(b));
                self.quot_new(q, s)
            }
            _ => Ok(self.ground_ops().sub(a, b)),
        }
    }

    pub fn mul(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        match self {
            AgcaRing::Quot(q) => {
                let s = q.base.mul(Self::quot_data(a), Self::quot_data(b));
                self.quot_new(q, s)
            }
            _ => Ok(self.ground_ops().mul(a, b)),
        }
    }

    pub fn neg(&self, a: &Coef) -> PResult<Coef> {
        match self {
            AgcaRing::Quot(q) => {
                let s = q.base.neg(Self::quot_data(a));
                self.quot_new(q, s)
            }
            _ => Ok(self.ground_ops().neg(a)),
        }
    }

    pub fn pow(&self, a: &Coef, n: usize) -> PResult<Coef> {
        match self {
            AgcaRing::Quot(q) => {
                let s = q.base.pow(Self::quot_data(a), n);
                self.quot_new(q, s)
            }
            _ => Ok(self.ground_ops().pow(a, n)),
        }
    }

    /// The polynomial ring or fraction field whose arithmetic an old
    /// ring's elements use.
    fn ground_ops(&self) -> Dom {
        match self {
            AgcaRing::Global(r) => Dom::Poly(r.ring.clone()),
            AgcaRing::Local(r) | AgcaRing::Frac(r) => Dom::Frac(r.ring.clone()),
            AgcaRing::Quot(_) => unreachable!("quotient rings reduce"),
        }
    }

    /// `a == b` in the ring: for a quotient ring, `a - b` in the ideal.
    pub fn eq(&self, a: &Coef, b: &Coef) -> PResult<bool> {
        match self {
            AgcaRing::Quot(q) => {
                let d = q.base.sub(Self::quot_data(a), Self::quot_data(b));
                q.ideal.contains_vec(&vec![d])
            }
            _ => Ok(a == b),
        }
    }

    /// `K.is_zero(a)`.
    pub fn is_zero(&self, a: &Coef) -> PResult<bool> {
        self.eq(a, &self.zero())
    }

    /// `a / b` as the elements' `/` does it: an exact quotient of global
    /// ring elements, the fraction of local ones (in the ring or not, as
    /// `DMF`), the inverse of `b` times `a` in a quotient ring.
    pub fn truediv(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        match self {
            AgcaRing::Global(_) => Dom::Agca(Arc::new(self.clone())).exquo(a, b),
            AgcaRing::Local(_) | AgcaRing::Frac(_) => self.ground_ops().exquo(a, b),
            AgcaRing::Quot(_) => {
                let inv = self.revert(b)?;
                self.mul(&inv, a)
            }
        }
    }

    /// `K.exquo(a, b)`.
    pub fn exquo(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        match self {
            AgcaRing::Global(_) => self.ground_ops().exquo(a, b),
            AgcaRing::Frac(_) => self.ground_ops().exquo(a, b),
            AgcaRing::Local(r) => {
                let Coef::Frac(f) = self.ground_ops().exquo(a, b)? else {
                    unreachable!("a fraction")
                };
                if r.admits(&f) {
                    Ok(Coef::Frac(f))
                } else {
                    Err(PolyError::ExactQuotientFailed)
                }
            }
            AgcaRing::Quot(_) => self.truediv(a, b),
        }
    }

    /// `K.revert(a)`: the inverse of a unit, else `NotReversible`.
    pub fn revert(&self, a: &Coef) -> PResult<Coef> {
        match self {
            AgcaRing::Quot(q) => {
                // `I = R.ideal(a) + I`, and 1 in terms of its generators.
                let base = q.base.agca().expect("an old ring");
                let mut gens = vec![vec![Self::quot_data(a).clone()]];
                gens.extend(q.ideal.gens().iter().cloned());
                let i = Module::submodule_of(&q.ideal.container(), gens, None)?;
                match i.in_terms_of_generators(&vec![base.one()]) {
                    Ok(c) => self.quot_new(q, c[0].clone()),
                    Err(PolyError::Value(_)) => Err(PolyError::NotReversible),
                    Err(e) => Err(e),
                }
            }
            _ => {
                if self.is_zero(a)? {
                    return Err(PolyError::NotReversible);
                }
                self.exquo(&self.one(), a).map_err(|e| match e {
                    PolyError::ExactQuotientFailed | PolyError::ZeroDivision => {
                        PolyError::NotReversible
                    }
                    e => e,
                })
            }
        }
    }

    /// `K.is_unit(a)`.
    pub fn is_unit(&self, a: &Coef) -> PResult<bool> {
        match self.revert(a) {
            Ok(_) => Ok(true),
            Err(PolyError::NotReversible) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// The sign of the leading coefficient (`K.is_negative`).
    pub fn is_negative(&self, a: &Coef) -> bool {
        match (self, a) {
            (AgcaRing::Global(r), Coef::Poly(p)) => r.dom.is_negative(&p.lc()),
            (AgcaRing::Frac(r), Coef::Frac(f)) => r.dom.is_negative(&f.numer.lc()),
            _ => false,
        }
    }

    /// `K.is_positive(a)`.
    pub fn is_positive(&self, a: &Coef) -> bool {
        match (self, a) {
            (AgcaRing::Global(r), Coef::Poly(p)) => r.dom.is_positive(&p.lc()),
            (AgcaRing::Frac(r), Coef::Frac(f)) => r.dom.is_positive(&f.numer.lc()),
            _ => false,
        }
    }

    // -- conversions ------------------------------------------------------

    /// `K1.convert_from(a, K0)` into this ring.
    pub fn convert_from(&self, a: &Coef, k0: &Dom) -> PResult<Coef> {
        if let Dom::Agca(r0) = k0 {
            if **r0 == *self {
                return Ok(a.clone());
            }
        }
        match self {
            AgcaRing::Quot(q) => {
                // `QuotientRing.from_*`: `K1(K1.ring.convert(a, K0))`.
                let b = q.base.convert_from(a, k0)?;
                self.quot_new(q, b)
            }
            AgcaRing::Global(r) => {
                let p = match (k0, a) {
                    (Dom::Agca(r0), _) => match &**r0 {
                        AgcaRing::Global(_) => match a {
                            Coef::Poly(p) => (**p).clone(),
                            _ => unreachable!("a polynomial"),
                        },
                        // `from_FractionField`, `from_GeneralizedPolynomialRing`:
                        // a polynomial over one.
                        AgcaRing::Local(_) | AgcaRing::Frac(_) => {
                            let Coef::Frac(f) = a else {
                                unreachable!("a fraction")
                            };
                            if !f.denom.is_one() {
                                return Err(coercion(format!(
                                    "can't convert a fraction to {}",
                                    self.name()
                                )));
                            }
                            f.numer.clone()
                        }
                        AgcaRing::Quot(_) => {
                            return Err(coercion(format!(
                                "can't convert an element of {} to {}",
                                k0.name(),
                                self.name()
                            )));
                        }
                    },
                    (Dom::Poly(_), Coef::Poly(p)) => (**p).clone(),
                    (Dom::Frac(_), Coef::Frac(f)) if f.denom.is_one() => f.numer.clone(),
                    _ => SPoly::ground(&r.ring, r.dom.convert_from(a, k0)?),
                };
                Ok(pc(reorder(&p, &r.ring)?))
            }
            AgcaRing::Local(r) | AgcaRing::Frac(r) => {
                let f = match (k0, a) {
                    (Dom::Agca(r0), _) => match (&**r0, a) {
                        (AgcaRing::Global(_), Coef::Poly(p)) => {
                            SFrac::from_poly(reorder(p, &r.ring)?)?
                        }
                        (AgcaRing::Local(_) | AgcaRing::Frac(_), Coef::Frac(f)) => {
                            SFrac::new(reorder(&f.numer, &r.ring)?, reorder(&f.denom, &r.ring)?)?
                        }
                        _ => {
                            return Err(coercion(format!(
                                "can't convert an element of {} to {}",
                                k0.name(),
                                self.name()
                            )));
                        }
                    },
                    (Dom::Poly(_), Coef::Poly(p)) => SFrac::from_poly(reorder(p, &r.ring)?)?,
                    (Dom::Frac(_), Coef::Frac(f)) => {
                        SFrac::new(reorder(&f.numer, &r.ring)?, reorder(&f.denom, &r.ring)?)?
                    }
                    _ => SFrac::ground(&r.ring, r.dom.convert_from(a, k0)?)?,
                };
                match self {
                    AgcaRing::Local(r) => self.local_new(r, f),
                    _ => Ok(fc(f)),
                }
            }
        }
    }

    // -- vectors as distributed module elements ---------------------------

    /// `R._vector_to_sdm(v, order)`: a vector of an old polynomial ring
    /// as terms `((i, *monom), c)` (a local ring's times the product of
    /// the denominators).
    pub fn vector_to_sdm(&self, v: &[Coef], order: &Order) -> PResult<Sdm> {
        let polys: Vec<SPoly> = match self {
            AgcaRing::Global(_) => v
                .iter()
                .map(|x| match x {
                    Coef::Poly(p) => Ok((**p).clone()),
                    _ => Err(PolyError::Type("expected a polynomial".into())),
                })
                .collect::<PResult<_>>()?,
            AgcaRing::Local(r) => {
                let mut u = SPoly::one(&r.ring);
                let fracs: Vec<&SFrac> = v
                    .iter()
                    .map(|x| match x {
                        Coef::Frac(f) => Ok(&**f),
                        _ => Err(PolyError::Type("expected a fraction".into())),
                    })
                    .collect::<PResult<_>>()?;
                for f in &fracs {
                    u = u.mul(&f.denom);
                }
                fracs
                    .iter()
                    .map(|f| f.numer.mul(&u).exquo(&f.denom))
                    .collect::<PResult<_>>()?
            }
            _ => {
                return Err(PolyError::NotImplemented(
                    "vectors of a fraction field or quotient ring".into(),
                ));
            }
        };
        let mut d = vec![];
        for (i, p) in polys.iter().enumerate() {
            for (m, c) in &p.terms {
                let mut k = vec![i];
                k.extend_from_slice(m);
                d.push((k, c.clone()));
            }
        }
        Ok(sdm_from_dict(d, order))
    }

    /// `R._sdm_to_vector(s, n)`.
    pub fn sdm_to_vector(&self, s: &[(Vec<usize>, Coef)], n: usize) -> PResult<Vector> {
        let r = self
            .old()
            .ok_or_else(|| PolyError::NotImplemented("vectors of a quotient ring".into()))?;
        let mut dics: Vec<Vec<(Vec<usize>, Coef)>> = vec![vec![]; n];
        for (m, c) in s {
            dics[m[0]].push((m[1..].to_vec(), c.clone()));
        }
        dics.into_iter()
            .map(|terms| {
                let p = SPoly::from_terms(&r.ring, terms);
                match self {
                    AgcaRing::Global(_) => Ok(pc(p)),
                    _ => Ok(fc(SFrac::from_poly(p)?)),
                }
            })
            .collect()
    }
}

/// `p` with its generators those of `ring` (and coefficients in its
/// domain), or `CoercionFailed`.
fn reorder(p: &SPoly, ring: &Arc<PolyRing>) -> PResult<SPoly> {
    p.set_ring(ring).map_err(|error| {
        if matches!(&error, PolyError::Other(message) if message == "unable to drop generators") {
            return PolyError::Other("GeneratorsError: unable to drop generators".into());
        }
        coercion(format!(
            "can't convert a polynomial in {} to one in {}",
            p.ring.name(),
            ring.name()
        ))
    })
}

impl Dom {
    /// The old ring of a `Dom::Agca`.
    pub fn agca(&self) -> Option<&AgcaRing> {
        match self {
            Dom::Agca(r) => Some(r),
            _ => None,
        }
    }
}

/// `K0`'s element `a` (of an old ring) converted into `k1` (not an old
/// ring): `PolynomialRing.from_GlobalPolynomialRing` and the constants.
pub fn convert_out(k1: &Dom, a: &Coef, r0: &AgcaRing) -> PResult<Coef> {
    let fail = || {
        coercion(format!(
            "can't convert an element of {} to {}",
            r0.name(),
            k1.name()
        ))
    };
    let (num, den) = match (r0, a) {
        (AgcaRing::Global(_), Coef::Poly(p)) => ((**p).clone(), None),
        (AgcaRing::Local(_) | AgcaRing::Frac(_), Coef::Frac(f)) => {
            (f.numer.clone(), Some(f.denom.clone()))
        }
        _ => return Err(fail()),
    };
    let r = r0.old().expect("an old ring");
    match k1 {
        Dom::Poly(_) => match den {
            Some(d) if !d.is_one() => Err(fail()),
            _ => k1.convert_from(&pc(num), &Dom::Poly(r.ring.clone())),
        },
        Dom::Frac(_) => {
            let f = match den {
                Some(d) => SFrac::new(num, d)?,
                None => SFrac::from_poly(num)?,
            };
            k1.convert_from(&fc(f), &Dom::Frac(r.ring.clone()))
        }
        _ => {
            if den.is_some_and(|d| !d.is_one()) || !num.is_ground() {
                return Err(fail());
            }
            k1.convert_from(&num.constant(), &r.dom)
        }
    }
}
