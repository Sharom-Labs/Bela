//! Euler–Maclaurin enclosures with periodic Bernoulli remainder bounds.
use crate::{Ball, ComplexBall as C, Dyadic, Error, Int, Precision, Result};
use std::cmp::Ordering;

fn parameters(p: Precision) -> Result<(Precision, usize, i64)> {
    if p.bits() > 512 {
        return Err(Error::ResourceLimit);
    }
    let m = p.bits().div_ceil(6) as usize + 5;
    Ok((Precision::new(p.bits() * 2 + 64)?, m, (4 * m) as i64))
}

// B_j/j!, via the reciprocal series of (exp(t)-1)/t.
fn coefficients(m: usize, p: Precision) -> Result<Vec<Ball>> {
    let one = Ball::integer(1)?;
    let mut reciprocal_factorial = vec![one.clone()];
    let mut factorial = Int::from(1);
    for j in 1..=2 * m + 1 {
        factorial *= Int::from(j);
        reciprocal_factorial.push(one.div(&Ball::integer(factorial.clone())?, p)?);
    }
    let mut scaled = vec![one];
    for j in 1..=2 * m {
        if j > 1 && j % 2 == 1 {
            scaled.push(Ball::integer(0)?);
            continue;
        }
        let mut s = Ball::integer(0)?;
        for k in 0..j {
            s = s.add(&scaled[k].mul(&reciprocal_factorial[j - k + 1], p)?, p)?;
        }
        scaled.push(s.neg());
    }
    Ok(scaled)
}

fn inflate(x: C, error: Ball, p: Precision) -> Result<C> {
    let e = Ball::new(Dyadic::integer(0)?, error.abs()?.bounds()?.1)?;
    Ok(C {
        re: x.re.add(&e, p)?,
        im: x.im.add(&e, p)?,
    })
}

