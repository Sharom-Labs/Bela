//! Power series with a uniform geometric majorant on the input rectangle.
use crate::{Ball, ComplexBall as C, Dyadic, Error, Precision, Result};
use std::cmp::Ordering;

fn work(p: Precision) -> Result<Precision> {
    Precision::new(p.bits().checked_add(48).ok_or(Error::ResourceLimit)?)
}
fn frac(n: i64, d: i64, p: Precision) -> Result<Ball> {
    Ball::rational(n.into(), d.into(), p)
}
fn small(bound: &Dyadic, p: Precision) -> Result<bool> {
    Ok(bound.compare(&Dyadic::new(1.into(), -i64::from(p.bits()) - 8)?)? != Ordering::Greater)
}
fn tail(sum: C, next: &Dyadic, ratio: &Ball, p: Precision) -> Result<C> {
    let radius = Ball::exact(next.clone())
        .div(&Ball::integer(1)?.sub(ratio, p)?, p)?
        .bounds()?
        .1;
    let error = Ball::new(Dyadic::integer(0)?, radius)?;
    Ok(C {
        re: sum.re.add(&error, p)?,
        im: sum.im.add(&error, p)?,
    })
}

impl C {
    /// Generalized hypergeometric series in its open disk (balanced case)
    /// or entire domain (p <= q), with no continuation across cuts.
    pub fn hypergeometric(&self, a: &[Self], b: &[Self], p: Precision) -> Result<Self> {
        if a.len() > b.len() + 1 || a.len().max(b.len()) > 4 {
            return Err(Error::ResourceLimit);
        }
        let w = work(p)?;
        let upper = |x: &Self| x.magnitude_upper(w).map(Ball::exact);
        let az = upper(self)?;
        let one = Ball::integer(1)?;
        if a.len() == b.len() + 1 && az.midpoint().compare(one.midpoint())? != Ordering::Less {
            return Err(Error::OutsideRealBranch);
        }
        let aa = a.iter().map(upper).collect::<Result<Vec<_>>>()?;
        let bb = b.iter().map(upper).collect::<Result<Vec<_>>>()?;
        // Reject possible denominator poles globally, not just terms visited.
        for x in b {
            let (r, u) = x.re.bounds()?;
            let (l, h) = x.im.bounds()?;
            if (r.negative() || r.is_zero()) && (!h.negative() && (l.negative() || l.is_zero())) {
                if r.compare(&Dyadic::integer(-128)?)? == Ordering::Less {
                    return Err(Error::ResourceLimit);
                }
                for k in 0..=128 {
                    let pole = Dyadic::integer(-k)?;
                    if r.compare(&pole)? != Ordering::Greater && u.compare(&pole)? != Ordering::Less
                    {
                        return Err(Error::OutsideRealBranch);
                    }
                }
            }
        }
        let mut term = Self::integer(1)?;
        let mut sum = term.clone();
        for n in 0..8192 {
            let shift = Self::integer(n)?;
            let mut next = term.mul(self, w)?;
            for x in a {
                next = next.mul(&x.add(&shift, w)?, w)?;
            }
            for x in b {
                next = next.div(&x.add(&shift, w)?, w)?;
            }
            next = next.scale(&frac(1, n + 1, w)?, w)?;
            let mag = next.magnitude_upper(w)?;
            if n > 0 && small(&mag, p)? {
                // For k >= n: |k+a| <= k(1+|a|/n),
                // |k+b| >= k(1-|b|/n), k+1 >= k.
                let s = Ball::integer(n)?;
                let mut ratio = az.clone();
                for d in &aa {
                    ratio = ratio.mul(&one.add(&d.div(&s, w)?, w)?, w)?;
                }
                let mut bounded = true;
                for d in &bb {
                    let den = one.sub(&d.div(&s, w)?, w)?;
                    let lo = den.bounds()?.0;
                    if lo.is_zero() || lo.negative() {
                        bounded = false;
                        break;
                    }
                    ratio = ratio.div(&den, w)?;
                }
                for _ in a.len()..b.len() + 1 {
                    ratio = ratio.div(&s, w)?;
                }
                if bounded && ratio.bounds()?.1.compare(one.midpoint())? == Ordering::Less {
                    return tail(sum, &mag, &ratio, p);
                }
            }
            sum = sum.add(&next, w)?;
            term = next;
        }
        Err(Error::ResourceLimit)
    }
    fn error_function(&self, imaginary: bool, p: Precision) -> Result<Self> {
        let w = work(p)?;
        let z2 = self.mul(self, w)?;
        let half = Self::real(frac(1, 2, w)?)?;
        let three_halves = Self::real(frac(3, 2, w)?)?;
        let series =
            (if imaginary { z2 } else { z2.neg() }).hypergeometric(&[half], &[three_halves], w)?;
        self.mul(&series, w)?
            .scale(&Ball::integer(2)?.div(&Ball::pi(w)?.sqrt(w)?, w)?, p)
    }
    pub fn erf(&self, p: Precision) -> Result<Self> {
        self.error_function(false, p)
    }
    pub fn erfi(&self, p: Precision) -> Result<Self> {
        self.error_function(true, p)
    }
    pub fn erfc(&self, p: Precision) -> Result<Self> {
        Self::integer(1)?.sub(&self.erf(work(p)?)?, p)
    }
    pub fn si(&self, p: Precision) -> Result<Self> {
        let w = work(p)?;
        let q = |n, d| Self::real(frac(n, d, w)?);
        let z = self.mul(self, w)?.scale(&frac(-1, 4, w)?, w)?;
        self.mul(&z.hypergeometric(&[q(1, 2)?], &[q(3, 2)?, q(3, 2)?], w)?, p)
    }
    pub fn elliptic_k(&self, p: Precision) -> Result<Self> {
        self.elliptic_complete(1, p)
    }
    pub fn elliptic_e(&self, p: Precision) -> Result<Self> {
        self.elliptic_complete(-1, p)
    }
    fn elliptic_complete(&self, sign: i64, p: Precision) -> Result<Self> {
        let w = work(p)?;
        self.hypergeometric(
            &[Self::real(frac(sign, 2, w)?)?, Self::real(frac(1, 2, w)?)?],
            &[Self::integer(1)?],
            w,
        )?
        .scale(&Ball::pi(w)?.mul(&frac(1, 2, w)?, w)?, p)
    }
}

