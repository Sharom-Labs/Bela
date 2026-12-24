//! The fixed-point series loop of [`super::hypsum`] on stack integers.
//!
//! The summator's arithmetic is exact integer arithmetic (products, floor
//! shifts and floor divisions), so any exact implementation gives the same
//! bits. [`Fx`] holds up to [`CAP`] 64-bit limbs on the stack; every
//! operation is checked and reports overflow, and the loop then hands its
//! state, as it was before the iteration that overflowed, back to the
//! bigint loop. Every parameter kind and argument is handled; wide divisors
//! (real and complex denominator parameters) use Knuth division.

use std::collections::BTreeMap;

use num_bigint::{BigInt, BigUint, Sign};
use num_traits::ToPrimitive;

use super::ctx::{Er, R, go_on};
use crate::int::Int;

/// How [`run`] stopped.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    /// The series converged; `sre` and `sim` hold the sums.
    Converged,
    /// The state (as of the start of iteration `n`) did not fit: the bigint
    /// loop continues from it.
    Resume,
}

/// The bigint loop's mutable state, which [`run`] reads and writes back.
pub(super) struct Series<'a> {
    pub n: &'a mut i64,
    pub pre: &'a mut Int,
    pub pim: &'a mut Int,
    pub sre: &'a mut Int,
    pub sim: &'a mut Int,
    pub aint: &'a mut [Int],
    pub bint: &'a mut [Int],
    pub arat: &'a mut [(Int, Int)],
    pub brat: &'a mut [(Int, Int)],
    pub areal: &'a mut [Int],
    pub breal: &'a mut [Int],
    pub acomplex: &'a mut [(Int, Int)],
    pub bcomplex: &'a mut [(Int, Int)],
}

/// The loop's constants.
pub(super) struct Setup<'a> {
    pub wp: i64,
    pub epsshift: i64,
    pub max: i64,
    pub have_complex: bool,
    pub have_complex_arg: bool,
    pub zre: &'a Int,
    pub zim: &'a Int,
}

#[derive(Clone)]
struct State<const C: usize> {
    pre: Fx<C>,
    pim: Fx<C>,
    sre: Fx<C>,
    sim: Fx<C>,
    aint: Vec<i64>,
    bint: Vec<i64>,
    arat: Vec<(i64, i64)>,
    brat: Vec<(i64, i64)>,
    areal: Vec<Fx<C>>,
    breal: Vec<Fx<C>>,
    acomplex: Vec<(Fx<C>, Fx<C>)>,
    bcomplex: Vec<(Fx<C>, Fx<C>)>,
}

fn small(x: &Int) -> Option<i64> {
    x.to_i64()
}

fn product(mut items: impl Iterator<Item = i64>) -> Option<i128> {
    items.try_fold(1i128, |acc, v| acc.checked_mul(v as i128))
}

/// Runs the summator loop on [`Fx`] values for as long as everything fits.
/// The result is bit-identical to the bigint loop's: both compute the same
/// exact integer operations.
pub(super) fn run(
    k: &Setup,
    s: &mut Series,
    mag_check: &mut BTreeMap<i64, Option<i64>>,
) -> R<Outcome> {
    if k.wp <= SMALL_WP && run_with::<SMALL>(k, s, mag_check)? == Outcome::Converged {
        return Ok(Outcome::Converged);
    }
    run_with::<CAP>(k, s, mag_check)
}

