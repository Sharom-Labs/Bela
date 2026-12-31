//! `sympy.polys.agca.extensions`: `MonogenicFiniteExtension`, the quotient
//! `K[x]/(f)` of a univariate polynomial ring by a monic polynomial, as a
//! domain. Its elements (`ExtensionElement`) are the remainders modulo `f`,
//! dense polynomials over `K`.
//!
//! Ported from SymPy 1.14 (`sympy/polys/agca/extensions.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::densearith as da;
use crate::densebasic::dup_strip;
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::rings::Gen;

/// `FiniteExtension(mod)`: the modulus (monic, highest degree first), its
/// ground domain and generator, and the modulus as the host prints it
/// (`mod.as_expr()`), for the domain's name.
#[derive(Clone, Debug)]
pub struct FinExtDom {
    pub modulus: Vec<Coef>,
    pub dom: Dom,
    pub symbol: Gen,
    pub mod_str: String,
}

impl PartialEq for FinExtDom {
    /// `self.modulus == other.modulus`: the same polynomial, generator and
    /// domain.
    fn eq(&self, o: &FinExtDom) -> bool {
        self.modulus == o.modulus && self.dom == o.dom && self.symbol == o.symbol
    }
}

impl Eq for FinExtDom {}

impl Hash for FinExtDom {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.modulus.len().hash(h);
        self.dom.hash(h);
        self.symbol.hash(h);
    }
}

/// An element: a dense polynomial of degree below the modulus's.
pub type ExtRep = Vec<Coef>;

pub fn ext(rep: ExtRep) -> Coef {
    Coef::FinExt(Arc::new(rep))
}

impl FinExtDom {
    /// `str(K)`: `"%s/(%s)" % (self.ring, self.modulus.as_expr())`.
    pub fn name(&self) -> String {
        format!(
            "{}[{}]/({})",
            self.dom.name(),
            self.symbol.0.name(),
            self.mod_str
        )
    }

    /// `K.set_domain(K1)`: the extension by the modulus over `K1`.
    pub fn set_domain(&self, k: &Dom) -> PResult<FinExtDom> {
        let modulus = self
            .modulus
            .iter()
            .map(|c| k.convert_from(c, &self.dom))
            .collect::<PResult<Vec<_>>>()?;
        // `mod.monic(auto=False)`
        let modulus = crate::densetools::dup_monic(&modulus, k)?;
        Ok(FinExtDom {
            modulus,
            dom: k.clone(),
            symbol: self.symbol.clone(),
            mod_str: self.mod_str.clone(),
        })
    }

    /// `K.drop(*symbols)`: the extension over its domain without the
    /// symbols (`GeneratorsError` for the extension's own generator).
    pub fn drop_symbols(&self, symbols: &[Gen]) -> PResult<FinExtDom> {
        if symbols.contains(&self.symbol) {
            return Err(PolyError::Other(
                "GeneratorsError: Can not drop generator from FiniteExtension".into(),
            ));
        }
        self.set_domain(&drop_dom(&self.dom, symbols)?)
    }

    /// `self.rank`: the modulus's degree.
    pub fn rank(&self) -> usize {
        self.modulus.len().saturating_sub(1)
    }

    /// `rep % self.mod`.
    pub fn reduce(&self, rep: &[Coef]) -> PResult<ExtRep> {
        da::dup_rem(&dup_strip(rep.to_vec()), &self.modulus, &self.dom)
    }

    /// The element of a polynomial of `K[x]`.
    pub fn element(&self, rep: &[Coef]) -> PResult<Coef> {
        Ok(ext(self.reduce(rep)?))
    }

    /// The element of a ground element.
    pub fn ground(&self, c: Coef) -> PResult<Coef> {
        self.element(&[c])
    }

    pub fn zero(&self) -> Coef {
        ext(vec![])
    }

    pub fn one(&self) -> Coef {
        ext(vec![self.dom.one()])
    }

    /// `self.generator`: `x` modulo the modulus.
    pub fn generator(&self) -> PResult<Coef> {
        self.element(&[self.dom.one(), self.dom.zero()])
    }

    pub fn add(&self, a: &[Coef], b: &[Coef]) -> Coef {
        ext(da::dup_add(a, b, &self.dom))
    }

    pub fn sub(&self, a: &[Coef], b: &[Coef]) -> Coef {
        ext(da::dup_sub(a, b, &self.dom))
    }