impl C {
    fn real_axis(&self) -> bool {
        self.im.is_exact() && self.im.midpoint().is_zero()
    }
    fn log_real_or_complex(&self, p: Precision) -> Result<Self> {
        if self.real_axis() {
            Self::real(self.re.abs()?.log(p)?)
        } else {
            self.log(p)
        }
    }
    pub fn ei(&self, p: Precision) -> Result<Self> {
        let w = work(p)?;
        // Ei(z) = gamma + log(z) + z * 2F2(1,1;2,2;z).
        let one = Self::integer(1)?;
        let two = Self::integer(2)?;
        let series = self.hypergeometric(&[one.clone(), one], &[two.clone(), two], w)?;
        self.mul(&series, w)?
            .add(&self.log_real_or_complex(w)?, w)?
            .add(&Self::real(Ball::euler_gamma(w)?)?, p)
    }
    pub fn li(&self, p: Precision) -> Result<Self> {
        // The real convention below 1 is the real principal value.
        let w = work(p)?;
        let log = self.log(w)?;
        if self.real_axis() {
            Self::real(log.re)?.ei(p)
        } else {
            // Reject an enclosure mapped across Ei's cut (even if exactly real).
            log.log(w)?;
            log.ei(p)
        }
    }
    pub fn ci(&self, p: Precision) -> Result<Self> {
        let w = work(p)?;
        let s = self.mul(self, w)?.scale(&frac(-1, 4, w)?, w)?;
        let one = Self::integer(1)?;
        let two = Self::integer(2)?;
        let series = s.hypergeometric(
            &[one.clone(), one],
            &[two.clone(), two, Self::real(frac(3, 2, w)?)?],
            w,
        )?;
        s.mul(&series, w)?
            .add(&self.log(w)?, w)?
            .add(&Self::real(Ball::euler_gamma(w)?)?, p)
    }
    pub fn polylog(&self, s: &Self, p: Precision) -> Result<Self> {
        let w = work(p)?;
        let mag = Ball::exact(self.magnitude_upper(w)?);
        let one = Ball::integer(1)?;
        if mag.midpoint().compare(one.midpoint())? != Ordering::Less {
            return Err(Error::OutsideRealBranch);
        }
        let exponent = s.re.neg().bounds()?.1;
        let rate = if exponent.negative() {
            Ball::integer(0)?
        } else {
            Ball::exact(exponent)
        };
        // Stop relative to |z|, not at an absolute 2**-p: for tiny z the
        // first term is already below 2**-p, and the enclosure would be
        // all tail (0 +- |z|) with no correct digit.
        let scale = mag.mul(
            &Ball::exact(Dyadic::new(1.into(), -i64::from(p.bits()) - 8)?),
            w,
        )?;
        let scale = scale.bounds()?.0;
        let mut sum = Self::integer(0)?;
        let mut power = self.clone();
        for k in 1..=8192 {
            let logk = Ball::integer(k)?.log(w)?;
            let next = power.mul(&s.neg().scale(&logk, w)?.exp(w)?, w)?;
            let bound = next.magnitude_upper(w)?;
            if bound.compare(&scale)? != Ordering::Greater {
                let factor = one.add(&frac(1, k, w)?, w)?.log(w)?.mul(&rate, w)?.exp(w)?;
                let ratio = mag.mul(&factor, w)?;
                if ratio.bounds()?.1.compare(one.midpoint())? == Ordering::Less {
                    return tail(sum, &bound, &ratio, p);
                }
            }
            sum = sum.add(&next, w)?;
            power = power.mul(self, w)?;
        }
        Err(Error::ResourceLimit)
    }
    pub fn bessel_j(&self, order: &Self, p: Precision) -> Result<Self> {
        self.bessel_ji(order, false, p)
    }
    pub fn bessel_i(&self, order: &Self, p: Precision) -> Result<Self> {
        self.bessel_ji(order, true, p)
    }
    fn capped_integer(&self) -> Result<Option<i64>> {
        if !self.real_axis() || !self.re.is_exact() || self.re.midpoint().exponent() < 0 {
            return Ok(None);
        }
        for n in -64..=64 {
            if self.re.midpoint().compare(&Dyadic::integer(n)?)? == Ordering::Equal {
                return Ok(Some(n));
            }
        }
        Err(Error::ResourceLimit)
    }
    fn bessel_ji(&self, v: &Self, modified: bool, p: Precision) -> Result<Self> {
        let integer = v.capped_integer()?;
        if let Some(n) = integer
            && n < 0
        {
            let y = self.bessel_ji(&Self::integer(-n)?, modified, p)?;
            return Ok(if !modified && n % 2 != 0 { y.neg() } else { y });
        }
        let w = work(p)?;
        let h = self.scale(&frac(1, 2, w)?, w)?;
        let u = h.mul(&h, w)?;
        let b = v.add(&Self::integer(1)?, w)?;
        let series = (if modified { u } else { u.neg() }).hypergeometric(
            &[],
            std::slice::from_ref(&b),
            w,
        )?;
        let (power, normalization) = if let Some(n) = integer {
            let mut factorial = crate::Int::from(1);
            for k in 1..=n {
                factorial *= crate::Int::from(k);
            }
            (h.pow_integer(n, w)?, Self::real(Ball::integer(factorial)?)?)
        } else {
            (h.pow(v, w)?, b.gamma(w)?)
        };
        power.mul(&series, w)?.div(&normalization, p)
    }
    pub fn bessel_y(&self, v: &Self, p: Precision) -> Result<Self> {
        if let Some(n) = v.capped_integer()? {
            return self.bessel_yk_integer(n, false, p);
        }
        let w = work(p)?;
        let theta = v.scale(&Ball::pi(w)?, w)?;
        let j = self.bessel_j(v, w)?;
        let jn = self.bessel_j(&v.neg(), w)?;
        j.mul(&theta.cos(w)?, w)?
            .sub(&jn, w)?
            .div(&theta.sin(w)?, p)
    }
    pub fn bessel_k(&self, v: &Self, p: Precision) -> Result<Self> {
        if let Some(n) = v.capped_integer()? {
            return self.bessel_yk_integer(n, true, p);
        }
        let w = work(p)?;
        let pi = Ball::pi(w)?;
        let theta = v.scale(&pi, w)?;
        let i = self.bessel_i(v, w)?;
        let first = self.bessel_i(&v.neg(), w)?.sub(&i, w)?;
        first
            .scale(&pi.mul(&frac(1, 2, w)?, w)?, w)?
            .div(&theta.sin(w)?, p)
    }
    fn bessel_yk_integer(&self, n: i64, modified: bool, p: Precision) -> Result<Self> {
        let w = work(p)?;
        let h = self.scale(&frac(1, 2, w)?, w)?;
        let l = h.log(w)?.add(&Self::real(Ball::euler_gamma(w)?)?, w)?;
        let u = h.mul(&h, w)?;
        let u = if modified { u } else { u.neg() };
        let radius = Ball::exact(u.magnitude_upper(w)?);
        let mut harmonic = Ball::integer(0)?;
        let mut term = Self::integer(1)?;
        let mut sum = Self::integer(0)?;
        let mut ds = sum.clone();
        for k in 1..8192i64 {
            term = term.mul(&u, w)?.scale(&frac(1, k * k, w)?, w)?;
            harmonic = harmonic.add(&frac(1, k, w)?, w)?;
            let weighted = term.scale(&harmonic, w)?;
            let derivative = weighted.scale(&Ball::integer(2 * k)?, w)?.div(self, w)?;
            let (a, b) = (weighted.magnitude_upper(w)?, derivative.magnitude_upper(w)?);
            // H_(k+1)/H_k <= 2 and (k+1)/k <= 2 for k >= 1.
            let q = radius.mul(&frac(4, (k + 1) * (k + 1), w)?, w)?;
            if small(&a, p)?
                && small(&b, p)?
                && q.bounds()?.1.compare(&Dyadic::integer(1)?)? == Ordering::Less
            {
                sum = tail(sum, &a, &q, w)?;
                ds = tail(ds, &b, &q, w)?;
                let j0 = self.bessel_ji(&Self::integer(0)?, modified, w)?;
                let j1 = self.bessel_ji(&Self::integer(1)?, modified, w)?;
                let mut a = l.mul(&j0, w)?.sub(&sum, w)?;
                let j0z = j0.div(self, w)?;
                let mut b = l.mul(&j1, w)?;
                if modified {
                    a = a.neg();
                    b = b.add(&j0z, w)?.sub(&ds, w)?;
                } else {
                    let scale = Ball::integer(2)?.div(&Ball::pi(w)?, w)?;
                    a = a.scale(&scale, w)?;
                    b = b.sub(&j0z, w)?.add(&ds, w)?.scale(&scale, w)?;
                }
                for j in 1..n.abs() {
                    let bz = b.scale(&Ball::integer(2 * j)?, w)?.div(self, w)?;
                    let next = if modified {
                        bz.add(&a, w)?
                    } else {
                        bz.sub(&a, w)?
                    };
                    a = b;
                    b = next;
                }
                let mut answer = if n == 0 { a } else { b };
                if !modified && n < 0 && n % 2 != 0 {
                    answer = answer.neg();
                }
                return answer.scale(&Ball::integer(1)?, p);
            }
            sum = sum.add(&weighted, w)?;
            ds = ds.add(&derivative, w)?;
        }
        Err(Error::ResourceLimit)
    }
}

