//! Certified real Jacobi elliptic functions via the descending Landen
//! transformation. No point approximation is treated as an enclosure.
use crate::{Ball, ComplexBall, Dyadic, Error, Precision, Result};
use std::cmp::Ordering;

fn hull(a: &Ball, b: &Ball) -> Result<Ball> {
    let (al, au) = a.bounds()?;
    let (bl, bu) = b.bounds()?;
    let lower = if al.compare(&bl)? == Ordering::Greater {
        bl
    } else {
        al
    };
    let upper = if au.compare(&bu)? == Ordering::Less {
        bu
    } else {
        au
    };
    Ball::from_bounds(lower, upper)
}

impl ComplexBall {
    /// Certified (sn, cn, dn, am) on the continuous real branch, m <= 1.
    pub fn jacobi_elliptic(&self, m: &Self, p: Precision) -> Result<[Self; 4]> {
        if ![&self.im, &m.im]
            .iter()
            .all(|a| a.is_exact() && a.midpoint().is_zero())
        {
            return Err(Error::OutsideRealBranch);
        }
        let w = Precision::new(p.bits().checked_add(48).ok_or(Error::ResourceLimit)?)?;
        let (x, m) = (&self.re, &m.re);
        let one = Ball::integer(1)?;
        let two = Ball::integer(2)?;
        let complement = one.sub(m, w)?;
        let (lo, hi) = complement.bounds()?;
        if lo.negative() {
            return Err(Error::OutsideRealBranch);
        }
        if hi.is_zero() {
            // m=1: sn=tanh(x), cn=dn=sech(x), am=atan(sinh(x)).
            let e = x.exp(w)?;
            let inv = one.div(&e, w)?;
            let sum = e.add(&inv, w)?;
            let difference = e.sub(&inv, w)?;
            let sn = Self::real(difference.div(&sum, p)?)?;
            let cn = Self::real(two.div(&sum, p)?)?;
            let am = Self::real(difference.div(&two, w)?.atan(p)?)?;
            return Ok([sn, cn.clone(), cn, am]);
        }
        if lo.is_zero() {
            return Err(Error::OutsideRealBranch);
        }
        let mut a = one;
        let mut b = complement.sqrt(w)?;
        let mut ratios = Vec::new();
        let epsilon = Dyadic::new(1.into(), -i64::from(p.bits()) - 8)?;
        loop {
            let diff = a.sub(&b, w)?;
            if diff.abs()?.bounds()?.1.compare(&epsilon)? != Ordering::Greater {
                break;
            }
            if ratios.len() == 64 {
                return Err(Error::ResourceLimit);
            }
            ratios.push(diff.div(&a.add(&b, w)?, w)?);
            let next_a = a.add(&b, w)?.div(&two, w)?;
            b = a.mul(&b, w)?.sqrt(w)?;
            a = next_a;
        }
        // At stage N the angle is the amplitude at 2^N*a*x and
        // m_N = 1-(b/a)^2. Its derivative in x lies between 2^N*a
        // and 2^N*b, including when their ordering is reversed (m<0).
        let scale = Ball::exact(Dyadic::new(1.into(), ratios.len() as i64)?);
        let mut phi = hull(&a, &b)?.mul(x, w)?.mul(&scale, w)?;
        for ratio in ratios.iter().rev() {
            let delta = ratio.mul(&phi.sin(w)?, w)?.asin(w)?;
            phi = phi.add(&delta, w)?.div(&two, w)?;
        }
        let sn = phi.sin(w)?;
        let cn = phi.cos(w)?;
        let square = |a: &Ball| -> Result<Ball> {
            let a = a.abs()?;
            a.mul(&a, w)
        };
        let dn2 = square(&cn)?.add(&complement.mul(&square(&sn)?, w)?, w)?;
        let dn = dn2.sqrt(p)?;
        Ok([
            Self::real(sn)?,
            Self::real(cn)?,
            Self::real(dn)?,
            Self::real(phi)?,
        ])
    }
}
