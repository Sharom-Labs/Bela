//! `fu` and its transformation rules `TR0`-`TR22`, `TR2i`, `TR10i`,
//! `TR12i`, `TR111`, `TRmorrie`, `TRpower`, `L`, `hyper_as_trig` and the
//! `RL1`/`RL2`/`CTR*` strategy chains.
//!
//! Ported from SymPy 1.14 (`sympy/simplify/fu.py`, with `greedy`,
//! `minimize` and `chain` from `sympy/strategies` and the parts of
//! `Factors` from `sympy/core/exprtools.py` that `trig_split` and
//! `as_f_sign_1` use), Copyright (c) SymPy Development Team, BSD-3-Clause.
//! Each function names its SymPy original.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::assume::facts;
use crate::build::num::Coeff;
use crate::error::Error;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::{Integer, Number};
use crate::order::{node_count, ordered, sympy_args};
use crate::per_node::PerNode;
use crate::traverse::post_order;

pub mod angle_rules;
pub mod factorization;
pub mod power_rules;
pub mod product_rules;
pub mod reciprocal_rules;
pub(crate) mod rule_memo;
pub mod sum_rules;
pub mod tangent_rules;
pub mod trig_matching;

pub(crate) fn unsupported(m: &str) -> Error {
    Error::Unsupported(format!("fu: {m}"))
}

/// A subclass of `TrigonometricFunction` (bela has no `sinc`).
pub(crate) fn is_trig_fn(f: Func) -> bool {
    use Func::*;
    matches!(f, Sin | Cos | Tan | Cot | Sec | Csc)
}

/// A subclass of `HyperbolicFunction`.
pub(crate) fn is_hyp_fn(f: Func) -> bool {
    use Func::*;
    matches!(f, Sinh | Cosh | Tanh | Coth | Sech | Csch)
}

pub(crate) fn func_of(e: &Expr) -> Option<Func> {
    match e.node() {
        Node::Func(f, _) => Some(*f),
        _ => None,
    }
}

fn is_f(e: &Expr, f: Func) -> bool {
    func_of(e) == Some(f)
}

fn is_sc(e: &Expr) -> bool {
    matches!(func_of(e), Some(Func::Sin | Func::Cos))
}

pub(crate) fn is_trig(e: &Expr) -> bool {
    func_of(e).is_some_and(is_trig_fn)
}

pub(crate) fn is_hyp(e: &Expr) -> bool {
    func_of(e).is_some_and(is_hyp_fn)
}

/// `e.has(*classes)` for a predicate on nodes.
pub(crate) fn has_where(e: &Expr, pred: impl Fn(&Expr) -> bool) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(pred)
}

pub(crate) fn has_funcs(e: &Expr, fs: &[Func]) -> bool {
    has_where(e, |n| func_of(n).is_some_and(|f| fs.contains(&f)))
}

pub(crate) fn has_trig(e: &Expr) -> bool {
    has_where(e, is_trig)
}

pub(crate) fn has_hyp(e: &Expr) -> bool {
    has_where(e, is_hyp)
}

pub(crate) fn is_atom(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Number(_) | Node::Symbol(_) | Node::Special(_)
    )
}

fn is_add(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_))
}

fn is_mul(e: &Expr) -> bool {
    matches!(e.node(), Node::Mul(_))
}

fn is_pow(e: &Expr) -> bool {
    matches!(e.node(), Node::Pow(_))
}

fn arg0(e: &Expr) -> Expr {
    e.args()[0].clone()
}

/// `isinstance(e, Number)`.
fn is_number_class(e: &Expr) -> bool {
    Coeff::of(e).is_some_and(|c| c.is_number_class())
}

fn is_integer_number(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(_)))
}

