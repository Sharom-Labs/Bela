//! The Bernoulli family: `bernoulli`, `euler`, `genocchi` and `andre`
//! (`eval` and the rewrites in terms of `zeta`, `bernoulli`, `genocchi`,
//! `dirichlet_eta` and `polylog`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::seq;
use super::{func_err, int_value, integer, is_int_one, is_int_or_float, is_special, value_error};
use crate::assume::facts;
use crate::error::Error;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::Number;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumbersBernoulliContextInternal {
    /// `n.is_integer is False or n.is_nonnegative is False`.
    fn not_nonneg_int(&self, n: &Expr) -> bool;
    /// `n.is_odd and (n - 1).is_positive`.
    fn odd_above_one(&self, n: &Expr) -> bool;
    /// `bernoulli.eval(n, x=None)`.
    fn eval_bernoulli(&self, n: &Expr, x: Option<&Expr>) -> Option<Expr>;
    /// `euler.eval(n, x=None)`.
    fn eval_euler(&self, n: &Expr, x: Option<&Expr>) -> Option<Expr>;
    /// `genocchi.eval(n, x=None)`.
    fn eval_genocchi(&self, n: &Expr, x: Option<&Expr>) -> Option<Expr>;
    /// `2 * (1 - S(2)**n) * bernoulli(n)`.
    fn genocchi_as_numbers(&self, n: &Expr) -> Expr;
    /// `andre.eval(n)`.
    fn eval_andre(&self, n: &Expr) -> Option<Expr>;
    /// `bernoulli._eval_rewrite_as_zeta`:
    /// `Piecewise((1, Eq(n, 0)), (-n * zeta(1 - n, x), True))`.
    fn bernoulli_as_zeta(&self, n: &Expr, x: Option<&Expr>) -> crate::Result<Expr>;
    /// `genocchi._eval_rewrite_as_bernoulli`.
    fn genocchi_as_bernoulli(&self, n: &Expr, x: Option<&Expr>) -> Expr;
    /// `euler._eval_rewrite_as_genocchi`.
    fn euler_as_genocchi(&self, n: &Expr, x: Option<&Expr>) -> crate::Result<Expr>;
    /// `andre._eval_rewrite_as_zeta`: `2 * gamma(s+1) / (2*pi)**(s+1) *
    /// (zeta(s+1, S.One/4) - cos(pi*s) * zeta(s+1, S(3)/4))`.
    fn andre_as_zeta(&self, s: &Expr) -> Expr;
}

