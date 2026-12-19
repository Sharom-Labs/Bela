use num_bigint::BigInt;
use num_traits::{One, ToPrimitive, Zero};
use bela_core::{Expr, Func, Node};
use bela_polys::domain::Coef;

use super::{
    Failure,
    algebra::{Answer, P, Q, Ring, int, integer, rational, scalar},
};

/// a*n + b*k + c. Only k slopes 0 and ±1 are admitted, so all
/// support bounds and all numerator domain tests are integer affine.
#[derive(Clone, Copy, Debug)]
pub(super) struct Affine(i64, i64, i64);

impl Affine {
    fn bounded(self) -> Answer<Self> {
        if self.0.abs() <= 4 && self.1.abs() <= 1 && self.2.abs() <= 64 {
            Ok(self)
        } else {
            Err(Failure::Domain)
        }
    }
    fn read(ring: &Ring<'_>, e: &Expr, k: usize) -> Answer<Self> {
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

#[derive(Clone, Copy)]
pub(super) struct Factor {
    arg: Affine,
    reciprocal: bool,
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
        let mut out = Self {
            kernel: Kernel {
                a: Q::one(),
                b: Q::one(),
                factors: vec![],
            },
            weight: ring.one(),
        };
        out.read(ring, e, 1, k, &mut 128, 0)?;
        if out.weight.is_zero() {
            return Err(Failure::Domain);
        }
        if out.weight.degree(k) > 12 || out.weight.degree(0) > 12 {
            return Err(Failure::Budget);
        }
        Ok(out)
    }
    fn factor(&mut self, arg: Affine, power: i64) -> Answer<()> {
        let count = power.unsigned_abs() as usize;
        if self.kernel.factors.len() + count > 24 {
            return Err(Failure::Budget);
        }
        self.kernel.factors.extend((0..count).map(|_| Factor {
            arg,
            reciprocal: power < 0,
        }));
        Ok(())
    }
    fn read(
        &mut self,
        ring: &Ring<'_>,
        e: &Expr,
        power: i64,
        k: usize,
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
                    self.read(ring, v, power, k, fuel, depth + 1)?;
                }
                Ok(())
            }
            Node::Pow([a, b]) if integer(b).is_some() => {
                let exp = integer(b)
                    .unwrap()
                    .checked_mul(power)
                    .ok_or(Failure::Budget)?;
                self.read(ring, a, exp, k, fuel, depth + 1)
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
                self.factor(Affine::read(ring, &args[0], k)?, power)
            }
            Node::Func(Func::Binomial, args) if args.len() == 2 => {
                let top = Affine::read(ring, &args[0], k)?;
                let bottom = Affine::read(ring, &args[1], k)?;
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
                *target = ring.product(target, &Affine(from.arg.0, from.arg.1, c).expr(ring, k))?;
            }
        }
        if q.is_zero() {
            return Err(Failure::Domain);
        }
        Ok((p, q))
    }

    fn bounds(&self) -> (Vec<Affine>, Vec<Affine>) {
        let mut lo = vec![];
        let mut hi = vec![];
        for f in self.factors.iter().filter(|f| f.reciprocal) {
            let Affine(a, b, c) = f.arg;
            if b == 1 {
                lo.push(Affine(-a, 0, -c));
            }
            if b == -1 {
                hi.push(Affine(a, 0, c));
            }
        }
        (lo, hi)
    }

    pub(super) fn finite_domain(&self) -> Answer<()> {
        let (lo, hi) = self.bounds();
        let ge_zero = |a: i64, c: i64| a >= 0 && c >= 0;
        if lo.is_empty() || hi.is_empty() {
            return Err(Failure::Domain);
        }
        for f in &self.factors {
            let Affine(a, b, c) = f.arg;
            if f.reciprocal && b != 0 {
                continue;
            }
            let ok = match b {
                1 => lo.iter().any(|l| ge_zero(a + l.0, c + l.2)),
                -1 => hi.iter().any(|u| ge_zero(a - u.0, c - u.2)),
                _ => ge_zero(a, c),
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
            .map(|f| f.eval(n, 0))
            .max()
            .ok_or(Failure::Domain)?;
        let hi = hi
            .into_iter()
            .map(|f| f.eval(n, 0))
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
