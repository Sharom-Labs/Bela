//! `Sum` and `Product` as objects: SymPy's `ExprWithLimits`,
//! `AddWithLimits` and `ExprWithIntLimits` (`sympy/concrete/
//! expr_with_limits.py`, `expr_with_intlimits.py`), with the parts of
//! `Sum` and `Product` that don't evaluate (assumptions, `_eval_subs`,
//! `_eval_derivative`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

#![allow(clippy::collapsible_if, clippy::collapsible_else_if)]

use crate::assume::{facts, fuzzy_not};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::{ExprMap, ExprSet};
use crate::traverse::post_order;

use super::derivative::free_symbols_masked;
use super::subs::Symbols;

/// `ExprWithLimits.free_symbols` of the node with arguments `args`
/// (`function, *limits`).
pub(crate) fn limits_free_symbols(args: &[Expr]) -> ExprSet {
    limits_free_symbols_masked(args, &ExprSet::default())
}

/// [`limits_free_symbols`] with the expressions of `mask` counting as
/// symbols (an outer `free_symbols` masking its summation variables).
pub(crate) fn limits_free_symbols_masked(args: &[Expr], mask: &ExprSet) -> ExprSet {
    limits_free_symbols_known(args, mask, &ExprMap::default())
}

/// [`limits_free_symbols_masked`], reusing `known`: the free symbols
/// under the same `mask` of some of the node's arguments and their
/// arguments. A DAG walk passes its memo here, so nested limits nodes
/// sharing subexpressions are not walked again as trees.
pub(crate) fn limits_free_symbols_known(
    args: &[Expr],
    mask: &ExprSet,
    known: &ExprMap<ExprSet>,
) -> ExprSet {
    let masked = |e: &Expr, m: &ExprSet| match known.get(e) {
        Some(set) if std::ptr::eq(m, mask) => set.clone(),
        _ => free_symbols_masked(e, m),
    };
    let (function, limits) = (&args[0], &args[1..]);
    // Mask off non-symbol summation variables (such as `f(x)`) that have
    // more than themselves as a free symbol.
    let mut inner_mask = None::<ExprSet>;
    for l in limits {
        let v = &l.args()[0];
        let fs = masked(v, mask);
        if !(fs.len() == 1 && fs.contains(v)) {
            inner_mask
                .get_or_insert_with(|| mask.clone())
                .insert(v.clone());
        }
    }
    let mut isyms = masked(function, inner_mask.as_ref().unwrap_or(mask));
    for l in limits {
        let xab = l.args();
        let v = &xab[0];
        if xab.len() == 1 {
            isyms.insert(v.clone());
            continue;
        }
        isyms.remove(v);
        for b in &xab[1..] {
            isyms.extend(masked(b, mask));
        }
    }
    isyms
}

pub fn is_limits(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(k, _) if k.has_limits())
}

pub fn is_sum(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Sum, _))
}

pub fn is_product(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Product, _))
}

fn is_piecewise(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Piecewise, _))
}

fn has_node(e: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).contains(x)
}

/// `(i, a, b)` of a limit tuple.
pub fn iab(l: &Expr) -> (Expr, Expr, Expr) {
    let a = l.args();
    (a[0].clone(), a[1].clone(), a[2].clone())
}

impl Context {
    /// `Sum(function, *limits)` or `Product(function, *limits)`, with the
    /// limits already processed by `_process_limits` (each a `Tuple` of
    /// one to three elements) and its orientation (1 or -1).
    pub fn limits_new(
        &self,
        kind: Compound,
        function: &Expr,
        limits: &[Expr],
        orientation: i64,
    ) -> Result<Expr> {
        self.limits_new_evaluate(kind, function, limits, orientation, true)
    }

    /// `limits_new` under `global_parameters.evaluate`: when it is off, an
    /// AddWithLimits keeps `orientation*function` as an unevaluated `Mul`
    /// (`Integral(1*x, x)`), as SymPy's int-times-expression does.
    pub fn limits_new_evaluate(
        &self,
        kind: Compound,
        function: &Expr,
        limits: &[Expr],
        orientation: i64,
        evaluate: bool,
    ) -> Result<Expr> {
        self.check(function)?;
        self.check_all(limits)?;
        self.limits_new_impl(kind, function, limits.to_vec(), orientation, evaluate)
    }

