//! A fast conversion of `heurisch`'s numerator for the common case: a
//! rational polynomial in the variables `V`, linear in the unknown
//! coefficients of the ansatz.
//!
//! `ring.from_expr(raw_numer)` works over `QQ[V, coeffs]`, whose monomials
//! have one exponent per unknown (hundreds for a large ansatz) although
//! each term holds at most one unknown. Here every term is kept as a
//! monomial in `V`, packed in one word, and a slot (the constant, or one
//! unknown), and a product of two factors that both hold unknowns gives up
//! (it would be a nonlinear term, which only the general conversion
//! reports faithfully). Over `QQ` the coefficients are exact, so the terms
//! are the same as the general conversion's, whatever order they are
//! combined in.
//!
//! The same walk also takes parameters: symbols, constants, the
//! imaginary unit, square roots of integers and nested square roots of
//! algebraic numbers (`sqrt(2 + sqrt(2))`, from the roots of `x**8 + 1`)
//! that the coefficients hold besides rational numbers. Each term then also
//! carries a monomial in the parameters (packed like the one in `V`, with
//! `I**2` reduced to `-1`, `sqrt(n)**2` to `n` and `sqrt(b)**2` to the
//! polynomial `b` in the other roots as they arise, as products of
//! expressions do), so a coefficient is an exact polynomial in the
//! parameters over `QQ`, the same one full expansion and term collection
//! give.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::Zero;
use bela_polys::domain::Coef;

use crate::expr::{Expr, Node, Special};
use crate::number::Number;

/// A term's monomial in `V` (exponents packed `bits` apart), slot (0
/// the constant, `j + 1` unknown `j`) and monomial in the parameters
/// (packed `pbits` apart; 0 without parameters).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Key {
    pub(super) monom: u64,
    pub(super) slot: u32,
    pub(super) pmonom: u64,
}

impl Hash for Key {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(
            self.monom ^ (u64::from(self.slot)).rotate_left(29) ^ self.pmonom.rotate_left(43),
        );
    }
}

/// An exact rational: machine words while they suffice.
#[derive(Clone, Debug)]
pub(super) enum Q {
    /// `n / d`, reduced, `d > 0`.
    Small(i64, i64),
    /// Boxed, so that a term takes three words in the hash tables.
    Big(Box<BigRational>),
}

impl Q {
    fn from_big(q: BigRational) -> Q {
        match (i64::try_from(q.numer()), i64::try_from(q.denom())) {
            (Ok(n), Ok(d)) => Q::Small(n, d),
            _ => Q::Big(Box::new(q)),
        }
    }

    fn big(&self) -> BigRational {
        match self {
            Q::Small(n, d) => BigRational::new_raw(BigInt::from(*n), BigInt::from(*d)),
            Q::Big(q) => (**q).clone(),
        }
    }

    fn is_zero(&self) -> bool {
        match self {
            Q::Small(n, _) => *n == 0,
            Q::Big(q) => q.is_zero(),
        }
    }

    fn small(n: i128, d: i128) -> Option<Q> {
        let g = n.gcd(&d);
        let (n, d) = if g > 1 { (n / g, d / g) } else { (n, d) };
        Some(Q::Small(i64::try_from(n).ok()?, i64::try_from(d).ok()?))
    }

    fn add(&self, o: &Q) -> Q {
        if let (Q::Small(a, b), Q::Small(c, d)) = (self, o) {
            if *b == 1 && *d == 1 {
                if let Some(s) = a.checked_add(*c) {
                    return Q::Small(s, 1);
                }
            } else {
                let (a, b, c, d) = (*a as i128, *b as i128, *c as i128, *d as i128);
                if let Some(q) = Q::small(a * d + c * b, b * d) {
                    return q;
                }
            }
        }
        Q::from_big(self.big() + o.big())
    }

    fn mul(&self, o: &Q) -> Q {
        if let (Q::Small(a, b), Q::Small(c, d)) = (self, o) {
            if *b == 1 && *d == 1 {
                if let Some(p) = a.checked_mul(*c) {
                    return Q::Small(p, 1);
                }
            } else {
                let (a, b, c, d) = (*a as i128, *b as i128, *c as i128, *d as i128);
                if let Some(q) = Q::small(a * c, b * d) {
                    return q;
                }
            }
        }
        Q::from_big(self.big() * o.big())
    }

