//! `binomial._eval_Mod` and `factorial._eval_Mod`: the residue of a binomial
//! coefficient or a factorial modulo an integer, without computing the
//! (possibly huge) number itself. SymPy's branches, in its order: Lucas'
//! theorem for a prime modulus below `n`, Wilson-style factorials for a
//! prime modulus above it, Granville's theorem (`binomial_mod`) when
//! `sqrt(q) < k`, and the product over the primes of `n!/(k!(n-k)!)`.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_integer::{Integer as _, Roots as _};
use num_traits::{FromPrimitive, One, Signed, ToPrimitive, Zero};

use super::{integer, value_error};
use crate::assume::facts;
use crate::error::Error;
use crate::expr::{Expr, Func, Node};
use bela_ntheory::util::PowMod as _;

/// `n! mod m`.
fn facmod(n: &BigInt, m: &BigInt) -> BigInt {
    let mut r = BigInt::one() % m;
    let mut i = BigInt::from(2);
    while i <= *n {
        r = (r * &i) % m;
        i += 1;
    }
    r
}

/// `binomial(a, b) mod p` for a prime `p` and `0 <= a < p`: by factorials
/// and Fermat inverses (Lucas' digits are all below `p`).
fn small_binomial_mod(a: &BigInt, b: &BigInt, p: &BigInt) -> BigInt {
    if b.is_negative() || b > a {
        return BigInt::zero();
    }
    let num = facmod(a, p);
    let den = (facmod(b, p) * facmod(&(a - b), p)) % p;
    let inv = den.pow_mod(&(p - 2u32), p);
    (num * inv) % p
}

/// `factorial._facmod(n, q)`'s `sieve.primerange(2, n + 1)`: SymPy's
/// shared sieve grows to `n + 1` (the product itself is `facmod`).
fn grow_sieve_past(n: &BigInt) {
    if let Some(n) = n.to_u64() {
        bela_ntheory::generate::global::extend(n.saturating_add(1));
    }
}

/// SymPy's `math.sqrt(q) < k`: a float square root compared exactly with
/// the integer `k` (`floor(s) < k` either way), and Python's ValueError for
/// a negative `q`.
fn float_sqrt_below(q: &BigInt, k: &BigInt) -> Option<bool> {
    if q.is_negative() {
        let qf = q.to_f64().unwrap_or(f64::NEG_INFINITY);
        let _ = super::func_err(Error::InvalidArgument(format!(
            "expected a nonnegative input, got {qf:?}"
        )));
        return None;
    }
    let s = q.to_f64().unwrap_or(f64::INFINITY).sqrt();
    if !s.is_finite() {
        return Some(false);
    }
    let floor = num_bigint::BigInt::from_f64(s.floor())?;
    Some(floor < *k)
}

