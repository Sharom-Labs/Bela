//! Group homomorphisms (SymPy's `homomorphisms.py`) between permutation
//! groups, finitely presented groups and free groups.
//!
//! The groups are reached through [`Groups`], which the bindings
//! implement on the Python group objects (each of whose methods is itself
//! in Rust): the algorithms here — applying and inverting a homomorphism,
//! its image and kernel, checking that images define one, searching for
//! isomorphisms — only need the group operations it lists.
//! [`isomorphism`] holds the isomorphism search and the orbit and block
//! actions.

pub mod isomorphism;

use std::cmp::Ordering;

use num_bigint::BigInt;
use num_traits::{One as _, Zero as _};

use crate::coset_table::CosetTable;
use crate::free_groups::Word;
use crate::{Error, Result};

/// The kinds of groups a homomorphism is between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Perm,
    Fp,
    Free,
}

/// A group order, as SymPy computes and compares them: a rational (an
/// `FpSubgroup`'s order is a quotient), or infinity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrderVal {
    Finite(BigInt, BigInt),
    Infinite,
}

impl OrderVal {
    pub fn int(n: impl Into<BigInt>) -> OrderVal {
        OrderVal::Finite(n.into(), BigInt::one())
    }

    pub fn mul(&self, o: &OrderVal) -> OrderVal {
        match (self, o) {
            (OrderVal::Finite(a, b), OrderVal::Finite(c, d)) => OrderVal::Finite(a * c, b * d),
            _ => OrderVal::Infinite,
        }
    }

    /// `==` of the values.
    pub fn same(&self, o: &OrderVal) -> bool {
        match (self, o) {
            (OrderVal::Finite(a, b), OrderVal::Finite(c, d)) => a * d == c * b,
            (OrderVal::Infinite, OrderVal::Infinite) => true,
            _ => false,
        }
    }

    pub fn is_one(&self) -> bool {
        self.same(&OrderVal::int(1))
    }

