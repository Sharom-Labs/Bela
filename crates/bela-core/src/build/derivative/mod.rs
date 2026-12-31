//! `Derivative` and `Subs`, and differentiation exactly as SymPy does it:
//! `Derivative.__new__` (`sympy/core/function.py`) with the
//! `_eval_derivative` method of each class and the `fdiff` of each built-in
//! function.

// Branches are kept in the same shape as the SymPy code they port.
#![allow(
    clippy::if_same_then_else,
    clippy::collapsible_if,
    clippy::collapsible_else_if
)]

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::hash::{ExprMap, ExprSet};
use crate::number::{Integer, Number};
use crate::traverse::post_order;
use std::cell::RefCell;

/// The start of the message of SymPy's `ArgumentIndexError` (`fdiff` of an
/// argument number the function can't be differentiated in): the adapters
/// find the exception class by it.
pub const ARGUMENT_INDEX_ERROR: &str = "Invalid operation with argument number ";

mod builtin_rules;
mod function_rules;
mod higher_order;
mod nested;
mod symbols;
mod variables;

mod batch;
mod doit;
mod scope;
mod subs;

thread_local! {
    // Only alive during one differentiation, shared by its recursive calls.
    // Expr identity also isolates nodes from different Contexts. Never retain
    // custom-class free_symbols results: those hooks may change between calls.
    static DERIVATIVE_SYMBOLS: RefCell<Option<ExprMap<ExprSet>>> = const { RefCell::new(None) };
    // `d(expr)/d(symbol)` of the subexpressions and other facts about
    // them, alive as long: a node reached along many paths (a DAG with
    // shared parts, as the roots of a polynomial have) costs its work once.
    static DERIVATIVE_MEMO: RefCell<Option<scope::ScopeMemo>> = const { RefCell::new(None) };
    // `Derivative(..., simplify=False)`: the outermost call (which reads
    // and clears it first) skips `factor_terms(signsimp(expr))`.
    static NO_SIMPLIFY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

type DerivativeMemo = std::collections::HashMap<
    (super::memo::Setting, Expr, Expr),
    Expr,
    crate::hash::MixBuildHasher,
>;

/// Empty the memo of the differentiation in progress, if any.
pub(super) fn clear_memo() {
    let entries = DERIVATIVE_MEMO.with(|m| m.borrow_mut().as_mut().map(std::mem::take));
    drop(entries);
}

struct DerivativeSymbolsScope(bool);

impl DerivativeSymbolsScope {
    fn enter() -> Self {
        Self(DERIVATIVE_SYMBOLS.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.is_some() {
                false
            } else {
                *cache = Some(ExprMap::default());
                DERIVATIVE_MEMO.with(|m| *m.borrow_mut() = Some(scope::ScopeMemo::default()));
                true
            }
        }))
    }
}

impl Drop for DerivativeSymbolsScope {
    fn drop(&mut self) {
        if self.0 {
            // Release the borrow before dropping expressions (or unwinding).
            let memo = DERIVATIVE_SYMBOLS.with(|cache| cache.borrow_mut().take());
            drop(memo);
            let memo = DERIVATIVE_MEMO.with(|cache| cache.borrow_mut().take());
            drop(memo);
        }
    }
}

/// A (variable, count) pair of a derivative.
pub(crate) type VarCount = (Expr, Expr);

pub(super) fn is_symbol(e: &Expr) -> bool {
    // A BaseScalar has `is_symbol` too.
    matches!(
        e.node(),
        Node::Symbol(_) | Node::Compound(Compound::BaseScalar, _)
    )
}

fn is_applied_undef(e: &Expr) -> bool {
    matches!(e.node(), Node::Apply(h, _) if h.is_undefined())
}

pub(super) fn is_derivative(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Derivative, _))
}

fn is_subs(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Subs, _))
}

fn has(e: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).contains(x)
}

fn transform_symbol_sets(function: &ExprSet, variable: &Expr, target: &ExprSet) -> ExprSet {
    let mut symbols = function.clone();
    symbols.remove(variable);
    symbols.extend(target.iter().cloned());
    symbols
}

impl Context {
    pub fn tuple_(&self, args: Vec<Expr>) -> Expr {
        self.intern(Node::Compound(Compound::Tuple, args.into()))
    }

