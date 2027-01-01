//! `expr.subs(old, new)` as SymPy computes it: `Basic._subs` with the
//! `_eval_subs` method of each class (`sympy/core/basic.py`, `add.py`,
//! `mul.py`, `power.py`, `function.py`,
//! `functions/elementary/exponential.py`). Everything in bela is
//! commutative, so only the commutative paths are ported.

// Branches are kept in the same shape as the SymPy code they port.
#![allow(clippy::collapsible_if, clippy::collapsible_else_if)]

use super::binder;
use super::num::Coeff;
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::{Integer, Number};
use crate::order::sympy_args;
use crate::traverse::post_order;

mod integer_substitution;
mod scoped;
mod simultaneous;
pub use integer_substitution::IntegerSubstitution;
pub use simultaneous::Placeholders;

/// Whether `e` contains a symbol (SymPy's `e.has(Symbol)`).
fn has_symbol(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Symbol(_)))
}

fn sign_of(e: &Expr) -> Option<i32> {
    let c = Coeff::of(e)?;
    Some(if c.is_zero() {
        0
    } else if c.is_negative() {
        -1
    } else {
        1
    })
}

/// What the symbols of a replacement mean.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Symbols {
    /// The free symbols of these names.
    #[default]
    Free,
    /// What they mean where the replacement is put: the variables bound
    /// there, as of an expression put back where it was taken out.
    InPlace,
}

#[derive(Default)]
struct State {
    hack2: bool,
    symbols: Symbols,
    memo: ExprMap<Expr>,
    /// The replacement as binders see it, once one was met.
    replaced: Option<std::rc::Rc<binder::Replaced>>,
    /// The new names of variables renamed around the current expression, so
    /// that nested ones differ.
    around: Vec<Expr>,
}

