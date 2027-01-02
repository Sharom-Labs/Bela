//! Finite complex rectangles. Every component is an outward-rounded real ball.
use crate::elementary::sin_cos;
use crate::{Ball, Dyadic, Error, Precision, Result};

#[derive(Clone, Debug)]
pub struct ComplexBall {
    pub re: Ball,
    pub im: Ball,
}

impl ComplexBall {
    pub fn real(re: Ball) -> Result<Self> {
        Ok(Self {
            re,
            im: Ball::integer(0)?,
        })
    }
    pub fn integer(n: i64) -> Result<Self> {
        Self::real(Ball::integer(n)?)
    }
    pub fn i() -> Result<Self> {
        Ok(Self {
            re: Ball::integer(0)?,
            im: Ball::integer(1)?,
        })
    }
    /// Whether every number of the rectangle is real.
    pub(crate) fn is_real(&self) -> bool {
        self.im.is_exact() && self.im.midpoint().is_zero()
    }
    pub fn neg(&self) -> Self {
        Self {
            re: self.re.neg(),
            im: self.im.neg(),
        }
    }
    pub fn conj(&self) -> Self {
        Self {
            re: self.re.clone(),
            im: self.im.neg(),
        }
    }
    pub fn add(&self, b: &Self, p: Precision) -> Result<Self> {
        Ok(Self {
            re: self.re.add(&b.re, p)?,
            im: self.im.add(&b.im, p)?,
        })
    }
    pub fn sub(&self, b: &Self, p: Precision) -> Result<Self> {
        self.add(&b.neg(), p)
    }
    pub fn scale(&self, b: &Ball, p: Precision) -> Result<Self> {
        Ok(Self {
            re: self.re.mul(b, p)?,
            im: self.im.mul(b, p)?,
        })
    }
    pub fn mul(&self, b: &Self, p: Precision) -> Result<Self> {
        Ok(Self {
            re: self.re.mul(&b.re, p)?.sub(&self.im.mul(&b.im, p)?, p)?,
            im: self.re.mul(&b.im, p)?.add(&self.im.mul(&b.re, p)?, p)?,
        })
    }
    pub fn div(&self, b: &Self, p: Precision) -> Result<Self> {
        let n = b.norm_squared(p)?;
        let a = self.mul(&b.conj(), p)?;
        Ok(Self {
            re: a.re.div(&n, p)?,
            im: a.im.div(&n, p)?,
        })
    }
    fn norm_squared(&self, p: Precision) -> Result<Ball> {
        self.re
            .abs()?
            .mul(&self.re.abs()?, p)?
            .add(&self.im.abs()?.mul(&self.im.abs()?, p)?, p)
    }
    pub fn abs(&self, p: Precision) -> Result<Ball> {
        self.norm_squared(p)?.sqrt(p)
    }
    /// A rigorous bound on the modulus, using the sum of component magnitudes.
    pub(crate) fn magnitude_upper(&self, p: Precision) -> Result<Dyadic> {
        Ok(self.re.abs()?.add(&self.im.abs()?, p)?.bounds()?.1)
    }
    pub fn exp(&self, p: Precision) -> Result<Self> {
        let r = self.re.exp(p)?;
        if self.is_real() {
            return Self::real(r);
        }
        let (sin, cos) = sin_cos(&self.im, p)?;
        Ok(Self {
            re: cos.mul(&r, p)?,
            im: sin.mul(&r, p)?,
        })
    }
    /// Principal log on rectangles wholly off the nonpositive real axis.
    pub fn log(&self, p: Precision) -> Result<Self> {
        let (a, _) = self.re.bounds()?;
        let (c, d) = self.im.bounds()?;
        let pi_half = || Ball::pi(p)?.div(&Ball::integer(2)?, p);
        let theta = if !a.negative() && !a.is_zero() {
            self.im.div(&self.re, p)?.atan(p)?
        } else if !c.negative() && !c.is_zero() {
            pi_half()?.sub(&self.re.div(&self.im, p)?.atan(p)?, p)?
        } else if d.negative() {
            pi_half()?
                .neg()
                .sub(&self.re.div(&self.im, p)?.atan(p)?, p)?
        } else {
            return Err(Error::OutsideRealBranch);
        };
        Ok(Self {
            re: self.norm_squared(p)?.log(p)?.div(&Ball::integer(2)?, p)?,
            im: theta,
        })
    }
    pub fn pow_integer(&self, exponent: i64, p: Precision) -> Result<Self> {
        let mut n = exponent.unsigned_abs();
        let mut base = self.clone();
        let mut answer = Self::integer(1)?;
        while n != 0 {
            if n & 1 == 1 {
                answer = answer.mul(&base, p)?;
            }
            n >>= 1;
            if n != 0 {
                base = base.mul(&base, p)?;
            }
        }
        if exponent < 0 {
            Self::integer(1)?.div(&answer, p)
        } else {
            Ok(answer)
        }
    }
    pub fn pow(&self, b: &Self, p: Precision) -> Result<Self> {
        self.log(p)?.mul(b, p)?.exp(p)
    }
    pub fn sqrt(&self, p: Precision) -> Result<Self> {
        self.root(2, p)
    }
    /// `exp(y)` and `exp(-y)`, half of their sum, and half of their difference.
    fn hyperbolic(y: &Ball, p: Precision) -> Result<(Ball, Ball)> {
        let grows = y.exp(p)?;
        let falls = Ball::integer(1)?.div(&grows, p)?;
        Ok((grows.add(&falls, p)?.half()?, grows.sub(&falls, p)?.half()?))
    }
    /// `sin(a + b*I) = sin(a)*cosh(b) + I*cos(a)*sinh(b)`.
    pub fn sin(&self, p: Precision) -> Result<Self> {
        if self.is_real() {
            return Self::real(self.re.sin(p)?);
        }
        let (sin, cos) = sin_cos(&self.re, p)?;
        let (cosh, sinh) = Self::hyperbolic(&self.im, p)?;
        Ok(Self {
            re: sin.mul(&cosh, p)?,
            im: cos.mul(&sinh, p)?,
        })
    }
    /// `cos(a + b*I) = cos(a)*cosh(b) - I*sin(a)*sinh(b)`.
    pub fn cos(&self, p: Precision) -> Result<Self> {
        if self.is_real() {
            return Self::real(self.re.cos(p)?);
        }
        let (sin, cos) = sin_cos(&self.re, p)?;
        let (cosh, sinh) = Self::hyperbolic(&self.im, p)?;
        Ok(Self {
            re: cos.mul(&cosh, p)?,
            im: sin.mul(&sinh, p)?.neg(),
        })
    }
    /// `sinh(z) = -I*sin(I*z)`.
    pub fn sinh(&self, p: Precision) -> Result<Self> {
        let turned = self.times_i().sin(p)?;
        Ok(turned.times_i().neg())
    }
    /// `cosh(z) = cos(I*z)`.
    pub fn cosh(&self, p: Precision) -> Result<Self> {
        self.times_i().cos(p)
    }
    fn times_i(&self) -> Self {
        Self {
            re: self.im.neg(),
            im: self.re.clone(),
        }
    }
    pub fn atan(&self, p: Precision) -> Result<Self> {
        if self.is_real() {
            return Self::real(self.re.atan(p)?);
        }
        let iz = self.mul(&Self::i()?, p)?;
        let one = Self::integer(1)?;
        one.add(&iz, p)?
            .log(p)?
            .sub(&one.sub(&iz, p)?.log(p)?, p)?
            .div(&Self::i()?.scale(&Ball::integer(2)?, p)?, p)
    }
    /// Principal arcsine, rejecting boxes that the logarithm or square root
    /// cannot establish lie on their open branches.
    /// On the cuts the value is `pi/2 - I*acosh(x)` for a real `x > 1`, and
    /// the function is odd.
    pub fn asin(&self, p: Precision) -> Result<Self> {
        if self.is_real() {
            let (low, high) = self.re.bounds()?;
            let one = Dyadic::integer(1)?;
            if low.compare(&one)?.is_gt() {
                let square = self.re.mul(&self.re, p)?;
                let root = square.sub(&Ball::integer(1)?, p)?.sqrt(p)?;
                return Ok(Self {
                    re: Ball::pi(p)?.div(&Ball::integer(2)?, p)?,
                    im: self.re.add(&root, p)?.log(p)?.neg(),
                });
            }
            if high.compare(&one.neg())?.is_lt() {
                return Ok(self.neg().asin(p)?.neg());
            }
            if high.compare(&one)?.is_lt() && low.compare(&one.neg())?.is_gt() {
                return Self::real(self.re.asin(p)?);
            }
        }
        let iz = self.mul(&Self::i()?, p)?;
        let root = Self::integer(1)?.sub(&self.mul(self, p)?, p)?.sqrt(p)?;
        iz.add(&root, p)?.log(p)?.div(&Self::i()?, p)
    }
    pub fn acos(&self, p: Precision) -> Result<Self> {
        Self::real(Ball::pi(p)?.div(&Ball::integer(2)?, p)?)?.sub(&self.asin(p)?, p)
    }
}

