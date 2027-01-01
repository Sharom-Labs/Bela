//! `Pow(b, e)`: `Pow.__new__` and the `_eval_power` method of each class.

// Branches are kept in the same shape as the SymPy code they port, so
// the two can be compared side by side.
#![allow(
    clippy::if_same_then_else,
    clippy::collapsible_if,
    clippy::collapsible_else_if
)]

mod expansion;
mod factor;
mod infinity;
mod nested_powers;
mod numbers;
mod products;
mod special_values;
mod sums;

use num_traits::Zero;

use super::add::is_special;
use super::num::Coeff;
use crate::assume::facts;
use crate::expr::{Context, Expr, Func, Node, Special};
use bela_mp::elefun::mpf_pow;
use bela_mp::mpc::mpc_pow;
use bela_mp::mpf::mpf_pow_int;

use crate::number::{Float, Integer, Number, RND};
use crate::order::sympy_args;

/// Entries kept in the `n**(p/q)` memo before it is cleared.
const ROOT_POW_LIMIT: usize = 4096;

type RootPowMemo = std::collections::HashMap<
    (crate::build::memo::ContextKey, Integer, Integer, Integer),
    Option<Expr>,
>;

thread_local! {
    /// `n**(p/q)` by (context and construction profile, n, p, q).
    static ROOT_POW: std::cell::RefCell<RootPowMemo> = std::cell::RefCell::new(RootPowMemo::new());
}

pub(super) fn clear_memo() {
    ROOT_POW.with(|m| m.borrow_mut().clear());
}

impl Context {
    /// Flattening a sum or product may encounter a deliberately held exact
    /// power. Do not materialize an enormous integer merely to collect its
    /// coefficient. Explicit power evaluation still uses `pow_` directly.
    pub(super) fn assoc_pow(&self, b: &Expr, e: &Expr) -> Expr {
        const IMPLICIT_POWER_BITS: u64 = 1 << 20;
        if let (Some(Number::Integer(base)), Some(Number::Integer(exp))) =
            (b.as_number(), e.as_number())
            && base.bit_length() > 1
            && exp.to_i64().is_none_or(|k| {
                k.unsigned_abs().saturating_mul(base.bit_length()) > IMPLICIT_POWER_BITS
            })
        {
            return self.raw_pow(b, e);
        }
        self.pow_(b, e)
    }

    /// `Pow(b, e)`.
    pub fn pow_(&self, b: &Expr, e: &Expr) -> Expr {
        if let Some((family, _)) = crate::ext::flagged(b, crate::ext::flags::POWER)
            && let Some(r) = family.power(self, b, e)
        {
            return match r {
                Ok(r) => r,
                Err(err) => {
                    super::defer_error(err);
                    self.nan()
                }
            };
        }
        let ec = Coeff::of(e);
        if ec == Some(Coeff::Zoo) {
            return self.nan();
        }
        if ec == Some(Coeff::Inf) {
            if let Some(r) = self.pow_infinity(b) {
                return r;
            }
        }
        if e.is_zero() {
            return self.one();
        }
        if e.is_one() {
            return b.clone();
        }
        // A symbol to an integer (`x**2`, the commonest power of the
        // polynomial code) evaluates in fewer steps than a memo lookup and
        // entry take.
        if matches!(b.node(), Node::Symbol(_)) && matches!(e.as_number(), Some(Number::Integer(_)))
        {
            return self.pow_evaluated(b, e, ec);
        }
        // `Pow.__new__`'s cacheit (the constructor memo).
        super::ctor_memo::memo(
            self,
            super::ctor_memo::Ctor::Pow,
            vec![b.clone(), e.clone()],
            |args| self.pow_evaluated(&args[0], &args[1], ec),
        )
    }

