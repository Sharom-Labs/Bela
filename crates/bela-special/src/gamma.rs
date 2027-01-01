//! The gamma family and the combinatorial factorials: `eval` of
//! `factorial`, `factorial2`, `binomial`, `RisingFactorial`,
//! `FallingFactorial` (sympy/functions/combinatorial/factorials.py),
//! `gamma`, `loggamma`, `polygamma` (sympy/functions/special/
//! gamma_functions.py) and `zeta` (sympy/functions/special/
//! zeta_functions.py, the parts `polygamma` needs), from SymPy 1.14.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::assume::facts;
pub use crate::build::factorial_support::{has_nonfinite_factorial, nonfinite_factorial_args};
use crate::build::func::raise_eval;
pub use crate::build::numeric_construction::{int_of, is_number_class};
use crate::expr::{Expr, Func, Node, Special};
use crate::number::{Integer, Number};

// Exact arithmetic lives below the expression layer. Keep these paths for
// the special-function prep and existing Rust consumers.
pub use bela_ntheory::combinatorial::gamma::{bernoulli_numbers, int_factorial2};
pub(crate) use bela_ntheory::combinatorial::gamma::{
    bernoulli_poly_coeffs, harmonic_rational, int_binomial, int_factorial,
};

/// The largest `n * max(|m|, 1)` for which auto-evaluation builds the
/// exact rational `harmonic(n, m)` (or the `n` terms of a digamma
/// recurrence). Its numerator and denominator have about `1.44 n m` bits
/// and the sum costs about `n` divisions of that size, so past this the
/// call stays held and numeric evaluation uses the asymptotic series:
/// `digamma(10**7)` and `harmonic(10**6)` built multi-megabit rationals
/// in a loop nothing could interrupt.
pub(crate) const HARMONIC_EXACT_LIMIT: u64 = 20_000;

/// Whether `harmonic(n, m)` is small enough to evaluate exactly.
pub(crate) fn harmonic_exact_small(n: u64, m: i64) -> bool {
    // harmonic(1, m) is 1 for every m.
    n <= 1 || n.saturating_mul(m.unsigned_abs().max(1)) <= HARMONIC_EXACT_LIMIT
}

// Bound automatic evaluation before growing either prime sieve. The
// estimate n * bit_length(n) is an upper bound on the bits of n!.
fn factorial_exact_fits(n: u64) -> bool {
    const MAX_BITS: u64 = 32 * (1 << 20);
    n.saturating_mul(u64::BITS as u64 - u64::from(n.leading_zeros())) <= MAX_BITS
}

/// Whether `binomial(n, k)`, `0 <= k <= n/2`, is small enough to evaluate:
/// `(e*n/k)**k` bounds its size, and past the sieved range each of the `k`
/// steps also walks over all words of the product.
fn binomial_exact_fits(n: &BigInt, k: u64) -> bool {
    const MAX_BITS: u64 = 32 * (1 << 20);
    const MAX_WORD_STEPS: u64 = 1 << 32;
    if k == 0 {
        return true;
    }
    let ratio_bits = (n.bits() + 3).saturating_sub(k.ilog2().into());
    let bits = k.saturating_mul(ratio_bits);
    let sieved = n.to_u64().is_some() && k <= 1_000_000;
    bits <= MAX_BITS && (sieved || (bits / 64).saturating_mul(k) <= MAX_WORD_STEPS)
}

/// Budget automatic expansion before the exact evaluator. For negative integer
/// upper arguments, evaluate the shorter reflected positive binomial.
fn bounded_binomial(c: &crate::Context, n: &Expr, k: &Expr) -> Option<Expr> {
    let kv = int_of(k)?;
    if let Some(nv) = int_of(n) {
        let kb = kv.to_big();
        let reflected = nv.is_negative();
        let nb = if reflected {
            &kb - nv.to_big() - BigInt::one()
        } else {
            nv.to_big()
        };
        if kb > nb {
            return Some(c.zero());
        }
        let complement = &nb - &kb;
        if !binomial_exact_fits(&nb, (&kb).min(&complement).to_u64()?) {
            return None;
        }
        if reflected {
            let value = c.binomial_eval_number(&c.big(nb), k)?;
            return Some(if kb.bit(0) { c.neg_(&value) } else { value });
        }
    } else {
        let limit = if n.as_number().is_some() {
            20_000
        } else {
            1_000
        };
        if kv.to_i64()? > limit {
            return None;
        }
    }
    c.binomial_eval_number(n, k)
}

fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

/// `intlike(n)`: `as_int(n, strict=False)` succeeds (an integer, or an
/// integer-valued float).
fn intlike(e: &Expr) -> bool {
    match e.as_number() {
        Some(Number::Integer(_)) => true,
        Some(Number::Float(f)) => f.is_integer_valued(),
        _ => false,
    }
}

trait IntExt {
    fn is_positive_int(&self) -> bool;
}

impl IntExt for Integer {
    fn is_positive_int(&self) -> bool {
        !self.is_negative() && !self.is_zero()
    }
}

