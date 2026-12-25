use bela_core::{Expr, Func, Node};
use bela_polys::domain::Coef;
use num_bigint::BigInt;
use num_traits::{One, ToPrimitive, Zero};

use super::{
    Failure,
    algebra::{Answer, P, Q, Ring, int, integer, rational, scalar},
};

/// a*n + b*k + c. The reciprocals of factorials with `b != 0` bound the support.
#[derive(Clone, Copy, Debug)]
pub(super) struct Affine(i64, i64, i64);

/// The summation range as bounds free of k.
pub(super) struct Range {
    low: Affine,
    high: Affine,
}

impl Range {
    /// `None` unless the range is `c..=a*n + d` with `a >= 1`, `d >= 0`, and
    /// `0 <= c <= d + 1`.
    pub(super) fn new(low: Affine, high: Affine) -> Option<Self> {
        let whole = low.0 == 0 && low.1 == 0 && high.1 == 0 && low.2 >= 0;
        (whole && high.0 >= 1 && high.2 >= 0 && low.2 <= high.2 + 1).then_some(Self { low, high })
    }

    /// Whether `e >= 0` for all n >= 0 and k in the range.
    fn nonnegative(&self, e: Affine) -> bool {
        let end = if e.1 >= 0 { self.low } else { self.high };
        e.0 + e.1 * end.0 >= 0 && e.2 + e.1 * end.2 >= 0
    }
}

impl Affine {
    fn bounded(self) -> Answer<Self> {
        if self.0.abs() <= 4 && self.1.abs() <= 4 && self.2.abs() <= 64 {
            Ok(self)
        } else {
            Err(Failure::Domain)
        }
    }
    pub(super) fn read(ring: &Ring<'_>, e: &Expr, k: usize) -> Answer<Self> {
        let mut out = Self(0, 0, 0);
        for (m, c) in ring.parse(e)?.terms.iter() {
            let q = scalar(c);
            let c = if q.is_integer() {
                q.to_integer().to_i64()
            } else {
                None
            }
            .filter(|x| x.unsigned_abs() <= 64)
            .ok_or(Failure::Domain)?;
            match m.iter().sum::<usize>() {
                0 => out.2 = c,
                1 if m[k] == 1 => out.1 = c,
                1 => out.0 = c,
                _ => return Err(Failure::Domain),
            }
        }
        out.bounded()
    }
    fn sub(self, rhs: Self) -> Answer<Self> {
        Self(self.0 - rhs.0, self.1 - rhs.1, self.2 - rhs.2).bounded()
    }
    fn eval(self, n: i64, k: i64) -> i64 {
        self.0 * n + self.1 * k + self.2
    }
    fn shift(self, n: i64, k: i64) -> Self {
        Self(self.0, self.1, self.eval(n, k))
    }
    fn expr(self, ring: &Ring<'_>, k: usize) -> P {
        let mut p = ring
            .ground(int(self.2))
            .add(&ring.var(k).mul_ground(&Coef::Rat(int(self.1))));
        if k == 1 {
            p = p.add(&ring.var(0).mul_ground(&Coef::Rat(int(self.0))));
        }
        p
    }
}

/// `(a*n + c)/q`.
struct Bound(Affine, i64);

