//! Limits of sequences (`sympy/series/limitseq.py`): `difference_delta`
//! and `limit_seq`, by the Stolz-Cesaro theorem over dominant terms.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_simplify::prelude::GammasimpContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::hash::ExprMap;
use crate::order::sympy_args;
use crate::rewrite::Target;
use crate::traverse::post_order;

fn has(e: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).contains(x)
}

fn has_sum(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Compound(Compound::Sum, _)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait LimitseqContext {
    /// `difference_delta(expr, n, step)`: `expr(n + step) - expr(n)`.
    fn difference_delta(&self, e: &Expr, n: Option<&Expr>, step: &Expr) -> Result<Expr>;
    /// `dominant(expr, n)`: the term of the sum `expr` that dominates the
    /// others for large `n`, if there is a unique one.
    fn dominant(&self, e: &Expr, n: &Expr) -> Result<Option<Expr>>;
    /// `limit_seq(expr, n, trials)`: the limit of the sequence `expr` as
    /// `n` goes to infinity, or `None` if it can't be found.
    fn limit_seq(&self, e: &Expr, n: Option<&Expr>, trials: usize) -> Result<Option<Expr>>;
}

impl LimitseqContext for crate::Context {
    fn difference_delta(&self, e: &Expr, n: Option<&Expr>, step: &Expr) -> Result<Expr> {
        let n = match n {
            Some(n) => n.clone(),
            None => {
                let free = self.free_symbols(e);
                match free.len() {
                    1 => free.into_iter().next().expect("one symbol"),
                    0 => return Ok(self.zero()),
                    _ => {
                        return Err(Error::InvalidArgument(format!(
                            "Since there is more than one variable in the expression, a \
                             variable must be supplied to take the difference of {}",
                            bela_core::display::to_str(e)
                        )));
                    }
                }
            }
        };
        if !step.is_constant() || ask(step, Fact::Finite) == Some(false) {
            return Err(Error::InvalidArgument(
                "Step should be a finite number.".into(),
            ));
        }
        self.dd(e, &n, step)
    }
    fn dominant(&self, e: &Expr, n: &Expr) -> Result<Option<Expr>> {
        let expanded = self.expand(&self.expand_func(e, true)?)?;
        let terms = self.make_add_args(&expanded);
        let mut term0 = terms[terms.len() - 1].clone();
        let mut comp = vec![term0.clone()];
        for t in &terms[..terms.len() - 1] {
            let r = self.div_(&term0, t);
            let mut g = self.gammasimp(&r)?;
            if g == r {
                g = self.factor(&r, &[])?;
            }
            let Some(l) = self.limit_seq(&g, Some(n), 5)? else {
                return Ok(None);
            };
            if l.is_zero() {
                term0 = t.clone();
                comp = vec![term0.clone()];
            } else if l != self.oo() && l != self.neg_oo() {
                comp.push(t.clone());
            }
        }
        if comp.len() > 1 {
            return Ok(None);
        }
        Ok(Some(term0))
    }
    fn limit_seq(&self, e: &Expr, n: Option<&Expr>, trials: usize) -> Result<Option<Expr>> {
        let n = match n {
            Some(n) => {
                if !self.free_symbols(e).contains(n) {
                    return Ok(Some(e.clone()));
                }
                n.clone()
            }
            None => {
                let free = self.free_symbols(e);
                match free.len() {
                    1 => free.into_iter().next().expect("one symbol"),
                    0 => return Ok(Some(e.clone())),
                    _ => {
                        return Err(Error::InvalidArgument(
                            "Expression has more than one variable. Please specify a variable."
                                .into(),
                        ));
                    }
                }
            }
        };
        let e = self.rewrite_named(e, &["fibonacci"], Target::GoldenRatio)?;
        let e = self.rewrite_named(
            &e,
            &["factorial", "subfactorial"],
            Target::Gamma { piecewise: true },
        )?;
        let dummy = |facts: &[(Fact, bool)]| self.dummy(Some("n"), facts, None);
        let n_ = dummy(&[(Fact::Integer, true), (Fact::Positive, true)])?;
        let n1 = dummy(&[(Fact::Odd, true), (Fact::Positive, true)])?;
        let n2 = dummy(&[(Fact::Even, true), (Fact::Positive, true)])?;
        let at = |v: &Expr| self.xreplace1(&e, &n, v);
        let alternating = post_order(std::slice::from_ref(&e))
            .iter()
            .any(|p| match p.node() {
                Node::Pow([b, x]) => ask(b, Fact::Negative) == Some(true) && has(x, &n),
                Node::Func(Func::Cos | Func::Sin, _) => true,
                _ => false,
            });
        let l1 = if alternating {
            let l1 = self.limit_seq_trials(&at(&n1), &n1, trials)?;
            if let Some(l1) = &l1 {
                let l2 = self.limit_seq_trials(&at(&n2), &n2, trials)?;
                if l2.as_ref() != Some(l1) {
                    let Some(l2) = l2 else {
                        return Err(Error::Attribute(
                            "'NoneType' object has no attribute 'is_comparable'".into(),
                        ));
                    };
                    let cmp = crate::build::compare::is_comparable;
                    if cmp(l1) && cmp(&l2) {
                        let lo = self.func_(Func::Min, vec![l1.clone(), l2.clone()]);
                        let hi = self.func_(Func::Max, vec![l1.clone(), l2]);
                        return self.accum_new(&lo, &hi).map(Some);
                    }
                    return Ok(None);
                }
            }
            l1
        } else {
            self.limit_seq_trials(&at(&n_), &n_, trials)?
        };
        if l1.is_some() {
            return Ok(l1);
        }
        if matches!(e.node(), Node::Add(_)) {
            let mut limits = vec![];
            for t in sympy_args(&e) {
                match self.limit_seq(&t, Some(&n), trials)? {
                    Some(l) => limits.push(l),
                    None => return Ok(None),
                }
            }
            return Ok(Some(self.add_(limits)));
        }
        if !has_sum(&e) {
            let abs = self.func_(Func::Abs, vec![at(&n_)]);
            if let Some(l) = self.limit_seq_trials(&abs, &n_, trials)? {
                if l.is_zero() {
                    return Ok(Some(self.zero()));
                }
            }
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait LimitseqContextInternal {
    /// `difference_delta` with `n` given: the class's own
    /// `_eval_difference_delta` where it has one and gives a (truthy)
    /// result, else `expr.subs(n, n + step) - expr`.
    fn dd(&self, e: &Expr, n: &Expr, step: &Expr) -> Result<Expr>;
    /// `e._eval_difference_delta(n, step)` of `Add`, `Mul`, `Pow` and
    /// `Sum`.
    fn eval_difference_delta(&self, e: &Expr, n: &Expr, step: &Expr) -> Result<Option<Expr>>;
    /// `Limit(expr, n, oo).doit(deep=False)`, `None` for SymPy's
    /// `NotImplementedError` and `PoleError`.
    fn limit_inf(&self, e: &Expr, n: &Expr) -> Result<Option<Expr>>;
    /// Whether the quotient of differences may have the limit of `num/den`
    /// (Stolz and Cesaro): `den` grows without bound, or both tend to 0.
    /// `false` only if one of them is known to do something else. With a
    /// `den` that tends to 1 the differences of `sin(n)**(2/n)/n**(1/n)`
    /// have limit 0.
    fn stolz_applies(&self, num: &Expr, den: &Expr, n: &Expr) -> Result<bool>;
    /// `_limit_seq(expr, n, trials)`.
    fn limit_seq_trials(&self, e: &Expr, n: &Expr, trials: usize) -> Result<Option<Expr>>;
    /// `e` with the `names` functions rewritten in terms of `target`
    /// (`e.rewrite(*funcs, target)`).
    fn rewrite_named(&self, e: &Expr, names: &[&str], target: Target) -> Result<Expr>;
}

impl LimitseqContextInternal for crate::Context {
    fn dd(&self, e: &Expr, n: &Expr, step: &Expr) -> Result<Expr> {
        if let Some(r) = self.eval_difference_delta(e, n, step)? {
            if crate::truthy(&r) {
                return Ok(r);
            }
        }
        let shifted = self.subs(e, n, &self.add_(vec![n.clone(), step.clone()]))?;
        Ok(self.sub_(&shifted, e))
    }
    fn eval_difference_delta(&self, e: &Expr, n: &Expr, step: &Expr) -> Result<Option<Expr>> {
        let n_step = || self.add_(vec![n.clone(), step.clone()]);
        Ok(match e.node() {
            Node::Add(_) => {
                let parts = sympy_args(e)
                    .iter()
                    .map(|a| self.dd(a, n, step))
                    .collect::<Result<Vec<_>>>()?;
                Some(self.add_(parts))
            }
            Node::Mul(_) => {
                let args = sympy_args(e);
                let arg0 = &args[0];
                let rest = self.mul_(args[1..].to_vec());
                let a = self.mul_(vec![
                    self.subs(arg0, n, &n_step())?,
                    self.dd(&rest, n, step)?,
                ]);
                let b = self.mul_(vec![self.dd(arg0, n, step)?, rest]);
                Some(self.add_(vec![a, b]))
            }
            Node::Pow([b, x]) => {
                if has(x, n) && !has(b, n) {
                    let new_x = self.subs(x, n, &n_step())?;
                    let p = self.pow_(b, &self.sub_(&new_x, x));
                    Some(self.mul_(vec![self.sub_(&p, &self.one()), e.clone()]))
                } else {
                    None
                }
            }
            Node::Compound(Compound::Sum, a) => {
                let last = a[a.len() - 1].args();
                let (k, upper) = (&last[0], &last[last.len() - 1]);
                let new_upper = self.subs(upper, n, &n_step())?;
                let f = if a.len() == 2 {
                    a[0].clone()
                } else {
                    self.limits_new(Compound::Sum, &a[0], &a[1..a.len() - 1], 1)?
                };
                let lim = self.tuple_(vec![
                    k.clone(),
                    self.add_(vec![upper.clone(), self.one()]),
                    new_upper,
                ]);
                let s = self.limits_new(Compound::Sum, &f, &[lim], 1)?;
                Some(self.doit(&s)?)
            }
            _ => None,
        })
    }
    fn limit_inf(&self, e: &Expr, n: &Expr) -> Result<Option<Expr>> {
        let l = self.limit_node(e, n, &self.oo(), "+")?;
        match self.limit_doit(&l, false) {
            Ok(r) => Ok(Some(r)),
            Err(Error::Unsupported(m)) if m.starts_with(super::RECURSION_MSG) => {
                Err(Error::Unsupported(m))
            }
            Err(Error::NotImplemented(_) | Error::Unsupported(_) | Error::Pole(_)) => Ok(None),
            Err(err) => Err(err),
        }
    }
    fn stolz_applies(&self, num: &Expr, den: &Expr, n: &Expr) -> Result<bool> {
        let limit = |e: &Expr| {
            if has_sum(e) {
                Ok(None)
            } else {
                self.limit_inf(e, n)
            }
        };
        let Some(d) = limit(den)? else {
            return Ok(true);
        };
        if crate::calculus::accumbounds::is_accum(&d)
            || ask(&d, Fact::Finite) == Some(true) && ask(&d, Fact::Zero) == Some(false)
        {
            return Ok(false);
        }
        Ok(!d.is_zero() || limit(num)?.is_none_or(|l| ask(&l, Fact::Zero) != Some(false)))
    }
    fn limit_seq_trials(&self, e: &Expr, n: &Expr, trials: usize) -> Result<Option<Expr>> {
        let mut e = e.clone();
        for _ in 0..trials {
            if !has_sum(&e) {
                if let Some(r) = self.limit_inf(&e, n)? {
                    return Ok(Some(r));
                }
            }
            let (num, den) = self.as_numer_denom(&e);
            if !has(&den, n) || !has(&num, n) {
                return self.limit_inf(&self.doit(&e)?, n);
            }
            if !self.stolz_applies(&num, &den, n)? {
                return Ok(None);
            }
            let num = self.dd(&self.expand(&num)?, n, &self.one())?;
            let den = self.dd(&self.expand(&den)?, n, &self.one())?;
            e = self.gammasimp(&self.div_(&num, &den))?;
            if !has_sum(&e) {
                if let Some(r) = self.limit_inf(&e, n)? {
                    return Ok(Some(r));
                }
            }
            let (num, den) = self.as_numer_denom(&e);
            let Some(num) = self.dominant(&num, n)? else {
                return Ok(None);
            };
            let Some(den) = self.dominant(&den, n)? else {
                return Ok(None);
            };
            e = self.gammasimp(&self.div_(&num, &den))?;
        }
        Ok(None)
    }
    fn rewrite_named(&self, e: &Expr, names: &[&str], target: Target) -> Result<Expr> {
        let mut memo: ExprMap<Expr> = ExprMap::default();
        for node in post_order(std::slice::from_ref(e)) {
            let args: Vec<Expr> = node.args().iter().map(|a| memo[a].clone()).collect();
            let changed = args.iter().zip(node.args()).any(|(a, b)| a != b);
            let rebuilt = if changed {
                self.rebuild(node.node(), args)?
            } else {
                node.clone()
            };
            let r = if names.contains(&crate::order::class_name(&rebuilt)) {
                let sargs = sympy_args(&rebuilt);
                self.rewrite_node(&rebuilt, &sargs, target)?
                    .unwrap_or(rebuilt)
            } else {
                rebuilt
            };
            memo.insert(node, r);
        }
        Ok(memo.remove(e).expect("root visited"))
    }
}
