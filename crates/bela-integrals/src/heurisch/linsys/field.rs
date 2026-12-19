//! The structure of an `EX` system from an exact field.
//!
//! The coefficients of most `EX` systems of `heurisch` are rational
//! functions of the integrand's parameters over an algebraic number field
//! (`sqrt(2)`, `I`, `sqrt(1 + sqrt(5))`). Gauss-Jordan elimination over `EX`
//! cancels every intermediate element, which made it most of the time of
//! such integrals. Here the system is reduced over the exact field
//! `QQ<alpha>(params)` instead: its reduced row echelon form tells which
//! unknowns are pivots, which pivots vanish, and whether the system is
//! consistent. Only the nonzero pivots then need values in `EX`, from a
//! square system of independent equations in those unknowns alone, which is
//! much smaller than the whole system; its unique solution is the same as
//! the whole system's (free unknowns zero, as `heurisch` sets them), and
//! solving it in `EX` keeps the form of the values' expressions.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::OptionsAlgebraicContextInternal as _;

use std::sync::Arc;

use num_rational::BigRational;
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{Rep, SMat, SRow, rref};
use bela_polys::rings::{PolyRing, SPoly};

use crate::expr::{Context, Expr, Node, Special};
use crate::number::Number;

/// An exact field holding the coefficients, and the expressions of its
/// generators and algebraic numbers as elements.
pub(super) struct Field {
    pub(super) dom: Dom,
    atoms: crate::hash::ExprMap<Coef>,
}

fn rational(e: &Expr) -> Option<BigRational> {
    match e.as_number()? {
        Number::Integer(i) => Some(BigRational::from_integer(i.to_big())),
        Number::Rational(q) => Some(BigRational::new(q.numer().to_big(), q.denom().to_big())),
        _ => None,
    }
}

/// An algebraic number that the field takes as one of its generators: a
/// root of a number (`sqrt(2)`, `(1 + sqrt(5))**(1/3)`) or `I`.
fn algebraic_atom(e: &Expr) -> bool {
    match e.node() {
        Node::Special(Special::ImaginaryUnit) => true,
        Node::Pow([base, exponent]) => {
            matches!(exponent.as_number(), Some(Number::Rational(_)))
                && crate::assume::is_number(base)
                && crate::assume::ask(base, crate::assume::Fact::Algebraic) == Some(true)
        }
        _ => false,
    }
}

/// The largest degree over `QQ` (bounded as below) of a field this module
/// builds. A primitive element of a larger one costs more than the `EX`
/// elimination saves: the roots of a cubic (`2**(1/3)`, `(9 + sqrt(93))**(1/3)`,
/// `3**(5/6)`, ...) took minutes.
const MAX_DEGREE: u64 = 16;

/// A bound on the degree of the algebraic number `e` over `QQ`: the
/// product of the degrees of the roots it is built from, a root `b**(p/q)`
/// of degree at most `q` over the field of `b`.
fn degree_bound(e: &Expr) -> u64 {
    match e.node() {
        Node::Special(Special::ImaginaryUnit) => 2,
        Node::Pow([base, exponent]) => {
            let q = match exponent.as_number() {
                Some(Number::Rational(r)) => {
                    r.denom().to_i64().map_or(u64::MAX, |d| d.unsigned_abs())
                }
                _ => 1,
            };
            q.saturating_mul(degree_bound(base))
        }
        Node::Add(args) | Node::Mul(args) => args
            .iter()
            .fold(1u64, |d, a| d.saturating_mul(degree_bound(a))),
        _ => 1,
    }
}

impl Field {
    /// The field of the expressions `exprs`: their algebraic numbers adjoined
    /// to `QQ`, and the commutative symbols as transcendental generators,
    /// so that its zero test is exact. `None` when a coefficient holds
    /// anything else (a function, a power with a symbolic exponent, a
    /// float), when there is no algebraic number (the domain would not
    /// be `EX`), or when the algebraic numbers may need a field of degree
    /// above [`MAX_DEGREE`]. Taking other subexpressions (`b**v`, `exp(b)`) as
    /// independent generators would miss relations that `EX` arithmetic
    /// finds (`exp(b)**2` is `exp(2*b)`), and the field could not decide an
    /// inconsistent system, the usual outcome (FriCAS 408 took longer).
    pub(super) fn of(c: &Context, exprs: &[Expr]) -> Option<Field> {
        let mut params: Vec<Expr> = vec![];
        let mut atoms: Vec<Expr> = vec![];
        let mut seen = crate::hash::ExprSet::default();
        let mut pending: Vec<Expr> = exprs.to_vec();
        while let Some(e) = pending.pop() {
            if !seen.insert(e.clone()) {
                continue;
            }
            match e.node() {
                Node::Number(Number::Integer(_) | Number::Rational(_)) => {}
                Node::Symbol(_)
                    if crate::assume::ask(&e, crate::assume::Fact::Commutative) == Some(true) =>
                {
                    params.push(e)
                }
                _ if algebraic_atom(&e) => atoms.push(e),
                Node::Add(args) | Node::Mul(args) => pending.extend(args.iter().cloned()),
                Node::Pow([base, exponent]) if matches!(exponent.as_number(), Some(Number::Integer(n)) if n.to_i64().is_some()) => {
                    pending.push(base.clone())
                }
                _ => return None,
            }
        }
        if atoms.is_empty()
            || atoms
                .iter()
                .try_fold(1u64, |d, a| {
                    Some(d.saturating_mul(degree_bound(a))).filter(|&d| d <= MAX_DEGREE)
                })
                .is_none()
        {
            return None;
        }
        crate::order::ordered(&mut atoms);
        crate::order::ordered(&mut params);
        let (alg, values) = c.construct_algebraic(&atoms).ok()?;
        let dom = if params.is_empty() {
            alg.clone()
        } else {
            let gens = params
                .iter()
                .map(bela_polytools::bridge::expr_gen)
                .collect();
            Dom::Frac(PolyRing::new(gens, alg.clone()))
        };
        let mut map = crate::hash::ExprMap::default();
        for (a, v) in atoms.into_iter().zip(values) {
            map.insert(a, dom.convert_from(&v, &alg).ok()?);
        }
        if let Dom::Frac(ring) = &dom {
            let poly = Dom::Poly(ring.clone());
            for (i, p) in params.into_iter().enumerate() {
                let g = Coef::Poly(Arc::new(SPoly::generator(ring, i)));
                map.insert(p, dom.convert_from(&g, &poly).ok()?);
            }
        }
        Some(Field { dom, atoms: map })
    }

