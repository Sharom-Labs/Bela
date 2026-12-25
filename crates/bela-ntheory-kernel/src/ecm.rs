//! `sympy.ntheory.ecm`: Lenstra's elliptic curve method on Montgomery
//! curves, with SymPy's stage-2 baby-step giant-step and its random
//! curve choice.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::NResult;
use crate::factor::perfect_power_max;
use crate::generate::primes_in;
use crate::primetest::isprime;
use crate::rng::PyRandom;
use crate::util::PowMod as _;
use crate::util::{big, invert, isqrt};

mod montgomery;

/// A point `(X : Z)` of the Montgomery curve `b*y**2 = x**3 + a*x**2 + x`,
/// with `a_24 = (a + 2)/4`.
#[derive(Clone, Debug)]
pub struct Point {
    pub x: BigInt,
    pub z: BigInt,
    pub a_24: BigInt,
    pub modulus: BigInt,
}

// Coordinate arithmetic borrows the curve parameters. In a Montgomery
// ladder they are fixed, so cloning a24/modulus into two new Points at every
// bit wastes allocations without doing any mathematical work.
fn add_coordinates(
    (px, pz): (&BigInt, &BigInt),
    (qx, qz): (&BigInt, &BigInt),
    (dx, dz): (&BigInt, &BigInt),
    modulus: &BigInt,
) -> (BigInt, BigInt) {
    let u = (px - pz) * (qx + qz);
    let v = (px + pz) * (qx - qz);
    let (add, subt) = (&u + &v, &u - &v);
    let x = (dz * &add * &add).mod_floor(modulus);
    let z = (dx * &subt * &subt).mod_floor(modulus);
    (x, z)
}

fn double_coordinates(
    (x, z): (&BigInt, &BigInt),
    a24: &BigInt,
    modulus: &BigInt,
) -> (BigInt, BigInt) {
    let s = x + z;
    let d = x - z;
    let u = (&s * &s).mod_floor(modulus);
    let v = (&d * &d).mod_floor(modulus);
    let diff = &u - &v;
    let x = (&u * &v).mod_floor(modulus);
    let z = (&diff * (&v + a24 * &diff)).mod_floor(modulus);
    (x, z)
}

impl Point {
    pub fn new(x: BigInt, z: BigInt, a_24: BigInt, modulus: BigInt) -> Point {
        Point {
            x,
            z,
            a_24,
            modulus,
        }
    }

    /// `P + Q` given `diff = P - Q`.
    pub fn add(&self, q: &Point, diff: &Point) -> Point {
        let (x, z) = add_coordinates(
            (&self.x, &self.z),
            (&q.x, &q.z),
            (&diff.x, &diff.z),
            &self.modulus,
        );
        Point::new(x, z, self.a_24.clone(), self.modulus.clone())
    }

    /// `2*P`.
    pub fn double(&self) -> Point {
        let (x, z) = double_coordinates((&self.x, &self.z), &self.a_24, &self.modulus);
        Point::new(x, z, self.a_24.clone(), self.modulus.clone())
    }

    /// `k*P` by the Montgomery ladder (`k >= 1`).
    pub fn mont_ladder(&self, k: &BigInt) -> Point {
        // Fixed-width coordinate kernels amortize setup even for short ladders.
        // Keep zero/one-bit scalars on the classic path: it returns raw inputs.
        let bits = k.bits();
        if (bits > 64 || (bits > 1 && self.modulus.bits() <= 128))
            && self.modulus > BigInt::one()
            && self.modulus.is_odd()
        {
            return montgomery::ladder(self, k);
        }
        self.mont_ladder_classic(k)
    }

    fn mont_ladder_classic(&self, k: &BigInt) -> Point {
        let diff = (&self.x, &self.z);
        let mut q = (self.x.clone(), self.z.clone());
        let mut r = double_coordinates(diff, &self.a_24, &self.modulus);
        let bits = k.bits();
        for i in (0..bits.saturating_sub(1)).rev() {
            if k.bit(i) {
                q = add_coordinates((&r.0, &r.1), (&q.0, &q.1), diff, &self.modulus);
                r = double_coordinates((&r.0, &r.1), &self.a_24, &self.modulus);
            } else {
                r = add_coordinates((&q.0, &q.1), (&r.0, &r.1), diff, &self.modulus);
                q = double_coordinates((&q.0, &q.1), &self.a_24, &self.modulus);
            }
        }
        Point::new(q.0, q.1, self.a_24.clone(), self.modulus.clone())
    }
}

