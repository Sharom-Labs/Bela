//! `powdenest(r, polar=True)` for the results of `hyperexpand`: the free
//! symbols as polar dummies, the numbers lifted (`polarify`), denested,
//! then unpolarified.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;
use crate::traverse::post_order;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandPolarContext {
    /// `powdenest(r, polar=True)`: the free symbols as positive (polar)
    /// dummies while denesting.
    fn hx_powdenest_polar(&self, r: &Expr, ppi: Option<&Expr>) -> Result<Expr>;
}

impl HyperexpandPolarContext for crate::Context {
    fn hx_powdenest_polar(&self, r: &Expr, ppi: Option<&Expr>) -> Result<Expr> {
        // polarify(eq): every free symbol becomes a polar Dummy (without
        // its other assumptions), and the numbers outside sums are lifted:
        // a negative one is |c|*exp_polar(I*pi) (exp_polar(0) is gone by
        // the time powdenest runs). Q stands for exp_polar(I*pi).
        let q = match ppi {
            Some(p) => p.clone(),
            None => self.dummy(Some("exp_polar_pi"), &[], None)?,
        };
        let mut reps: crate::hash::ExprMap<Expr> = crate::hash::ExprMap::default();
        let mut back: crate::hash::ExprMap<Expr> = crate::hash::ExprMap::default();
        for s in self.free_symbols(r) {
            if s == q {
                continue;
            }
            let Node::Symbol(sym) = s.node() else {
                continue;
            };
            let d = self.dummy(Some(sym.name()), &[], None)?;
            reps.insert(s.clone(), d.clone());
            back.insert(d, s);
        }
        let mut polar: crate::hash::ExprSet = back.keys().cloned().collect();
        polar.insert(q.clone());
        // An exp_polar(I*pi) of a formula (polar_lift(-1)) is Q too.
        let epi = self.func_(
            Func::ExpPolar,
            vec![self.mul_(vec![self.imaginary_unit(), self.special(Special::Pi)])],
        );
        if post_order(std::slice::from_ref(r)).contains(&epi) {
            reps.insert(epi.clone(), q.clone());
        }
        let e = self.xreplace_one(r, &reps);
        let opaque = std::cell::RefCell::new(Vec::new());
        let e = self.hx_lift_numbers(&e, &q, false, &opaque);
        let opaque = opaque.into_inner();
        polar.extend(opaque.iter().map(|(d, _)| d.clone()));
        let e = self.hx_polar_rebuild(&e, &polar)?;
        let e = self.powdenest(&e);
        let e = self.hx_polar_rebuild(&e, &polar)?;
        let e = self.xreplace_one(&e, &opaque.into_iter().collect());
        let ipi = self.mul_(vec![self.imaginary_unit(), self.special(Special::Pi)]);
        // unpolarify(eq, subs=rep), which keeps exp_polar in the arguments
        // of branched functions: Q**x is exp_polar(I*pi*x).
        let e = self.xreplace_transform(
            &e,
            &|n| matches!(n.node(), Node::Pow([b, _]) if *b == q),
            &|n| {
                self.func_(
                    Func::ExpPolar,
                    vec![self.mul_(vec![ipi.clone(), n.args()[1].clone()])],
                )
            },
        );
        let mut qmap: crate::hash::ExprMap<Expr> = crate::hash::ExprMap::default();
        qmap.insert(q.clone(), epi);
        let e = self.unpolarify_(&self.xreplace_one(&e, &qmap));
        Ok(self.xreplace_one(&e, &back))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HyperexpandPolarContextInternal {
    /// `_polarify(eq, lift=False, pause)` for numbers: outside sums, a
    /// negative numeric factor `c` becomes `|c|*q` (`q` for
    /// `exp_polar(I*pi)`).
    ///
    /// A complex number argument of a function is `polar_lift(c)`: an
    /// opaque polar factor (a dummy in `opaque`) that powdenest leaves
    /// alone, so `exp(-I*pi/4)` isn't merged into other powers.
    fn hx_lift_numbers(
        &self,
        e: &Expr,
        q: &Expr,
        pause: bool,
        opaque: &std::cell::RefCell<Vec<(Expr, Expr)>>,
    ) -> Expr;
    /// Whether `b` is polar once its symbols are: a polar symbol, a
    /// positive number, or a power or product of polar factors.
    fn hx_is_polar(&self, b: &Expr, polar: &crate::hash::ExprSet) -> bool;
    /// Rebuild `e` bottom-up with `Pow._eval_power` and
    /// `_eval_expand_power_base` for polar bases: `(b**e1)**e` is
    /// `b**(e1*e)` and `(a*b)**e` is `a**e*b**e`.
    fn hx_polar_rebuild(&self, e: &Expr, polar: &crate::hash::ExprSet) -> Result<Expr>;
}

impl HyperexpandPolarContextInternal for crate::Context {
    fn hx_lift_numbers(
        &self,
        e: &Expr,
        q: &Expr,
        pause: bool,
        opaque: &std::cell::RefCell<Vec<(Expr, Expr)>>,
    ) -> Expr {
        if !pause
            && e.as_number().is_none()
            && !matches!(e.node(), Node::Special(_))
            && crate::assume::is_number(e)
        {
            let f = facts(e);
            if f.negative() == Some(true) {
                return self.mul_(vec![self.neg_(e), q.clone()]);
            }
            if f.positive() != Some(true) {
                let d = self
                    .dummy(Some("polar_lift"), &[], None)
                    .expect("a fresh dummy");
                opaque.borrow_mut().push((d.clone(), e.clone()));
                return d;
            }
        }
        match e.node() {
            Node::Number(n) if !pause && n.is_negative() => {
                let a = self.neg_(e);
                self.mul_(vec![a, q.clone()])
            }
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => e.clone(),
            Node::Add(_) => {
                let args: Vec<Expr> = sympy_args(e)
                    .iter()
                    .map(|a| self.hx_lift_numbers(a, q, true, opaque))
                    .collect();
                self.rebuild(e.node(), args).unwrap_or_else(|_| e.clone())
            }
            Node::Func(..) | Node::Apply(..) => {
                let args: Vec<Expr> = sympy_args(e)
                    .iter()
                    .map(|a| self.hx_lift_numbers(a, q, false, opaque))
                    .collect();
                self.rebuild(e.node(), args).unwrap_or_else(|_| e.clone())
            }
            _ => {
                let args: Vec<Expr> = sympy_args(e)
                    .iter()
                    .map(|a| self.hx_lift_numbers(a, q, pause, opaque))
                    .collect();
                if matches!(e.node(), Node::Pow(_)) {
                    // exponents_only unpolarify restores the exponents
                    let base = args[0].clone();
                    return self.pow_(&base, &e.args()[1]);
                }
                if args.as_slice() == sympy_args(e).as_slice() {
                    return e.clone();
                }
                // Keep the lifted factors apart: Mul(|c|, q, ...).
                match e.node() {
                    Node::Mul(_) => self.mul_(args),
                    _ => self.rebuild(e.node(), args).unwrap_or_else(|_| e.clone()),
                }
            }
        }
    }
    fn hx_is_polar(&self, b: &Expr, polar: &crate::hash::ExprSet) -> bool {
        match b.node() {
            Node::Symbol(_) => polar.contains(b),
            Node::Number(n) => !n.is_negative(),
            Node::Special(Special::Pi | Special::E | Special::EulerGamma | Special::Catalan) => {
                true
            }
            Node::Pow([bb, _]) => self.hx_is_polar(bb, polar),
            Node::Mul(a) => a.iter().all(|f| self.hx_is_polar(f, polar)),
            _ => false,
        }
    }
    fn hx_polar_rebuild(&self, e: &Expr, polar: &crate::hash::ExprSet) -> Result<Expr> {
        let mut memo: crate::hash::ExprMap<Expr> = crate::hash::ExprMap::default();
        for n in post_order(std::slice::from_ref(e)) {
            let args: Vec<Expr> = n.args().iter().map(|a| memo[a].clone()).collect();
            let rebuilt = if args.as_slice() == n.args() {
                n.clone()
            } else {
                self.rebuild(n.node(), args)?
            };
            let out = match rebuilt.node() {
                // Polar dummies are tracked in this set rather than their
                // public assumptions. polar_lift of such a dummy is already
                // on the logarithmic surface and evaluates to the dummy.
                Node::Func(Func::PolarLift, a) if self.hx_is_polar(&a[0], polar) => a[0].clone(),
                Node::Pow([b, x]) if !matches!(x.as_number(), Some(Number::Integer(_))) => {
                    match b.node() {
                        Node::Pow([b1, e1]) if self.hx_is_polar(b1, polar) => {
                            self.pow_(b1, &self.mul_(vec![e1.clone(), x.clone()]))
                        }
                        // Mul._eval_power -> _eval_expand_power_base for a
                        // rational exponent, _denest_pow otherwise: polar
                        // factors apart, the others (a -1 among them, which
                        // isn't polar) together.
                        Node::Mul(fs) if fs.iter().any(|f| self.hx_is_polar(f, polar)) => {
                            let (pol, rest): (Vec<Expr>, Vec<Expr>) = sympy_args(b)
                                .into_iter()
                                .partition(|f| self.hx_is_polar(f, polar));
                            let mut parts: Vec<Expr> =
                                pol.iter().map(|f| self.pow_(f, x)).collect();
                            if !rest.is_empty() {
                                parts.push(self.pow_(&self.mul_(rest), x));
                            }
                            self.mul_(parts)
                        }
                        _ => rebuilt,
                    }
                }
                _ => rebuilt,
            };
            memo.insert(n, out);
        }
        Ok(memo.remove(e).expect("root"))
    }
}
