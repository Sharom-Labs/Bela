//! Sparse polynomials, from `sympy/polys/rings.py` (`PolyRing`,
//! `PolyElement`) and `heuristicgcd.py`: the elements of the polynomial
//! ring domains `K[x, y, ...]`.
//!
//! A polynomial is a map from monomials (exponent tuples) to nonzero
//! coefficients. Over exact domains SymPy's dict iteration order doesn't
//! affect any result, so the terms are kept sorted; over inexact domains
//! it decides how coefficient sums round, so the map also records SymPy's
//! insertion order (see [`termmap`]). Leading terms are selected using the
//! ring's monomial order, not necessarily the map's lexicographic order.
//!
//! Generators are opaque [`Gen`]s; `bela-core` provides them for
//! expressions.

pub mod big;
mod calculus;
mod coprime;
pub(crate) fn zz_coprime(f: &SPoly, g: &SPoly) -> bool {
    line_gcd::bound(f, g).map_or_else(|| coprime::coprime(f, g), |degree| degree == 0)
}
#[cfg(test)]
mod deflate_tests;
pub mod dense_source;
mod division;
mod gens;
#[cfg(test)]
mod heuristic_tests;
mod line_gcd;
mod ordered;
#[cfg(test)]
mod product_tests;
mod real_gcd;
mod sparse_gcd;
mod structure;
#[cfg(test)]
mod term_div_tests;
mod termmap;
mod terms;
#[cfg(test)]
mod truncation_tests;
mod zippel;

pub use gens::{Gen, GenKey, NamedGen};
pub use structure::symmetric_poly;
pub use termmap::TermMap;

use std::collections::{BTreeMap, btree_map::Entry};
use std::hash::Hash;
use std::sync::Arc;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::domain::{Coef, Dom, PResult, PolyError};
pub use crate::orderings::MonomialOrder;

/// The integer `p` of a ground element (an integer, or a constant
/// polynomial of one).
fn int_of(p: &Coef) -> Option<BigInt> {
    match p {
        Coef::Int(n) => Some(n.clone()),
        Coef::Poly(q) if q.is_ground() => int_of(&q.constant()),
        _ => None,
    }
}

/// `PolyRing(symbols, domain, lex)`.
#[derive(Clone, Debug)]
pub struct PolyRing {
    pub symbols: Vec<Gen>,
    pub dom: Dom,
    pub order: MonomialOrder,
    /// The hash of the rest, so that the many polynomials over one large
    /// ring don't look at each of its generators.
    digest: std::sync::OnceLock<u64>,
}

impl PartialEq for PolyRing {
    fn eq(&self, other: &Self) -> bool {
        self.symbols == other.symbols && self.dom == other.dom && self.order == other.order
    }
}

impl Eq for PolyRing {}

impl std::hash::Hash for PolyRing {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        use std::hash::{DefaultHasher, Hasher as _};
        let digest = self.digest.get_or_init(|| {
            let mut hasher = DefaultHasher::new();
            (&self.symbols, &self.dom, &self.order).hash(&mut hasher);
            hasher.finish()
        });
        state.write_u64(*digest);
    }
}

pub type Monom = Vec<usize>;

/// `PolyElement`: a polynomial in `ring`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct SPoly {
    pub ring: Arc<PolyRing>,
    pub terms: TermMap,
}

impl PolyRing {
    pub fn new(symbols: Vec<Gen>, dom: Dom) -> Arc<PolyRing> {
        PolyRing::with_order(symbols, dom, MonomialOrder::Lex)
    }

    /// A composite-domain constructor must reject generators already used
    /// by its ground domain, as `PolyRing.__new__` does. Trusted internal
    /// ring construction can keep the infallible `new` path.
    pub fn try_new(symbols: Vec<Gen>, dom: Dom) -> PResult<Arc<PolyRing>> {
        if let Dom::Poly(ground) | Dom::Frac(ground) = &dom
            && symbols.iter().any(|g| ground.symbols.contains(g))
        {
            return Err(PolyError::Other(
                "GeneratorsError: polynomial ring and it's ground domain share generators".into(),
            ));
        }
        Ok(Self::new(symbols, dom))
    }

    /// `PolyRing(symbols, domain, order)`.
    pub fn with_order(symbols: Vec<Gen>, dom: Dom, order: MonomialOrder) -> Arc<PolyRing> {
        Arc::new(PolyRing {
            symbols,
            dom,
            order,
            digest: Default::default(),
        })
    }

    pub fn ngens(&self) -> usize {
        self.symbols.len()
    }

    pub fn zero_monom(&self) -> Monom {
        vec![0; self.ngens()]
    }

    /// `str(K[x, y])`.
    pub fn name(&self) -> String {
        let syms: Vec<String> = self.symbols.iter().map(|g| g.0.name()).collect();
        format!("{}[{}]", self.dom.name(), syms.join(","))
    }
}

pub(crate) fn mono_mul(a: &[usize], b: &[usize]) -> Monom {
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}

/// `monomial_div`: `a / b`, or `None` if `b` doesn't divide `a`.
pub(crate) fn mono_div(a: &[usize], b: &[usize]) -> Option<Monom> {
    // Failed reducer candidates need no output monomial. Collecting
    // checked differences allocates even when a later component fails.
    if a.iter().zip(b).any(|(x, y)| x < y) {
        None
    } else {
        Some(a.iter().zip(b).map(|(x, y)| x - y).collect())
    }
}

impl SPoly {
    pub fn zero(ring: &Arc<PolyRing>) -> SPoly {
        SPoly {
            ring: ring.clone(),
            terms: TermMap::for_dom(&ring.dom),
        }
    }