impl ComplexBall {
    pub fn asinh(&self, p: Precision) -> Result<Self> {
        self.add(&self.mul(self, p)?.add(&Self::integer(1)?, p)?.sqrt(p)?, p)?
            .log(p)
    }
    pub fn acosh(&self, p: Precision) -> Result<Self> {
        let one = Self::integer(1)?;
        let product = self
            .sub(&one, p)?
            .sqrt(p)?
            .mul(&self.add(&one, p)?.sqrt(p)?, p)?;
        self.add(&product, p)?.log(p)
    }
    pub fn atanh(&self, p: Precision) -> Result<Self> {
        let one = Self::integer(1)?;
        one.add(self, p)?
            .log(p)?
            .sub(&one.sub(self, p)?.log(p)?, p)?
            .scale(&Ball::rational(1.into(), 2.into(), p)?, p)
    }
    /// SymPy's real acot branch is atan(1/x), excluding the jump at zero.
    pub fn acot(&self, p: Precision) -> Result<Self> {
        Self::integer(1)?.div(self, p)?.atan(p)
    }
    pub fn acoth(&self, p: Precision) -> Result<Self> {
        Self::integer(1)?.div(self, p)?.atanh(p)
    }
    pub fn asec(&self, p: Precision) -> Result<Self> {
        Self::integer(1)?.div(self, p)?.acos(p)
    }
    pub fn acsc(&self, p: Precision) -> Result<Self> {
        Self::integer(1)?.div(self, p)?.asin(p)
    }
}