impl C {
    /// Lower incomplete gamma on the open principal branch, Re(a)>0.
    pub fn gamma_lower(&self, a: &Self, p: Precision) -> Result<Self> {
        let l = a.re.bounds()?.0;
        if l.negative() || l.is_zero() {
            return Err(Error::OutsideRealBranch);
        }
        let w = work(p)?;
        let ap = a.add(&Self::integer(1)?, w)?;
        self.pow(a, w)?
            .mul(
                &self
                    .neg()
                    .hypergeometric(std::slice::from_ref(a), &[ap], w)?,
                w,
            )?
            .div(a, p)
    }
    pub fn gamma_upper(&self, a: &Self, p: Precision) -> Result<Self> {
        let w = work(p)?;
        a.gamma(w)?.sub(&self.gamma_lower(a, w)?, p)
    }
    pub fn beta(&self, b: &Self, p: Precision) -> Result<Self> {
        self.reject_gamma_pole()?;
        b.reject_gamma_pole()?;
        let w = work(p)?;
        let sum = self.add(b, w)?;
        if let Ok(logarithm) = self
            .log_gamma(w)
            .and_then(|x| x.add(&b.log_gamma(w)?, w)?.sub(&sum.log_gamma(w)?, w))
        {
            logarithm.exp(p)
        } else {
            self.gamma(w)?.mul(&b.gamma(w)?, w)?.div(&sum.gamma(w)?, p)
        }
    }
    pub fn fresnel_c(&self, p: Precision) -> Result<Self> {
        self.fresnel(false, p)
    }
    pub fn fresnel_s(&self, p: Precision) -> Result<Self> {
        self.fresnel(true, p)
    }
    fn fresnel(&self, sine: bool, p: Precision) -> Result<Self> {
        let w = work(p)?;
        let q = |n, d| Self::real(frac(n, d, w)?);
        let a = if sine { 3 } else { 1 };
        let b = if sine { 3 } else { 1 };
        let t = self
            .pow_integer(2, w)?
            .scale(&Ball::pi(w)?.mul(&frac(1, 2, w)?, w)?, w)?;
        let z = t.mul(&t, w)?.scale(&frac(-1, 4, w)?, w)?;
        let pref = if sine {
            self.mul(&t, w)?.scale(&frac(1, 3, w)?, w)?
        } else {
            self.clone()
        };
        pref.mul(
            &z.hypergeometric(&[q(a, 4)?], &[q(b, 2)?, q(a + 4, 4)?], w)?,
            p,
        )
    }
    pub fn shi(&self, p: Precision) -> Result<Self> {
        let w = work(p)?;
        let q = |n, d| Self::real(frac(n, d, w)?);
        let z = self.mul(self, w)?.scale(&frac(1, 4, w)?, w)?;
        self.mul(&z.hypergeometric(&[q(1, 2)?], &[q(3, 2)?, q(3, 2)?], w)?, p)
    }
    pub fn chi(&self, p: Precision) -> Result<Self> {
        let w = work(p)?;
        let s = self.mul(self, w)?.scale(&frac(1, 4, w)?, w)?;
        let one = Self::integer(1)?;
        let two = Self::integer(2)?;
        let series = s.hypergeometric(
            &[one.clone(), one],
            &[two.clone(), two, Self::real(frac(3, 2, w)?)?],
            w,
        )?;
        s.mul(&series, w)?
            .add(&self.log(w)?, w)?
            .add(&Self::real(Ball::euler_gamma(w)?)?, p)
    }
}