/// `binomial(n, k)`: the prime factors of `k!` are taken from the factors
/// `n - k + 1, ..., n`, and what is left is multiplied.
fn large_binomial(n: &BigInt, k: u64) -> crate::error::Result<BigInt> {
    let start: BigInt = n - k + 1;
    let mut factors: Vec<num_bigint::BigUint> = (0..k)
        .map(|i| (&start + i).to_biguint().expect("positive factors"))
        .collect();
    for p in bela_ntheory::sieve(k as usize + 1) {
        crate::interrupt::check()?;
        let mut open = 0;
        let mut quotient = k / p;
        while quotient != 0 {
            open += quotient;
            quotient /= p;
        }
        let rest = (&start % p).to_u64().expect("a remainder");
        for i in (((p - rest) % p) as usize..factors.len()).step_by(p as usize) {
            while open != 0 && (&factors[i] % p).is_zero() {
                factors[i] /= p;
                open -= 1;
            }
        }
    }
    while factors.len() > 1 {
        factors = factors
            .chunks(2)
            .enumerate()
            .map(|(i, pair)| {
                if i % 256 == 0 {
                    crate::interrupt::check()?;
                }
                Ok(match pair {
                    [a, b] => bela_mp::bigprod::mul(a, b),
                    _ => pair[0].clone(),
                })
            })
            .collect::<crate::error::Result<_>>()?;
    }
    Ok(BigInt::from(factors.pop().unwrap_or_else(One::one)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait GammaContext {
    /// `bernoulli_poly(n, x)` as an expression (`Poly.as_expr()`, terms in
    /// ascending degree).
    fn bernoulli_poly_expr(&self, n: usize, x: &Expr) -> Expr;
}

impl GammaContext for crate::Context {
    fn bernoulli_poly_expr(&self, n: usize, x: &Expr) -> Expr {
        let terms: Vec<Expr> = bernoulli_poly_coeffs(n)
            .into_iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(k, c)| {
                let c = self.number_rat(c);
                if k == 0 {
                    c
                } else {
                    self.mul_(vec![c, self.pow_(x, &self.int(k as i64))])
                }
            })
            .collect();
        self.add_(terms)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait GammaContextInternal {
    /// `factorial.eval(n)`.
    fn eval_factorial(&self, n: &Expr) -> Option<Expr>;
    /// `factorial2.eval(arg)`.
    fn eval_factorial2(&self, arg: &Expr) -> Option<Expr>;
    /// `RisingFactorial.eval(x, k)` and `FallingFactorial.eval(x, k)`.
    fn eval_rf_ff(&self, rising: bool, x: &Expr, k: &Expr) -> Option<Expr>;
    /// `binomial._eval(n, k)`: `n` a number, `k` an integer.
    fn binomial_eval_number(&self, n: &Expr, k: &Expr) -> Option<Expr>;
    /// `binomial(n, k)` for integers `0 <= k <= n`, unless it is too large
    /// to compute.
    fn binomial_of_integers(&self, n: &BigInt, k: &BigInt) -> Option<Expr>;
    /// `binomial.eval(n, k)`.
    fn eval_binomial(&self, n: &Expr, k: &Expr) -> Option<Expr>;
    /// `gamma.eval(arg)`.
    fn eval_gamma(&self, arg: &Expr) -> Option<Expr>;
    /// `loggamma.eval(z)`.
    fn eval_loggamma(&self, z: &Expr) -> Option<Expr>;
    /// `z.extract_multiplicatively(I) in (oo, -oo)` for `polygamma`.
    fn is_imaginary_infinity(&self, z: &Expr) -> bool;
    /// `polygamma.eval(n, z)`.
    fn eval_polygamma(&self, n: &Expr, z: &Expr) -> Option<Expr>;
    /// `expand_func(polygamma(0, p/q))` for a rational `p/q`, `q <= 6`.
    fn digamma_rational(&self, p: &Integer, q: i64) -> Option<Expr>;
    /// `harmonic.eval(n, m=None)`.
    fn eval_harmonic(&self, n: &Expr, m: Option<&Expr>) -> Option<Expr>;
    /// `zeta.eval(s, a=None)`.
    fn eval_zeta(&self, s: &Expr, a: Option<&Expr>) -> Option<Expr>;
    /// `zeta(s, oo)`, from `zeta(s, a) ~ a**(1 - s)/(s - 1)` as `a -> oo`.
    fn zeta_at_infinity(&self, s: &Expr) -> Option<Expr>;
    /// `fdiff` of `factorial`, `gamma`, `loggamma`, `binomial`,
    /// `polygamma` (second argument) and `zeta` (second argument).
    fn gamma_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Expr;
    /// `beta.eval(x, y=None)`, with `beta.doit` for two numbers.
    fn eval_beta(&self, x: &Expr, y: Option<&Expr>) -> Option<Expr>;
    /// `catalan.rewrite(gamma)`: `4**n*gamma(n + 1/2)/(gamma(1/2)*gamma(n + 2))`.
    fn catalan_as_gamma(&self, n: &Expr) -> Expr;
    /// `catalan.eval(n)`.
    fn eval_catalan(&self, n: &Expr) -> Option<Expr>;
}

impl GammaContextInternal for crate::Context {
    fn zeta_at_infinity(&self, s: &Expr) -> Option<Expr> {
        if !crate::assume::is_number(s) {
            // SymPy's 0 holds only for re(s) > 1; kept for a symbolic order
            // as documented in
            // docs/known-differences/constructors-apply-generic-parameter-values-at-special-parameters.md.
            return (!bela_core::build::memo::profile::is_native()).then(|| self.zero());
        }
        if facts(s).finite() != Some(true) {
            return None;
        }
        let one = self.one();
        if facts(&self.sub_(s, &one)).zero() == Some(true) {
            // A Float 1 is the pole too.
            return Some(self.zoo());
        }
        let re = self.re_(s);
        let holds = |k| matches!(self.relational(k, &re, &one), Ok(t) if t == self.boolean(true));
        if holds(crate::expr::Compound::StrictGreaterThan) {
            Some(self.zero())
        } else if holds(crate::expr::Compound::StrictLessThan) {
            // The modulus grows like a**(1 - re(s)); a real order fixes
            // the sign of 1/(s - 1), a complex one turns the phase forever.
            if facts(s).extended_real() == Some(true) {
                Some(self.special(Special::NegativeInfinity))
            } else {
                Some(self.zoo())
            }
        } else {
            // re(s) = 1 with s != 1 oscillates like a**(-i*im(s)) without
            // a limit; an undecided comparison also stays unevaluated.
            None
        }
    }
    fn eval_factorial(&self, n: &Expr) -> Option<Expr> {
        if !is_number_class(n) {
            return None;
        }
        if n.as_number().is_some_and(Number::is_zero) {
            return Some(self.one());
        }
        if is_special(n, Special::Infinity) {
            return Some(n.clone());
        }
        let i = int_of(n)?;
        if i.is_negative() {
            return Some(self.zoo());
        }
        let v = i.to_i64()? as u64;
        if !factorial_exact_fits(v) {
            return None;
        }
        if v >= 33 {
            // `factorial._recursive(n)`'s prime swing draws
            // `sieve.primerange(n//2 + 1, n + 1)`: SymPy's shared sieve
            // grows to `n + 1` (without gmpy, SymPy's reference setup).
            bela_ntheory::generate::global::extend(v + 1);
        }
        Some(self.big(int_factorial(v)))
    }
    fn eval_factorial2(&self, arg: &Expr) -> Option<Expr> {
        if !is_number_class(arg) {
            return None;
        }
        let err = || {
            raise_eval(crate::Error::InvalidArgument(
                "argument must be nonnegative integer or negative odd integer".into(),
            ));
            None
        };
        let Some(i) = int_of(arg) else {
            return err();
        };
        if !i.is_negative() {
            let v = i.to_i64()? as u64;
            // For an even number v!! is 2**(v/2)*(v/2)!.
            if !factorial_exact_fits(v / 2) {
                return None;
            }
            return Some(self.big(int_factorial2(v)));
        }
        if !i.is_even() {
            // arg*(-1)**((1 - arg)/2) / factorial2(-arg)
            let m = i.neg().to_i64()? as u64;
            if !factorial_exact_fits(m / 2) {
                return None;
            }
            let sign = if m.div_ceil(2) % 2 == 0 { 1 } else { -1 };
            let num = BigInt::from(sign) * i.to_big();
            return Some(self.number_rat(BigRational::new(num, int_factorial2(m))));
        }
        err()
    }
    fn eval_rf_ff(&self, rising: bool, x: &Expr, k: &Expr) -> Option<Expr> {
        if is_special(x, Special::NaN) || is_special(k, Special::NaN) {
            return Some(self.nan());
        }
        if rising && x.is_one() && int_of(x).is_some() {
            return Some(self.func_(Func::Factorial, vec![k.clone()]));
        }
        if !rising && facts(k).integer() == Some(true) && x == k {
            return Some(self.func_(Func::Factorial, vec![x.clone()]));
        }
        if let Some(kv) = int_of(k) {
            if kv.is_zero() {
                return Some(self.one());
            }
            let inf = is_special(x, Special::Infinity);
            let ninf = is_special(x, Special::NegativeInfinity);
            // These constant-time infinity cases precede the finite
            // product's range conversion, even for arbitrary-size orders.
            if inf || ninf {
                return Some(if ninf && !kv.is_negative() && !kv.is_even() {
                    x.clone()
                } else {
                    self.special(Special::Infinity)
                });
            }
            let n = kv.abs().to_i64()?;
            if !kv.is_negative() {
                // reduce(lambda r, i: r*(x +/- i), range(k), 1)
                let mut r = self.one();
                for i in 0..n {
                    let t = if rising {
                        self.add2_(x, &self.int(i))
                    } else {
                        self.sub_(x, &self.int(i))
                    };
                    r = self.mul_(vec![r, t]);
                }
                return Some(r);
            }
            let mut r = self.one();
            for i in 1..=n {
                let t = if rising {
                    self.sub_(x, &self.int(i))
                } else {
                    self.add2_(x, &self.int(i))
                };
                r = self.mul_(vec![r, t]);
            }
            return Some(self.div_(&self.one(), &r));
        }
        if rising && facts(k).integer() == Some(false) {
            let fx = facts(x);
            if fx.integer() == Some(true) && fx.negative() == Some(true) {
                return Some(self.zero());
            }
        }
        None
    }
    fn binomial_eval_number(&self, n: &Expr, k: &Expr) -> Option<Expr> {
        let kv = int_of(k)?;
        if let Some(nv) = int_of(n).filter(|v| !v.is_negative()) {
            let nb = nv.to_big();
            let mut kb = kv.to_big();
            if kb > nb {
                return Some(self.zero());
            }
            if kb > &nb / 2 {
                kb = &nb - kb;
            }
            return self.binomial_of_integers(&nb, &kb);
        }
        if let Some(nv) = int_of(n) {
            // (-1)**k*binomial(k - n - 1, k)
            let kb = kv.to_big();
            let top: BigInt = &kb - nv.to_big() - 1;
            let small = kb.clone().min(&top - &kb);
            let value = self.binomial_of_integers(&top, &small)?;
            return Some(if kv.is_even() {
                value
            } else {
                self.neg_(&value)
            });
        }
        // d, result = n - k, 1; for i in 1..k: d += 1; result *= d
        let kk = kv.to_i64()? as u64;
        if kk > 1_000_000 {
            return None;
        }
        let mut d = self.sub_(n, k);
        let mut result = self.one();
        for i in 1..=kk {
            if i % 256 == 0
                && let Err(error) = crate::interrupt::check()
            {
                crate::build::defer_error(error);
                return None;
            }
            d = self.add2_(&d, &self.one());
            result = self.mul_(vec![result, d.clone()]);
        }
        Some(self.div_(&result, &self.big(int_factorial(kk))))
    }
    fn binomial_of_integers(&self, n: &BigInt, k: &BigInt) -> Option<Expr> {
        // The value has more than k*log2(n/k) bits: beyond this many, or
        // this many factors, it stays as it is.
        const MOST_BITS: f64 = 1e9;
        const MOST_FACTORS: u64 = 20_000_000;
        let kk = k.to_u64()?;
        if kk as f64 * (n / k.max(&BigInt::one())).bits().saturating_sub(1) as f64 > MOST_BITS
            || kk > MOST_FACTORS
        {
            return None;
        }
        let value = if kk < 128 || (kk <= 1_000_000 && n.to_u64().is_some()) {
            Ok(int_binomial(n, kk))
        } else {
            large_binomial(n, kk)
        };
        match value {
            Ok(value) => Some(self.big(value)),
            Err(error) => {
                crate::build::defer_error(error);
                None
            }
        }
    }
    fn eval_binomial(&self, n: &Expr, k: &Expr) -> Option<Expr> {
        let one = self.one();
        let d = self.sub_(n, k);
        let fnn = facts(n);
        let (n_nonneg, n_isint) = (fnn.nonnegative(), fnn.integer());
        let cond = n_nonneg == Some(true) || n_isint == Some(false);
        let is_zero = |e: &Expr| facts(e).zero() == Some(true);
        if is_zero(k) || (cond && is_zero(&d)) {
            return Some(one);
        }
        if is_zero(&self.sub_(k, &one)) || (cond && is_zero(&self.sub_(&d, &one))) {
            return Some(n.clone());
        }
        let fk = facts(k);
        if fk.integer() == Some(true) {
            if fk.negative() == Some(true)
                || (n_nonneg == Some(true)
                    && n_isint == Some(true)
                    && facts(&d).negative() == Some(true))
            {
                return Some(self.zero());
            }
            if crate::assume::is_number(n) {
                let res = bounded_binomial(self, n, k)?;
                // `res.expand(basic=True) if res else res`
                if res.is_zero() {
                    return Some(res);
                }
                return Some(self.expand_(&res));
            }
            return None;
        }
        // A pole only for a `k` known not to be an integer: binomial(-1, 2) is 1.
        if n_nonneg == Some(false) && n_isint == Some(true) && fk.integer() == Some(false) {
            return Some(self.zoo());
        }
        if crate::assume::is_number(k) {
            // gamma(n + 1)/(gamma(k + 1)*gamma(n - k + 1))
            let g = |e: Expr| self.func_(Func::Gamma, vec![e]);
            let num = g(self.add2_(n, &one));
            let a = g(self.add2_(k, &one));
            let b = g(self.add2_(&d, &one));
            return Some(self.div_(&num, &self.mul_(vec![a, b])));
        }
        None
    }
    fn eval_gamma(&self, arg: &Expr) -> Option<Expr> {
        if !is_number_class(arg) {
            return None;
        }
        if is_special(arg, Special::NaN) {
            return Some(self.nan());
        }
        if is_special(arg, Special::Infinity) {
            return Some(arg.clone());
        }
        if intlike(arg) {
            if facts(arg).positive() == Some(true) {
                let a = self.sub_(arg, &self.one());
                if int_of(&a)
                    .is_some_and(|n| n.to_i64().is_none_or(|n| !factorial_exact_fits(n as u64)))
                {
                    // Preserve Gamma, rather than returning a different
                    // held head through the factorial identity.
                    return None;
                }
                if matches!(arg.as_number(), Some(Number::Float(_)))
                    && !facts(&self.sub_(&self.sub_(arg, &a), &self.one()))
                        .zero()
                        .unwrap_or(false)
                {
                    // Past 2**53 a Float has no predecessor to take the
                    // factorial of; gamma(x) is evaluated as it is.
                    return None;
                }
                return Some(self.func_(Func::Factorial, vec![a]));
            }
            return Some(self.zoo());
        }
        if let Some(Number::Rational(r)) = arg.as_number() {
            if r.denom().to_i64() == Some(2) {
                let p = r.numer().to_big();
                let positive = p.is_positive();
                let mut n: BigInt = p.abs() / BigInt::from(2);
                let (k, coeff) = if positive {
                    (n.clone(), BigInt::one())
                } else {
                    n += 1;
                    let c = if (&n % 2u32).is_zero() {
                        BigInt::one()
                    } else {
                        -BigInt::one()
                    };
                    (n.clone(), c)
                };
                // coeff *= prod(range(3, 2*k, 2))
                let kk = k.to_u64()?;
                let mut prod = BigInt::one();
                let mut j = 3u64;
                while j < 2 * kk {
                    prod *= j;
                    j += 2;
                }
                let coeff = self.big(coeff * prod);
                let sqrt_pi = self.pow_(&self.special(Special::Pi), &self.half());
                let two_n = self.big(BigInt::from(2).pow(n.to_u32()?));
                return Some(if positive {
                    self.div_(&self.mul_(vec![coeff, sqrt_pi]), &two_n)
                } else {
                    self.div_(&self.mul_(vec![two_n, sqrt_pi]), &coeff)
                });
            }
        }
        None
    }
    fn eval_loggamma(&self, z: &Expr) -> Option<Expr> {
        let fz = facts(z);
        if fz.integer() == Some(true) {
            if fz.nonpositive() == Some(true) {
                return Some(self.special(Special::Infinity));
            }
            if fz.positive() == Some(true) {
                let g = self.func_(Func::Gamma, vec![z.clone()]);
                return Some(self.func_(Func::Log, vec![g]));
            }
        } else if fz.rational() == Some(true) {
            let (p, q) = self.as_numer_denom(z);
            if facts(&p).positive() == Some(true) && int_of(&q).and_then(Integer::to_i64) == Some(2)
            {
                // log(sqrt(pi) * 2**(1 - p) * gamma(p) / gamma((p + 1)*S.Half))
                let sqrt_pi = self.pow_(&self.special(Special::Pi), &self.half());
                let two = self.pow_(&self.int(2), &self.sub_(&self.one(), &p));
                let gp = self.func_(Func::Gamma, vec![p.clone()]);
                let h = self.mul_(vec![self.add_(vec![p.clone(), self.one()]), self.half()]);
                let gh = self.func_(Func::Gamma, vec![h]);
                let v = self.div_(&self.mul_(vec![self.mul_(vec![sqrt_pi, two]), gp]), &gh);
                return Some(self.func_(Func::Log, vec![v]));
            }
        }
        if is_special(z, Special::Infinity) {
            return Some(z.clone());
        }
        let a = self.func_(Func::Abs, vec![z.clone()]);
        if is_special(&a, Special::Infinity) {
            return Some(self.zoo());
        }
        if is_special(z, Special::NaN) {
            return Some(self.nan());
        }
        None
    }
    fn is_imaginary_infinity(&self, z: &Expr) -> bool {
        if !matches!(z.node(), Node::Mul(_)) {
            return false;
        }
        let q = self.div_(z, &self.imaginary_unit());
        is_special(&q, Special::Infinity) || is_special(&q, Special::NegativeInfinity)
    }
    fn eval_polygamma(&self, n: &Expr, z: &Expr) -> Option<Expr> {
        if is_special(n, Special::NaN) || is_special(z, Special::NaN) {
            return Some(self.nan());
        }
        let fz = facts(z);
        let fnn = facts(n);
        if is_special(z, Special::Infinity) {
            return Some(if fnn.zero() == Some(true) {
                z.clone()
            } else {
                self.zero()
            });
        }
        if int_of(z).is_some() && fz.nonpositive() == Some(true) {
            return Some(self.zoo());
        }
        if int_of(n).is_some_and(|v| v.to_i64() == Some(-1)) {
            // loggamma(z) - log(2*pi) / 2
            let lg = self.func_(Func::LogGamma, vec![z.clone()]);
            let two_pi = self.mul_(vec![self.int(2), self.special(Special::Pi)]);
            let l = self.div_(&self.func_(Func::Log, vec![two_pi]), &self.int(2));
            return Some(self.sub_(&lg, &l));
        }
        if fnn.zero() == Some(true) {
            if is_special(z, Special::NegativeInfinity) || self.is_imaginary_infinity(z) {
                return Some(self.special(Special::Infinity));
            }
            if let Some(zi) = int_of(z) {
                // harmonic(z - 1) - EulerGamma
                let m = zi.to_i64()? - 1;
                if !harmonic_exact_small(m as u64, 1) {
                    return None;
                }
                let h = self.number_rat(harmonic_rational(m as u64, 1));
                return Some(self.sub_(&h, &self.special(Special::EulerGamma)));
            }
            if let Some(Number::Rational(r)) = z.as_number() {
                let q = r.denom().to_i64().unwrap_or(i64::MAX);
                if q <= 6 {
                    return self.digamma_rational(r.numer(), q);
                }
            }
            return None;
        }
        if fnn.integer() == Some(true) && fnn.nonnegative() == Some(true) {
            let nz = self.unpolarify_(z);
            if *z != nz {
                return Some(self.func_(Func::Polygamma, vec![n.clone(), nz]));
            }
            let integer_argument = int_of(z).is_some();
            let half_argument = matches!(z.as_number(), Some(Number::Rational(r))
                if r.numer().is_one() && r.denom().to_i64() == Some(2));
            // Source constructs factorial(n) only inside a matching
            // integer/half-integer argument rewrite, never for a held
            // polygamma. Its exact value can be arbitrarily expensive.
            if integer_argument || half_argument {
                let n1 = self.add_(vec![n.clone(), self.one()]);
                let sign = self.pow_(&self.int(-1), &n1);
                let c = self.mul_(vec![sign, self.func_(Func::Factorial, vec![n.clone()])]);
                if integer_argument {
                    let zt = self.func_(Func::Zeta, vec![n1, z.clone()]);
                    return Some(self.mul_(vec![c, zt]));
                }
                // (2**(n+1) - 1) * zeta(n + 1)
                let t = self.sub_(&self.pow_(&self.int(2), &n1), &self.one());
                let zt = self.func_(Func::Zeta, vec![n1]);
                return Some(self.mul_(vec![self.mul_(vec![c, t]), zt]));
            }
        }
        None
    }
    fn digamma_rational(&self, p: &Integer, q: i64) -> Option<Expr> {
        let pi = self.special(Special::Pi);
        let pe = self.number(Number::Integer(p.clone()));
        let qe = self.int(q);
        // -EulerGamma - pi * cot(p * pi / q) / 2 - log(q) + Add(...)
        let mut part = self.neg_(&self.special(Special::EulerGamma));
        let ang = self.div_(&self.mul_(vec![pe.clone(), pi.clone()]), &qe);
        let cot = self.func_(Func::Cot, vec![ang]);
        let t = self.div_(&self.mul_(vec![pi.clone(), cot]), &self.int(2));
        part = self.sub_(&part, &t);
        part = self.sub_(&part, &self.func_(Func::Log, vec![qe.clone()]));
        let mut terms = vec![];
        for k in 1..q {
            // cos(2 * k * pi * p / q) * log(2 * sin(k * pi / q))
            let a = self.mul_(vec![self.int(2 * k), pi.clone()]);
            let a = self.div_(&self.mul_(vec![a, pe.clone()]), &qe);
            let c = self.func_(Func::Cos, vec![a]);
            let b = self.div_(&self.mul_(vec![self.int(k), pi.clone()]), &qe);
            let s = self.mul_(vec![self.int(2), self.func_(Func::Sin, vec![b])]);
            terms.push(self.mul_(vec![c, self.func_(Func::Log, vec![s])]));
        }
        part = self.add_(vec![part, self.add_(terms)]);
        let z = BigRational::new(p.to_big(), BigInt::from(q));
        let zero = BigRational::zero();
        if z > zero {
            let n = z.floor();
            let z0 = &z - &n;
            let n = n.to_integer().to_i64()?;
            if n.unsigned_abs() > HARMONIC_EXACT_LIMIT {
                return None;
            }
            let terms: Vec<Expr> = (0..n)
                .map(|k| self.number_rat((&z0 + BigRational::from_integer(k.into())).recip()))
                .collect();
            Some(self.add_(vec![part, self.add_(terms)]))
        } else {
            let one = BigRational::one();
            let n = (&one - &z).floor();
            let z0 = &z + &n;
            let n = n.to_integer().to_i64()?;
            if n.unsigned_abs() > HARMONIC_EXACT_LIMIT {
                return None;
            }
            let terms: Vec<Expr> = (0..n)
                .map(|k| {
                    self.number_rat((&z0 - &one - BigRational::from_integer(k.into())).recip())
                })
                .collect();
            Some(self.sub_(&part, &self.add_(terms)))
        }
    }
    fn eval_harmonic(&self, n: &Expr, m: Option<&Expr>) -> Option<Expr> {
        let one = self.one();
        if let Some(m) = m {
            if m.is_one() && int_of(m).is_some() {
                return Some(self.func_(Func::Harmonic, vec![n.clone()]));
            }
        }
        let m_given = m.is_some();
        let m = m.unwrap_or(&one);
        if facts(n).zero() == Some(true) {
            return Some(self.zero());
        }
        if facts(m).zero() == Some(true) {
            return Some(n.clone());
        }
        if is_special(n, Special::Infinity) {
            if facts(m).negative() == Some(true) {
                return Some(self.nan());
            } else if self.is_le(m, &one) == Some(true) {
                return Some(self.special(Special::Infinity));
            } else if self.is_gt(m, &one) == Some(true) {
                return Some(self.func_(Func::Zeta, vec![m.clone()]));
            }
            return None;
        }
        if let Some(mi) = int_of(m) {
            if !mi.is_positive_int() {
                // (bernoulli(1 - m, n + 1) - bernoulli(1 - m)) / (1 - m)
                let k = usize::try_from(1 - mi.to_i64()?).ok()?;
                let n1 = self.add_(vec![n.clone(), one.clone()]);
                let bx = if n1.is_one() {
                    self.number_rat(bernoulli_numbers(k).pop().expect("nonempty"))
                } else {
                    self.bernoulli_poly_expr(k, &n1)
                };
                let b = self.number_rat(bernoulli_numbers(k).pop().expect("nonempty"));
                let km = self.int(k as i64);
                return Some(self.div_(&self.sub_(&bx, &b), &km));
            }
        }
        if let Some(ni) = int_of(n) {
            if ni.is_negative()
                && (facts(m).integer() == Some(false) || facts(m).nonpositive() == Some(false))
            {
                return Some(if m_given { self.nan() } else { self.zoo() });
            }
            if !ni.is_negative() {
                let nn = u64::try_from(ni.to_i64()?).ok()?;
                if let Some(mi) = int_of(m) {
                    let mi = mi.to_i64()?;
                    if !harmonic_exact_small(nn, mi) {
                        return None;
                    }
                    return Some(self.number_rat(harmonic_rational(nn, mi)));
                }
                if !harmonic_exact_small(nn, 1) {
                    return None;
                }
                let terms = (1..=nn)
                    .map(|k| self.pow_(&self.int(k as i64), &self.neg_(m)))
                    .collect();
                return Some(self.add_(terms));
            }
        }
        None
    }
    fn eval_zeta(&self, s: &Expr, a: Option<&Expr>) -> Option<Expr> {
        if let Some(a) = a {
            if a.is_one() && int_of(a).is_some() {
                return Some(self.func_(Func::Zeta, vec![s.clone()]));
            }
            if is_special(a, Special::NaN) {
                return Some(self.nan());
            }
        }
        if is_special(s, Special::NaN) {
            return Some(self.nan());
        }
        if s.is_one() && int_of(s).is_some() {
            return Some(self.zoo());
        }
        if is_special(s, Special::Infinity) {
            return Some(self.one());
        }
        if a.is_some_and(|a| is_special(a, Special::Infinity)) {
            return self.zeta_at_infinity(s);
        }
        // Construction must not invoke an unbounded exact Bernoulli,
        // polynomial or factorial calculation. Held calls still have a
        // separate numerical evaluator.
        const MAX_EXACT_ZETA_ORDER: i64 = 32_768;
        const MAX_HURWITZ_POLY_ORDER: i64 = 256;
        let sint = int_of(s);
        let one = self.one();
        let a = a.unwrap_or(&one);
        let a_is_one = a.is_one() && int_of(a).is_some();
        if let Some(si) = sint.filter(|v| !v.is_positive_int()) {
            // bernoulli(1 - s, a) / (s - 1). At a == 1 this is the
            // scalar Bernoulli evaluator, including its arbitrary-index
            // parity decisions and allocation/length checks.
            let b = if a_is_one {
                if !s.is_zero() && si.is_even() {
                    return Some(self.zero());
                }
                if si.to_i64()? <= -MAX_EXACT_ZETA_ORDER {
                    return None;
                }
                let m = self.sub_(&one, s);
                self.func_(Func::Bernoulli, vec![m])
            } else {
                let m = 1i64.checked_sub(si.to_i64()?)?;
                if m > MAX_HURWITZ_POLY_ORDER {
                    return None;
                }
                self.bernoulli_poly_expr(m as usize, a)
            };
            return Some(self.div_(&b, &self.sub_(s, &one)));
        }
        if a_is_one {
            if let Some(si) = sint.filter(|v| v.is_even()) {
                // -(2*pi*I)**s * bernoulli(s) / (2*factorial(s))
                // SymPy asks for B_s, not the entire polynomial sequence.
                // Bernoulli's evaluator uses the fast exact bernfrac path for
                // large indices instead of building all preceding rationals.
                let sv = si.to_i64()?;
                if sv > MAX_EXACT_ZETA_ORDER {
                    return None;
                }
                let b = self.func_(Func::Bernoulli, vec![s.clone()]);
                if crate::build::func::eval_error_pending()
                    || crate::build::deferred_error_pending()
                {
                    return None;
                }
                let tpi = self.mul_(vec![
                    self.int(2),
                    self.special(Special::Pi),
                    self.imaginary_unit(),
                ]);
                let p = self.neg_(&self.pow_(&tpi, s));
                let num = self.mul_(vec![p, b]);
                let den = self.mul_(vec![self.int(2), self.big(int_factorial(sv as u64))]);
                return Some(self.div_(&num, &den));
            }
            return None;
        }
        if let (Some(si), Some(ai)) = (sint, int_of(a)) {
            if ai.is_positive_int() {
                // cls(s) - harmonic(a - 1, s); harmonic(1, s) is 1 for any s
                let n = ai.to_i64()? as u64 - 1;
                let h = if n == 1 {
                    BigRational::one()
                } else {
                    let si = si.to_i64()?;
                    if !harmonic_exact_small(n, si) {
                        return None;
                    }
                    harmonic_rational(n, si)
                };
                let z = self.func_(Func::Zeta, vec![s.clone()]);
                return Some(self.sub_(&z, &self.number_rat(h)));
            }
        }
        if int_of(a).is_some_and(|v| !v.is_positive_int()) {
            let fs = facts(s);
            if fs.integer() == Some(false) || fs.nonpositive() == Some(false) {
                return Some(self.nan());
            }
        }
        None
    }
    fn gamma_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Expr {
        let one = self.one();
        let pg0 = |z: Expr| self.func_(Func::Polygamma, vec![self.zero(), z]);
        match f {
            // gamma(x + 1)*polygamma(0, x + 1)
            Func::Factorial => {
                let x1 = self.add_(vec![a[0].clone(), one]);
                let g = self.func_(Func::Gamma, vec![x1.clone()]);
                self.mul_(vec![g, pg0(x1)])
            }
            Func::Gamma => self.mul_(vec![e.clone(), pg0(a[0].clone())]),
            Func::LogGamma => pg0(a[0].clone()),
            Func::Binomial => {
                let (n, k) = (&a[0], &a[1]);
                let b = self.func_(Func::Binomial, vec![n.clone(), k.clone()]);
                let nk1 = self.add_(vec![self.sub_(n, k), one.clone()]);
                let d = if i == 0 {
                    let n1 = self.add_(vec![n.clone(), one]);
                    self.sub_(&pg0(n1), &pg0(nk1))
                } else {
                    let k1 = self.add_(vec![k.clone(), one]);
                    self.sub_(&pg0(nk1), &pg0(k1))
                };
                self.mul_(vec![b, d])
            }
            // polygamma(n + 1, z)
            Func::Polygamma => {
                let n1 = self.add_(vec![a[0].clone(), one]);
                self.func_(Func::Polygamma, vec![n1, a[1].clone()])
            }
            // beta(x, y)*(digamma(x) - digamma(x + y)), and in y
            Func::Beta => {
                let x = a[0].clone();
                let y = a.get(1).cloned().unwrap_or_else(|| x.clone());
                let b = self.func_(Func::Beta, vec![x.clone(), y.clone()]);
                let xy = self.add_(vec![x.clone(), y.clone()]);
                let v = if i == 0 { x } else { y };
                self.mul_(vec![b, self.sub_(&pg0(v), &pg0(xy))])
            }
            // catalan(n)*(polygamma(0, n + 1/2) - polygamma(0, n + 2) + log(4))
            Func::Catalan => {
                let n = &a[0];
                let h = self.add_(vec![n.clone(), self.half()]);
                let n2 = self.add_(vec![n.clone(), self.int(2)]);
                let l4 = self.func_(Func::Log, vec![self.int(4)]);
                let d = self.add_(vec![self.sub_(&pg0(h), &pg0(n2)), l4]);
                self.mul_(vec![e.clone(), d])
            }
            // -s*zeta(s + 1, a)
            _ => {
                let (s, av) = match a.get(1) {
                    Some(av) => (a[0].clone(), av.clone()),
                    None => (a[0].clone(), one.clone()),
                };
                let s1 = self.add_(vec![s.clone(), one]);
                let z = self.func_(Func::Zeta, vec![s1, av]);
                self.mul_(vec![self.neg_(&s), z])
            }
        }
    }
    fn eval_beta(&self, x: &Expr, y: Option<&Expr>) -> Option<Expr> {
        let Some(y) = y else {
            return Some(self.func_(Func::Beta, vec![x.clone(), x.clone()]));
        };
        if !(is_number_class(x) && is_number_class(y)) {
            return None;
        }
        let is_one = |e: &Expr| e.is_one() && int_of(e).is_some();
        if facts(y).zero() == Some(true) || facts(x).zero() == Some(true) {
            return Some(self.zoo());
        }
        if is_one(y) {
            return Some(self.div_(&self.one(), x));
        }
        if is_one(x) {
            return Some(self.div_(&self.one(), y));
        }
        if *y == self.add_(vec![x.clone(), self.one()]) {
            // 1/(x*y*catalan(x))
            let c = self.func_(Func::Catalan, vec![x.clone()]);
            let d = self.mul_(vec![self.mul_(vec![x.clone(), y.clone()]), c]);
            return Some(self.div_(&self.one(), &d));
        }
        let s = self.add_(vec![x.clone(), y.clone()]);
        let fs = facts(&s);
        if fs.integer() == Some(true)
            && fs.negative() == Some(true)
            && facts(x).integer() == Some(false)
            && facts(y).integer() == Some(false)
        {
            return Some(self.zero());
        }
        None
    }
    fn catalan_as_gamma(&self, n: &Expr) -> Expr {
        let p = self.pow_(&self.int(4), n);
        let g1 = self.func_(Func::Gamma, vec![self.add_(vec![n.clone(), self.half()])]);
        let num = self.mul_(vec![p, g1]);
        let gh = self.func_(Func::Gamma, vec![self.half()]);
        let g2 = self.func_(Func::Gamma, vec![self.add_(vec![n.clone(), self.int(2)])]);
        self.div_(&num, &self.mul_(vec![gh, g2]))
    }
    fn eval_catalan(&self, n: &Expr) -> Option<Expr> {
        let f = facts(n);
        if (int_of(n).is_some() && f.nonnegative() == Some(true))
            || (f.noninteger() == Some(true) && f.negative() == Some(true))
        {
            return Some(self.catalan_as_gamma(n));
        }
        if f.integer() == Some(true) && f.negative() == Some(true) {
            let n1 = self.add_(vec![n.clone(), self.one()]);
            if facts(&n1).negative() == Some(true) {
                return Some(self.zero());
            }
            if facts(&n1).zero() == Some(true) {
                return Some(self.rat(Integer::from(-1), Integer::from(2)));
            }
        }
        None
    }
}