impl Bound {
    fn whole(&self, n: i64) -> Answer<i64> {
        if self.1 == 1 {
            Ok(self.0.eval(n, 0))
        } else {
            Err(Failure::Domain)
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Factor {
    arg: Affine,
    reciprocal: bool,
    /// For `p/q`, no integer, the rising factorial `(p/q)_arg` in place of
    /// `arg!`. It is defined and not zero for every integer.
    start: Option<(i64, i64)>,
}

#[derive(Clone)]
pub(super) struct Kernel {
    a: Q,
    b: Q,
    factors: Vec<Factor>,
}

pub(super) struct Term {
    pub(super) kernel: Kernel,
    pub(super) weight: P,
}

impl Term {
    pub(super) fn parse(ring: &Ring<'_>, e: &Expr, k: usize) -> Answer<Self> {
        let out = Self::parse_with(ring, e, k, None)?;
        if out.kernel.factors.iter().any(|f| f.arg.1.abs() > 1) {
            return Err(Failure::Domain);
        }
        Ok(out)
    }

    /// The term within a summation range, which its support must not leave.
    pub(super) fn parse_in(ring: &Ring<'_>, e: &Expr, k: usize, range: &Range) -> Answer<Self> {
        let out = Self::parse_with(ring, e, k, Some(range))?;
        out.kernel.finite_domain()?;
        let (lo, hi) = out.kernel.bounds();
        let inside = lo
            .iter()
            .any(|Bound(l, q)| l.0 >= 0 && l.2 >= range.low.2 * q)
            && hi
                .iter()
                .any(|Bound(h, q)| range.high.0 * q >= h.0 && range.high.2 * q >= h.2);
        if inside {
            Ok(out)
        } else {
            Err(Failure::Domain)
        }
    }

    fn parse_with(ring: &Ring<'_>, e: &Expr, k: usize, range: Option<&Range>) -> Answer<Self> {
        let mut out = Self {
            kernel: Kernel {
                a: Q::one(),
                b: Q::one(),
                factors: vec![],
            },
            weight: ring.one(),
        };
        out.read(ring, e, 1, (k, range), &mut 128, 0)?;
        if out.weight.is_zero() {
            return Err(Failure::Domain);
        }
        if range.is_some() {
            out.kernel.cancel();
        }
        if out.weight.degree(k) > 12 || out.weight.degree(0) > 12 {
            return Err(Failure::Budget);
        }
        Ok(out)
    }
    /// `arg!**power`. For an `arg = q*m + r` with `m = ±k + ...`, this is
    /// `r!*q**(q*m)` times the rising factorials of length `m` from
    /// `(r + 1)/q, ..., (r + q)/q`, one of which is `m!`: only that one bounds
    /// the support.
    fn split(&mut self, arg: Affine, power: i64) -> Answer<()> {
        let q = arg.1.abs();
        if q < 2 || arg.0 % q != 0 {
            return self.factor(arg, power);
        }
        let r = arg.2.rem_euclid(q);
        let m = Affine(arg.0 / q, arg.1 / q, (arg.2 - r) / q);
        let scale = int(q).pow((q * power) as i32);
        self.kernel.a *= scale.pow(m.0 as i32);
        self.kernel.b *= scale.pow(m.1 as i32);
        let front = Q::from_integer((1..=r).map(BigInt::from).product());
        let front = front.pow(power as i32) * scale.pow(m.2 as i32);
        self.weight = self.weight.mul_ground(&Coef::Rat(front));
        for j in 1..=q {
            if r + j == q {
                self.factor(m, power)?;
            } else {
                self.push(m, power, Some((r + j, q)))?;
            }
        }
        Ok(())
    }
    fn factor(&mut self, arg: Affine, power: i64) -> Answer<()> {
        self.push(arg, power, None)
    }
    fn push(&mut self, arg: Affine, power: i64, start: Option<(i64, i64)>) -> Answer<()> {
        let count = power.unsigned_abs() as usize;
        if self.kernel.factors.len() + count > 24 {
            return Err(Failure::Budget);
        }
        self.kernel.factors.extend((0..count).map(|_| Factor {
            arg,
            reciprocal: power < 0,
            start,
        }));
        Ok(())
    }
    fn read(
        &mut self,
        ring: &Ring<'_>,
        e: &Expr,
        power: i64,
        (k, range): (usize, Option<&Range>),
        fuel: &mut usize,
        depth: usize,
    ) -> Answer<()> {
        *fuel = fuel.checked_sub(1).ok_or(Failure::Budget)?;
        if depth >= 32 || power.unsigned_abs() > 8 {
            return Err(Failure::Budget);
        }
        match e.node() {
            Node::Mul(args) => {
                for v in args {
                    self.read(ring, v, power, (k, range), fuel, depth + 1)?;
                }
                Ok(())
            }
            Node::Pow([a, b]) if integer(b).is_some() => {
                let exp = integer(b)
                    .unwrap()
                    .checked_mul(power)
                    .ok_or(Failure::Budget)?;
                self.read(ring, a, exp, (k, range), fuel, depth + 1)
            }
            Node::Pow([a, b]) => {
                let q = rational(a)
                    .filter(|q| !q.is_zero() && q.numer().bits() <= 16 && q.denom().bits() <= 16)
                    .ok_or(Failure::Domain)?;
                let Affine(a, b, c) = Affine::read(ring, b, k)?;
                self.kernel.a *= q.pow((a * power) as i32);
                self.kernel.b *= q.pow((b * power) as i32);
                if [&self.kernel.a, &self.kernel.b]
                    .iter()
                    .any(|q| q.numer().bits() > 256 || q.denom().bits() > 256)
                {
                    return Err(Failure::Budget);
                }
                self.weight = self
                    .weight
                    .mul_ground(&Coef::Rat(q.pow((c * power) as i32)));
                ring.bound(&self.weight)
            }
            Node::Func(Func::Factorial, args) if args.len() == 1 => {
                let arg = Affine::read(ring, &args[0], k)?;
                if range.is_some_and(|range| range.nonnegative(arg)) {
                    self.split(arg, power)
                } else {
                    self.factor(arg, power)
                }
            }
            Node::Func(Func::Binomial, args) if args.len() == 2 => {
                let top = Affine::read(ring, &args[0], k)?;
                let bottom = Affine::read(ring, &args[1], k)?;
                if let Some(range) = range {
                    // Within the range the factorials are the binomial
                    // coefficient if its top isn't negative. In a
                    // denominator it must have no zero there.
                    let rest = top.sub(bottom)?;
                    if !range.nonnegative(top)
                        || power < 0 && !(range.nonnegative(bottom) && range.nonnegative(rest))
                    {
                        return Err(Failure::Domain);
                    }
                    self.split(bottom, -power)?;
                    self.split(rest, -power)?;
                    return self.split(top, power);
                }
                if power <= 0 {
                    return Err(Failure::Domain);
                }
                // A negative top would make generalized binomial nonzero
                // outside the factorial support. Prove it cannot happen
                // for k >= 0, OR globally when it does not depend on k.
                // For k < 0 with k-dependent top require the lower
                // argument to be k itself (or a nonpositive translate).
                if top.0 < 0
                    || top.2 < 0
                    || top.1 < 0
                    || (top.1 > 0 && !(bottom.0 == 0 && bottom.1 == 1 && bottom.2 <= 0))
                {
                    return Err(Failure::Domain);
                }
                self.factor(top, power)?;
                self.factor(bottom, -power)?;
                self.factor(top.sub(bottom)?, -power)
            }
            _ if power >= 0 => {
                let p = ring.parse(e)?;
                for _ in 0..power {
                    self.weight = ring.product(&self.weight, &p)?;
                }
                Ok(())
            }
            _ => Err(Failure::Domain),
        }
    }
}

impl Kernel {
    pub(super) fn shift(&self, n: i64, k: i64) -> Self {
        let mut out = self.clone();
        for f in &mut out.factors {
            f.arg = f.arg.shift(n, k);
        }
        out
    }

    /// A common base T and a regular witness base H, for all n shifts.
    /// Each shifted summand and each of H(k), H(k+1) is T times a polynomial.
    /// Given T support [L,U], H support is [L+1,U] (possibly empty).
    pub(super) fn bases(&self, order: i64) -> (Self, Self) {
        let mut t = self.clone();
        for f in &mut t.factors {
            let delta = f.arg.0 * order;
            f.arg.2 += if f.reciprocal {
                delta.max(0)
            } else {
                delta.min(0)
            };
        }
        let mut h = t.clone();
        for f in &mut h.factors {
            if f.reciprocal {
                f.arg.2 -= f.arg.1.max(0);
            } else {
                f.arg.2 += (-f.arg.1).max(0);
            }
        }
        (t, h)
    }

    /// Numerator and denominator of `self(n+dn,k+dk)/base(n,k)` on
    /// the generic factorial domain. Factorial positions must correspond.
    pub(super) fn ratio(
        &self,
        base: &Self,
        ring: &Ring<'_>,
        k: usize,
        dn: i64,
        dk: i64,
    ) -> Answer<(P, P)> {
        let shifted = self.shift(dn, dk);
        let mut p = ring.ground(self.a.pow(dn as i32) * self.b.pow(dk as i32));
        let mut q = ring.one();
        for (from, to) in base.factors.iter().zip(&shifted.factors) {
            let d = to.arg.2 - from.arg.2;
            let put_in_p = (d >= 0) != to.reciprocal;
            let target = if put_in_p { &mut p } else { &mut q };
            for c in (from.arg.2.min(to.arg.2) + 1)..=from.arg.2.max(to.arg.2) {
                let mut next = Affine(from.arg.0, from.arg.1, c).expr(ring, k);
                if let Some((p, q)) = from.start {
                    next = next.add(&ring.ground(int(p) / int(q) - int(1)));
                }
                *target = ring.product(target, &next)?;
            }
        }
        if q.is_zero() {
            return Err(Failure::Domain);
        }
        Ok((p, q))
    }

    /// Leave out pairs of a factorial and its reciprocal, which are defined
    /// within the range.
    fn cancel(&mut self) {
        let mut i = 0;
        while i < self.factors.len() {
            let f = self.factors[i];
            let pair = self.factors.iter().position(|g| {
                (g.arg.0, g.arg.1, g.arg.2) == (f.arg.0, f.arg.1, f.arg.2)
                    && g.start == f.start
                    && g.reciprocal
            });
            match pair.filter(|_| !f.reciprocal) {
                Some(j) => {
                    self.factors.swap_remove(i.max(j));
                    self.factors.swap_remove(i.min(j));
                    i = 0;
                }
                None => i += 1,
            }
        }
    }

    /// Bounds of the support, each `arg/q` for a factorial with the slope
    /// `q` or `-q`.
    fn bounds(&self) -> (Vec<Bound>, Vec<Bound>) {
        let mut lo = vec![];
        let mut hi = vec![];
        for f in self
            .factors
            .iter()
            .filter(|f| f.reciprocal && f.start.is_none())
        {
            let Affine(a, b, c) = f.arg;
            if b > 0 {
                lo.push(Bound(Affine(-a, 0, -c), b));
            }
            if b < 0 {
                hi.push(Bound(Affine(a, 0, c), -b));
            }
        }
        (lo, hi)
    }

    pub(super) fn finite_domain(&self) -> Answer<()> {
        let (lo, hi) = self.bounds();
        if lo.is_empty() || hi.is_empty() {
            return Err(Failure::Domain);
        }
        for f in &self.factors {
            let Affine(a, b, c) = f.arg;
            // The reciprocal is zero for the negative integers.
            if f.reciprocal || f.start.is_some() {
                continue;
            }
            let at_least_zero = |Bound(e, q): &Bound| a * q + b * e.0 >= 0 && c * q + b * e.2 >= 0;
            let ok = match b {
                1.. => lo.iter().any(at_least_zero),
                0 => a >= 0 && c >= 0,
                _ => hi.iter().any(at_least_zero),
            };
            if !ok {
                return Err(Failure::Domain);
            }
        }
        Ok(())
    }

    pub(super) fn sum(&self, weight: &P, n: i64) -> Answer<Q> {
        let (lo, hi) = self.bounds();
        let lo = lo
            .into_iter()
            .map(|b| b.whole(n))
            .collect::<Answer<Vec<_>>>()?
            .into_iter()
            .max()
            .ok_or(Failure::Domain)?;
        let hi = hi
            .into_iter()
            .map(|b| b.whole(n))
            .collect::<Answer<Vec<_>>>()?
            .into_iter()
            .min()
            .ok_or(Failure::Domain)?;
        if hi - lo > 512 || lo.abs() > 512 || hi.abs() > 512 {
            return Err(Failure::Budget);
        }
        let nweight = weight.evaluate_in(0, &Coef::Rat(int(n)));
        let mut sum = Q::zero();
        for k in lo..=hi {
            let mut val = self.a.pow(n as i32) * self.b.pow(k as i32);
            for f in &self.factors {
                let arg = f.arg.eval(n, k);
                if f.start.is_some() {
                    return Err(Failure::Domain);
                }
                if !(0..=512).contains(&arg) {
                    return Err(Failure::Budget);
                }
                let fact = Q::from_integer((1..=arg).map(BigInt::from).product());
                if f.reciprocal {
                    val /= fact;
                } else {
                    val *= fact;
                }
            }
            sum += val * scalar(&nweight.evaluate_univariate(&Coef::Rat(int(k))));
        }
        if sum.numer().bits() > 8192 || sum.denom().bits() > 8192 {
            return Err(Failure::Budget);
        }
        Ok(sum)
    }
}
