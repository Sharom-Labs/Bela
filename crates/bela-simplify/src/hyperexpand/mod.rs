//! `hyperexpand` of generalized hypergeometric functions
//! (`sympy/simplify/hyperexpand.py`), for the series `eval_sum_hyper`
//! builds: order reduction, polynomial and shifted-sum recognition, the
//! special values of 2F1 at 1 and -1, and the formula collection reached
//! through shift operators.
//!
//! The whole formula collection of `add_formulae` is ported (in
//! [`formulae`]); a Lerch transcendent or an answer in terms of other
//! hypergeometric functions raises `NotImplementedError`. So do arguments
//! whose polar form (`polarify`) would make a difference: an imaginary
//! coefficient of a symbolic argument, or a negative one with a root of
//! the argument inside a branched function. A non-real number is lifted
//! whole (`polar_lift`), as SymPy does.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

#![allow(
    clippy::too_many_arguments,
    clippy::needless_range_loop,
    clippy::type_complexity,
    clippy::ptr_arg
)]
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::function::FunctionHead;
use crate::order::SortKeys;

use crate::build::summation_support::unsupported;

/// `z` with dummies for the powers in it that depend on the sheet of a
/// product or of another power, and the way back. A series has one value for
/// each `z`, but polar numbers would combine `(x**2)**(1/3)` to `x**(2/3)`.
fn closed_powers(z: &Expr) -> Result<(Expr, crate::hash::ExprMap<Expr>)> {
    let c = z.context();
    let mut back = crate::hash::ExprMap::default();
    let mut there = crate::hash::ExprMap::default();
    let mut pending = vec![z.clone()];
    while let Some(e) = pending.pop() {
        let closed = match e.node() {
            Node::Pow([base, exponent]) => {
                !matches!(base.node(), Node::Symbol(_))
                    && facts(base).positive() != Some(true)
                    && facts(exponent).integer() != Some(true)
            }
            Node::Func(Func::Exp, a) => facts(&a[0]).extended_real() != Some(true),
            _ => false,
        };
        if !closed || crate::assume::is_number(&e) {
            pending.extend(e.args().iter().cloned());
        } else if !there.contains_key(&e) {
            let d = c.dummy(Some("power"), &[], None)?;
            back.insert(d.clone(), e.clone());
            there.insert(e, d);
        }
    }
    Ok(if there.is_empty() {
        (z.clone(), back)
    } else {
        (c.xreplace_one(z, &there), back)
    })
}

/// These confluent bases cancel fractional monodromy between a power and
/// a special function. After polar denesting the two factors need not see
/// the same lifted argument on complex substitution. Do not publish that
/// representation on an unproved chart.
fn check_confluent_chart(ap: &[Expr], bq: &[Expr], z: &Expr, result: Expr) -> Result<Expr> {
    if ap.len() == 1
        && bq.len() == 1
        && facts(z).positive() != Some(true)
        && crate::traverse::has_where(&result, |term| {
            let Node::Func(Func::Lowergamma, args) = term.node() else {
                return false;
            };
            // A negative fractional order can itself be polar-lifted.
            let (order, _) = z.context().as_coeff_mul(&args[0]);
            matches!(order, crate::build::num::Coeff::Num(crate::number::Number::Rational(q))
                if q.denom() > &crate::number::Integer::from(2))
                && args.iter().any(|a| {
                    crate::traverse::has_where(a, |u| {
                        matches!(u.node(), Node::Func(Func::ExpPolar | Func::PolarLift, _))
                    })
                })
        })
    {
        return Err(unsupported(
            "hyperexpand: confluent expansion needs a common branch",
        ));
    }
    Ok(result)
}

pub mod expand;
pub mod expand_cases;
pub mod formulae;
pub mod hyperrep;
mod install;
mod laurent;
pub mod lerchphi;
pub mod lookup;
pub mod meijer;
pub mod ops;
pub mod plan;
pub mod polar;

pub use expand::{HxFormula, Rewrite};
pub use install::install;
pub use meijer::{MeijerColl, MeijerFormula, MeijerMatcher};
pub use ops::{MeijerShift, MeijerUnShift};

pub use crate::ext::hyperexpand::{NonrepGuard, nonrep_guard};

/// A hypergeometric function `pFq(ap; bq; z)` without its argument
/// (`Hyper_Function`), its parameters expanded.
#[derive(Clone, Debug, PartialEq)]
pub struct HyperFn {
    pub ap: Vec<Expr>,
    pub bq: Vec<Expr>,
}

