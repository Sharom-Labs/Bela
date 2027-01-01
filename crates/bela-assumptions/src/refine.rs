//! `sympy/assumptions/refine.py`: simplify an expression using
//! assumptions, with the `_eval_refine` methods of `Symbol`, `Pow`,
//! `exp` and `Boolean`, and the handlers for `Abs`, `Pow`, `atan2`, `re`,
//! `im`, `arg` and `sign`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::OnceLock;

use super::ask::Asker;
use crate::Result;
use crate::assume::{fuzzy_not, is_number};
use crate::build::binder::Opened;
use crate::build::logic::{is_boolean, is_expr};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::predicate::Pred;

/// `e._eval_refine(assumptions)` for instances of user classes: `None`
/// when the class has no such method or it returns None.
pub type RefineHook = dyn Fn(&Expr, &Expr) -> Result<Option<Expr>> + Send + Sync;

static REFINE_HOOK: OnceLock<Box<RefineHook>> = OnceLock::new();

thread_local! {
    static COMPLEX_EXPANSIONS: RefCell<Vec<(usize, usize, bool)>> = const { RefCell::new(Vec::new()) };
    /// How often [`ComplexExpansion::enter`] stopped a refinement. The result
    /// then depends on what it is part of.
    static STOPPED: Cell<u64> = const { Cell::new(0) };
}

/// An expansion currently being refined by one immutable Asker. Node identity
/// distinguishes equal expressions with different presentation or held state.
struct ComplexExpansion;

impl ComplexExpansion {
    /// `None` when this expansion is already being refined: `re` and `im`
    /// of one expression can expand into each other.
    fn enter(asker: &Asker<'_>, expression: &Expr, real: bool) -> Option<Self> {
        let key = (std::ptr::from_ref(asker) as usize, expression.id(), real);
        COMPLEX_EXPANSIONS.with_borrow_mut(|active| {
            if active.contains(&key) {
                STOPPED.set(STOPPED.get() + 1);
                return None;
            }
            active.push(key);
            Some(Self)
        })
    }
}

impl Drop for ComplexExpansion {
    fn drop(&mut self) {
        COMPLEX_EXPANSIONS.with_borrow_mut(|active| {
            active.pop();
        });
    }
}

/// Install the hook for the `_eval_refine` of user classes (once, by the
/// bindings).
pub fn set_refine_hook(hook: Box<RefineHook>) {
    let _ = REFINE_HOOK.set(hook);
}

/// Whether the node has no arguments (`expr.is_Atom`).
fn is_atom(e: &Expr) -> bool {
    match e.node() {
        Node::Compound(Compound::Predicate(_), _) => true,
        _ => e.args().is_empty(),
    }
}

/// A single public refinement helper, without recursive `refine` traversal.
#[derive(Clone, Copy, Debug)]
pub enum Refinement {
    Abs,
    Pow,
    Atan2,
    Re,
    Im,
    Arg,
    Sign,
    MatrixElement,
    MatMul,
    Inverse,
    Transpose,
    Determinant,
}