    pub fn limits_new_(
        &self,
        kind: Compound,
        function: &Expr,
        limits: Vec<Expr>,
        orientation: i64,
    ) -> Result<Expr> {
        self.limits_new_impl(kind, function, limits, orientation, true)
    }

    fn limits_new_impl(
        &self,
        kind: Compound,
        function: &Expr,
        mut limits: Vec<Expr>,
        orientation: i64,
        evaluate: bool,
    ) -> Result<Expr> {
        // A changed integral has lost its claim; only
        // `Context::non_elementary_integral` makes one.
        let kind = kind.without_claim();
        // _common_new
        if let Node::Compound(Compound::Equality, a) = function.node() {
            let l = self.limits_new_impl(kind, &a[0], limits.clone(), orientation, evaluate)?;
            let r = self.limits_new_impl(kind, &a[1], limits, orientation, evaluate)?;
            return self.relational(Compound::Equality, &l, &r);
        }
        if matches!(function.node(), Node::Special(Special::NaN)) {
            return Ok(function.clone());
        }
        let mut function = function.clone();
        // denest any nested calls
        while let Node::Compound(k, a) = function.node() {
            if k.without_claim() != kind {
                break;
            }
            let mut l = a[1..].to_vec();
            l.extend(limits);
            limits = l;
            function = a[0].clone();
        }
        // Bring embedded Piecewise that contain a summation variable out to
        // the top level.
        if post_order(std::slice::from_ref(&function))
            .iter()
            .any(is_piecewise)
        {
            let vars: Vec<Expr> = limits.iter().map(|l| l.args()[0].clone()).collect();
            let mut reps: ExprMap<Expr> = ExprMap::default();
            for p in post_order(std::slice::from_ref(&function)) {
                if is_piecewise(&p) && !vars.iter().any(|v| has_node(&p, v)) {
                    reps.insert(p.clone(), self.dummy(None, &[], None)?);
                }
            }
            function = self.xreplace_one(&function, &reps);
            function = self.piecewise_fold(&function, Some(true))?;
            let back: ExprMap<Expr> = reps.into_iter().map(|(k, v)| (v, k)).collect();
            function = self.xreplace_one(&function, &back);
        }
        // Sum and Product require both bounds.
        if !kind.is_integral() && limits.iter().any(|l| l.args().len() != 3) {
            return Err(Error::InvalidArgument(
                if kind == Compound::Sum {
                    "Sum requires values for lower and upper bounds."
                } else {
                    "ExprWithLimits requires values for lower and upper bounds."
                }
                .into(),
            ));
        }
        // AddWithLimits: `orientation*function`, with the Python int
        // orientation: a BooleanAtom's `__rmul__` raises, and other
        // Booleans and Sets have none.
        if kind != Compound::Product {
            let boolean_atom = matches!(function.node(), Node::Special(s) if s.is_boolean());
            let other = match function.node() {
                Node::Compound(k, _) => k.is_boolean() || k.is_set(),
                _ => false,
            };
            if boolean_atom {
                return Err(Error::Type(
                    "BooleanAtom not allowed in this context.".into(),
                ));
            }
            if other {
                return Err(Error::Type(format!(
                    "unsupported operand type(s) for *: 'int' and '{}'",
                    crate::order::class_name(&function)
                )));
            }
        }
        let function = if kind != Compound::Product && !evaluate {
            self.mul_unevaluated(vec![self.int(orientation), function])?
        } else if kind != Compound::Product && orientation == -1 {
            self.neg_(&function)
        } else {
            function
        };
        let mut args = vec![function];
        args.extend(limits);
        Ok(self.intern(Node::Compound(kind, args.into())))
    }

    /// `cls(function, *limits)` with limits that are `(i, a, b)` triples.
    #[doc(hidden)]
    pub fn limits_from(
        &self,
        kind: Compound,
        function: &Expr,
        limits: &[(Expr, Expr, Expr)],
    ) -> Result<Expr> {
        let ls = limits
            .iter()
            .map(|(i, a, b)| self.tuple_(vec![i.clone(), a.clone(), b.clone()]))
            .collect();
        self.limits_new_(kind, function, ls, 1)
    }