    /// `Pow(b, e)` past the dimension and matrix bases and the exponents
    /// 0 and 1 (`ec` is the exponent's coefficient).
    fn pow_evaluated(&self, b: &Expr, e: &Expr, ec: Option<Coeff>) -> Expr {
        if ec.as_ref().is_some_and(Coeff::is_minus_one) && Coeff::of(b).is_some_and(|c| c.is_zero())
        {
            return self.zoo();
        }
        if crate::calculus::accumbounds::is_accum(e) && is_special(b, Special::E) {
            let (lo, hi) = (&e.args()[0], &e.args()[1]);
            let r = self.accum_new(&self.pow_(b, lo), &self.pow_(b, hi));
            return r.unwrap_or_else(|err| {
                super::defer_error(err);
                self.nan()
            });
        }
        let mut b = b.clone();
        // A numeric base with an integer exponent ends up positive:
        // (-2)**2 -> 2**2, (-2*sqrt(3))**3 -> -(2*sqrt(3))**3.
        let integer_exp = ec.as_ref().is_some_and(Coeff::is_integer)
            || (matches!(e.node(), Node::Symbol(_)) && facts(e).integer() == Some(true));
        let numeric_base = Coeff::of(&b).is_some_and(|c| c.is_number_class())
            || (matches!(b.node(), Node::Mul(_)) && crate::assume::is_number(&b));
        if integer_exp && numeric_base && self.could_extract_minus_sign(&b) {
            let f = facts(e);
            if f.even() == Some(true) {
                b = self.neg_(&b);
            } else if f.odd() == Some(true) {
                let p = self.pow_(&self.neg_(&b), e);
                return self.neg_(&p);
            }
        }
        if is_special(&b, Special::NaN) || is_special(e, Special::NaN) {
            return self.nan();
        }
        if b.is_one() {
            // `abs(e).is_infinite`: |e| is infinite exactly when e is, so a
            // number proved finite gives 1 without evaluating Abs(e), which
            // splits a complex e into real and imaginary parts and probes
            // their signs numerically (seconds for nested logarithms).
            if crate::assume::is_number(e)
                && (facts(e).finite() == Some(true)
                    || crate::ext::certified_finite::certified_finite(e))
            {
                return self.one();
            }
            if facts(e).infinite() == Some(true)
                || facts(&self.func_(Func::Abs, vec![e.clone()])).infinite() == Some(true)
            {
                return self.nan();
            }
            if e.has_extended_symbol() && facts(e).finite() != Some(true) {
                // A declared extended-real exponent can specialize to an
                // infinity even when its current value isn't known.
                return self.raw_pow(&b, e);
            }
            return self.one();
        }
        // Recognize E: b**(c/log(b)) -> E**c.
        if !is_atom(e) && !is_special(&b, Special::E) {
            if let Some(num) = self.exponent_over_log(e, &b) {
                return self.pow_(&self.special(Special::E), &num);
            }
        }
        // AccumBounds._eval_power
        if crate::calculus::accumbounds::is_accum(&b) {
            return self.accum_pow(&b, e).unwrap_or_else(|err| {
                super::defer_error(err);
                self.nan()
            });
        }
        if let Some(r) = self.eval_power(&b, e) {
            return r;
        }
        let r = self.raw_pow(&b, e);
        // The constructor postprocessors (quantum states and tensor
        // products).
        if let Some(ext) = crate::ext::opaque::pow_postprocessor(&b, e) {
            return ext.postprocess_pow(self, &r).unwrap_or_else(|err| {
                super::defer_error(err);
                self.nan()
            });
        }
        r
    }

    /// `b**oo` where it evaluates (`Pow.__new__`).
    fn pow_infinity(&self, b: &Expr) -> Option<Expr> {
        let (one, minus_one) = (self.one(), self.int(-1));
        if self.is_gt(b, &one) == Some(true) {
            return Some(self.special(Special::Infinity));
        }
        if self.is_gt(b, &minus_one) == Some(true) && self.is_lt(b, &one) == Some(true) {
            return Some(self.zero());
        }
        if self.is_lt(b, &minus_one) == Some(true) {
            match facts(b).finite() {
                Some(true) => return Some(self.zoo()),
                Some(false) => return Some(self.nan()),
                None => {}
            }
        }
        None
    }

    /// The exponent `c*num` when `e` is `c*num/log(b)` (or the `log` of a
    /// negative base, `c*num/(log(-b) + s*I*pi)`), so `b**e = E**(c*num)`.
    fn exponent_over_log(&self, e: &Expr, b: &Expr) -> Option<Expr> {
        let ft = self.factor_terms(e, false, false, false);
        let (c, ex) = self.as_coeff_mul(&ft);
        let (num, den) = self.fraction(&ex, false);
        let ok = match den.node() {
            Node::Func(Func::Log, a) => a[0] == *b,
            Node::Add(_) => {
                let s = self.func_(Func::Sign, vec![self.im_(b)]);
                match s.as_number() {
                    Some(n) if !n.is_zero() => {
                        let nb = self.neg_(&self.factor_terms(b, false, false, false));
                        let ipi = self.mul_(vec![
                            s.clone(),
                            self.imaginary_unit(),
                            self.special(Special::Pi),
                        ]);
                        den == self.add_(vec![self.func_(Func::Log, vec![nb]), ipi])
                    }
                    _ => false,
                }
            }
            _ => false,
        };
        ok.then(|| self.coeff_times(&c, &num))
    }

