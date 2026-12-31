//! An exact test that an expression is identically zero modulo
//! `sin(u)**2 + cos(u)**2 = 1` and `cosh(u)**2 - sinh(u)**2 = 1`.
//!
//! The expanded expression is read as a polynomial with rational
//! coefficients (each Float is its exact binary value) in generators that
//! are treated as independent: `sin(u)`, `cos(u)`, symbols, `1/x`, any other
//! atom. For every argument `u` with both `sin(u)` and `cos(u)` among the
//! generators, `sin(u)**2` is rewritten to `1 - cos(u)**2`, and likewise
//! `cosh(u)**2` to `1 + sinh(u)**2`. Every rewrite subtracts a multiple of
//! one of the relations, so a zero result proves that the expression
//! vanishes wherever the relations hold, which they do for every complex
//! `u`. (The relations' leading monomials `sin(u)**2`, `cosh(u)**2` are
//! pairwise coprime, so they are a Gröbner basis and the result is the
//! unique normal form; the converse is not needed and not claimed: a
//! nonzero result only means "not proved zero", for instance when the
//! expression needs `sin(2*u) = 2*sin(u)*cos(u)`.)

use std::collections::HashMap;

#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

use crate::expr::{Expr, Func, Node};
use crate::number::Number;

/// Expressions with more expanded terms than this are not tested.
const MAX_TERMS: usize = 4096;

/// The `(f, u)` of every `f(u)` for `f` in sin, cos, sinh, cosh reachable
/// through sums, products and powers of `e`.
fn circular_atoms(e: &Expr, out: &mut Vec<(Func, Expr)>) {
    match e.node() {
        Node::Func(f, args) if matches!(f, Func::Sin | Func::Cos | Func::Sinh | Func::Cosh) => {
            if let [u] = args.as_ref()
                && !out.iter().any(|(g, v)| g == f && v == u)
            {
                out.push((*f, u.clone()));
            }
        }
        Node::Add(_) | Node::Mul(_) | Node::Pow(_) => {
            for a in e.args() {
                circular_atoms(a, out);
            }
        }
        _ => {}
    }
}

/// Whether some `u` has both `sin(u)` and `cos(u)`, or both `sinh(u)` and
/// `cosh(u)`, in `e` (the only case where the rewrite can change anything).
pub(crate) fn has_pythagorean_pair(e: &Expr) -> bool {
    has_pythagorean_pair_in(std::slice::from_ref(e))
}

/// [`has_pythagorean_pair`] over all of `es` together: `sin(u)` in one and
/// `cos(u)` in another count.
pub(crate) fn has_pythagorean_pair_in(es: &[Expr]) -> bool {
    let mut atoms = vec![];
    for e in es {
        circular_atoms(e, &mut atoms);
    }
    atoms.iter().any(|(f, u)| {
        let partner = match f {
            Func::Sin => Func::Cos,
            Func::Sinh => Func::Cosh,
            _ => return false,
        };
        atoms.iter().any(|(g, v)| *g == partner && v == u)
    })
}

/// The exact rational value of a numeric coefficient, `None` for anything
/// else (or a Float too large or small to convert cheaply).
pub(super) fn exact(e: &Expr) -> Option<BigRational> {
    let Node::Number(n) = e.node() else {
        return None;
    };
    match n {
        Number::Float(f) => {
            if f.is_zero() {
                return Some(BigRational::zero());
            }
            let v = f.value().abs();
            (v.is_finite() && v > 1e-300 && v < 1e300)
                .then(|| f.to_big_rational())
                .flatten()
        }
        _ => n.to_big_rational(),
    }
}

/// `binomial(q, k)` for small `q`.
fn binomial(q: usize, k: usize) -> BigInt {
    let mut r = BigInt::one();
    for i in 0..k {
        r = r * BigInt::from(q - i) / BigInt::from(i + 1);
    }
    r
}

/// Whether `e` is proved identically zero by the rewrite described in the
/// module documentation. `false` means only "not proved".
pub(crate) fn pythagorean_zero(c: &crate::Context, e: &Expr) -> bool {
    if e.is_zero() {
        return true;
    }
    if !has_pythagorean_pair(e) {
        return false;
    }
    let Ok(expanded) = c.expand(e) else {
        return false;
    };
    if expanded.is_zero() {
        return true;
    }
    if let Node::Add(args) = expanded.node()
        && args.len() > MAX_TERMS
    {
        return false;
    }
    let is_coeff = |x: &Expr| matches!(x.node(), Node::Number(_));
    let (reps, gens) = c.parallel_dict_no_gens_with(std::slice::from_ref(&expanded), &is_coeff);
    let Some(rep) = reps.into_iter().next() else {
        return false;
    };
    let rules = rules(&gens);
    if rules.is_empty() {
        return false;
    }
    let Some(poly) = to_poly(rep) else {
        return false;
    };
    reduce(poly, &rules).is_empty()
}

