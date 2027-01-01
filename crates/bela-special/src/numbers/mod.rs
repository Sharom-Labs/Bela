//! The number sequences of `sympy/functions/combinatorial/numbers.py`
//! (SymPy 1.14) beyond `catalan` and `harmonic`: `fibonacci`, `lucas`,
//! `tribonacci`, `bernoulli`, `bell`, `euler`, `genocchi`, `andre`,
//! `partition` and `motzkin`, with each `eval` (here and in the
//! submodules), the `_eval_is_<fact>` handlers ([`facts`]), the
//! `_eval_rewrite_as_<target>` rules ([`rewrite`]) and the mpmath values of
//! `_eval_evalf` (`build/evalf/numbers`).
//!
//! The `Sum` rewrites are Python methods (`sympy_bela.functions.combinatorial.
//! numbers`), as `harmonic`'s are.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod bell;
pub mod bernoulli;
pub mod binomial_mod;
pub use bela_ntheory::combinatorial::count;
pub(crate) mod facts;
pub mod fibonacci;
pub mod harmonic;
pub mod ntfunc;
pub mod partition;
pub(crate) mod rewrite;
pub(crate) use bela_ntheory::combinatorial::seq;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};

use crate::build::func::raise_eval;
use crate::error::Error;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::{Integer, Number};

/// `e.is_Integer`: the integer.
fn integer(e: &Expr) -> Option<&Integer> {
    match e.as_number() {
        Some(Number::Integer(i)) => Some(i),
        _ => None,
    }
}

/// `e is S.One`.
fn is_int_one(e: &Expr) -> bool {
    integer(e).is_some_and(|i| i.to_i64() == Some(1))
}

fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

/// `int(n)` for a number `n` with `n.is_Number`: an integer, or a finite
/// float truncated towards zero.
fn int_value(e: &Expr) -> Option<i64> {
    match e.as_number()? {
        Number::Integer(i) => i.to_i64(),
        Number::Float(f) => f.to_big_rational()?.to_integer().to_i64(),
        _ => None,
    }
}

/// `e.is_Number` for the arguments a sequence's `eval` truncates with
/// `int(n)`: integers and floats.
fn is_int_or_float(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(_) | Number::Float(_)))
}

/// Raise SymPy's `ValueError` from an `eval`.
fn value_error(m: &str) -> Option<Expr> {
    func_err(Error::InvalidArgument(m.into()))
}

/// Raise an error from an `eval`.
fn func_err(e: Error) -> Option<Expr> {
    raise_eval(e);
    None
}

/// The value of a computation of `seq` that can be stopped, by the user also
/// where nothing else watches for it; `None` with the error raised if it was.
fn unless_stopped<T>(f: impl FnOnce() -> Option<T>) -> Option<T> {
    let error = match crate::interrupt::watched(f) {
        Ok(Some(value)) => return Some(value),
        Ok(None) => crate::recursion::go_on().err(),
        Err(error) => Some(error),
    };
    if let Some(error) = error {
        raise_eval(error);
    }
    None
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NumbersContextInternal {
    /// The `eval` classmethod of a number sequence.
    fn eval_comb_number(&self, f: Func, args: &[Expr]) -> Option<Expr>;
    /// `sum(c_k * x**k)`: a polynomial with integer coefficients (constant
    /// term first) as an expression in `x`.
    fn int_poly_expr(&self, coeffs: &[BigInt], x: &Expr) -> Expr;
    /// `sum(c_k * x**k)` with rational coefficients.
    fn rat_poly_expr(&self, coeffs: &[BigRational], x: &Expr) -> Expr;
    fn monomial(&self, c: Expr, k: usize, x: &Expr) -> Expr;
}

impl NumbersContextInternal for crate::Context {
    fn eval_comb_number(&self, f: Func, args: &[Expr]) -> Option<Expr> {
        let n = &args[0];
        let x = args.get(1);
        match f {
            Func::Fibonacci => self.eval_fibonacci(n, x),
            Func::Lucas => self.eval_lucas(n),
            Func::Tribonacci => self.eval_tribonacci(n, x),
            Func::Bernoulli => self.eval_bernoulli(n, x),
            Func::Bell => self.eval_bell(n, x, args.get(2)),
            Func::Euler => self.eval_euler(n, x),
            Func::Genocchi => self.eval_genocchi(n, x),
            Func::Andre => self.eval_andre(n),
            Func::Partition => self.eval_partition(n),
            Func::Motzkin => self.eval_motzkin(n),
            _ => None,
        }
    }
    fn int_poly_expr(&self, coeffs: &[BigInt], x: &Expr) -> Expr {
        let terms = coeffs
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(k, c)| self.monomial(self.big(c.clone()), k, x))
            .collect();
        self.add_(terms)
    }
    fn rat_poly_expr(&self, coeffs: &[BigRational], x: &Expr) -> Expr {
        let terms = coeffs
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(k, c)| self.monomial(self.number_rat(c.clone()), k, x))
            .collect();
        self.add_(terms)
    }
    fn monomial(&self, c: Expr, k: usize, x: &Expr) -> Expr {
        match k {
            0 => c,
            1 => self.mul_(vec![c, x.clone()]),
            _ => self.mul_(vec![c, self.pow_(x, &self.int(k as i64))]),
        }
    }
}
