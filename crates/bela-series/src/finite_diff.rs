//! `sympy/calculus/finite_diff.py`: `finite_diff_weights` (Fornberg's
//! algorithm), `apply_finite_diff`, `_as_finite_diff` (behind
//! `Derivative.as_finite_difference`) and `differentiate_finite`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::order::sympy_args;

/// The points of a finite difference: a step size around `x0`, or the
/// points themselves.
#[derive(Clone, Debug)]
pub enum Points {
    Step(Expr),
    List(Vec<Expr>),
}

/// A derivative count as a machine integer.
fn as_count(c: &Expr) -> Result<usize> {
    let bad = || Error::Unsupported("finite differences of symbolic order".into());
    match c.node() {
        Node::Number(crate::number::Number::Integer(i)) => {
            i.to_string().parse::<usize>().map_err(|_| bad())
        }
        _ => Err(bad()),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FiniteDiffContext {
    /// `finite_diff_weights(order, x_list, x0)`: `delta[m][n][nu]`, the
    /// weight of `x_list[nu]` in the `m`-th derivative at `x0` from the
    /// first `n + 1` points.
    fn finite_diff_weights(&self, order: usize, x_list: &[Expr], x0: &Expr) -> Vec<Vec<Vec<Expr>>>;
    /// `apply_finite_diff(order, x_list, y_list, x0)`; the lists have the
    /// same nonzero length.
    fn apply_finite_diff(&self, order: usize, x_list: &[Expr], y_list: &[Expr], x0: &Expr) -> Expr;
    /// `_as_finite_diff(derivative, points, x0, wrt)`.
    fn as_finite_diff(
        &self,
        derivative: &Expr,
        points: &Points,
        x0: Option<&Expr>,
        wrt: Option<&Expr>,
    ) -> Result<Expr>;
    /// `differentiate_finite`'s last step: each `Subs` in `e` replaced by
    /// the finite difference of its expression at its point.
    fn finite_diff_subs(&self, e: &Expr, points: &Points) -> Result<Expr>;
}

impl FiniteDiffContext for crate::Context {
    fn finite_diff_weights(&self, order: usize, x_list: &[Expr], x0: &Expr) -> Vec<Vec<Vec<Expr>>> {
        let m_max = order;
        let n_max = x_list.len().saturating_sub(1);
        let zero = self.zero();
        let mut delta = vec![vec![vec![zero.clone(); n_max + 1]; n_max + 1]; m_max + 1];
        delta[0][0][0] = self.one();
        let mut c1 = self.one();
        for n in 1..=n_max {
            let mut c2 = self.one();
            for nu in 0..n {
                let c3 = self.sub_(&x_list[n], &x_list[nu]);
                c2 = self.mul_(vec![c2, c3.clone()]);
                if n <= m_max {
                    delta[n][n - 1][nu] = zero.clone();
                }
                let dx = self.sub_(&x_list[n], x0);
                for m in 0..=n.min(m_max) {
                    let a = self.mul_(vec![dx.clone(), delta[m][n - 1][nu].clone()]);
                    let v = if m == 0 {
                        a
                    } else {
                        let b = self.mul_(vec![
                            self.integer(m as i64),
                            delta[m - 1][n - 1][nu].clone(),
                        ]);
                        self.sub_(&a, &b)
                    };
                    delta[m][n][nu] = self.div_(&v, &c3);
                }
            }
            let dx = self.sub_(&x_list[n - 1], x0);
            for m in 0..=n.min(m_max) {
                let b = self.mul_(vec![dx.clone(), delta[m][n - 1][n - 1].clone()]);
                let inner = if m == 0 {
                    self.neg_(&b)
                } else {
                    let a = self.mul_(vec![
                        self.integer(m as i64),
                        delta[m - 1][n - 1][n - 1].clone(),
                    ]);
                    self.sub_(&a, &b)
                };
                delta[m][n][n] = self.mul_(vec![self.div_(&c1, &c2), inner]);
            }
            c1 = c2;
        }
        delta
    }
    fn apply_finite_diff(&self, order: usize, x_list: &[Expr], y_list: &[Expr], x0: &Expr) -> Expr {
        let n = x_list.len() - 1;
        let delta = self.finite_diff_weights(order, x_list, x0);
        let mut derivative = self.zero();
        for (nu, y) in y_list.iter().enumerate() {
            let w = delta
                .get(order)
                .map_or_else(|| self.zero(), |d| d[n][nu].clone());
            let t = self.mul_(vec![w, y.clone()]);
            derivative = self.add_(vec![derivative, t]);
        }
        derivative
    }
    fn as_finite_diff(
        &self,
        derivative: &Expr,
        points: &Points,
        x0: Option<&Expr>,
        wrt: Option<&Expr>,
    ) -> Result<Expr> {
        let d = derivative;
        if !matches!(d.node(), Node::Compound(Compound::Derivative, _)) {
            let args = sympy_args(d);
            if args.is_empty() {
                return Ok(d.clone());
            }
            let new = args
                .iter()
                .map(|a| self.as_finite_diff(a, points, x0, wrt))
                .collect::<Result<Vec<_>>>()?;
            return self.rebuild(d.node(), new);
        }
        let vc: Vec<(Expr, Expr)> = d.args()[1..]
            .iter()
            .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
            .collect();
        let Some(wrt) = wrt else {
            let mut d = d.clone();
            let mut old: Option<&Expr> = None;
            for (v, _) in &vc {
                if old == Some(v) {
                    continue;
                }
                d = self.as_finite_diff(&d, points, x0, Some(v))?;
                old = Some(v);
            }
            return Ok(d);
        };
        let count = |v: &Expr| -> Result<usize> {
            let mut n = 0usize;
            for (w, c) in &vc {
                if w == v {
                    n += as_count(c)?;
                }
            }
            Ok(n)
        };
        let order = count(wrt)?;
        let x0 = x0.cloned().unwrap_or_else(|| wrt.clone());
        let points: Vec<Expr> = match points {
            Points::List(p) => p.clone(),
            Points::Step(h) => self.finite_diff_grid(h, wrt, &x0, order)?,
        };
        let mut others: Vec<(Expr, Expr)> = vec![(wrt.clone(), self.zero())];
        let mut seen: Vec<&Expr> = vec![];
        for (v, _) in &vc {
            if v == wrt || seen.contains(&v) {
                continue;
            }
            seen.push(v);
            others.push((v.clone(), self.integer(count(v)? as i64)));
        }
        if points.len() < order + 1 {
            return Err(Error::InvalidArgument(format!(
                "Too few points for order {order}"
            )));
        }
        let expr = &d.args()[0];
        let ys = points
            .iter()
            .map(|p| {
                let e = self.subs_(expr, wrt, p)?;
                self.derivative_(&e, others.clone(), false)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(self.apply_finite_diff(order, &points, &ys, &x0))
    }
    fn finite_diff_subs(&self, e: &Expr, points: &Points) -> Result<Expr> {
        self.replace_walk(e, true, &mut |a: &Expr| {
            if !matches!(a.node(), Node::Compound(Compound::Subs, _)) {
                return Ok(None);
            }
            let (expr, vars, pts) = (&a.args()[0], &a.args()[1], &a.args()[2]);
            let r =
                self.as_finite_diff(expr, points, Some(&pts.args()[0]), Some(&vars.args()[0]))?;
            Ok(Some(r))
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FiniteDiffContextInternal {
    /// The equidistant points around `x0` with step `h` for a derivative
    /// of order `order`: the grid point and `order` neighbours for an
    /// even order, else the half-way points.
    fn finite_diff_grid(&self, h: &Expr, wrt: &Expr, x0: &Expr, order: usize) -> Result<Vec<Expr>>;
}

impl FiniteDiffContextInternal for crate::Context {
    fn finite_diff_grid(&self, h: &Expr, wrt: &Expr, x0: &Expr, order: usize) -> Result<Vec<Expr>> {
        let mut h = h.clone();
        let is_function = matches!(h.node(), Node::Func(..) | Node::Apply(..));
        if is_function && h.args().contains(wrt) {
            h = self.subs_(&h, wrt, x0)?;
        }
        let at = |t: Expr| self.add_(vec![x0.clone(), t]);
        Ok(if order % 2 == 0 {
            let k = (order / 2) as i64;
            (-k..=k)
                .map(|i| at(self.mul_(vec![h.clone(), self.integer(i)])))
                .collect()
        } else {
            let k = order as i64;
            (-k..=k)
                .step_by(2)
                .map(|i| {
                    let t = self.mul_(vec![h.clone(), self.integer(i)]);
                    at(self.div_(&t, &self.integer(2)))
                })
                .collect()
        })
    }
}