    /// `Tuple(*args)`.
    pub fn tuple(&self, args: &[Expr]) -> Result<Expr> {
        self.check_all(args)?;
        Ok(self.tuple_(args.to_vec()))
    }

    /// The `(variable, count)` pairs of a `Derivative` node.
    pub(super) fn variable_count(d: &Expr) -> Vec<VarCount> {
        d.args()[1..]
            .iter()
            .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
            .collect()
    }

    fn derivative_node(&self, expr: &Expr, vc: &[VarCount]) -> Expr {
        let mut args = vec![expr.clone()];
        args.extend(
            vc.iter()
                .map(|(v, c)| self.tuple_(vec![v.clone(), c.clone()])),
        );
        self.intern(Node::Compound(Compound::Derivative, args.into()))
    }

    /// `Derivative(expr, *variable_count, evaluate=evaluate)`, with the
    /// variables given as `(variable, count)` pairs.
    pub fn derivative(&self, expr: &Expr, vc: &[VarCount], evaluate: bool) -> Result<Expr> {
        self.check(expr)?;
        for (v, c) in vc {
            self.check_all([v, c])?;
        }
        self.derivative_(expr, vc.to_vec(), evaluate)
    }

    /// [`Context::derivative`] with SymPy's `simplify` keyword: False skips
    /// the `factor_terms(signsimp(...))` of a derivative of order above 1.
    pub fn derivative_simplify(
        &self,
        expr: &Expr,
        vc: &[VarCount],
        evaluate: bool,
        simplify: bool,
    ) -> Result<Expr> {
        if simplify {
            return self.derivative(expr, vc, evaluate);
        }
        NO_SIMPLIFY.with(|f| f.set(true));
        let r = self.derivative(expr, vc, evaluate);
        NO_SIMPLIFY.with(|f| f.set(false));
        r
    }

    /// `expr.diff(s)`, as SymPy computes it.
    pub fn diff1(&self, expr: &Expr, s: &Expr) -> Result<Expr> {
        self.derivative_(expr, vec![(s.clone(), self.one())], true)
    }

    fn diff_n(&self, expr: &Expr, s: &Expr, n: &Expr) -> Result<Expr> {
        self.derivative_(expr, vec![(s.clone(), n.clone())], true)
    }