impl Asker<'_> {
    fn yes(&self, p: &Expr) -> Result<bool> {
        Ok(self.ask(p)? == Some(true))
    }

    fn is(&self, p: Pred, e: &Expr) -> Result<bool> {
        Ok(self.askp(p, e)? == Some(true))
    }

    /// `refine(expr, assumptions)`. Guarded: a handler can rewrite an
    /// expression into one containing it again (`refine_im` of
    /// `im(besseli(x, -1))` expands to its own `im` part), where SymPy
    /// recurses until `RecursionError`; a SymPy level is two or more
    /// Python frames.
    pub fn refine(&self, e: &Expr) -> Result<Expr> {
        if let Some(done) = self.refined.borrow_mut().get(e) {
            return Ok(done);
        }
        let (dummies, stopped) = (crate::expr::dummy_count(), STOPPED.get());
        let new = crate::recursion::nested_n(2, || self.refine_level(e))??;
        if STOPPED.get() == stopped {
            self.refined.borrow_mut().keep_pure(e, &new, dummies);
        }
        Ok(new)
    }

    fn refine_level(&self, e: &Expr) -> Result<Expr> {
        // Facts name free symbols; a binder's variable is a different
        // variable that happens to share the name. Refine inside a binder
        // with dummies (that keep the declared facts) for its variables.
        if !is_atom(e)
            && let Some(opened) = Opened::open_hidden(e)?
        {
            let parts = opened
                .places()
                .map(|(part, variable)| {
                    if variable {
                        Ok(part)
                    } else {
                        self.refine(&part)
                    }
                })
                .collect::<Result<_>>()?;
            return self.refine_head(opened.close(parts, &ExprMap::default())?);
        }
        self.refine_node(e)
    }

    fn refine_node(&self, e: &Expr) -> Result<Expr> {
        let c = self.ctx;
        let mut expr = e.clone();
        if !is_atom(&expr) {
            let mut args = vec![];
            for a in expr.args() {
                args.push(self.refine(a)?);
            }
            if args.as_slice() != expr.args() {
                expr = c.rebuild(expr.node(), args)?;
            }
        }
        self.refine_head(expr)
    }

    /// The refinement of `expr`, whose arguments are refined.
    fn refine_head(&self, expr: Expr) -> Result<Expr> {
        if let Some(r) = self.eval_refine(&expr)? {
            return Ok(r);
        }
        let Some(new) = self.refine_handler(&expr)? else {
            return Ok(expr);
        };
        if new == expr {
            return Ok(expr);
        }
        if !is_expr(&new) {
            return Ok(new);
        }
        self.refine(&new)
    }

    /// `expr._eval_refine(assumptions)`.
    fn eval_refine(&self, e: &Expr) -> Result<Option<Expr>> {
        let c = self.ctx;
        match e.node() {
            Node::Symbol(_) => Ok(Some(e.clone())),
            Node::Compound(Compound::Predicate(_) | Compound::UndefinedPredicate, _) => {
                Ok(Some(e.clone()))
            }
            Node::Pow(_) => {
                let (b, x) = c.as_base_exp(e);
                // The sign of a real number is known; `refine_pow` takes it,
                // and the two would undo each other.
                if is_number(&b) && self.is(Pred::Real, &b)? {
                    return Ok(None);
                }
                if self.is(Pred::Integer, &x)? && c.could_extract_minus_sign(&b) {
                    let nb = c.neg_(&b);
                    if self.is(Pred::Even, &x)? {
                        return Ok(Some(c.pow_(&nb, &x)));
                    } else if self.is(Pred::Odd, &x)? {
                        return Ok(Some(c.neg_(&c.pow_(&nb, &x))));
                    }
                }
                Ok(None)
            }
            Node::Func(Func::Exp, a) => self.refine_exp(&a[0]),
            // A user class (a `Basic` subclass, or a `Function` subclass
            // that may define `_eval_refine`).
            Node::Opaque(..) | Node::Apply(..) if !matches!(e.node(), Node::Apply(h, _) if h.is_undefined()) => {
                match REFINE_HOOK.get() {
                    Some(h) => h(e, &self.assumptions),
                    None => Ok(None),
                }
            }
            _ if is_boolean(e) && !matches!(e.node(), Node::Opaque(..)) => {
                Ok(self.ask(e)?.map(|v| c.boolean(v)))
            }
            _ => Ok(None),
        }
    }

    /// `exp._eval_refine`.
    fn refine_exp(&self, arg: &Expr) -> Result<Option<Expr>> {
        let c = self.ctx;
        if !matches!(arg.node(), Node::Mul(_)) {
            return Ok(None);
        }
        let i = c.special(Special::ImaginaryUnit);
        let ioo = c.mul_(vec![i.clone(), c.special(Special::Infinity)]);
        if *arg == ioo || *arg == c.neg_(&ioo) {
            return Ok(Some(c.special(Special::NaN)));
        }
        let ipi = c.mul_(vec![c.special(Special::Pi), i.clone()]);
        let Some(coeff) = c.extract_multiplicatively(arg, &ipi) else {
            return Ok(None);
        };
        if coeff.is_zero() || contains(&coeff, &ipi) {
            return Ok(None);
        }
        let half = c.rational(1, 2)?;
        let two_coeff = c.mul_(vec![c.int(2), coeff.clone()]);
        if self.ask_plain(&c.q(Pred::Integer, &[two_coeff]))? == Some(true) {
            let ch = c.add_(vec![coeff.clone(), half]);
            if self.ask_plain(&c.q(Pred::Even, std::slice::from_ref(&coeff)))? == Some(true) {
                return Ok(Some(c.int(1)));
            } else if self.ask_plain(&c.q(Pred::Odd, std::slice::from_ref(&coeff)))? == Some(true) {
                return Ok(Some(c.int(-1)));
            } else if self.ask_plain(&c.q(Pred::Even, std::slice::from_ref(&ch)))? == Some(true) {
                return Ok(Some(c.neg_(&i)));
            } else if self.ask_plain(&c.q(Pred::Odd, std::slice::from_ref(&ch)))? == Some(true) {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    /// The `handlers_dict` entry for the class of `e`.
    fn refine_handler(&self, e: &Expr) -> Result<Option<Expr>> {
        match e.node() {
            Node::Func(Func::Abs, a) => self.refine_abs(&a[0]),
            Node::Pow([b, x]) => self.refine_pow(e, b, x),
            Node::Func(Func::Atan2, a) => self.refine_atan2(e, &a[0], &a[1]).map(Some),
            Node::Func(Func::Re, a) => self.refine_re(e, &a[0], true),
            Node::Func(Func::Im, a) => self.refine_re(e, &a[0], false),
            Node::Func(Func::Arg, a) => self.refine_arg(&a[0]),
            Node::Func(Func::Sign, a) => self.refine_sign(e, &a[0]).map(Some),
            _ if bela_matrices::expressions::class(e).is_some() => self.refine_matrix(e),
            _ => Ok(None),
        }
    }

    /// `refine_abs`.
    fn refine_abs(&self, arg: &Expr) -> Result<Option<Expr>> {
        let c = self.ctx;
        if self.is(Pred::Real, arg)? && fuzzy_not(self.askp(Pred::Negative, arg)?) == Some(true) {
            // if it's nonnegative
            return Ok(Some(arg.clone()));
        }
        if self.is(Pred::Negative, arg)? {
            return Ok(Some(c.neg_(arg)));
        }
        if matches!(arg.node(), Node::Mul(_)) {
            let mut non_abs = vec![];
            let mut in_abs = vec![];
            for a in crate::order::sympy_args(arg) {
                let r = self.refine(&c.func_(Func::Abs, vec![a]))?;
                match r.node() {
                    Node::Func(Func::Abs, x) => in_abs.push(x[0].clone()),
                    _ => non_abs.push(r),
                }
            }
            let inner = c.func_(Func::Abs, vec![c.mul_(in_abs)]);
            return Ok(Some(c.mul_(vec![c.mul_(non_abs), inner])));
        }
        Ok(None)
    }

    /// `refine_Pow`.
    fn refine_pow(&self, e: &Expr, b: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let c = self.ctx;
        if let Node::Func(Func::Abs, a) = b.node() {
            if self.is(Pred::Even, x)? {
                if self.is(Pred::Real, &a[0])? {
                    return Ok(Some(c.pow_(&a[0], x)));
                }
                if self.is(Pred::Imaginary, &a[0])? {
                    // z = I*r, r real: |z|^(2k) = (-1)^k*z^(2k).
                    // Evenness is essential; do not flatten arbitrary powers.
                    let half = c.mul_(vec![x.clone(), c.rational(1, 2)?]);
                    let sign = c.pow_(&c.integer(-1), &half);
                    return Ok(Some(c.mul_(vec![sign, c.pow_(&a[0], x)])));
                }
            }
        }
        if !self.is(Pred::Real, b)? {
            return Ok(None);
        }
        if is_number(b) {
            if self.is(Pred::Even, x)? {
                return Ok(Some(c.pow_(&c.func_(Func::Abs, vec![b.clone()]), x)));
            }
            if self.is(Pred::Odd, x)? {
                let s = c.func_(Func::Sign, vec![b.clone()]);
                let p = c.pow_(&c.func_(Func::Abs, vec![b.clone()]), x);
                return Ok(Some(c.mul_(vec![s, p])));
            }
        }
        if matches!(
            x.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        ) {
            if let Node::Pow([bb, be]) = b.node()
                && (self.is(Pred::Positive, bb)? && self.is(Pred::Real, be)?
                    || self.is(Pred::Real, bb)? && self.is(Pred::Even, be)?)
            {
                // Realness of b alone does not warrant moving an Abs
                // through a principal power: (I*t)^2 and (-t)^3 can be negative.
                let ab = c.func_(Func::Abs, vec![bb.clone()]);
                return Ok(Some(c.pow_(&ab, &c.mul_(vec![be.clone(), x.clone()]))));
            }
        }
        if !b.as_number().is_some_and(|n| *n == Number::int(-1))
            || !matches!(x.node(), Node::Add(_))
        {
            return Ok(None);
        }
        // For powers of (-1) we can remove even terms, pairs of odd terms,
        // and a single odd term + 1; a number N can become mod(N, 2).
        let old = e.clone();
        let mut expr = e.clone();
        let (coeff, terms) = as_coeff_add(c, x);
        let mut terms: BTreeSet<Expr> = terms.into_iter().collect();
        let initial = terms.len();
        let mut even_terms = BTreeSet::new();
        let mut odd_terms = BTreeSet::new();
        for t in &terms {
            if self.is(Pred::Even, t)? {
                even_terms.insert(t.clone());
            } else if self.is(Pred::Odd, t)? {
                odd_terms.insert(t.clone());
            }
        }
        terms.retain(|t| !even_terms.contains(t));
        let new_coeff = if odd_terms.len() % 2 == 1 {
            c.mod_(&c.add_(vec![coeff.clone(), c.int(1)]), &c.int(2))
        } else {
            c.mod_(&coeff, &c.int(2))
        };
        terms.retain(|t| !odd_terms.contains(t));
        if new_coeff != coeff || terms.len() < initial {
            terms.insert(new_coeff);
            expr = c.pow_(b, &c.add_(terms.into_iter().collect()));
        }

        // Handle (-1)**((-1)**n/2 + m/2)
        let ex = match expr.node() {
            Node::Pow([_, ex]) => ex.clone(),
            _ => return Ok(if old != expr { Some(expr) } else { None }),
        };
        let mut e2 = c.mul_(vec![c.int(2), ex]);
        if self.is(Pred::Even, &e2)? && c.could_extract_minus_sign(&e2) {
            e2 = c.mul_(vec![e2, b.clone()]);
        }
        if matches!(e2.node(), Node::Add(_)) {
            let args = crate::order::sympy_args(&e2);
            let i0 = args[0].clone();
            let p = c.add_(args[1..].to_vec());
            if let Node::Pow([pb, px]) = p.node() {
                if pb.as_number().is_some_and(|n| *n == Number::int(-1))
                    && self.is(Pred::Integer, px)?
                {
                    let i = c.div_(&c.add_(vec![i0, c.int(1)]), &c.int(2));
                    if self.is(Pred::Even, &i)? {
                        return Ok(Some(c.pow_(b, px)));
                    } else if self.is(Pred::Odd, &i)? {
                        return Ok(Some(c.pow_(b, &c.add_(vec![px.clone(), c.int(1)]))));
                    } else {
                        return Ok(Some(c.pow_(b, &c.add_(vec![px.clone(), i]))));
                    }
                }
            }
        }
        Ok(if old != expr { Some(expr) } else { None })
    }

    /// `refine_atan2`.
    fn refine_atan2(&self, e: &Expr, y: &Expr, x: &Expr) -> Result<Expr> {
        let c = self.ctx;
        let both = |p: Pred, q: Pred| -> Result<bool> {
            self.yes(&c.and_or(true, vec![self.q(p, y), self.q(q, x)])?)
        };
        let atan = || c.func_(Func::Atan, vec![c.div_(y, x)]);
        let pi = c.special(Special::Pi);
        Ok(if both(Pred::Real, Pred::Positive)? {
            atan()
        } else if both(Pred::Negative, Pred::Negative)? {
            c.sub_(&atan(), &pi)
        } else if both(Pred::Positive, Pred::Negative)? {
            c.add_(vec![atan(), pi])
        } else if both(Pred::Zero, Pred::Negative)? {
            pi
        } else if both(Pred::Positive, Pred::Zero)? {
            c.div_(&pi, &c.int(2))
        } else if both(Pred::Negative, Pred::Zero)? {
            c.neg_(&c.div_(&pi, &c.int(2)))
        } else if both(Pred::Zero, Pred::Zero)? {
            c.special(Special::NaN)
        } else {
            e.clone()
        })
    }

    /// `refine_re` (`re`) and `refine_im`.
    fn refine_re(&self, e: &Expr, arg: &Expr, re: bool) -> Result<Option<Expr>> {
        let c = self.ctx;
        if self.is(Pred::Real, arg)? {
            return Ok(Some(if re { arg.clone() } else { c.int(0) }));
        }
        if self.is(Pred::Imaginary, arg)? {
            return Ok(Some(if re {
                c.int(0)
            } else {
                c.neg_(&c.mul_(vec![c.special(Special::ImaginaryUnit), arg.clone()]))
            }));
        }
        // _refine_reim
        let hints = crate::Hints {
            complex: true,
            ..Default::default()
        };
        let expanded = c.expand_hints(e, &hints)?;
        if expanded != *e {
            let Some(_expansion) = ComplexExpansion::enter(self, e, re) else {
                return Ok(None);
            };
            let refined = self.refine(&expanded)?;
            if refined != expanded {
                return Ok(Some(refined));
            }
        }
        // Best to leave the expression as is
        Ok(None)
    }

    /// `refine_arg`.
    fn refine_arg(&self, rg: &Expr) -> Result<Option<Expr>> {
        if self.is(Pred::Positive, rg)? {
            return Ok(Some(self.ctx.int(0)));
        }
        if self.is(Pred::Negative, rg)? {
            return Ok(Some(self.ctx.special(Special::Pi)));
        }
        Ok(None)
    }

    /// `refine_sign`.
    fn refine_sign(&self, e: &Expr, arg: &Expr) -> Result<Expr> {
        let c = self.ctx;
        if self.is(Pred::Zero, arg)? {
            return Ok(c.int(0));
        }
        if self.ask_plain(&self.q(Pred::Real, arg))? == Some(true) {
            if self.is(Pred::Positive, arg)? {
                return Ok(c.int(1));
            }
            if self.is(Pred::Negative, arg)? {
                return Ok(c.int(-1));
            }
        }
        if self.ask_plain(&self.q(Pred::Imaginary, arg))? == Some(true) {
            let (_, im) = c.as_real_imag_pub(arg)?;
            let i = c.special(Special::ImaginaryUnit);
            if self.is(Pred::Positive, &im)? {
                return Ok(i);
            }
            if self.is(Pred::Negative, &im)? {
                return Ok(c.neg_(&i));
            }
        }
        Ok(e.clone())
    }
}

/// `e.as_coeff_add()`: a Rational term and the other terms of a sum.
fn as_coeff_add(c: &Context, e: &Expr) -> (Expr, Vec<Expr>) {
    let args = c.make_add_args(e);
    let rational = |x: &Expr| {
        matches!(
            x.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    };
    if rational(&args[0]) {
        return (args[0].clone(), args[1..].to_vec());
    }
    (c.int(0), args)
}

/// Whether `e` has `sub` as a subexpression.
fn contains(e: &Expr, sub: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|x| x == sub)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RefineContext {
    /// Evaluate just the selected SymPy refinement helper.
    fn refine_single(
        &self,
        kind: Refinement,
        e: &Expr,
        assumptions: &Expr,
        global: &[Expr],
    ) -> Result<Option<Expr>>;
    /// `refine(expr, assumptions)`, with `global` the global assumptions.
    fn refine(&self, e: &Expr, assumptions: &Expr, global: &[Expr]) -> Result<Expr>;
}

impl RefineContext for crate::Context {
    fn refine_single(
        &self,
        kind: Refinement,
        e: &Expr,
        assumptions: &Expr,
        global: &[Expr],
    ) -> Result<Option<Expr>> {
        self.check_all([e, assumptions])?;
        let a = Asker {
            ctx: self,
            assumptions: assumptions.clone(),
            global,
            refined: Default::default(),
        };
        let matrix_kind = match kind {
            Refinement::MatMul => Some(bela_matrices::expressions::MatClass::MatMul),
            Refinement::Inverse => Some(bela_matrices::expressions::MatClass::Inverse),
            Refinement::Transpose => Some(bela_matrices::expressions::MatClass::Transpose),
            Refinement::Determinant => Some(bela_matrices::expressions::MatClass::Determinant),
            _ => None,
        };
        if let Some(kind) = matrix_kind {
            return a.refine_matrix_kind(e, kind);
        }
        if matches!(kind, Refinement::MatrixElement) {
            let n = e.args().len();
            if n != 3 {
                return Err(crate::Error::Unpack {
                    expected: 3,
                    got: n,
                });
            }
            return a.refine_matrixelement(e);
        }
        // SymPy's `expr.args`, in its order (`args[0]` of `E/sign(x)` is E).
        let sargs = crate::order::sympy_args(e);
        if matches!(kind, Refinement::Pow) {
            // refine_Pow reads `expr.base` and `expr.exp`: a power, or `exp`.
            let (b, x) = match e.node() {
                Node::Pow([b, x]) => (b.clone(), x.clone()),
                Node::Func(Func::Exp, a) => (self.special(Special::E), a[0].clone()),
                _ => {
                    return Err(crate::Error::Attribute(format!(
                        "'{}' object has no attribute 'base'",
                        crate::order::class_name(e)
                    )));
                }
            };
            return a.refine_pow(e, &b, &x);
        }
        if matches!(kind, Refinement::Atan2) && sargs.len() != 2 {
            // `y, x = expr.args`
            return Err(crate::Error::InvalidArgument(if sargs.len() < 2 {
                format!(
                    "not enough values to unpack (expected 2, got {})",
                    sargs.len()
                )
            } else {
                format!(
                    "too many values to unpack (expected 2, got {})",
                    sargs.len()
                )
            }));
        }
        let x = sargs
            .first()
            .ok_or_else(|| crate::Error::Index("tuple index out of range".into()))?;
        Ok(match kind {
            Refinement::Abs => a.refine_abs(x)?,
            Refinement::Re => a.refine_re(e, x, true)?,
            Refinement::Im => a.refine_re(e, x, false)?,
            Refinement::Arg => a.refine_arg(x)?,
            Refinement::Sign => Some(a.refine_sign(e, x)?),
            Refinement::MatrixElement
            | Refinement::MatMul
            | Refinement::Inverse
            | Refinement::Transpose
            | Refinement::Determinant => unreachable!(),
            Refinement::Pow => unreachable!(),
            Refinement::Atan2 => Some(a.refine_atan2(e, x, &sargs[1])?),
        })
    }
    fn refine(&self, e: &Expr, assumptions: &Expr, global: &[Expr]) -> Result<Expr> {
        self.check_all([e, assumptions])?;
        let a = Asker {
            ctx: self,
            assumptions: assumptions.clone(),
            global,
            refined: Default::default(),
        };
        a.refine(e)
    }
}
