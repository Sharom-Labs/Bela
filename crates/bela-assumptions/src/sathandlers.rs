//! `sympy/assumptions/sathandlers.py`: the facts `satask` knows about the
//! classes of expressions (SymPy's `class_fact_registry`), and the helpers
//! `allargs`, `anyarg` and `exactlyonearg`.
//!
//! SymPy also has a fact for `MatMul`, which bela doesn't have.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::assume::Fact;
use crate::expr::{Expr, Func, Node, Special};
use crate::predicate::Pred;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SathandlersContext {
    /// `allargs(symbol, fact, expr)`: `fact` holds for every argument.
    fn allargs(&self, symbol: &Expr, fact: &Expr, expr: &Expr) -> Result<Expr>;
    /// `anyarg(symbol, fact, expr)`: `fact` holds for some argument.
    fn anyarg(&self, symbol: &Expr, fact: &Expr, expr: &Expr) -> Result<Expr>;
    /// `exactlyonearg(symbol, fact, expr)`: `fact` holds for exactly one
    /// argument.
    fn exactlyonearg(&self, symbol: &Expr, fact: &Expr, expr: &Expr) -> Result<Expr>;
    /// `class_fact_registry(expr)`: the facts about `expr` from its class.
    fn class_facts(&self, e: &Expr) -> Result<Vec<Expr>>;
}

