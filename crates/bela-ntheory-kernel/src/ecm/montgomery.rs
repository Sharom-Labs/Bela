//! Modular coordinate arithmetic for ECM. Wide residues stay in Montgomery
//! form; word-size moduli use ordinary residues with reciprocal reduction.
//! Conversion preserves exact projective coordinates, not just affine points.

use num_bigint::{BigInt, BigUint};
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _};

mod word;
use word::{NativeRing, WordRing};

use super::Point;

struct Ring {
    modulus: BigUint,
    mask: BigUint,
    negative_inverse: BigUint,
    bits: usize,
}

type Coordinates<T> = (T, T);

impl Ring {
    fn new(modulus: &BigInt) -> Self {
        let bits = modulus.bits().div_ceil(64) as usize * 64;
        let radix = BigInt::one() << bits;
        let inverse = crate::util::invert(modulus, &radix).expect("odd modulus");
        Self {
            modulus: modulus.to_biguint().expect("positive modulus"),
            mask: (&radix - 1u32).to_biguint().unwrap(),
            negative_inverse: (radix - inverse).to_biguint().unwrap(),
            bits,
        }
    }

    fn encode(&self, x: &BigInt) -> BigUint {
        let modulus = BigInt::from(self.modulus.clone());
        (x.mod_floor(&modulus).to_biguint().unwrap() << self.bits) % &self.modulus
    }

    fn reduce(&self, t: BigUint) -> BigUint {
        let m = ((&t & &self.mask) * &self.negative_inverse) & &self.mask;
        let u = (t + m * &self.modulus) >> self.bits;
        if u >= self.modulus {
            u - &self.modulus
        } else {
            u
        }
    }

    fn mul(&self, a: &BigUint, b: &BigUint) -> BigUint {
        self.reduce(a * b)
    }

    fn add(&self, a: &BigUint, b: &BigUint) -> BigUint {
        let sum = a + b;
        if sum >= self.modulus {
            sum - &self.modulus
        } else {
            sum
        }
    }

    fn sub(&self, a: &BigUint, b: &BigUint) -> BigUint {
        if a >= b {
            a - b
        } else {
            &self.modulus - (b - a)
        }
    }
}

trait Arithmetic {
    type Value: Clone;
    fn encode(&self, x: &BigInt) -> Self::Value;
    fn decode(&self, x: Self::Value) -> BigInt;
    fn mul(&self, a: &Self::Value, b: &Self::Value) -> Self::Value;
    fn add(&self, a: &Self::Value, b: &Self::Value) -> Self::Value;
    fn sub(&self, a: &Self::Value, b: &Self::Value) -> Self::Value;

    fn ladder(
        &self,
        diff: &Coordinates<Self::Value>,
        a24: &Self::Value,
        k: &BigInt,
    ) -> Coordinates<Self::Value> {
        let mut q = diff.clone();
        let mut r = self.double(&q, a24);
        for i in (0..k.bits().saturating_sub(1)).rev() {
            if k.bit(i) {
                q = self.differential_add(&r, &q, diff);
                r = self.double(&r, a24);
            } else {
                r = self.differential_add(&q, &r, diff);
                q = self.double(&q, a24);
            }
        }
        q
    }

    fn double(
        &self,
        (x, z): &Coordinates<Self::Value>,
        a24: &Self::Value,
    ) -> Coordinates<Self::Value> {
        let s = self.add(x, z);
        let d = self.sub(x, z);
        let u = self.mul(&s, &s);
        let v = self.mul(&d, &d);
        let diff = self.sub(&u, &v);
        let x = self.mul(&u, &v);
        let z = self.mul(&diff, &self.add(&v, &self.mul(a24, &diff)));
        (x, z)
    }

    fn differential_add(
        &self,
        p: &Coordinates<Self::Value>,
        q: &Coordinates<Self::Value>,
        d: &Coordinates<Self::Value>,
    ) -> Coordinates<Self::Value> {
        let u = self.mul(&self.sub(&p.0, &p.1), &self.add(&q.0, &q.1));
        let v = self.mul(&self.add(&p.0, &p.1), &self.sub(&q.0, &q.1));
        let sum = self.add(&u, &v);
        let diff = self.sub(&u, &v);
        (
            self.mul(&d.1, &self.mul(&sum, &sum)),
            self.mul(&d.0, &self.mul(&diff, &diff)),
        )
    }
}