pub type Mat = Vec<Vec<Expr>>;

/// The invariant vector of `build_invariants`.
pub type Inv = (usize, Vec<(Expr, usize)>, Vec<(Expr, usize)>);

/// An operator: a polynomial in `z*d/dz` (coefficients from the constant
/// term up).
#[derive(Clone, Debug)]
pub struct Op {
    pub coeffs: Vec<Expr>,
    /// The operator's `str()` (`None` for a `MultOperator`).
    pub label: Option<String>,
    /// The operator's class name (`ShiftA`, `MultOperator`, ...).
    pub kind: &'static str,
}

/// A Meijer G-function without its argument (`G_Function`), its
/// parameters expanded.
#[derive(Clone, Debug, PartialEq)]
pub struct GFn {
    pub an: Vec<Expr>,
    pub ap: Vec<Expr>,
    pub bm: Vec<Expr>,
    pub bq: Vec<Expr>,
}

/// The kinds of `HyperRep` functions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rep {
    Power1,
    Power2,
    Log1,
    Atanh,
    Asin1,
    Asin2,
    Sqrts1,
    Sqrts2,
    Log2,
    Cosasin,
    Sinasin,
}

impl Rep {
    const ALL: [Rep; 11] = [
        Rep::Power1,
        Rep::Power2,
        Rep::Log1,
        Rep::Atanh,
        Rep::Asin1,
        Rep::Asin2,
        Rep::Sqrts1,
        Rep::Sqrts2,
        Rep::Log2,
        Rep::Cosasin,
        Rep::Sinasin,
    ];

    fn name(self) -> &'static str {
        match self {
            Rep::Power1 => "HyperRep_power1",
            Rep::Power2 => "HyperRep_power2",
            Rep::Log1 => "HyperRep_log1",
            Rep::Atanh => "HyperRep_atanh",
            Rep::Asin1 => "HyperRep_asin1",
            Rep::Asin2 => "HyperRep_asin2",
            Rep::Sqrts1 => "HyperRep_sqrts1",
            Rep::Sqrts2 => "HyperRep_sqrts2",
            Rep::Log2 => "HyperRep_log2",
            Rep::Cosasin => "HyperRep_cosasin",
            Rep::Sinasin => "HyperRep_sinasin",
        }
    }

    /// The function `HyperRep_<name>` (the class of
    /// `sympy.functions.special.hyper`, which the bindings register).
    pub(crate) fn head(self) -> Result<FunctionHead> {
        static HEADS: std::sync::OnceLock<Vec<FunctionHead>> = std::sync::OnceLock::new();
        if let Some(h) = HEADS.get() {
            return Ok(h[self as usize].clone());
        }
        let heads = Rep::ALL
            .iter()
            .map(|r| FunctionHead::new(r.name(), None, &[], Box::new(RepDef(*r))))
            .collect::<Result<Vec<_>>>()?;
        Ok(HEADS.get_or_init(|| heads)[self as usize].clone())
    }

    /// `HyperRep_<name>` by its name (`power1`, ...).
    pub fn by_name(name: &str) -> Option<Rep> {
        Rep::ALL
            .iter()
            .find(|r| r.name().strip_prefix("HyperRep_") == Some(name))
            .copied()
    }
}

/// `HyperRep.eval`: all arguments but the last unpolarified.
struct RepDef(Rep);

impl crate::function::FunctionDef for RepDef {
    fn is_native(&self) -> bool {
        true
    }

    fn eval(&self, ctx: &Context, args: &[Expr]) -> Option<Expr> {
        let n = args.len().checked_sub(1)?;
        let new: Vec<Expr> = args
            .iter()
            .enumerate()
            .map(|(k, a)| if k < n { ctx.unpolarify_(a) } else { a.clone() })
            .collect();
        if new.as_slice() == args {
            return None;
        }
        let head = self.0.head().ok()?;
        ctx.apply(&head, &new).ok()
    }
}

/// The function head of `HyperRep_<name>`, for the bindings.
pub fn hyperrep_head(name: &str) -> Result<FunctionHead> {
    Rep::by_name(name)
        .ok_or_else(|| Error::InvalidArgument(format!("no HyperRep_{name}")))?
        .head()
}