    pub fn neg(&self, a: &[Coef]) -> Coef {
        ext(da::dup_neg(a, &self.dom))
    }

    /// `(f.rep * g.rep) % mod`.
    pub fn mul(&self, a: &[Coef], b: &[Coef]) -> Coef {
        ext(self.product(a, b))
    }

    /// The reduced product. The modulus is monic, so only the work limit can
    /// stop the division.
    fn product(&self, a: &[Coef], b: &[Coef]) -> ExtRep {
        let product = da::dup_mul(a, b, &self.dom);
        crate::domain::or_stopped(self.reduce(&product), || vec![self.dom.one()])
    }

    /// `f**n` by squaring, reducing each product.
    pub fn pow(&self, a: &[Coef], n: usize) -> Coef {
        let mut r = vec![self.dom.one()];
        let mut b = a.to_vec();
        let mut n = n;
        while n > 0 {
            if n % 2 == 1 {
                r = self.product(&r, &b);
            }
            b = self.product(&b, &b);
            n /= 2;
        }
        ext(r)
    }

    /// `f._divcheck()`: `NotInvertible` for zero, and over a ring only the
    /// invertible constants divide (`NotImplementedError`).
    pub fn divcheck(&self, a: &[Coef]) -> PResult<()> {
        if a.is_empty() {
            return Err(PolyError::NotInvertible);
        }
        if self.dom.is_field() || (a.len() == 1 && is_unit(&self.dom, &a[0])) {
            return Ok(());
        }
        Err(PolyError::NotImplemented(
            "Only division by invertible constants is implemented.".into(),
        ))
    }

    /// `f.inverse()`.
    pub fn inverse(&self, a: &[Coef]) -> PResult<Coef> {
        self.divcheck(a)?;
        if self.dom.is_field() {
            Ok(ext(crate::euclidtools::dup_invert(
                a,
                &self.modulus,
                &self.dom,
            )?))
        } else {
            Ok(ext(da::dup_exquo(&[self.dom.one()], a, &self.dom)?))
        }
    }

    /// `K.exquo(f, g)`: polynomial division first; over a ground field,
    /// #28468 also permits a quotient that exists only modulo the modulus.
    pub fn exquo(&self, a: &[Coef], b: &[Coef]) -> PResult<Coef> {
        if b.is_empty() {
            return Err(PolyError::ZeroDivision);
        }
        let quotient = match da::dup_exquo(a, b, &self.dom) {
            Ok(q) => q,
            Err(PolyError::ExactQuotientFailed) if self.dom.is_field() => {
                let inverse = crate::euclidtools::dup_invert(b, &self.modulus, &self.dom)?;
                da::dup_mul(a, &inverse, &self.dom)
            }
            Err(error) => return Err(error),
        };
        self.element(&quotient)
    }

    /// `K.is_unit(a)`.
    pub fn is_unit(&self, a: &[Coef]) -> bool {
        if self.dom.is_field() {
            !a.is_empty()
        } else {
            a.len() == 1 && is_unit(&self.dom, &a[0])
        }
    }
}

/// `K.is_unit(c)` for a ground element.
fn is_unit(k: &Dom, c: &Coef) -> bool {
    if k.is_field() {
        return !c.is_zero();
    }
    k.is_one(c) || k.is_one(&k.neg(c))
}

/// `K.drop(*symbols)` of a domain.
pub fn drop_dom(k: &Dom, symbols: &[Gen]) -> PResult<Dom> {
    match k {
        Dom::Poly(r) | Dom::Frac(r) => {
            let keep: Vec<Gen> = r
                .symbols
                .iter()
                .filter(|s| !symbols.contains(s))
                .cloned()
                .collect();
            let dom = drop_dom(&r.dom, symbols)?;
            if keep.is_empty() {
                return Ok(dom);
            }
            let ring = crate::rings::PolyRing::with_order(keep, dom, r.order);
            Ok(match k {
                Dom::Poly(_) => Dom::Poly(ring),
                _ => Dom::Frac(ring),
            })
        }
        Dom::FinExt(e) => Ok(Dom::FinExt(Arc::new(e.drop_symbols(symbols)?))),
        _ => Ok(k.clone()),
    }
}