impl NumbersBernoulliContextInternal for crate::Context {
    fn not_nonneg_int(&self, n: &Expr) -> bool {
        let f = facts(n);
        f.integer() == Some(false) || f.nonnegative() == Some(false)
    }
    fn odd_above_one(&self, n: &Expr) -> bool {
        facts(n).odd() == Some(true) && facts(&self.sub_(n, &self.one())).positive() == Some(true)
    }
    fn eval_bernoulli(&self, n: &Expr, x: Option<&Expr>) -> Option<Expr> {
        if bela_core::build::memo::profile::is_native()
            && let Some(x) = x
        {
            // Native polynomial construction is local and bounded. Keep
            // symbolic arguments and larger problems as applications.
            let degree = n.as_number()?.as_integer()?.to_i64()?;
            if !(0..=64).contains(&degree) {
                return None;
            }
            if degree == 0 {
                return Some(self.one());
            }
            let small = match x.as_number()? {
                Number::Integer(x) => x.bit_length() <= 128,
                Number::Rational(x) => {
                    x.numer().bit_length() <= 128 && x.denom().bit_length() <= 128
                }
                _ => false,
            };
            return small.then(|| self.bernoulli_poly_expr(degree as usize, x));
        }
        if x.is_some_and(is_int_one) {
            return Some(self.func_(Func::Bernoulli, vec![n.clone()]));
        }
        if facts(n).zero() == Some(true) {
            return Some(self.one());
        }
        if self.not_nonneg_int(n) {
            if let Some(x) = x {
                if integer(x).is_some() && facts(x).nonpositive() == Some(true) {
                    return Some(self.nan());
                }
            }
            return None;
        }
        if is_special(n, Special::NaN) {
            // NaN is a SymPy Number with undecided integer/sign facts. It
            // reaches int(n) for numbers, but the degree comparison in the
            // polynomial factory for an explicit x. x=1 already redirected
            // to the number constructor above.
            return func_err(Error::Type(
                if x.is_none() {
                    "Cannot convert nan to int"
                } else {
                    "Invalid NaN comparison"
                }
                .into(),
            ));
        }
        match x {
            None => {
                if is_int_one(n) {
                    return Some(self.half());
                }
                if self.odd_above_one(n) {
                    return Some(self.zero());
                }
                if !is_int_or_float(n) {
                    return None;
                }
                // bernfrac calls list_primes(n + 1), which starts with
                // list(range(n + 2)). Validate its length hint and pointer
                // allocation before narrowing the Bernoulli index.
                let index = n.as_number()?;
                let exceeds = |limit: i64| {
                    index.cmp_value(&Number::Integer(crate::number::Integer::Small(limit)))
                        == std::cmp::Ordering::Greater
                };
                if exceeds(isize::MAX as i64 - 2) {
                    return func_err(Error::Overflow(
                        "Python int too large to convert to C ssize_t".into(),
                    ));
                }
                if exceeds((isize::MAX as usize / std::mem::size_of::<usize>()) as i64 - 2) {
                    return func_err(Error::Memory);
                }
                let k = u64::try_from(int_value(n)?).ok()?;
                if k > 1 && k % 2 == 1 {
                    // SymPy's cache lookup fails (KeyError) for odd floats.
                    return None;
                }
                Some(self.number_rat(seq::bernoulli_number(k)))
            }
            Some(x) => {
                if !is_int_or_float(n) {
                    return None;
                }
                let k = usize::try_from(int_value(n)?).ok()?;
                Some(self.bernoulli_poly_expr(k, x))
            }
        }
    }
    fn eval_euler(&self, n: &Expr, x: Option<&Expr>) -> Option<Expr> {
        if facts(n).zero() == Some(true) {
            return Some(self.one());
        }
        if integer(n).is_some_and(|i| i.to_i64() == Some(-1)) {
            return Some(match x {
                None => self.div_(&self.special(Special::Pi), &self.int(2)),
                // digamma((x + 1)/2) - digamma(x/2)
                Some(x) => {
                    let pg = |z: Expr| self.func_(Func::Polygamma, vec![self.zero(), z]);
                    let a = pg(self.div_(&self.add_(vec![x.clone(), self.one()]), &self.int(2)));
                    let b = pg(self.div_(x, &self.int(2)));
                    self.sub_(&a, &b)
                }
            });
        }
        if self.not_nonneg_int(n) {
            return None;
        }
        if matches!(n.node(), Node::Special(Special::NaN)) {
            // `mp.eulernum(nan)` and `int(nan)`.
            return match x {
                None => value_error("cannot convert inf or nan to int"),
                Some(_) => func_err(Error::Type("Cannot convert nan to int".into())),
            };
        }
        match x {
            None => {
                if facts(n).odd() == Some(true) && facts(n).positive() == Some(true) {
                    return Some(self.zero());
                }
                if !is_int_or_float(n) {
                    return None;
                }
                let k = u64::try_from(int_value(n)?).ok()?;
                Some(self.big(super::unless_stopped(|| seq::euler_number(k))?))
            }
            Some(x) => {
                if !is_int_or_float(n) {
                    return None;
                }
                let k = u64::try_from(int_value(n)?).ok()?;
                if let Some(v) = self.eulerpoly_float(k, x) {
                    return Some(v);
                }
                Some(self.rat_poly_expr(&seq::euler_poly(k), x))
            }
        }
    }
    fn eval_genocchi(&self, n: &Expr, x: Option<&Expr>) -> Option<Expr> {
        if x.is_some_and(is_int_one) {
            return Some(self.func_(Func::Genocchi, vec![n.clone()]));
        }
        if self.not_nonneg_int(n) {
            return None;
        }
        match x {
            None => {
                if self.odd_above_one(n) {
                    return Some(self.zero());
                }
                if !is_int_or_float(n) {
                    return None;
                }
                Some(self.genocchi_as_numbers(n))
            }
            Some(x) => {
                if !is_int_or_float(n) {
                    return None;
                }
                let k = u64::try_from(int_value(n)?).ok()?;
                Some(self.rat_poly_expr(&seq::genocchi_poly(k), x))
            }
        }
    }
    fn genocchi_as_numbers(&self, n: &Expr) -> Expr {
        let p = self.sub_(&self.one(), &self.pow_(&self.int(2), n));
        let b = self.func_(Func::Bernoulli, vec![n.clone()]);
        self.mul_(vec![self.mul_(vec![self.int(2), p]), b])
    }
    fn eval_andre(&self, n: &Expr) -> Option<Expr> {
        if is_special(n, Special::NaN) {
            return Some(self.nan());
        }
        if is_special(n, Special::Infinity) {
            return Some(self.special(Special::Infinity));
        }
        if facts(n).zero() == Some(true) {
            return Some(self.one());
        }
        let k = match n.as_number() {
            Some(Number::Integer(i)) => i.to_i64()?,
            Some(Number::Float(f)) if f.is_integer_valued() => {
                let k = int_value(n)?;
                if k == -1 || k == -2 {
                    k
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        if k == -1 {
            return Some(self.neg_(&self.func_(Func::Log, vec![self.int(2)])));
        }
        if k == -2 {
            return Some(self.mul_(vec![self.int(-2), self.special(Special::Catalan)]));
        }
        if k >= 0 && k % 2 == 0 {
            // abs(euler(n))
            return Some(self.big(super::unless_stopped(|| seq::andre_number(k as u64))?));
        }
        if k % 2 != 0 {
            // I**m * Rational(1 - 2**m, 4**m) * zeta(-n)
            let m = -k - 1;
            let im = self.pow_(&self.imaginary_unit(), &self.int(m));
            let r = self.number_rat(seq::andre_factor(m));
            let z = self.func_(Func::Zeta, vec![self.int(-k)]);
            return Some(self.mul_(vec![self.mul_(vec![im, r]), z]));
        }
        None
    }
    fn bernoulli_as_zeta(&self, n: &Expr, x: Option<&Expr>) -> crate::Result<Expr> {
        let one = self.one();
        let x = x.unwrap_or(&one);
        let z = self.func_(Func::Zeta, vec![self.sub_(&one, n), x.clone()]);
        let e = self.mul_(vec![self.neg_(n), z]);
        let eq = self.relational(crate::expr::Compound::Equality, n, &self.zero())?;
        self.piecewise_new(vec![(one.clone(), eq), (e, self.boolean(true))], true)
    }
    fn genocchi_as_bernoulli(&self, n: &Expr, x: Option<&Expr>) -> Expr {
        let one = self.one();
        let xv = x.unwrap_or(&one);
        let f = facts(n);
        if xv.is_one() && f.integer() == Some(true) && f.nonnegative() == Some(true) {
            return self.genocchi_as_numbers(n);
        }
        // 2 * (bernoulli(n, x) - 2**n * bernoulli(n, (x+1) / 2))
        let b1 = self.func_(Func::Bernoulli, vec![n.clone(), xv.clone()]);
        let h = self.div_(&self.add_(vec![xv.clone(), one]), &self.int(2));
        let b2 = self.func_(Func::Bernoulli, vec![n.clone(), h]);
        let t = self.mul_(vec![self.pow_(&self.int(2), n), b2]);
        self.mul_(vec![self.int(2), self.sub_(&b1, &t)])
    }
    fn euler_as_genocchi(&self, n: &Expr, x: Option<&Expr>) -> crate::Result<Expr> {
        let eq = self.relational(crate::expr::Compound::Equality, n, &self.int(-1))?;
        let n1 = self.add_(vec![n.clone(), self.one()]);
        let (first, second) = match x {
            None => {
                let g = self.func_(Func::Genocchi, vec![n1.clone(), self.half()]);
                let t = self.mul_(vec![self.pow_(&self.int(2), n), g]);
                (
                    self.div_(&self.special(Special::Pi), &self.int(2)),
                    self.div_(&self.neg_(&t), &n1),
                )
            }
            Some(x) => {
                let pg = |z: Expr| self.func_(Func::Polygamma, vec![self.zero(), z]);
                let a = pg(self.div_(&self.add_(vec![x.clone(), self.one()]), &self.int(2)));
                let b = pg(self.div_(x, &self.int(2)));
                let g = self.func_(Func::Genocchi, vec![n1.clone(), x.clone()]);
                (self.sub_(&a, &b), self.div_(&self.neg_(&g), &n1))
            }
        };
        self.piecewise_new(vec![(first, eq), (second, self.boolean(true))], true)
    }
    fn andre_as_zeta(&self, s: &Expr) -> Expr {
        let pi = self.special(Special::Pi);
        let s1 = self.add_(vec![s.clone(), self.one()]);
        let g = self.func_(Func::Gamma, vec![s1.clone()]);
        let p = self.pow_(&self.mul_(vec![self.int(2), pi.clone()]), &s1);
        let lead = self.div_(&self.mul_(vec![self.int(2), g]), &p);
        let q = |a: i64| {
            self.rat(
                crate::number::Integer::Small(a),
                crate::number::Integer::Small(4),
            )
        };
        let z1 = self.func_(Func::Zeta, vec![s1.clone(), q(1)]);
        let z3 = self.func_(Func::Zeta, vec![s1, q(3)]);
        let c = self.func_(Func::Cos, vec![self.mul_(vec![pi, s.clone()])]);
        let d = self.sub_(&z1, &self.mul_(vec![c, z3]));
        self.mul_(vec![lead, d])
    }
}