    pub fn one(ring: &Arc<PolyRing>) -> SPoly {
        SPoly::ground(ring, ring.dom.one())
    }

    /// `ring.ground_new(c)`.
    pub fn ground(ring: &Arc<PolyRing>, c: Coef) -> SPoly {
        let mut p = SPoly::zero(ring);
        if !c.is_zero() {
            p.terms.insert(ring.zero_monom(), c);
        }
        p
    }

    /// `ring.gens[i]`.
    pub fn generator(ring: &Arc<PolyRing>, i: usize) -> SPoly {
        let mut m = ring.zero_monom();
        m[i] = 1;
        let mut p = SPoly::zero(ring);
        p.terms.insert(m, ring.dom.one());
        p
    }

    /// `ring.from_dict(terms)`, dropping zeros.
    pub fn from_terms(
        ring: &Arc<PolyRing>,
        terms: impl IntoIterator<Item = (Monom, Coef)>,
    ) -> SPoly {
        let k = &ring.dom;
        let mut p = SPoly::zero(ring);
        for (m, c) in terms {
            p.terms.iadd(k, m, c);
        }
        p
    }

    pub(crate) fn new_like(&self, terms: impl IntoIterator<Item = (Monom, Coef)>) -> SPoly {
        SPoly::from_terms(&self.ring, terms)
    }

    pub fn k(&self) -> &Dom {
        &self.ring.dom
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn is_one(&self) -> bool {
        self.terms.len() == 1
            && self
                .terms
                .get(&self.ring.zero_monom())
                .is_some_and(|c| self.k().is_one(c))
    }

    /// `f.is_ground`.
    pub fn is_ground(&self) -> bool {
        self.terms.is_empty()
            || (self.terms.len() == 1 && self.terms.contains_key(&self.ring.zero_monom()))
    }

    /// `f.leading_expv()` under the ring's order.
    pub fn leading_expv(&self) -> Option<&Monom> {
        self.leading_term().map(|(m, _)| m)
    }

    /// The leading `(monom, coeff)` under the ring's order.
    pub fn leading_term(&self) -> Option<(&Monom, &Coef)> {
        let order = self.ring.order;
        if order == MonomialOrder::Lex {
            return self.terms.iter().next_back();
        }
        self.terms.iter().max_by(|a, b| order.cmp(a.0, b.0))
    }

    /// `f.LC`.
    pub fn lc(&self) -> Coef {
        match self.leading_term() {
            Some((_, c)) => c.clone(),
            None => self.k().zero(),
        }
    }

    /// `f.LT`.
    pub fn lt(&self) -> (Monom, Coef) {
        match self.leading_term() {
            Some((m, c)) => (m.clone(), c.clone()),
            None => (self.ring.zero_monom(), self.k().zero()),
        }
    }

    /// `f.const()`.
    pub fn constant(&self) -> Coef {
        self.terms
            .get(&self.ring.zero_monom())
            .cloned()
            .unwrap_or_else(|| self.k().zero())
    }

    pub fn neg(&self) -> SPoly {
        let k = self.k();
        self.with_terms(self.terms.in_order().map(|(m, c)| (m.clone(), k.neg(c))))
    }

    /// A polynomial in this ring with the given distinct, nonzero terms,
    /// inserted in the given order.
    pub(crate) fn with_terms(&self, terms: impl IntoIterator<Item = (Monom, Coef)>) -> SPoly {
        let mut p = SPoly::zero(&self.ring);
        for (m, c) in terms {
            p.terms.insert(m, c);
        }
        p
    }

    pub fn add(&self, o: &SPoly) -> SPoly {
        let k = self.k();
        let mut p = self.clone();
        for (m, c) in o.terms.in_order() {
            let v = match p.terms.get(m) {
                Some(a) => k.add(a, c),
                None => c.clone(),
            };
            if v.is_zero() {
                p.terms.remove(m);
            } else {
                p.terms.insert(m.clone(), v);
            }
        }
        p
    }

    pub fn sub(&self, o: &SPoly) -> SPoly {
        self.add(&o.neg())
    }

    pub fn mul(&self, o: &SPoly) -> SPoly {
        if self.is_zero() || o.is_zero() {
            return SPoly::zero(&self.ring);
        }
        let k = self.k();
        // The products of coefficients are counted one by one; a term has an
        // exponent for every generator, of which there may be hundreds.
        bela_par::work::charge_with(|| {
            let terms = self.terms.len().saturating_mul(o.terms.len());
            terms.saturating_mul(self.ring.ngens() / 16)
        });
        if bela_par::work::stop() {
            bela_par::work::leave_if_stopped();
            // Not used; zero may be what a caller cannot have.
            return self.clone();
        }
        if self.terms.tracks_order() {
            // `PolyElement.__mul__`: accumulate in dict order.
            let mut p = SPoly::zero(&self.ring);
            for (m1, c1) in self.terms.in_order() {
                if bela_par::work::stop() {
                    bela_par::work::leave_if_stopped();
                    break;
                }
                for (m2, c2) in o.terms.in_order() {
                    p.terms.accumulate(k, mono_mul(m1, m2), k.mul(c1, c2));
                }
            }
            p.terms.retain(|_, c| !c.is_zero());
            return p;
        }
        let mut p: BTreeMap<Monom, Coef> = BTreeMap::new();
        for (m1, c1) in &self.terms {
            if bela_par::work::stop() {
                bela_par::work::leave_if_stopped();
                break;
            }
            for (m2, c2) in &o.terms {
                let m = mono_mul(m1, m2);
                let prod = k.mul(c1, c2);
                match p.entry(m) {
                    Entry::Occupied(mut entry) => {
                        let value = k.add(entry.get(), &prod);
                        entry.insert(value);
                    }
                    Entry::Vacant(entry) => {
                        entry.insert(prod);
                    }
                }
            }
        }
        p.retain(|_, c| !c.is_zero());
        SPoly {
            ring: self.ring.clone(),
            terms: p.into(),
        }
    }

    /// `sum(f*g for f, g in pairs)` in one accumulator, rather than a new
    /// polynomial per partial sum (which costs the size of the sum for
    /// every term added). `None` when the ground domain is inexact, whose
    /// sums depend on the order the terms are added in.
    pub fn dot<'a>(
        ring: &Arc<PolyRing>,
        pairs: impl IntoIterator<Item = (&'a SPoly, &'a SPoly)>,
    ) -> Option<SPoly> {
        let k = &ring.dom;
        if !k.is_exact() || TermMap::<Monom>::for_dom(k).tracks_order() {
            return None;
        }
        let mut p: BTreeMap<Monom, Coef> = BTreeMap::new();
        for (f, g) in pairs {
            for (m1, c1) in &f.terms {
                if bela_par::work::stop() {
                    bela_par::work::leave_if_stopped();
                    break;
                }
                for (m2, c2) in &g.terms {
                    let prod = k.mul(c1, c2);
                    match p.entry(mono_mul(m1, m2)) {
                        Entry::Occupied(mut entry) => {
                            let value = k.add(entry.get(), &prod);
                            entry.insert(value);
                        }
                        Entry::Vacant(entry) => {
                            entry.insert(prod);
                        }
                    }
                }
            }
        }
        p.retain(|_, c| !c.is_zero());
        Some(SPoly {
            ring: ring.clone(),
            terms: p.into(),
        })
    }