    pub fn derivative_(
        &self,
        expr: &Expr,
        variable_count: Vec<VarCount>,
        evaluate: bool,
    ) -> Result<Expr> {
        let _symbols = DerivativeSymbolsScope::enter();
        let memo = evaluate
            && variable_count.len() == 1
            && variable_count[0].1.is_one()
            && matches!(variable_count[0].0.node(), Node::Symbol(_))
            && match expr.node() {
                Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..) => true,
                // Applied functions, `Subs` and `Derivative` differentiate
                // through their arguments (`default_fdiff` names its dummy
                // by the argument's hash), the same each time for pure
                // definitions.
                Node::Apply(..) | Node::Compound(Compound::Subs | Compound::Derivative, _) => {
                    !expr.has_impure_opaque()
                }
                _ => false,
            }
            && !expr.has_opaque()
            && crate::recursion::can_enter();
        if !memo {
            return crate::recursion::light(|| {
                self.derivative_guarded(expr, variable_count, evaluate)
            })?;
        }
        let key = (
            super::memo::Setting::of(self),
            expr.clone(),
            variable_count[0].0.clone(),
        );
        if let Some(hit) = DERIVATIVE_MEMO.with(|m| m.borrow().as_ref()?.results.get(&key).cloned())
        {
            return Ok(hit);
        }
        let stamp = super::func::eval_stamp();
        let r =
            crate::recursion::light(|| self.derivative_guarded(expr, variable_count, evaluate))?;
        if let Ok(d) = &r {
            if stamp.is_some() && super::func::eval_stamp() == stamp {
                DERIVATIVE_MEMO.with(|m| {
                    if let Some(m) = m.borrow_mut().as_mut() {
                        m.results.insert(key, d.clone());
                    }
                });
            }
        }
        r
    }

    fn derivative_guarded(
        &self,
        expr: &Expr,
        variable_count: Vec<VarCount>,
        evaluate: bool,
    ) -> Result<Expr> {
        let simplify = !NO_SIMPLIFY.with(|f| f.replace(false));
        let mut expr = expr.clone();
        // Light evaluation of contiguous identical items: (x, 1), (x, 1)
        // -> (x, 2); zero counts are dropped.
        let mut merged: Vec<VarCount> = Vec::new();
        for (v, c) in variable_count {
            if facts(&c).negative() == Some(true) {
                return Err(Error::InvalidArgument(
                    "order of differentiation must be nonnegative".into(),
                ));
            }
            if merged.last().is_some_and(|(mv, _)| *mv == v) {
                let (_, mc) = merged.pop().unwrap();
                let c = self.add_(vec![mc, c]);
                if !c.is_zero() {
                    merged.push((v, c));
                }
            } else if !c.is_zero() {
                merged.push((v, c));
            }
        }
        let mut variable_count = merged;
        for (v, _) in &variable_count {
            self.check_derivative_variable(v)?;
        }
        if variable_count.is_empty() {
            return Ok(expr);
        }
        if evaluate {
            if is_derivative(&expr) {
                expr = self.canonical(&expr)?;
            }
            for (v, _) in &mut variable_count {
                if is_derivative(v) {
                    *v = self.canonical(v)?;
                }
            }
            // A quick exit for variables that don't appear in expr.
            if self.derivative_is_independent(&expr, &variable_count)? {
                return crate::ext::operations::zero_like(self, &expr);
            }
            variable_count = self.sort_variable_count(variable_count)?;
        }
        // Denest.
        if is_derivative(&expr) {
            let mut vc = Self::variable_count(&expr);
            vc.extend(variable_count);
            let inner = expr.args()[0].clone();
            return self.derivative_(&inner, vc, evaluate);
        }
        // Only expressions have _eval_derivative; a Tuple doesn't, nor a
        // user class that doesn't define it (an AtomicExpr inherits one).
        let evaluable = match expr.node() {
            // AccumBounds has no _eval_derivative: Derivative(AB, x) stays.
            Node::Compound(Compound::Tuple | Compound::AccumBounds, _) => false,
            Node::Opaque(c, _) => {
                c.has(crate::opaque::hooks::DERIVATIVE)
                    || c.def().assoc_is_mul().is_some()
                    || c.def().limits_kind() == Some(Compound::Sum)
                    || c.kind().is_atomic_expr()
                    || c.ext_flags() & crate::ext::opaque_flags::DERIVATIVE != 0
            }
            _ => true,
        };
        if !evaluate || !evaluable {
            // `is_scalar` (true for any Expr unless the class says
            // otherwise) gives d(expr)/d(expr) = 1.
            if evaluate
                && matches!(expr.node(), Node::Opaque(c, _)
                    if c.is_expr() && !c.has(crate::opaque::hooks::NOT_SCALAR))
                && variable_count.len() == 1
                && variable_count[0].0 == expr
                && variable_count[0].1.is_one()
            {
                return Ok(self.one());
            }
            return Ok(self.derivative_node(&expr, &variable_count));
        }
        let mut nderivs = Integer::ZERO;
        let mut unhandled: Vec<VarCount> = Vec::new();
        for (i, (v, count)) in variable_count.iter().enumerate() {
            let old_expr = expr.clone();
            let mut old_v = None;
            let mut v = v.clone();
            if !is_symbol(&v)
                && crate::indexed::kind(&v).is_none()
                && !crate::matrix_node::is_symbol_like(&v)
                && !matches!(v.node(), Node::Compound(Compound::Ext(h), _)
                    if h.has(crate::ext::flags::DIFF_VARIABLE))
            {
                let o = v.clone();
                v = self.dummy(Some("xi"), &[], None)?;
                scope::stands_for(&v, &o);
                let map: ExprMap<Expr> = [(o.clone(), v.clone())].into_iter().collect();
                expr = self.xreplace_one(&expr, &map);
                // Derivatives and undefined functions are independent of
                // everything else.
                let clashing = !(is_derivative(&o) || is_applied_undef(&o));
                if !self.free_symbols(&expr).contains(&v) && !clashing {
                    return self.diff1(&expr, &v);
                }
                // A class with `is_scalar = False` and no `_eval_derivative`
                // differentiates as `Derivative(o, o)`.
                if let Node::Opaque(c, _) = o.node() {
                    if c.has(crate::opaque::hooks::NOT_SCALAR)
                        && !c.has(crate::opaque::hooks::DERIVATIVE)
                        && !c.kind().is_atomic_expr()
                    {
                        let d = self.derivative_(&o, vec![(o.clone(), self.one())], true)?;
                        expr = self.mul_(vec![expr, d]);
                    }
                }
                old_v = Some(o);
            }
            let mut obj = self.eval_derivative_n_times(&expr, &v, count)?;
            if let Some(o) = &obj {
                if facts(o).zero() == Some(true) {
                    return Ok(o.clone());
                }
            }
            if let Some(Number::Integer(k)) = count.as_number() {
                nderivs = nderivs.add(k);
            }
            if let Some(o) = &old_v {
                if let Some(r) = &obj {
                    obj = Some(self.put_back(r, &v, o)?);
                }
                expr = old_expr;
            }
            match obj {
                None => {
                    unhandled = variable_count[i..].to_vec();
                    break;
                }
                Some(o) => expr = o,
            }
        }
        // What we have so far can be made canonical.
        expr = self.canonical_derivatives(&expr)?;
        if !unhandled.is_empty() {
            if is_derivative(&expr) {
                let mut vc = Self::variable_count(&expr);
                vc.extend(unhandled);
                unhandled = vc;
                expr = expr.args()[0].clone();
            }
            expr = self.derivative_node(&expr, &unhandled);
        }
        if nderivs > Integer::ONE && simplify {
            expr = self.factor_terms(&self.signsimp(&expr, true), false, false, true);
        }
        if variable_count
            .iter()
            .any(|(v, _)| crate::indexed::kind(v).is_some())
        {
            expr = crate::indexed::integration::derivative_result(&expr);
        }
        Ok(expr)
    }

    /// `Derivative.canonical`.
    pub(super) fn canonical(&self, d: &Expr) -> Result<Expr> {
        let vc = self.sort_variable_count(Self::variable_count(d))?;
        self.derivative_(&d.args()[0], vc, false)
    }

    /// Preserve the scalar derivative's original variable validation/errors.
    pub fn check_derivative_variable(&self, v: &Expr) -> Result<()> {
        if self.diff_wrt(v)? {
            return Ok(());
        }
        if crate::indexed::kind(v).is_some() {
            return Err(crate::indexed::invalid_derivative(v));
        }
        Err(Error::InvalidArgument(format!(
            "\nCan't calculate derivative wrt {v}."
        )))
    }

    /// One evaluated derivative step with constructor validation and the
    /// shaped-zero shortcut. Native/host overrides are preserved; None
    /// means unsupported, not a successfully evaluated generic Derivative.
    pub fn derivative_once(&self, e: &Expr, s: &Expr) -> Result<Option<Expr>> {
        self.check(e)?;
        self.check(s)?;
        self.check_derivative_variable(s)?;
        let _symbols = DerivativeSymbolsScope::enter();
        crate::recursion::light(|| {
            if self.derivative_is_independent(e, &[(s.clone(), self.one())])? {
                return crate::ext::operations::zero_like(self, e).map(Some);
            }
            self.eval_derivative(e, s)
        })?
    }

    pub fn eval_derivative(&self, e: &Expr, s: &Expr) -> Result<Option<Expr>> {
        Ok(Some(match e.node() {
            Node::Compound(Compound::Ext(h), _)
                if h.has(crate::ext::flags::DERIVATIVE)
                    && let Some(r) = crate::ext::family(h.family).derivative(self, e, s) =>
            {
                r?
            }
            // AtomicExpr._eval_derivative
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => {
                if e == s {
                    self.one()
                } else {
                    self.zero()
                }
            }
            Node::Add(_) => {
                let mut terms = Vec::new();
                for a in crate::order::sympy_args(e) {
                    terms.push(self.diff1(&a, s)?);
                }
                self.add_(terms)
            }
            Node::Mul(_) => {
                let args = crate::order::sympy_args(e);
                let mut terms = Vec::new();
                for i in 0..args.len() {
                    let d = self.diff1(&args[i], s)?;
                    if !d.is_zero() {
                        // reduce(lambda x, y: x*y, ..., S.One)
                        let mut acc = self.one();
                        for (j, a) in args.iter().enumerate() {
                            let f = if j == i { &d } else { a };
                            acc = self.py_mul(&acc, f)?;
                        }
                        terms.push(acc);
                    }
                }
                self.add_(terms)
            }
            Node::Pow([b, x]) => {
                // #28893: the scalar power/logarithm rule silently moves
                // the base through its derivative. Preserve an unevaluated
                // derivative when the base is not known commutative.
                if !crate::assume::commutes(b) {
                    return Ok(None);
                }
                // self * (dexp*log(base) + dbase*exp/base)
                let dbase = self.diff1(b, s)?;
                let dexp = self.diff1(x, s)?;
                let t1 = self.py_mul(&dexp, &self.func_(Func::Log, vec![b.clone()]))?;
                let t2 = self.py_div(&self.py_mul(&dbase, x)?, b)?;
                self.py_mul(e, &self.py_add(&t1, &t2)?)?
            }
            Node::Func(f, a) => return self.eval_derivative_func(e, *f, a, s),
            Node::Apply(h, _) if let Some(own) = h.def().and_then(|d| d.eval_derivative(e, s)) => {
                own
            }
            // A subclass of a built-in function: its base's derivative, by the
            // chain rule where the class has a partial derivative of its own.
            Node::Apply(h, a) if h.base().is_some() => {
                if (0..a.len()).any(|i| h.def().is_some_and(|d| d.fdiff(self, a, i).is_some())) {
                    return Ok(Some(self.function_eval_derivative(e, s)?));
                }
                let b = self.as_base(e).expect("a subclass of a built-in function");
                let Node::Func(f, _) = b.node() else {
                    unreachable!("as_base builds a built-in function")
                };
                return Ok(self
                    .eval_derivative_func(&b, *f, a, s)?
                    .map(|r| self.rewrap_base_result(h, &r, a)));
            }
            Node::Apply(..) => self.function_eval_derivative(e, s)?,
            Node::Compound(Compound::Derivative, _) => self.derivative_eval_derivative(e, s)?,
            Node::Compound(Compound::Subs, _) => self.subs_eval_derivative(e, s)?,
            Node::Compound(Compound::Order, _) => self.order_eval_derivative(e, s)?,
            Node::Compound(Compound::CRootOf, _) => self.zero(),
            Node::Compound(Compound::Poly | Compound::PurePoly, _) => {
                return crate::ext::polys::polys().poly_derivative(self, e, s);
            }
            Node::Compound(Compound::RootSum, a) => {
                // The polynomial generator is bound. Any other coefficient
                // dependence can move the roots: differentiating just the
                // lambda would omit that contribution. Do not introduce a
                // division by p'(root) without covering multiple roots.
                if s != &a[2] && self.free_symbols(&a[0]).contains(s) {
                    return Ok(None);
                }
                crate::ext::polys::polys().rootsum_derivative(self, e, s)?
            }
            Node::Compound(k, _) if k.has_limits() => return self.limits_eval_derivative(e, s),
            Node::Compound(k, _) if crate::boolean_support::is_boolean_function(e) => {
                let _ = k;
                return self.boolean_eval_derivative(e, s);
            }
            Node::Compound(k, _) if k.is_vector() => {
                return crate::ext::native_vector::derivative(self, e, s);
            }
            // Basic's n-times loop calls the next object's hook directly.
            // AccumBounds has no _eval_derivative; it can appear after the
            // previous derivative without going through diff's constant test.
            Node::Compound(Compound::AccumBounds, _) => {
                return Err(Error::Attribute(
                    "'AccumulationBounds' object has no attribute '_eval_derivative'".into(),
                ));
            }
            Node::Compound(..) | Node::Str(_) => return Ok(None),
            Node::Opaque(c, _) => {
                if c.has(crate::opaque::hooks::DERIVATIVE) {
                    return Ok(c.def().derivative(e, s).filter(|r| self.owns(r)));
                }
                if c.def().limits_kind() == Some(Compound::Sum) {
                    return self.limits_eval_derivative(e, s);
                }
                if let Some(mul) = c.def().assoc_is_mul() {
                    if !mul {
                        let terms = e
                            .args()
                            .iter()
                            .map(|a| self.diff1(a, s))
                            .collect::<Result<Vec<_>>>()?;
                        return Ok(Some(self.opaque_rebuild(c, terms)));
                    }
                    if let Some(native) = crate::opaque::native_assoc(e) {
                        return self.eval_derivative(&native, s);
                    }
                }
                if let Some(r) =
                    crate::ext::opaque::of(e).and_then(|(x, _)| x.derivative(self, e, s))
                {
                    return r.map(Some);
                }
                // AtomicExpr._eval_derivative
                if e == s { self.one() } else { self.zero() }
            }
        }))
    }
}