    pub(super) fn to_coef(&self) -> Coef {
        Coef::Rat(self.big())
    }
}

type Terms = HashMap<Key, Q, crate::hash::MixBuildHasher>;

/// The square of a root parameter: a polynomial in the other roots, each
/// to the power 0 or 1.
pub(super) type Square = Vec<(u64, Q)>;

/// Reductions a single term product may take: a root's square only holds
/// roots nested inside it, so this is never reached for real input.
const MAX_REDUCTIONS: usize = 1 << 16;

/// A polynomial in `V`, linear in the unknowns, over `QQ`.
#[derive(Clone, Default)]
pub(crate) struct LinPoly {
    pub(super) terms: Terms,
    /// The bits per exponent in `Key::monom`.
    pub(super) bits: u32,
    /// The bits per exponent in `Key::pmonom`.
    pub(super) pbits: u32,
    /// The parameters that are square roots (the imaginary unit,
    /// `sqrt(n)`, or `sqrt(b)` of an algebraic `b`), with their squares as
    /// polynomials in the other roots (packed monomials and coefficients).
    pub(super) roots: Rc<[(u32, Square)]>,
}

impl LinPoly {
    fn has_unknowns(&self) -> bool {
        self.terms.keys().any(|k| k.slot != 0)
    }

    fn add_term(&mut self, k: Key, c: Q) {
        match self.terms.entry(k) {
            std::collections::hash_map::Entry::Occupied(mut e) => {
                let v = e.get().add(&c);
                if v.is_zero() {
                    e.remove();
                } else {
                    *e.get_mut() = v;
                }
            }
            std::collections::hash_map::Entry::Vacant(e) => {
                if !c.is_zero() {
                    e.insert(c);
                }
            }
        }
    }

    /// The product, or `None` when both factors hold unknowns or it
    /// would take more than `budget` term products (which it spends). The
    /// degree bounds checked up front keep each packed exponent in its
    /// field.
    fn mul(&self, o: &LinPoly, budget: &mut usize) -> Option<LinPoly> {
        let (a, b) = if o.has_unknowns() {
            if self.has_unknowns() {
                return None;
            }
            (o, self)
        } else {
            (self, o)
        };
        *budget = budget.checked_sub(a.terms.len().checked_mul(b.terms.len())?)?;
        let mut out = LinPoly {
            terms: Terms::with_capacity_and_hasher(
                a.terms.len().max(b.terms.len()),
                Default::default(),
            ),
            bits: self.bits,
            pbits: self.pbits,
            roots: self.roots.clone(),
        };
        for (ka, ca) in &a.terms {
            for (kb, cb) in &b.terms {
                let k = Key {
                    monom: ka.monom + kb.monom,
                    slot: ka.slot,
                    pmonom: ka.pmonom + kb.pmonom,
                };
                let c = ca.mul(cb);
                // Both factors' exponents of a root are at most 1.
                if self.roots.is_empty() {
                    out.add_term(k, c);
                } else {
                    self.reduce_into(&mut out, k, c)?;
                }
            }
        }
        Some(out)
    }

    /// Add `c*k` to `out` with every root squared in `k` replaced by its
    /// square (which may square another root in turn).
    fn reduce_into(&self, out: &mut LinPoly, k: Key, c: Q) -> Option<()> {
        let mut pending = vec![(k, c)];
        let mut steps = 0;
        while let Some((mut k, c)) = pending.pop() {
            let squared = self
                .roots
                .iter()
                .find(|(i, _)| (k.pmonom >> (i * self.pbits)) & 2 != 0);
            let Some((i, square)) = squared else {
                out.add_term(k, c);
                continue;
            };
            steps += 1;
            if steps > MAX_REDUCTIONS {
                return None;
            }
            k.pmonom -= 2 << (i * self.pbits);
            for (m, q) in square {
                pending.push((
                    Key {
                        pmonom: k.pmonom + m,
                        ..k
                    },
                    c.mul(q),
                ));
            }
        }
        Some(())
    }

    /// Exponent `i` of a packed monomial.
    pub(super) fn exponent(&self, monom: u64, i: usize) -> usize {
        ((monom >> (i as u32 * self.bits)) & ((1u64 << self.bits) - 1)) as usize
    }