impl Context {
    /// `e.subs(old, new)`: SymPy's algebraic substitution. Besides literal
    /// replacement, it matches parts of sums (`(a + b + c).subs(b + c, x)`),
    /// of products (`(2*x*y).subs(x*y, z)`) and powers
    /// (`(x**4).subs(x**2, y)`), and keeps the bound variables of
    /// `Derivative` and `Subs` bound.
    pub fn subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        self.check_all([e, old, new])?;
        Self::subs_entry(|| self.subs_(e, old, new))
    }

    /// A substitution from the caller: no error of an earlier evaluation
    /// is pending at its start, and none raised by an `eval` (and
    /// deferred, to be reported with the result) is left pending after.
    fn subs_entry(f: impl FnOnce() -> Result<Expr>) -> Result<Expr> {
        let _ = super::func::take_eval_error();
        let r = f();
        let _ = super::func::take_eval_error();
        r
    }

    /// `subs` with SymPy's `hack2` hint, used by
    /// `subs(..., simultaneous=True)`.
    pub fn subs_hack2(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        self.check_all([e, old, new])?;
        let mut st = State {
            hack2: true,
            ..State::default()
        };
        Self::subs_entry(|| self.subs_rec(e, old, new, &mut st))
    }

    pub fn subs_(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        self.subs_meaning(e, old, new, Symbols::Free)
    }

    /// `e.subs(placeholder, value)` where `placeholder`, a new symbol, was
    /// put into `e` for `value` by `xreplace`, inside binders too. The
    /// variables bound there are the ones `value` mentions, so none is
    /// renamed: `Integral(2*xi, (x, 0, 1))` at `xi = f(x)` is
    /// `Integral(2*f(x), (x, 0, 1))`.
    pub fn put_back(&self, e: &Expr, placeholder: &Expr, value: &Expr) -> Result<Expr> {
        self.subs_meaning(e, placeholder, value, Symbols::InPlace)
    }

    /// `subs` of a part of an expression, `new`'s symbols having the
    /// meaning they have in the whole.
    pub(crate) fn subs_meaning(
        &self,
        e: &Expr,
        old: &Expr,
        new: &Expr,
        symbols: Symbols,
    ) -> Result<Expr> {
        let mut st = State {
            symbols,
            ..State::default()
        };
        self.subs_rec(e, old, new, &mut st)
    }

    /// `Basic._subs`.
    fn subs_rec(&self, e: &Expr, old: &Expr, new: &Expr, st: &mut State) -> Result<Expr> {
        let result = crate::recursion::light(|| self.subs_guarded(e, old, new, st))?;
        result.map_err(crate::Error::through_cacheit)
    }

    fn subs_guarded(&self, e: &Expr, old: &Expr, new: &Expr, st: &mut State) -> Result<Expr> {
        if crate::raw::as_function_class(e).is_some() {
            // A class held as an argument: SymPy calls the unbound
            // `cls._subs(old, new)`.
            return Err(crate::Error::Type(
                "Basic._subs() missing 1 required positional argument: 'new'".into(),
            ));
        }
        if super::same_form(e, old) {
            return Ok(new.clone());
        }
        // With a native symbol as the target, neither Number._eval_subs's
        // negated-number match nor Symbol._eval_subs's power match can fire.
        // Atomic misses do not need a memo entry or construction.
        if matches!(old.node(), Node::Symbol(s) if s.subclass().is_none())
            && (matches!(e.node(), Node::Number(_))
                || (matches!(e.node(), Node::Symbol(s) if s.subclass().is_none())
                    && e.args().is_empty()))
        {
            return Ok(e.clone());
        }
        // SymPy's cached _subs keys sets by Python equality, which identifies
        // Reals and Interval(-oo, oo) even inside complements. Keep that key
        // separate from _aresame, which controls visible argument changes.
        // The cache is typed (`lru_cache(typed=True)`), so `Reals` itself
        // keeps its own key: only sets containing it are identified.
        let key = if matches!(e.node(), Node::Compound(k, _) if k.is_set() && *k != Compound::Reals)
        {
            self.reals_as_interval(e)
        } else {
            e.clone()
        };
        if let Some(r) = st.memo.get(&key) {
            return Ok(r.clone());
        }
        let r = match self.subs_apart(e, old, new, st)? {
            Some((renamed, dummies)) => {
                let outside = st.around.len();
                st.around.extend(dummies);
                let r = self.subs_rec(&renamed, old, new, st);
                st.around.truncate(outside);
                r?
            }
            None => match self.eval_subs(e, old, new, st)? {
                Some(r) => r,
                None => self.subs_fallback(e, old, new, st)?,
            },
        };
        st.memo.insert(key, r.clone());
        Ok(r)
    }

    /// The fallback of `Basic._subs`: substitute in the arguments and
    /// rebuild.
    fn subs_fallback(&self, e: &Expr, old: &Expr, new: &Expr, st: &mut State) -> Result<Expr> {
        if let Some(entries) = crate::matrix_node::entries(e) {
            let new_entries = entries
                .iter()
                .map(|a| self.subs_rec(a, old, new, st))
                .collect::<Result<Vec<_>>>()?;
            if entries
                .iter()
                .zip(&new_entries)
                .all(|(a, r)| super::same_form(r, a))
            {
                return Ok(e.clone());
            }
            return crate::matrix_node::with_entries(self, e, new_entries);
        }
        let args = crate::order::sympy_args_iter(e);
        if args.len() == 0 {
            return Ok(e.clone());
        }
        let mut hit = false;
        let mut new_args = Vec::with_capacity(args.len());
        for a in args {
            let r = self.subs_rec(a, old, new, st)?;
            // An argument the memo maps to an equal object (a symbol with
            // other given assumptions) is kept, as by SymPy's `_aresame`.
            if super::same_form(&r, a) {
                new_args.push(a.clone());
            } else {
                hit = true;
                new_args.push(r);
            }
        }
        if !hit {
            return Ok(e.clone());
        }
        if !(st.hack2 && matches!(e.node(), Node::Mul(_))) {
            return self.rebuild_substituted(e, new_args);
        }
        let rv = self.rebuild_substituted(e, new_args.clone())?;
        if !matches!(rv.node(), Node::Mul(_)) {
            // The 2-arg hack: keep a number from distributing.
            let mut coeff = self.one();
            let mut nonnumber = Vec::new();
            for a in new_args {
                if matches!(a.node(), Node::Number(_)) {
                    coeff = self.mul_(vec![coeff, a]);
                } else {
                    nonnumber.push(a);
                }
            }
            let nonnumber = self.mul_(nonnumber);
            if coeff.is_one() {
                return Ok(nonnumber);
            }
            // self.func(coeff, nonnumber, evaluate=False): in that order
            return Ok(self.ordered_assoc(vec![coeff, nonnumber], Node::Mul, 1));
        }
        Ok(rv)
    }

    /// `e.func(*args)`, which raises what its `eval` raises (Min of a
    /// non-real argument, say); an `eval` that also deferred its error has
    /// it reported when the result reaches the caller.
    fn rebuild_substituted(&self, e: &Expr, args: Vec<Expr>) -> Result<Expr> {
        let pending = super::func::eval_error_pending() || super::deferred_error_pending();
        let rv = self.rebuild(e.node(), args)?;
        if !pending && !super::deferred_error_pending() {
            if let Some(err) = super::func::take_eval_error() {
                return Err(err);
            }
        }
        Ok(rv)
    }

    /// `e._eval_subs(old, new)` on its own.
    pub(crate) fn eval_subs_once(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Option<Expr>> {
        let mut st = State::default();
        self.eval_subs(e, old, new, &mut st)
    }

    /// `e._eval_subs(old, new)` for the class of `e`.
    fn eval_subs(&self, e: &Expr, old: &Expr, new: &Expr, st: &mut State) -> Result<Option<Expr>> {
        // Function._eval_subs: one function class for another.
        if let (Some(of), Some(nf)) = (
            crate::raw::as_function_class(old),
            crate::raw::as_function_class(new),
        ) && of.applied_in(e)
            && nf.accepts(e.args().len())
        {
            let mut args = Vec::with_capacity(e.args().len());
            for a in e.args() {
                args.push(self.subs_rec(a, old, new, st)?);
            }
            return nf.apply(self, &args).map(Some);
        }
        match e.node() {
            Node::Compound(Compound::Ext(h), _)
                if h.has(crate::ext::flags::SUBS)
                    && let Some(r) = crate::ext::family(h.family).subs(self, e, old, new) =>
            {
                r
            }
            // Number._eval_subs
            Node::Number(_) => Ok(Some(if *old == self.neg_(e) {
                self.neg_(new)
            } else {
                e.clone()
            })),
            // Symbol._eval_subs: x is x**1 to a power.
            Node::Symbol(_) => {
                if let Node::Pow([ob, oe]) = old.node() {
                    return self.pow_eval_subs(e, &self.one(), Some((ob, oe)), old, new, st);
                }
                Ok(None)
            }
            Node::Add(_) => self.add_eval_subs(e, old, new, st),
            Node::Mul(_) => self.mul_eval_subs(e, old, new, st),
            // Pow._eval_subs with bounds as the exponent: `__rpow__`
            Node::Pow([b, x]) if crate::calculus::accumbounds::is_accum(x) => {
                let b = self.subs_rec(b, old, new, st)?;
                let x = self.subs_rec(x, old, new, st)?;
                if crate::calculus::accumbounds::is_accum(&x) {
                    return self.accum_rpow(&x, &b).map(Some);
                }
                Ok(Some(self.pow_(&b, &x)))
            }
            Node::Pow([b, x]) => {
                let ob = match old.node() {
                    Node::Pow([ob, oe]) => Some((ob, oe)),
                    _ => None,
                };
                self.pow_eval_subs(b, x, ob, old, new, st)
            }
            Node::Func(Func::Exp, a) => self.exp_eval_subs(&a[0], old, new, st),
            Node::Func(Func::Piecewise, pairs) => {
                self.piecewise_eval_subs(pairs, old, new, st).map(Some)
            }
            Node::Compound(Compound::Derivative, _) => {
                self.derivative_eval_subs(e, old, new, st.symbols)
            }
            Node::Compound(Compound::Subs, _) => {
                Ok(Some(self.subs_eval_subs(e, old, new, st.symbols)?))
            }
            // A user class's `_eval_subs`.
            Node::Opaque(c, _) if c.has(crate::opaque::hooks::SUBS) => {
                Ok(c.def().subs(e, old, new).filter(|r| self.owns(r)))
            }
            // `Number._eval_subs`: `-new` for `old == -self`, else itself.
            Node::Opaque(c, _) if c.is_number_class() => Ok(Some(if *old == self.neg_(e) {
                self.neg_(new)
            } else {
                e.clone()
            })),
            Node::Compound(Compound::Order, _) => self.order_eval_subs(e, old, new),
            Node::Compound(Compound::CRootOf | Compound::Poly | Compound::PurePoly, _) => {
                crate::ext::polys::polys().eval_subs(self, e, old, new)
            }
            Node::Compound(k @ (Compound::And | Compound::Or | Compound::Xor), _) => {
                self.logic_eval_subs(e, *k, old, new, st)
            }
            Node::Compound(k, _) if k.has_limits() => {
                Ok(Some(self.limits_eval_subs(e, old, new, st.symbols)?))
            }
            _ if binder::may_bind(e) => self.scoped_subs(e, old, new, st),
            _ => Ok(None),
        }
    }

    /// `Piecewise._eval_subs`: the conditions in order, an expression only
    /// when its condition isn't false, and nothing past a true condition
    /// (whose later conditions might not be valid after the substitution).
    fn piecewise_eval_subs(
        &self,
        pairs: &[Expr],
        old: &Expr,
        new: &Expr,
        st: &mut State,
    ) -> Result<Expr> {
        let (t, f) = (self.boolean(true), self.boolean(false));
        let mut args: Vec<(Expr, Expr)> = pairs
            .iter()
            .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
            .collect();
        let mut exist = false;
        for arg in args.iter_mut() {
            let c = self.without_arg_of_zero(&arg.1, old, new, st)?;
            let c = self.subs_rec(&c, old, new, st)?;
            if c != f {
                exist = true;
                arg.0 = self.subs_rec(&arg.0, old, new, st)?;
            }
            arg.1 = c;
            if arg.1 == t {
                break;
            }
        }
        if !exist {
            args = vec![(self.nan(), t)];
        }
        self.piecewise_new(args, true)
    }

    /// The condition `cond` with false for each comparison of an `arg(z)` whose
    /// `z` becomes 0: `arg(0)` is undefined, so that no sector contains 0, and
    /// comparing it would be an error.
    fn without_arg_of_zero(
        &self,
        cond: &Expr,
        old: &Expr,
        new: &Expr,
        st: &mut State,
    ) -> Result<Expr> {
        use crate::expr::Func;
        let nodes = crate::traverse::post_order(std::slice::from_ref(cond));
        let mut undefined = vec![];
        for n in &nodes {
            if let Node::Func(Func::Arg, a) = n.node()
                && self.subs_rec(&a[0], old, new, st)?.is_zero()
            {
                undefined.push(n.clone());
            }
        }
        if undefined.is_empty() {
            return Ok(cond.clone());
        }
        let mut map = crate::hash::ExprMap::default();
        for n in &nodes {
            if matches!(n.node(), Node::Compound(k, _) if k.is_relational())
                && crate::traverse::post_order(std::slice::from_ref(n))
                    .iter()
                    .any(|e| undefined.contains(e))
            {
                map.insert(n.clone(), self.boolean(false));
            }
        }
        Ok(self.xreplace_one(cond, &map))
    }

    /// `And._eval_subs`, `Or._eval_subs` and `Xor._eval_subs`: an argument
    /// that becomes the zero decides the result before a later argument's
    /// `TypeError` is raised, and `old`'s arguments among `e`'s are
    /// replaced together.
    fn logic_eval_subs(
        &self,
        e: &Expr,
        k: Compound,
        old: &Expr,
        new: &Expr,
        st: &mut State,
    ) -> Result<Option<Expr>> {
        let args = sympy_args(e);
        let old_args = match old.node() {
            Node::Compound(ok, oa) if *ok == k => Some(oa),
            _ => None,
        };
        let replace = |mut out: Vec<Expr>| -> Vec<Expr> {
            if let Some(oa) = old_args {
                if oa.iter().all(|a| out.contains(a)) {
                    out.retain(|a| !oa.contains(a));
                    out.push(new.clone());
                }
            }
            out
        };
        if k == Compound::Xor {
            if old_args.is_some_and(|oa| oa.iter().all(|a| args.contains(a))) {
                return self.xor(replace(args)).map(Some);
            }
            return Ok(None);
        }
        let is_and = k == Compound::And;
        let (zero, identity) = (self.boolean(!is_and), self.boolean(is_and));
        let mut out = Vec::with_capacity(args.len());
        let mut bad = None;
        // An argument's evaluation error (deferred while it was rebuilt)
        // is raised at once, before a stored TypeError.
        let pending = || super::deferred_error_pending() || super::func::eval_error_pending();
        let clean = !pending();
        for a in &args {
            let r = self.subs_rec(a, old, new, st);
            if clean && r.is_ok() && pending() {
                if let Some(err) = super::take_algorithm_error() {
                    return Err(err);
                }
            }
            match r {
                Err(
                    err @ (crate::error::Error::Type(_) | crate::error::Error::RelationalTruth(_)),
                ) => {
                    bad.get_or_insert(err);
                }
                Err(err) => return Err(err),
                // The Python checks are `i == False/True`, not equality
                // with SymPy's BooleanFalse/True. Integer 0 and 1 compare
                // equal to the Python bools; Floats do not.
                Ok(r)
                    if r == zero
                        || matches!(r.as_number(), Some(Number::Integer(i))
                    if i.to_i64() == Some(i64::from(!is_and))) =>
                {
                    return Ok(Some(zero));
                }
                Ok(r)
                    if r == identity
                        || matches!(r.as_number(), Some(Number::Integer(i))
                    if i.to_i64() == Some(i64::from(is_and))) => {}
                Ok(r) => out.push(r),
            }
        }
        if let Some(err) = bad {
            return Err(err);
        }
        self.and_or(is_and, replace(out)).map(Some)
    }

    /// `Add._eval_subs`.
    fn add_eval_subs(
        &self,
        e: &Expr,
        old: &Expr,
        new: &Expr,
        st: &mut State,
    ) -> Result<Option<Expr>> {
        if !matches!(old.node(), Node::Add(_)) {
            if matches!(old.node(), Node::Special(Special::Infinity)) {
                let ninf = self.special(Special::NegativeInfinity);
                if e.args().contains(&ninf) {
                    let map: ExprMap<Expr> = [(ninf, self.neg_(new))].into_iter().collect();
                    return Ok(Some(self.xreplace_one(e, &map)));
                }
            }
            return Ok(None);
        }
        let (cs, ts) = self.as_coeff_add_parts(e);
        let (co, to) = self.as_coeff_add_parts(old);
        let rational = |c: &Expr| c.as_number().is_some_and(Number::is_exact);
        if rational(&cs) && rational(&co) {
            if ts == to {
                // (2 + a).subs(3 + a, y) -> -1 + y
                return Ok(Some(self.add_(vec![new.clone(), cs, self.neg_(&co)])));
            }
            if ts == self.neg_(&to) {
                return Ok(Some(self.add_(vec![self.neg_(new), cs, co])));
            }
        }
        if (rational(&cs) && rational(&co)) || cs == co {
            let args_old = self.make_add_args(&to);
            let args_self = self.make_add_args(&ts);
            if args_old.len() < args_self.len() {
                let proper_subset = |o: &[Expr]| {
                    o.iter().all(|a| args_self.contains(a)) && o.len() < args_self.len()
                };
                if proper_subset(&args_old) {
                    let mut terms = vec![new.clone(), cs.clone(), self.neg_(&co)];
                    for s in args_self.iter().filter(|a| !args_old.contains(a)) {
                        terms.push(self.subs_rec(s, old, new, st)?);
                    }
                    return Ok(Some(self.add_(terms)));
                }
                // (a + b + c + d).subs(-b - c, x) -> a - x + d
                let args_old = self.make_add_args(&self.neg_(&to));
                if proper_subset(&args_old) {
                    let mut terms = vec![self.neg_(new), cs.clone(), co.clone()];
                    for s in args_self.iter().filter(|a| !args_old.contains(a)) {
                        terms.push(self.subs_rec(s, old, new, st)?);
                    }
                    return Ok(Some(self.add_(terms)));
                }
            }
        }
        Ok(None)
    }

    /// `e.as_coeff_Add()`: `(number, rest)`.
    fn as_coeff_add_parts(&self, e: &Expr) -> (Expr, Expr) {
        match e.node() {
            Node::Number(_) => (e.clone(), self.zero()),
            Node::Add(_) => {
                let args = sympy_args(e);
                if matches!(args[0].node(), Node::Number(_)) {
                    (args[0].clone(), self.raw_add(args[1..].to_vec()))
                } else {
                    (self.zero(), e.clone())
                }
            }
            _ => (self.zero(), e.clone()),
        }
    }

    /// The coefficient of SymPy's `e.as_coeff_mul()` (whose `rational`
    /// default differs between numbers and products).
    fn coeff_of_mul(&self, e: &Expr) -> Expr {
        match e.node() {
            Node::Number(_) => e.clone(),
            Node::Mul(_) => {
                let c = &sympy_args(e)[0];
                match c.as_number() {
                    Some(n) if n.is_exact() => c.clone(),
                    Some(n) if n.is_negative() => self.int(-1),
                    _ => self.one(),
                }
            }
            _ => self.one(),
        }
    }

    /// `e.as_coeff_mul()` as `(coefficient, terms)`.
    fn as_coeff_mul_terms(&self, e: &Expr) -> (Expr, Vec<Expr>) {
        match e.node() {
            Node::Number(_) => (e.clone(), vec![]),
            Node::Mul(_) => {
                let args = sympy_args(e);
                let c = &args[0];
                match c.as_number() {
                    Some(n) if n.is_exact() => (c.clone(), args[1..].to_vec()),
                    Some(n) if n.is_negative() => {
                        let mut t = vec![self.neg_(c)];
                        t.extend_from_slice(&args[1..]);
                        (self.int(-1), t)
                    }
                    _ => (self.one(), args),
                }
            }
            _ => (self.one(), vec![e.clone()]),
        }
    }

    /// `e.as_independent(Symbol, as_Add=False)`.
    fn as_independent_mul(&self, e: &Expr) -> (Expr, Expr) {
        if e.is_zero() {
            return (e.clone(), e.clone());
        }
        let Node::Mul(_) = e.node() else {
            return if has_symbol(e) {
                (self.one(), e.clone())
            } else {
                (e.clone(), self.one())
            };
        };
        let (mut indep, mut depend) = (Vec::new(), Vec::new());
        for a in sympy_args(e) {
            if has_symbol(&a) {
                depend.push(a);
            } else {
                indep.push(a);
            }
        }
        (self.mul_(indep), self.raw_mul(depend))
    }

    /// `Pow._eval_subs` for `b**e`. `old_pow` is `old` as a power
    /// (`(base, exp)`), when it is one.
    fn pow_eval_subs(
        &self,
        b: &Expr,
        e: &Expr,
        old_pow: Option<(&Expr, &Expr)>,
        old: &Expr,
        new: &Expr,
        st: &mut State,
    ) -> Result<Option<Expr>> {
        if old == b {
            let x = self.subs_rec(e, old, new, st)?;
            return Ok(Some(self.pow_(new, &x)));
        }
        if let Some((ob, oe)) = old_pow {
            // issue 10829: (4**x - 3*y + 2).subs(2**x, y) -> y**2 - 3*y + 2
            if e == oe {
                if let Some(l) = log_base_number(self, b, ob) {
                    return Ok(Some(self.pow_(new, &l)));
                }
            }
            if b == ob {
                if !matches!(e.node(), Node::Add(_)) {
                    let ct1 = self.as_independent_mul(e);
                    let ct2 = self.as_independent_mul(oe);
                    if let Some((p, rem)) = self.combines(&ct1.0, &[ct1.1], &ct2.0, &[ct2.1], old) {
                        // issue 5180: (x**(6*y)).subs(x**(3*y), z) -> z**2
                        let mut result = self.pow_(new, &p);
                        if let Some(rem) = rem {
                            result = self.mul_(vec![result, self.pow_(ob, &rem)]);
                        }
                        return Ok(Some(result));
                    }
                } else {
                    // b**(6*x + a).subs(b**(3*x), y) -> y**2 * b**a
                    let (c2, t2) = self.as_coeff_mul_terms(oe);
                    let mut new_l = Vec::new();
                    let mut o_al = Vec::new();
                    for a in sympy_args(e) {
                        let newa = self.subs_rec(&a, old, new, st)?;
                        let (c1, t1) = self.as_coeff_mul_terms(&newa);
                        if let Some((p, rem)) = self.combines(&c1, &t1, &c2, &t2, old) {
                            new_l.push(self.pow_(new, &p));
                            if let Some(rem) = rem {
                                o_al.push(rem);
                            }
                            continue;
                        } else if !crate::assume::commutes(old)
                            && facts(&newa).integer() != Some(true)
                        {
                            // A noncommutative power substitutes only
                            // with integer exponents.
                            return Ok(None);
                        }
                        o_al.push(newa);
                    }
                    if !new_l.is_empty() {
                        let expo = self.add_(o_al);
                        new_l.push(if expo.is_one() {
                            b.clone()
                        } else {
                            self.raw_pow(b, &expo)
                        });
                        return Ok(Some(self.mul_(new_l)));
                    }
                }
            }
        }
        // (2**x).subs(exp(x*log(2)), z) -> z
        let old_exp = match old.node() {
            Node::Func(Func::Exp, a) => Some(a[0].clone()),
            Node::Pow([ob, oe]) if matches!(ob.node(), Node::Special(Special::E)) => {
                Some(oe.clone())
            }
            _ => None,
        };
        if let Some(oarg) = old_exp {
            if facts(e).extended_real() == Some(true) && facts(b).positive() == Some(true) {
                let ct1 = self.as_independent_mul(&oarg);
                let le = self.mul_(vec![e.clone(), self.func_(Func::Log, vec![b.clone()])]);
                let ct2 = self.as_independent_mul(&le);
                // `b**e` is `exp(e*log(b))`: its exponent over that of `old`.
                if let Some((p, _)) = self.combines(&ct2.0, &[ct2.1], &ct1.0, &[ct1.1], old) {
                    return Ok(Some(self.pow_(new, &p)));
                }
            }
        }
        Ok(None)
    }

    /// `_check` of `Pow._eval_subs`: if the terms match, the power
    /// `coeff1/coeff2` with `(old)**pow` equal to the target power. For a
    /// noncommutative `old` only integer powers substitute, rounded toward
    /// zero, with the remaining exponent of `old`'s base (if any).
    fn combines(
        &self,
        c1: &Expr,
        t1: &[Expr],
        c2: &Expr,
        t2: &[Expr],
        old: &Expr,
    ) -> Option<(Expr, Option<Expr>)> {
        if t1 != t2 {
            return None;
        }
        if !crate::assume::commutes(old) {
            if !t1.iter().all(|t| facts(t).integer() == Some(true)) {
                return None;
            }
            let (Some(Number::Integer(a)), Some(Number::Integer(b))) =
                (c1.as_number(), c2.as_number())
            else {
                return None;
            };
            if b.is_zero() {
                return None;
            }
            let (mut pow, mut rem) = a.div_mod_floor(b);
            if pow.is_negative() && !rem.is_zero() {
                pow = pow.add(&Integer::ONE);
                rem = rem.sub(b);
            }
            let rem = (!rem.is_zero()).then(|| {
                let mut f = vec![self.number(Number::Integer(rem))];
                f.extend(t1.iter().cloned());
                self.mul_(f)
            });
            return Some((self.number(Number::Integer(pow)), rem));
        }
        let pow = self.div_(c1, c2);
        let integral = match pow.as_number() {
            Some(Number::Integer(_)) => true,
            Some(Number::Float(f)) => f.is_integer_valued(),
            _ => false,
        };
        if integral {
            return Some((pow, None));
        }
        let (b, e) = self.as_base_exp(old);
        let (fb, fe) = (facts(&b), facts(&e));
        let ok = (fb.positive() == Some(true) && fe.real() == Some(true))
            || (fb.nonnegative() == Some(true) && fe.nonnegative() == Some(true));
        ok.then_some((pow, None))
    }

    /// `exp._eval_subs`: handled as `Pow(E, arg)`.
    fn exp_eval_subs(
        &self,
        a: &Expr,
        old: &Expr,
        new: &Expr,
        st: &mut State,
    ) -> Result<Option<Expr>> {
        let mut old = old.clone();
        if let Node::Pow([ob, oe]) = old.node() {
            // (exp(3*log(x))).subs(x**2, z) -> z**(3/2)
            let l = self.mul_(vec![oe.clone(), self.func_(Func::Log, vec![ob.clone()])]);
            old = self.func_(Func::Exp, vec![l]);
        } else if matches!(old.node(), Node::Special(Special::E))
            && super::function_shape::is_function(new)
        {
            // `old = exp` (the class): an applied function replaces the
            // function `exp` (`Application._eval_subs`), which a
            // noncallable `new` can't, so `exp(2).subs(E, exp(2))` stays
            // `exp(2)`.
            return Ok(None);
        }
        let e_const = self.special(Special::E);
        let old_pow = match old.node() {
            Node::Func(Func::Exp, oa) => Some((e_const.clone(), oa[0].clone())),
            Node::Special(Special::E) => None,
            _ => return Ok(None),
        };
        let raw_old = match &old_pow {
            Some((b, x)) => self.raw_pow(b, x),
            None => e_const.clone(),
        };
        let op = old_pow.as_ref().map(|(b, x)| (b, x));
        self.pow_eval_subs(&e_const, a, op, &raw_old, new, st)
    }

    /// `Mul._eval_subs`.
    fn mul_eval_subs(
        &self,
        e: &Expr,
        old: &Expr,
        new: &Expr,
        st: &mut State,
    ) -> Result<Option<Expr>> {
        if !matches!(old.node(), Node::Mul(_)) {
            return Ok(None);
        }
        // Keep the replacement literal so -2*x doesn't replace 4*x.
        let old0 = sympy_args(old)[0].clone();
        if sign_of(&old0).is_some_and(|s| s < 0) && matches!(old0.node(), Node::Number(_)) {
            let self0 = sympy_args(e)[0].clone();
            if matches!(self0.node(), Node::Number(_)) {
                if sign_of(&self0).is_some_and(|s| s < 0) {
                    let (no, nn) = (self.neg_(old), self.neg_(new));
                    return Ok(Some(self.subs_rec(e, &no, &nn, st)?));
                }
                return Ok(None);
            }
        }
        // Give products in the denominator a chance to change.
        let mut rv: Option<Expr> = None;
        let (n, d) = self.fraction(e, false);
        let mut self2 = e.clone();
        if !d.is_one() {
            let nn = self.subs_rec(&n, old, new, st)?;
            let dd = self.subs_rec(&d, old, new, st)?;
            self2 = self.div_(&nn, &dd);
            if !matches!(self2.node(), Node::Mul(_)) {
                return Ok(Some(self.subs_rec(&self2, old, new, st)?));
            }
            if self2 != *e {
                rv = Some(self2.clone());
            }
        }
        let co_self = sympy_args(&self2)[0].clone();
        let co_old = old0;
        let is_rat = |c: &Expr| c.as_number().is_some_and(Number::is_exact);
        let mut co_xmul = None;
        if is_rat(&co_old) && is_rat(&co_self) {
            if co_old != co_self {
                co_xmul = self.extract_multiplicatively(&co_self, &co_old);
            }
        } else if is_rat(&co_old) {
            return Ok(rv);
        }
        let (mut c, nc0) = self.breakup(&self2);
        let (old_c, old_nc) = self.breakup(old);
        let co_residual = match co_xmul {
            Some(x) if is_rat(&x) && self.abs_number(&co_old) != self.one() => {
                let abs_old = self.abs_number(&co_old);
                let Some(mult) = rational_multiplicity(&abs_old, &co_self) else {
                    return Ok(rv);
                };
                let mult = self.number(Number::Integer(mult));
                c.retain(|(b, _)| *b != co_self);
                match c.iter_mut().find(|(b, _)| *b == co_old) {
                    Some((_, v)) => *v = self.add_(vec![v.clone(), mult.clone()]),
                    None => c.push((co_old.clone(), mult.clone())),
                }
                self.div_(&co_self, &self.pow_(&co_old, &mult))
            }
            _ => self.one(),
        };
        let get =
            |m: &[(Expr, Expr)], b: &Expr| m.iter().find(|(k, _)| k == b).map(|(_, v)| v.clone());
        // Quick tests for failure.
        if old_nc.len() > nc0.len()
            || old_c.len() > c.len()
            || old_nc.iter().any(|(b, _)| !nc0.iter().any(|(k, _)| k == b))
            || old_c.iter().any(|(b, _)| get(&c, b).is_none())
            || old_c
                .iter()
                .any(|(b, e)| sign_of(&get(&c, b).unwrap()) != sign_of(e))
        {
            return Ok(rv);
        }
        let mut cdid: Option<i64> = None;
        if !old_c.is_empty() {
            let mut rat = Vec::new();
            for (b, old_e) in &old_c {
                let r = ndiv(&get(&c, b).unwrap(), old_e);
                if r == 0 {
                    return Ok(rv);
                }
                rat.push(r);
            }
            cdid = rat.into_iter().min();
        }
        // The noncommutative factors: `(base, exp)` pairs until replaced.
        enum Nc {
            Pair(Expr, Expr),
            Done(Expr),
        }
        let mut nc: Vec<Nc> = nc0.into_iter().map(|(b, e)| Nc::Pair(b, e)).collect();
        let mut ncdid: Option<i64> = None;
        if old_nc.is_empty() {
            for f in nc.iter_mut() {
                if let Nc::Pair(b, e) = f {
                    *f = Nc::Done(self.rejoin(b, e));
                }
            }
        } else {
            let mut did = 0i64;
            let take = old_nc.len();
            // max number that we can take (None is infinity)
            let mut limit: Option<i64> = cdid.filter(|&d| d != 0);
            let mut failed: Vec<usize> = Vec::new();
            let mut i = 0;
            while limit != Some(0) && i + take <= nc.len() {
                let mut hit = false;
                let mut rat = Vec::new();
                let mut matched = true;
                for j in 0..take {
                    let Nc::Pair(b, e) = &nc[i + j] else {
                        matched = false;
                        break;
                    };
                    let (ob, oe) = &old_nc[j];
                    if b != ob {
                        matched = false;
                        break;
                    } else if j == 0 || j == take - 1 {
                        rat.push(ndiv(e, oe));
                    } else if e != oe {
                        matched = false;
                        break;
                    } else {
                        rat.push(1);
                    }
                }
                if matched {
                    let mut ndo = rat.into_iter().min().unwrap_or(0);
                    if ndo != 0 {
                        let pair = |f: &Nc| match f {
                            Nc::Pair(b, e) => (b.clone(), e.clone()),
                            Nc::Done(_) => unreachable!(),
                        };
                        if take == 1 {
                            if let Some(cd) = cdid.filter(|&d| d != 0) {
                                ndo = ndo.min(cd);
                            }
                            let (b, e) = pair(&nc[i]);
                            let rest =
                                self.sub_(&e, &self.mul_(vec![self.int(ndo), old_nc[0].1.clone()]));
                            let v = self
                                .mul_(vec![self.pow_(new, &self.int(ndo)), self.rejoin(&b, &rest)]);
                            nc[i] = Nc::Done(v);
                        } else {
                            ndo = 1;
                            let (b0, e0) = pair(&nc[i]);
                            let l = self.rejoin(&b0, &self.sub_(&e0, &old_nc[0].1));
                            let ir = i + take - 1;
                            let (br, er) = pair(&nc[ir]);
                            let r1 = self.sub_(&er, &old_nc[take - 1].1);
                            let lm = self.mul_(vec![l, new.clone()]);
                            if !r1.is_zero() {
                                if i + take < nc.len() {
                                    nc.splice(i..i + take, [Nc::Done(lm), Nc::Pair(br, r1)]);
                                } else {
                                    let r = self.rejoin(&br, &r1);
                                    nc.splice(i..i + take, [Nc::Done(self.mul_(vec![lm, r]))]);
                                }
                            } else {
                                nc.splice(i..i + take, [Nc::Done(lm)]);
                            }
                        }
                        if let Some(l) = limit.as_mut() {
                            *l -= ndo;
                        }
                        did += ndo;
                        hit = true;
                    }
                }
                if !hit {
                    failed.push(i);
                }
                i += 1;
            }
            if did == 0 {
                return Ok(rv);
            }
            ncdid = Some(did);
            failed.extend(i..nc.len());
            for k in failed {
                if let Nc::Pair(b, e) = &nc[k] {
                    let r = self.rejoin(b, e);
                    nc[k] = Nc::Done(self.subs_rec(&r, old, new, st)?);
                }
            }
        }
        let done = match (cdid, ncdid) {
            (None, Some(n)) => n,
            (Some(c), None) => c,
            (Some(c), Some(n)) => c.min(n),
            (None, None) => return Ok(rv),
        };
        let do_ = self.int(done);
        let mut margs = Vec::with_capacity(c.len() + 1);
        for (b, ce) in &c {
            if let Some(oe) = get(&old_c, b) {
                let e = self.sub_(ce, &self.mul_(vec![oe, do_.clone()]));
                margs.push(self.rejoin(b, &e));
            } else {
                let bs = self.subs_rec(b, old, new, st)?;
                margs.push(self.rejoin(&bs, ce));
            }
        }
        if cdid.is_some_and(|d| d != 0) && ncdid.is_none_or(|d| d == 0) {
            margs.insert(0, self.pow_(new, &self.int(cdid.unwrap())));
        }
        let ncs: Vec<Expr> = nc
            .into_iter()
            .map(|f| match f {
                Nc::Done(e) => e,
                Nc::Pair(b, e) => self.rejoin(&b, &e),
            })
            .collect();
        let m = self.mul_(margs);
        let r = self.mul_(vec![co_residual, m]);
        Ok(Some(self.mul_(vec![r, self.mul_(ncs)])))
    }

    fn abs_number(&self, e: &Expr) -> Expr {
        if sign_of(e).is_some_and(|s| s < 0) {
            self.neg_(e)
        } else {
            e.clone()
        }
    }

    /// `base_exp` of `Mul._eval_subs`: true powers and `exp` split into base
    /// and exponent; anything else is `(a, 1)`.
    fn subs_base_exp(&self, a: &Expr) -> (Expr, Expr) {
        match a.node() {
            Node::Pow(_) | Node::Func(Func::Exp, _) => self.as_base_exp(a),
            _ => (a.clone(), self.one()),
        }
    }

    /// `breakup` of `Mul._eval_subs`: `b**(r*e)` becomes `(b**e, r)`. The
    /// commutative factors come back with the exponents of equal bases
    /// summed, in order of first appearance; the noncommutative ones in
    /// their order.
    #[allow(clippy::type_complexity)]
    fn breakup(&self, eq: &Expr) -> (Vec<(Expr, Expr)>, Vec<(Expr, Expr)>) {
        let mut c: Vec<(Expr, Expr)> = Vec::new();
        let mut nc: Vec<(Expr, Expr)> = Vec::new();
        for a in self.make_mul_args(eq) {
            let (mut b, mut e) = self.subs_base_exp(&a);
            if !e.is_one() {
                let co = self.coeff_of_mul(&e);
                b = self.pow_(&b, &self.div_(&e, &co));
                e = co;
            }
            if !crate::assume::commutes(&a) {
                nc.push((b, e));
                continue;
            }
            match c.iter_mut().find(|(k, _)| *k == b) {
                Some((_, v)) => *v = self.add_(vec![v.clone(), e]),
                None => c.push((b, e)),
            }
        }
        (c, nc)
    }

    /// `rejoin` of `Mul._eval_subs`.
    fn rejoin(&self, b: &Expr, co: &Expr) -> Expr {
        let (b, e) = self.subs_base_exp(b);
        self.pow_(&b, &self.mul_(vec![e, co.clone()]))
    }
}