/// [`run`] at the capacity `C`.
pub(super) fn run_with<const C: usize>(
    k: &Setup,
    s: &mut Series,
    mag_check: &mut BTreeMap<i64, Option<i64>>,
) -> R<Outcome> {
    let fx = |x: &Int| Fx::<C>::from_big(x);
    let pair = |(a, b): &(Int, Int)| Some((small(a)?, small(b)?));
    let fxpair = |(a, b): &(Int, Int)| Some((fx(a)?, fx(b)?));
    let start = (|| {
        Some((
            State {
                pre: fx(s.pre)?,
                pim: fx(s.pim)?,
                sre: fx(s.sre)?,
                sim: fx(s.sim)?,
                aint: s.aint.iter().map(small).collect::<Option<_>>()?,
                bint: s.bint.iter().map(small).collect::<Option<_>>()?,
                arat: s.arat.iter().map(pair).collect::<Option<_>>()?,
                brat: s.brat.iter().map(pair).collect::<Option<_>>()?,
                areal: s.areal.iter().map(fx).collect::<Option<_>>()?,
                breal: s.breal.iter().map(fx).collect::<Option<_>>()?,
                acomplex: s.acomplex.iter().map(fxpair).collect::<Option<_>>()?,
                bcomplex: s.bcomplex.iter().map(fxpair).collect::<Option<_>>()?,
            },
            fx(k.zre)?,
            fx(k.zim)?,
            fx(&(Int::from(1) << k.wp as usize))?,
        ))
    })();
    let Some((mut st, zre, zim, one)) = start else {
        return Ok(Outcome::Resume);
    };
    loop {
        let n = *s.n;
        if n % 4096 == 0 {
            go_on()?;
        }
        if let Some(slot) = mag_check.get_mut(&n) {
            let mut p_mag = st.pre.bits();
            if k.have_complex {
                p_mag = p_mag.max(st.pim.bits());
            }
            *slot = Some(k.wp - p_mag);
        }
        let Some(converged) = step(k, &mut st, n, &zre, &zim, &one) else {
            write_back(&st, s);
            return Ok(Outcome::Resume);
        };
        if converged {
            write_back(&st, s);
            return Ok(Outcome::Converged);
        }
        if n > k.max {
            return Err(Er::NoConv(
                "Hypergeometric series converges too slowly. Try increasing maxterms.",
            ));
        }
        *s.n += 1;
    }
}

