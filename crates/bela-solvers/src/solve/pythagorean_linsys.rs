//! Exact elimination of a linear system whose coefficients are polynomials
//! in independent atoms modulo `sin(u)**2 + cos(u)**2 = 1` and
//! `cosh(u)**2 - sinh(u)**2 = 1`.
//!
//! The EX domain's elimination treats `sin(u)` and `cos(u)` as unrelated,
//! so it can divide by a pivot that is zero modulo the identities and
//! return a solution of an inconsistent system, or a particular solution
//! of a rank-deficient one. Here every coefficient is reduced to its normal
//! form (see [`super::pythagorean_zero`]), and a fraction-free Gauss-Jordan
//! elimination keeps every entry reduced, so "zero" is exact: the atoms
//! are symbols, applied undefined functions, their derivatives, and
//! `sin`, `cos`, `sinh`, `cosh` of those, which satisfy no other algebraic
//! relation. The quotient ring is a domain (each identity is a smooth conic,
//! geometrically irreducible), so the elimination's pivots and rank are
//! those of the true system.

use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::pythagorean_zero::{Poly, Rule, reduce, rules, to_poly};
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node};

/// Entries with more terms than this make the elimination decline.
const MAX_ENTRY_TERMS: usize = 2000;

mod unit_core;

/// The exact solution of a linear system.
pub(crate) enum Exact {
    Inconsistent,
    /// The pivot columns (increasing) and each pivot unknown's value.
    Solved(Vec<usize>, Vec<(usize, Expr)>),
    /// Unique generic solution, obtained using only constant pivots and one
    /// determinant. The coefficients are exact, including binary floats.
    UnitCore(Vec<(usize, Expr)>),
}

/// Whether `e` can be a generator: one that satisfies no algebraic relation
/// with the others beyond the identities.
fn eligible(e: &Expr) -> bool {
    let base = |u: &Expr| {
        matches!(
            u.node(),
            Node::Symbol(_) | Node::Apply(..) | Node::Compound(Compound::Derivative, _)
        )
    };
    match e.node() {
        Node::Func(Func::Sin | Func::Cos | Func::Sinh | Func::Cosh, args) => {
            matches!(&args[..], [u] if base(u))
        }
        _ => base(e),
    }
}

fn mul(p: &Poly, q: &Poly) -> Poly {
    let mut out = Poly::with_capacity(p.len() * q.len());
    for (m, a) in p {
        for (n, b) in q {
            let mn: Vec<usize> = m.iter().zip(n).map(|(x, y)| x + y).collect();
            *out.entry(mn).or_insert_with(BigRational::zero) += a * b;
        }
    }
    out
}

/// `p*a - q*b`, reduced.
fn combine(p: &Poly, a: &Poly, q: &Poly, b: &Poly, rules: &[Rule]) -> Poly {
    let mut out = mul(p, a);
    for (m, k) in mul(q, b) {
        *out.entry(m).or_insert_with(BigRational::zero) -= k;
    }
    reduce(out, rules)
}

/// Divide a row by the rational content of its entries.
fn primitive(row: &mut [Poly]) {
    let mut num = num_bigint::BigInt::zero();
    let mut den = num_bigint::BigInt::one();
    for k in row.iter().flat_map(|p| p.values()) {
        num = num.gcd(k.numer());
        den = den.lcm(k.denom());
    }
    if num.is_zero() {
        return;
    }
    let s = BigRational::new(den, num);
    for k in row.iter_mut().flat_map(|p| p.values_mut()) {
        *k = &*k * &s;
    }
}

/// The value of a polynomial at the atoms.
fn to_expr(c: &crate::Context, p: &Poly, atoms: &[Expr], float: bool) -> Result<Expr> {
    let mut keys: Vec<&Vec<usize>> = p.keys().collect();
    keys.sort();
    let mut terms = Vec::with_capacity(keys.len());
    for m in keys {
        let k = &p[m];
        let mut t = vec![if float {
            c.float(k.to_f64().unwrap_or(f64::NAN))
        } else {
            c.rational(k.numer().clone(), k.denom().clone())?
        }];
        for (a, &e) in atoms.iter().zip(m) {
            if e != 0 {
                t.push(c.pow(a, &c.int(e as i64))?);
            }
        }
        terms.push(c.mul(t)?);
    }
    c.add(terms)
}