impl SathandlersContext for crate::Context {
    fn allargs(&self, symbol: &Expr, fact: &Expr, expr: &Expr) -> Result<Expr> {
        let parts = self.fact_args(symbol, fact, expr)?;
        self.and_or(true, parts)
    }
    fn anyarg(&self, symbol: &Expr, fact: &Expr, expr: &Expr) -> Result<Expr> {
        let parts = self.fact_args(symbol, fact, expr)?;
        self.and_or(false, parts)
    }
    fn exactlyonearg(&self, symbol: &Expr, fact: &Expr, expr: &Expr) -> Result<Expr> {
        let p = self.fact_args(symbol, fact, expr)?;
        let mut ors = vec![];
        for i in 0..p.len() {
            let mut and = vec![p[i].clone()];
            for (j, lit) in p.iter().enumerate() {
                if j != i {
                    and.push(self.not(lit)?);
                }
            }
            ors.push(self.and_or(true, and)?);
        }
        self.and_or(false, ors)
    }
    fn class_facts(&self, e: &Expr) -> Result<Vec<Expr>> {
        use Pred::*;
        let q = |p: Pred, x: &Expr| self.q(p, std::slice::from_ref(x));
        let x = self.symbol("x");
        let all = |f: Expr| self.allargs(&x, &f, e);
        let any = |f: Expr| self.anyarg(&x, &f, e);
        let one = |f: Expr| self.exactlyonearg(&x, &f, e);
        let imp = |a: Expr, b: Expr| self.implies(&a, &b);
        let mut out = vec![];
        match e.node() {
            Node::Func(Func::Abs, a) => {
                let arg = &a[0];
                // |z| >= 0 is a finite-real predicate. It is NOT true for
                // |oo|. Unknown finiteness must not silently become finite.
                // In the extended reals it holds for every argument (|oo|
                // is oo), as SymPy's unconditional `Q.nonnegative` gives;
                // a held `Abs(nan)` has no order.
                if !matches!(arg.node(), Node::Special(Special::NaN)) {
                    out.push(q(ExtendedNonNegative, e));
                }
                out.push(imp(q(Finite, arg), q(NonNegative, e))?);
                out.push(imp(q(Infinite, arg), q(Infinite, e))?);
                out.push(self.equivalent(vec![self.not(&q(Zero, arg))?, self.not(&q(Zero, e))?])?);
                out.push(imp(q(Even, arg), q(Even, e))?);
                out.push(imp(q(Odd, arg), q(Odd, e))?);
                out.push(imp(q(Integer, arg), q(Integer, e))?);
            }
            Node::Add(_) => {
                for p in [Positive, Negative, Real, Rational, Integer] {
                    out.push(imp(all(q(p, &x))?, q(p, e))?);
                }
                out.push(imp(
                    one(self.not(&q(Integer, &x))?)?,
                    self.not(&q(Integer, e))?,
                )?);
                let allargs_real = all(q(Real, &x))?;
                let onearg_irrational = one(q(Irrational, &x))?;
                out.push(imp(
                    allargs_real,
                    imp(onearg_irrational, q(Irrational, e))?,
                )?);
            }
            Node::Mul(_) => {
                // A zero product has a zero factor, but a zero factor
                // gives zero only when the others are finite (0*oo = nan).
                out.push(imp(q(Zero, e), any(q(Zero, &x))?)?);
                out.push(imp(
                    self.and_or(true, vec![any(q(Zero, &x))?, all(q(Finite, &x))?])?,
                    q(Zero, e),
                )?);
                // Either way (0 or nan) it is not a nonzero real.
                out.push(imp(any(q(Zero, &x))?, self.not(&q(NonZero, e))?)?);
                for p in [Positive, Real, Rational, Integer] {
                    out.push(imp(all(q(p, &x))?, q(p, e))?);
                }
                // Exactly one nonrational factor excludes an integer
                // product only when none of the other factors can be zero.
                let all_nonzero = all(self.not(&q(Zero, &x))?)?;
                out.push(imp(
                    self.and_or(
                        true,
                        vec![all_nonzero.clone(), one(self.not(&q(Rational, &x))?)?],
                    )?,
                    self.not(&q(Integer, e))?,
                )?);
                out.push(imp(all(q(Commutative, &x))?, q(Commutative, e))?);
                // Would be allargs(Q.prime | Q.composite) except 1 is
                // composite
                out.push(imp(all(q(Prime, &x))?, self.not(&q(Prime, e))?)?);
                // General case: an odd number of imaginary args implies
                // the product is imaginary (to be implemented)
                let imag_or_real = self.and_or(false, vec![q(Imaginary, &x), q(Real, &x)])?;
                out.push(imp(
                    self.and_or(true, vec![all(imag_or_real)?, all_nonzero.clone()])?,
                    imp(one(q(Imaginary, &x))?, q(Imaginary, e))?,
                )?);
                out.push(imp(
                    self.and_or(true, vec![all(q(Real, &x))?, all_nonzero])?,
                    imp(one(q(Irrational, &x))?, q(Irrational, e))?,
                )?);
                // With the integer qualification there is no need for odd:
                // every integer is exactly one of even or odd.
                out.push(imp(
                    all(q(Integer, &x))?,
                    self.equivalent(vec![any(q(Even, &x))?, q(Even, e)])?,
                )?);
            }
            Node::Pow([b, ex]) => {
                let and3 = |p: Pred, r: Pred| -> Result<Expr> {
                    self.and_or(true, vec![q(p, b), q(r, ex), q(NonNegative, ex)])
                };
                out.push(imp(and3(Real, Even)?, q(NonNegative, e))?);
                out.push(imp(and3(NonNegative, Odd)?, q(NonNegative, e))?);
                out.push(imp(and3(NonPositive, Odd)?, q(NonPositive, e))?);
                // The unqualified equivalence is false for nonfinite
                // operands: 2**(-oo) == 0 and oo**(-1) == 0. It also
                // polluted nonzero-Pow's SAT fallback after a direct
                // handler correctly left an unproved domain unknown.
                out.push(imp(
                    q(Positive, ex),
                    self.equivalent(vec![q(Zero, e), q(Zero, b)])?,
                )?);
                out.push(imp(q(Zero, ex), self.not(&q(Zero, e))?)?);
                out.push(imp(
                    self.and_or(true, vec![q(Zero, b), q(Negative, ex)])?,
                    self.not(&q(Zero, e))?,
                )?);
                out.push(imp(
                    self.and_or(
                        true,
                        vec![q(Finite, b), self.not(&q(Zero, b))?, q(Finite, ex)],
                    )?,
                    self.not(&q(Zero, e))?,
                )?);
            }
            Node::Number(_)
            | Node::Special(
                Special::NaN
                | Special::Infinity
                | Special::NegativeInfinity
                | Special::ComplexInfinity
                | Special::ImaginaryUnit
                | Special::Pi
                | Special::E
                | Special::EulerGamma
                | Special::Catalan
                | Special::GoldenRatio
                | Special::TribonacciConstant,
            ) => {
                for (p, f) in [
                    (Positive, Fact::Positive),
                    (Zero, Fact::Zero),
                    (Negative, Fact::Negative),
                    (Rational, Fact::Rational),
                    (Irrational, Fact::Irrational),
                    (Even, Fact::Even),
                    (Odd, Fact::Odd),
                    (Imaginary, Fact::Imaginary),
                    (Prime, Fact::Prime),
                    (Composite, Fact::Composite),
                    (Finite, Fact::Finite),
                    (Infinite, Fact::Infinite),
                ] {
                    if let Some(v) = crate::assume::ask(e, f) {
                        out.push(self.equivalent(vec![q(p, e), self.boolean(v)])?);
                    }
                }
            }
            _ => {}
        }
        Ok(out)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SathandlersContextInternal {
    fn fact_args(&self, symbol: &Expr, fact: &Expr, expr: &Expr) -> Result<Vec<Expr>>;
}

impl SathandlersContextInternal for crate::Context {
    fn fact_args(&self, symbol: &Expr, fact: &Expr, expr: &Expr) -> Result<Vec<Expr>> {
        crate::order::sympy_args(expr)
            .iter()
            .map(|a| self.subs(fact, symbol, a))
            .collect()
    }
}