    /// `b._eval_power(e)` for the class of `b`.
    pub fn eval_power(&self, b: &Expr, e: &Expr) -> Option<Expr> {
        match b.node() {
            Node::Compound(crate::expr::Compound::Order, _) => match self.order_eval_power(b, e) {
                Ok(r) => r,
                Err(err) => {
                    super::defer_error(err);
                    Some(self.nan())
                }
            },
            Node::Number(Number::Integer(i)) => match i.to_i64() {
                Some(0) => self.zero_power(e),
                Some(1) => Some(b.clone()),
                Some(-1) => self.neg_one_power(e),
                _ => self.integer_power(i, e),
            },
            Node::Number(Number::Rational(_)) => self.rational_power(b, e),
            Node::Number(Number::Float(f)) => self.float_power(f, e),
            Node::Special(s) => self.special_power(*s, e),
            Node::Pow(_) => self.pow_power(b, e),
            Node::Mul(_) => self.mul_power(b, e),
            Node::Add(_) => self.add_power(b, e),
            Node::Opaque(c, _) if let Some(ext) = c.ext() => ext.power(self, b, e),
            // A user class's `_eval_power`.
            Node::Opaque(c, _) if c.has(crate::opaque::hooks::POWER) => {
                c.def().power(b, e).filter(|r| self.owns(r))
            }
            Node::Opaque(c, _) if !c.is_expr() => {
                super::defer_error(crate::Error::Attribute(format!(
                    "'{}' object has no attribute '_eval_power'",
                    c.name()
                )));
                None
            }
            // A user subclass of `Symbol` with an `_eval_power` (`Pauli`).
            Node::Symbol(s)
                if s.subclass()
                    .is_some_and(|c| c.has(crate::opaque::hooks::POWER)) =>
            {
                let c = s.subclass()?;
                c.def().power(b, e).filter(|r| self.owns(r))
            }
            // `Piecewise._eval_power`: each expression to the power. A
            // `true`/`false` piece's `__pow__` is `BooleanAtom._noop`.
            Node::Func(Func::Piecewise, pairs) => {
                if pairs.iter().any(|p| {
                    matches!(super::piecewise::pair(p), Some((x, _)) if matches!(x.node(), Node::Special(s) if s.is_boolean()))
                }) {
                    super::defer_error(crate::Error::Type(
                        "BooleanAtom not allowed in this context.".into(),
                    ));
                    return None;
                }
                Some(self.piecewise_map(b, |x| self.pow_(x, e)))
            }
            // exp_polar._eval_power: self.func(self.args[0]*other)
            Node::Func(Func::ExpPolar, a) => Some(self.func_(
                Func::ExpPolar,
                vec![self.mul_(vec![a[0].clone(), e.clone()])],
            )),
            Node::Func(Func::Exp, _) => {
                // ExpBase._eval_power
                let (base, exp) = self.as_base_exp(b);
                self.pow_power(&self.raw_pow(&base, &exp), e)
            }
            Node::Func(Func::Abs, a) => {
                // Abs._eval_power
                let fa = facts(&a[0]);
                let fe = facts(e);
                if fa.extended_real() == Some(true) && fe.integer() == Some(true) {
                    if fe.even() == Some(true) {
                        return Some(self.pow_(&a[0], e));
                    }
                    if !e.as_number().is_some_and(Number::is_minus_one)
                        && matches!(e.as_number(), Some(Number::Integer(_)))
                    {
                        let e1 = self.sub_(e, &self.one());
                        let p = self.pow_(&a[0], &e1);
                        return Some(self.mul_(vec![p, b.clone()]));
                    }
                }
                None
            }
            Node::Func(Func::Sign, a) => {
                // sign._eval_power: 1 for a nonzero real argument and an even
                // integer exponent (sign(I) is I, whose square is -1)
                let fe = facts(e);
                (facts(&a[0]).extended_real() == Some(true)
                    && crate::assume::fuzzy_not(facts(&a[0]).zero()) == Some(true)
                    && fe.integer() == Some(true)
                    && fe.even() == Some(true))
                .then(|| self.one())
            }
            Node::Func(Func::KroneckerDelta, _) => {
                // KroneckerDelta._eval_power
                let fe = facts(e);
                if fe.positive() == Some(true) {
                    return Some(b.clone());
                }
                (fe.negative() == Some(true) && !e.as_number().is_some_and(Number::is_minus_one))
                    .then(|| self.div_(&self.one(), b))
            }
            _ => None,
        }
    }
}