fn has_float(e: &Expr) -> bool {
    crate::traverse::has_where(e, |x| matches!(x.node(), Node::Number(n) if !n.is_exact()))
}

/// Solve the system `sum(coefficient * unknown) + constant = 0` exactly,
/// or `None` when it is not eligible (a nonlinear term, another atom, a
/// coefficient that is not exactly rational, or entries that grow too
/// large).
pub(crate) fn exact_linsys(
    c: &crate::Context,
    polys: &[Vec<(Vec<usize>, bela_polys::domain::Coef)>],
    dom: &bela_polys::domain::Dom,
    unknowns: &[Expr],
) -> Option<Exact> {
    let n = unknowns.len();
    use bela_polytools::poly::dom_coef_to_expr;
    let mut exprs = vec![];
    let mut slots = vec![];
    for (r, terms) in polys.iter().enumerate() {
        for (m, k) in terms {
            let col = match m.iter().sum::<usize>() {
                0 => n,
                1 => m.iter().position(|&e| e == 1)?,
                _ => return None,
            };
            exprs.push(c.expand(&dom_coef_to_expr(c, k, dom)).ok()?);
            slots.push((r, col));
        }
    }
    let float = exprs.iter().any(has_float);
    let is_coeff = |x: &Expr| matches!(x.node(), Node::Number(_));
    let (reps, atoms) = c.parallel_dict_no_gens_with(&exprs, &is_coeff);
    if !atoms.iter().all(eligible) {
        return None;
    }
    let rules = rules(&atoms);
    let rows = polys.len();
    let mut a: Vec<Vec<Poly>> = vec![vec![Poly::new(); n + 1]; rows];
    for ((r, col), rep) in slots.into_iter().zip(reps) {
        let p = reduce(to_poly(rep)?, &rules);
        if p.len() > MAX_ENTRY_TERMS {
            return None;
        }
        a[r][col] = p;
    }
    if rows == n
        && n >= 8
        && atoms.iter().all(unit_core::independent_atom)
        && let Some(values) = unit_core::solve(c, &a, &atoms, &rules)
    {
        return Some(Exact::UnitCore(values));
    }
    let mut r = 0;
    let mut pivots = vec![];
    for col in 0..n {
        let Some(i) = (r..rows).find(|&i| !a[i][col].is_empty()) else {
            continue;
        };
        a.swap(r, i);
        for k in 0..rows {
            if k == r || a[k][col].is_empty() {
                continue;
            }
            let (p, q) = (&a[r][col], &a[k][col]);
            let mut row = Vec::with_capacity(n + 1);
            for j in 0..=n {
                let e = combine(p, &a[k][j], q, &a[r][j], &rules);
                if e.len() > MAX_ENTRY_TERMS {
                    return None;
                }
                row.push(e);
            }
            primitive(&mut row);
            a[k] = row;
        }
        pivots.push(col);
        r += 1;
    }
    if a[r..].iter().any(|row| !row[n].is_empty()) {
        return Some(Exact::Inconsistent);
    }
    let mut values = vec![];
    for (i, &p) in pivots.iter().enumerate() {
        // a[i][p]*x_p + sum(a[i][j]*x_j, j free) + a[i][n] = 0
        // so x_p = -(a[i][n] + sum(..))/a[i][p]; the sign goes where it
        // leaves the denominator's leading coefficient positive
        let positive = a[i][p]
            .iter()
            .max_by(|x, y| x.0.cmp(y.0))
            .is_some_and(|(_, k)| k.is_positive());
        let signed = |q: &Poly, minus: bool| -> Poly {
            let mut q = q.clone();
            if minus {
                for k in q.values_mut() {
                    *k = -&*k;
                }
            }
            q
        };
        let mut terms = vec![to_expr(c, &signed(&a[i][n], positive), &atoms, float).ok()?];
        for j in p + 1..n {
            if !pivots.contains(&j) && !a[i][j].is_empty() {
                let k = to_expr(c, &signed(&a[i][j], positive), &atoms, float).ok()?;
                terms.push(c.mul([k, unknowns[j].clone()]).ok()?);
            }
        }
        let num = c.add(terms).ok()?;
        let den = to_expr(c, &signed(&a[i][p], !positive), &atoms, float).ok()?;
        let mut v = c.div(&num, &den).ok()?;
        if !float {
            v = c.cancel(&v, &[]).unwrap_or(v);
        }
        values.push((p, v));
    }
    Some(Exact::Solved(pivots, values))
}