/// One iteration: the next state (sums updated, parameters advanced) and
/// whether the series converged, or `None` when something does not fit
/// (or the divisor is zero, which the bigint loop reports).
fn step<const C: usize>(
    k: &Setup,
    st: &mut State<C>,
    n: i64,
    zre: &Fx<C>,
    zim: &Fx<C>,
    one: &Fx<C>,
) -> Option<bool> {
    let wp = k.wp;
    let mul = product(
        st.aint
            .iter()
            .copied()
            .chain(st.arat.iter().map(|r| r.0))
            .chain(st.brat.iter().map(|r| r.1)),
    )?;
    let div = product(
        st.bint
            .iter()
            .copied()
            .chain(st.brat.iter().map(|r| r.0))
            .chain(st.arat.iter().map(|r| r.1))
            .chain(std::iter::once(n)),
    )?;
    if div == 0 {
        return None;
    }
    let mul = Fx::<C>::from_i128(mul);
    let real_ops = |x: &Fx<C>| -> Option<Fx<C>> {
        let mut x = *x;
        let cancellable = st.areal.len().min(st.breal.len());
        for (a, b) in st.areal.iter().zip(&st.breal) {
            x = x.mul(a)?.div_floor(b)?;
        }
        for a in &st.areal[cancellable..] {
            x = x.mul(a)?.shr(wp);
        }
        for b in &st.breal[cancellable..] {
            x = x.shl(wp)?.div_floor(b)?;
        }
        Some(x)
    };
    let (mut pre, mut pim);
    if k.have_complex {
        pre = real_ops(&st.pre)?;
        pim = real_ops(&st.pim)?;
        if k.have_complex_arg {
            let r = mul
                .mul(&pre.mul(zre)?.sub(&pim.mul(zim)?)?)?
                .div_floor_small(div)?;
            let i = mul
                .mul(&pim.mul(zre)?.add(&pre.mul(zim)?)?)?
                .div_floor_small(div)?;
            pre = r.shr(wp);
            pim = i.shr(wp);
        } else {
            pre = mul.mul(&pre)?.mul(zre)?.shr(wp).div_floor_small(div)?;
            pim = mul.mul(&pim)?.mul(zre)?.shr(wp).div_floor_small(div)?;
        }
        for (cre, cim) in &st.acomplex {
            let r = pre.mul(cre)?.sub(&pim.mul(cim)?)?;
            let i = pim.mul(cre)?.add(&pre.mul(cim)?)?;
            pre = r.shr(wp);
            pim = i.shr(wp);
        }
        for (cre, cim) in &st.bcomplex {
            let mag = cre.mul(cre)?.add(&cim.mul(cim)?)?;
            let re = pre.mul(cre)?.add(&pim.mul(cim)?)?;
            let im = pim.mul(cre)?.sub(&pre.mul(cim)?)?;
            pre = re.shl(wp)?.div_floor(&mag)?;
            pim = im.shl(wp)?.div_floor(&mag)?;
        }
    } else {
        pre = real_ops(&st.pre)?;
        pre = pre.mul(&mul)?.mul(zre)?.shr(wp).div_floor_small(div)?;
        pim = st.pim;
    }
    let sre = st.sre.add(&pre)?;
    let sim = if k.have_complex {
        st.sim.add(&pim)?
    } else {
        st.sim
    };
    let converged = pre.bits() <= k.epsshift && (!k.have_complex || pim.bits() <= k.epsshift);
    // Everything below must succeed once started: check it first. Sums of
    // two values under 2**(64*C - 1) fit.
    let room = 64 * C as i64 - 1;
    let fits = st.aint.iter().chain(&st.bint).all(|&a| a < i64::MAX)
        && st
            .arat
            .iter()
            .chain(&st.brat)
            .all(|&(p, q)| p.checked_add(q).is_some())
        && one.bits() < room
        && st.areal.iter().chain(&st.breal).all(|a| a.bits() < room)
        && st
            .acomplex
            .iter()
            .chain(&st.bcomplex)
            .all(|(re, _)| re.bits() < room);
    if !fits {
        return None;
    }
    st.pre = pre;
    st.pim = pim;
    st.sre = sre;
    st.sim = sim;
    for a in st.aint.iter_mut().chain(st.bint.iter_mut()) {
        *a += 1;
    }
    for (p, q) in st.arat.iter_mut().chain(st.brat.iter_mut()) {
        *p += *q;
    }
    for a in st
        .areal
        .iter_mut()
        .chain(st.breal.iter_mut())
        .chain(st.acomplex.iter_mut().map(|(re, _)| re))
        .chain(st.bcomplex.iter_mut().map(|(re, _)| re))
    {
        *a = a.add(one).expect("checked above");
    }
    Some(converged)
}

fn write_back<const C: usize>(st: &State<C>, s: &mut Series) {
    *s.pre = st.pre.to_big();
    *s.pim = st.pim.to_big();
    *s.sre = st.sre.to_big();
    *s.sim = st.sim.to_big();
    for (d, v) in s.aint.iter_mut().zip(&st.aint) {
        *d = Int::from(*v);
    }
    for (d, v) in s.bint.iter_mut().zip(&st.bint) {
        *d = Int::from(*v);
    }
    for (d, v) in s.arat.iter_mut().zip(&st.arat) {
        *d = (Int::from(v.0), Int::from(v.1));
    }
    for (d, v) in s.brat.iter_mut().zip(&st.brat) {
        *d = (Int::from(v.0), Int::from(v.1));
    }
    for (d, v) in s.areal.iter_mut().zip(&st.areal) {
        *d = v.to_big();
    }
    for (d, v) in s.breal.iter_mut().zip(&st.breal) {
        *d = v.to_big();
    }
    for (d, v) in s.acomplex.iter_mut().zip(&st.acomplex) {
        *d = (v.0.to_big(), v.1.to_big());
    }
    for (d, v) in s.bcomplex.iter_mut().zip(&st.bcomplex) {
        *d = (v.0.to_big(), v.1.to_big());
    }
}