impl C {
    // Euler–Maclaurin for log gamma: retain through B_(2m); the periodic
    // remainder has magnitude <= |B_(2m)|/[2m(2m-1) Re(z)^(2m-1)].
    fn stirling_log_gamma(&self, p: Precision, m: usize) -> Result<Self> {
        let b = coefficients(m, p)?;
        let half = Ball::rational(1.into(), 2.into(), p)?;
        let log_tau = Ball::pi(p)?
            .mul(&Ball::integer(2)?, p)?
            .log(p)?
            .mul(&half, p)?;
        let mut sum = self
            .sub(&Self::real(half)?, p)?
            .mul(&self.log(p)?, p)?
            .sub(self, p)?
            .add(&Self::real(log_tau)?, p)?;
        let inv = Self::integer(1)?.div(self, p)?;
        let inv2 = inv.mul(&inv, p)?;
        let mut power = inv;
        let mut factorial = Int::from(1);
        let re = Ball::exact(self.re.bounds()?.0);
        let rinv = Ball::integer(1)?.div(&re, p)?;
        let rinv2 = rinv.mul(&rinv, p)?;
        let mut rpower = rinv;
        for k in 1..=m {
            let c = b[2 * k].mul(&Ball::integer(factorial.clone())?, p)?;
            sum = sum.add(&power.scale(&c, p)?, p)?;
            if k == m {
                return inflate(sum, c.mul(&rpower, p)?, p);
            }
            factorial *= Int::from(2 * k * (2 * k - 1));
            power = power.mul(&inv2, p)?;
            rpower = rpower.mul(&rinv2, p)?;
        }
        Err(Error::ResourceLimit)
    }
    /// Reject an exact pole of gamma (0, -1, -2, ...) before any series
    /// work: no precision can enclose the value there.
    pub(crate) fn reject_gamma_pole(&self) -> Result<()> {
        let at = self.re.midpoint();
        let exact = self.re.is_exact() && self.im.is_exact() && self.im.midpoint().is_zero();
        // A normalized dyadic is an integer when its exponent isn't negative.
        if exact && (at.is_zero() || at.negative() && at.exponent >= 0) {
            return Err(Error::DivisionByZero);
        }
        Ok(())
    }
    fn gamma_shift(&self, n: i64) -> Result<i64> {
        self.reject_gamma_pole()?;
        let lo = self.re.bounds()?.0;
        for k in 0..=n + 128 {
            if lo.compare(&Dyadic::integer(n - k)?)? != Ordering::Less {
                return Ok(k);
            }
        }
        Err(Error::ResourceLimit)
    }
    /// Principal analytic log gamma, cut along the nonpositive real axis.
    pub fn log_gamma(&self, p: Precision) -> Result<Self> {
        let (w, m, n) = parameters(p)?;
        let shift = self.gamma_shift(n)?;
        let mut answer = self
            .add(&Self::integer(shift)?, w)?
            .stirling_log_gamma(w, m)?;
        for k in 0..shift {
            answer = answer.sub(&self.add(&Self::integer(k)?, w)?.log(w)?, w)?;
        }
        answer.scale(&Ball::integer(1)?, p)
    }
    /// Meromorphic gamma, including negative arguments away from poles.
    pub fn gamma(&self, p: Precision) -> Result<Self> {
        let (w, m, n) = parameters(p)?;
        let shift = self.gamma_shift(n)?;
        let mut answer = self
            .add(&Self::integer(shift)?, w)?
            .stirling_log_gamma(w, m)?
            .exp(w)?;
        for k in 0..shift {
            answer = answer.div(&self.add(&Self::integer(k)?, w)?, w)?;
        }
        answer.scale(&Ball::integer(1)?, p)
    }
    /// Riemann zeta on Re(s)>0, excluding the pole at 1.
    pub fn zeta(&self, p: Precision) -> Result<Self> {
        let (w, m, n) = parameters(p)?;
        let l = self.re.bounds()?.0;
        if l.is_zero() || l.negative() {
            return Err(Error::OutsideRealBranch);
        }
        let b = coefficients(m, w)?;
        let mut sum = Self::integer(0)?;
        let s = self.neg();
        for k in 1..n {
            sum = sum.add(&s.scale(&Ball::integer(k)?.log(w)?, w)?.exp(w)?, w)?;
        }
        let logn = Ball::integer(n)?.log(w)?;
        let one = Self::integer(1)?;
        let n1s = one.add(&s, w)?.scale(&logn, w)?.exp(w)?;
        sum = sum.add(&n1s.div(&self.sub(&one, w)?, w)?, w)?;
        let ns = n1s.scale(&Ball::rational(1.into(), n.into(), w)?, w)?;
        sum = sum.add(&ns.scale(&Ball::rational(1.into(), 2.into(), w)?, w)?, w)?;
        let mut power = ns.scale(&Ball::rational(1.into(), n.into(), w)?, w)?;
        let n2inv = Ball::rational(1.into(), (n * n).into(), w)?;
        let mut product = self.clone();
        for k in 1..=m {
            let term = product.mul(&power, w)?.scale(&b[2 * k], w)?;
            sum = sum.add(&term, w)?;
            if k == m {
                // Integral of t^(-Re(s)-2m) from n to infinity.
                let order = (2 * k - 1) as i64;
                let rising = product.mul(&self.add(&Self::integer(order)?, w)?, w)?;
                let q = Ball::exact(l).add(&Ball::integer(order)?, w)?;
                let bound = q
                    .neg()
                    .mul(&logn, w)?
                    .exp(w)?
                    .mul(&b[2 * k].abs()?, w)?
                    .mul(&Ball::exact(rising.magnitude_upper(w)?), w)?
                    .div(&q, w)?;
                return inflate(sum, bound, p);
            }
            product = product
                .mul(&self.add(&Self::integer((2 * k - 1) as i64)?, w)?, w)?
                .mul(&self.add(&Self::integer((2 * k) as i64)?, w)?, w)?;
            power = power.scale(&n2inv, w)?;
        }
        Err(Error::ResourceLimit)
    }
}

impl Ball {
    pub fn euler_gamma(p: Precision) -> Result<Self> {
        let (w, m, n) = parameters(p)?;
        let b = coefficients(m, w)?;
        let mut sum = Self::integer(0)?;
        for k in 1..=n {
            sum = sum.add(&Self::rational(1.into(), k.into(), w)?, w)?;
        }
        sum = sum
            .sub(&Self::integer(n)?.log(w)?, w)?
            .sub(&Self::rational(1.into(), (2 * n).into(), w)?, w)?;
        let n2inv = Self::rational(1.into(), (n * n).into(), w)?;
        let mut power = n2inv.clone();
        let mut factorial = Int::from(1);
        for k in 1..=m {
            let term = b[2 * k]
                .mul(&Self::integer(factorial.clone())?, w)?
                .mul(&power, w)?;
            sum = sum.add(&term, w)?;
            if k == m {
                return Ok(inflate(C::real(sum)?, term, p)?.re);
            }
            factorial *= Int::from(2 * k * (2 * k + 1));
            power = power.mul(&n2inv, w)?;
        }
        Err(Error::ResourceLimit)
    }
}
