//! `Expr.expand()` with SymPy's default hints (`power_exp`, `power_base`,
//! `mul`, `multinomial`, `log`, `basic`).
//!
//! Ported from SymPy 1.14 (`Expr.expand`, `Expr._expand_hint` and the
//! `_eval_expand_*` methods of `Mul`, `Pow`, `exp` and `log`).

use super::num::Coeff;
use crate::assume::facts;
use crate::expr::{Context, Expr, Func, Node};
use crate::hash::ExprMap;
use crate::number::{Integer, Number};
use crate::order::sympy_args;

mod logarithms;
mod multinomial;
mod powers;
mod products;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Hint {
    /// `basic`: only user classes have `_eval_expand_basic`.
    Basic,
    Complex,
    Log,
    Multinomial,
    Mul,
    PowerBase,
    PowerExp,
    Trig,
}

/// The hints of `expand(deep=True, power_base=True, power_exp=True,
/// mul=True, log=True, multinomial=True, basic=True, **hints)`; `complex`
/// is the only optional hint bela implements so far.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Hints {
    pub deep: bool,
    pub power_base: bool,
    pub power_exp: bool,
    pub mul: bool,
    pub log: bool,
    pub multinomial: bool,
    pub basic: bool,
    pub complex: bool,
    pub trig: bool,
    /// `force`: expand regardless of the assumptions.
    pub force: bool,
    /// `factor`: write integer logs over their prime factors.
    pub factor: bool,
}

impl Default for Hints {
    fn default() -> Self {
        Hints {
            deep: true,
            power_base: true,
            power_exp: true,
            mul: true,
            log: true,
            multinomial: true,
            basic: true,
            complex: false,
            trig: false,
            force: false,
            factor: false,
        }
    }
}

thread_local! {
    /// `expand(e, **hints)` of compound expressions.
    static EXPANDED: super::memo::Memo<Hints, Expr> = Default::default();
}

/// The nodes one hint visits before it looks up what it did to others.
const FREE_VISITS: u32 = 48;

/// What one hint did to the nodes of an expression, and whether it did
/// anything.
#[derive(Default)]
struct HintMemo {
    known: ExprMap<(Expr, bool)>,
    visits: u32,
}

thread_local! {
    /// The same from one call to the next, for large expressions: those that
    /// are built up in steps are expanded at each step.
    static HINTED: super::memo::Memo<(Hint, Hints), (Expr, bool)> = Default::default();
}

/// Empty the `expand` memo.
pub(super) fn clear_memo() {
    super::memo::clear(&EXPANDED);
    super::memo::clear(&HINTED);
}

impl Context {
    /// `e.expand()`.
    pub fn expand(&self, e: &Expr) -> crate::Result<Expr> {
        if !self.owns(e) {
            return Err(crate::Error::ContextMismatch);
        }
        self.raising_eval_error(|| self.expand_(e))
    }

    /// `e.expand(**hints)`.
    pub fn expand_hints(&self, e: &Expr, h: &Hints) -> crate::Result<Expr> {
        if !self.owns(e) {
            return Err(crate::Error::ContextMismatch);
        }
        self.raising_eval_error(|| self.expand_with(e, h))
    }

    /// Runs `f`, raising the error a function's `eval` raised in it (an
    /// expanded `Max(Heaviside(x) + 3 + 4*I, 0)` is not comparable).
    fn raising_eval_error(&self, f: impl FnOnce() -> Expr) -> crate::Result<Expr> {
        let _ = super::func::take_eval_error();
        let r = f();
        match super::func::take_eval_error() {
            Some(e) => {
                let _ = super::take_deferred_error();
                Err(e)
            }
            None => Ok(r),
        }
    }

    /// `e.expand()` inside an algorithm: an error a function's `eval`
    /// raises while rebuilding is raised here, as SymPy's `expand` does
    /// (`Max(0, nan)` from expanding `Max(0, oo*(x - 1))`), unless one was
    /// already pending for the caller.
    pub fn expand_raising(&self, e: &Expr) -> crate::Result<Expr> {
        if super::func::eval_error_pending() {
            return Ok(self.expand_(e));
        }
        self.raising_eval_error(|| self.expand_(e))
    }

    pub fn expand_(&self, e: &Expr) -> Expr {
        self.expand_with(e, &Hints::default())
    }