    /// `Sum(f, (i, a, b))`.
    pub fn sum1(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Expr> {
        self.limits_from(Compound::Sum, f, &[(i.clone(), a.clone(), b.clone())])
    }

    /// `Product(f, (i, a, b))`.
    pub fn product1(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Expr> {
        self.limits_from(Compound::Product, f, &[(i.clone(), a.clone(), b.clone())])
    }

    /// `ExprWithLimits._eval_subs`.
    pub(crate) fn limits_eval_subs(
        &self,
        e: &Expr,
        old: &Expr,
        new: &Expr,
        symbols: Symbols,
    ) -> Result<Expr> {
        let Node::Compound(kind, a) = e.node() else {
            unreachable!()
        };
        let mut func = a[0].clone();
        let mut limits: Vec<Vec<Expr>> = a[1..].iter().map(|l| l.args().to_vec()).collect();
        limits.reverse();
        let old_is_symbol = matches!(old.node(), Node::Symbol(_));
        let old_free = self.free_symbols(old);
        let self_free = limits_free_symbols(a);
        // Whether `new` means something in `e` already, so that it can't
        // become a variable of integration.
        let taken = || {
            if matches!(new.node(), Node::Symbol(_)) {
                self_free.contains(new)
                    || a[1..].iter().any(|l| l.args()[0] == *new)
                    || self.free_symbols(&a[0]).contains(new)
            } else {
                // `f(x)` for `x` would leave the integrand's `x` behind.
                !old_free.is_disjoint(&self.free_symbols(new)) || a.iter().any(|p| has_node(p, new))
            }
        };
        if !old_is_symbol || !old_free.is_disjoint(&self_free) {
            let mut sub_into_func = true;
            for xab in limits.iter_mut() {
                // An indefinite integral's variable: `(new,)`, or the
                // antiderivative at `new`, `(old, new)`, where `new` can't
                // be the variable or the integral already has it as a
                // parameter.
                if xab.len() == 1 && xab[0] == *old {
                    *xab = if self.diff_wrt(new)? && !taken() {
                        vec![new.clone()]
                    } else {
                        vec![old.clone(), old.clone()]
                    };
                }
                let mut nl = vec![xab[0].clone()];
                for l in &xab[1..] {
                    nl.push(self.subs_meaning(l, old, new, symbols)?);
                }
                let v_free = self.free_symbols(&xab[0]);
                *xab = nl;
                if !v_free.is_disjoint(&old_free) {
                    sub_into_func = false;
                    break;
                }
            }
            if matches!(old.node(), Node::Apply(h, _) if h.is_undefined()) {
                let variables: Vec<Expr> = a[1..].iter().map(|l| l.args()[0].clone()).collect();
                let new_syms: ExprSet = post_order(std::slice::from_ref(new))
                    .into_iter()
                    .filter(|n| matches!(n.node(), Node::Symbol(_)))
                    .collect();
                let sy2: Vec<&Expr> = variables.iter().filter(|v| new_syms.contains(v)).collect();
                let sy1: Vec<&Expr> = variables
                    .iter()
                    .filter(|v| old.args().contains(v))
                    .collect();
                if !sy2.iter().all(|v| sy1.contains(v)) {
                    return Err(Error::InvalidArgument(
                        "substitution cannot create dummy dependencies".into(),
                    ));
                }
                sub_into_func = true;
            }
            if sub_into_func {
                func = self.subs_meaning(&func, old, new, symbols)?;
            }
        } else {
            // old is a Symbol and a dummy variable of some limit
            for xab in limits.iter_mut() {
                if xab.len() == 3 {
                    let mut nl = vec![xab[0].clone()];
                    for l in &xab[1..] {
                        nl.push(self.subs_meaning(l, old, new, symbols)?);
                    }
                    let hit = *old == xab[0];
                    *xab = nl;
                    if hit {
                        break;
                    }
                }
            }
        }
        for xab in limits.iter_mut() {
            if xab.len() == 2 && facts(&self.sub_(&xab[0], &xab[1])).zero() == Some(true) {
                xab.truncate(1);
            }
        }
        limits.reverse();
        let ls: Vec<Expr> = limits.into_iter().map(|l| self.tuple_(l)).collect();
        let mut args = vec![func];
        args.extend(ls);
        self.limits_rebuild(*kind, a, args)
    }

    /// `Sum._eval_derivative` and `Product._eval_derivative`.
    pub(crate) fn limits_eval_derivative(&self, e: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let (kind, a, class) = match e.node() {
            Node::Compound(kind, a) => (*kind, a, None),
            Node::Opaque(class, a)
                if class.def().limits_kind() == Some(Compound::Sum)
                    && a.len() >= 2
                    && a[1..].iter().all(|limit| limit.args().len() == 3) =>
            {
                (Compound::Sum, a, Some(class))
            }
            _ => return Ok(None),
        };
        if matches!(x.node(), Node::Symbol(_)) && !limits_free_symbols(a).contains(x) {
            return Ok(Some(self.zero()));
        }
        if kind.is_integral() {
            if self.has_moving_jump(e, x)? {
                return Ok(None);
            }
            return self.integral_eval_derivative(e, x).map(Some);
        }
        let rebuild = |f: &Expr, limits: Vec<Expr>| {
            if let Some(class) = class {
                Ok(self.opaque_rebuild_from(
                    class,
                    a,
                    std::iter::once(f.clone()).chain(limits).collect(),
                ))
            } else {
                self.limits_new_(kind, f, limits, 1)
            }
        };
        let Some(mut limits) = a.get(1..).map(<[Expr]>::to_vec) else {
            return Ok(None);
        };
        let Some(limit) = limits.pop() else {
            return Ok(None);
        };
        let f = if limits.is_empty() {
            a[0].clone()
        } else {
            rebuild(&a[0], limits)?
        };
        let (i, lo, hi) = iab(&limit);
        if self.free_symbols(&lo).contains(x) || self.free_symbols(&hi).contains(x) {
            return Ok(None);
        }
        let df = self.diff1(&f, x)?;
        if matches!(kind, Compound::Sum)
            || matches!(kind, Compound::Ext(h) if h.has(crate::ext::flags::SUM))
        {
            return rebuild(&df, vec![limit]).map(Some);
        }
        let h = self.dummy(None, &[], None)?;
        let one = self.one();
        let p1 = self.product1(&f, &i, &lo, &self.sub_(&h, &one))?;
        let p2 = self.product1(&f, &i, &self.add_(vec![h.clone(), one]), &hi)?;
        let d = self.subs_(&df, &i, &h)?;
        let term = self.mul_(vec![self.mul_(vec![p1, p2]), d]);
        Ok(Some(self.sum1(&term, &h, &lo, &hi)?))
    }

    /// `AddWithLimits._eval_expand_basic`.
    pub(crate) fn sum_expand_basic(&self, e: &Expr, hints: &super::expand::Hints) -> Expr {
        let a = e.args();
        // a matrix expression expands as `MatMul.expand`/`MatAdd.expand`
        let summand = crate::ext::operations::of(&a[0])
            .and_then(|f| f.expand(self, &a[0]))
            .and_then(Result::ok)
            .unwrap_or_else(|| self.expand_with(&a[0], hints));
        let limits = a[1..].to_vec();
        let kind = match e.node() {
            Node::Compound(k, _) => *k,
            _ => Compound::Sum,
        };
        let rebuild = |f: &Expr| {
            self.limits_new_(kind, f, limits.clone(), 1)
                .unwrap_or_else(|_| e.clone())
        };
        if matches!(summand.node(), Node::Add(_))
            && (hints.force
                || (crate::assume::commutes(&summand) && self.has_finite_limits(e) != Some(false)))
        {
            let terms = crate::order::sympy_args(&summand)
                .iter()
                .map(&rebuild)
                .collect();
            return self.add_(terms);
        }
        // an explicit matrix: the matrix of the sums of its entries
        if crate::matrix_node::is_explicit(&summand) {
            if let Ok(m) = crate::matrix_node::to_matrix(&summand) {
                // `summand.applyfunc(...)` (`_eval_applyfunc`), in the
                // matrix's class: the zeros become `f(0)` unless it is 0.
                let fzero = if m.data.iter().any(|x| !crate::matrix_data::stored(x)) {
                    Some(rebuild(&self.zero()))
                } else {
                    None
                };
                let data = m
                    .data
                    .iter()
                    .map(|x| {
                        if crate::matrix_data::stored(x) {
                            rebuild(x)
                        } else {
                            fzero.clone().unwrap_or_else(|| x.clone())
                        }
                    })
                    .collect();
                let m = crate::matrix_data::Matrix::new(m.rows, m.cols, data);
                return crate::matrix_node::from_matrix_like(&summand, &m);
            }
        }
        if summand != a[0] {
            return rebuild(&summand);
        }
        e.clone()
    }

    /// `AddWithLimits._eval_factor`.
    pub fn sum_eval_factor(&self, e: &Expr) -> Result<Expr> {
        let a = e.args();
        let kind = match e.node() {
            Node::Compound(k, _) => *k,
            _ => Compound::Sum,
        };
        let limits = a[1..].to_vec();
        let vars: Vec<Expr> = limits.iter().map(|l| l.args()[0].clone()).collect();
        if limits.len() == 1 {
            let summand = self.factor(&a[0], &[])?;
            if let Node::Mul(_) = summand.node() {
                let (out, inn): (Vec<Expr>, Vec<Expr>) = crate::order::sympy_args(&summand)
                    .into_iter()
                    .partition(|w| {
                        let fs = self.free_symbols(w);
                        // AddWithLimits._eval_factor extracts only known
                        // commutative factors, even if an NC factor is free
                        // of every bound variable.
                        crate::assume::commutes(w) && !vars.iter().any(|v| fs.contains(v))
                    });
                let inner = self.limits_new_(kind, &self.mul_(inn), limits, 1)?;
                // `Mul(*out[True])*self.func(...)`: Python's operator (an
                // AccumBounds factor absorbs the integral).
                return self.py_mul(&self.mul_(out), &inner);
            }
        } else {
            let last = limits[limits.len() - 1].clone();
            let rest = limits[..limits.len() - 1].to_vec();
            let inner = self.limits_new_(kind, &a[0], rest, 1)?;
            let summand = self.factor(&inner, &[])?;
            let v = &vars[vars.len() - 1];
            if !post_order(std::slice::from_ref(&summand)).contains(v) {
                let s = self.limits_new_(kind, &self.one(), vec![last], 1)?;
                let s = if is_limits(&s) {
                    self.limits_doit(&s, true)?
                } else {
                    s
                };
                return self.py_mul(&s, &summand);
            } else if let Node::Mul(_) = summand.node() {
                let s = self.limits_new_(kind, &summand, vec![last], 1)?;
                return self.factor(&s, &[]);
            }
        }
        Ok(e.clone())
    }

    /// `e.has_finite_limits` of a Sum or Product.
    pub fn limits_has_finite(&self, e: &Expr) -> Option<bool> {
        self.has_finite_limits(e)
    }

    /// `e.has_reversed_limits` of a Sum or Product.
    pub fn limits_has_reversed(&self, e: &Expr) -> Option<bool> {
        self.has_reversed_limits(e)
    }

    /// `e.has_empty_sequence` of a Sum or Product.
    pub fn limits_has_empty(&self, e: &Expr) -> Option<bool> {
        self.has_empty_sequence(e)
    }

    /// `ExprWithLimits.has_finite_limits`.
    pub(crate) fn has_finite_limits(&self, e: &Expr) -> Option<bool> {
        let mut ret_none = false;
        for l in &e.args()[1..] {
            let lim = l.args();
            if lim.len() == 3 {
                if lim[1..].iter().any(|b| facts(b).infinite() == Some(true)) {
                    return Some(false);
                } else if lim[1..].iter().any(|b| facts(b).infinite().is_none()) {
                    if facts(&lim[0]).infinite().is_none() {
                        ret_none = true;
                    }
                }
            } else if facts(&lim[0]).infinite().is_none() {
                ret_none = true;
            }
        }
        if ret_none { None } else { Some(true) }
    }

    /// `ExprWithLimits.has_reversed_limits`.
    pub(crate) fn has_reversed_limits(&self, e: &Expr) -> Option<bool> {
        let mut ret_none = false;
        for l in &e.args()[1..] {
            let lim = l.args();
            if lim.len() == 3 {
                let dif = self.sub_(&lim[2], &lim[1]);
                if facts(&dif).extended_negative() == Some(true) {
                    return Some(true);
                } else if facts(&dif).extended_nonnegative() == Some(true) {
                    continue;
                } else {
                    ret_none = true;
                }
            } else {
                return None;
            }
        }
        if ret_none { None } else { Some(false) }
    }

    /// `ExprWithIntLimits.has_empty_sequence`.
    pub fn has_empty_sequence(&self, e: &Expr) -> Option<bool> {
        let mut ret_none = false;
        for l in &e.args()[1..] {
            let lim = l.args();
            let dif = self.sub_(&lim[1], &lim[2]);
            match self.is_eq(&dif, &self.one()) {
                Some(true) => return Some(true),
                Some(false) => continue,
                None => ret_none = true,
            }
        }
        if ret_none { None } else { Some(false) }
    }
}

/// The `_eval_is_<fact>` handlers of `Sum` and `Product`.
pub(crate) fn limits_fact(e: &Expr, f: crate::assume::Fact) -> Option<Option<bool>> {
    use crate::assume::Fact;
    let c = e.context();
    if crate::integration::is_integral(e) {
        // Integral._eval_is_zero is its only handler.
        return (f == Fact::Zero).then(|| c.integral_is_zero(e));
    }
    let func = &e.args()[0];
    let sum = is_sum(e);
    Some(match f {
        Fact::Zero if sum => {
            if facts(func).zero() == Some(true)
                || (c.has_empty_sequence(e) == Some(true) && !crate::matrix_node::is_matrix(func))
            {
                Some(true)
            } else {
                None
            }
        }
        Fact::Zero => {
            if c.has_empty_sequence(e) == Some(true) {
                return Some(Some(false));
            }
            let z = facts(func).zero();
            if z == Some(true) {
                // An empty product is 1, and one with reversed limits divides.
                (c.has_empty_sequence(e) == Some(false) && c.has_reversed_limits(e) == Some(false))
                    .then_some(true)
            } else if c.has_finite_limits(e) == Some(true) {
                z
            } else {
                None
            }
        }
        Fact::ExtendedReal => {
            if c.has_empty_sequence(e) == Some(true) {
                Some(true)
            } else {
                facts(func).extended_real()
            }
        }
        Fact::Positive | Fact::Negative if sum => {
            if c.has_finite_limits(e) == Some(true) && c.has_reversed_limits(e) == Some(false) {
                if f == Fact::Positive {
                    facts(func).positive()
                } else {
                    facts(func).negative()
                }
            } else {
                None
            }
        }
        Fact::Finite => {
            if c.has_finite_limits(e) == Some(true) && facts(func).finite() == Some(true) {
                Some(true)
            } else {
                None
            }
        }
        Fact::Positive | Fact::Nonnegative if !sum => {
            if c.has_empty_sequence(e) == Some(true) {
                Some(true)
            } else {
                let v = if f == Fact::Positive {
                    facts(func).positive()
                } else {
                    facts(func).nonnegative()
                };
                if v == Some(true) && c.has_finite_limits(e) == Some(true) {
                    Some(true)
                } else {
                    None
                }
            }
        }
        Fact::ExtendedNonnegative if !sum => {
            if c.has_empty_sequence(e) == Some(true)
                || facts(func).extended_nonnegative() == Some(true)
            {
                Some(true)
            } else {
                None
            }
        }
        Fact::ExtendedNonpositive if !sum => {
            if c.has_empty_sequence(e) == Some(true) {
                Some(false)
            } else {
                None
            }
        }
        _ => return None,
    })
}

#[allow(dead_code)]
fn unused(v: Option<bool>) -> Option<bool> {
    fuzzy_not(v)
}

#[cfg(test)]
#[path = "concrete/tests.rs"]
mod tests;