/// A zero row can be discarded only if it cannot hide a pole. Admit
/// bounded polynomials in finite scalar values and entire trigonometric
/// functions, not reciprocals, fractional powers, or unknown builtins.
/// Undefined applied functions stand for their values, as in `solve`'s
/// coefficient convention, but their arguments must not hide poles either.
pub(super) fn discardable_zero_row(c: &crate::Context, e: &Expr) -> bool {
    fn bounds(e: &Expr, fuel: &mut usize, depth: usize) -> Option<(usize, usize)> {
        // (expanded term count, total polynomial degree). Limit both
        // before calling expand or reducing high powers of sine/cosh.
        *fuel = fuel.checked_sub(1)?;
        if depth > 24 {
            return None;
        }
        let (terms, degree) = match e.node() {
            Node::Number(n) if n.is_exact() || exact(e).is_some() => (1, 0),
            Node::Symbol(_) if crate::assume::facts(e).finite() != Some(false) => (1, 1),
            Node::Add(args) | Node::Mul(args) => {
                let sum = matches!(e.node(), Node::Add(_));
                let (mut terms, mut degree) = (usize::from(!sum), 0usize);
                for arg in args {
                    let (t, d) = bounds(arg, fuel, depth + 1)?;
                    if sum {
                        terms = terms.checked_add(t)?;
                        degree = degree.max(d);
                    } else {
                        terms = terms.checked_mul(t)?;
                        degree += d;
                    }
                }
                (terms, degree)
            }
            Node::Pow([base, exponent]) => {
                let Node::Number(Number::Integer(n)) = exponent.node() else {
                    return None;
                };
                let n = u32::try_from(n.to_i64()?).ok()?;
                let (t, d) = bounds(base, fuel, depth + 1)?;
                (t.checked_pow(n)?, d.checked_mul(n as usize)?)
            }
            Node::Func(Func::Sin | Func::Cos | Func::Sinh | Func::Cosh, args) => {
                let [arg] = args.as_ref() else { return None };
                bounds(arg, fuel, depth + 1)?;
                (1, 1)
            }
            Node::Apply(head, args) if head.is_undefined() => {
                for arg in args {
                    bounds(arg, fuel, depth + 1)?;
                }
                (1, 1)
            }
            _ => return None,
        };
        (terms <= MAX_TERMS && degree <= 64).then_some((terms, degree))
    }

    bounds(e, &mut 512, 0).is_some() && crate::assume::commutes(e) && pythagorean_zero(c, e)
}

/// A polynomial over QQ in numbered generators, without zero terms.
pub(super) type Poly = HashMap<Vec<usize>, BigRational>;

/// A rewrite `gens[reduced]**2 -> 1 + sign*gens[partner]**2`.
pub(super) type Rule = (usize, usize, i32);

/// The rewrites for `gens`: `sin(u)**2 -> 1 - cos(u)**2` and
/// `cosh(u)**2 -> 1 + sinh(u)**2` for every `u` with both functions present.
pub(super) fn rules(gens: &[Expr]) -> Vec<Rule> {
    let mut rules = vec![];
    for (i, g) in gens.iter().enumerate() {
        let Node::Func(f, args) = g.node() else {
            continue;
        };
        let (partner, sign) = match f {
            Func::Sin => (Func::Cos, -1),
            Func::Cosh => (Func::Sinh, 1),
            _ => continue,
        };
        let wanted =
            |h: &Expr| matches!(h.node(), Node::Func(p, a) if *p == partner && a[..] == args[..]);
        if let Some(j) = gens.iter().position(wanted) {
            rules.push((i, j, sign));
        }
    }
    rules
}

/// A `parallel_dict` representation with number coefficients as a
/// [`Poly`]; `None` for a negative exponent or a coefficient that is not
/// exactly rational.
pub(super) fn to_poly(rep: Vec<(Vec<crate::number::Integer>, Expr)>) -> Option<Poly> {
    let mut poly = Poly::new();
    for (m, k) in rep {
        let k = exact(&k)?;
        let mut mono = Vec::with_capacity(m.len());
        for x in &m {
            mono.push(usize::try_from(x.to_big()).ok()?);
        }
        *poly.entry(mono).or_insert_with(BigRational::zero) += k;
    }
    poly.retain(|_, k| !k.is_zero());
    Some(poly)
}

/// The normal form of `poly` under `rules`: no reduced generator with an
/// exponent above 1. Only multiples of the relations are subtracted.
pub(super) fn reduce(mut poly: Poly, rules: &[Rule]) -> Poly {
    for &(i, j, sign) in rules {
        if poly.keys().all(|m| m[i] < 2) {
            continue;
        }
        let mut next = Poly::with_capacity(poly.len());
        for (m, k) in poly {
            let (q, r) = (m[i] / 2, m[i] % 2);
            // reduced**(2q) = (1 + sign*partner**2)**q
            for t in 0..=q {
                let mut b = binomial(q, t);
                if sign < 0 && t % 2 == 1 {
                    b = -b;
                }
                let mut mm = m.clone();
                mm[i] = r;
                mm[j] += 2 * t;
                *next.entry(mm).or_insert_with(BigRational::zero) +=
                    &k * BigRational::from_integer(b);
            }
        }
        poly = next;
    }
    poly.retain(|_, k| !k.is_zero());
    poly
}

#[cfg(test)]
#[path = "pythagorean_zero_tests.rs"]
mod tests;