    /// Exponent `i` of a packed parameter monomial.
    pub(super) fn pexponent(&self, pmonom: u64, i: usize) -> usize {
        ((pmonom >> (i as u32 * self.pbits)) & ((1u64 << self.pbits) - 1)) as usize
    }
}

/// The term products and additions a parametric conversion may take.
const PARAM_BUDGET: usize = 50_000_000;

/// The conversion's walk, keeping shared subexpressions' results.
struct Walk<'a> {
    bits: u32,
    pbits: u32,
    roots: Rc<[(u32, Square)]>,
    slot: &'a HashMap<Expr, (Option<usize>, u32)>,
    /// Each parameter's index.
    params: &'a HashMap<Expr, u32>,
    /// How many times each node is an argument of a distinct node.
    uses: HashMap<Expr, u32, crate::hash::ExprBuildHasher>,
    /// Results still to be used, with the number of uses left.
    kept: HashMap<Expr, (Rc<LinPoly>, u32), crate::hash::ExprBuildHasher>,
    /// The term products and additions left before the walk gives up.
    budget: usize,
}

impl Walk<'_> {
    fn go(&mut self, e: &Expr) -> Option<Rc<LinPoly>> {
        if let Some((p, left)) = self.kept.get_mut(e) {
            let p = p.clone();
            *left -= 1;
            if *left == 0 {
                self.kept.remove(e);
            }
            return Some(p);
        }
        let p = Rc::new(self.convert(e)?);
        let n = self.uses.get(e).copied().unwrap_or(0);
        if n > 1 {
            self.kept.insert(e.clone(), (p.clone(), n - 1));
        }
        Some(p)
    }

    fn child(&mut self, e: &Expr) -> Option<Rc<LinPoly>> {
        crate::recursion::nested(|| self.go(e)).ok()?
    }

    fn convert(&mut self, e: &Expr) -> Option<LinPoly> {
        let bits = self.bits;
        let mut p = LinPoly {
            terms: Terms::default(),
            bits,
            pbits: self.pbits,
            roots: self.roots.clone(),
        };
        if let Some(&(v, s)) = self.slot.get(e) {
            let monom = v.map_or(0, |i| 1u64 << (i as u32 * bits));
            p.terms.insert(
                Key {
                    monom,
                    slot: s,
                    pmonom: 0,
                },
                Q::Small(1, 1),
            );
            return Some(p);
        }
        if let Some(&i) = self.params.get(e) {
            let pmonom = 1u64 << (i * self.pbits);
            p.terms.insert(
                Key {
                    monom: 0,
                    slot: 0,
                    pmonom,
                },
                Q::Small(1, 1),
            );
            return Some(p);
        }
        match e.node() {
            Node::Number(n @ (Number::Integer(_) | Number::Rational(_))) => {
                let q = Q::from_big(n.to_big_rational()?);
                if !q.is_zero() {
                    p.terms.insert(
                        Key {
                            monom: 0,
                            slot: 0,
                            pmonom: 0,
                        },
                        q,
                    );
                }
                Some(p)
            }
            Node::Add(args) => {
                for a in args.iter() {
                    let q = self.child(a)?;
                    self.budget = self.budget.checked_sub(q.terms.len())?;
                    if p.terms.len() < q.terms.len() {
                        let q = Rc::try_unwrap(q).unwrap_or_else(|q| (*q).clone());
                        let small = std::mem::replace(&mut p, q);
                        for (k, v) in small.terms {
                            p.add_term(k, v);
                        }
                    } else {
                        for (k, v) in &q.terms {
                            p.add_term(*k, v.clone());
                        }
                    }
                }
                Some(p)
            }
            Node::Mul(args) => {
                let mut p: Option<Rc<LinPoly>> = None;
                for a in args.iter() {
                    let q = self.child(a)?;
                    p = Some(match p {
                        None => q,
                        Some(p) => Rc::new(p.mul(&q, &mut self.budget)?),
                    });
                }
                p.map(|p| Rc::try_unwrap(p).unwrap_or_else(|p| (*p).clone()))
            }
            Node::Pow([base, exponent]) => {
                let n = match exponent.as_number() {
                    Some(Number::Integer(n)) => n.to_i64().filter(|n| *n > 1)?,
                    _ => return None,
                };
                let b = self.child(base)?;
                let mut p = b.mul(&b, &mut self.budget)?;
                for _ in 2..n {
                    p = p.mul(&b, &mut self.budget)?;
                }
                Some(p)
            }
            _ => None,
        }
    }
}