    pub fn expand_with(&self, e: &Expr, h: &Hints) -> Expr {
        // The solvers and the polynomial constructors expand the same
        // expressions again and again.
        if e.args().is_empty() {
            return self.expand_with_uncached(e, h);
        }
        super::memo::memoized(&EXPANDED, 8192, self, e, *h, || {
            self.expand_with_uncached(e, h)
        })
    }

    fn expand_with_uncached(&self, e: &Expr, h: &Hints) -> Expr {
        let r = self.expand_with_custom(e, h, &[], &mut |_, x| Ok(x.clone()));
        r.expect("no custom hints")
    }

    /// [`Self::expand_with_custom`] raising the error a function's `eval`
    /// raised in it, as [`Self::expand_hints`] does.
    pub fn expand_hints_custom(
        &self,
        e: &Expr,
        h: &Hints,
        custom: &[&str],
        apply: &mut dyn FnMut(&str, &Expr) -> crate::Result<Expr>,
    ) -> crate::Result<Expr> {
        if !self.owns(e) {
            return Err(crate::Error::ContextMismatch);
        }
        let _ = super::func::take_eval_error();
        let r = self.expand_with_custom(e, h, custom, apply);
        match super::func::take_eval_error() {
            Some(err) => {
                let _ = super::take_deferred_error();
                Err(err)
            }
            None => r,
        }
    }

    /// `e.expand(**hints)` with the custom hints `custom` (names, as
    /// `commutator`) applied by `apply(name, expr)` at their places among
    /// the standard ones: each hint once in sorted order, with `mul`
    /// sorted as "mulz", then `multinomial`, `mul` and `log` again until
    /// nothing changes (`Expr.expand`).
    pub(crate) fn expand_with_custom(
        &self,
        e: &Expr,
        h: &Hints,
        custom: &[&str],
        apply: &mut dyn FnMut(&str, &Expr) -> crate::Result<Expr>,
    ) -> crate::Result<Expr> {
        let mut expr = e.clone();
        // Only Sum and Integral have an `_eval_expand_basic` (`basic` does
        // nothing for bela's other classes).
        let basic = h.basic
            && crate::traverse::post_order(std::slice::from_ref(e))
                .iter()
                .any(|n| super::concrete::is_sum(n) || crate::integration::is_integral(n));
        let mut order: Vec<(&str, Option<Hint>)> = [
            ((h.basic && e.has_opaque()) || basic, "basic", Hint::Basic),
            (h.complex, "complex", Hint::Complex),
            (h.log, "log", Hint::Log),
            (h.multinomial, "multinomial", Hint::Multinomial),
            (h.mul, "mulz", Hint::Mul),
            (h.power_base, "power_base", Hint::PowerBase),
            (h.power_exp, "power_exp", Hint::PowerExp),
            (h.trig, "trig", Hint::Trig),
        ]
        .into_iter()
        .filter(|(on, ..)| *on)
        .map(|(_, name, hint)| (name, Some(hint)))
        .chain(custom.iter().map(|&name| (name, None)))
        .collect();
        order.sort_by(|a, b| a.0.cmp(b.0));
        for (name, hint) in order {
            expr = match hint {
                Some(hint) => self.expand_hint_h(&expr, hint, h),
                None => apply(name, &expr)?,
            };
        }
        loop {
            let was = expr.clone();
            for (on, hint) in [
                (h.multinomial, Hint::Multinomial),
                (h.mul, Hint::Mul),
                (h.log, Hint::Log),
            ] {
                if on {
                    expr = self.expand_hint_h(&expr, hint, h);
                }
            }
            if expr == was {
                return Ok(expr);
            }
        }
    }

    /// `expand_mul(e)`: only the `mul` hint, deep, repeated (as
    /// `Expr.expand` does) until nothing changes.
    pub fn expand_mul_deep(&self, e: &Expr) -> Expr {
        self.expand_with(e, &Self::only_hint(true, false))
    }

    /// `expand_multinomial(e)`: only the `multinomial` hint, repeated.
    pub fn expand_multinomial(&self, e: &Expr) -> Expr {
        self.expand_with(e, &Self::only_hint(false, true))
    }

    /// The hints of `expand(mul=mul, multinomial=multinomial)` with every
    /// other hint off.
    fn only_hint(mul: bool, multinomial: bool) -> Hints {
        Hints {
            deep: true,
            power_base: false,
            power_exp: false,
            mul,
            log: false,
            multinomial,
            basic: false,
            complex: false,
            trig: false,
            force: false,
            factor: false,
        }
    }