/// `_ecm_one_factor(n, B1, B2, max_curve, seed)`: a proper factor of `n`,
/// or None.
pub fn ecm_one_factor(
    n: &BigInt,
    b1: u64,
    b2: u64,
    max_curve: u64,
    seed: &BigInt,
) -> Option<BigInt> {
    ecm_one_factor_checked(n, b1, b2, max_curve, seed, &mut || true)
}

/// [`ecm_one_factor`], calling `keep_going` before each curve and stopping
/// with `None` when it returns false.
pub fn ecm_one_factor_checked(
    n: &BigInt,
    b1: u64,
    b2: u64,
    max_curve: u64,
    seed: &BigInt,
    keep_going: &mut dyn FnMut() -> bool,
) -> Option<BigInt> {
    let mut rng = PyRandom::new(seed);
    let d = isqrt(&BigInt::from(b2))
        .to_u64()
        .unwrap_or(u64::MAX)
        .min((b1 / 2).saturating_sub(1));
    // `sieve.extend(D)`.
    crate::generate::global::extend(d);
    let mut k = BigInt::one();
    for p in primes_in(2, b1 + 1) {
        let e = ((b1 as f64).ln() / (p as f64).ln()) as usize;
        k *= num_traits::pow(BigInt::from(p), e);
    }
    let mut deltas_list: Vec<Vec<usize>> = vec![];
    let mut r = b1 + 2 * d;
    while r < b2 + 2 * d {
        let mut ds: Vec<usize> = primes_in(r - 2 * d, r + 2 * d)
            .into_iter()
            .map(|q| (q.abs_diff(r) >> 1) as usize)
            .collect();
        ds.sort_unstable();
        ds.dedup();
        deltas_list.push(ds);
        r += 4 * d;
    }
    let curves = Curves {
        n,
        b1,
        d,
        k: &k,
        deltas_list: &deltas_list,
        montgomery_modulus: n > &BigInt::one() && n.is_odd(),
    };
    if b1 >= PAR_MIN_B1 && max_curve >= 2 && bela_par::threads() > 1 && !bela_par::in_worker() {
        return curves.waves(&mut rng, max_curve);
    }
    let mut stage_two = None;
    for _ in 0..max_curve {
        if !keep_going() {
            return None;
        }
        let sigma = rng.randint(&big(6), &(n - 1));
        if let Some(g) = curves.run(&sigma, &mut stage_two) {
            return Some(g);
        }
    }
    None
}

/// Curves cost about `b1` microseconds each (the ladder by `k`, about
/// `1.44*b1` bits, then stage two); below this `b1` a wave isn't worth
/// dispatching.
const PAR_MIN_B1: u64 = 200;

/// One `_ecm_one_factor` call's fixed data: everything but the curve.
struct Curves<'a> {
    n: &'a BigInt,
    b1: u64,
    d: u64,
    k: &'a BigInt,
    deltas_list: &'a [Vec<usize>],
    montgomery_modulus: bool,
}

impl Curves<'_> {
    /// The curve of `sigma`: a proper factor of `n`, or `None` to go on
    /// with the next curve. A curve's outcome depends on nothing but its
    /// `sigma` (the stage-two state only reuses storage).
    fn run(&self, sigma: &BigInt, stage_two: &mut Option<montgomery::StageTwo>) -> Option<BigInt> {
        let n = self.n;
        let u: BigInt = (sigma * sigma - 5u32).mod_floor(n);
        let v = (BigInt::from(4) * sigma).mod_floor(n);
        let u_3 = u.pow_mod(&big(3), n);
        let a24 = match invert(&(BigInt::from(16) * &u_3 * &v), n) {
            Some(inv) => {
                ((&v - &u).mod_floor(n).pow_mod(&big(3), n) * (BigInt::from(3) * &u + &v) * inv)
                    .mod_floor(n)
            }
            None => {
                let g = (BigInt::from(2) * &u_3 * &v).gcd(n);
                return (g != *n).then_some(g);
            }
        };
        let q = Point::new(u_3, v.pow_mod(&big(3), n), a24, n.clone());
        let q = q.mont_ladder(self.k);
        let g = q.z.gcd(n);
        if !g.is_one() && g != *n {
            return Some(g);
        } else if g == *n {
            return None;
        }
        let g = if self.montgomery_modulus {
            stage_two
                .get_or_insert_with(|| montgomery::StageTwo::new(n, self.d as usize))
                .product(&q, self.d, self.b1, self.deltas_list)
        } else {
            stage_two_classic(&q, self.d, self.b1, self.deltas_list)
        };
        let g = n.gcd(&g);
        (!g.is_one() && g != *n).then_some(g)
    }

    /// The serial loop over `max_curve` curves, in waves of one curve per
    /// thread (design §6.3): each curve draws its `sigma` from the stream
    /// before doing any work, so a wave's sigmas are the next ones the
    /// serial loop would draw, and the wave's lowest-index success is the
    /// factor the serial loop returns. Curves after it are wasted work.
    fn waves(&self, rng: &mut PyRandom, max_curve: u64) -> Option<BigInt> {
        let w = bela_par::threads() as u64;
        let mut done = 0;
        while done < max_curve {
            let m = w.min(max_curve - done);
            let sigmas: Vec<BigInt> = (0..m)
                .map(|_| rng.randint(&big(6), &(self.n - 1)))
                .collect();
            let found = bela_par::race(sigmas.len(), 2, |i| self.run(&sigmas[i], &mut None));
            if let Some((_, g)) = found {
                return Some(g);
            }
            done += m;
        }
        None
    }
}