    pub fn cmp_finite(&self, o: &OrderVal) -> Option<Ordering> {
        match (self, o) {
            (OrderVal::Finite(a, b), OrderVal::Finite(c, d)) => Some((a * d).cmp(&(c * b))),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<BigInt> {
        match self {
            OrderVal::Finite(a, b) if !b.is_zero() && (a % b).is_zero() => Some(a / b),
            _ => None,
        }
    }
}

/// The group operations the homomorphism algorithms use.
pub trait Groups {
    type G: Clone;
    type E: Clone;

    fn kind(&mut self, g: &Self::G) -> Result<Kind>;
    fn identity(&mut self, g: &Self::G) -> Result<Self::E>;
    fn mul(&mut self, a: &Self::E, b: &Self::E) -> Result<Self::E>;
    fn pow(&mut self, a: &Self::E, n: i64) -> Result<Self::E>;
    fn eq(&mut self, a: &Self::E, b: &Self::E) -> Result<bool>;
    fn is_identity(&mut self, a: &Self::E) -> Result<bool>;
    /// `a in g`.
    fn contains(&mut self, g: &Self::G, a: &Self::E) -> Result<bool>;
    fn order(&mut self, g: &Self::G) -> Result<OrderVal>;
    fn generators(&mut self, g: &Self::G) -> Result<Vec<Self::E>>;
    /// All elements of a finite permutation group, in `generate()` order.
    fn elements(&mut self, g: &Self::G) -> Result<Vec<Self::E>>;
    fn random(&mut self, g: &Self::G) -> Result<Self::E>;
    /// The letters of a free group word (`w[i]` for `i < len(w)`).
    fn letters(&mut self, w: &Self::E) -> Result<Vec<Self::E>>;
    /// The syllable exponents of a free group word (`w.array_form`).
    fn exponents(&mut self, w: &Self::E) -> Result<Vec<i64>>;
    /// The array form of a free-group element, using its group's indices.
    fn word(&mut self, w: &Self::E) -> Result<Word>;
    fn coset_limit(&mut self, g: &Self::G) -> Result<usize>;
    /// `list(set(values))`, in Python's set order.
    fn dedup_set(&mut self, values: &[Self::E]) -> Result<Vec<Self::E>>;
    /// `G.subgroup(values)` of a permutation group.
    fn perm_subgroup(&mut self, g: &Self::G, values: &[Self::E]) -> Result<Self::G>;
    /// `PermutationGroup(gens)`.
    fn perm_group(&mut self, gens: &[Self::E]) -> Result<Self::G>;
    /// `FpSubgroup(G, gens, normal)`.
    fn fp_subgroup(&mut self, g: &Self::G, gens: &[Self::E], normal: bool) -> Result<Self::G>;
    fn strong_gens(&mut self, g: &Self::G) -> Result<Vec<Self::E>>;
    /// `G._strong_gens_slp[x]`.
    fn strong_gens_slp(&mut self, g: &Self::G, x: &Self::E) -> Result<Vec<Self::E>>;
    fn generator_product(
        &mut self,
        g: &Self::G,
        x: &Self::E,
        original: bool,
    ) -> Result<Vec<Self::E>>;
    /// `G.reduce(x)` of a finitely presented group.
    fn reduce(&mut self, g: &Self::G, x: &Self::E) -> Result<Self::E>;
    /// `G.equals(a, b)` of a finitely presented group (`None`: unknown).
    fn fp_equals(&mut self, g: &Self::G, a: &Self::E, b: &Self::E) -> Result<Option<bool>>;
    /// `G.make_confluent()`.
    fn make_confluent(&mut self, g: &Self::G) -> Result<bool>;
    /// The relators of a presentation of the domain (a finitely presented
    /// or free group, or `presentation()` of a permutation group) as
    /// `(generator index, exponent)` syllables.
    fn relators(&mut self, g: &Self::G) -> Result<Vec<Vec<(usize, i64)>>>;
    fn is_subgroup(&mut self, h: &Self::G, g: &Self::G) -> Result<bool>;
    fn is_abelian(&mut self, g: &Self::G) -> Result<bool>;
    /// `simplify_presentation(G)` of a finitely presented group.
    fn simplify(&mut self, g: &Self::G) -> Result<Self::G>;
    /// `G._to_perm_group()`: the permutation group and the isomorphism.
    #[allow(clippy::type_complexity)]
    fn to_perm_group(&mut self, g: &Self::G) -> Result<(Self::G, Hom<Self::G, Self::E>)>;
}

/// A homomorphism: the images of the domain's generators and the caches
/// SymPy keeps.
#[derive(Clone)]
pub struct Hom<G, E> {
    pub domain: G,
    pub codomain: G,
    pub images: Vec<(E, E)>,
    pub inverses: Option<Vec<(E, E)>>,
    pub kernel: Option<G>,
    pub image: Option<G>,
}

/// The value of `k` in an association list, by `eq`.
fn lookup<S: Groups>(s: &mut S, list: &[(S::E, S::E)], k: &S::E) -> Result<Option<S::E>> {
    for (a, b) in list {
        if s.eq(a, k)? {
            return Ok(Some(b.clone()));
        }
    }
    Ok(None)
}

impl<G: Clone, E: Clone> Hom<G, E> {
    pub fn new(domain: G, codomain: G, images: Vec<(E, E)>) -> Hom<G, E> {
        Hom {
            domain,
            codomain,
            images,
            inverses: None,
            kernel: None,
            image: None,
        }
    }
}

/// `image()`.
pub fn image<S: Groups>(s: &mut S, h: &mut Hom<S::G, S::E>) -> Result<S::G> {
    if let Some(i) = &h.image {
        return Ok(i.clone());
    }
    let values: Vec<S::E> = h.images.iter().map(|e| e.1.clone()).collect();
    let values = s.dedup_set(&values)?;
    let im = if s.kind(&h.codomain)? == Kind::Perm {
        s.perm_subgroup(&h.codomain, &values)?
    } else {
        s.fp_subgroup(&h.codomain, &values, false)?
    };
    h.image = Some(im.clone());
    Ok(im)
}

/// `w*inverses[x]`, or with `x**-1`'s inverse.
fn times_inverse<S: Groups>(s: &mut S, inv: &[(S::E, S::E)], w: &S::E, x: &S::E) -> Result<S::E> {
    if let Some(v) = lookup(s, inv, x)? {
        return s.mul(w, &v);
    }
    let xi = s.pow(x, -1)?;
    let v = lookup(s, inv, &xi)?.ok_or_else(|| Error::value("KeyError: element"))?;
    let vi = s.pow(&v, -1)?;
    s.mul(w, &vi)
}

/// `_invs()`: preimages of the image's (strong) generators.
fn invs<S: Groups>(s: &mut S, h: &mut Hom<S::G, S::E>) -> Result<Vec<(S::E, S::E)>> {
    let im = image(s, h)?;
    let mut inverses: Vec<(S::E, S::E)> = Vec::new();
    for (k, v) in h.images.clone() {
        if lookup(s, &inverses, &v)?.is_none() && !s.is_identity(&v)? {
            inverses.push((v, k));
        }
    }
    let perm = s.kind(&h.codomain)? == Kind::Perm;
    let gens = if perm {
        s.strong_gens(&im)?
    } else {
        s.generators(&im)?
    };
    for g in gens {
        if lookup(s, &inverses, &g)?.is_some() || s.is_identity(&g)? {
            continue;
        }
        let mut w = s.identity(&h.domain)?;
        let parts: Vec<S::E> = if perm {
            let mut p = s.strong_gens_slp(&im, &g)?;
            p.reverse();
            p
        } else {
            return Err(Error::type_(
                "unsupported operand type(s) for ** or pow(): 'tuple' and 'int'",
            ));
        };
        for x in parts {
            w = times_inverse(s, &inverses, &w, &x)?;
        }
        inverses.push((g, w));
    }
    Ok(inverses)
}

/// `invert(g)` for an element `g` of the image.
pub fn invert<S: Groups>(s: &mut S, h: &mut Hom<S::G, S::E>, g: &S::E) -> Result<S::E> {
    let codomain = h.codomain.clone();
    let kind = s.kind(&codomain)?;
    let g = if kind == Kind::Fp {
        s.reduce(&codomain, g)?
    } else {
        g.clone()
    };
    if h.inverses.is_none() {
        let i = invs(s, h)?;
        h.inverses = Some(i);
    }
    let im = image(s, h)?;
    let mut w = s.identity(&h.domain)?;
    let inv = h.inverses.clone().unwrap();
    if kind == Kind::Fp {
        // Equal words in a presented group need not have the same free
        // letters. Modified Todd-Coxeter enumeration supplies their words
        // in the actual image generators instead.
        let ngens = s.generators(&codomain)?.len();
        let relators = s
            .relators(&codomain)?
            .into_iter()
            .map(|r| Word(r.into_iter().map(|(i, e)| (i as u32, e)).collect()))
            .collect();
        let subgroup = inv.iter().map(|(x, _)| s.word(x)).collect::<Result<_>>()?;
        let mut table = CosetTable::new(ngens, relators, subgroup, s.coset_limit(&codomain)?);
        table.enumerate_r(None, false, true)?;
        let coordinates = table.subgroup_word(&s.word(&g)?)?;
        for (i, e) in coordinates.0 {
            let factor = s.pow(&inv[i as usize].1, e)?;
            w = s.mul(&w, &factor)?;
        }
        return Ok(w);
    }
    let gens = if kind == Kind::Perm {
        if !s.contains(&im, &g)? {
            return Err(Error::value(
                "Given element is not in the image of the homomorphism.",
            ));
        }
        let mut p = s.generator_product(&im, &g, false)?;
        p.reverse();
        p
    } else {
        s.letters(&g)?
    };
    for x in gens {
        if s.is_identity(&x)? {
            continue;
        }
        w = times_inverse(s, &inv, &w, &x)?;
    }
    Ok(w)
}

/// `self(elem)` for an element of the domain.
pub fn apply<S: Groups>(s: &mut S, h: &Hom<S::G, S::E>, elem: &S::E) -> Result<S::E> {
    if !s.contains(&h.domain, elem)? {
        return Err(Error::value(
            "The supplied element does not belong to the domain",
        ));
    }
    if s.is_identity(elem)? {
        return s.identity(&h.codomain);
    }
    let mut value = s.identity(&h.codomain)?;
    if s.kind(&h.domain)? == Kind::Perm {
        for g in s.generator_product(&h.domain, elem, true)? {
            let v = match lookup(s, &h.images, &g)? {
                Some(v) => v,
                None => {
                    let gi = s.pow(&g, -1)?;
                    let v = lookup(s, &h.images, &gi)?
                        .ok_or_else(|| Error::value("KeyError: generator"))?;
                    s.pow(&v, -1)?
                }
            };
            value = s.mul(&v, &value)?;
        }
    } else {
        let letters = s.letters(elem)?;
        let mut i = 0usize;
        for p in s.exponents(elem)? {
            let g = if p < 0 {
                s.pow(&letters[i], -1)?
            } else {
                letters[i].clone()
            };
            let v = lookup(s, &h.images, &g)?.ok_or_else(|| Error::value("KeyError: generator"))?;
            let vp = s.pow(&v, p)?;
            value = s.mul(&value, &vp)?;
            i += p.unsigned_abs() as usize;
        }
    }
    Ok(value)
}

/// `kernel()`.
pub fn kernel<S: Groups>(s: &mut S, h: &mut Hom<S::G, S::E>) -> Result<S::G> {
    if let Some(k) = &h.kernel {
        return Ok(k.clone());
    }
    let g = h.domain.clone();
    let g_order = s.order(&g)?;
    if g_order == OrderVal::Infinite {
        return Err(Error::not_implemented(
            "Kernel computation is not implemented for infinite groups",
        ));
    }
    let perm = s.kind(&g)? == Kind::Perm;
    let mut gens: Vec<S::E> = Vec::new();
    let mut k = if perm {
        let id = s.identity(&g)?;
        s.perm_group(&[id])?
    } else {
        s.fp_subgroup(&g, &gens, true)?
    };
    let im = image(s, h)?;
    let i = s.order(&im)?;
    while !s.order(&k)?.mul(&i).same(&g_order) {
        let r = s.random(&g)?;
        let hr = apply(s, h, &r)?;
        let back = invert(s, h, &hr)?;
        let bi = s.pow(&back, -1)?;
        let x = s.mul(&r, &bi)?;
        if !s.contains(&k, &x)? {
            gens.push(x);
            k = if perm {
                s.perm_group(&gens)?
            } else {
                s.fp_subgroup(&g, &gens, true)?
            };
        }
    }
    h.kernel = Some(k.clone());
    Ok(k)
}

pub fn is_injective<S: Groups>(s: &mut S, h: &mut Hom<S::G, S::E>) -> Result<bool> {
    let k = kernel(s, h)?;
    Ok(s.order(&k)?.is_one())
}

/// `is_surjective()` (`None` when both orders are infinite).
pub fn is_surjective<S: Groups>(s: &mut S, h: &mut Hom<S::G, S::E>) -> Result<Option<bool>> {
    let im = image(s, h)?;
    let a = s.order(&im)?;
    let b = s.order(&h.codomain.clone())?;
    if a == OrderVal::Infinite && b == OrderVal::Infinite {
        return Ok(None);
    }
    Ok(Some(a.same(&b)))
}

pub fn is_isomorphism<S: Groups>(s: &mut S, h: &mut Hom<S::G, S::E>) -> Result<bool> {
    Ok(is_injective(s, h)? && is_surjective(s, h)? == Some(true))
}

pub fn is_trivial<S: Groups>(s: &mut S, h: &mut Hom<S::G, S::E>) -> Result<bool> {
    let im = image(s, h)?;
    Ok(s.order(&im)?.is_one())
}

/// `self.compose(other)`: `self` after `other`.
pub fn compose<S: Groups>(
    s: &mut S,
    h: &Hom<S::G, S::E>,
    other: &mut Hom<S::G, S::E>,
) -> Result<Hom<S::G, S::E>> {
    let im = image(s, other)?;
    if !s.is_subgroup(&im, &h.domain)? {
        return Err(Error::value(
            "The image of `other` must be a subgroup of the domain of `self`",
        ));
    }
    let mut images = Vec::new();
    for (g, _) in other.images.clone() {
        let x = apply(s, other, &g)?;
        images.push((g, apply(s, h, &x)?));
    }
    Ok(Hom::new(other.domain.clone(), h.codomain.clone(), images))
}

/// `restrict_to(H)` for a subgroup `H` (a permutation group) of the
/// domain.
pub fn restrict_to<S: Groups>(
    s: &mut S,
    h: &Hom<S::G, S::E>,
    sub: &S::G,
) -> Result<Hom<S::G, S::E>> {
    if s.kind(sub)? != Kind::Perm || !s.is_subgroup(sub, &h.domain)? {
        return Err(Error::value("Given H is not a subgroup of the domain"));
    }
    let mut images = Vec::new();
    for g in s.generators(sub)? {
        let v = apply(s, h, &g)?;
        images.push((g, v));
    }
    Ok(Hom::new(sub.clone(), h.codomain.clone(), images))
}

/// `invert_subgroup(H)`: the preimage of a subgroup of the image.
pub fn invert_subgroup<S: Groups>(s: &mut S, h: &mut Hom<S::G, S::E>, sub: &S::G) -> Result<S::G> {
    let im = image(s, h)?;
    if !s.is_subgroup(sub, &im)? {
        return Err(Error::value("Given H is not a subgroup of the image"));
    }
    let mut gens: Vec<S::E> = Vec::new();
    let id = s.identity(&im)?;
    let mut p = s.perm_group(&[id])?;
    for x in s.generators(sub)? {
        let hi = invert(s, h, &x)?;
        if !s.contains(&p, &hi)? {
            gens.push(hi.clone());
            p = s.perm_group(&gens)?;
        }
        let k = kernel(s, h)?;
        for kg in s.generators(&k)? {
            let y = s.mul(&kg, &hi)?;
            if !s.contains(&p, &y)? {
                gens.push(y);
                p = s.perm_group(&gens)?;
            }
        }
    }
    Ok(p)
}

/// `_check_homomorphism(domain, codomain, images)`: whether the images
/// of the domain's generators satisfy its relators.
pub fn check_homomorphism<S: Groups>(
    s: &mut S,
    domain: &S::G,
    codomain: &S::G,
    images: &[(S::E, S::E)],
) -> Result<bool> {
    let check = HomCheck::new(s, domain, codomain)?;
    check.holds(s, codomain, |s, gi| lookup(s, images, &check.gens[gi]))
}

/// What `_check_homomorphism` reads of the domain and codomain alone, for
/// checking many candidate images (the isomorphism search) against one
/// pair of groups.
pub struct HomCheck<S: Groups> {
    rels: Vec<Vec<(usize, i64)>>,
    pub gens: Vec<S::E>,
    identity: S::E,
    fp: bool,
}

impl<S: Groups> HomCheck<S> {
    pub fn new(s: &mut S, domain: &S::G, codomain: &S::G) -> Result<Self> {
        let rels = s.relators(domain)?;
        let gens = s.generators(domain)?;
        let identity = s.identity(codomain)?;
        let fp = s.kind(codomain)? == Kind::Fp;
        Ok(HomCheck {
            rels,
            gens,
            identity,
            fp,
        })
    }

    /// Whether the images (`image(s, i)` of the `i`th generator) satisfy
    /// the relators.
    pub fn holds(
        &self,
        s: &mut S,
        codomain: &S::G,
        mut image: impl FnMut(&mut S, usize) -> Result<Option<S::E>>,
    ) -> Result<bool> {
        let identity = &self.identity;
        for r in &self.rels {
            let mut w = identity.clone();
            for &(gi, p) in r {
                let v = image(s, gi)?.ok_or_else(|| Error::value("KeyError: generator"))?;
                let vp = s.pow(&v, p)?;
                w = s.mul(&w, &vp)?;
            }
            let ok = if self.fp {
                match s.fp_equals(codomain, &w, identity)? {
                    Some(b) => b,
                    None => {
                        let success = s.make_confluent(codomain)?;
                        match s.fp_equals(codomain, &w, identity)? {
                            Some(b) => b,
                            None if !success => {
                                return Err(Error::value(
                                    "RuntimeError: Can't determine if the images define a homomorphism. Try increasing the maximum number of rewriting rules (group._rewriting_system.set_max(new_value); the current value is stored in group._rewriting_system.maxeqns)",
                                ));
                            }
                            None => false,
                        }
                    }
                }
            } else {
                s.is_identity(&w)?
            };
            if !ok {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// `homomorphism(domain, codomain, gens, images, check)`.
pub fn homomorphism<S: Groups>(
    s: &mut S,
    domain: &S::G,
    codomain: &S::G,
    gens: &[S::E],
    images: &[S::E],
    check: bool,
) -> Result<Hom<S::G, S::E>> {
    let generators = s.generators(domain)?;
    for g in gens {
        let mut found = false;
        for x in &generators {
            if s.eq(g, x)? {
                found = true;
                break;
            }
        }
        if !found {
            return Err(Error::value(
                "The supplied generators must be a subset of the domain's generators",
            ));
        }
    }
    for i in images {
        if !s.contains(codomain, i)? {
            return Err(Error::value("The images must be elements of the codomain"));
        }
    }
    if !images.is_empty() && images.len() != gens.len() {
        return Err(Error::value(
            "The number of images must be equal to the number of generators",
        ));
    }
    let mut gens = gens.to_vec();
    let mut images = images.to_vec();
    let id = s.identity(codomain)?;
    while images.len() < generators.len() {
        images.push(id.clone());
    }
    for g in &generators {
        let mut present = false;
        for x in &gens {
            if s.eq(x, g)? {
                present = true;
                break;
            }
        }
        if !present {
            gens.push(g.clone());
        }
    }
    let mut pairs: Vec<(S::E, S::E)> = Vec::new();
    for (g, im) in gens.into_iter().zip(images) {
        // `dict(zip(gens, images))`: a repeated key keeps its first place.
        let mut set = false;
        for e in pairs.iter_mut() {
            if s.eq(&e.0, &g)? {
                e.1 = im.clone();
                set = true;
                break;
            }
        }
        if !set {
            pairs.push((g, im));
        }
    }
    if check && !check_homomorphism(s, domain, codomain, &pairs)? {
        return Err(Error::value(
            "The given images do not define a homomorphism",
        ));
    }
    Ok(Hom::new(domain.clone(), codomain.clone(), pairs))
}