/// The limb capacities: 512 bits for working precisions up to
/// [`SMALL_WP`] bits, 1024 bits above. Larger arrays cost more to clear and
/// copy than they save: 2048 bits measured slower than 1024 on the
/// hyperexpand rows, and 1024 slower than 512 at low precision.
pub(super) const SMALL: usize = 8;
pub(super) const CAP: usize = 16;
/// The largest working precision that starts on the small capacity.
pub(super) const SMALL_WP: i64 = 192;
/// Scratch size for the division (at least the largest capacity).
const MAX_LIMBS: usize = 16;
const _: () = assert!(MAX_LIMBS >= CAP && SMALL <= CAP);

/// A signed integer of at most `C` limbs, magnitude little-endian with
/// no high zero limbs; zero is non-negative with `len == 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fx<const C: usize> {
    neg: bool,
    len: usize,
    m: [u64; C],
}

impl<const C: usize> Fx<C> {
    pub(super) const ZERO: Self = Self {
        neg: false,
        len: 0,
        m: [0; C],
    };

    fn from_mag(neg: bool, m: [u64; C], len: usize) -> Self {
        let mut len = len;
        while len > 0 && m[len - 1] == 0 {
            len -= 1;
        }
        Self {
            neg: neg && len > 0,
            len,
            m,
        }
    }

    pub(super) fn from_big(x: &Int) -> Option<Self> {
        let (sign, digits) = x.to_u64_digits();
        if digits.len() > C {
            return None;
        }
        let mut m = [0; C];
        m[..digits.len()].copy_from_slice(&digits);
        Some(Self::from_mag(sign == Sign::Minus, m, digits.len()))
    }

    pub(super) fn to_big(self) -> Int {
        let mut digits = Vec::with_capacity(2 * self.len);
        for &limb in &self.m[..self.len] {
            digits.push(limb as u32);
            digits.push((limb >> 32) as u32);
        }
        let mag = BigUint::new(digits);
        BigInt::from_biguint(if self.neg { Sign::Minus } else { Sign::Plus }, mag)
    }

    pub(super) fn from_i128(v: i128) -> Self {
        let u = v.unsigned_abs();
        let mut m = [0; C];
        m[0] = u as u64;
        m[1] = (u >> 64) as u64;
        Self::from_mag(v < 0, m, 2)
    }

    /// The bit length of the magnitude (`bitcount`).
    pub(super) fn bits(&self) -> i64 {
        if self.len == 0 {
            return 0;
        }
        (64 * (self.len - 1) + (64 - self.m[self.len - 1].leading_zeros() as usize)) as i64
    }

    pub(super) fn neg(self) -> Self {
        Self {
            neg: !self.neg && self.len > 0,
            ..self
        }
    }

    pub(super) fn add(&self, b: &Self) -> Option<Self> {
        if self.neg == b.neg {
            let (m, len) = mag_add(&self.m[..self.len], &b.m[..b.len])?;
            return Some(Self::from_mag(self.neg, m, len));
        }
        match mag_cmp(&self.m[..self.len], &b.m[..b.len]) {
            std::cmp::Ordering::Less => {
                let m = mag_sub(&b.m[..b.len], &self.m[..self.len]);
                Some(Self::from_mag(b.neg, m, b.len))
            }
            _ => {
                let m = mag_sub(&self.m[..self.len], &b.m[..b.len]);
                Some(Self::from_mag(self.neg, m, self.len))
            }
        }
    }

    pub(super) fn sub(&self, b: &Self) -> Option<Self> {
        self.add(&b.neg())
    }

    pub(super) fn mul(&self, b: &Self) -> Option<Self> {
        if self.len == 0 || b.len == 0 {
            return Some(Self::ZERO);
        }
        // Every partial product lands below limb C; a carry out of the top
        // is an overflow.
        if self.len + b.len - 1 > C {
            return None;
        }
        let mut m = [0u64; C];
        for (i, &x) in self.m[..self.len].iter().enumerate() {
            let mut carry: u128 = 0;
            for (j, &y) in b.m[..b.len].iter().enumerate() {
                let t = m[i + j] as u128 + (x as u128) * (y as u128) + carry;
                m[i + j] = t as u64;
                carry = t >> 64;
            }
            if i + b.len < C {
                m[i + b.len] = carry as u64;
            } else if carry != 0 {
                return None;
            }
        }
        Some(Self::from_mag(
            self.neg != b.neg,
            m,
            (self.len + b.len).min(C),
        ))
    }