// Reference/fallback for moduli that do not admit a Montgomery radix.
fn stage_two_classic(q: &Point, d: u64, b1: u64, deltas_list: &[Vec<usize>]) -> BigInt {
    let n = &q.modulus;
    let mut s: Vec<Point> = Vec::with_capacity(d as usize);
    let mut beta: Vec<BigInt> = vec![BigInt::zero(); d as usize];
    s.push(q.clone());
    let q2 = q.double();
    s.push(q2.add(q, q));
    beta[0] = (&s[0].x * &s[0].z).mod_floor(n);
    beta[1] = (&s[1].x * &s[1].z).mod_floor(n);
    for dd in 2..d as usize {
        let next = s[dd - 1].add(&q2, &s[dd - 2]);
        beta[dd] = (&next.x * &next.z).mod_floor(n);
        s.push(next);
    }
    let mut g = BigInt::one();
    let w = q.mont_ladder(&BigInt::from(4 * d));
    let mut t = q.mont_ladder(&BigInt::from(b1 - 2 * d));
    let mut rr = q.mont_ladder(&BigInt::from(b1 + 2 * d));
    for deltas in deltas_list {
        let alpha = (&rr.x * &rr.z).mod_floor(n);
        for &delta in deltas {
            let f = (&rr.x - &s[delta].x) * (&rr.z + &s[delta].z) - &alpha + &beta[delta];
            g = (g * f).mod_floor(n);
        }
        let next = rr.add(&w, &t);
        t = rr;
        rr = next;
    }
    g
}

/// `ecm(n, B1, B2, max_curve, seed)`: the distinct prime factors of `|n|`.
pub fn ecm(n: &BigInt, b1: u64, b2: u64, max_curve: u64, seed: &BigInt) -> NResult<Vec<BigInt>> {
    if b1 % 2 != 0 || b2 % 2 != 0 {
        return Err("both bounds must be even".into());
    }
    if n.is_zero() {
        // Every trial prime divides zero forever (SymPy never returns).
        return Err("cannot factor zero".into());
    }
    const TF_LIMIT: u64 = 100_000;
    let mut n = n.abs();
    let mut factors: Vec<BigInt> = vec![];
    if n.is_one() {
        return Ok(factors);
    }
    for p in crate::generate::global::sieve_primes(2, TF_LIMIT) {
        let pb = BigInt::from(p);
        if (&n % &pb).is_zero() {
            factors.push(pb.clone());
            while (&n % &pb).is_zero() {
                n /= &pb;
            }
            if n.is_one() {
                return Ok(factors);
            }
        }
    }
    let mut queue: Vec<BigInt> = vec![];
    fn check(m: BigInt, factors: &mut Vec<BigInt>, queue: &mut Vec<BigInt>) {
        // A unit has no prime factors and needs no elliptic-curve work.
        if m.is_one() {
            return;
        }
        if isprime(&m) {
            if !factors.contains(&m) {
                factors.push(m);
            }
            return;
        }
        if let Some((b, _)) = perfect_power_max(&m, TF_LIMIT) {
            return check(b, factors, queue);
        }
        queue.push(m);
    }
    check(n, &mut factors, &mut queue);
    while let Some(m) = queue.pop() {
        let Some(f) = ecm_one_factor(&m, b1, b2, max_curve, seed) else {
            return Err("Increase the bounds".into());
        };
        let rest = &m / &f;
        check(f, &mut factors, &mut queue);
        check(rest, &mut factors, &mut queue);
    }
    factors.sort();
    Ok(factors)
}

#[cfg(test)]
#[path = "ecm/tests.rs"]
mod tests;

// The phase-2 benchmark (docs/design/parallelism.md §13).
#[cfg(all(test, unix))]
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../bench/phase2/ecm.rs"
));
