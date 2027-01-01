//! The series methods of the elementary functions: `taylor_term` and the
//! `_eval_nseries` overrides of `exp`, `log`, the trigonometric and
//! hyperbolic functions and their inverses, `Abs`, `sign` and `arg`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::display::text::Excerpt;

use std::sync::Mutex;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

use super::leading::Logx;
use super::nseries::OrderedDict;
use super::*;

/// Bernoulli numbers `B_0, B_1, ...` (with `B_1 = +1/2`, as SymPy's
/// `bernoulli` gives it), computed on demand.
static BERNOULLI: Mutex<Vec<BigRational>> = Mutex::new(Vec::new());

fn bernoulli(n: usize) -> BigRational {
    let mut cache = BERNOULLI.lock().unwrap_or_else(|e| e.into_inner());
    while cache.len() <= n {
        let m = cache.len();
        // sum_{k=0}^{m} C(m+1, k) B_k = 0 (with B_1 = -1/2), for m >= 1.
        if m == 0 {
            cache.push(BigRational::one());
            continue;
        }
        let mut s = BigRational::zero();
        let mut binom = BigInt::one();
        for (k, b) in cache.iter().enumerate() {
            let bk = if k == 1 { -b.clone() } else { b.clone() };
            s += BigRational::from(binom.clone()) * bk;
            binom = binom * BigInt::from(m + 1 - k) / BigInt::from(k + 1);
        }
        let v = -s / BigRational::from(BigInt::from(m + 1));
        cache.push(if m == 1 { -v } else { v });
    }
    cache[n].clone()
}

/// `bernoulli(n)` (with `B_1 = +1/2`).
pub(crate) fn bernoulli_pub(n: usize) -> BigRational {
    bernoulli(n)
}

/// Euler numbers `E_n` (`E_2 = -1`), as SymPy's `euler` gives them.
fn euler(n: usize) -> BigInt {
    if n % 2 == 1 {
        return BigInt::zero();
    }
    // E_m = -sum_{k < m, k even} C(m, k) E_k
    let mut es: Vec<BigInt> = vec![BigInt::one()];
    for m in (2..=n).step_by(2) {
        let mut c = vec![BigInt::one()];
        for i in 1..=m {
            let next = &c[i - 1] * BigInt::from(m - i + 1) / BigInt::from(i);
            c.push(next);
        }
        let mut s = BigInt::zero();
        for k in (0..m).step_by(2) {
            s += &c[k] * &es[k / 2];
        }
        es.push(-s);
    }
    es[n / 2].clone()
}

