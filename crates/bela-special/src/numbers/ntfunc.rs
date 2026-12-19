//! The number-theory classes of `sympy/functions/combinatorial/numbers.py`
//! (SymPy 1.14): `divisor_sigma`, `udivisor_sigma`, `legendre_symbol`,
//! `jacobi_symbol`, `kronecker_symbol`, `mobius`, `primenu`, `primeomega`,
//! `totient`, `reduced_totient` and `primepi`, each `eval` as SymPy's.
//! Their facts are class attributes (`assume/rules.rs`); the integer
//! kernels are `bela_ntheory`'s.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_traits::{One, ToPrimitive};

use super::{func_err, integer, is_int_one, is_special, value_error};
use crate::assume::{Fact, ask, facts};
use crate::error::Error;
use crate::expr::{Expr, Func, Node, Special};
use bela_ntheory as nt;

/// Raise SymPy's `TypeError` from an `eval`.
fn type_error(m: &str) -> Option<Expr> {
    func_err(Error::Type(m.into()))
}

/// `n.is_Integer` as a `BigInt`.
fn big_int(e: &Expr) -> Option<BigInt> {
    integer(e).map(|i| i.to_big())
}

#[cfg(test)]
mod tests {
    use crate::expr::{Context, Func};

    #[test]
    fn integer_values() {
        crate::install();
        let c = Context::new();
        let f = |func: Func, a: &[i64]| {
            let args: Vec<_> = a.iter().map(|&v| c.int(v)).collect();
            c.func(func, &args).unwrap().to_string()
        };
        assert_eq!(f(Func::Totient, &[25]), "20");
        assert_eq!(f(Func::ReducedTotient, &[8]), "2");
        assert_eq!(f(Func::Mobius, &[30]), "-1");
        assert_eq!(f(Func::Primenu, &[12]), "2");
        assert_eq!(f(Func::Primeomega, &[12]), "3");
        assert_eq!(f(Func::Primepi, &[25]), "9");
        assert_eq!(f(Func::DivisorSigma, &[6]), "12");
        assert_eq!(f(Func::DivisorSigma, &[6, 0]), "4");
        assert_eq!(f(Func::UdivisorSigma, &[12, 2]), "170");
        assert_eq!(f(Func::LegendreSymbol, &[2, 7]), "1");
        assert_eq!(f(Func::JacobiSymbol, &[2, 15]), "1");
        assert_eq!(f(Func::KroneckerSymbol, &[3, 8]), "-1");
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumbersNtfuncContextInternal {
    /// The `eval` classmethod of a number-theory class.
    fn eval_nt_func(&self, f: Func, args: &[Expr]) -> Option<Expr>;
    /// The `n should be a positive integer` checks of the classes of one
    /// integer: `Err` with the `eval` result (an error raised) on failure.
    fn nt_check_positive(n: &Expr) -> Result<(), Option<Expr>>;
    /// `totient`, `reduced_totient`, `primenu` and `primeomega`.
    fn eval_nt_unary(&self, f: Func, n: &Expr) -> Option<Expr>;
    /// `mobius.eval(n)`.
    fn eval_mobius(&self, n: &Expr) -> Option<Expr>;
    /// `primepi.eval(n)`.
    fn eval_primepi(&self, n: &Expr) -> Option<Expr>;
    /// `divisor_sigma.eval(n, k)` and `udivisor_sigma.eval(n, k)`.
    fn eval_divisor_sigma(&self, f: Func, n: &Expr, k: &Expr) -> Option<Expr>;
    /// `Mul(*[cancel((p**(k*(e + 1)) - 1) / (p**k - 1)) for p, e in
    /// factorint(n).items()])`.
    fn divisor_sigma_symbolic(&self, n: &BigInt, k: &Expr) -> Option<Expr>;
    /// The `a`/`p` integer checks of `legendre_symbol` and `jacobi_symbol`
    /// and `kronecker_symbol` (named `a`, `m` or `n`).
    fn nt_check_integers(a: &Expr, an: &str, b: &Expr, bn: &str) -> Result<(), Option<Expr>>;
    /// `(a % p).is_zero is True`.
    fn mod_is_zero(&self, a: &Expr, p: &Expr) -> bool;
    /// `legendre_symbol.eval(a, p)`.
    fn eval_legendre_symbol(&self, a: &Expr, p: &Expr) -> Option<Expr>;
    /// `jacobi_symbol.eval(m, n)`.
    fn eval_jacobi_symbol(&self, m: &Expr, n: &Expr) -> Option<Expr>;
    /// `kronecker_symbol.eval(a, n)`.
    fn eval_kronecker_symbol(&self, a: &Expr, n: &Expr) -> Option<Expr>;
}

impl NumbersNtfuncContextInternal for crate::Context {
    fn eval_nt_func(&self, f: Func, args: &[Expr]) -> Option<Expr> {
        let n = &args[0];
        match f {
            Func::Totient | Func::ReducedTotient | Func::Primenu | Func::Primeomega => {
                self.eval_nt_unary(f, n)
            }
            Func::Mobius => self.eval_mobius(n),
            Func::Primepi => self.eval_primepi(n),
            Func::DivisorSigma | Func::UdivisorSigma => {
                let one = self.one();
                self.eval_divisor_sigma(f, n, args.get(1).unwrap_or(&one))
            }
            Func::LegendreSymbol => self.eval_legendre_symbol(n, &args[1]),
            Func::JacobiSymbol => self.eval_jacobi_symbol(n, &args[1]),
            Func::KroneckerSymbol => self.eval_kronecker_symbol(n, &args[1]),
            _ => None,
        }
    }
    fn nt_check_positive(n: &Expr) -> Result<(), Option<Expr>> {
        let f = facts(n);
        if f.integer() == Some(false) {
            return Err(type_error("n should be an integer"));
        }
        if f.positive() == Some(false) {
            return Err(value_error("n should be a positive integer"));
        }
        Ok(())
    }
    fn eval_nt_unary(&self, f: Func, n: &Expr) -> Option<Expr> {
        if let Err(e) = Self::nt_check_positive(n) {
            return e;
        }
        let prime = || facts(n).prime() == Some(true);
        match f {
            Func::Totient | Func::ReducedTotient => {
                if is_int_one(n) {
                    return Some(self.one());
                }
                if prime() {
                    return Some(self.sub_(n, &self.one()));
                }
                let v = big_int(n)?;
                Some(self.big(if f == Func::Totient {
                    nt::factor::totient(&v)
                } else {
                    nt::factor::reduced_totient(&v)
                }))
            }
            _ => {
                if prime() {
                    return Some(self.one());
                }
                if is_int_one(n) {
                    return Some(self.zero());
                }
                let fs = nt::factorint(&big_int(n)?);
                let k: u64 = if f == Func::Primenu {
                    fs.len() as u64
                } else {
                    fs.iter().map(|(_, e)| u64::from(*e)).sum()
                };
                Some(self.big(BigInt::from(k)))
            }
        }
    }
    fn eval_mobius(&self, n: &Expr) -> Option<Expr> {
        if let Err(e) = Self::nt_check_positive(n) {
            return e;
        }
        if facts(n).prime() == Some(true) {
            return Some(self.int(-1));
        }
        if is_int_one(n) {
            return Some(self.one());
        }
        let factors = match n.node() {
            Node::Mul(xs) => xs.to_vec(),
            _ => vec![n.clone()],
        };
        let mut result: Option<Expr> = None;
        for a in &factors {
            let (m, e) = self.as_base_exp(a);
            let (fm, fe) = (facts(&m), facts(&e));
            if !(fm.integer() == Some(true)
                && fm.positive() == Some(true)
                && fe.integer() == Some(true)
                && fe.positive() == Some(true))
            {
                return None;
            }
            // `is_lt(S.One, e)`
            let lt = self.is_lt(&self.one(), &e);
            if lt == Some(true) {
                result = Some(self.zero());
            } else if let Some(mv) = big_int(&m) {
                let fs = nt::factorint(&mv);
                if fs.iter().any(|(_, k)| *k > 1) {
                    result = Some(self.zero());
                } else if lt == Some(false) {
                    let s = self.int(if fs.len() % 2 == 1 { -1 } else { 1 });
                    result = Some(match result {
                        None => s,
                        Some(r) => self.mul_(vec![r, s]),
                    });
                }
            }
        }
        result
    }
    fn eval_primepi(&self, n: &Expr) -> Option<Expr> {
        if is_special(n, Special::Infinity) {
            return Some(self.special(Special::Infinity));
        }
        if is_special(n, Special::NegativeInfinity) {
            return Some(self.zero());
        }
        if facts(n).real() == Some(false) {
            return type_error("n should be a real");
        }
        if self.is_lt(n, &self.int(2)) == Some(true) {
            return Some(self.zero());
        }
        // `int(n)` for `n >= 2`: its floor (a `TypeError`, leaving it
        // unevaluated, for anything but a number).
        let v = match big_int(n) {
            Some(v) => v,
            None => {
                if !crate::assume::is_number(n) {
                    return None;
                }
                big_int(&self.func_(Func::Floor, vec![n.clone()]))?
            }
        };
        // The count has a resource budget. Preserve a Python MemoryError
        // for a count we cannot allocate or compute within it.
        match nt::primepi(&v) {
            Ok(count) => Some(self.big(count)),
            Err(_) => func_err(Error::Memory),
        }
    }
    fn eval_divisor_sigma(&self, f: Func, n: &Expr, k: &Expr) -> Option<Expr> {
        if let Err(e) = Self::nt_check_positive(n) {
            return e;
        }
        let fk = facts(k);
        if fk.integer() == Some(false) {
            return type_error("k should be an integer");
        }
        if fk.nonnegative() == Some(false) {
            return value_error("k should be a nonnegative integer");
        }
        if facts(n).prime() == Some(true) {
            return Some(self.add_(vec![self.one(), self.pow_(n, k)]));
        }
        let unitary = f == Func::UdivisorSigma;
        if !unitary && is_int_one(n) {
            return Some(self.one());
        }
        let nv = big_int(n)?;
        let kv = big_int(k);
        if unitary {
            if let Some(kv) = kv.as_ref().and_then(ToPrimitive::to_u32) {
                return Some(self.big(nt::udivisor_sigma(&nv, kv)));
            }
            // `Mul(*[1 + p**(k*e) for p, e in factorint(n).items()])`
            let terms = nt::factorint(&nv)
                .into_iter()
                .map(|(p, e)| {
                    let ke = self.mul_(vec![k.clone(), self.big(BigInt::from(e))]);
                    self.add_(vec![self.one(), self.pow_(&self.big(p), &ke)])
                })
                .collect();
            return Some(self.mul_(terms));
        }
        if ask(k, Fact::Zero) == Some(true) {
            let d = nt::factorint(&nv)
                .into_iter()
                .fold(BigInt::one(), |a, (_, e)| a * (e + 1));
            return Some(self.big(d));
        }
        if let Some(kv) = kv {
            return Some(match kv.to_u64() {
                Some(kv) => self.big(nt::factor::divisor_sigma_k(&nv, kv)),
                None => self.divisor_sigma_symbolic(&nv, k)?,
            });
        }
        if ask(k, Fact::Zero) == Some(false) {
            return self.divisor_sigma_symbolic(&nv, k);
        }
        None
    }
    fn divisor_sigma_symbolic(&self, n: &BigInt, k: &Expr) -> Option<Expr> {
        let mut terms = vec![];
        for (p, e) in nt::factorint(n) {
            let p = self.big(p);
            let ke = self.mul_(vec![k.clone(), self.big(BigInt::from(e + 1))]);
            let num = self.sub_(&self.pow_(&p, &ke), &self.one());
            let den = self.sub_(&self.pow_(&p, k), &self.one());
            match crate::ext::polys::polys().cancel(self, &self.div_(&num, &den), &[]) {
                Ok(t) => terms.push(t),
                Err(e) => return func_err(e),
            }
        }
        Some(self.mul_(terms))
    }
    fn nt_check_integers(a: &Expr, an: &str, b: &Expr, bn: &str) -> Result<(), Option<Expr>> {
        if facts(a).integer() == Some(false) {
            return Err(type_error(&format!("{an} should be an integer")));
        }
        if facts(b).integer() == Some(false) {
            return Err(type_error(&format!("{bn} should be an integer")));
        }
        Ok(())
    }
    fn mod_is_zero(&self, a: &Expr, p: &Expr) -> bool {
        let r = self.func_(Func::Mod, vec![a.clone(), p.clone()]);
        ask(&r, Fact::Zero) == Some(true)
    }
    fn eval_legendre_symbol(&self, a: &Expr, p: &Expr) -> Option<Expr> {
        if let Err(e) = Self::nt_check_integers(a, "a", p, "p") {
            return e;
        }
        let fp = facts(p);
        if fp.prime() == Some(false) || fp.odd() == Some(false) {
            return value_error("p should be an odd prime integer");
        }
        if self.mod_is_zero(a, p) {
            return Some(self.zero());
        }
        if is_int_one(a) {
            return Some(self.one());
        }
        let (av, pv) = (big_int(a)?, big_int(p)?);
        match nt::legendre_symbol(&av, &pv) {
            Ok(v) => Some(self.int(i64::from(v))),
            Err(e) => value_error(&e.to_string()),
        }
    }
    fn eval_jacobi_symbol(&self, m: &Expr, n: &Expr) -> Option<Expr> {
        if let Err(e) = Self::nt_check_integers(m, "m", n, "n") {
            return e;
        }
        let fnn = facts(n);
        if fnn.positive() == Some(false) || fnn.odd() == Some(false) {
            return value_error("n should be an odd positive integer");
        }
        if is_int_one(m) || is_int_one(n) {
            return Some(self.one());
        }
        if self.mod_is_zero(m, n) {
            return Some(self.zero());
        }
        let (mv, nv) = (big_int(m)?, big_int(n)?);
        match nt::jacobi_symbol(&mv, &nv) {
            Ok(v) => Some(self.int(i64::from(v))),
            Err(e) => value_error(&e.to_string()),
        }
    }
    fn eval_kronecker_symbol(&self, a: &Expr, n: &Expr) -> Option<Expr> {
        if let Err(e) = Self::nt_check_integers(a, "a", n, "n") {
            return e;
        }
        if is_int_one(a) || is_int_one(n) {
            return Some(self.one());
        }
        let (av, nv) = (big_int(a)?, big_int(n)?);
        Some(self.int(i64::from(nt::kronecker_symbol(&av, &nv))))
    }
}