    /// Python's `x >> k`: rounds toward minus infinity.
    pub(super) fn shr(&self, k: i64) -> Self {
        debug_assert!(k >= 0);
        if self.len == 0 {
            return Self::ZERO;
        }
        if k >= self.bits() {
            return if self.neg {
                Self::from_i128(-1)
            } else {
                Self::ZERO
            };
        }
        let (limbs, bits) = ((k / 64) as usize, (k % 64) as u32);
        let mut m = [0; C];
        let mut lost = self.m[..limbs].iter().any(|&l| l != 0);
        if bits > 0 {
            lost |= self.m[limbs] & ((1u64 << bits) - 1) != 0;
        }
        let n = self.len - limbs;
        for (i, slot) in m.iter_mut().enumerate().take(n) {
            let lo = self.m[i + limbs] >> bits;
            let hi = if bits > 0 && i + limbs + 1 < self.len {
                self.m[i + limbs + 1] << (64 - bits)
            } else {
                0
            };
            *slot = lo | hi;
        }
        let q = Self::from_mag(false, m, n);
        if self.neg {
            // floor(-a / 2^k) = -ceil(a / 2^k); the magnitude shrank, so
            // adding one cannot overflow.
            let q = if lost {
                q.add(&Self::from_i128(1))
                    .expect("shifted magnitude has room")
            } else {
                q
            };
            q.neg()
        } else {
            q
        }
    }

    /// Python's `x << k`, or `None` when it does not fit.
    pub(super) fn shl(&self, k: i64) -> Option<Self> {
        debug_assert!(k >= 0);
        if self.len == 0 {
            return Some(Self::ZERO);
        }
        if self.bits() + k > 64 * C as i64 {
            return None;
        }
        let (limbs, bits) = ((k / 64) as usize, (k % 64) as u32);
        let mut m = [0; C];
        for i in 0..self.len {
            m[i + limbs] |= self.m[i] << bits;
            if bits > 0 && i + limbs + 1 < C {
                m[i + limbs + 1] = self.m[i] >> (64 - bits);
            }
        }
        Some(Self::from_mag(self.neg, m, (self.len + limbs + 1).min(C)))
    }

    /// Python's `x // d` (Knuth's algorithm D on the magnitudes), or `None`
    /// for `d == 0`.
    pub(super) fn div_floor(&self, d: &Self) -> Option<Self> {
        if d.len == 0 {
            return None;
        }
        if d.len == 1 {
            let small = if d.neg {
                -(d.m[0] as i128)
            } else {
                d.m[0] as i128
            };
            return self.div_floor_small(small);
        }
        let neg = self.neg != d.neg;
        let (q, inexact) = if mag_cmp(&self.m[..self.len], &d.m[..d.len]).is_lt() {
            (Self::ZERO, self.len > 0)
        } else {
            let (q, rem) = mag_divrem(&self.m[..self.len], &d.m[..d.len]);
            (Self::from_mag(false, q, self.len - d.len + 1), rem)
        };
        if !neg {
            return Some(q);
        }
        let q = if inexact {
            q.add(&Self::from_i128(1))?
        } else {
            q
        };
        Some(q.neg())
    }

    /// Python's `x // d` for `0 < |d| < 2**64`.
    pub(super) fn div_floor_small(&self, d: i128) -> Option<Self> {
        let du = d.unsigned_abs();
        if du == 0 || du > u64::MAX as u128 {
            return None;
        }
        let mut m = [0; C];
        let mut rem: u128 = 0;
        for i in (0..self.len).rev() {
            let cur = (rem << 64) | self.m[i] as u128;
            m[i] = (cur / du) as u64;
            rem = cur % du;
        }
        let q = Self::from_mag(false, m, self.len);
        let neg = self.neg != (d < 0);
        if !neg {
            return Some(q);
        }
        let q = if rem != 0 {
            q.add(&Self::from_i128(1))?
        } else {
            q
        };
        Some(q.neg())
    }
}