fn is_rational_number(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

/// `L(rv)`: the number of trigonometric functions, counting repeats.
pub(crate) fn trig_count(e: &Expr) -> i64 {
    let n = crate::per_node::count_occurrences(e, &is_trig);
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// An insertion-ordered dictionary keyed by expressions.
#[derive(Clone, Debug)]
pub(crate) struct Dict<V: Clone>(pub Vec<(Expr, V)>);

impl<V: Clone> Default for Dict<V> {
    fn default() -> Self {
        Dict(Vec::new())
    }
}

impl<V: Clone> Dict<V> {
    pub fn get(&self, k: &Expr) -> Option<&V> {
        self.0.iter().find(|(a, _)| a == k).map(|(_, v)| v)
    }

    pub fn contains(&self, k: &Expr) -> bool {
        self.0.iter().any(|(a, _)| a == k)
    }

    pub fn set(&mut self, k: Expr, v: V) {
        match self.0.iter_mut().find(|(a, _)| *a == k) {
            Some(slot) => slot.1 = v,
            None => self.0.push((k, v)),
        }
    }

    pub fn pop(&mut self, k: &Expr) -> Option<V> {
        let i = self.0.iter().position(|(a, _)| a == k)?;
        Some(self.0.remove(i).1)
    }

    pub fn keys(&self) -> Vec<Expr> {
        self.0.iter().map(|(k, _)| k.clone()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// `Factors`: base -> exponent.
type Fac = Dict<Expr>;

/// A leaf rule of a strategy tree.
pub(crate) type Rule<'a> = Box<dyn Fn(&Expr) -> Result<Expr> + 'a>;

/// `key2` of `process_common_addends`.
type Key2<'a> = &'a dyn Fn(&Expr) -> Vec<Expr>;

/// A strategy tree for `greedy`: a leaf rule, a chain (a tuple) or a
/// choice (a list).
pub(crate) enum Strat<'a> {
    Leaf(Rule<'a>),
    Chain(Vec<Strat<'a>>),
    Min(Vec<Strat<'a>>),
}

#[cfg_attr(feature = "fu-profile", track_caller)]
pub(crate) fn leaf<'a>(f: impl Fn(&Expr) -> Result<Expr> + 'a) -> Strat<'a> {
    #[cfg(feature = "fu-profile")]
    {
        let location = std::panic::Location::caller();
        return Strat::Leaf(Box::new(move |e| {
            crate::fu_profile::run(location.file(), location.line(), e, || f(e))
        }));
    }
    #[cfg(not(feature = "fu-profile"))]
    Strat::Leaf(Box::new(f))
}

pub(crate) fn ident<'a>() -> Strat<'a> {
    leaf(|x| Ok(x.clone()))
}

fn key_lt(a: &[f64], b: &[f64]) -> bool {
    for (x, y) in a.iter().zip(b) {
        if x < y {
            return true;
        }
        if x > y {
            return false;
        }
    }
    a.len() < b.len()
}

/// `greedy(tree, objective)(e)`.
pub(crate) fn greedy(s: &Strat<'_>, e: &Expr, obj: &dyn Fn(&Expr) -> Vec<f64>) -> Result<Expr> {
    crate::recursion::go_on()?;
    match s {
        Strat::Leaf(f) => f(e),
        Strat::Chain(v) => {
            let mut x = e.clone();
            for r in v {
                x = greedy(r, &x, obj)?;
            }
            Ok(x)
        }
        Strat::Min(v) => {
            let mut best: Option<(Vec<f64>, Expr)> = None;
            for r in v {
                let x = greedy(r, e, obj)?;
                let k = obj(&x);
                if best.as_ref().is_none_or(|(bk, _)| key_lt(&k, bk)) {
                    best = Some((k, x));
                }
            }
            Ok(best.map_or_else(|| e.clone(), |(_, x)| x))
        }
    }
}

/// A `measure` for [`Context::fu_with`]: the key of an expression and
/// Python's `<` on keys.
pub struct FuMeasure<'a, K> {
    pub key: &'a dyn Fn(&Expr) -> Result<K>,
    pub lt: &'a dyn Fn(&K, &K) -> Result<bool>,
}

/// `min(xs, key=m)`: the first of the least (each key computed once, in
/// order; a later item wins only when its key is `<` the best's).
fn min_with<K>(xs: Vec<Expr>, m: &FuMeasure<'_, K>) -> Result<Expr> {
    let mut best: Option<(K, Expr)> = None;
    for x in xs {
        let k = (m.key)(&x)?;
        let better = match &best {
            None => true,
            Some((bk, _)) => (m.lt)(&k, bk)?,
        };
        if better {
            best = Some((k, x));
        }
    }
    Ok(best.expect("a candidate").1)
}

/// `greedy(tree, objective)(e)` with a [`FuMeasure`]: a choice applies
/// every branch, then takes `min` of the results (SymPy's `minimize`).
fn greedy_with<K>(s: &Strat<'_>, e: &Expr, m: &FuMeasure<'_, K>) -> Result<Expr> {
    crate::recursion::go_on()?;
    match s {
        Strat::Leaf(f) => f(e),
        Strat::Chain(v) => {
            let mut x = e.clone();
            for r in v {
                x = greedy_with(r, &x, m)?;
            }
            Ok(x)
        }
        Strat::Min(v) => {
            if v.is_empty() {
                return Ok(e.clone());
            }
            let xs = v
                .iter()
                .map(|r| greedy_with(r, e, m))
                .collect::<Result<Vec<_>>>()?;
            min_with(xs, m)
        }
    }
}

/// A rule of `fu`'s strategy trees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum R {
    Tr0,
    Tr3,
    Tr4,
    Tr5,
    Tr6,
    Tr7,
    Tr8,
    Tr9,
    Tr10,
    Tr10i,
    Tr11,
    Tr12,
    Tr13,
    Morrie,
}

#[cfg(test)]
#[path = "fu/osborne_tests.rs"]
mod osborne_tests;
#[path = "fu/trig_split_filter.rs"]
pub mod trig_split_filter;

/// What `hyper_as_trig`'s returned function closes over.
pub(crate) struct HyperBack {
    d: Expr,
    back: ExprMap<Expr>,
}

/// `_nodes(e)`.
pub(crate) fn nodes(e: &Expr) -> f64 {
    node_count(e)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FuContext {
    /// `fu(rv)` with the default measure `(L(x), x.count_ops())`.
    fn fu(&self, rv: &Expr) -> Result<Expr>;
    /// `fu(rv, measure)` with any `measure`: its keys and `<` on them (a
    /// host callable's results compared by the host).
    fn fu_with<K>(&self, rv: &Expr, m: &FuMeasure<'_, K>) -> Result<Expr>;
    /// `TR*` by name, for the Python layer.
    fn fu_rule(&self, name: &str, e: &Expr, max: i64, pow: bool) -> Result<Expr>;
    /// `TR8`, `TR10`, `TR12` and `TR14` with SymPy's `first` flag (the
    /// other rules as [`Context::fu_rule`] with its defaults).
    fn fu_rule_first(&self, name: &str, e: &Expr, first: bool) -> Result<Expr>;
    /// `hyper_as_trig(rv)` for the Python layer: the masked expression,
    /// the dummy and the `(dummy, trig)` replacements to undo.
    #[allow(clippy::type_complexity)]
    fn hyper_as_trig_pub(&self, rv: &Expr) -> Result<(Expr, Expr, Vec<(Expr, Expr)>)>;
    /// The function `hyper_as_trig` returns, for the Python layer.
    fn hyper_as_trig_back_pub(&self, x: &Expr, d: &Expr, back: &[(Expr, Expr)]) -> Result<Expr>;
    /// `trig_split(a, b, two)` for the Python layer.
    #[allow(clippy::type_complexity)]
    fn trig_split_pub(
        &self,
        a: &Expr,
        b: &Expr,
        two: bool,
    ) -> Result<Option<(Expr, i64, i64, Expr, Expr, bool)>>;
    /// `as_f_sign_1(e)` for the Python layer.
    fn as_f_sign_1_pub(&self, e: &Expr) -> Result<Option<(Expr, Expr, Expr)>>;
    /// `_osborne(e, d)` or (with `inverse`) `_osbornei(e, d)`.
    fn osborne_pub(&self, e: &Expr, d: &Expr, inverse: bool) -> Result<Expr>;
    /// `TR11(rv, base)` for the Python layer.
    fn fu_tr11_base(&self, e: &Expr, base: &Expr) -> Result<Expr>;
}

impl FuContext for crate::Context {
    fn fu(&self, rv: &Expr) -> Result<Expr> {
        self.check(rv)?;
        self.fu_(rv)
    }
    fn fu_with<K>(&self, rv: &Expr, m: &FuMeasure<'_, K>) -> Result<Expr> {
        self.check(rv)?;
        use R::*;
        if !Self::is_expr_node(rv) {
            let args = sympy_args(rv);
            let new = args
                .iter()
                .map(|a| self.fu_with(a, m))
                .collect::<Result<Vec<_>>>()?;
            return self.rebuild(rv.node(), new);
        }
        let was = rv.clone();
        let mut rv = self.tr1(rv)?;
        if has_funcs(&rv, &[Func::Tan, Func::Cot]) {
            let rl1 = self.chain(&[Tr4, Tr3, Tr4, Tr12, Tr4, Tr13, Tr4, Tr0]);
            let rv1 = greedy_with(&rl1, &rv, m)?;
            let (k1, k) = ((m.key)(&rv1)?, (m.key)(&rv)?);
            if (m.lt)(&k1, &k)? {
                rv = rv1;
            }
            if has_funcs(&rv, &[Func::Tan, Func::Cot]) {
                rv = self.tr2(&rv)?;
            }
        }
        if has_funcs(&rv, &[Func::Sin, Func::Cos]) {
            let ctr1 = || {
                Strat::Min(vec![
                    self.chain(&[Tr5, Tr0]),
                    self.chain(&[Tr6, Tr0]),
                    ident(),
                ])
            };
            let ctr2 = Strat::Chain(vec![
                self.r(Tr11),
                Strat::Min(vec![
                    self.chain(&[Tr5, Tr0]),
                    self.chain(&[Tr6, Tr0]),
                    self.r(Tr0),
                ]),
            ]);
            let ctr3 = Strat::Min(vec![
                self.chain(&[Morrie, Tr8, Tr0]),
                self.chain(&[Morrie, Tr8, Tr10i, Tr0]),
                ident(),
            ]);
            let ctr4 = Strat::Min(vec![self.chain(&[Tr4, Tr10i]), ident()]);
            let rl2 = Strat::Min(vec![
                self.chain(&[Tr4, Tr3, Tr10, Tr4, Tr3, Tr11]),
                self.chain(&[Tr5, Tr7, Tr11, Tr4]),
                Strat::Chain(vec![
                    ctr3,
                    ctr1(),
                    self.r(Tr9),
                    ctr2,
                    self.r(Tr4),
                    self.r(Tr9),
                    self.r(Tr9),
                    ctr4,
                ]),
                ident(),
            ]);
            let rv1 = greedy_with(&rl2, &rv, m)?;
            let rv2 = self.tr8(&self.trmorrie(&rv1)?, true)?;
            rv = min_with(vec![was, rv, rv1, rv2], m)?;
        }
        let t = self.tr2i(&rv, false)?;
        min_with(vec![t, rv], m)
    }
    fn fu_rule(&self, name: &str, e: &Expr, max: i64, pow: bool) -> Result<Expr> {
        self.check(e)?;
        match name {
            "TR0" => self.tr0(e),
            "TR1" => self.tr1(e),
            "TR2" => self.tr2(e),
            "TR2i" => self.tr2i(e, pow),
            "TR3" => self.tr3(e),
            "TR4" => self.tr4(e),
            "TR5" => self.tr5(e, max, pow),
            "TR6" => self.tr6(e, max, pow),
            "TR7" => self.tr7(e),
            "TR8" => self.tr8(e, true),
            "TR9" => self.tr9(e),
            "TR10" => self.tr10(e, true),
            "TR10i" => self.tr10i(e),
            "TR11" => self.tr11(e, None),
            "_TR11" => self.tr11_(e),
            "TR12" => self.tr12(e, true),
            "TR12i" => self.tr12i(e),
            "TR13" => self.tr13(e),
            "TR14" => self.tr14(e, true),
            "TR15" => self.tr15(e, max, pow),
            "TR16" => self.tr16(e, max, pow),
            "TR111" => self.tr111(e),
            "TR22" => self.tr22(e, max, pow),
            "TRmorrie" => self.trmorrie(e),
            "TRpower" => self.trpower(e),
            "sincos_to_sum" => self.sincos_to_sum(e),
            "L" => Ok(self.int(trig_count(e))),
            _ => Err(unsupported(&format!("unknown rule {name}"))),
        }
    }
    fn fu_rule_first(&self, name: &str, e: &Expr, first: bool) -> Result<Expr> {
        self.check(e)?;
        match name {
            "TR8" => self.tr8(e, first),
            "TR10" => self.tr10(e, first),
            "TR12" => self.tr12(e, first),
            "TR14" => self.tr14(e, first),
            _ => self.fu_rule(name, e, 4, false),
        }
    }
    #[allow(clippy::type_complexity)]
    fn hyper_as_trig_pub(&self, rv: &Expr) -> Result<(Expr, Expr, Vec<(Expr, Expr)>)> {
        self.check(rv)?;
        let (e, h) = self.hyper_as_trig(rv)?;
        Ok((e, h.d, h.back.into_iter().collect()))
    }
    fn hyper_as_trig_back_pub(&self, x: &Expr, d: &Expr, back: &[(Expr, Expr)]) -> Result<Expr> {
        self.check(x)?;
        let h = HyperBack {
            d: d.clone(),
            back: back.iter().cloned().collect(),
        };
        self.hyper_as_trig_back(x, &h)
    }
    #[allow(clippy::type_complexity)]
    fn trig_split_pub(
        &self,
        a: &Expr,
        b: &Expr,
        two: bool,
    ) -> Result<Option<(Expr, i64, i64, Expr, Expr, bool)>> {
        self.check(a)?;
        self.check(b)?;
        self.trig_split(a, b, two)
    }
    fn as_f_sign_1_pub(&self, e: &Expr) -> Result<Option<(Expr, Expr, Expr)>> {
        self.check(e)?;
        self.as_f_sign_1(e)
    }
    fn osborne_pub(&self, e: &Expr, d: &Expr, inverse: bool) -> Result<Expr> {
        self.check(e)?;
        if inverse {
            self.osbornei(e, d)
        } else {
            self.osborne(e, d)
        }
    }
    fn fu_tr11_base(&self, e: &Expr, base: &Expr) -> Result<Expr> {
        self.check(e)?;
        self.tr11(e, Some(base))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FuContextInternal {
    fn fm(&self, a: &Expr, b: &Expr) -> Expr;
    fn fa(&self, a: &Expr, b: &Expr) -> Expr;
    fn ff(&self, f: Func, a: &Expr) -> Expr;
    /// `f(a, evaluate=False)`.
    fn ff_raw(&self, f: Func, a: &Expr) -> Expr;
    fn fi(&self, v: i64) -> Expr;
    /// `bottom_up(rv, F)` with a fallible `F`.
    fn bu(&self, rv: &Expr, f: &mut dyn FnMut(&Expr) -> Result<Expr>) -> Result<Expr>;
    /// [`Self::bu`] with the nodes done so far.
    fn bu_in(
        &self,
        rv: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Expr>,
        known: &mut PerNode<Expr>,
    ) -> Result<Expr>;
    /// [`Self::bu`] for an `F` whose value depends only on the node it is
    /// given: a subexpression that occurs several times is walked once
    /// (SymPy's tree walk visits it at every occurrence, with the same
    /// result each time).
    fn bu_pure(&self, rv: &Expr, f: &mut dyn FnMut(&Expr) -> Result<Expr>) -> Result<Expr>;
    fn bu_memo(
        &self,
        rv: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Expr>,
        memo: &mut crate::hash::ExprMap<Expr>,
    ) -> Result<Expr>;
    /// `rv.normal()`.
    fn fu_normal(&self, e: &Expr) -> Expr;
    fn fu_factor(&self, e: &Expr) -> Result<Expr>;
    /// `gcd_terms(e)`.
    fn fu_gcd_terms(&self, e: &Expr) -> Expr;
    /// `e.replace(query, value)`, bottom-up.
    fn fu_replace(
        &self,
        e: &Expr,
        q: &dyn Fn(&Expr) -> bool,
        v: &dyn Fn(&Expr) -> Result<Expr>,
    ) -> Result<Expr>;
    /// `_osborne(e, d)`: hyperbolic to trigonometric functions.
    fn osborne(&self, e: &Expr, d: &Expr) -> Result<Expr>;
    /// `_osbornei(e, d)`: trigonometric to hyperbolic functions.
    fn osbornei(&self, e: &Expr, d: &Expr) -> Result<Expr>;
    /// `hyper_as_trig(rv)`: the expression with hyperbolic functions as
    /// trigonometric ones, and what `hyper_as_trig_back` needs to undo it.
    fn hyper_as_trig(&self, rv: &Expr) -> Result<(Expr, HyperBack)>;
    /// The function `hyper_as_trig` returns.
    fn hyper_as_trig_back(&self, x: &Expr, h: &HyperBack) -> Result<Expr>;
    fn rule(&self, r: R, x: &Expr) -> Result<Expr>;
    fn r<'a>(&'a self, r: R) -> Strat<'a>;
    fn chain<'a>(&'a self, rs: &[R]) -> Strat<'a>;
    fn fu_measure(&self, x: &Expr) -> Vec<f64>;
    fn fu_(&self, rv: &Expr) -> Result<Expr>;
}

impl FuContextInternal for crate::Context {
    fn fm(&self, a: &Expr, b: &Expr) -> Expr {
        self.mul_(vec![a.clone(), b.clone()])
    }
    fn fa(&self, a: &Expr, b: &Expr) -> Expr {
        self.add_(vec![a.clone(), b.clone()])
    }
    fn ff(&self, f: Func, a: &Expr) -> Expr {
        self.func_(f, vec![a.clone()])
    }
    fn ff_raw(&self, f: Func, a: &Expr) -> Expr {
        self.intern(Node::Func(f, vec![a.clone()].into()))
    }
    fn fi(&self, v: i64) -> Expr {
        self.int(v)
    }
    fn bu(&self, rv: &Expr, f: &mut dyn FnMut(&Expr) -> Result<Expr>) -> Result<Expr> {
        self.bu_in(rv, f, &mut PerNode::default())
    }
    fn bu_in(
        &self,
        rv: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Expr>,
        known: &mut PerNode<Expr>,
    ) -> Result<Expr> {
        let args = sympy_args(rv);
        if args.is_empty() {
            return Ok(rv.clone());
        }
        if let Some(done) = known.get(rv) {
            return Ok(done);
        }
        crate::recursion::go_on()?;
        let dummies = crate::expr::dummy_count();
        let mut new = Vec::with_capacity(args.len());
        for a in &args {
            new.push(self.bu_in(a, f, known)?);
        }
        let result = if new != args {
            f(&self.rebuild(rv.node(), new)?)?
        } else {
            f(rv)?
        };
        known.keep_pure(rv, &result, dummies);
        Ok(result)
    }
    fn bu_pure(&self, rv: &Expr, f: &mut dyn FnMut(&Expr) -> Result<Expr>) -> Result<Expr> {
        let mut memo = crate::hash::ExprMap::default();
        self.bu_memo(rv, f, &mut memo)
    }
    fn bu_memo(
        &self,
        rv: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Expr>,
        memo: &mut crate::hash::ExprMap<Expr>,
    ) -> Result<Expr> {
        let args = sympy_args(rv);
        if args.is_empty() {
            return Ok(rv.clone());
        }
        if !crate::pure::verifying()
            && let Some(r) = memo.get(rv)
        {
            crate::pure::hit();
            if rv.needs_host() && crate::pure::debug() {
                let fresh = crate::pure::verify(|| self.bu(rv, f))?;
                if *r != fresh {
                    return Err(crate::pure::mismatch());
                }
            }
            return Ok(r.clone());
        }
        // A result that numbered Dummies isn't kept: a hit would skip
        // numbering them. Nor is one over a user class's instances, whose
        // hooks may answer differently from call to call.
        let dummies = crate::expr::dummy_count();
        let keep = !rv.has_impure_opaque();
        let mut new = Vec::with_capacity(args.len());
        for a in &args {
            new.push(crate::recursion::nested(|| self.bu_memo(a, f, memo))??);
        }
        let new_rv = if new != args {
            self.rebuild(rv.node(), new)?
        } else {
            rv.clone()
        };
        let r = f(&new_rv)?;
        if keep && crate::expr::dummy_count() == dummies {
            memo.insert(rv.clone(), r.clone());
        }
        Ok(r)
    }
    fn fu_normal(&self, e: &Expr) -> Expr {
        let (n, d) = self.as_numer_denom(e);
        if d.is_one() {
            return n;
        }
        if d.as_number().is_some() {
            return self.unevaluated_mul(vec![n, self.div_(&self.one(), &d)]);
        }
        self.div_(&n, &d)
    }
    fn fu_factor(&self, e: &Expr) -> Result<Expr> {
        self.factor(e, &[])
    }
    fn fu_gcd_terms(&self, e: &Expr) -> Expr {
        self.gcd_terms_full(e, true, true)
    }
    fn fu_replace(
        &self,
        e: &Expr,
        q: &dyn Fn(&Expr) -> bool,
        v: &dyn Fn(&Expr) -> Result<Expr>,
    ) -> Result<Expr> {
        self.replace_bottom_up(e, &mut |x| if q(x) { v(x).map(Some) } else { Ok(None) })
    }
    fn osborne(&self, e: &Expr, d: &Expr) -> Result<Expr> {
        let i = self.imaginary_unit();
        self.bu(e, &mut |rv| {
            let Some(f) = func_of(rv).filter(|f| is_hyp_fn(*f)) else {
                return Ok(rv.clone());
            };
            let a = arg0(rv);
            let a = if is_add(&a) {
                self.add_unevaluated(sympy_args(&a).iter().map(|x| self.fm(x, d)).collect())?
            } else {
                self.fm(&a, d)
            };
            Ok(match f {
                Func::Sinh => self.fm(&i, &self.ff(Func::Sin, &a)),
                Func::Cosh => self.ff(Func::Cos, &a),
                Func::Tanh => self.fm(&i, &self.ff(Func::Tan, &a)),
                Func::Coth => self.div_(&self.ff(Func::Cot, &a), &i),
                Func::Sech => self.ff(Func::Sec, &a),
                _ => self.div_(&self.ff(Func::Csc, &a), &i),
            })
        })
    }
    fn osbornei(&self, e: &Expr, d: &Expr) -> Result<Expr> {
        let i = self.imaginary_unit();
        // Dispatch on the original function, before rebuilding it with the
        // restored children. Rebuilding first can turn cos(I*a) into cosh(a)
        // (or sin(I*a) into I*sinh(a)), hiding the rotation dummy from the
        // inverse rule. Composite automatic results make a type-only fix
        // insufficient, too.
        let args = sympy_args(e);
        if args.is_empty() {
            return Ok(e.clone());
        }
        let restored = args
            .iter()
            .map(|a| self.osbornei(a, d))
            .collect::<Result<Vec<_>>>()?;
        let Some(f) = func_of(e).filter(|f| is_trig_fn(*f) || is_hyp_fn(*f)) else {
            return if restored == args {
                Ok(e.clone())
            } else {
                self.rebuild(e.node(), restored)
            };
        };
        let arg = restored[0].clone();
        if is_hyp_fn(f) {
            // I*sin(d*a) represents sinh(a): the inverse rotation is d=-I.
            // Hyperbolic terms already created by forward evaluation or a Fu
            // rule must use that same rotation. +I happens to work for cosh
            // but reverses odd hyperbolic terms.
            let map = [(d.clone(), self.neg_(&i))].into_iter().collect();
            let arg = self.xreplace_one(&arg, &map);
            // Do not reevaluate an unchanged held hyperbolic function: this
            // branch restores markers, not unrelated canonical forms.
            return Ok(if arg == arg0(e) {
                e.clone()
            } else {
                self.ff(f, &arg)
            });
        }
        // as_independent(d, as_Add=True)
        let has_d = |t: &Expr| self.free_symbols(t).contains(d);
        let (konst, x) = if is_add(&arg) {
            let (dep, indep): (Vec<Expr>, Vec<Expr>) =
                sympy_args(&arg).into_iter().partition(|t| has_d(t));
            (self.add_(indep), self.unevaluated_add(dep))
        } else if has_d(&arg) {
            (self.zero(), arg.clone())
        } else {
            (arg.clone(), self.zero())
        };
        let mut map = ExprMap::default();
        map.insert(d.clone(), self.one());
        let x = self.xreplace_one(&x, &map);
        let a = self.fa(&x, &self.fm(&konst, &i));
        Ok(match f {
            Func::Sin => self.div_(&self.ff(Func::Sinh, &a), &i),
            Func::Cos => self.ff(Func::Cosh, &a),
            Func::Tan => self.div_(&self.ff(Func::Tanh, &a), &i),
            Func::Cot => self.fm(&self.ff(Func::Coth, &a), &i),
            Func::Sec => self.ff(Func::Sech, &a),
            _ => self.fm(&self.ff(Func::Csch, &a), &i),
        })
    }
    fn hyper_as_trig(&self, rv: &Expr) -> Result<(Expr, HyperBack)> {
        let mut trigs: Vec<Expr> = vec![];
        for n in post_order(std::slice::from_ref(rv)) {
            if is_trig(&n) && !trigs.contains(&n) {
                trigs.push(n);
            }
        }
        let mut map = ExprMap::default();
        let mut back = ExprMap::default();
        for t in trigs {
            let dm = self.dummy(None, &[], None)?;
            map.insert(t.clone(), dm.clone());
            back.insert(dm, t);
        }
        let masked = self.xreplace_one(rv, &map);
        let d = self.dummy(None, &[], None)?;
        Ok((self.osborne(&masked, &d)?, HyperBack { d, back }))
    }
    fn hyper_as_trig_back(&self, x: &Expr, h: &HyperBack) -> Result<Expr> {
        let e = self.osbornei(x, &h.d)?;
        let e = self.xreplace_one(&e, &h.back);
        let e = self.signsimp(&e, true);
        match self.collect(&e, &[self.imaginary_unit()], true, Some(false))? {
            Ok(r) => Ok(r),
            Err(_) => Err(unsupported("collect")),
        }
    }
    fn rule(&self, r: R, x: &Expr) -> Result<Expr> {
        match r {
            R::Tr0 => self.tr0(x),
            R::Tr3 => self.tr3(x),
            R::Tr4 => self.tr4(x),
            R::Tr5 => self.tr5(x, 4, false),
            R::Tr6 => self.tr6(x, 4, false),
            R::Tr7 => self.tr7(x),
            R::Tr8 => self.tr8(x, true),
            R::Tr9 => self.tr9(x),
            R::Tr10 => self.tr10(x, true),
            R::Tr10i => self.tr10i(x),
            R::Tr11 => self.tr11(x, None),
            R::Tr12 => self.tr12(x, true),
            R::Tr13 => self.tr13(x),
            R::Morrie => self.trmorrie(x),
        }
    }
    fn r<'a>(&'a self, r: R) -> Strat<'a> {
        leaf(move |x| self.rule(r, x))
    }
    fn chain<'a>(&'a self, rs: &[R]) -> Strat<'a> {
        Strat::Chain(rs.iter().map(|r| self.r(*r)).collect())
    }
    fn fu_measure(&self, x: &Expr) -> Vec<f64> {
        vec![trig_count(x) as f64, self.count_ops(x) as f64]
    }
    fn fu_(&self, rv: &Expr) -> Result<Expr> {
        let key = |x: &Expr| Ok(self.fu_measure(x));
        let lt = |a: &Vec<f64>, b: &Vec<f64>| Ok(key_lt(a, b));
        self.fu_with(rv, &FuMeasure { key: &key, lt: &lt })
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_0.rs"));