/// The series of `sign(arg) = arg/Abs(arg)` on the way to 0 in the direction
/// `cdir`, where `arg` isn't 0 at 0 and is known not to stay real. `None` where
/// it stays real, or where that isn't known.
fn complex_sign_nseries(
    c: &Context,
    arg: &Expr,
    x: &Expr,
    n: &Expr,
    logx: Logx,
    cdir: &Expr,
) -> Result<Option<Expr>> {
    let direction = if cdir.is_zero() {
        c.one()
    } else {
        cdir.clone()
    };
    if has(&direction, x) || finite(&direction) != Some(true) || zero(&direction) != Some(false) {
        return Ok(None);
    }
    let radius = c.new_dummy(None, &[(crate::assume::Fact::Positive, true)]);
    let path = c.mul_r(vec![direction.clone(), radius.clone()])?;
    let on_path = c.expand_r(&c.subs1(arg, x, &path)?)?;
    let (re, im) = (c.re_(&on_path), c.im_(&on_path));
    let unresolved = |e: &Expr| has_func(e, Func::Re) || has_func(e, Func::Im);
    if unresolved(&re) || unresolved(&im) || !has(&im, &radius) {
        return Ok(None);
    }
    let two = c.int(2);
    let square = c.add_r(vec![c.pow_r(&re, &two)?, c.pow_r(&im, &two)?])?;
    let size = c.pow_r(&square, &c.div_r(&c.int(-1), &two)?)?;
    let value = c.mul_r(vec![on_path, size])?;
    let series = c.asymptotic_eval_nseries(&value, &radius, n, logx, &c.zero())?;
    let back = c.div_r(x, &direction)?;
    Ok(Some(c.expand_r(&c.subs1(&series, &radius, &back)?)?))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticElementaryContext {
    /// `f.taylor_term(n, x, *previous_terms)` for the built-in function
    /// named `name`, with the last previous term as `prev`.
    fn asymptotic_taylor_term_of(
        &self,
        name: &str,
        n: i64,
        x: &Expr,
        prev: Option<&Expr>,
    ) -> Result<Expr>;
}

impl AsymptoticElementaryContext for crate::Context {
    fn asymptotic_taylor_term_of(
        &self,
        name: &str,
        n: i64,
        x: &Expr,
        prev: Option<&Expr>,
    ) -> Result<Expr> {
        let f = Func::from_name(name).ok_or_else(|| not_impl(format!("taylor_term of {name}")))?;
        self.taylor_term(f, n, x, prev)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticElementaryContextInternal {
    fn num(&self, r: BigRational) -> Expr;
    /// `factorial(k)` as a number.
    fn fact(&self, k: i64) -> Expr;
    /// `RisingFactorial(1/2, k)`.
    fn rf_half(&self, k: i64) -> Expr;
    /// `f.taylor_term(n, x, g)` with one previous term `g` (as
    /// `Function._eval_nseries` calls it).
    fn taylor_term(&self, f: Func, n: i64, x: &Expr, prev: Option<&Expr>) -> Result<Expr>;
    /// `Function.taylor_term(n, x)`, the general method: differentiate
    /// `n` times, `self.subs(x, _x).diff(_x, n).subs(_x, x).subs(x, 0) *
    /// x**n / factorial(n)`.
    fn generic_taylor_term(&self, e: &Expr, n: i64, x: &Expr) -> Result<Expr>;
    /// `_eval_nseries` of the built-in functions.
    #[allow(clippy::too_many_arguments)]
    fn func_eval_nseries(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// The series of `Abs(s)` for `s = c*x**e*(1 + d)` with small `d` and
    /// `x > 0`, where `Abs(z) = z*sign(z)` is not available because `s` is
    /// not known to be real: `Abs(c)*x**e*sqrt((1 + d)*(1 + conjugate(d)))`.
    fn complex_abs_nseries(
        &self,
        s: &Expr,
        lead: (&Expr, &Expr),
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>>;
    /// `exp._eval_nseries`.
    fn exp_eval_nseries(
        &self,
        e: &Expr,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Expr>;
    /// The end of `exp._eval_nseries` for an argument series
    /// `p(x) + O(x**m)` with rational coefficients, `p(0) = 0` and a linear
    /// leading term: SymPy expands `sum(p**i/i!) + O(p**n)`, which is the
    /// series of `exp(p)` truncated at `x**min(m, n)`; its coefficients by
    /// the recurrence of `e' = p'*e` instead.
    fn exp_nseries_rational(
        &self,
        arg_series: &Expr,
        arg0: &Expr,
        cf: &Expr,
        x: &Expr,
        n: &Expr,
    ) -> Option<Result<Expr>>;
    /// `expand_complex(e)`.
    fn expand_cplx(&self, e: &Expr) -> Expr;
    /// `exp(t)._taylor(t, n)`.
    fn exp_taylor(&self, t: &Expr, n: i64) -> Result<Expr>;
    /// `log._eval_nseries`.
    fn log_eval_nseries(
        &self,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `asin._eval_nseries` and `acos._eval_nseries`.
    #[allow(clippy::too_many_arguments)]
    fn asin_acos_nseries(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `atan._eval_nseries` and `acot._eval_nseries`.
    #[allow(clippy::too_many_arguments)]
    fn atan_acot_nseries(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `_eval_nseries` of `asinh`, `acosh`, `atanh` and `acoth`.
    #[allow(clippy::too_many_arguments)]
    fn ahyp_nseries(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
}

impl AsymptoticElementaryContextInternal for crate::Context {
    fn num(&self, r: BigRational) -> Expr {
        self.number(Number::from_big_rational(r))
    }
    fn fact(&self, k: i64) -> Expr {
        let mut v = BigInt::one();
        for i in 2..=k {
            v *= i;
        }
        self.number(Number::Integer(Integer::from(v)))
    }
    fn rf_half(&self, k: i64) -> Expr {
        let mut v = BigRational::one();
        for i in 0..k {
            v *= BigRational::new(BigInt::from(2 * i + 1), BigInt::from(2));
        }
        self.num(v)
    }
    fn taylor_term(&self, f: Func, n: i64, x: &Expr, prev: Option<&Expr>) -> Result<Expr> {
        use Func::*;
        let i = self.imaginary_unit();
        let pi = self.special(Special::Pi);
        let xn = || self.pow_r(x, &self.int_(n));
        let neg1 = |k: i64| self.int(if k % 2 == 0 { 1 } else { -1 });
        let odd_only = |n: i64| n < 0 || n % 2 == 0;
        let even_only = |n: i64| n < 0 || n % 2 == 1;
        let term = |c: Expr| -> Result<Expr> { self.mul_r(vec![c, xn()?]) };
        let b = |k: i64| self.num(bernoulli(k as usize));
        Ok(match f {
            Exp => {
                if n < 0 {
                    return Ok(self.zero());
                }
                if n == 0 {
                    return Ok(self.one());
                }
                if let Some(p) = prev {
                    return self.div_r(&self.mul_r(vec![p.clone(), x.clone()])?, &self.int_(n));
                }
                self.div_r(&xn()?, &self.fact(n))?
            }
            Sin | Sinh => {
                if odd_only(n) {
                    return Ok(self.zero());
                }
                let c = if f == Sin { neg1(n / 2) } else { self.one() };
                term(self.div_r(&c, &self.fact(n))?)?
            }
            Cos | Cosh => {
                if even_only(n) {
                    return Ok(self.zero());
                }
                let c = if f == Cos { neg1(n / 2) } else { self.one() };
                term(self.div_r(&c, &self.fact(n))?)?
            }
            Tan | Tanh => {
                if odd_only(n) {
                    return Ok(self.zero());
                }
                let a = self.pow_r(&self.int(2), &self.int_(n + 1))?;
                let am1 = self.sub_r(&a, &self.one())?;
                let mut c = self.mul_r(vec![a, am1, b(n + 1)])?;
                c = self.div_r(&c, &self.fact(n + 1))?;
                if f == Tan {
                    c = self.mul_r(vec![neg1((n - 1) / 2), c])?;
                }
                term(c)?
            }
            Cot | Coth | Csch => {
                if n == 0 {
                    return self.div_r(&self.one(), x);
                }
                if odd_only(n) {
                    return Ok(self.zero());
                }
                let p2 = self.pow_r(&self.int(2), &self.int_(n + 1))?;
                let c = match f {
                    Cot => self.mul_r(vec![neg1((n + 1) / 2), p2, b(n + 1)])?,
                    Coth => self.mul_r(vec![p2, b(n + 1)])?,
                    _ => {
                        let t =
                            self.sub_r(&self.one(), &self.pow_r(&self.int(2), &self.int_(n))?)?;
                        self.mul_r(vec![self.int(2), t, b(n + 1)])?
                    }
                };
                term(self.div_r(&c, &self.fact(n + 1))?)?
            }
            Sech => {
                if even_only(n) {
                    return Ok(self.zero());
                }
                let e = self.number(Number::Integer(Integer::from(euler(n as usize))));
                term(self.div_r(&e, &self.fact(n))?)?
            }
            Asin | Acos | Asinh | Acosh => {
                if n == 0 && f == Acos {
                    return self.div_r(&pi, &self.int(2));
                }
                if n == 0 && f == Acosh {
                    return self.div_r(&self.mul_r(vec![i, pi])?, &self.int(2));
                }
                if odd_only(n) {
                    return Ok(self.zero());
                }
                let k = (n - 1) / 2;
                let r = self.div_r(&self.rf_half(k), &self.fact(k))?;
                let c = match f {
                    Asin => r,
                    Acos => self.neg_(&r),
                    Asinh => self.mul_r(vec![neg1(k), r])?,
                    _ => self.mul_r(vec![self.neg_(&r), i])?,
                };
                term(self.div_r(&c, &self.int_(n))?)?
            }
            Atan | Acot | Atanh | Acoth => {
                if n == 0 && f == Acot {
                    return self.div_r(&pi, &self.int(2));
                }
                if n == 0 && f == Acoth {
                    return self.div_r(&self.mul_r(vec![self.neg_(&i), pi])?, &self.int(2));
                }
                if odd_only(n) {
                    return Ok(self.zero());
                }
                let c = match f {
                    Atan => neg1((n - 1) / 2),
                    Acot => neg1((n + 1) / 2),
                    _ => self.one(),
                };
                term(self.div_r(&c, &self.int_(n))?)?
            }
            Log => {
                // of log(1 + x)
                if n < 0 {
                    return Ok(self.zero());
                }
                if n == 0 {
                    return Ok(x.clone());
                }
                if let Some(p) = prev {
                    let t = self.div_r(
                        &self.mul_r(vec![self.int_(-n), p.clone(), x.clone()])?,
                        &self.int_(n + 1),
                    )?;
                    return Ok(self.powsimp_e(&t));
                }
                let c = self.int(1 - 2 * (n % 2));
                self.div_r(
                    &self.mul_r(vec![c, self.pow_r(x, &self.int_(n + 1))?])?,
                    &self.int_(n + 1),
                )?
            }
            Asec | Acsc | Asech | Acsch => return self.taylor_term_inverse_recip(f, n, x),
            Sec => {
                // (-1)**k*euler(2*k)/factorial(2*k)*x**(2*k), k = n//2
                if even_only(n) {
                    return Ok(self.zero());
                }
                let k = n / 2;
                let e = self.func_(Euler, vec![self.int_(2 * k)]);
                let c = self.div_r(
                    &self.mul_r(vec![neg1(k), e])?,
                    &self.func_(Factorial, vec![self.int_(2 * k)]),
                )?;
                term(c)?
            }
            Csc => {
                // (-1)**(k - 1)*2*(2**(2*k - 1) - 1)*bernoulli(2*k)*x**(2*k - 1)
                // /factorial(2*k), k = n//2 + 1
                if n == 0 {
                    return self.div_r(&self.one(), x);
                }
                if odd_only(n) {
                    return Ok(self.zero());
                }
                let k = n / 2 + 1;
                let p = self.sub_(&self.pow_(&self.int(2), &self.int_(2 * k - 1)), &self.one());
                let c = self.mul_r(vec![neg1(k - 1), self.int(2), p, b(2 * k)])?;
                let c = self.div_r(&c, &self.func_(Factorial, vec![self.int_(2 * k)]))?;
                term(c)?
            }
            _ => {
                if let Some(t) = self.special_fn_taylor_term(f, n, x) {
                    return Ok(t);
                }
                if f.arity() != 1 {
                    return Err(not_impl(format!("taylor_term of {}", f.name())));
                }
                let e = self.func_(f, vec![x.clone()]);
                return self.generic_taylor_term(&e, n, x);
            }
        })
    }
    fn generic_taylor_term(&self, e: &Expr, n: i64, x: &Expr) -> Result<Expr> {
        let d = self.new_dummy(Some("x"), &[]);
        let t = self.subs1(e, x, &d)?;
        // Function.taylor_term requests one nth derivative: separate diff1
        // calls skip Derivative's final multi-derivative factor normalization.
        let t = self.derivative(&t, &[(d.clone(), self.int_(n))], true)?;
        let t = self.subs1(&self.subs1(&t, &d, x)?, x, &self.zero())?;
        let xn = self.pow_r(x, &self.int_(n))?;
        let f = self.func_(Func::Factorial, vec![self.int_(n)]);
        self.div_r(&self.mul_r(vec![t, xn])?, &f)
    }
    #[allow(clippy::too_many_arguments)]
    fn func_eval_nseries(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        use Func::*;
        let arg = &args[0];
        let pi = self.special(Special::Pi);
        match f {
            Exp => self.exp_eval_nseries(e, arg, x, n, logx),
            Log => self.log_eval_nseries(arg, x, n, logx, cdir),
            Re | Im => self.function_eval_nseries_direction(e, x, n, logx, cdir),
            Sin | Cos => {
                let mut a = arg.clone();
                if let Some(lx) = logx {
                    a = self.subs1(&a, &self.log_(x)?, lx)?;
                }
                let a0 = self.subs1(&a, x, &self.zero())?;
                if has_special(&a0, Special::NaN) || has_special(&a0, Special::ComplexInfinity) {
                    return Err(pole(format!("Cannot expand {} around 0", Excerpt(e))));
                }
                self.asymptotic_function_eval_nseries(e, x, n, logx)
            }
            Tan | Cot => {
                let l = self.asymptotic_limit(arg, x, &self.zero(), "+")?;
                let i = if f == Tan {
                    self.div_r(&self.mul_r(vec![l, self.int(2)])?, &pi)?
                } else {
                    self.div_r(&l, &pi)?
                };
                if truthy(&i) && is_integer_lit(&i) {
                    let r = self.rewrite(e, crate::rewrite::Target::Cos)?;
                    return self.asymptotic_eval_nseries(&r, x, n, logx, &self.zero());
                }
                if f == Tan {
                    self.asymptotic_function_eval_nseries(e, x, n, logx)
                } else {
                    let r = self.rewrite(e, crate::rewrite::Target::Tan)?;
                    self.asymptotic_eval_nseries(&r, x, n, logx, &self.zero())
                }
            }
            Sec | Csc => {
                let g = if f == Sec { Cos } else { Sin };
                let r = self.div_r(&self.one(), &self.func_r(g, vec![arg.clone()])?)?;
                self.asymptotic_eval_nseries(&r, x, n, logx, &self.zero())
            }
            Sinh | Cosh | Tanh | Coth | Sech | Csch => {
                self.asymptotic_function_eval_nseries(e, x, n, logx)
            }
            Asin | Acos => self.asin_acos_nseries(e, f, arg, x, n, logx, cdir),
            Atan | Acot => self.atan_acot_nseries(e, f, arg, x, n, logx, cdir),
            Asinh | Acosh | Atanh | Acoth => self.ahyp_nseries(e, f, arg, x, n, logx, cdir),
            Abs => {
                let (mut direction, exponent) =
                    self.asymptotic_leadterm(arg, x, None, &self.zero())?;
                let lgx = self.log_(x)?;
                let actual_log = logx.is_none() && has(&direction, &lgx);
                if let Some(lx) = logx
                    && has(&direction, &lgx)
                {
                    direction = self.subs1(&direction, &lgx, lx)?;
                }
                let s = self.asymptotic_eval_nseries(arg, x, n, logx, &self.zero())?;
                if let Some(r) =
                    self.complex_abs_nseries(&s, (&direction, &exponent), x, n, logx)?
                {
                    return Ok(r);
                }
                let sign = if actual_log {
                    // No formal `logx` was supplied. Use the eventual
                    // sign of the actual real logarithmic coefficient on
                    // the normalized positive ray, not sign(log(x)) at
                    // arbitrary x or a symbolic stand-in for None.
                    use super::limits::AsymptoticLimitsContext as _;
                    let end = self.asymptotic_limit(&direction, x, &self.zero(), "+")?;
                    let sign = self.func_r(Sign, vec![end])?;
                    if sign != self.one() && sign != self.int(-1) {
                        return Err(not_impl(
                            "could not determine the sign of a logarithmic leading term",
                        ));
                    }
                    sign
                } else {
                    self.func_r(Sign, vec![direction])?
                };
                let r = self.mul_r(vec![sign, s])?;
                self.expand_r(&r)
            }
            Sign => {
                let x0 = self.subs1(arg, x, &self.zero())?;
                if x0 != self.zero() {
                    if let Some(series) = complex_sign_nseries(self, arg, x, n, logx, cdir)? {
                        return Ok(series);
                    }
                    return self.func_r(Sign, vec![x0]);
                }
                let mut cd = cdir.clone();
                if !cd.is_zero() {
                    cd = self.asymptotic_dir(arg, x, &cd)?;
                }
                let re = self.re_(&cd);
                Ok(if self.py_lt(&re, &self.zero())? {
                    self.int(-1)
                } else {
                    self.one()
                })
            }
            Arg => {
                if self.py_le(n, &self.zero())? {
                    return self.asymptotic_order(&self.one(), None);
                }
                self.asymptotic_eval_as_leading_term(e, x, logx, cdir)
            }
            Piecewise | Floor | Ceiling | Frac | Mod | Gamma | LogGamma => Ok(self
                .special_nseries(e, f, args, x, n, logx, cdir)?
                .expect("a special function")),
            Asec | Acsc | Asech | Acsch => self.inverse_recip_nseries(e, f, arg, x, n, logx, cdir),
            Min | Max => Err(not_impl(crate::error_text::filldedent(&format!(
                "The _eval_nseries method should be added to {} to give terms up to O(x**n) at x=0 from the positive direction so it is available when nseries calls it.",
                f.name()
            )))),
            f if f.is_special_fn() => {
                match self.special_fn_nseries(e, f, args, x, n, logx, cdir)? {
                    Some(r) => Ok(r),
                    None => self.asymptotic_function_eval_nseries(e, x, n, logx),
                }
            }
            _ => self.asymptotic_function_eval_nseries(e, x, n, logx),
        }
    }
    fn complex_abs_nseries(
        &self,
        s: &Expr,
        (coefficient, exponent): (&Expr, &Expr),
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>> {
        use crate::assume::Fact;
        // On the ray `x > 0`, where `log(x)` is real too.
        let p = self.new_dummy(Some("p"), &[(Fact::Positive, true)]);
        let l = self.new_dummy(Some("l"), &[(Fact::Real, true)]);
        let mut onto = crate::hash::ExprMap::default();
        onto.insert(x.clone(), p.clone());
        if let Some(lx) = logx {
            onto.insert(lx.clone(), l.clone());
        }
        let on_ray = |e: &Expr| self.xreplace_one(e, &onto);
        let jet = self.remove_o(s);
        if facts(&on_ray(&jet)).extended_real() == Some(true) {
            return Ok(None);
        }
        if facts(exponent).real() != Some(true) || has_illegal(coefficient) {
            return Err(not_impl("the series of an absolute value"));
        }
        if let Some(lx) = logx
            && has(coefficient, lx)
            && facts(&on_ray(coefficient)).extended_real() != Some(true)
        {
            return Err(not_impl("the series of an absolute value"));
        }
        let power = self.pow_r(x, exponent)?;
        let size = self.mul_r(vec![
            self.func_r(Func::Abs, vec![coefficient.clone()])?,
            power.clone(),
        ])?;
        let leading = self.mul_r(vec![coefficient.clone(), power])?;
        // `jet/leading - 1`, with the leading terms cancelled first.
        let tail = self.expand_r(&self.sub_r(&jet, &leading)?)?;
        let leading = self.div_r(&self.one(), &leading)?;
        // Long coefficients as symbols, so that `1/(1 - c)` stays together.
        let (mut own, mut mirrored) = (vec![self.one()], vec![self.one()]);
        let mut back = crate::hash::ExprMap::default();
        for t in self.make_add_args(&tail) {
            let t = on_ray(&self.mul_r(vec![t, leading.clone()])?);
            let (k, rest): (Vec<Expr>, Vec<Expr>) = self
                .make_mul_args(&t)
                .into_iter()
                .partition(|u| !has(u, &p) && !has(u, &l));
            let (k, rest) = (self.mul_r(k)?, self.mul_r(rest)?);
            let conjugate = self.func_r(Func::Conjugate, vec![k.clone()])?;
            let (k, conjugate) = if self.free_symbols(&k).is_empty() {
                (k, conjugate)
            } else {
                let (u, v) = (
                    self.new_dummy(Some("u"), &[]),
                    self.new_dummy(Some("v"), &[]),
                );
                back.insert(u.clone(), k);
                back.insert(v.clone(), conjugate);
                (u, v)
            };
            let rest_conjugate = self.func_r(Func::Conjugate, vec![rest.clone()])?;
            own.push(self.mul_r(vec![k, rest])?);
            mirrored.push(self.mul_r(vec![conjugate, rest_conjugate])?);
        }
        let square = self.expand_r(&self.mul_r(vec![self.add_r(own)?, self.add_r(mirrored)?])?)?;
        let coefficients = back;
        let mut back = crate::hash::ExprMap::default();
        back.insert(p, x.clone());
        if let Some(lx) = logx {
            back.insert(l, lx.clone());
        }
        let square = self.xreplace_one(&square, &back);
        let terms = self.sub_r(n, exponent)?;
        let root = if self.has_free(&square, x) {
            let root = self.pow_r(&square, &self.half())?;
            self.asymptotic_eval_nseries(&root, x, &terms, logx, &self.zero())?
        } else {
            self.one()
        };
        let expanded = self.expand_r(&self.mul_r(vec![size, root])?)?;
        let mut series = vec![self.xreplace_one(&expanded, &coefficients)];
        if jet != *s {
            series.push(self.asymptotic_order_x(&self.pow_r(x, n)?, x)?);
        }
        Ok(Some(self.add_r(series)?))
    }
    fn exp_eval_nseries(
        &self,
        e: &Expr,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Expr> {
        // A deferred argument-series error is not an indeterminate value.
        // Drain it before evaluating exp(NaN) can discard the diagnostic.
        let arg_series = evaluation_result(self.eval_nseries_omitted_cdir(arg, x, n, logx))?;
        if is_order(&arg_series) {
            return self.add_r(vec![self.one(), arg_series]);
        }
        let arg0 = self.asymptotic_limit(&self.remove_o(&arg_series), x, &self.zero(), "+")?;
        if arg0 == self.neg_oo() {
            return super::vanishing_exponential::series(self, e, arg, x, n, logx);
        }
        if arg0 == self.oo() {
            return Ok(e.clone());
        }
        if infinite(&arg0) == Some(true) {
            return Err(pole(format!("Cannot expand {} around 0", Excerpt(e))));
        }
        if sympy_args(&arg0).iter().any(|a| is_func(a, Func::Sign)) {
            return Ok(e.clone());
        }
        let t = self.new_dummy(Some("t"), &[]);
        let mut nterms = n.clone();
        let cf = match self
            .asymptotic_lterm(arg, x, logx, &self.zero())
            .and_then(|l| self.asymptotic_order_x(&l, x))
            .and_then(|o| self.asymptotic_getn(&o))
        {
            Ok(Some(c)) => c,
            Ok(None) => self.zero(),
            Err(err) if matches!(exc(&err), Exc::NotImpl | Exc::Pole) => self.zero(),
            Err(err) => return Err(err),
        };
        // `exp(sqrt(x))` needs twice as many terms, and so does
        // `exp(1 + sqrt(x))`.
        let shift = self.sub_r(&arg_series, &arg0)?;
        let slow = slow_exponent(self, &shift, x, logx)?;
        if let Some(cf) = &slow {
            nterms = terms_up_to(self, n, cf)?;
        } else if truthy(&cf) && self.py_gt(&cf, &self.zero())? {
            nterms = self.ceiling_(&self.div_r(n, &cf)?)?;
        }
        if let Some(r) = self.exp_nseries_rational(&arg_series, &arg0, &cf, x, n) {
            return r;
        }
        let exp_series = self.exp_taylor(&t, self.to_int(&nterms)?)?;
        let mut r = self.mul_r(vec![
            self.exp_(&arg0)?,
            self.subs1(&exp_series, &t, &shift)?,
        ])?;
        let back = match logx {
            Some(lx) => self.subs1(&r, lx, &self.log_(x)?)?,
            None => r.clone(),
        };
        if back == *e {
            return Ok(r);
        }
        let power = if slow.is_some() { &nterms } else { n };
        let o = self.asymptotic_order_x(&self.pow_r(&shift, power)?, x)?;
        if truthy(&cf) && self.py_gt(&cf, &self.one())? {
            let p = self.mul_r(vec![self.sub_r(&cf, &self.one())?, n.clone()])?;
            r = self.add_r(vec![r, self.div_r(&o, &self.pow_r(x, &p)?)?])?;
        } else {
            r = self.add_r(vec![r, o])?;
        }
        r = self.expand_r(&r)?;
        r = self.powsimp_e(&r);
        // r.replace((-1)**w, expand_complex((-1)**w)) for rational w with
        // denominator 3, 4 or 6.
        let m1 = self.int(-1);
        self.replace_walk(&r, false, &mut |p: &Expr| {
            if let Node::Pow([b, w]) = p.node()
                && *b == m1
                && let Some(Number::Rational(q)) = w.as_number()
                && [3, 4, 6].iter().any(|d| *q.denom() == Integer::Small(*d))
            {
                let v = self.expand_cplx(p);
                return Ok(if v == *p { None } else { Some(v) });
            }
            Ok(None)
        })
    }
    fn exp_nseries_rational(
        &self,
        arg_series: &Expr,
        arg0: &Expr,
        cf: &Expr,
        x: &Expr,
        n: &Expr,
    ) -> Option<Result<Expr>> {
        if !arg0.is_zero() || !cf.is_one() {
            return None;
        }
        let n = match n.as_number()? {
            Number::Integer(i) => usize::try_from(i.to_big()).ok().filter(|&n| n > 0)?,
            _ => return None,
        };
        let (p, m) = super::truncated::rational_series(arg_series, x)?;
        if p.first().is_some_and(|c| !c.is_zero()) {
            return None;
        }
        let order = m.map_or(n, |m| m.min(n));
        let e = super::truncated::exp_coeffs(&p, order);
        Some(self.series_from_coeffs(&e, x, order))
    }
    fn expand_cplx(&self, e: &Expr) -> Expr {
        self.expand_with(
            e,
            &crate::build::expand::Hints {
                deep: true,
                power_base: false,
                power_exp: false,
                mul: false,
                log: false,
                multinomial: false,
                basic: false,
                complex: true,
                force: false,
                trig: false,
                factor: false,
            },
        )
    }
    fn exp_taylor(&self, t: &Expr, n: i64) -> Result<Expr> {
        let mut l = vec![];
        let mut g: Option<Expr> = None;
        let nn = self.int_(n);
        for i in 0..n {
            let term = self.taylor_term(Func::Exp, i, t, g.as_ref())?;
            let term = self.asymptotic_nser(&term, t, &nn, None, &self.zero())?;
            l.push(self.remove_o(&term));
            g = Some(term);
        }
        self.add_r(l)
    }
    fn log_eval_nseries(
        &self,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        if arg == x {
            return match logx {
                None => self.log_(x),
                Some(l) => Ok(l.clone()),
            };
        }
        let t = self.new_dummy(Some("t"), &[(crate::assume::Fact::Positive, true)]);
        let cdir = if cdir.is_zero() {
            self.one()
        } else {
            cdir.clone()
        };
        let z = self.subs1(arg, x, &self.mul_r(vec![cdir.clone(), t.clone()])?)?;
        let lx = || -> Result<Expr> {
            match logx {
                None => self.log_(x),
                Some(l) => Ok(l.clone()),
            }
        };
        {
            let k = self.wild("k", &[], vec![], vec![])?;
            let l = self.wild("l", &[], vec![], vec![])?;
            let pat = self.mul_r(vec![k.clone(), self.pow_r(&t, &l)?])?;
            if let Some(r) = self.pattern_match(&z, &pat, false)? {
                let get = |w: &Expr| r.0.iter().find(|(a, _)| a == w).map(|(_, v)| v.clone());
                // SymPy indexes the match dictionary: a zero coefficient
                // can leave its exponent unbound. Do not substitute a Wild
                // back into the series when that lookup fails.
                let kv = get(&k).ok_or_else(|| crate::Error::KeyExpr(k.clone()))?;
                let lv = get(&l).ok_or_else(|| crate::Error::KeyExpr(l.clone()))?;
                if lv != self.zero() && !has(&lv, &t) && !has(&kv, &t) {
                    let mut r = self.mul_r(vec![lv.clone(), lx()?])?;
                    r = self.add_r(vec![r, self.log_(&kv)?])?;
                    r = self.sub_r(&r, &self.mul_r(vec![lv, self.log_(&cdir)?])?)?;
                    return Ok(r);
                }
            }
        }
        let coeff_exp = |term: &Expr, x: &Expr| -> Result<(Expr, Expr)> {
            let mut coeff = self.one();
            let mut exp = self.zero();
            for factor in self.make_mul_args(term) {
                if has(&factor, x) {
                    let (base, e1) = self.as_base_exp(&factor);
                    exp = e1;
                    if base != *x {
                        return match self.asymptotic_leadterm(term, x, None, &self.zero()) {
                            Ok(l) => Ok(l),
                            Err(err) if exc(&err) == Exc::Value => Ok((term.clone(), self.zero())),
                            Err(err) => Err(err),
                        };
                    }
                } else {
                    coeff = self.mul_r(vec![coeff, factor])?;
                }
            }
            Ok((coeff, exp))
        };
        let mut n = n.clone();
        let in_x = |e: &Expr| self.subs1(e, &t, &self.div_r(x, &cdir)?);
        let (a, b) = match self.asymptotic_leadterm(&z, &t, logx, &self.one()) {
            Ok(r) => r,
            Err(err) if matches!(exc(&err), Exc::Value | Exc::NotImpl | Exc::Pole) => {
                let mut s = self.asymptotic_eval_nseries(&z, &t, &n, logx, &self.one())?;
                while is_order(&s) {
                    n = self.add_r(vec![n, self.one()])?;
                    s = self.asymptotic_eval_nseries(&z, &t, &n, logx, &self.one())?;
                }
                let sr = self.remove_o(&s);
                match self.asymptotic_leadterm(&sr, &t, None, &self.one()) {
                    Ok(r) => r,
                    Err(err) if exc(&err) == Exc::Value => (
                        self.asymptotic_lterm(&sr, &t, None, &self.one())?,
                        self.zero(),
                    ),
                    Err(err) => return Err(err),
                }
            }
            Err(err) => return Err(err),
        };
        // These are Python operators in the upstream algorithm, not bare
        // Mul/Add constructors. Leading coefficients can have reflected
        // arithmetic (for example an oscillatory AccumulationBounds).
        let denominator = self.py_mul(&a, &self.py_pow(&t, &b)?)?;
        let ratio = self.py_div(&z, &denominator)?;
        let remainder = self.py_sub(&ratio, &self.one())?;
        let mut p =
            self.asymptotic_eval_nseries(&self.cancel_(&remainder)?, &t, &n, logx, &self.one())?;
        if has_func(&p, Func::Exp) {
            p = self.logcombine(&p, false);
        }
        if is_order(&p) {
            n = self.asymptotic_getn(&p)?.expect("an Order");
        }
        let (_, d) = coeff_exp(&p, &t)?;
        let logx_v = lx()?;
        if positive(&d) != Some(true) {
            let res = self.add_r(vec![
                self.log_(&a)?,
                self.neg_(&self.mul_r(vec![b.clone(), self.log_(&cdir)?])?),
                self.mul_r(vec![b.clone(), logx_v.clone()])?,
            ])?;
            let force = crate::build::expand::Hints {
                deep: true,
                power_base: false,
                power_exp: false,
                mul: false,
                log: true,
                multinomial: false,
                basic: false,
                complex: false,
                force: true,
                trig: false,
                factor: false,
            };
            // The coefficient `log(t)` of `log(log(t))`.
            let res = in_x(&res)?;
            let expr = self.expand_with(&self.log_(arg)?, &force);
            let real_log = self.log_(x)?;
            let _res =
                if !self.could_extract_minus_sign(&a) && self.could_extract_minus_sign(&logx_v) {
                    self.expand_with(
                        &self.subs1(&res, &self.neg_(&logx_v), &self.neg_(&real_log))?,
                        &force,
                    )
                } else {
                    self.expand_with(&self.subs1(&res, &logx_v, &real_log)?, &force)
                };
            if _res == expr {
                return Ok(res);
            }
            let res = if super::branch_side::is_negative(self, &a) && self.im_(&z) != self.zero() {
                // The terms beyond the order still say on which side of the
                // branch cut the argument is.
                let side = self.log_branch_term(&z, &t)?;
                self.add_r(vec![res, side])?
            } else {
                res
            };
            return self.py_add(&res, &self.asymptotic_order_x(&self.pow_r(x, &n)?, x)?);
        }
        let mul = |d1: &OrderedDict, d2: &OrderedDict, n: &Expr| -> Result<OrderedDict> {
            let mut res = OrderedDict::default();
            for (e1, c1) in &d1.0 {
                for (e2, c2) in &d2.0 {
                    let ex = self.add_r(vec![e1.clone(), e2.clone()])?;
                    if self.py_lt(&ex, n)? {
                        res.add(self, &ex, self.mul_r(vec![c1.clone(), c2.clone()])?)?;
                    }
                }
            }
            Ok(res)
        };
        let mut pterms = OrderedDict::default();
        for term in self.make_add_args(&self.remove_o(&p)) {
            let (co1, e1) = coeff_exp(&term, &t)?;
            pterms.add(self, &e1, co1)?;
        }
        let mut k = self.one();
        let mut terms = OrderedDict::default();
        let mut pk = pterms.clone();
        while self.py_lt(&self.mul_r(vec![k.clone(), d.clone()])?, &n)? {
            let coeff = self.div_r(&self.neg_(&self.pow_r(&self.int(-1), &k)?), &k)?;
            for (ex, v) in pk.0.clone() {
                terms.add(self, &ex, self.mul_r(vec![coeff.clone(), v])?)?;
            }
            pk = mul(&pk, &pterms, &n)?;
            k = self.add_r(vec![k, self.one()])?;
        }
        let mut res = self.add_r(vec![
            self.log_(&a)?,
            self.neg_(&self.mul_r(vec![b.clone(), self.log_(&cdir)?])?),
            self.mul_r(vec![b.clone(), logx_v])?,
        ])?;
        for (ex, v) in &terms.0 {
            // res += terms[ex].cancel()*t**ex: the cancelled coefficient
            // may be an AccumBounds, whose arithmetic is not Mul/Add.
            let term = self.py_mul(&self.cancel_(v)?, &self.pow_r(&t, ex)?)?;
            res = self.py_add(&res, &term)?;
        }
        if super::branch_side::is_negative(self, &a) && self.im_(&z) != self.zero() {
            res = self.add_r(vec![res, self.log_branch_term(&z, &t)?])?;
        }
        res = self.subs1(&res, &t, &self.div_r(x, &cdir)?)?;
        self.py_add(&res, &self.asymptotic_order_x(&self.pow_r(x, &n)?, x)?)
    }
    #[allow(clippy::too_many_arguments)]
    fn asin_acos_nseries(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        let pi2 = self.div_r(&pi, &self.int(2))?;
        let one = self.one();
        let arg0 = value_at_zero(self, arg, x)?;
        if arg0 == one || arg0 == self.int(-1) {
            let t = self.new_dummy(Some("t"), &[(crate::assume::Fact::Positive, true)]);
            let t2 = self.pow_r(&t, &self.int(2))?;
            let (inner, arg1) = if arg0 == one {
                (self.sub_r(&one, &t2)?, self.sub_r(&one, arg)?)
            } else {
                (
                    self.add_r(vec![self.int(-1), t2])?,
                    self.add_r(vec![one.clone(), arg.clone()])?,
                )
            };
            let ser = self.rewrite(&self.func_r(f, vec![inner])?, crate::rewrite::Target::Log)?;
            let fl = self.asymptotic_lt0(&arg1, x)?;
            let ser = self.asymptotic_nseries(
                &ser,
                Some(&t),
                &self.zero(),
                self.to_int(&terms_of_root(self, &fl, x, n)?)?,
                "+",
                None,
                &self.zero(),
            )?;
            let g = self.div_r(&self.sub_r(&arg1, &fl)?, &fl)?;
            if self.asymptotic_is_meromorphic(&g, x, &self.zero())? != Some(true) {
                if n.is_zero() {
                    return self.asymptotic_order(&one, None);
                }
                let o = self.asymptotic_order(&self.sqrt_r(x)?, None)?;
                let c = match (f, arg0 == one) {
                    (Func::Asin, true) => pi2,
                    (Func::Asin, false) => self.neg_(&pi2),
                    (_, true) => self.zero(),
                    (_, false) => pi,
                };
                return self.add_r(vec![c, o]);
            }
            let res1 = self.asymptotic_eval_nseries(
                &self.sqrt_r(&self.add_r(vec![one, g])?)?,
                x,
                n,
                logx,
                &self.zero(),
            )?;
            let res = self.expand_r(&self.mul_r(vec![self.remove_o(&res1), self.sqrt_r(&fl)?])?)?;
            let s = self.expand_r(&self.subs1(&self.remove_o(&ser), &t, &res)?)?;
            let s = self.powsimp(&s, false, Combine::All, false);
            return self.add_r(vec![s, self.asymptotic_order_x(&self.pow_r(x, n)?, x)?]);
        }
        let res = self.asymptotic_function_eval_nseries(e, x, n, logx)?;
        if is_special(&arg0, Special::ComplexInfinity) {
            return Ok(res);
        }
        let q = self.sub_r(&one, &self.pow_r(&arg0, &self.int(2))?)?;
        if negative(&q) == Some(true) {
            let cd = if truthy(cdir) {
                cdir.clone()
            } else {
                one.clone()
            };
            let ndir = self.asymptotic_dir(arg, x, &cd)?;
            let im = self.im_(&ndir);
            if negative(&im) == Some(true) {
                if negative(&arg0) == Some(true) {
                    return if f == Func::Asin {
                        self.sub_r(&self.neg_(&pi), &res)
                    } else {
                        self.sub_r(&self.mul_r(vec![self.int(2), pi])?, &res)
                    };
                }
            } else if positive(&im) == Some(true) {
                if positive(&arg0) == Some(true) {
                    return if f == Func::Asin {
                        self.sub_r(&pi, &res)
                    } else {
                        self.neg_r(&res)
                    };
                }
            } else {
                let r = self.rewrite(e, crate::rewrite::Target::Log)?;
                return self.asymptotic_eval_nseries(&r, x, n, logx, cdir);
            }
        }
        Ok(res)
    }
    #[allow(clippy::too_many_arguments)]
    fn atan_acot_nseries(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        let i = self.imaginary_unit();
        let one = self.one();
        let arg0 = value_at_zero(self, arg, x)?;
        if arg0 == i || arg0 == self.neg_(&i) {
            let r = self.rewrite(e, crate::rewrite::Target::Log)?;
            return self.asymptotic_eval_nseries(&r, x, n, logx, cdir);
        }
        let res = self.asymptotic_function_eval_nseries(e, x, n, logx)?;
        let cd = if truthy(cdir) {
            cdir.clone()
        } else {
            one.clone()
        };
        if f == Func::Atan {
            let ndir = self.asymptotic_dir(arg, x, &cd)?;
            if is_special(&arg0, Special::ComplexInfinity) {
                if self.py_gt(&self.re_(&ndir), &self.zero())? {
                    return self.sub_r(&res, &pi);
                }
                return Ok(res);
            }
            let q = self.add_r(vec![one, self.pow_r(&arg0, &self.int(2))?])?;
            if negative(&q) == Some(true) {
                let re = self.re_(&ndir);
                if negative(&re) == Some(true) {
                    if positive(&self.im_(&arg0)) == Some(true) {
                        return self.sub_r(&res, &pi);
                    }
                } else if positive(&re) == Some(true) {
                    if negative(&self.im_(&arg0)) == Some(true) {
                        return self.add_r(vec![res, pi]);
                    }
                } else {
                    let r = self.rewrite(e, crate::rewrite::Target::Log)?;
                    return self.asymptotic_eval_nseries(&r, x, n, logx, cdir);
                }
            }
            return Ok(res);
        }
        if is_special(&arg0, Special::ComplexInfinity) {
            return Ok(res);
        }
        let ndir = self.asymptotic_dir(arg, x, &cd)?;
        if zero(&arg0) == Some(true) {
            if self.py_lt(&self.re_(&ndir), &self.zero())? {
                return self.sub_r(&res, &pi);
            }
            return Ok(res);
        }
        let q = self.add_r(vec![one, self.pow_r(&arg0, &self.int(2))?])?;
        if facts(&arg0).imaginary() == Some(true) && positive(&q) == Some(true) {
            let re = self.re_(&ndir);
            if positive(&re) == Some(true) {
                if positive(&self.im_(&arg0)) == Some(true) {
                    return self.add_r(vec![res, pi]);
                }
            } else if negative(&re) == Some(true) {
                if negative(&self.im_(&arg0)) == Some(true) {
                    return self.sub_r(&res, &pi);
                }
            } else {
                let r = self.rewrite(e, crate::rewrite::Target::Log)?;
                return self.asymptotic_eval_nseries(&r, x, n, logx, cdir);
            }
        }
        Ok(res)
    }
    #[allow(clippy::too_many_arguments)]
    fn ahyp_nseries(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        use Func::*;
        let pi = self.special(Special::Pi);
        let i = self.imaginary_unit();
        let ipi = self.mul_r(vec![i.clone(), pi.clone()])?;
        let one = self.one();
        let m1 = self.int(-1);
        let arg0 = value_at_zero(self, arg, x)?;
        let log_form = || -> Result<Expr> {
            let r = self.rewrite(e, crate::rewrite::Target::Log)?;
            self.asymptotic_eval_nseries(&r, x, n, logx, cdir)
        };
        let special = match f {
            Asinh => arg0 == i || arg0 == self.neg_(&i),
            _ => arg0 == one || arg0 == m1,
        };
        if special {
            return log_form();
        }
        let res = self.asymptotic_function_eval_nseries(e, x, n, logx)?;
        if is_special(&arg0, Special::ComplexInfinity) {
            return Ok(res);
        }
        let cd = if truthy(cdir) {
            cdir.clone()
        } else {
            one.clone()
        };
        match f {
            Asinh => {
                let q = self.add_r(vec![one, self.pow_r(&arg0, &self.int(2))?])?;
                if negative(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let re = self.re_(&ndir);
                    if positive(&re) == Some(true) {
                        if negative(&self.im_(&arg0)) == Some(true) {
                            return self.sub_r(&self.neg_(&res), &ipi);
                        }
                    } else if negative(&re) == Some(true) {
                        if positive(&self.im_(&arg0)) == Some(true) {
                            return self.add_r(vec![self.neg_(&res), ipi]);
                        }
                    } else {
                        return log_form();
                    }
                }
                Ok(res)
            }
            Acosh => {
                if negative(&self.sub_r(&arg0, &one)?) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if negative(&im) == Some(true) {
                        if negative(&self.add_r(vec![arg0.clone(), one])?) == Some(true) {
                            return self.sub_r(&res, &self.mul_r(vec![self.int(2), ipi])?);
                        }
                        return self.neg_r(&res);
                    } else if positive(&im) != Some(true) {
                        return log_form();
                    }
                }
                Ok(res)
            }
            Atanh => {
                let q = self.sub_r(&one, &self.pow_r(&arg0, &self.int(2))?)?;
                if negative(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if negative(&im) == Some(true) {
                        if negative(&arg0) == Some(true) {
                            return self.sub_r(&res, &ipi);
                        }
                    } else if positive(&im) == Some(true) {
                        if positive(&arg0) == Some(true) {
                            return self.add_r(vec![res, ipi]);
                        }
                    } else {
                        return log_form();
                    }
                }
                Ok(res)
            }
            _ => {
                let q = self.sub_r(&one, &self.pow_r(&arg0, &self.int(2))?)?;
                if facts(&arg0).real() == Some(true) && positive(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if negative(&im) == Some(true) {
                        if positive(&arg0) == Some(true) {
                            return self.add_r(vec![res, ipi]);
                        }
                    } else if positive(&im) == Some(true) {
                        if negative(&arg0) == Some(true) {
                            return self.sub_r(&res, &ipi);
                        }
                    } else {
                        return log_form();
                    }
                }
                Ok(res)
            }
        }
    }
}

/// The exponent of the leading power of `x` in `shift` if it's between 0 and 1:
/// `shift**n` is larger than `x**n` then.
pub(super) fn slow_exponent(
    c: &Context,
    shift: &Expr,
    x: &Expr,
    logx: Logx,
) -> Result<Option<Expr>> {
    let root = |e: &Expr| {
        matches!(e.node(), Node::Pow([_, p])
            if p.as_number().is_some_and(|p| !matches!(p, Number::Integer(_))) && has(e, x))
    };
    if !crate::traverse::any_post_order(std::slice::from_ref(shift), root) {
        return Ok(None);
    }
    let exponent = match c
        .asymptotic_lterm(&c.remove_o(shift), x, logx, &c.zero())
        .and_then(|l| c.asymptotic_order_x(&l, x))
        .and_then(|o| c.asymptotic_getn(&o))
    {
        Ok(Some(exponent)) => exponent,
        Ok(None) => return Ok(None),
        Err(err) if matches!(exc(&err), Exc::NotImpl | Exc::Pole) => return Ok(None),
        Err(err) => return Err(err),
    };
    let between =
        positive(&exponent) == Some(true) && positive(&c.sub_r(&c.one(), &exponent)?) == Some(true);
    Ok(between.then_some(exponent))
}

/// The most terms for an argument that starts with a small power of `x`.
const MOST_TERMS: i64 = 500;

/// How many powers of an argument that starts with `x**exponent` there are below
/// `x**n`. An error for too many, as for `exp(x**(1/1000))`.
pub(super) fn terms_up_to(c: &Context, n: &Expr, exponent: &Expr) -> Result<Expr> {
    let terms = c.ceiling_(&c.div_r(n, exponent)?)?;
    if positive(&c.sub_r(&terms, &c.int(MOST_TERMS))?) == Some(true) {
        return Err(not_impl(format!("a series with {terms} terms")));
    }
    Ok(terms)
}

/// How far the series in `t = sqrt(u)` has to go for one up to `x**n`, where
/// `leading` is the leading term of `u`: up to `t**(2*n)` if that's `x`.
pub(super) fn terms_of_root(c: &Context, leading: &Expr, x: &Expr, n: &Expr) -> Result<Expr> {
    let twice = c.mul_r(vec![c.int(2), n.clone()])?;
    match slow_exponent(c, leading, x, None)? {
        Some(exponent) => terms_up_to(c, &twice, &exponent),
        None => c.ceiling_(&twice),
    }
}

/// `arg` at 0. A number is multiplied out, so that `(-E + E*(1 + 2*I))*exp(-1)`
/// is seen to lie on a branch cut.
pub(super) fn value_at_zero(c: &Context, arg: &Expr, x: &Expr) -> Result<Expr> {
    let value = c.subs1(arg, x, &c.zero())?;
    if value.as_number().is_none()
        && matches!(value.node(), Node::Add(_) | Node::Mul(_))
        && !has_illegal(&value)
        && crate::assume::is_number(&value)
    {
        return Ok(c.powsimp_e(&c.expand_r(&value)?));
    }
    Ok(value)
}
