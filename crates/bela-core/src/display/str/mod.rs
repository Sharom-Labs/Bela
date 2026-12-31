//! SymPy's `StrPrinter`: `str(e)` and `sstr(e, **settings)`.
//!
//! The printer walks the tree, tracking SymPy's `_print_level` (floats
//! keep their trailing zeros only at the top level). Each node is offered
//! to the [`StrHook`] first, through which the bindings call a Python
//! subclass's `_print_<Class>` method or a class's `_sympystr`.
//!
//! - [`arith`]: sums, products and powers.
//! - [`compound`]: relationals, logic, sets, containers and calculus.
//!
//! The output follows SymPy 1.14's `sympy/printing/str.py` character for
//! character. Copyright (c) SymPy Development Team, BSD-3-Clause (the
//! printing rules).

mod arith;
mod arrays;
mod categories;
#[cfg(test)]
mod checked_tests;
pub(crate) mod compound;
mod matrix_data;
mod memo;

pub use arrays::array_parts;

use std::borrow::Cow;

use crate::expr::{Expr, Func, Node};
use crate::number::{Integer, Number};
use crate::order::sympy_args;

use super::float::float_str_with;
use super::precedence::precedence;
use super::settings::{StrHook, StrSettings, TermsHook};
use super::strings::py_str_repr;
use super::terms_in_order;

/// Format a hook-free str atom at its actual print level, without setting
/// up a printer or recursion/memo state. Large integers use the same digit
/// limit as the general printer; the host must install its usual scope.
pub fn atom_text<'a>(e: &'a Expr, s: &StrSettings, level: i64) -> Option<Cow<'a, str>> {
    Some(match e.node() {
        Node::Number(Number::Integer(Integer::Small(-1))) => {
            if s.sympy_integers { "S(-1)" } else { "-1" }.into()
        }
        Node::Number(Number::Integer(Integer::Small(0))) => {
            if s.sympy_integers { "S(0)" } else { "0" }.into()
        }
        Node::Number(Number::Integer(Integer::Small(1))) => {
            if s.sympy_integers { "S(1)" } else { "1" }.into()
        }
        Node::Number(Number::Integer(i)) => integer(i, s).into(),
        Node::Number(Number::Rational(r)) => {
            format!("{}/{}", integer(r.numer(), s), r.denom()).into()
        }
        Node::Number(Number::Float(f)) => {
            let strip = s.full_prec.map_or(level > 1, |full| !full);
            float_str_with(f, strip, s.dps, s.min_fixed, s.max_fixed).into()
        }
        Node::Symbol(sym) if sym.subclass().is_none() => {
            if sym.dummy_index().is_none() && !sym.is_wild() && !sym.is_wild_function() {
                sym.name().into()
            } else {
                crate::order::atom_str(e).into()
            }
        }
        _ => return None,
    })
}

/// A default str atom whose formatting cannot reach a host hook or the
/// host's decimal digit limit. Bindings still have to prove that the live
/// printer class and object have not installed a custom method.
pub fn plain_atom(e: &Expr) -> bool {
    match e.node() {
        Node::Number(Number::Integer(Integer::Small(_)) | Number::Float(_)) => true,
        Node::Number(Number::Rational(r)) => {
            matches!(r.numer(), Integer::Small(_)) && matches!(r.denom(), Integer::Small(_))
        }
        Node::Symbol(s) => s.subclass().is_none(),
        _ => false,
    }
}

fn integer(i: &Integer, s: &StrSettings) -> String {
    if s.sympy_integers {
        format!("S({i})")
    } else {
        i.to_string()
    }
}

/// SymPy's `StrPrinter`, with its settings and hooks.
pub struct StrPrinter<'a> {
    /// SymPy's `_print_level`; -1 while a `_print_X` method called
    /// directly prints its own node.
    pub(super) level: i64,
    s: StrSettings,
    hook: Option<StrHook<'a>>,
    /// Don't call the hook for the next node (the method that called back
    /// is printing it, as `super()._print_X(expr)`).
    skip_hook: bool,
    terms_hook: Option<TermsHook<'a>>,
    /// Print the next power as `_print_Pow(expr, rational=True)`.
    rational: bool,
    /// SymPy's `_context['indent_level']`, which the codegen classes'
    /// `_sympystr` indents with.
    pub indent_level: i64,
    error: Option<crate::Error>,
    checking: bool,
    memo: memo::PrintMemo,
    /// Set to print the long texts of subexpressions only once.
    pub(super) long_texts: Option<super::text::LongTexts>,
    pure_hooks: bool,
    source_relations: bool,
}

