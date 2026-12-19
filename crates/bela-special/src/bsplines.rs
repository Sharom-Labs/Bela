//! B-splines (`sympy/functions/special/bsplines.py`): `bspline_basis`,
//! `bspline_basis_set` and `interpolating_spline`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};
use crate::hash::ExprMap;

/// `rel.lts` and `rel.gts`: the lesser and the greater side of an
/// inequality.
fn sides(rel: &Expr) -> Option<(Expr, Expr)> {
    match rel.node() {
        Node::Compound(Compound::LessThan | Compound::StrictLessThan, a) => {
            Some((a[0].clone(), a[1].clone()))
        }
        Node::Compound(Compound::GreaterThan | Compound::StrictGreaterThan, a) => {
            Some((a[1].clone(), a[0].clone()))
        }
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BsplinesContext {
    /// `bspline_basis(d, knots, n, x)`: the `n`-th B-spline of degree `d`
    /// with `knots`, at `x`.
    fn bspline_basis(&self, d: i64, knots: &[Expr], n: i64, xvar: &Expr) -> Result<Expr>;
    /// `bspline_basis_set(d, knots, x)`: the `len(knots) - d - 1`
    /// B-splines of degree `d` with `knots`.
    fn bspline_basis_set(&self, d: i64, knots: &[Expr], x: &Expr) -> Result<Vec<Expr>>;
    /// `interpolating_spline(d, x, X, Y)`: the spline of degree `d`
    /// through the points `(X[i], Y[i])`.
    fn interpolating_spline(&self, d: &Expr, x: &Expr, xs: &[Expr], ys: &[Expr]) -> Result<Expr>;
}

impl BsplinesContext for crate::Context {
    fn bspline_basis(&self, d: i64, knots: &[Expr], n: i64, xvar: &Expr) -> Result<Expr> {
        self.check_all(knots)?;
        self.check(xvar)?;
        let x = self.dummy(None, &[], None)?;
        let n_intervals = knots.len() as i64 - 1;
        if n + d + 1 > n_intervals {
            return Err(Error::InvalidArgument(
                "n + d + 1 must not exceed len(knots) - 1".into(),
            ));
        }
        // `knots[i]`: Python indexing (a negative index counts from the end).
        let len = knots.len() as i64;
        let k = |i: i64| -> Result<&Expr> {
            let j = if i < 0 { i + len } else { i };
            if !(0..len).contains(&j) {
                return Err(Error::Index("tuple index out of range".into()));
            }
            Ok(&knots[j as usize])
        };
        let result = if d == 0 {
            // Piecewise((S.One, Interval(knots[n], knots[n + 1]).contains(x)), (0, True))
            let ivl = self.interval(k(n)?, k(n + 1)?, false, false)?;
            let c = self.set_contains(&ivl, &x)?;
            self.piecewise_new(
                vec![(self.one(), c), (self.zero(), self.boolean(true))],
                true,
            )?
        } else if d > 0 {
            let denom = self.sub_(k(n + d + 1)?, k(n + 1)?);
            let (bb, b2) = if !denom.is_zero() {
                (
                    self.div_(&self.sub_(k(n + d + 1)?, &x), &denom),
                    self.bspline_basis(d - 1, knots, n + 1, &x)?,
                )
            } else {
                (self.zero(), self.zero())
            };
            let denom = self.sub_(k(n + d)?, k(n)?);
            let (a, b1) = if !denom.is_zero() {
                (
                    self.div_(&self.sub_(&x, k(n)?), &denom),
                    self.bspline_basis(d - 1, knots, n, &x)?,
                )
            } else {
                (self.zero(), self.zero())
            };
            self.add_splines(&a, &b1, &bb, &b2, &x)?
        } else {
            return Err(Error::InvalidArgument(format!(
                "degree must be non-negative: {n}"
            )));
        };
        let mut map = ExprMap::default();
        map.insert(x, xvar.clone());
        Ok(self.xreplace_one(&result, &map))
    }
    fn bspline_basis_set(&self, d: i64, knots: &[Expr], x: &Expr) -> Result<Vec<Expr>> {
        let n_splines = knots.len() as i64 - d - 1;
        (0..n_splines.max(0))
            .map(|i| self.bspline_basis(d, knots, i, x))
            .collect()
    }
    fn interpolating_spline(&self, d: &Expr, x: &Expr, xs: &[Expr], ys: &[Expr]) -> Result<Expr> {
        self.check_all([d, x])?;
        self.check_all(xs)?;
        self.check_all(ys)?;
        let deg = match d.as_number() {
            Some(crate::number::Number::Integer(i)) if !i.is_negative() && !i.is_zero() => i
                .to_i64()
                .ok_or_else(|| Error::InvalidArgument("degree too large".into()))?,
            _ => {
                return Err(Error::InvalidArgument(format!(
                    "Spline degree must be a positive integer, not {}.",
                    crate::display::to_str(d)
                )));
            }
        };
        if xs.len() != ys.len() {
            return Err(Error::InvalidArgument(
                "Number of X and Y coordinates must be the same.".into(),
            ));
        }
        if (xs.len() as i64) < deg + 1 {
            return Err(Error::InvalidArgument(
                "Degree must be less than the number of control points.".into(),
            ));
        }
        for w in xs.windows(2) {
            if !self.bspline_truth(Compound::StrictLessThan, &w[0], &w[1])? {
                return Err(Error::InvalidArgument(
                    "The x-coordinates must be strictly increasing.".into(),
                ));
            }
        }
        let (ju, len) = (deg as usize, xs.len());
        // xs[lo:len - hi], as Python slices it
        let slice = |lo: usize, hi: usize| -> &[Expr] {
            let end = len.saturating_sub(hi);
            if lo >= end { &[] } else { &xs[lo..end] }
        };
        let interior: Vec<Expr> = if deg % 2 == 1 {
            let j = ju.div_ceil(2);
            slice(j, j).to_vec()
        } else {
            // [(a + b) / 2 for a, b in zip(X[j:-j - 1], X[j + 1:-j])]
            let j = ju / 2;
            let a = slice(j, j + 1);
            let b = slice(j + 1, j);
            a.iter()
                .zip(b)
                .map(|(a, b)| self.div_(&self.add_(vec![a.clone(), b.clone()]), &self.int(2)))
                .collect()
        };
        let mut knots = vec![xs[0].clone(); ju + 1];
        knots.extend(interior);
        knots.extend(std::iter::repeat_n(xs[len - 1].clone(), ju + 1));
        let basis = self.bspline_basis_set(deg, &knots, x)?;
        // linsolve((Matrix(A), Matrix(Y)), c0, ..., c(n - 1))
        let cs = (0..len)
            .map(|i| self.dummy(Some(&format!("c{i}")), &[], None))
            .collect::<Result<Vec<_>>>()?;
        let mut eqs = vec![];
        for (v, yv) in xs.iter().zip(ys) {
            let mut terms = vec![];
            for (b, c) in basis.iter().zip(&cs) {
                terms.push(self.mul_(vec![self.subs_(b, x, v)?, c.clone()]));
            }
            eqs.push(self.sub_(&self.add_(terms), yv));
        }
        let coeff = crate::ext::solve::linsolve_eqs(self, &eqs, &cs)?
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        // the intervals, sorted by their bounds
        let t = self.boolean(true);
        let mut intervals: Vec<Expr> = vec![];
        for b in &basis {
            for (_, c) in Self::bspline_pairs(b) {
                if c != t && !intervals.contains(&c) {
                    intervals.push(c);
                }
            }
        }
        let mut keyed = intervals
            .into_iter()
            .map(|c| Ok((self.bspline_ivl(&c, x)?, c)))
            .collect::<Result<Vec<_>>>()?;
        let mut err = None;
        keyed.sort_by(|(p, _), (q, _)| {
            let mut lt = |a: &Expr, b: &Expr| {
                self.bspline_truth(Compound::StrictLessThan, a, b)
                    .unwrap_or_else(|e| {
                        err.get_or_insert(e);
                        false
                    })
            };
            // tuple comparison: (lower, upper)
            if p.0 != q.0 {
                if lt(&p.0, &q.0) {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                }
            } else if p.1 == q.1 {
                std::cmp::Ordering::Equal
            } else if lt(&p.1, &q.1) {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            }
        });
        if let Some(e) = err {
            return Err(e);
        }
        let basis_pairs: Vec<Vec<(Expr, Expr)>> = basis.iter().map(Self::bspline_pairs).collect();
        let mut spline = vec![];
        for (_, i) in keyed {
            let mut piece = self.zero();
            for (c, pairs) in coeff.iter().zip(&basis_pairs) {
                // {c: e for e, c in b.args}: the last pair of a condition
                let e = pairs
                    .iter()
                    .rev()
                    .find(|(_, cond)| *cond == i)
                    .map_or_else(|| self.zero(), |(e, _)| e.clone());
                piece = self.add_(vec![piece, self.mul_(vec![c.clone(), e])]);
            }
            spline.push((piece, i));
        }
        self.piecewise_new(spline, true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait BsplinesContextInternal {
    /// `_ivl(cond, x)`: the bounds `(lower, upper)` of the condition
    /// `And(x >= lower, x <= upper)`.
    fn bspline_ivl(&self, cond: &Expr, x: &Expr) -> Result<(Expr, Expr)>;
    /// The truth value of `lhs <k> rhs`, as Python's `bool` of the
    /// relational (`TypeError` when undecided).
    fn bspline_truth(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<bool>;
    /// The `(expr, cond)` pairs of a `Piecewise`.
    fn bspline_pairs(pw: &Expr) -> Vec<(Expr, Expr)>;
    /// `_add_splines(c, b1, d, b2, x)`: `c*b1 + d*b2` of two splines, the
    /// pieces of equal intervals added.
    fn add_splines(&self, c: &Expr, b1: &Expr, d: &Expr, b2: &Expr, x: &Expr) -> Result<Expr>;
}

impl BsplinesContextInternal for crate::Context {
    fn bspline_ivl(&self, cond: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        if let Node::Compound(Compound::And, a) = cond.node()
            && a.len() == 2
        {
            let (mut p, mut q) = (&a[0], &a[1]);
            if let (Some(sp), Some(_)) = (sides(p), sides(q)) {
                if sp.0 == *x {
                    std::mem::swap(&mut p, &mut q);
                }
                let (pl, _) = sides(p).unwrap();
                let (_, qg) = sides(q).unwrap();
                return Ok((pl, qg));
            }
        }
        Err(Error::Type(format!(
            "unexpected cond type: {}",
            crate::display::to_str(cond)
        )))
    }
    fn bspline_truth(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<bool> {
        let r = self.relational(k, lhs, rhs)?;
        match r.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => Err(Error::Type(format!(
                "cannot determine truth value of Relational: {}",
                crate::display::to_str(&r)
            ))),
        }
    }
    fn bspline_pairs(pw: &Expr) -> Vec<(Expr, Expr)> {
        pw.args()
            .iter()
            .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
            .collect()
    }
    fn add_splines(&self, c: &Expr, b1: &Expr, d: &Expr, b2: &Expr, x: &Expr) -> Result<Expr> {
        let rv = if b1.is_zero() || c.is_zero() {
            self.piecewise_fold(&self.mul_(vec![d.clone(), b2.clone()]), None)?
        } else if b2.is_zero() || d.is_zero() {
            self.piecewise_fold(&self.mul_(vec![c.clone(), b1.clone()]), None)?
        } else {
            let mut new_args = vec![];
            let p1 = self.piecewise_fold(&self.mul_(vec![c.clone(), b1.clone()]), None)?;
            let p2 = self.piecewise_fold(&self.mul_(vec![d.clone(), b2.clone()]), None)?;
            let p1args = Self::bspline_pairs(&p1);
            let mut p2args = Self::bspline_pairs(&p2);
            p2args.pop();
            for (expr, cond) in &p1args[..p1args.len() - 1] {
                let mut expr = expr.clone();
                let lower = self.bspline_ivl(cond, x)?.0;
                for i in 0..p2args.len() {
                    let (expr2, cond2) = p2args[i].clone();
                    let (lower_2, upper_2) = self.bspline_ivl(&cond2, x)?;
                    if cond2 == *cond {
                        expr = self.add_(vec![expr, expr2]);
                        p2args.remove(i);
                        break;
                    } else if self.bspline_truth(Compound::StrictLessThan, &lower_2, &lower)?
                        && self.bspline_truth(Compound::LessThan, &upper_2, &lower)?
                    {
                        new_args.push((expr2, cond2));
                        p2args.remove(i);
                        break;
                    }
                }
                new_args.push((expr, cond.clone()));
            }
            new_args.extend(p2args);
            new_args.push((self.zero(), self.boolean(true)));
            self.piecewise_new(new_args, false)?
        };
        Ok(self.expand_(&rv))
    }
}