/// `ndiv(a, b)` of `Mul._eval_subs`: how many times `b` divides `a`
/// extractively (1/4 divides 1/2, but not the reverse), else 0.
fn ndiv(a: &Expr, b: &Expr) -> i64 {
    let (Some(x), Some(y)) = (a.as_number(), b.as_number()) else {
        return 0;
    };
    let (Some((ap, aq)), Some((bp, bq))) = (x.as_fraction(), y.as_fraction()) else {
        return 0;
    };
    if bq.div_mod_floor(&aq).1.is_zero() || aq.div_mod_floor(&bq).1.is_zero() {
        // int(a/b), truncating toward zero
        let num = ap.mul(&bq);
        let den = aq.mul(&bp);
        if den.is_zero() {
            return 0;
        }
        let neg = num.is_negative() != den.is_negative();
        let q = num.abs().div_mod_floor(&den.abs()).0;
        let q = q.to_i64().unwrap_or(0);
        return if neg { -q } else { q };
    }
    0
}

/// `log(b, base)` when it is a number: the integer `k` with `b ==
/// base**k`, for rational `b` and `base` (SymPy's `multiplicity` path).
fn log_base_number(c: &Context, b: &Expr, base: &Expr) -> Option<Expr> {
    if b == base {
        return Some(c.one());
    }
    let (bn, basen) = (b.as_number()?, base.as_number()?);
    if !(bn.is_exact() && basen.is_exact()) || basen.is_one() {
        return None;
    }
    let k = rational_multiplicity(base, b)?;
    if k.is_zero() {
        return None;
    }
    // The remainder b / base**k must be 1.
    let p = c.pow_(base, &c.number(Number::Integer(k.clone())));
    (c.div_(b, &p).is_one()).then(|| c.number(Number::Integer(k)))
}

