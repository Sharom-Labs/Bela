//! Finite fields `GF(p)` (SymPy's `FiniteField`): the domain and the
//! arithmetic of its elements, residues kept in `[0, p)`.

use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed as _, Zero as _};

use crate::domain::{PResult, PolyError};
use bela_ntheory::util::PowMod as _;

/// `GF(p)`. Two finite fields are equal when their moduli are: the
/// `symmetric` flag only changes how elements print and convert back.
#[derive(Clone, Debug)]
pub struct FFDom {
    pub p: BigInt,
    pub sym: bool,
    /// Whether `p` is prime (`K.is_Field`), queried lazily as in SymPy.
    /// Merely constructing a residue ring or its elements needs no primality test.
    prime: OnceLock<bool>,
}

impl PartialEq for FFDom {
    fn eq(&self, o: &FFDom) -> bool {
        self.p == o.p
    }
}

impl Eq for FFDom {}

impl Hash for FFDom {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.p.hash(h);
    }
}

/// Intrinsic ordinary numbers accepted by ModularInteger equality.
#[derive(Clone, Debug)]
pub enum ComparisonNumber {
    Integer(BigInt),
    Float(f64),
}

impl FFDom {
    /// Source ModularInteger conversion: an ordinary integral number via ZZ.
    pub fn convert_number(&self, other: &ComparisonNumber) -> Option<BigInt> {
        use num_traits::FromPrimitive as _;
        let number = match other {
            ComparisonNumber::Integer(n) => n.clone(),
            ComparisonNumber::Float(f) if f.is_finite() && f.fract() == 0.0 => {
                BigInt::from_f64(*f)?
            }
            ComparisonNumber::Float(_) => return None,
        };
        Some(self.reduce(&number))
    }
    /// Equality first converts an ordinary number to ZZ, then reduces it.
    pub fn equals_number(&self, residue: &BigInt, other: &ComparisonNumber) -> bool {
        self.convert_number(other)
            .is_some_and(|number| *residue == number)
    }
    pub fn new(p: BigInt, sym: bool) -> FFDom {
        FFDom {
            p,
            sym,
            prime: OnceLock::new(),
        }
    }

    /// Name of the source coefficient dtype, including its representation policy.
    pub fn source_dtype_name(&self) -> String {
        format!(
            "{}ModularIntegerMod{}",
            if self.sym { "Symmetric" } else { "" },
            self.p
        )
    }

    pub fn is_field(&self) -> bool {
        *self.prime.get_or_init(|| bela_ntheory::isprime(&self.p))
    }

    /// The residue of an integer.
    pub fn reduce(&self, a: &BigInt) -> BigInt {
        a.mod_floor(&self.p)
    }

    pub fn add(&self, a: &BigInt, b: &BigInt) -> BigInt {
        self.reduce(&(a + b))
    }

    pub fn sub(&self, a: &BigInt, b: &BigInt) -> BigInt {
        self.reduce(&(a - b))
    }

    pub fn mul(&self, a: &BigInt, b: &BigInt) -> BigInt {
        self.reduce(&(a * b))
    }

    pub fn neg(&self, a: &BigInt) -> BigInt {
        self.reduce(&-a)
    }

    /// The inverse; `NotInvertible` when `a` and `p` aren't coprime.
    pub fn inv(&self, a: &BigInt) -> PResult<BigInt> {
        let (s, _, g) = crate::domain::int_gcdex(a, &self.p);
        if g.is_one() {
            Ok(self.reduce(&s))
        } else {
            Err(PolyError::NotInvertible)
        }
    }

    /// `a ** n` for any integer `n` (a negative power inverts first).
    pub fn pow(&self, a: &BigInt, n: &BigInt) -> PResult<BigInt> {
        if n.is_negative() {
            let b = self.inv(a)?;
            return Ok(b.pow_mod(&-n, &self.p));
        }
        Ok(a.pow_mod(n, &self.p))
    }

    /// The representative SymPy prints and converts: in `(-p/2, p/2]`
    /// when symmetric, else in `[0, p)`.
    pub fn to_int(&self, a: &BigInt) -> BigInt {
        if self.sym && a > &(&self.p >> 1usize) {
            a - &self.p
        } else {
            a.clone()
        }
    }

    /// `GF(p).exsqrt(a)`: the square root no larger than `p // 2`, if `a`
    /// is a square (SymPy finds it as the root of a linear factor of
    /// `x**2 - a`).
    pub fn sqrt(&self, a: &BigInt) -> Option<BigInt> {
        let p = &self.p;
        if *p == BigInt::from(2) || a.is_zero() {
            return Some(a.clone());
        }
        let half = p >> 1usize;
        // Euler's criterion, then Tonelli-Shanks.
        if a.pow_mod(&half, p) != BigInt::one() {
            return None;
        }
        let one = BigInt::one();
        let mut q = p - &one;
        let mut s = 0u32;
        while q.is_even() {
            q >>= 1usize;
            s += 1;
        }
        let mut z = BigInt::from(2);
        while z.pow_mod(&half, p) == BigInt::one() {
            z += 1;
        }
        let mut m = s;
        let mut c = z.pow_mod(&q, p);
        let mut t = a.pow_mod(&q, p);
        let mut r = a.pow_mod(&((&q + &one) >> 1usize), p);
        while t != one {
            let mut i = 0u32;
            let mut tt = t.clone();
            while tt != one {
                tt = (&tt * &tt).mod_floor(p);
                i += 1;
            }
            let b = c.pow_mod(&(BigInt::one() << (m - i - 1) as usize), p);
            m = i;
            c = (&b * &b).mod_floor(p);
            t = (&t * &c).mod_floor(p);
            r = (&r * &b).mod_floor(p);
        }
        let other = p - &r;
        Some(if r <= half { r } else { other })
    }

    pub fn is_zero(a: &BigInt) -> bool {
        a.is_zero()
    }
}

#[cfg(test)]
#[path = "ff/tests.rs"]
mod tests;