    /// `f**n` (SymPy raises `ValueError` for `0**0`).
    pub fn checked_pow(&self, n: usize) -> PResult<SPoly> {
        if n == 0 && self.is_zero() {
            return Err(PolyError::Value("0**0".into()));
        }
        Ok(self.pow(n))
    }

    pub fn pow(&self, n: usize) -> SPoly {
        if self.terms.tracks_order() {
            return self.pow_ordered(n);
        }
        let mut r = SPoly::one(&self.ring);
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

    pub fn mul_ground(&self, x: &Coef) -> SPoly {
        if x.is_zero() {
            return SPoly::zero(&self.ring);
        }
        let k = self.k();
        self.new_like(self.terms.in_order().map(|(m, c)| (m.clone(), k.mul(c, x))))
    }

    /// `f.quo_ground(x)`: in a ring, terms whose coefficient `x` doesn't
    /// divide are dropped, as SymPy does.
    pub fn quo_ground(&self, x: &Coef) -> PResult<SPoly> {
        let k = self.k();
        if x.is_zero() {
            return Err(PolyError::ZeroDivision);
        }
        if self.is_zero() || k.is_one(x) {
            return Ok(self.clone());
        }
        let mut terms = vec![];
        for (m, c) in self.terms.in_order() {
            // Over a ring, SymPy keeps only the terms `x` divides.
            if matches!(k, Dom::ZZ)
                && let (Coef::Int(numerator), Coef::Int(denominator)) = (c, x)
            {
                if let Some(quotient) = crate::intgcd::exact_quotient(numerator, denominator) {
                    terms.push((m.clone(), Coef::Int(quotient)));
                }
            } else if k.is_field() || k.rem(c, x)?.is_zero() {
                terms.push((m.clone(), k.quo(c, x)?));
            }
        }
        Ok(self.new_like(terms))
    }

    /// `f.trunc_ground(p)` (`rem_ground`).
    pub fn trunc_ground(&self, p: &Coef) -> PResult<SPoly> {
        if p.is_zero() {
            return Err(PolyError::ZeroDivision);
        }
        let k = self.k();
        let mut terms = vec![];
        for (m, c) in self.terms.in_order() {
            let c = trunc_ground_coefficient(k, c, p)?;
            terms.push((m.clone(), c));
        }
        Ok(self.new_like(terms))
    }

    /// `f.content()`.
    pub fn content(&self) -> Coef {
        let k = self.k();
        if let Some(c) = zz_content(k, self.terms.values()) {
            return c;
        }
        self.terms.values().fold(k.zero(), |a, c| k.gcd(&a, c))
    }

    /// `f.primitive()`.
    pub fn primitive(&self) -> PResult<(Coef, SPoly)> {
        let cont = self.content();
        if cont.is_zero() {
            return Ok((cont, self.clone()));
        }
        Ok((cont.clone(), self.quo_ground(&cont)?))
    }

    /// `f.monic()`.
    pub fn monic(&self) -> PResult<SPoly> {
        if self.is_zero() {
            Ok(self.clone())
        } else {
            self.quo_ground(&self.lc())
        }
    }

    /// `f.max_norm()`.
    pub fn max_norm(&self) -> Coef {
        let k = self.k();
        let mut best: Option<Coef> = None;
        for c in self.terms.values() {
            let a = k.abs(c);
            best = Some(match best {
                Some(b) if !k.lt(&b, &a) => b,
                _ => a,
            });
        }
        best.unwrap_or_else(|| k.zero())
    }

    /// `f.extract_ground(g)`.
    pub fn extract_ground(&self, g: &SPoly) -> PResult<(Coef, SPoly, SPoly)> {
        let k = self.k();
        let gcd = match zz_content(k, self.terms.values().chain(g.terms.values())) {
            Some(gcd) => gcd,
            None => k.gcd(&self.content(), &g.content()),
        };
        Ok((gcd.clone(), self.quo_ground(&gcd)?, g.quo_ground(&gcd)?))
    }

    /// `_term_div`: divide term `a` by term `b`, or `None`.
    pub(crate) fn term_div(
        &self,
        a: (&Monom, &Coef),
        b: (&Monom, &Coef),
    ) -> PResult<Option<(Monom, Coef)>> {
        let k = self.k();
        let monom = if b.0.len() == self.ring.ngens() && b.0.iter().all(|&e| e == 0) {
            Some(a.0.clone())
        } else {
            mono_div(a.0, b.0)
        };
        let Some(monom) = monom else {
            return Ok(None);
        };
        if matches!(k, Dom::ZZ)
            && let (Coef::Int(numerator), Coef::Int(denominator)) = (a.1, b.1)
        {
            if denominator.is_zero() {
                return Err(PolyError::ZeroDivision);
            }
            // Exact integer term division needs both results. Compute them
            // together instead of dividing once for rem and again for quo.
            // Truncating and floor quotients agree when the remainder is zero.
            return Ok(crate::intgcd::exact_quotient(numerator, denominator)
                .map(|quotient| (monom, Coef::Int(quotient))));
        }
        if !k.is_field() && !k.rem(a.1, b.1)?.is_zero() {
            return Ok(None);
        }
        Ok(Some((monom, k.quo(a.1, b.1)?)))
    }

    /// `f.div(g)`: multivariate division with remainder.
    pub fn div(&self, g: &SPoly) -> PResult<(SPoly, SPoly)> {
        self.div_impl::<true>(g)
    }

    fn div_impl<const QUOTIENT: bool>(&self, g: &SPoly) -> PResult<(SPoly, SPoly)> {
        if g.is_zero() {
            return Err(PolyError::ZeroDivision);
        }
        if self.is_zero() {
            return Ok((SPoly::zero(&self.ring), SPoly::zero(&self.ring)));
        }
        let k = self.k();
        let mut q = SPoly::zero(&self.ring);
        let mut r = SPoly::zero(&self.ring);
        let mut p = self.clone();
        let (gm, gc) = g.lt();
        while let Some((pm, pc)) = p.leading_term() {
            crate::domain::within_work()?;
            match self.term_div((pm, pc), (&gm, &gc))? {
                Some((m, c)) => {
                    if QUOTIENT {
                        q.iadd_term(m.clone(), c.clone());
                    }
                    let negc = k.neg(&c);
                    // Each term is looked up in the rest.
                    bela_par::work::charge(4 * g.terms.len());
                    for (gk, gv) in g.terms.in_order() {
                        p.iadd_term(mono_mul(gk, &m), k.mul(gv, &negc));
                    }
                }
                None => {
                    let key = pm.clone();
                    let (monom, coefficient) = p.terms.remove_entry(&key).expect("leading term");
                    r.iadd_term(monom, coefficient);
                }
            }
        }
        Ok((q, r))
    }

    pub fn iadd_term(&mut self, m: Monom, c: Coef) {
        let SPoly { ring, terms } = self;
        terms.iadd(&ring.dom, m, c);
    }

    /// `f.rem(g)`.
    pub fn rem(&self, g: &SPoly) -> PResult<SPoly> {
        Ok(self.div_impl::<false>(g)?.1)
    }

    /// `f.quo(g)`.
    pub fn quo(&self, g: &SPoly) -> PResult<SPoly> {
        Ok(self.div(g)?.0)
    }

    /// `f.exquo(g)`.
    pub fn exquo(&self, g: &SPoly) -> PResult<SPoly> {
        let (q, r) = self.div(g)?;
        if r.is_zero() {
            Ok(q)
        } else {
            Err(PolyError::ExactQuotientFailed)
        }
    }

    /// `f.degree(x_i)` (`-1` for zero, standing for SymPy's `-oo`).
    pub fn degree(&self, i: usize) -> i64 {
        self.terms.keys().map(|m| m[i] as i64).max().unwrap_or(-1)
    }

    /// `f.deflate(g)`: `(J, [f', g'])`.
    pub fn deflate(&self, g: &SPoly) -> (Vec<usize>, SPoly, SPoly) {
        let (j, mut polys) = self.deflate_many(std::slice::from_ref(g));
        let g = polys.pop().unwrap();
        let f = polys.pop().unwrap();
        (j, f, g)
    }

    /// Common exponent divisors of `self` and any number of other polynomials.
    /// Each result retains its own mathematical ring, just as pair deflation.
    pub fn deflate_many(&self, others: &[SPoly]) -> (Vec<usize>, Vec<SPoly>) {
        let polys = std::iter::once(self).chain(others);
        let j = self.deflation_factors(others);
        if j.iter().all(|&b| b == 1) {
            return (j, polys.cloned().collect());
        }
        let deflated = polys.map(|p| p.deflate_by(&j)).collect();
        (j, deflated)
    }

    fn deflation_factors(&self, others: &[SPoly]) -> Vec<usize> {
        let mut j = vec![0usize; self.ring.ngens()];
        for p in std::iter::once(self).chain(others) {
            for m in p.terms.keys() {
                for (e, d) in m.iter().zip(&mut j) {
                    if *d != 1 {
                        *d = d.gcd(e);
                    }
                }
            }
        }
        for d in &mut j {
            *d = (*d).max(1);
        }
        j
    }

    fn deflate_by(&self, j: &[usize]) -> SPoly {
        self.new_like(
            self.terms
                .iter()
                .map(|(m, c)| (m.iter().zip(j).map(|(a, b)| a / b).collect(), c.clone())),
        )
    }

    /// `f.inflate(J)`.
    pub fn inflate(&self, j: &[usize]) -> SPoly {
        self.new_like(
            self.terms
                .iter()
                .map(|(m, c)| (m.iter().zip(j).map(|(a, b)| a * b).collect(), c.clone())),
        )
    }

    /// `f.evaluate(x_0, a)`: a polynomial in the remaining generators, or a
    /// ground element for a univariate ring.
    pub fn evaluate_first(&self, a: &Coef) -> Result<SPoly, Coef> {
        let k = self.k();
        // Each power of `a` once: the terms share few distinct exponents.
        let mut pows = std::collections::HashMap::new();
        let mut pow = |e| pows.entry(e).or_insert_with(|| k.pow(a, e)).clone();
        if self.ring.ngens() == 1 {
            let mut r = k.zero();
            for (m, c) in self.terms.in_order() {
                if bela_par::work::stop() {
                    break;
                }
                r = k.add(&r, &k.mul(c, &pow(m[0])));
            }
            return Err(r);
        }
        let ring = PolyRing::new(self.ring.symbols[1..].to_vec(), k.clone());
        let mut p = SPoly::zero(&ring);
        for (m, c) in self.terms.in_order() {
            if bela_par::work::stop() {
                break;
            }
            let v = k.mul(c, &pow(m[0]));
            p.iadd_term(m[1..].to_vec(), v);
        }
        Ok(p)
    }

    /// `f.set_ring(new_ring)`: reorder generators (all must exist in the new
    /// ring) and convert coefficients.
    pub fn set_ring(&self, new: &Arc<PolyRing>) -> PResult<SPoly> {
        if *self.ring == **new {
            return Ok(SPoly {
                ring: new.clone(),
                terms: self.terms.clone(),
            });
        }
        let mut terms = vec![];
        for (m, c) in self.terms.in_order() {
            let mut nm = vec![0; new.ngens()];
            for (j, g) in self.ring.symbols.iter().enumerate() {
                match new.symbols.iter().position(|x| x == g) {
                    Some(i) => nm[i] = m[j],
                    None if m[j] == 0 => {}
                    None => return Err(PolyError::Other("unable to drop generators".into())),
                }
            }
            terms.push((nm, new.dom.convert_from(c, &self.ring.dom)?));
        }
        Ok(SPoly::from_terms(new, terms))
    }

    /// `f.clear_denoms()`: `(common, f*common)` over a field with a ring.
    pub fn clear_denoms(&self) -> (Coef, SPoly) {
        let k = self.k();
        if !k.is_field() || !k.has_assoc_ring() {
            return (k.one(), self.clone());
        }
        let ring = k.get_ring();
        let mut common = ring.one();
        for c in self.terms.values() {
            common = ring.lcm(&common, &k.denom(c).to_ring());
        }
        let cq = k.convert_from(&common, &ring).expect("ZZ into QQ");
        (common, self.mul_ground(&cq))
    }

    /// `f.cancel(g)`: `(p, q)` with `f/g = p/q` in lowest terms and `q`'s
    /// leading coefficient canonical.
    pub fn cancel(&self, g: &SPoly) -> PResult<(SPoly, SPoly)> {
        let ring = &self.ring;
        if self.is_zero() {
            return Ok((self.clone(), SPoly::one(ring)));
        }
        let k = &ring.dom;
        let (p, q) = if !(k.is_field() && k.has_assoc_ring()) {
            let (_, p, q) = self.cofactors(g)?;
            (p, q)
        } else {
            let zr = PolyRing::with_order(ring.symbols.clone(), k.get_ring(), ring.order);
            let (cq, f) = self.clear_denoms();
            let (cp, g) = g.clear_denoms();
            let (f, g) = (f.set_ring(&zr)?, g.set_ring(&zr)?);
            let (_, p, q) = f.cofactors(&g)?;
            let zz = &zr.dom;
            let h = zz.gcd(&cp, &cq);
            let (cp, cq) = (zz.quo(&cp, &h)?, zz.quo(&cq, &h)?);
            let (p, q) = (p.set_ring(ring)?, q.set_ring(ring)?);
            (
                p.mul_ground(&k.convert_from(&cp, zz)?),
                q.mul_ground(&k.convert_from(&cq, zz)?),
            )
        };
        let u = q.canonical_unit();
        if k.is_one(&u) {
            Ok((p, q))
        } else if k.is_one(&k.neg(&u)) {
            Ok((p.neg(), q.neg()))
        } else {
            Ok((p.mul_ground(&u), q.mul_ground(&u)))
        }
    }

    /// `f.canonical_unit()`.
    pub fn canonical_unit(&self) -> Coef {
        self.k().canonical_unit(&self.lc())
    }

    /// `f.sort_key()`: `(len(f), f.terms())`, terms by decreasing monomial.
    pub fn cmp_key(&self, o: &SPoly) -> std::cmp::Ordering {
        self.terms.len().cmp(&o.terms.len()).then_with(|| {
            for ((m1, c1), (m2, c2)) in self.terms.iter().rev().zip(o.terms.iter().rev()) {
                let ord = m1.cmp(m2).then_with(|| coef_cmp(self.k(), c1, c2));
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            std::cmp::Ordering::Equal
        })
    }

    // -- gcd ------------------------------------------------------------------------

    /// `f.gcd(g)`.
    pub fn gcd(&self, g: &SPoly) -> PResult<SPoly> {
        Ok(self.cofactors(g)?.0)
    }

    /// A bounded, certified ZZ gcd (or `None` to keep the caller's full
    /// fallback). Never builds a recursive dense polynomial.
    pub fn gcd_certified_zz(&self, g: &SPoly) -> PResult<Option<SPoly>> {
        match line_gcd::bound(self, g) {
            Some(0) => Ok(
                zz_content(self.k(), self.terms.values().chain(g.terms.values()))
                    .map(|c| SPoly::ground(&self.ring, c)),
            ),
            Some(d) if zippel::eligible(self, g) => {
                Ok(zippel::certified(self, g, Some(d))?.map(|r| r.0))
            }
            _ => Ok(None),
        }
    }

    /// `f.lcm(g)`.
    pub fn lcm(&self, g: &SPoly) -> PResult<SPoly> {
        if self.is_zero() || g.is_zero() {
            if self.ring != g.ring {
                return Err(PolyError::Value(
                    "self and f must have the same ring".into(),
                ));
            }
            return Ok(SPoly::zero(&self.ring));
        }
        let k = self.k();
        if k.is_field() {
            let h = self.mul(g).quo(&self.gcd(g)?)?;
            return h.monic();
        }
        let (fc, f) = self.primitive()?;
        let (gc, g) = g.primitive()?;
        let c = k.lcm(&fc, &gc);
        let h = f.mul(&g).quo(&f.gcd(&g)?)?;
        Ok(h.mul_ground(&c))
    }

    /// `f.cofactors(g)`: `(h, f/h, g/h)`.
    pub fn cofactors(&self, g: &SPoly) -> PResult<(SPoly, SPoly, SPoly)> {
        if self.is_zero() && g.is_zero() {
            let z = SPoly::zero(&self.ring);
            return Ok((z.clone(), z.clone(), z));
        }
        if self.is_zero() {
            return Ok(g.gcd_zero());
        }
        if g.is_zero() {
            let (h, cfg, cff) = self.gcd_zero();
            return Ok((h, cff, cfg));
        }
        if self.terms.len() == 1 {
            return self.gcd_monom(g);
        }
        if g.terms.len() == 1 {
            let (h, cfg, cff) = g.gcd_monom(self)?;
            return Ok((h, cff, cfg));
        }
        let j = self.deflation_factors(std::slice::from_ref(g));
        if j.iter().all(|&e| e == 1) {
            return self.gcd_raw(g);
        }
        let (h, cff, cfg) = self.deflate_by(&j).gcd_raw(&g.deflate_by(&j))?;
        Ok((h.inflate(&j), cff.inflate(&j), cfg.inflate(&j)))
    }

    /// `g._gcd_zero(f)` with `f = 0`: `(h, cff, cfg)` for `gcd(0, g)`.
    fn gcd_zero(&self) -> (SPoly, SPoly, SPoly) {
        let (one, zero) = (SPoly::one(&self.ring), SPoly::zero(&self.ring));
        if self.k().is_nonnegative(&self.lc()) {
            (self.clone(), zero, one)
        } else {
            (self.neg(), zero, one.neg())
        }
    }

    /// `f._gcd_monom(g)` for a single-term `f`.
    fn gcd_monom(&self, g: &SPoly) -> PResult<(SPoly, SPoly, SPoly)> {
        let k = self.k();
        let (mf, cf) = self
            .terms
            .iter()
            .next()
            .map(|(m, c)| (m.clone(), c.clone()))
            .unwrap();
        let (mut mg_, mut cg_) = (mf.clone(), cf.clone());
        for (mg, cg) in g.terms.in_order() {
            mg_ = mg_.iter().zip(mg).map(|(a, b)| *a.min(b)).collect();
            cg_ = k.gcd(&cg_, cg);
        }
        let h = self.new_like([(mg_.clone(), cg_.clone())]);
        let cff = self.new_like([(mono_div(&mf, &mg_).unwrap(), k.quo(&cf, &cg_)?)]);
        let mut t = vec![];
        for (mg, cg) in g.terms.in_order() {
            t.push((mono_div(mg, &mg_).unwrap(), k.quo(cg, &cg_)?));
        }
        Ok((h, cff, self.new_like(t)))
    }

    /// `f._gcd(g)`: certified sparse modular images for large sparse ZZ/QQ
    /// boxes; retain the heuristic for small inputs and rejected guesses.
    fn gcd_raw(&self, g: &SPoly) -> PResult<(SPoly, SPoly, SPoly)> {
        match self.k() {
            Dom::ZZ => crate::integer_backend::sparse_gcd(self, g),
            Dom::QQ => self.gcd_qq(g),
            Dom::ZZ_I | Dom::QQ_I if let Some(found) = real_gcd::gcd(self, g) => found,
            Dom::ZZ_I if self.ring.ngens() >= 2 && coprime::coprime(self, g) => {
                let (h, a, b) = self.extract_ground(g)?;
                Ok((Self::ground(&self.ring, h), a, b))
            }
            _ => self.gcd_dense(g),
        }
    }

    fn gcd_qq(&self, g: &SPoly) -> PResult<(SPoly, SPoly, SPoly)> {
        let ring = &self.ring;
        let zring = PolyRing::with_order(ring.symbols.clone(), Dom::ZZ, ring.order);
        let (cf, f) = self.clear_denoms();
        let (cg, g) = g.clear_denoms();
        let (f, g) = (f.set_ring(&zring)?, g.set_ring(&zring)?);
        let (h, cff, cfg) = f.gcd_raw(&g)?;
        let h = h.set_ring(ring)?;
        let (c, h) = (h.lc(), h.monic()?);
        let q = &ring.dom;
        let cff = cff
            .set_ring(ring)?
            .mul_ground(&q.quo(&c, &q.convert_from(&cf, &Dom::ZZ)?)?);
        let cfg = cfg
            .set_ring(ring)?
            .mul_ground(&q.quo(&c, &q.convert_from(&cg, &Dom::ZZ)?)?);
        Ok((h, cff, cfg))
    }

    /// `ring.dmp_inner_gcd(f, g)`, through the dense representation.
    fn gcd_dense(&self, g: &SPoly) -> PResult<(SPoly, SPoly, SPoly)> {
        let u = self.ring.ngens() - 1;
        let k = self.k();
        let (h, cff, cfg) =
            crate::euclidtools::dmp_inner_gcd(&self.to_dense(), &g.to_dense(), u, k)?;
        Ok((
            SPoly::from_dense(&self.ring, &h),
            SPoly::from_dense(&self.ring, &cff),
            SPoly::from_dense(&self.ring, &cfg),
        ))
    }

    /// `f.to_dense()`.
    pub fn to_dense(&self) -> crate::densebasic::Dmp {
        let terms: Vec<_> = self
            .terms
            .iter()
            .map(|(m, c)| (m.clone(), c.clone()))
            .collect();
        crate::densebasic::dmp_from_dict(&terms, self.ring.ngens() - 1, self.k())
    }

    /// `ring.from_dense(f)`.
    pub fn from_dense(ring: &Arc<PolyRing>, f: &crate::densebasic::Dmp) -> SPoly {
        SPoly::from_terms(ring, crate::densebasic::dmp_to_dict(f, ring.ngens() - 1))
    }
}

/// Compare ground elements as Python's `<` does.
pub fn coef_cmp(k: &Dom, a: &Coef, b: &Coef) -> std::cmp::Ordering {
    if a == b {
        std::cmp::Ordering::Equal
    } else if k.lt(a, b) {
        std::cmp::Ordering::Less
    } else {
        std::cmp::Ordering::Greater
    }
}

/// The gcd of integer coefficients (`K.gcd` folded from zero, as
/// `content` does), or `None` outside `ZZ`. Over `ZZ` the gcd is
/// associative and commutative and `gcd(1, c) = 1`, so the fold starts from
/// the shortest coefficient (each later step is then one cheap reduction of
/// a long coefficient) and stops at one. The result is the same.
fn zz_content<'a>(k: &Dom, coeffs: impl Iterator<Item = &'a Coef> + Clone) -> Option<Coef> {
    if *k != Dom::ZZ {
        return None;
    }
    let ints = coeffs.map(|c| match c {
        Coef::Int(c) => Some(c),
        _ => None,
    });
    let mut shortest: Option<&BigInt> = None;
    for c in ints.clone() {
        let c = c?;
        if shortest.is_none_or(|s| c.bits() < s.bits()) {
            shortest = Some(c);
        }
    }
    let Some(shortest) = shortest else {
        return Some(k.zero());
    };
    let mut g = shortest.abs();
    for c in ints {
        if g.is_one() {
            break;
        }
        g = crate::intgcd::gcd(&g, c?);
    }
    Some(Coef::Int(g))
}

const HEU_GCD_MAX: usize = 6;

/// `heugcd(f, g)` from `heuristicgcd.py`: heuristic gcd over `ZZ` (no
/// fallback: SymPy raises `HeuristicGCDFailed`).
pub fn heugcd(f: &SPoly, g: &SPoly) -> PResult<(SPoly, SPoly, SPoly)> {
    // Both standalone engine calls and the shared native operation's default
    // heugcd leaf enter here. Keep selection in the owning engine, not in an
    // adapter (whose source-level dispatch can still be overridden).
    let bound = line_gcd::bound(f, g);
    if bound == Some(0) || (bound.is_none() && coprime::coprime(f, g)) {
        let (gcd, f, g) = f.extract_ground(g)?;
        return Ok((SPoly::ground(&f.ring, gcd), f, g));
    }
    let modular = zippel::eligible(f, g);
    if (bound.is_some() || modular)
        && let Some(result) = f.sparse_cofactor_gcd(g)?
        && bound.is_none_or(|d| line_gcd::degree(&result.0) == Some(d))
    {
        return Ok(result);
    }
    if modular && let Some(result) = zippel::certified(f, g, bound)? {
        return Ok(result);
    }
    heugcd_heuristic(f, g)
}

fn heugcd_heuristic(f: &SPoly, g: &SPoly) -> PResult<(SPoly, SPoly, SPoly)> {
    if f.ring.ngens() == 0 {
        return Err(PolyError::Other(
            "IndexError: tuple index out of range".into(),
        ));
    }
    // SymPy's heuristic (unlike the general gcd entry point) divides by
    // the zero leading coefficient here. Return its error, never panic
    // inside BigInt division or bypass the quirk via the sparse shortcut.
    if f.is_zero() || g.is_zero() {
        return Err(PolyError::ZeroDivision);
    }
    let ring = &f.ring;
    let k = &Dom::ZZ;
    if ring.dom == Dom::ZZ
        && ring.ngens() >= 3
        && let Some(result) = f.sparse_cofactor_gcd(g)?
    {
        return Ok(result);
    }
    let (gcd, f, g) = f.extract_ground(g)?;
    let f_norm = f.max_norm().as_int().clone();
    let g_norm = g.max_norm().as_int().clone();
    let b: BigInt = 2 * f_norm.clone().min(g_norm.clone()) + 29;
    let mut x = b.clone().min(99 * b.sqrt()).max(
        2 * f_norm
            .div_floor(&f.lc().as_int().abs())
            .min(g_norm.div_floor(&g.lc().as_int().abs()))
            + 4,
    );
    for _ in 0..HEU_GCD_MAX {
        let xc = Coef::Int(x.clone());
        let ff = f.evaluate_first(&xc);
        let gg = g.evaluate_first(&xc);
        crate::domain::within_work()?;
        let nonzero = |e: &Result<SPoly, Coef>| match e {
            Ok(p) => !p.is_zero(),
            Err(c) => !c.is_zero(),
        };
        if nonzero(&ff) && nonzero(&gg) {
            let (h, cff, cfg) = match (ff, gg) {
                (Err(a), Err(b)) => {
                    let h = k.gcd(&a, &b);
                    let (ca, cb) = (k.quo(&a, &h)?, k.quo(&b, &h)?);
                    (Err(h), Err(ca), Err(cb))
                }
                (Ok(a), Ok(b)) => {
                    let (h, ca, cb) = heugcd_heuristic(&a, &b)?;
                    (Ok(h), Ok(ca), Ok(cb))
                }
                _ => unreachable!("same ring"),
            };
            let h = gcd_interpolate(h, &x, ring)?.primitive()?.1;
            let (cff_, r) = f.div(&h)?;
            if r.is_zero() {
                let (cfg_, r) = g.div(&h)?;
                if r.is_zero() {
                    return Ok((h.mul_ground(&gcd), cff_, cfg_));
                }
            }
            let cff = gcd_interpolate(cff, &x, ring)?;
            let (h, r) = f.div(&cff)?;
            if r.is_zero() {
                let (cfg_, r) = g.div(&h)?;
                if r.is_zero() {
                    return Ok((h.mul_ground(&gcd), cff, cfg_));
                }
            }
            let cfg = gcd_interpolate(cfg, &x, ring)?;
            let (h, r) = g.div(&cfg)?;
            if r.is_zero() {
                let (cff_, r) = f.div(&h)?;
                if r.is_zero() {
                    return Ok((h.mul_ground(&gcd), cff_, cfg));
                }
            }
        }
        let p: BigInt = 73794 * &x * x.sqrt().sqrt();
        x = p.div_floor(&BigInt::from(27011));
    }
    Err(PolyError::HeuristicGCDFailed)
}

/// `_gcd_interpolate(h, x, ring)`.
fn gcd_interpolate(h: Result<SPoly, Coef>, x: &BigInt, ring: &Arc<PolyRing>) -> PResult<SPoly> {
    let mut f = SPoly::zero(ring);
    let mut i = 0usize;
    let charge = |h: &BigInt| {
        bela_par::work::charge_with(|| (h.bits().saturating_mul(x.bits()) >> 16) as usize);
        crate::domain::arith::before_long(h.bits());
    };
    match h {
        Err(c) => {
            let mut h = c.as_int().clone();
            let half = x.div_floor(&BigInt::from(2));
            while !h.is_zero() {
                // Of a high degree, this is long division of very long numbers.
                charge(&h);
                crate::domain::within_work()?;
                let mut g = h.mod_floor(x);
                if g > half {
                    g -= x;
                }
                h = (&h - &g).div_floor(x);
                if !g.is_zero() {
                    f.terms.insert(vec![i], Coef::Int(g));
                }
                i += 1;
            }
        }
        Ok(mut h) => {
            let xc = Coef::Int(x.clone());
            while !h.is_zero() {
                for c in h.terms.values() {
                    charge(c.as_int());
                }
                crate::domain::within_work()?;
                let g = h.trunc_ground(&xc)?;
                h = h.sub(&g).quo_ground(&xc)?;
                for (m, c) in g.terms.in_order() {
                    let mut nm = vec![i];
                    nm.extend(m);
                    f.terms.insert(nm, c.clone());
                }
                i += 1;
            }
        }
    }
    if f.lc().as_int().is_negative() {
        Ok(f.neg())
    } else {
        Ok(f)
    }
}

/// `_unify_gens(f_gens, g_gens)`: merge two generator lists, keeping the
/// common ones in a consistent order.
pub fn unify_gens<T: Clone + PartialEq>(f_gens: &[T], g_gens: &[T]) -> Vec<T> {
    let (mut f_gens, mut g_gens) = (f_gens.to_vec(), g_gens.to_vec());
    if f_gens == g_gens {
        return f_gens;
    }
    let (mut gens, mut common, mut k) = (vec![], vec![], 0);
    for g in &f_gens {
        if g_gens.contains(g) {
            common.push(g.clone());
        }
    }
    for g in g_gens.iter_mut() {
        if common.contains(g) {
            *g = common[k].clone();
            k += 1;
        }
    }
    for g in &common {
        let i = f_gens.iter().position(|x| x == g).unwrap();
        gens.extend(f_gens[..i].iter().cloned());
        f_gens = f_gens[i + 1..].to_vec();
        let i = g_gens.iter().position(|x| x == g).unwrap();
        gens.extend(g_gens[..i].iter().cloned());
        g_gens = g_gens[i + 1..].to_vec();
        gens.push(g.clone());
    }
    gens.extend(f_gens);
    gens.extend(g_gens);
    gens
}

/// Coefficient truncation shared by both monomial storage widths.
fn trunc_ground_coefficient(k: &Dom, c: &Coef, p: &Coef) -> PResult<Coef> {
    Ok(if *k == Dom::ZZ {
        let (c, p) = (c.as_int(), p.as_int());
        if let Some(modulus) = p.to_u64()
            && let Some(remainder) = crate::intgcd::word_mod_floor(c, modulus)
        {
            let balanced = if remainder > modulus / 2 {
                remainder as i128 - modulus as i128
            } else {
                remainder as i128
            };
            return Ok(Coef::Int(BigInt::from(balanced)));
        }
        let r = c.mod_floor(p);
        if r > p.div_floor(&BigInt::from(2)) {
            Coef::Int(r - p)
        } else {
            Coef::Int(r)
        }
    } else if *k == Dom::QQ {
        return Err(PolyError::Type("unsupported operand type(s) for %".into()));
    } else if let (Coef::Poly(c), Some(n)) = (c, int_of(p)) {
        // `coeff % p` of a polynomial is its `trunc_ground(p)`.
        let pk = c.k().convert_from(&Coef::Int(n), &Dom::ZZ)?;
        Coef::Poly(Arc::new(c.trunc_ground(&pk)?))
    } else {
        k.rem(c, p)?
    })
}