/// SymPy's `multiplicity(p, n)` for rationals: the greatest `m` with
/// `p**m` dividing `n`.
fn rational_multiplicity(p: &Expr, n: &Expr) -> Option<Integer> {
    let (pp, pq) = p.as_number()?.as_fraction()?;
    let (np, nq) = n.as_number()?.as_fraction()?;
    if pq.is_one() && nq.is_one() {
        if np.is_zero() {
            return None;
        }
        return Some(remove(&np, &pp));
    }
    if pq.is_one() {
        if np.is_one() {
            return Some(remove(&nq, &pp).neg());
        }
        return Some(remove(&np, &pp).sub(&remove(&nq, &pp)));
    }
    if pp.is_one() {
        return Some(remove(&nq, &pq));
    }
    let like = remove(&np, &pp).min(remove(&nq, &pq));
    let cross = remove(&np, &pq).min(remove(&nq, &pp));
    Some(like.sub(&cross))
}

/// `remove(n, d)[1]`: how many times `d` divides `n`.
fn remove(n: &Integer, d: &Integer) -> Integer {
    if n.is_zero() || d.is_one() || *d == Integer::from(-1) || d.is_zero() {
        return Integer::ZERO;
    }
    let mut n = n.clone();
    let mut m = Integer::ZERO;
    loop {
        let (q, r) = n.div_mod_floor(d);
        if !r.is_zero() {
            return m;
        }
        n = q;
        m = m.add(&Integer::ONE);
    }
}