/// A formula: `func(z) = C*B` with `z*d/dz B = M*B`; `None` for the
/// formulas in terms of functions bela lacks.
#[derive(Clone)]
pub struct Formula {
    pub func: HyperFn,
    pub symbols: Vec<Expr>,
    pub bcm: Option<(Vec<Expr>, Vec<Expr>, Mat)>,
}

/// The parameters of the formula collection.
pub struct Coll {
    pub a: Expr,
    pub b: Expr,
    pub z: Expr,
    pub formulas: Vec<Formula>,
}

/// `itertools.product(*lists)`.
pub(super) fn product(lists: &[&Vec<Expr>]) -> Vec<Vec<Expr>> {
    let mut out: Vec<Vec<Expr>> = vec![vec![]];
    for l in lists {
        let mut next = Vec::new();
        for prefix in &out {
            for v in l.iter() {
                let mut p = prefix.clone();
                p.push(v.clone());
                next.push(p);
            }
        }
        out = next;
    }
    out
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandContext {
    /// The parameters of `hyper(ap, bq, z)`: those common to both removed,
    /// the rest in `ordered` order.
    fn hyper_params(&self, ap: &[Expr], bq: &[Expr]) -> (Vec<Expr>, Vec<Expr>);
    /// `HyperFn(ap, bq)`: the parameters expanded.
    fn hx_fn(&self, ap: Vec<Expr>, bq: Vec<Expr>) -> HyperFn;
    /// `G_Function(an, ap, bm, bq)`: the parameters expanded.
    fn hx_gfn(&self, an: Vec<Expr>, ap: Vec<Expr>, bm: Vec<Expr>, bq: Vec<Expr>) -> GFn;
    /// `_mod1(x)`.
    fn hx_mod1(&self, x: &Expr) -> Expr;
    /// `Hyper_Function.gamma`: the number of negative integer upper
    /// parameters.
    fn hx_gamma(&self, f: &HyperFn) -> usize;
    /// `Hyper_Function.build_invariants`.
    fn hx_invariants(&self, f: &HyperFn) -> Inv;
    /// `origin.difficulty(target)`, or `None` for -1.
    fn hx_difficulty(&self, origin: &HyperFn, target: &HyperFn) -> Result<Option<Expr>>;
    /// Parameter distance after the caller has checked gamma. Keeping the
    /// check separate lets a host preserve an explicitly supplied gamma field.
    fn hx_parameter_difficulty(&self, origin: &HyperFn, target: &HyperFn) -> Result<Option<Expr>>;
    /// `Hyper_Function._is_suitable_origin`.
    fn hx_suitable(&self, f: &HyperFn) -> bool;
    /// `hyperexpand(hyper(ap, bq, z))` as the summation and integration
    /// code uses it: not supported (an error) when the answer would still
    /// have hypergeometric functions. Under `nonrep_guard` the HyperRep
    /// functions are rewritten 'nonrep' after `powdenest`, as
    /// `_meijergexpand` does with its series.
    fn hyperexpand_hyper_run(&self, ap: &[Expr], bq: &[Expr], z: &Expr) -> Result<Expr>;
    /// `hyperexpand(hyper(ap, bq, z), rewrite=...)`: SymPy's answer, which
    /// may be in terms of simpler hypergeometric functions.
    fn hyperexpand_hyper_full_run(
        &self,
        ap: &[Expr],
        bq: &[Expr],
        z: &Expr,
        rewrite: Rewrite,
    ) -> Result<Expr>;
    /// `hyperexpand_special(ap, bq, z)` for a 2F1, or `None`.
    fn hx_special_value(&self, ap: &[Expr], bq: &[Expr], z: &Expr) -> Result<Option<Expr>>;
}

impl HyperexpandContext for crate::Context {
    fn hyper_params(&self, ap: &[Expr], bq: &[Expr]) -> (Vec<Expr>, Vec<Expr>) {
        let count = |v: &[Expr]| -> Vec<(Expr, usize)> {
            let mut c: Vec<(Expr, usize)> = Vec::new();
            for x in v {
                match c.iter_mut().find(|(k, _)| k == x) {
                    Some(e) => e.1 += 1,
                    None => c.push((x.clone(), 1)),
                }
            }
            c
        };
        let (mut ca, mut cb) = (count(ap), count(bq));
        for (k, n) in ca.iter_mut() {
            if let Some(m) = cb.iter_mut().find(|(kk, _)| kk == k) {
                let common = (*n).min(m.1);
                *n -= common;
                m.1 -= common;
            }
        }
        let expand = |c: Vec<(Expr, usize)>| -> Vec<Expr> {
            let mut keys: Vec<Expr> = c
                .iter()
                .filter(|(_, n)| *n > 0)
                .map(|(k, _)| k.clone())
                .collect();
            crate::order::ordered(&mut keys);
            let mut out = Vec::new();
            for k in keys {
                let n = c.iter().find(|(kk, _)| *kk == k).expect("present").1;
                out.extend(std::iter::repeat_n(k, n));
            }
            out
        };
        (expand(ca), expand(cb))
    }
    fn hx_fn(&self, ap: Vec<Expr>, bq: Vec<Expr>) -> HyperFn {
        HyperFn {
            ap: ap.iter().map(|a| self.expand_(a)).collect(),
            bq: bq.iter().map(|b| self.expand_(b)).collect(),
        }
    }
    fn hx_gfn(&self, an: Vec<Expr>, ap: Vec<Expr>, bm: Vec<Expr>, bq: Vec<Expr>) -> GFn {
        let ex = |v: Vec<Expr>| v.iter().map(|a| self.expand_(a)).collect();
        GFn {
            an: ex(an),
            ap: ex(ap),
            bm: ex(bm),
            bq: ex(bq),
        }
    }
    fn hx_mod1(&self, x: &Expr) -> Expr {
        // Exact integer residues need no Mod node or expression interning.
        if matches!(x.node(), Node::Number(crate::Number::Integer(_))) {
            return self.zero();
        }
        let one = self.one();
        if x.as_number().is_some() {
            return self.func_(Func::Mod, vec![x.clone(), one]);
        }
        let (c, rest) = self.as_coeff_add(x);
        let m = self.func_(Func::Mod, vec![c.expr(self), one]);
        self.add_(vec![m, rest])
    }
    fn hx_gamma(&self, f: &HyperFn) -> usize {
        f.ap.iter()
            .filter(|x| facts(x).integer() == Some(true) && facts(x).negative() == Some(true))
            .count()
    }
    fn hx_invariants(&self, f: &HyperFn) -> Inv {
        let tr = |bucket: Vec<(Expr, Vec<Expr>)>| -> Vec<(Expr, usize)> {
            let mut bucket = bucket;
            if !bucket
                .iter()
                .any(|(m, _)| matches!(m.node(), Node::Func(Func::Mod, _)))
            {
                let mut keys = SortKeys;
                bucket.sort_by_cached_key(|(m, _)| keys.key(m));
            }
            bucket
                .into_iter()
                .filter(|(_, v)| !v.is_empty())
                .map(|(m, v)| (m, v.len()))
                .collect()
        };
        (
            self.hx_gamma(f),
            tr(self.hx_sift(&f.ap)),
            tr(self.hx_sift(&f.bq)),
        )
    }
    fn hx_difficulty(&self, origin: &HyperFn, target: &HyperFn) -> Result<Option<Expr>> {
        if self.hx_gamma(origin) != self.hx_gamma(target) {
            return Ok(None);
        }
        self.hx_parameter_difficulty(origin, target)
    }
    fn hx_parameter_difficulty(&self, origin: &HyperFn, target: &HyperFn) -> Result<Option<Expr>> {
        let pairs = [
            (self.hx_sift(&target.ap), self.hx_sift(&origin.ap)),
            (self.hx_sift(&target.bq), self.hx_sift(&origin.bq)),
        ];
        let mut diff = self.zero();
        for (bucket, obucket) in &pairs {
            for m in Self::hx_key_union(bucket, obucket) {
                let l1 = Self::hx_bucket(bucket, &m);
                let l2 = Self::hx_bucket(obucket, &m);
                if l1.is_empty() || l2.is_empty() || l1.len() != l2.len() {
                    return Ok(None);
                }
                let (mut l1, mut l2) = (l1, l2);
                self.hx_sort_values(&mut l1)?;
                self.hx_sort_values(&mut l2)?;
                for (i, j) in l1.iter().zip(&l2) {
                    let d = self.func_(Func::Abs, vec![self.sub_(i, j)]);
                    diff = self.add_(vec![diff, d]);
                }
            }
        }
        Ok(Some(diff))
    }
    fn hx_suitable(&self, f: &HyperFn) -> bool {
        for a in &f.ap {
            for b in &f.bq {
                let d = self.sub_(a, b);
                if facts(&d).integer() == Some(true) && facts(&d).negative() == Some(false) {
                    return false;
                }
            }
        }
        if f.ap.iter().any(Expr::is_zero) {
            return false;
        }
        !f.bq
            .iter()
            .any(|b| facts(b).integer() == Some(true) && facts(b).nonpositive() == Some(true))
    }
    fn hyperexpand_hyper_run(&self, ap: &[Expr], bq: &[Expr], z: &Expr) -> Result<Expr> {
        let func = self.hx_fn(ap.to_vec(), bq.to_vec());
        let (z, back) = &closed_powers(z)?;
        let z0 = self.dummy(Some("z0"), &[], None)?;
        let nonrep = crate::ext::hyperexpand::nonrep();
        let rewrite = if nonrep {
            Rewrite::Off
        } else {
            Rewrite::Default
        };
        let r = self.hx_expand(&func, z, &[], &z0, &self.one(), &self.zero(), rewrite)?;
        let r = check_confluent_chart(ap, bq, z, r)?;
        if expand::has_hyper(&r) {
            return Err(unsupported("hyperexpand without a formula (hyper)"));
        }
        let r = if nonrep {
            self.hx_rewrite_rep(&r, true)?
        } else {
            r
        };
        Ok(if back.is_empty() {
            r
        } else {
            self.xreplace_one(&r, back)
        })
    }
    fn hyperexpand_hyper_full_run(
        &self,
        ap: &[Expr],
        bq: &[Expr],
        z: &Expr,
        rewrite: Rewrite,
    ) -> Result<Expr> {
        let func = self.hx_fn(ap.to_vec(), bq.to_vec());
        let (z, back) = &closed_powers(z)?;
        let z0 = self.dummy(Some("z0"), &[], None)?;
        let expanded = self.hx_expand(&func, z, &[], &z0, &self.one(), &self.zero(), rewrite)?;
        let expanded = check_confluent_chart(ap, bq, z, expanded)?;
        Ok(if back.is_empty() {
            expanded
        } else {
            self.xreplace_one(&expanded, back)
        })
    }
    fn hx_special_value(&self, ap: &[Expr], bq: &[Expr], z: &Expr) -> Result<Option<Expr>> {
        if z.is_zero() {
            return Ok(Some(self.one()));
        }
        if ap.len() != 2 || bq.len() != 1 {
            return Ok(None);
        }
        let (a, b, c) = (&ap[0], &ap[1], &bq[0]);
        let g = |e: &Expr| self.func_(Func::Gamma, vec![e.clone()]);
        let one = self.one();
        let opts = crate::settings::SimplifyOpts::default();
        if z.is_one() {
            // Gauss
            let cab = self.sub_(&self.sub_(c, a), b);
            let r = self.mul_(vec![g(&cab), g(c)]);
            let r = self.div_(&r, &g(&self.sub_(c, a)));
            return Ok(Some(self.div_(&r, &g(&self.sub_(c, b)))));
        }
        if *z != self.int(-1) {
            return Ok(None);
        }
        let (mut a, mut b) = (a.clone(), b.clone());
        if self
            .simplify(&self.add_(vec![self.sub_(&b, &a), c.clone()]), opts)?
            .is_one()
        {
            std::mem::swap(&mut a, &mut b);
        }
        if self
            .simplify(&self.add_(vec![self.sub_(&a, &b), c.clone()]), opts)?
            .is_one()
        {
            // Kummer
            let half_b = self.div_(&b, &self.int(2));
            if facts(&b).integer() == Some(true) && facts(&b).negative() == Some(true) {
                let cs = self.func_(
                    Func::Cos,
                    vec![self.mul_(vec![self.special(Special::Pi), half_b.clone()])],
                );
                let r = self.mul_(vec![
                    self.int(2),
                    cs,
                    g(&self.neg_(&b)),
                    g(&self.add_(vec![self.sub_(&b, &a), one.clone()])),
                ]);
                let r = self.div_(&r, &g(&self.neg_(&half_b)));
                let d = self.add_(vec![self.sub_(&half_b, &a), one.clone()]);
                return Ok(Some(self.div_(&r, &g(&d))));
            }
            let r = self.mul_(vec![
                g(&self.add_(vec![half_b.clone(), one.clone()])),
                g(&self.add_(vec![self.sub_(&b, &a), one.clone()])),
            ]);
            let r = self.div_(&r, &g(&self.add_(vec![b.clone(), one.clone()])));
            let d = self.add_(vec![self.sub_(&half_b, &a), one.clone()]);
            return Ok(Some(self.div_(&r, &g(&d))));
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HyperexpandContextInternal {
    fn hx_bool(&self, e: Result<Expr>) -> Result<Option<bool>>;
    /// `a < b` (or another relation) as Python's `bool()` of it: an
    /// undecided comparison raises `TypeError`.
    fn hx_rel(&self, k: crate::expr::Compound, a: &Expr, b: &Expr) -> Result<bool>;
    fn hx_lt(&self, a: &Expr, b: &Expr) -> Result<bool>;
    fn hx_le(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `sorted(xs)` of SymPy numbers (Python's `<`).
    fn hx_sort_values(&self, xs: &mut [Expr]) -> Result<()>;
    fn hx_sort_default(xs: &mut [Expr]);
    /// `sift(params, _mod1)`, keeping the order of first appearance.
    fn hx_sift(&self, params: &[Expr]) -> Vec<(Expr, Vec<Expr>)>;
    fn hx_sift_by(&self, params: &[Expr], key: impl Fn(&Expr) -> Expr) -> Vec<(Expr, Vec<Expr>)>;
    fn hx_bucket(b: &[(Expr, Vec<Expr>)], k: &Expr) -> Vec<Expr>;
    /// The keys of two siftings, as `set(keys1 + keys2)` (in sort-key
    /// order).
    fn hx_key_union(a: &[(Expr, Vec<Expr>)], b: &[(Expr, Vec<Expr>)]) -> Vec<Expr>;
}

impl HyperexpandContextInternal for crate::Context {
    fn hx_bool(&self, e: Result<Expr>) -> Result<Option<bool>> {
        let e = e?;
        Ok(match e.node() {
            Node::Special(Special::True) => Some(true),
            Node::Special(Special::False) => Some(false),
            _ => None,
        })
    }
    fn hx_rel(&self, k: crate::expr::Compound, a: &Expr, b: &Expr) -> Result<bool> {
        match self.hx_bool(self.relational(k, a, b))? {
            Some(v) => Ok(v),
            None => Err(Error::Type(
                "cannot determine truth value of Relational".into(),
            )),
        }
    }
    fn hx_lt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.hx_rel(crate::expr::Compound::StrictLessThan, a, b)
    }
    fn hx_le(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.hx_rel(crate::expr::Compound::LessThan, a, b)
    }
    fn hx_sort_values(&self, xs: &mut [Expr]) -> Result<()> {
        let mut err = None;
        xs.sort_by(|a, b| {
            if a == b {
                return Ordering::Equal;
            }
            match self.hx_lt(a, b) {
                Ok(true) => Ordering::Less,
                Ok(false) => match self.hx_lt(b, a) {
                    Ok(true) => Ordering::Greater,
                    Ok(false) => Ordering::Equal,
                    Err(e) => {
                        err.get_or_insert(e);
                        Ordering::Equal
                    }
                },
                Err(e) => {
                    err.get_or_insert(e);
                    Ordering::Equal
                }
            }
        });
        match err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
    fn hx_sort_default(xs: &mut [Expr]) {
        let mut keys = SortKeys;
        xs.sort_by_cached_key(|x| keys.key(x));
    }
    fn hx_sift(&self, params: &[Expr]) -> Vec<(Expr, Vec<Expr>)> {
        self.hx_sift_by(params, |x| self.hx_mod1(x))
    }
    fn hx_sift_by(&self, params: &[Expr], key: impl Fn(&Expr) -> Expr) -> Vec<(Expr, Vec<Expr>)> {
        let mut out: Vec<(Expr, Vec<Expr>)> = Vec::new();
        for p in params {
            let k = key(p);
            match out.iter_mut().find(|(m, _)| *m == k) {
                Some(b) => b.1.push(p.clone()),
                None => out.push((k, vec![p.clone()])),
            }
        }
        out
    }
    fn hx_bucket(b: &[(Expr, Vec<Expr>)], k: &Expr) -> Vec<Expr> {
        b.iter()
            .find(|(m, _)| m == k)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }
    fn hx_key_union(a: &[(Expr, Vec<Expr>)], b: &[(Expr, Vec<Expr>)]) -> Vec<Expr> {
        let mut keys: Vec<Expr> = Vec::new();
        for (k, _) in a.iter().chain(b) {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
        Self::hx_sort_default(&mut keys);
        keys
    }
}