/// `e.free_symbols`, with the (non-symbol) expressions of `mask` counting
/// as symbols of their own: `ExprWithLimits.free_symbols` masks a
/// summation variable such as `f(x)` this way.
pub(crate) fn free_symbols_masked(e: &Expr, mask: &ExprSet) -> ExprSet {
    let ctx = e.context();
    let mut memo: ExprMap<ExprSet> = ExprMap::default();
    for n in post_order(std::slice::from_ref(e)) {
        let set = ctx.node_free_symbols(&n, &memo, mask);
        memo.insert(n, set);
    }
    memo.remove(e).unwrap_or_default()
}

/// SymPy's `topological_sort((V, E), key)` on vertices `0..n`.
fn topological_sort(
    n: usize,
    mut edges: Vec<(usize, usize)>,
    key: impl Fn(usize) -> usize,
) -> Vec<usize> {
    let mut s: Vec<usize> = (0..n)
        .filter(|v| !edges.iter().any(|(_, u)| u == v))
        .collect();
    s.sort_by_key(|&v| std::cmp::Reverse(key(v)));
    let mut out = Vec::with_capacity(n);
    while let Some(node) = s.pop() {
        out.push(node);
        let targets: Vec<usize> = edges
            .iter()
            .filter(|(u, _)| *u == node)
            .map(|(_, v)| *v)
            .collect();
        edges.retain(|(u, _)| *u != node);
        for v in targets {
            if !edges.iter().any(|(_, w)| *w == v) {
                let kv = key(v);
                match s.iter().position(|&x| kv > key(x)) {
                    Some(i) => s.insert(i, v),
                    None => s.push(v),
                }
            }
        }
    }
    out
}