impl<'a> StrPrinter<'a> {
    pub fn new(s: StrSettings) -> StrPrinter<'a> {
        StrPrinter {
            level: 0,
            s,
            hook: None,
            skip_hook: false,
            terms_hook: None,
            rational: false,
            indent_level: 0,
            error: None,
            checking: false,
            memo: memo::PrintMemo::default(),
            long_texts: None,
            pure_hooks: false,
            source_relations: false,
        }
    }

    /// Keep the original comparison operators and separate conjunction
    /// operands when generating input for a source-language consumer.
    pub fn preserve_source_relations(&mut self) {
        self.source_relations = true;
    }

    /// Every installed host hook promises referential transparency. This
    /// never authorizes a callback on a worker thread.
    pub fn set_pure_hooks(&mut self, pure: bool) {
        self.pure_hooks = pure;
    }

    /// The printer's settings.
    pub fn settings(&self) -> &StrSettings {
        &self.s
    }

    /// Print the next power as `_print_Pow(expr, rational=True)` does (no
    /// `sqrt` forms).
    pub fn set_rational(&mut self, rational: bool) {
        self.rational = rational;
    }

    /// Print through `hook` first (see [`StrHook`]).
    pub fn set_hook(&mut self, hook: StrHook<'a>) {
        self.hook = Some(hook);
    }

    /// Order the terms of sums with `hook` (a printer subclass's own
    /// `_as_ordered_terms`), instead of by the `order` setting.
    pub fn set_terms_hook(&mut self, hook: TermsHook<'a>) {
        self.terms_hook = Some(hook);
    }

    /// `_print(e)` from a method running at `level`; with `skip_root`, the
    /// hook isn't consulted for `e` itself.
    pub fn print_at(&mut self, e: &Expr, level: i64, skip_root: bool) -> String {
        self.level = level;
        self.skip_hook = skip_root;
        let s = self.print(e);
        self.skip_hook = false;
        s
    }

    /// Fallible printing for source-visible calls and constructor protocols.
    /// Diagnostic Rust Display remains available through print_at.
    pub fn print_checked_at(
        &mut self,
        e: &Expr,
        level: i64,
        skip_root: bool,
    ) -> crate::Result<String> {
        self.error = None;
        self.checking = true;
        let text = self.print_at(e, level, skip_root);
        self.checking = false;
        match self.error.take() {
            Some(error) => Err(error),
            None => Ok(text),
        }
    }

    /// `parenthesize(e, prec)` from a method running at `level`.
    pub fn parenthesize_at(&mut self, e: &Expr, prec: u32, level: i64) -> String {
        self.level = level;
        self.parenthesize(e, prec)
    }

    pub fn print(&mut self, e: &Expr) -> String {
        if self.checking && self.error.is_some() {
            return String::new();
        }
        crate::recursion::light_or(String::new, || self.print_guarded(e))
    }

    fn print_guarded(&mut self, e: &Expr) -> String {
        self.level += 1;
        let skip = std::mem::take(&mut self.skip_hook);
        let enabled = self.pure_hooks
            && !skip
            && !self.rational
            && !e.has_impure_opaque()
            && !crate::pure::verifying();
        if !enabled {
            let s = self.print_hooked(e, skip);
            self.level -= 1;
            return s;
        }
        let key = (
            e.clone(),
            self.level,
            self.indent_level,
            self.checking,
            false,
        );
        if let Some(cached) = self.memo.get(&key).cloned() {
            crate::pure::hit();
            if crate::pure::debug() {
                let fresh = crate::pure::verify(|| self.print_hooked(e, false));
                if cached != fresh {
                    self.error = Some(crate::pure::mismatch());
                }
            }
            self.level -= 1;
            return cached;
        }
        let s = self.print_hooked(e, skip);
        if self.error.is_none() {
            self.memo.record(key, &s);
        }
        self.level -= 1;
        s
    }

    fn print_hooked(&mut self, e: &Expr, skip: bool) -> String {
        // A pure _print_Foo may print an otherwise impure Foo. Cache the
        // hook's own answer, NOT native ordering/fact queries around it.
        let enabled = self.pure_hooks && !skip && !self.rational && !crate::pure::verifying();
        let key = enabled.then(|| {
            (
                e.clone(),
                self.level,
                self.indent_level,
                self.checking,
                true,
            )
        });
        if let Some(cached) = key.as_ref().and_then(|key| self.memo.get(key)).cloned() {
            crate::pure::hit();
            if crate::pure::debug() {
                let fresh = crate::pure::verify(|| {
                    let level = self.level.max(0) as u32;
                    self.hook.as_mut().and_then(|h| h(e, level))
                });
                if fresh.as_ref() != Some(&cached) {
                    self.error = Some(crate::pure::mismatch());
                }
            }
            return cached;
        }
        let hooked = if skip {
            None
        } else {
            let level = self.level.max(0) as u32;
            self.hook.as_mut().and_then(|h| h(e, level))
        };
        if let Some(key) = key
            && self.error.is_none()
            && let Some(s) = &hooked
        {
            self.memo.record(key, s);
        }
        hooked.unwrap_or_else(|| self.print_memoized(e))
    }

    /// `print_inner(e)`, reusing the text of a shared sum, product, power
    /// or function printed before (see [`memo`]).
    fn print_memoized(&mut self, e: &Expr) -> String {
        if self.long_texts.is_some() {
            return self.print_apart(e);
        }
        if !matches!(
            e.node(),
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..)
        ) {
            let pure = match e.node() {
                Node::Number(_) | Node::Str(_) | Node::Special(_) => true,
                Node::Symbol(s) => s.subclass().is_none_or(|c| c.is_pure()),
                // An undefined function (`q(t)`); a class may print itself.
                Node::Apply(h, _) => h.def().is_none_or(|d| d.is_pure()),
                Node::Opaque(c, _) => c.is_pure(),
                _ => false,
            };
            if !pure {
                self.memo.impure = true;
            }
            return self.print_inner(e);
        }
        let enabled = self.hook.is_none()
            && self.terms_hook.is_none()
            && !self.rational
            && !crate::pure::verifying();
        let key: memo::Key = (
            e.clone(),
            self.level.min(2),
            self.indent_level,
            self.checking,
            false,
        );
        if enabled
            && self.error.is_none()
            && let Some(s) = self.memo.get(&key)
        {
            let s = s.clone();
            crate::pure::hit();
            if e.needs_host() && crate::pure::debug() {
                let fresh = crate::pure::verify(|| self.print_inner(e));
                if s != fresh {
                    self.error = Some(crate::pure::mismatch());
                }
            }
            return s;
        }
        let outer = std::mem::replace(&mut self.memo.impure, false);
        let s = self.print_inner(e);
        if enabled && !self.memo.impure && self.error.is_none() {
            self.memo.record(key, &s);
        }
        self.memo.impure |= outer;
        s
    }

    /// `_print_Integer`.
    fn integer(&self, i: &Integer) -> String {
        integer(i, &self.s)
    }

    /// The terms of a sum in the printer's order.
    fn terms(&mut self, e: &Expr) -> Vec<Expr> {
        if let Some(h) = self.terms_hook.as_mut() {
            return h(e);
        }
        terms_in_order(e, self.s.order)
    }

    /// `parenthesize(e, level, strict=False)`: parenthesize when
    /// `precedence(e) <= level`.
    pub fn parenthesize(&mut self, e: &Expr, level: u32) -> String {
        let s = self.print(e);
        if precedence(e) <= level {
            format!("({s})")
        } else {
            s
        }
    }

    /// `stringify(args, sep, level)`.
    pub fn stringify(&mut self, args: &[Expr], sep: &str, level: u32) -> String {
        let parts: Vec<String> = args.iter().map(|a| self.parenthesize(a, level)).collect();
        parts.join(sep)
    }

    /// The arguments printed and joined with `", "` (`stringify(args, ", ")`
    /// at level 0, which never parenthesizes).
    pub fn print_args(&mut self, args: &[Expr]) -> String {
        let parts: Vec<String> = args.iter().map(|a| self.print(a)).collect();
        parts.join(", ")
    }

    /// `_print_Tuple`.
    fn print_tuple(&mut self, a: &[Expr]) -> String {
        if a.len() == 1 {
            format!("({},)", self.print(&a[0]))
        } else {
            format!("({})", self.print_args(a))
        }
    }

    pub fn print_inner(&mut self, e: &Expr) -> String {
        if let Some(text) = atom_text(e, &self.s, self.level) {
            return text.into_owned();
        }
        match e.node() {
            Node::Number(_) => unreachable!("numbers are handled by atom_text"),
            Node::Symbol(s) => {
                // A user subclass's `_sympystr`.
                if let Some(c) = s.subclass().filter(|c| c.has(crate::opaque::hooks::STR))
                    && let Some(r) = c.def().str(e)
                {
                    return r;
                }
                crate::order::atom_str(e)
            }
            // `StrReprPrinter._print_Str`, else the name.
            Node::Str(s) if self.s.str_repr => format!("Str({})", py_str_repr(s)),
            Node::Str(_) => crate::order::atom_str(e),
            Node::Special(s) => s.name().to_string(),
            Node::Func(f, _) => {
                let mut a = pargs(e);
                if matches!(f, Func::Min | Func::Max) {
                    // `_print_LatticeOp`: sorted by default_sort_key.
                    crate::order::sort_by_key(&mut a, crate::order::sort_key);
                }
                format!("{}({})", crate::ext::func_name(*f), self.print_args(&a))
            }
            Node::Apply(h, _) => {
                // A Function subclass's `_sympystr`.
                if let Some(s) = h.def().and_then(|d| d.str(e)) {
                    return s;
                }
                format!("{}({})", h.name(), self.print_args(&sympy_args(e)))
            }
            Node::Compound(k, _) if k.is_vector() => self.print_vector(e, *k),
            // An extension class: its printer rules, else the generic form.
            Node::Compound(k @ crate::Compound::Ext(h), a) => {
                if let Some(s) =
                    crate::display::rules::family(h.family).and_then(|r| r.str(self, e))
                {
                    s
                } else {
                    self.print_compound(*k, a)
                }
            }
            // `_print_Poly` of the native poly (`PurePoly` is its subclass).
            Node::Compound(k @ (crate::Compound::Poly | crate::Compound::PurePoly), _) => {
                let ctx = e.context();
                match crate::ext::polys::polys().poly_str(&ctx, e) {
                    Ok(s) => {
                        if *k == crate::Compound::PurePoly {
                            format!("Pure{s}")
                        } else {
                            s
                        }
                    }
                    Err(_) => format!("{}({})", k.name(), self.print_args(e.args())),
                }
            }
            Node::Compound(k, a) => self.print_compound(*k, a),
            Node::Opaque(..)
                if let Some(s) = crate::display::rules::opaque().find_map(|r| r.str(self, e)) =>
            {
                s
            }
            Node::Opaque(c, a) => {
                use crate::opaque::hooks;
                if let Some(s) = self.print_user_class(e) {
                    return s;
                }
                if c.has(hooks::STR)
                    && let Some(s) = c.def().str(e)
                {
                    return s;
                }
                if let Some(text) = categories::native_str(e, &mut |x| self.print(x)) {
                    return text;
                }
                if let Some(native) = crate::opaque::native_assoc(e) {
                    return if crate::opaque::assoc_is_mul(e) == Some(true) {
                        self.print_mul(&native)
                    } else {
                        self.print_add(&native)
                    };
                }
                if let Some(h) = c.def().matrix_class()
                    && let Some(text) =
                        crate::display::rules::family(h.family).and_then(|r| r.str(self, e))
                {
                    return text;
                }
                if c.name() == "ArrayDerivative" {
                    // This opaque shell inherits Derivative's printer:
                    // omit unit counts and retain the Derivative name.
                    return self.print_compound(crate::expr::Compound::Derivative, a);
                }
                let mut a = a.to_vec();
                if c.has(hooks::LATTICE) {
                    // `_print_LatticeOp`: sorted by default_sort_key.
                    crate::order::sort_by_key(&mut a, crate::order::sort_key);
                }
                // `_print_Basic`
                format!("{}({})", c.name(), self.print_args(&a))
            }
            Node::Add(_) => self.print_add(e),
            Node::Mul(_) => self.print_mul(e),
            Node::Pow([b, x]) => self.print_pow(b, x),
        }
    }
}

/// The printed arguments of a function: `Heaviside.pargs` leaves out the
/// default `H0 = 1/2`.
pub fn pargs(e: &Expr) -> Vec<Expr> {
    let mut args = sympy_args(e);
    if let Node::Func(Func::Heaviside, _) = e.node()
        && args.len() == 2
        && matches!(args[1].as_number(), Some(Number::Rational(q))
            if q.numer().is_one() && *q.denom() == Integer::Small(2))
    {
        args.pop();
    }
    args
}