    /// The element `e` is, or `None` when it is not in the field (or
    /// divides by zero).
    pub(super) fn element(&self, e: &Expr) -> Option<Coef> {
        if let Some(q) = rational(e) {
            return self.dom.convert_from(&Coef::Rat(q), &Dom::QQ).ok();
        }
        if let Some(v) = self.atoms.get(e) {
            return Some(v.clone());
        }
        let k = &self.dom;
        match e.node() {
            Node::Add(args) => args.iter().try_fold(k.zero(), |acc, a| {
                k.try_add(&acc, &crate::recursion::nested(|| self.element(a)).ok()??)
                    .ok()
            }),
            Node::Mul(args) => args.iter().try_fold(k.one(), |acc, a| {
                k.try_mul(&acc, &crate::recursion::nested(|| self.element(a)).ok()??)
                    .ok()
            }),
            Node::Pow([base, exponent]) => {
                let n = exponent
                    .as_number()
                    .and_then(Number::as_integer)?
                    .to_i64()?;
                let b = crate::recursion::nested(|| self.element(base)).ok()??;
                let p = k.pow(&b, usize::try_from(n.unsigned_abs()).ok()?);
                if n >= 0 {
                    Some(p)
                } else if p.is_zero() {
                    None
                } else {
                    k.quo(&k.one(), &p).ok()
                }
            }
            _ => None,
        }
    }
}

/// One component reduced over the field: the pivot columns with a nonzero
/// value, and the system's rows (indices into the component's equations)
/// that are independent in those columns, as many as there are such pivots.
pub(super) struct Structure {
    pub(super) nonzero: Vec<usize>,
    pub(super) rows: Vec<usize>,
}

pub(super) enum Outcome {
    Inconsistent,
    Solvable(Structure),
}

/// The structure of the system `rows` (sparse rows over `k`, the last column
/// `width` the right-hand side) in `width` unknowns, or `None` when the
/// field's arithmetic fails.
pub(super) fn structure(rows: &[SRow], width: usize, k: &Dom) -> Option<Outcome> {
    let matrix = Rep::Sparse(SMat {
        rows: rows.len(),
        cols: width + 1,
        dom: k.clone(),
        a: rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.is_empty())
            .map(|(i, r)| (i, r.clone()))
            .collect(),
    });
    let (reduced, pivots) = rref::rref(&matrix, "GJ").ok()?;
    if pivots.last() == Some(&width) {
        return Some(Outcome::Inconsistent);
    }
    let nonzero: Vec<usize> = pivots
        .iter()
        .enumerate()
        .filter(|&(i, _)| !reduced.getitem(i, width).is_zero())
        .map(|(_, &p)| p)
        .collect();
    // Independent rows in the nonzero pivots' columns, in the system's
    // order: each candidate is reduced against the echelon basis so far,
    // whose every element vanishes at the pivots of the ones before it.
    let mut basis: Vec<(usize, SRow)> = vec![];
    let mut chosen = vec![];
    for (r, row) in rows.iter().enumerate() {
        if chosen.len() == nonzero.len() {
            break;
        }
        let mut v: SRow = nonzero
            .iter()
            .filter_map(|j| row.get(j).map(|x| (*j, x.clone())))
            .collect();
        for (p, b) in &basis {
            let Some(f) = v.get(p).cloned() else {
                continue;
            };
            for (j, x) in b {
                let t = k
                    .try_sub(v.get(j).unwrap_or(&k.zero()), &k.try_mul(&f, x).ok()?)
                    .ok()?;
                if t.is_zero() {
                    v.remove(j);
                } else {
                    v.insert(*j, t);
                }
            }
        }
        let Some((&p, lead)) = v.iter().next() else {
            continue;
        };
        let inv = k.quo(&k.one(), lead).ok()?;
        let normalized = v
            .iter()
            .map(|(j, x)| Some((*j, k.try_mul(x, &inv).ok()?)))
            .collect::<Option<SRow>>()?;
        basis.push((p, normalized));
        chosen.push(r);
    }
    // The pivot columns are independent, so every nonzero pivot has a row.
    (chosen.len() == nonzero.len()).then_some(Outcome::Solvable(Structure {
        nonzero,
        rows: chosen,
    }))
}