/// `multinomial_coefficients_iterator(m, n)`: every way to write `n` as an
/// ordered sum of `m` nonnegative parts, with its multinomial coefficient.
fn multinomial_coefficients(m: usize, n: usize) -> Vec<(Vec<usize>, Integer)> {
    let mut out = Vec::new();
    let mut parts = vec![0usize; m];
    fn rec(
        i: usize,
        left: usize,
        parts: &mut Vec<usize>,
        out: &mut Vec<(Vec<usize>, Integer)>,
        n: usize,
    ) {
        if i + 1 == parts.len() {
            parts[i] = left;
            out.push((parts.clone(), multinomial(n, parts)));
            return;
        }
        for k in 0..=left {
            parts[i] = k;
            rec(i + 1, left - k, parts, out, n);
        }
    }
    rec(0, n, &mut parts, &mut out, n);
    out
}

fn multinomial(n: usize, parts: &[usize]) -> Integer {
    let fact = |k: usize| (1..=k).fold(Integer::ONE, |acc, i| acc.mul(&Integer::from(i as i64)));
    let mut d = Integer::ONE;
    for &p in parts {
        d = d.mul(&fact(p));
    }
    fact(n).div_mod_floor(&d).0
}

impl Context {
    /// `BooleanFunction._eval_derivative`: a step where a binary symbol
    /// flips the value, unevaluated for another free symbol, else zero.
    fn boolean_eval_derivative(&self, e: &Expr, x: &Expr) -> Result<Option<Expr>> {
        if super::logic::binary_symbols(e).contains(x) {
            let at0 = self.subs(e, x, &self.zero())?;
            let at1 = self.subs(e, x, &self.one())?;
            let cond = self.relational(Compound::Equality, &at0, &at1)?;
            let pw = self.piecewise_new(
                vec![(self.zero(), cond), (self.one(), self.boolean(true))],
                true,
            )?;
            return Ok(Some(pw));
        }
        if self.free_symbols(e).contains(x) {
            return Ok(None);
        }
        Ok(Some(self.zero()))
    }
}

#[cfg(test)]
mod symbol_cache_tests;