    /// `Expr._expand_hint(expr, hint, deep=hints.deep, **hints)`.
    fn expand_hint_h(&self, e: &Expr, hint: Hint, hints: &Hints) -> Expr {
        let mut memo = HintMemo::default();
        if !hints.deep {
            // Only the top node; nested calls are always deep.
            return match self.expand_method(e, hint, hints) {
                Some(new) => new,
                None => e.clone(),
            };
        }
        self.expand_hint_rec(e, hint, hints, &mut memo).0
    }

    fn expand_hint_rec(
        &self,
        e: &Expr,
        hint: Hint,
        hints: &Hints,
        memo: &mut HintMemo,
    ) -> (Expr, bool) {
        crate::recursion::nested_or(
            || (e.clone(), false),
            || {
                if e.args().is_empty() {
                    return self.expand_hint_guarded(e, hint, hints, memo);
                }
                if memo.visits < FREE_VISITS {
                    memo.visits += 1;
                    return self.expand_hint_guarded(e, hint, hints, memo);
                }
                if let Some(r) = memo.known.get(e) {
                    return r.clone();
                }
                let dummies = crate::expr::dummy_count();
                super::memo::memoized_if(
                    &HINTED,
                    1 << 14,
                    self,
                    e,
                    (hint, *hints),
                    || self.expand_hint_guarded(e, hint, hints, memo),
                    |_| crate::expr::dummy_count() == dummies,
                )
            },
        )
    }

    fn expand_hint_guarded(
        &self,
        e: &Expr,
        hint: Hint,
        hints: &Hints,
        memo: &mut HintMemo,
    ) -> (Expr, bool) {
        if let Some(r) = memo.known.get(e) {
            return r.clone();
        }
        let mut hit = false;
        let mut expr = e.clone();
        // `not expr.is_Atom`: a random symbol's space is not expanded, nor is
        // the polynomial of a root: its symbol stands for nothing outside.
        if !e.args().is_empty()
            && !crate::ext::operations::is_random_symbol(e)
            && !matches!(e.node(), Node::Compound(crate::expr::Compound::CRootOf, _))
        {
            let mut sargs = Vec::with_capacity(e.args().len());
            for a in sympy_args(e) {
                let (na, h) = self.expand_hint_rec(&a, hint, hints, memo);
                hit |= h;
                sargs.push(na);
            }
            if hit {
                expr = self.rebuild_or_defer(e.node(), sargs);
            }
        }
        let result = match self.expand_method(&expr, hint, hints) {
            Some(new) if new != expr => (new, true),
            _ => (expr, hit),
        };
        memo.known.insert(e.clone(), result.clone());
        result
    }