impl Arithmetic for Ring {
    type Value = BigUint;
    fn encode(&self, x: &BigInt) -> BigUint {
        Ring::encode(self, x)
    }
    fn decode(&self, x: BigUint) -> BigInt {
        BigInt::from(self.reduce(x))
    }
    fn mul(&self, a: &BigUint, b: &BigUint) -> BigUint {
        Ring::mul(self, a, b)
    }
    fn add(&self, a: &BigUint, b: &BigUint) -> BigUint {
        Ring::add(self, a, b)
    }
    fn sub(&self, a: &BigUint, b: &BigUint) -> BigUint {
        Ring::sub(self, a, b)
    }
}

pub(super) fn ladder(point: &Point, k: &BigInt) -> Point {
    if let Some(n) = point.modulus.to_u64() {
        ladder_with_ring(point, k, NativeRing::new(n))
    } else if let Some(n) = point.modulus.to_u128() {
        ladder_with_ring(point, k, WordRing::new(n))
    } else {
        ladder_with_ring(point, k, Ring::new(&point.modulus))
    }
}

fn ladder_with_ring<R: Arithmetic>(point: &Point, k: &BigInt, ring: R) -> Point {
    let diff = (ring.encode(&point.x), ring.encode(&point.z));
    let a24 = ring.encode(&point.a_24);
    let q = ring.ladder(&diff, &a24, k);
    Point::new(
        ring.decode(q.0),
        ring.decode(q.1),
        point.a_24.clone(),
        point.modulus.clone(),
    )
}

/// Reuse the modulus and baby-step storage across curves. All stage-two
/// coordinates and accumulated factors stay encoded until the final product.
pub(super) struct StageTwo(StageTwoKind);

enum StageTwoKind {
    Native(StageTwoState<NativeRing>),
    Word(StageTwoState<WordRing>),
    Wide(StageTwoState<Ring>),
}

struct StageTwoState<R: Arithmetic> {
    ring: R,
    points: Vec<Coordinates<R::Value>>,
    beta: Vec<R::Value>,
}

impl StageTwo {
    pub(super) fn new(modulus: &BigInt, d: usize) -> Self {
        if let Some(n) = modulus.to_u64() {
            return Self(StageTwoKind::Native(StageTwoState::new(
                NativeRing::new(n),
                d,
            )));
        }
        Self(match modulus.to_u128() {
            Some(n) => StageTwoKind::Word(StageTwoState::new(WordRing::new(n), d)),
            None => StageTwoKind::Wide(StageTwoState::new(Ring::new(modulus), d)),
        })
    }
    pub(super) fn product(
        &mut self,
        point: &Point,
        d: u64,
        b1: u64,
        deltas: &[Vec<usize>],
    ) -> BigInt {
        match &mut self.0 {
            StageTwoKind::Native(stage) => stage.product(point, d, b1, deltas),
            StageTwoKind::Word(stage) => stage.product(point, d, b1, deltas),
            StageTwoKind::Wide(stage) => stage.product(point, d, b1, deltas),
        }
    }
}

impl<R: Arithmetic> StageTwoState<R> {
    fn new(ring: R, d: usize) -> Self {
        Self {
            ring,
            points: Vec::with_capacity(d),
            beta: Vec::with_capacity(d),
        }
    }
    fn product(&mut self, point: &Point, d: u64, b1: u64, deltas: &[Vec<usize>]) -> BigInt {
        let ring = &self.ring;
        let q = (ring.encode(&point.x), ring.encode(&point.z));
        let a24 = ring.encode(&point.a_24);
        self.points.clear();
        self.beta.clear();
        self.points.push(q.clone());
        let q2 = ring.double(&q, &a24);
        self.points.push(ring.differential_add(&q2, &q, &q));
        for i in 2..d as usize {
            let next = ring.differential_add(&self.points[i - 1], &q2, &self.points[i - 2]);
            self.points.push(next);
        }
        for p in &self.points {
            self.beta.push(ring.mul(&p.0, &p.1));
        }
        let w = ring.ladder(&q, &a24, &BigInt::from(4 * d));
        let mut t = ring.ladder(&q, &a24, &BigInt::from(b1 - 2 * d));
        let mut r = ring.ladder(&q, &a24, &BigInt::from(b1 + 2 * d));
        let mut g = ring.encode(&BigInt::one());
        for ds in deltas {
            let alpha = ring.mul(&r.0, &r.1);
            for &delta in ds {
                let s = &self.points[delta];
                let f = ring.add(
                    &ring.sub(
                        &ring.mul(&ring.sub(&r.0, &s.0), &ring.add(&r.1, &s.1)),
                        &alpha,
                    ),
                    &self.beta[delta],
                );
                g = ring.mul(&g, &f);
            }
            let next = ring.differential_add(&r, &w, &t);
            t = r;
            r = next;
        }
        ring.decode(g)
    }
}

#[cfg(test)]
#[path = "montgomery/tests.rs"]
mod tests;
