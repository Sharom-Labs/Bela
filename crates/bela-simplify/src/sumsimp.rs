//! Simplification of sums and products: `Sum._eval_simplify`,
//! `Product._eval_simplify`, and `sum_simplify`, `sum_combine`,
//! `sum_add`, `factor_sum`, `product_simplify` and `product_mul` from
//! `sympy/simplify/simplify.py`, with `_factor_sum_int` from
//! `sympy/core/exprtools.py`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::order::sympy_args;
use crate::traverse::post_order;

use crate::build::concrete::{is_product, is_sum};
use crate::settings::SimplifyOpts;

fn has_kind(e: &Expr, pred: fn(&Expr) -> bool) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(pred)
}

/// A held sum can become an exact telescoper after parameter substitution.
/// Recognize the pole-free rational tail without distributing the summand
/// into two divergent series or invoking general summation from simplify.
fn specialized_rational_tail(c: &Context, sum: &Expr) -> Option<Expr> {
    let [term, limit] = sum.args() else {
        return None;
    };
    let [index, lower, upper] = limit.args() else {
        return None;
    };
    let rational = |e: &Expr| e.as_number().is_some_and(Number::is_exact);
    if !matches!(upper.node(), Node::Special(Special::Infinity))
        || !matches!(index.node(), Node::Symbol(_))
        || !rational(lower)
    {
        return None;
    }
    // Inspect the original factors rather than combining rational expressions,
    // which could cancel a denominator before we have checked its poles.
    let mut num = c.one();
    let mut factors = Vec::new();
    for factor in c.make_mul_args(term) {
        if rational(&factor) {
            num = c.mul_(vec![num, factor]);
        } else if let Node::Pow([base, exponent]) = factor.node()
            && exponent == &c.int(-1)
        {
            factors.extend(c.make_mul_args(base));
        } else {
            return None;
        }
    }
    let [left, right] = factors.as_slice() else {
        return None;
    };
    let affine = |factor: &Expr| {
        if post_order(std::slice::from_ref(factor))
            .iter()
            .any(|e| e != index && !rational(e) && !matches!(e.node(), Node::Add(_) | Node::Mul(_)))
        {
            return None;
        }
        let [slope, intercept]: [Expr; 2] = c
            .linear_coeffs(factor, std::slice::from_ref(index))?
            .try_into()
            .ok()?;
        (rational(&slope) && !slope.is_zero() && rational(&intercept))
            .then(|| (c.div_(&intercept, &slope), slope))
    };
    let (u, a) = affine(left)?;
    let (v, b) = affine(right)?;
    let gap = c.sub_(&v, &u);
    let offset = if gap == c.one() {
        u
    } else if gap == c.int(-1) {
        v
    } else {
        return None;
    };
    let start = c.add_(vec![lower.clone(), offset]);
    // On this lattice the normalized factors are (start + j) and
    // (start + j + 1). There is a pole iff start is a nonpositive integer.
    if matches!(start.as_number(), Some(Number::Integer(k)) if k.is_zero() || k.is_negative()) {
        return None;
    }
    // 1/(x*(x+1)) = 1/x - 1/(x+1); the terminal reciprocal tends to zero.
    Some(c.div_(&num, &c.mul_(vec![a, b, start])))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SumsimpContext {
    /// `Sum._eval_simplify(**kwargs)`.
    fn sum_eval_simplify(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr>;
    /// `sum_simplify(s, **kwargs)`.
    fn sum_simplify(&self, s: &Expr, opts: SimplifyOpts) -> Result<Expr>;
    /// `sum_add(self, other, method)`.
    fn sum_add(&self, s: &Expr, o: &Expr, method: u8) -> Result<Expr>;
    /// `product_simplify(s, **kwargs)`.
    fn product_simplify(&self, s: &Expr, opts: SimplifyOpts) -> Result<Expr>;
    /// `product_mul(self, other, method)`.
    fn product_mul(&self, s: &Expr, o: &Expr, method: u8) -> Result<Expr>;
    /// `Product._eval_simplify(**kwargs)`.
    fn product_eval_simplify(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr>;
}

impl SumsimpContext for crate::Context {
    fn sum_eval_simplify(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let a = e.args();
        // An empty matrix sum is its shaped additive identity, even when
        // the summand depends on the bound variable. Do not turn it into
        // scalar zero or rely on factoring an independent matrix out.
        if crate::matrix_node::is_matrix(&a[0]) && self.has_empty_sequence(e) == Some(true) {
            return crate::ext::operations::zero_like(self, &a[0]);
        }
        if opts.doit
            && let Some(value) = specialized_rational_tail(self, e)
        {
            return Ok(value);
        }
        let function = self.simplify(&a[0], opts)?;
        let terms = self.make_add_args(&self.expand_(&function));
        let mut s_t = Vec::new();
        let mut o_t = Vec::new();
        for term in terms {
            if has_kind(&term, is_sum) {
                let mut out_terms = Vec::new();
                for sub in self.make_mul_args(&self.expand_(&term)) {
                    if is_sum(&sub) {
                        out_terms.push(self.sum_eval_simplify(&sub, opts)?);
                    } else {
                        out_terms.push(sub);
                    }
                }
                s_t.push(self.mul_(out_terms));
            } else {
                o_t.push(term);
            }
        }
        let mut args = vec![self.sum_combine(s_t)?];
        args.extend(o_t);
        let result = self.add_(args);
        let s = self.limits_new_(Compound::Sum, &result, a[1..].to_vec(), 1)?;
        Ok(self.factor_sum(&s))
    }
    fn sum_simplify(&self, s: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let mut s = s.clone();
        if !matches!(s.node(), Node::Add(_)) {
            let mut reps: ExprMap<Expr> = ExprMap::default();
            for a in post_order(std::slice::from_ref(&s)) {
                if matches!(a.node(), Node::Add(_))
                    && has_kind(&a, is_sum)
                    && !reps.contains_key(&a)
                {
                    let r = self.sum_simplify(&a, opts)?;
                    reps.insert(a, r);
                }
            }
            s = self.xreplace_one(&s, &reps);
        }
        let s = self.expand_(&s);
        if !matches!(s.node(), Node::Add(_)) {
            return Ok(s);
        }
        let mut s_t = Vec::new();
        let mut o_t = Vec::new();
        for term in sympy_args(&s) {
            let (sums, other): (Vec<Expr>, Vec<Expr>) =
                self.make_mul_args(&term).into_iter().partition(is_sum);
            if sums.is_empty() {
                o_t.push(term);
                continue;
            }
            let mut factors = vec![self.mul_(other)];
            for x in sums {
                factors.push(self.sum_eval_simplify(&x, opts)?);
            }
            s_t.push(self.mul_(factors));
        }
        let mut args = vec![self.sum_combine(s_t)?];
        args.extend(o_t);
        Ok(self.add_(args))
    }
    fn sum_add(&self, s: &Expr, o: &Expr, method: u8) -> Result<Expr> {
        let refactor = |val: &Expr| -> Result<Expr> {
            let args = self.make_mul_args(val);
            let sumv = args
                .iter()
                .find(|x| is_sum(x))
                .cloned()
                .ok_or(crate::Error::StopIteration)?;
            let constant = self.mul_(args.iter().filter(|x| **x != sumv).cloned().collect());
            let f = self.mul_(vec![constant, sumv.args()[0].clone()]);
            self.limits_new_(Compound::Sum, &f, sumv.args()[1..].to_vec(), 1)
        };
        let rs = if matches!(s.node(), Node::Mul(_)) {
            refactor(s)?
        } else {
            s.clone()
        };
        let ro = if matches!(o.node(), Node::Mul(_)) {
            refactor(o)?
        } else {
            o.clone()
        };
        if is_sum(&rs) && is_sum(&ro) {
            let (ls, lo) = (&rs.args()[1..], &ro.args()[1..]);
            let (fs, fo) = (&rs.args()[0], &ro.args()[0]);
            if method == 0 {
                if ls == lo {
                    let f = self.add_(vec![fs.clone(), fo.clone()]);
                    let sum = self.limits_new_(Compound::Sum, &f, ls.to_vec(), 1)?;
                    return Ok(self.factor_sum(&sum));
                }
            } else if method == 1
                && self
                    .simplify(&self.sub_(fs, fo), SimplifyOpts::default())?
                    .is_zero()
                && ls.len() == 1
                && lo.len() == 1
            {
                let (i, x1, y1) = crate::build::concrete::iab(&ls[0]);
                let (j, x2, y2) = crate::build::concrete::iab(&lo[0]);
                let one = self.one();
                if i == j {
                    if x2 == self.add_(vec![y1.clone(), one.clone()]) {
                        let sum = self.sum1(fs, &i, &x1, &y2)?;
                        return Ok(self.factor_sum(&sum));
                    } else if x1 == self.add_(vec![y2.clone(), one.clone()]) {
                        let sum = self.sum1(fs, &i, &x2, &y1)?;
                        return Ok(self.factor_sum(&sum));
                    }
                }
            }
        }
        Ok(self.add_(vec![s.clone(), o.clone()]))
    }
    fn product_simplify(&self, s: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let mut p_t = Vec::new();
        let mut o_t = Vec::new();
        for term in self.make_mul_args(s) {
            if is_product(&term) {
                let f = self.simplify(&term.args()[0], opts)?;
                p_t.push(self.limits_new_(Compound::Product, &f, term.args()[1..].to_vec(), 1)?);
            } else {
                o_t.push(term);
            }
        }
        let mut used = vec![false; p_t.len()];
        for method in 0..2 {
            for i in 0..p_t.len() {
                if used[i] {
                    continue;
                }
                for j in 0..p_t.len() {
                    if !used[j] && i != j {
                        let tmp = self.product_mul(&p_t[i], &p_t[j], method)?;
                        if is_product(&tmp) {
                            p_t[i] = tmp;
                            used[j] = true;
                        }
                    }
                }
            }
        }
        let mut result = self.mul_(o_t);
        for (i, t) in p_t.into_iter().enumerate() {
            if !used[i] {
                result = self.mul_(vec![result, t]);
            }
        }
        Ok(result)
    }
    fn product_mul(&self, s: &Expr, o: &Expr, method: u8) -> Result<Expr> {
        if is_product(s) && is_product(o) {
            let (ls, lo) = (&s.args()[1..], &o.args()[1..]);
            let (fs, fo) = (&s.args()[0], &o.args()[0]);
            if method == 0 {
                if ls == lo {
                    let f = self.mul_(vec![fs.clone(), fo.clone()]);
                    return self.limits_new_(Compound::Product, &f, ls.to_vec(), 1);
                }
            } else if method == 1
                && self
                    .simplify(&self.sub_(fs, fo), SimplifyOpts::default())?
                    .is_zero()
                && ls.len() == 1
                && lo.len() == 1
            {
                let (i, x1, y1) = crate::build::concrete::iab(&ls[0]);
                let (j, x2, y2) = crate::build::concrete::iab(&lo[0]);
                let one = self.one();
                if i == j {
                    if x2 == self.add_(vec![y1.clone(), one.clone()]) {
                        return self.product1(fs, &i, &x1, &y2);
                    } else if x1 == self.add_(vec![y2.clone(), one.clone()]) {
                        return self.product1(fs, &i, &x2, &y1);
                    }
                }
            }
        }
        Ok(self.mul_(vec![s.clone(), o.clone()]))
    }
    fn product_eval_simplify(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let rv = self.product_simplify(e, opts)?;
        if opts.doit { self.doit(&rv) } else { Ok(rv) }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SumsimpContextInternal {
    /// `_factor_sum_int(expr, radical, clear, fraction, sign)` for a Sum:
    /// the factors and terms independent of the summation variables
    /// taken out.
    fn factor_sum_int(
        &self,
        e: &Expr,
        radical: bool,
        clear: bool,
        fraction: bool,
        sign: bool,
    ) -> Expr;
    /// `factor_sum(Sum(...))`: `factor_terms` of the sum.
    fn factor_sum(&self, e: &Expr) -> Expr;
    /// `sum_combine(s_t)`.
    fn sum_combine(&self, s_t: Vec<Expr>) -> Result<Expr>;
}

impl SumsimpContextInternal for crate::Context {
    fn factor_sum_int(
        &self,
        e: &Expr,
        radical: bool,
        clear: bool,
        fraction: bool,
        sign: bool,
    ) -> Expr {
        let a = e.args();
        let result = &a[0];
        if result.is_zero() {
            return self.zero();
        }
        let limits = a[1..].to_vec();
        let wrt: Vec<Expr> = limits.iter().map(|l| l.args()[0].clone()).collect();
        let f = self.factor_terms_r(result, radical, clear, fraction, sign);
        let (i, d) = self.as_independent_syms(&f, &wrt);
        let kind = match e.node() {
            Node::Compound(k, _) => *k,
            _ => Compound::Sum,
        };
        let mk = |g: &Expr| {
            self.limits_new_(kind, g, limits.clone(), 1)
                .unwrap_or_else(|_| e.clone())
        };
        if let Node::Add(_) = f.node() {
            let one = mk(&self.one());
            return self.add_(vec![self.mul_(vec![i, one]), mk(&d)]);
        }
        self.mul_(vec![i, mk(&d)])
    }
    fn factor_sum(&self, e: &Expr) -> Expr {
        self.factor_terms(e, false, false, true)
    }
    fn sum_combine(&self, mut s_t: Vec<Expr>) -> Result<Expr> {
        let mut used = vec![false; s_t.len()];
        for method in 0..2 {
            for i in 0..s_t.len() {
                if used[i] {
                    continue;
                }
                for j in 0..s_t.len() {
                    if !used[j] && i != j {
                        let temp = self.sum_add(&s_t[i], &s_t[j], method)?;
                        if is_sum(&temp) || matches!(temp.node(), Node::Mul(_)) {
                            s_t[i] = temp;
                            used[j] = true;
                        }
                    }
                }
            }
        }
        let mut result = self.zero();
        for (i, t) in s_t.into_iter().enumerate() {
            if !used[i] {
                result = self.add_(vec![result, t]);
            }
        }
        Ok(result)
    }
}