    /// The class's `_eval_expand_<hint>` method, if it has one.
    fn expand_method(&self, e: &Expr, hint: Hint, hints: &Hints) -> Option<Expr> {
        // A subclass of a built-in function: its base's method (whose
        // results name the base's classes, as SymPy's do).
        if let Some(b) = self.as_base(e) {
            return self.expand_method(&b, hint, hints);
        }
        match (e.node(), hint) {
            (Node::Opaque(c, _), _) => {
                use crate::opaque::hooks;
                let (bit, name) = match hint {
                    Hint::Basic => (hooks::EXPAND_BASIC, "basic"),
                    Hint::Complex => (hooks::EXPAND_COMPLEX, "complex"),
                    Hint::Log => (hooks::EXPAND_LOG, "log"),
                    Hint::Multinomial => (hooks::EXPAND_MULTINOMIAL, "multinomial"),
                    Hint::Mul => (hooks::EXPAND_MUL, "mul"),
                    Hint::PowerBase => (hooks::EXPAND_POWER_BASE, "power_base"),
                    Hint::PowerExp => (hooks::EXPAND_POWER_EXP, "power_exp"),
                    Hint::Trig => (hooks::EXPAND_TRIG, "trig"),
                };
                if c.has(bit) {
                    return c.def().expand(e, name).filter(|r| self.owns(r));
                }
                if let Some(native) = crate::opaque::native_assoc(e) {
                    return self
                        .expand_method(&native, hint, hints)
                        .filter(|result| *result != native);
                }
                if hint == Hint::Complex && c.is_expr() {
                    // Expr._eval_expand_complex
                    let (r, i) = self
                        .as_real_imag_h(e, true, None, Some(hints))
                        .unwrap_or_else(|| (self.re_(e), self.im_(e)));
                    return Some(self.add_(vec![r, self.mul_(vec![self.imaginary_unit(), i])]));
                }
                None
            }
            // `Expr._eval_expand_complex`: every Expr has it.
            // Only `Expr`s: an `ExprCondPair`, `Tuple`, set or Boolean keeps
            // itself (its arguments are still expanded).
            (_, Hint::Complex) if !super::logic::is_expr(e) => None,
            (_, Hint::Complex) => {
                let (r, i) = self
                    .as_real_imag_h(e, true, None, Some(hints))
                    .unwrap_or_else(|| (self.re_(e), self.im_(e)));
                Some(self.add_(vec![r, self.mul_(vec![self.imaginary_unit(), i])]))
            }
            (
                Node::Compound(
                    crate::expr::Compound::Sum
                    | crate::expr::Compound::Integral
                    | crate::expr::Compound::NonElementaryIntegral,
                    _,
                ),
                Hint::Basic,
            ) => Some(self.sum_expand_basic(e, hints)),
            (_, Hint::Basic) => None,
            // A monomial in symbols, such as the terms an expansion
            // revisits: `fraction` keeps every factor in the numerator and
            // their product is the term itself, with no sums to distribute.
            (Node::Mul(_), Hint::Mul) if is_symbol_monomial(e) => Some(e.clone()),
            (Node::Mul(_), Hint::Mul) => Some(self.expand_mul_method(e)),
            (Node::Pow([b, x]), Hint::Multinomial) => {
                Some(self.expand_multinomial_method_f(e, b, x, hints.force))
            }
            (Node::Pow([b, x]), Hint::PowerBase) => {
                if let Node::Mul(_) = b.node() {
                    Some(self.expand_power_base_f(b, x, hints.force))
                } else {
                    Some(e.clone())
                }
            }
            (Node::Pow([b, x]), Hint::PowerExp) => {
                Some(self.expand_power_exp(e, b, x, hints.force))
            }
            (Node::Func(Func::Exp, a), Hint::PowerExp) => {
                // Only a commutative sum: exp(A + B) != exp(A)*exp(B).
                if matches!(a[0].node(), Node::Add(_)) && crate::assume::commutes(&a[0]) {
                    let fs = sympy_args(&a[0])
                        .into_iter()
                        .map(|t| self.func_(Func::Exp, vec![t]))
                        .collect();
                    Some(self.mul_(fs))
                } else if let Node::Compound(crate::expr::Compound::Sum, s) = a[0].node()
                    && crate::assume::commutes(&a[0])
                {
                    // Product(self.func(arg.function), *arg.limits)
                    let f = self.func_(Func::Exp, vec![s[0].clone()]);
                    self.limits_new_(crate::expr::Compound::Product, &f, s[1..].to_vec(), 1)
                        .ok()
                } else {
                    Some(self.func_(Func::Exp, vec![a[0].clone()]))
                }
            }
            // ExpBase._eval_expand_power_exp of exp_polar
            (Node::Func(Func::ExpPolar, a), Hint::PowerExp) => {
                if matches!(a[0].node(), Node::Add(_)) && crate::assume::commutes(&a[0]) {
                    let fs = sympy_args(&a[0])
                        .into_iter()
                        .map(|t| self.func_(Func::ExpPolar, vec![t]))
                        .collect();
                    Some(self.mul_(fs))
                } else if let Node::Compound(crate::expr::Compound::Sum, s) = a[0].node()
                    && crate::assume::commutes(&a[0])
                {
                    let f = self.func_(Func::ExpPolar, vec![s[0].clone()]);
                    self.limits_new_(crate::expr::Compound::Product, &f, s[1..].to_vec(), 1)
                        .ok()
                } else {
                    Some(self.func_(Func::ExpPolar, vec![a[0].clone()]))
                }
            }
            (Node::Func(Func::Log, a), Hint::Log) if a.len() == 2 => {
                // expand_log(self.func(*self.args), deep=deep, force=force)
                let l = self.eval_log_base(&a[0], &a[1]);
                self.expand_log_full(&l, hints.deep, hints.force, false)
                    .ok()
            }
            (Node::Func(Func::Log, a), Hint::Log) => Some(self.expand_log_method(&a[0], hints)),
            (Node::Func(f, a), Hint::Trig) if a.len() == 1 => {
                Some(self.expand_trig_func(*f, &a[0], hints))
            }
            _ => None,
        }
    }
}