/// SymPy's `binomial._eval_Mod` on integers `n`, `k` and a nonzero `q`.
fn binomial_residue(n: &BigInt, k: &BigInt, q: &BigInt) -> Option<BigInt> {
    let aq = q.abs();
    let mut res = BigInt::one();
    if k.is_negative() {
        return Some(BigInt::zero());
    }
    let mut n = n.clone();
    if n.is_negative() {
        n = -&n + k - 1;
        res = if k.is_odd() {
            -BigInt::one()
        } else {
            BigInt::one()
        };
    }
    if *k > n {
        return Some(BigInt::zero());
    }
    if bela_ntheory::isprime(&aq) {
        if aq < n {
            // Lucas' theorem
            let (mut nn, mut kk) = (n.clone(), k.clone());
            while !nn.is_zero() || !kk.is_zero() {
                res = (res * small_binomial_mod(&(&nn % &aq), &(&kk % &aq), &aq)) % &aq;
                nn /= &aq;
                kk /= &aq;
            }
        } else {
            let mut k = k.clone();
            let mut d = &n - &k;
            if k > d {
                std::mem::swap(&mut k, &mut d);
            }
            let kf = facmod(&k, &aq);
            let mut df = kf.clone();
            let mut i = &k + 1;
            while i <= d {
                df = (df * &i) % &aq;
                i += 1;
            }
            res *= &df;
            let mut i = &d + 1;
            while i <= n {
                res = (res * &i) % &aq;
                i += 1;
            }
            res *= (kf * df % &aq).pow_mod(&(&aq - 2u32), &aq);
            res = res.mod_floor(&aq);
        }
    } else if float_sqrt_below(q, k)? && !q.is_one() {
        res = bela_ntheory::residue::binomial_mod(&n, k, q).ok()?;
    } else {
        // n!/(k!(n-k)!) as a product over the primes up to n
        let nu = n.to_u64()?;
        let ku = k.to_u64()?;
        let m = nu.sqrt();
        // `sieve.primerange(2, n + 1)`: the shared sieve grows.
        for prime in bela_ntheory::generate::global::sieve_primes(2, nu.saturating_add(1)) {
            let pb = BigInt::from(prime);
            if prime > nu - ku {
                res = (res * &pb) % &aq;
            } else if prime > nu / 2 {
                continue;
            } else if prime > m {
                if nu % prime < ku % prime {
                    res = (res * &pb) % &aq;
                }
            } else {
                let (mut nn, mut kk) = (nu, ku);
                let (mut exp, mut a) = (0u64, 0u64);
                while nn > 0 {
                    a = u64::from((nn % prime) < (kk % prime + a));
                    nn /= prime;
                    kk /= prime;
                    exp += a;
                }
                if exp > 0 {
                    res *= pb.pow_mod(&BigInt::from(exp), &aq);
                    res %= &aq;
                }
            }
        }
    }
    Some(res.mod_floor(q))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumbersBinomialModContextInternal {
    /// `binomial._eval_Mod(q)` and `factorial._eval_Mod(q)` for `Mod(p, q)`.
    fn combinatorial_mod(&self, p: &Expr, q: &Expr) -> Option<Expr>;
    /// `factorial._eval_Mod(q)`.
    fn factorial_mod(&self, n: &Expr, q: &Expr) -> Option<Expr>;
}

impl NumbersBinomialModContextInternal for crate::Context {
    fn combinatorial_mod(&self, p: &Expr, q: &Expr) -> Option<Expr> {
        let Node::Func(f, a) = p.node() else {
            return None;
        };
        match f {
            Func::Binomial => {
                let (n, k) = (&a[0], &a[1]);
                if [n, k, q].iter().any(|x| facts(x).integer() == Some(false)) {
                    return value_error("Integers expected for binomial Mod");
                }
                let (n, k, qv) = (integer(n)?, integer(k)?, integer(q)?);
                let r = binomial_residue(&n.to_big(), &k.to_big(), &qv.to_big())?;
                Some(self.big(r))
            }
            Func::Factorial => self.factorial_mod(&a[0], q),
            _ => None,
        }
    }
    fn factorial_mod(&self, n: &Expr, q: &Expr) -> Option<Expr> {
        let (fnn, fq) = (facts(n), facts(q));
        if !(fnn.integer() == Some(true) && fnn.nonnegative() == Some(true))
            || fq.integer() != Some(true)
        {
            return None;
        }
        let aq = self.func_(Func::Abs, vec![q.clone()]);
        let d = self.sub_(&aq, n);
        if facts(&d).nonpositive() == Some(true) {
            return Some(self.zero());
        }
        let isprime = facts(&aq).prime();
        if integer(&d).is_some_and(|d| d.is_one()) {
            if isprime == Some(true) {
                return Some(self.mod_(&self.int(-1), q));
            }
            if isprime == Some(false)
                && facts(&self.sub_(&aq, &self.int(6))).nonnegative() == Some(true)
            {
                return Some(self.zero());
            }
            return None;
        }
        let (nv, dv, aqv, qv) = (integer(n)?, integer(&d)?, integer(&aq)?, integer(q)?);
        let (nv, dv, aqv) = (nv.to_big(), dv.to_big(), aqv.to_big());
        let mut fc;
        if isprime == Some(true) && (&dv - 1) < nv {
            grow_sieve_past(&(&dv - 1));
            fc = facmod(&(&dv - 1), &aqv);
            fc = fc.pow_mod(&(&aqv - 2u32), &aqv);
            if dv.is_odd() {
                fc = -fc;
            }
        } else {
            grow_sieve_past(&nv);
            fc = facmod(&nv, &aqv);
        }
        Some(self.big(fc.mod_floor(&qv.to_big())))
    }
}