/// The finite extension rule of `Domain.unify(K0, K1)` (of characteristic
/// zero): two extensions unify as one over the other, an extension and
/// another domain as the extension over the unified ground domain. `None`
/// when neither is an extension.
pub fn unify(
    k0: &Dom,
    k1: &Dom,
    unify: &dyn Fn(&Dom, &Dom) -> PResult<Dom>,
) -> Option<PResult<Dom>> {
    let (k0, k1) = match (k0, k1) {
        (Dom::FinExt(_), _) => (k0, k1),
        (_, Dom::FinExt(_)) => (k1, k0),
        _ => return None,
    };
    let e0 = k0.fe();
    let r = (|| {
        if let Dom::FinExt(e1) = k1 {
            // `list(ordered([K0.modulus, K1.modulus]))[1] == K0.modulus`,
            // the moduli ordered by their printed forms.
            let (a, b) = if (&e0.mod_str, e0.dom.name()) > (&e1.mod_str, e1.dom.name()) {
                (e0, k1)
            } else {
                (e1.as_ref(), k0)
            };
            return Ok(Dom::FinExt(Arc::new(a.set_domain(b)?)));
        }
        let k1 = drop_dom(k1, std::slice::from_ref(&e0.symbol))?;
        let k1 = unify(&e0.dom, &k1)?;
        Ok(Dom::FinExt(Arc::new(e0.set_domain(&k1)?)))
    })();
    Some(r)
}

/// `K.ring`'s element of a representation: the polynomial ring
/// `K.domain[K.symbol]` and the polynomial.
pub fn rep_poly(e: &FinExtDom, rep: &[Coef]) -> (Arc<crate::rings::PolyRing>, Coef) {
    let ring = crate::rings::PolyRing::new(vec![e.symbol.clone()], e.dom.clone());
    let p = crate::rings::SPoly::from_dense(&ring, &crate::densebasic::Dmp::L(rep.to_vec()));
    (ring, Coef::Poly(Arc::new(p)))
}

/// `K.convert_from(a, K0)`: `ExtElem(K.ring.convert(a, K0) % K.mod)`.
pub fn convert_into(e: &FinExtDom, a: &Coef, k0: &Dom) -> PResult<Coef> {
    let rep: Vec<Coef> = match (k0, a) {
        (Dom::FinExt(e0), Coef::FinExt(r)) if **e0 == *e => return Ok(a.clone()),
        // An element of another extension in the same generator: its
        // polynomial (`from_MonogenicFiniteExtension`).
        (Dom::FinExt(e0), Coef::FinExt(r)) if e0.symbol == e.symbol => r
            .iter()
            .map(|c| e.dom.convert_from(c, &e0.dom))
            .collect::<PResult<_>>()?,
        (Dom::FinExt(e0), Coef::FinExt(r)) => {
            let (ring, p) = rep_poly(e0, r);
            vec![e.dom.convert_from(&p, &Dom::Poly(ring))?]
        }
        // A polynomial in the generator: its coefficients.
        (Dom::Poly(r), Coef::Poly(p)) if r.symbols == [e.symbol.clone()] => match p.to_dense() {
            crate::densebasic::Dmp::L(cs) => cs
                .iter()
                .map(|c| e.dom.convert_from(c, &r.dom))
                .collect::<PResult<_>>()?,
            _ => unreachable!("one generator"),
        },
        // A polynomial in the generator and others, over a ring with the
        // others: the coefficients in the generator.
        (Dom::Poly(r), Coef::Poly(p)) if r.symbols.contains(&e.symbol) => {
            let i = r.symbols.iter().position(|g| *g == e.symbol).unwrap();
            let rest: Vec<crate::rings::Gen> = r
                .symbols
                .iter()
                .filter(|g| **g != e.symbol)
                .cloned()
                .collect();
            let lower = crate::rings::PolyRing::with_order(rest, r.dom.clone(), r.order);
            let deg = p.degree_in(i).unwrap_or(0);
            let mut cs = vec![];
            for d in (0..=deg).rev() {
                let c = p.coeff_wrt(i, d);
                let terms = c.terms.iter().map(|(m, v)| {
                    let mut m = m.clone();
                    m.remove(i);
                    (m, v.clone())
                });
                let c = crate::rings::SPoly::from_terms(&lower, terms);
                let c = Coef::Poly(Arc::new(c));
                cs.push(e.dom.convert_from(&c, &Dom::Poly(lower.clone()))?);
            }
            cs
        }
        _ => vec![e.dom.convert_from(a, k0)?],
    };
    e.element(&rep)
}

#[cfg(test)]
#[path = "finext/exact_quotient_master_tests.rs"]
mod exact_quotient_master_tests;