/// SymPy's `is_polar`: True for `exp_polar`, `polar_lift` and
/// `principal_branch`, `Mul._eval_is_polar` (a bool) for products, the
/// base's for powers, and unknown otherwise.
fn is_polar(e: &Expr) -> Option<bool> {
    crate::assume::ask(e, crate::assume::Fact::Polar)
}

/// SymPy's `is_Number` (numbers, `oo`, `-oo` and `nan`).
fn is_number_class(e: &Expr) -> bool {
    Coeff::of(e).is_some_and(|c| c.is_number_class())
}

fn is_atom(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Number(_) | Node::Symbol(_) | Node::Special(_)
    )
}

/// `_half(e)` in `Pow._eval_power`: an exponent with denominator 2.
fn is_half(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Rational(r)) if r.denom() == &Integer::Small(2))
}

/// `re(b).is_extended_nonnegative`: an unknown fact stays unknown.
/// A relational comparison would introduce an additional numeric proof (and
/// possible exceptions) which Pow._eval_power does not request.
fn re_nonnegative(c: &Context, b: &Expr) -> Option<bool> {
    facts(&c.re_(b)).extended_nonnegative()
}

/// `sympy.ntheory.perfect_power(n)`: `(b, e)` with `n = b**e` and the
/// largest possible `e > 1`.
///
/// With `n = r**E` and `r` not a perfect power, `n` is a `k`th power
/// exactly when `k | E`, so taking prime roots while they are exact finds
/// `(r, E)` with far fewer roots than trying every `e` from the top.
pub fn perfect_power(n: &Integer) -> Option<(Integer, u32)> {
    if *n < Integer::Small(4) {
        return None;
    }
    let mut r = n.to_big();
    // Every perfect-power exponent divides each prime valuation. For large
    // inputs, a few cheap valuations can rule out thousands of expensive
    // nth-root attempts (factorials are a common log-expansion input).
    let mut exponent_divisor = 0u32;
    if r.bits() > 256 {
        let mut rest = r.clone();
        for prime in [2u32, 3, 5, 7, 11, 13, 17, 19] {
            let valuation = take_valuation(&mut rest, prime);
            exponent_divisor = num_integer::Integer::gcd(&exponent_divisor, &valuation);
            if exponent_divisor == 1 {
                return None;
            }
        }
    }
    let mut e_total: u32 = 1;
    for &p in trial_primes() {
        let p = u32::try_from(p).ok()?;
        if exponent_divisor != 0 && exponent_divisor % p != 0 {
            continue;
        }
        if u64::from(p) > r.bits() {
            break;
        }
        while bela_ntheory::factor::may_be_power(&r, u64::from(p)) {
            if !bela_ntheory::factor::allows_root(&r) {
                // The caller doesn't use the result then.
                return None;
            }
            let root = r.nth_root(p);
            if num_traits::pow::pow(root.clone(), usize::try_from(p).ok()?) != r {
                break;
            }
            r = root;
            e_total = e_total.checked_mul(p)?;
        }
    }
    (e_total > 1).then(|| (Integer::from_big(r), e_total))
}

/// The multiplicity of `prime` in `n` (nonzero), divided out of `n`.
/// Dividing by `prime` once per factor is quadratic for a huge power
/// (`10**(10**6)`); divide by `prime**(2**j)`, largest first.
fn take_valuation(n: &mut num_bigint::BigInt, prime: u32) -> u32 {
    if prime == 2 {
        let v = n.trailing_zeros().unwrap_or(0);
        *n >>= v;
        return u32::try_from(v).unwrap_or(u32::MAX);
    }
    let mut powers = vec![num_bigint::BigInt::from(prime)];
    loop {
        let last = powers.last().expect("a power");
        if 2 * last.bits() > n.bits() + 1 {
            break;
        }
        let next = last * last;
        powers.push(next);
    }
    let mut valuation = 0u32;
    for (j, power) in powers.iter().enumerate().rev() {
        loop {
            let (q, rem) = num_integer::Integer::div_rem(&*n, power);
            if !rem.is_zero() {
                break;
            }
            *n = q;
            valuation = valuation.saturating_add(1 << j);
        }
    }
    valuation
}

/// The primes up to `2**15`, the trial divisors of `factor_trial`.
fn trial_primes() -> &'static [u64] {
    static P: std::sync::OnceLock<Vec<u64>> = std::sync::OnceLock::new();
    P.get_or_init(|| bela_ntheory::sieve((1 << 15) + 1))
}