/// The base `b` of a square root `sqrt(b)` of an algebraic number that is
/// not a square root of a rational: `b` is built from rationals, the
/// imaginary unit and such square roots by sums, products and integer
/// powers, so its square reduces within the roots.
fn nested_root_base(e: &Expr) -> Option<&Expr> {
    fn algebraic(e: &Expr) -> bool {
        match e.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_)) => true,
            Node::Add(args) | Node::Mul(args) => args.iter().all(algebraic),
            Node::Pow([b, x]) => {
                root_square(e).is_some()
                    || nested_root_base(e).is_some()
                    || matches!(x.as_number(), Some(Number::Integer(n))
                        if n.to_i64().is_some_and(|n| n > 1))
                        && algebraic(b)
            }
            _ => root_square(e).is_some(),
        }
    }
    let Node::Pow([base, exponent]) = e.node() else {
        return None;
    };
    let Some(Number::Rational(h)) = exponent.as_number() else {
        return None;
    };
    (h.numer().to_i64() == Some(1)
        && h.denom().to_i64() == Some(2)
        && matches!(base.node(), Node::Add(_))
        && crate::recursion::nested(|| algebraic(base)).unwrap_or(false))
    .then_some(base)
}

/// The square of a parameter that is a square root: `-1` for the
/// imaginary unit, `n` for `sqrt(n)` with an integer `n > 1` (the only
/// square roots of rationals that expressions keep: `sqrt(8)` is
/// `2*sqrt(2)` and `sqrt(1/3)` is `sqrt(3)/3`).
fn root_square(e: &Expr) -> Option<Q> {
    match e.node() {
        Node::Special(Special::ImaginaryUnit) => Some(Q::Small(-1, 1)),
        Node::Pow([base, exponent]) => {
            let Some(Number::Rational(h)) = exponent.as_number() else {
                return None;
            };
            let n = base.as_number().and_then(Number::as_integer)?.to_i64()?;
            (h.numer().to_i64() == Some(1) && h.denom().to_i64() == Some(2) && n > 1)
                .then_some(Q::Small(n, 1))
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "linnumer/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HeurischLinnumerContextInternal {
    /// `raw` as a [`LinPoly`] in `vs` with unknowns `coeffs`, or `None` when
    /// it is not a rational polynomial in them linear in the unknowns, or
    /// its degrees do not fit the packed monomials (the general conversion
    /// then decides).
    fn heurisch_linear_numer(&self, raw: &Expr, vs: &[Expr], coeffs: &[Expr]) -> Option<LinPoly>;
    /// `raw` as a [`LinPoly`] in `vs` with unknowns `coeffs` whose
    /// coefficients are polynomials over `QQ` in the parameters it also
    /// holds (returned in their index order), or `None` as for
    /// [`heurisch_linear_numer`](Self::heurisch_linear_numer), or when it
    /// holds no parameters. Parameters are what the general parametric
    /// conversion accepts (commutative symbols, named constants, functions
    /// of them alone that expansion leaves as they are), the imaginary
    /// unit and square roots of positive integers.
    fn heurisch_linear_param_numer(
        &self,
        raw: &Expr,
        vs: &[Expr],
        coeffs: &[Expr],
    ) -> Option<(LinPoly, Vec<Expr>)>;
    fn heurisch_linear_numer_in(
        &self,
        raw: &Expr,
        vs: &[Expr],
        coeffs: &[Expr],
        params: &[Expr],
    ) -> Option<LinPoly>;
}

impl HeurischLinnumerContextInternal for crate::Context {
    fn heurisch_linear_numer(&self, raw: &Expr, vs: &[Expr], coeffs: &[Expr]) -> Option<LinPoly> {
        self.heurisch_linear_numer_in(raw, vs, coeffs, &[])
    }
    fn heurisch_linear_param_numer(
        &self,
        raw: &Expr,
        vs: &[Expr],
        coeffs: &[Expr],
    ) -> Option<(LinPoly, Vec<Expr>)> {
        let known: crate::hash::ExprSet = vs.iter().chain(coeffs).cloned().collect();
        let mut params: Vec<Expr> = vec![];
        let mut seen: crate::hash::ExprSet = Default::default();
        let mut pending = vec![raw.clone()];
        while let Some(e) = pending.pop() {
            if known.contains(&e) || !seen.insert(e.clone()) {
                continue;
            }
            match e.node() {
                Node::Number(Number::Integer(_) | Number::Rational(_)) => {}
                Node::Symbol(_)
                    if crate::assume::ask(&e, crate::assume::Fact::Commutative) == Some(true) =>
                {
                    params.push(e.clone());
                }
                Node::Special(
                    Special::Pi
                    | Special::EulerGamma
                    | Special::Catalan
                    | Special::GoldenRatio
                    | Special::TribonacciConstant
                    | Special::ImaginaryUnit,
                ) => params.push(e.clone()),
                Node::Add(args) | Node::Mul(args) => pending.extend(args.iter().cloned()),
                Node::Pow([base, exponent])
                    if matches!(exponent.as_number(),
                    Some(Number::Integer(n)) if n.to_i64().is_some_and(|n| n > 1)) =>
                {
                    pending.push(base.clone());
                }
                _ if root_square(&e).is_some() => params.push(e.clone()),
                Node::Pow([base, _]) if nested_root_base(&e).is_some() => {
                    params.push(e.clone());
                    pending.push(base.clone());
                }
                // A function of the parameters alone (`exp(100**(-q))`):
                // expansion leaves it as it is and multiplies it like a
                // symbol.
                Node::Func(..) | Node::Apply(..)
                    if !bela_solvers::util::has_where(&e, |a| known.contains(a))
                        && crate::assume::ask(&e, crate::assume::Fact::Commutative)
                            == Some(true)
                        && self.expand(&e).ok().as_ref() == Some(&e) =>
                {
                    params.push(e.clone());
                }
                _ => return None,
            }
        }
        if params.is_empty() || params.len() > 16 {
            return None;
        }
        let p = self.heurisch_linear_numer_in(raw, vs, coeffs, &params)?;
        Some((p, params))
    }
    fn heurisch_linear_numer_in(
        &self,
        raw: &Expr,
        vs: &[Expr],
        coeffs: &[Expr],
        params: &[Expr],
    ) -> Option<LinPoly> {
        let nv = vs.len();
        let np = params.len();
        if nv == 0 || nv > 16 || np > 16 {
            return None;
        }
        let bits = (64 / nv as u32).min(32);
        let pbits = (64 / np.max(1) as u32).min(32);
        let mut param_index: HashMap<Expr, u32> = HashMap::new();
        let mut roots: Vec<(u32, Square)> = vec![];
        let mut nested = vec![];
        for (i, p) in params.iter().enumerate() {
            if param_index.insert(p.clone(), i as u32).is_some() {
                return None;
            }
            if let Some(square) = root_square(p) {
                roots.push((i as u32, vec![(0, square)]));
            } else if let Some(base) = nested_root_base(p) {
                nested.push((i as u32, base.clone()));
            }
        }
        let root_index: std::collections::HashSet<u32> = roots
            .iter()
            .map(|(i, _)| *i)
            .chain(nested.iter().map(|(i, _)| *i))
            .collect();
        let mut slot: HashMap<Expr, (Option<usize>, u32)> = HashMap::new();
        for (i, v) in vs.iter().enumerate() {
            if slot.insert(v.clone(), (Some(i), 0)).is_some() {
                return None;
            }
        }
        // A repeated unknown takes its last position, as `from_expr` maps
        // each symbol through `dict(zip(self.symbols, self.gens))`.
        for (j, c) in coeffs.iter().enumerate() {
            if let Some((Some(_), _)) = slot.insert(c.clone(), (None, j as u32 + 1)) {
                return None;
            }
        }
        if slot.keys().any(|g| {
            !matches!(g.node(), Node::Symbol(_))
                || crate::assume::ask(g, crate::assume::Fact::Commutative) != Some(true)
        }) {
            return None;
        }
        // Each variable's degree bound (sums take the larger, products
        // add, powers multiply) must fit its field, so packed exponents
        // never carry into each other.
        // Parameters take the entries after the variables'; a root's
        // exponent is reduced as it arises, so it is never above 2.
        fn degrees(
            e: &Expr,
            nv: usize,
            slot: &HashMap<Expr, (Option<usize>, u32)>,
            params: &HashMap<Expr, u32>,
            roots: &std::collections::HashSet<u32>,
            memo: &mut HashMap<Expr, Vec<u64>>,
        ) -> Option<Vec<u64>> {
            if let Some(d) = memo.get(e) {
                return Some(d.clone());
            }
            let width = nv + params.len();
            let d = if let Some(&(v, _)) = slot.get(e) {
                let mut d = vec![0; width];
                if let Some(i) = v {
                    d[i] = 1;
                }
                d
            } else if let Some(&i) = params.get(e) {
                let mut d = vec![0; width];
                if !roots.contains(&i) {
                    d[nv + i as usize] = 1;
                }
                d
            } else {
                match e.node() {
                    Node::Number(Number::Integer(_) | Number::Rational(_)) => vec![0; width],
                    Node::Add(args) | Node::Mul(args) => {
                        let mut d = vec![0u64; width];
                        let is_add = matches!(e.node(), Node::Add(_));
                        for a in args.iter() {
                            let da = crate::recursion::nested(|| {
                                degrees(a, nv, slot, params, roots, memo)
                            })
                            .ok()??;
                            for (x, y) in d.iter_mut().zip(da) {
                                *x = if is_add {
                                    (*x).max(y)
                                } else {
                                    x.saturating_add(y)
                                };
                            }
                        }
                        d
                    }
                    Node::Pow([base, exponent]) => {
                        let n = match exponent.as_number() {
                            Some(Number::Integer(n)) => n.to_i64().filter(|n| *n > 1)?,
                            _ => return None,
                        };
                        let db = crate::recursion::nested(|| {
                            degrees(base, nv, slot, params, roots, memo)
                        })
                        .ok()??;
                        db.into_iter().map(|x| x.saturating_mul(n as u64)).collect()
                    }
                    _ => return None,
                }
            };
            memo.insert(e.clone(), d.clone());
            Some(d)
        }
        let bound = degrees(
            raw,
            nv,
            &slot,
            &param_index,
            &root_index,
            &mut HashMap::new(),
        )?;
        // The nested roots' squares: their bases in the parameters, holding
        // roots to the power 1 at most (an expression's own products of
        // equal roots are already multiplied out).
        for (i, base) in nested {
            let mut walk = Walk {
                bits,
                pbits,
                roots: roots.clone().into(),
                slot: &slot,
                params: &param_index,
                uses: HashMap::default(),
                kept: HashMap::default(),
                budget: PARAM_BUDGET,
            };
            let b = walk.go(&base)?;
            let mut square = vec![];
            for (k, q) in &b.terms {
                let plain = (0..np as u32).all(|j| {
                    let e = (k.pmonom >> (j * pbits)) & ((1u64 << pbits) - 1);
                    e == 0 || (e == 1 && root_index.contains(&j))
                });
                if k.monom != 0 || k.slot != 0 || !plain {
                    return None;
                }
                square.push((k.pmonom, q.clone()));
            }
            roots.push((i, square));
        }
        if bound[..nv].iter().any(|&d| d >= 1u64 << bits)
            || bound[nv..].iter().any(|&d| d >= 1u64 << pbits)
        {
            return None;
        }
        // `raw` is a DAG whose subexpressions repeat many times (an
        // ansatz's derivative): each distinct node is converted once, its
        // result kept until its last use. The terms are exact, so they don't
        // depend on how often or in what order they are combined.
        let mut uses: HashMap<Expr, u32, crate::hash::ExprBuildHasher> = HashMap::default();
        for e in crate::traverse::post_order(std::slice::from_ref(raw)) {
            if slot.contains_key(&e) || param_index.contains_key(&e) {
                continue;
            }
            let children: &[Expr] = match e.node() {
                Node::Add(args) | Node::Mul(args) => args,
                Node::Pow([base, _]) => std::slice::from_ref(base),
                _ => &[],
            };
            for a in children {
                *uses.entry(a.clone()).or_insert(0) += 1;
            }
        }
        let mut walk = Walk {
            bits,
            pbits,
            roots: roots.into(),
            slot: &slot,
            params: &param_index,
            // With parameters the general conversion is the fallback, and
            // full expansion can grow huge (FriCAS 79, test_W25): give up
            // after about a second's work rather than holding gigabytes.
            budget: if params.is_empty() {
                usize::MAX
            } else {
                PARAM_BUDGET
            },
            uses,
            kept: HashMap::default(),
        };
        let p = walk.go(raw)?;
        Some(Rc::try_unwrap(p).unwrap_or_else(|p| (*p).clone()))
    }
}