fn mag_cmp(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

/// The quotient of `u / v` (`v` of two or more limbs, `u >= v`) and
/// whether the remainder is nonzero: Knuth, TAOCP vol. 2, 4.3.1 D.
fn mag_divrem<const C: usize>(u: &[u64], v: &[u64]) -> ([u64; C], bool) {
    let (n, m) = (v.len(), u.len() - v.len());
    let s = v[n - 1].leading_zeros();
    let shift = |x: &[u64], out: &mut [u64]| {
        let mut carry = 0u64;
        for (i, &limb) in x.iter().enumerate() {
            out[i] = (limb << s) | carry;
            carry = if s > 0 { limb >> (64 - s) } else { 0 };
        }
        carry
    };
    let mut vn = [0u64; MAX_LIMBS];
    shift(v, &mut vn);
    let mut un = [0u64; MAX_LIMBS + 1];
    un[u.len()] = shift(u, &mut un);
    let b: u128 = 1 << 64;
    let mut q = [0u64; C];
    for j in (0..=m).rev() {
        let num = ((un[j + n] as u128) << 64) | un[j + n - 1] as u128;
        let mut qhat = num / vn[n - 1] as u128;
        let mut rhat = num % vn[n - 1] as u128;
        while qhat >= b || qhat * vn[n - 2] as u128 > ((rhat << 64) | un[j + n - 2] as u128) {
            qhat -= 1;
            rhat += vn[n - 1] as u128;
            if rhat >= b {
                break;
            }
        }
        // un[j..j+n+1] -= qhat * vn
        let mut borrow: i128 = 0;
        let mut carry: u128 = 0;
        for i in 0..n {
            let p = qhat * vn[i] as u128 + carry;
            carry = p >> 64;
            let t = un[i + j] as i128 - borrow - (p as u64) as i128;
            un[i + j] = t as u64;
            borrow = if t < 0 { 1 } else { 0 };
        }
        let t = un[j + n] as i128 - borrow - carry as i128;
        un[j + n] = t as u64;
        if t < 0 {
            // qhat was one too large: add v back.
            qhat -= 1;
            let mut c: u128 = 0;
            for i in 0..n {
                let sum = un[i + j] as u128 + vn[i] as u128 + c;
                un[i + j] = sum as u64;
                c = sum >> 64;
            }
            un[j + n] = un[j + n].wrapping_add(c as u64);
        }
        q[j] = qhat as u64;
    }
    (q, un[..n].iter().any(|&l| l != 0))
}

fn mag_add<const C: usize>(a: &[u64], b: &[u64]) -> Option<([u64; C], usize)> {
    let (a, b) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut m = [0; C];
    let mut carry = 0u64;
    for i in 0..a.len() {
        let (s1, c1) = a[i].overflowing_add(*b.get(i).unwrap_or(&0));
        let (s2, c2) = s1.overflowing_add(carry);
        m[i] = s2;
        carry = (c1 || c2) as u64;
    }
    if carry == 0 {
        return Some((m, a.len()));
    }
    if a.len() == C {
        return None;
    }
    m[a.len()] = 1;
    Some((m, a.len() + 1))
}

/// `a - b` for `a >= b`.
fn mag_sub<const C: usize>(a: &[u64], b: &[u64]) -> [u64; C] {
    let mut m = [0; C];
    let mut borrow = 0u64;
    for i in 0..a.len() {
        let (d1, b1) = a[i].overflowing_sub(*b.get(i).unwrap_or(&0));
        let (d2, b2) = d1.overflowing_sub(borrow);
        m[i] = d2;
        borrow = (b1 || b2) as u64;
    }
    m
}

#[cfg(test)]
#[path = "hypsum_fixed/tests.rs"]
mod tests;