/// Whether `e` is an evaluated product of an optional integer coefficient
/// (not 0 or 1) and powers (integer exponents of at least 1) of distinct
/// commuting plain symbols.
fn is_symbol_monomial(e: &Expr) -> bool {
    if e.is_ordered() || e.args().len() > 8 {
        return false;
    }
    let plain = |b: &Expr| {
        matches!(b.node(), Node::Symbol(s) if s.subclass().is_none() && !s.is_wild())
            && !b.maybe_nc()
    };
    let mut numbers = 0;
    let mut bases: Vec<&Expr> = Vec::with_capacity(e.args().len());
    for f in e.args() {
        let base = match f.node() {
            Node::Number(Number::Integer(i)) => {
                numbers += 1;
                if numbers > 1 || i.is_zero() || i.is_one() {
                    return false;
                }
                continue;
            }
            Node::Pow([b, x]) => match x.node() {
                Node::Number(Number::Integer(k)) if *k > Integer::ONE => b,
                _ => return false,
            },
            _ => f,
        };
        if !plain(base) || bases.contains(&base) {
            return false;
        }
        bases.push(base);
    }
    bases.len() + numbers >= 2
}

fn rational(e: &Expr) -> Option<Number> {
    e.as_number().filter(|n| n.is_exact()).cloned()
}

/// `Add._all_nonneg_or_nonppos`.
fn all_nonneg_or_nonpos(e: &Expr) -> bool {
    let (mut nn, mut np) = (false, false);
    for a in sympy_args(e) {
        let f = facts(&a);
        if f.nonnegative() == Some(true) {
            if np {
                return false;
            }
            nn = true;
        } else if f.nonpositive() == Some(true) {
            if nn {
                return false;
            }
            np = true;
        } else {
            return false;
        }
    }
    true
}

impl Context {
    /// `expand_log(expr, deep, force, factor)` from sympy/core/function.py,
    /// with its `_handleMul` step for `log(b**a*c)/log(b)`.
    pub fn expand_log_full(
        &self,
        e: &Expr,
        deep: bool,
        force: bool,
        factor: bool,
    ) -> crate::Result<Expr> {
        self.check_owned(e)?;
        let mut expr = e.clone();
        if !factor {
            let is_log_of_rational = |i: &Expr| {
                matches!(i.node(), Node::Func(Func::Log, a)
                    if matches!(a[0].as_number(), Some(Number::Integer(_) | Number::Rational(_))))
            };
            let pred = |x: &Expr| {
                matches!(x.node(), Node::Mul(_)) && {
                    let (n, d) = self.as_numer_denom(x);
                    [n, d]
                        .iter()
                        .all(|j| self.make_mul_args(j).iter().any(is_log_of_rational))
                }
            };
            expr = self.replace_bottom_up(&expr, &mut |x| {
                if !pred(x) {
                    return Ok(None);
                }
                Ok(Some(self.expand_log_handle_mul(x, deep, force)?))
            })?;
        }
        let h = Hints {
            deep,
            power_base: false,
            power_exp: false,
            mul: false,
            log: true,
            multinomial: false,
            basic: false,
            complex: false,
            trig: false,
            force,
            factor,
        };
        Ok(self.expand_with(&expr, &h))
    }
}

/// The keys of SymPy's `multinomial_coefficients(m, n)` in its dict's
/// insertion order: `binomial_coefficients` for two terms, the co-lex
/// enumeration otherwise (its iterator form when `m >= 2*n > 2`).
fn multinomial_order(m: usize, n: u32) -> Vec<Vec<u32>> {
    let mut out: Vec<Vec<u32>> = Vec::new();
    let push = |out: &mut Vec<Vec<u32>>, t: Vec<u32>| {
        if !out.contains(&t) {
            out.push(t);
        }
    };
    if m == 0 {
        return if n == 0 { vec![vec![]] } else { vec![] };
    }
    if m == 2 {
        push(&mut out, vec![0, n]);
        push(&mut out, vec![n, 0]);
        for k in 1..=n / 2 {
            push(&mut out, vec![k, n - k]);
            push(&mut out, vec![n - k, k]);
        }
        return out;
    }
    // Both the dict and the iterator enumerate in the same co-lex order.
    let mut t = vec![0u32; m];
    t[0] = n;
    out.push(t.clone());
    let mut j = if n > 0 { 0 } else { m };
    while j + 1 < m {
        let tj = t[j];
        if j > 0 {
            t[j] = 0;
            t[0] = tj;
        }
        if tj > 1 {
            t[j + 1] += 1;
            j = 0;
        } else {
            j += 1;
            t[j] += 1;
        }
        t[0] -= 1;
        out.push(t.clone());
    }
    out
}
