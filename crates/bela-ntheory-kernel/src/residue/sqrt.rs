//! Square roots modulo `n`: Tonelli-Shanks for primes, Hensel lifting for
//! prime powers, and the per-prime-power pieces `sqrt_mod_iter` combines.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use crate::factor::factorint;
use crate::modular::{crt1, crt2};
use crate::primetest::jacobi;
use crate::util::{big, bit_scan1, invert, modpow, remove};

fn tonelli_shanks(a: &BigInt, p: &BigInt) -> BigInt {
    let pm1: BigInt = p - 1;
    let s = bit_scan1(&pm1);
    let t: BigInt = p >> s;
    let d = if (p % 12u32).to_u32() == Some(5) {
        big(3)
    } else if matches!((p % 5u32).to_u32(), Some(2 | 3)) {
        big(5)
    } else {
        let mut d = big(6);
        while jacobi(&d, p) != -1 {
            d += 1;
        }
        d
    };
    let aa = modpow(a, &t, p);
    let dd = modpow(&d, &t, p);
    let mut m = BigInt::zero();
    for i in 0..s {
        let adm = (&aa * modpow(&dd, &m, p)) % p;
        let adm = modpow(&adm, &(BigInt::one() << (s - 1 - i)), p);
        if adm == pm1 {
            m += BigInt::one() << i;
        }
    }
    (modpow(a, &((&t + 1) >> 1), p) * modpow(&dd, &(&m >> 1), p)) % p
}

/// `_sqrt_mod_prime_power(a, p, k)`: the sorted roots of `x**2 = a` modulo
/// `p**k` for `a` prime to `p`, or None.
pub fn sqrt_mod_prime_power(a: &BigInt, p: &BigInt, k: u64) -> Option<Vec<BigInt>> {
    let pk = num_traits::pow(p.clone(), k as usize);
    let a = a.mod_floor(&pk);
    if *p == big(2) {
        if (&a % 8u32).to_u32() != Some(1) {
            return None;
        }
        if k <= 3 {
            let mut v = vec![];
            let mut i = BigInt::one();
            while i < pk {
                v.push(i.clone());
                i += 2;
            }
            return Some(v);
        }
        let mut r = BigInt::one();
        for nx in 3..k {
            if ((&r * &r - &a) >> nx).is_odd() {
                r += BigInt::one() << (nx - 1);
            }
        }
        let h: BigInt = BigInt::one() << (k - 1);
        let mut v = vec![
            r.clone(),
            &pk - &r,
            (&r + &h).mod_floor(&pk),
            (-(&r + &h)).mod_floor(&pk),
        ];
        v.sort();
        return Some(v);
    }
    if jacobi(&a, p) != 1 {
        return None;
    }
    let mut res = if (p % 4u32).to_u32() == Some(3) {
        modpow(&a, &((p + 1) >> 2), p)
    } else if (p % 8u32).to_u32() == Some(5) {
        let mut r = modpow(&a, &((p + 3) >> 3), p);
        if (&r * &r) % p != &a % p {
            r = (r * modpow(&big(2), &((p - 1) >> 2), p)) % p;
        }
        r
    } else {
        tonelli_shanks(&(&a % p), p)
    };
    if k > 1 {
        let mut px = p.clone();
        for _ in 0..(64 - k.leading_zeros() - 1) {
            px = &px * &px;
            let frinv = invert(&(2 * &res), &px)?;
            res = (&res - (&res * &res - &a) * frinv).mod_floor(&px);
        }
        if k & (k - 1) != 0 {
            let frinv = invert(&(2 * &res), &pk)?;
            res = (&res - (&res * &res - &a) * frinv).mod_floor(&pk);
        }
    }
    let mut v = vec![res.clone(), &pk - &res];
    v.sort();
    Some(v)
}

/// The roots modulo one prime power `p**e`, as `sqrt_mod_iter` walks them.
#[derive(Clone, Debug)]
pub enum SqrtPart {
    /// An explicit sorted list.
    List(Vec<BigInt>),
    /// `x for rx in res for x in range(rx*mult, bound, step)`; `lazy`
    /// marks the generator case of `_sqrt_mod1`.
    Prog {
        res: Vec<BigInt>,
        mult: BigInt,
        step: BigInt,
        bound: BigInt,
    },
}

/// `_sqrt_mod1(a, p, n)` for `a` divisible by `p`.
fn sqrt_mod1(a: &BigInt, p: &BigInt, n: u64) -> Option<SqrtPart> {
    let pn = num_traits::pow(p.clone(), n as usize);
    let a = a.mod_floor(&pn);
    if a.is_zero() {
        return Some(SqrtPart::Prog {
            res: vec![BigInt::zero()],
            mult: BigInt::one(),
            step: num_traits::pow(p.clone(), n.div_ceil(2) as usize),
            bound: pn,
        });
    }
    let (a, r) = remove(&a, p);
    if r % 2 == 1 {
        return None;
    }
    let res = sqrt_mod_prime_power(&a, p, n - r)?;
    let m = r / 2;
    Some(SqrtPart::Prog {
        res,
        mult: num_traits::pow(p.clone(), m as usize),
        step: num_traits::pow(p.clone(), (n - m) as usize),
        bound: pn,
    })
}

/// The pieces of `sqrt_mod_iter(a, p)`: `(p**e, roots)` per prime power
/// of `p`, and whether SymPy combines them with `iproduct` (when some
/// prime divides `a`). None when there is no root.
pub fn sqrt_mod_parts(a: &BigInt, p: &BigInt) -> Option<(Vec<(BigInt, SqrtPart)>, bool)> {
    let mut out = vec![];
    let mut diag = false;
    for (px, ex) in factorint(p) {
        let part = if !(a.mod_floor(&px)).is_zero() {
            SqrtPart::List(sqrt_mod_prime_power(a, &px, ex as u64)?)
        } else {
            diag = true;
            sqrt_mod1(a, &px, ex as u64)?
        };
        out.push((num_traits::pow(px, ex as usize), part));
    }
    Some((out, diag))
}

impl SqrtPart {
    /// All the values, in order.
    pub fn values(&self) -> Vec<BigInt> {
        match self {
            SqrtPart::List(v) => v.clone(),
            SqrtPart::Prog {
                res,
                mult,
                step,
                bound,
            } => {
                let mut v = vec![];
                for rx in res {
                    let mut x = rx * mult;
                    while x < *bound {
                        v.push(x.clone());
                        x += step;
                    }
                }
                v
            }
        }
    }
}

/// All roots of `x**2 = a (mod p)`, sorted.
pub(crate) fn sqrt_mod_all(a: &BigInt, p: &BigInt) -> Vec<BigInt> {
    if p.is_one() {
        return vec![BigInt::zero()];
    }
    let Some((parts, _)) = sqrt_mod_parts(a, p) else {
        return vec![];
    };
    let ms: Vec<BigInt> = parts.iter().map(|(m, _)| m.clone()).collect();
    let vals: Vec<Vec<BigInt>> = parts.iter().map(|(_, v)| v.values()).collect();
    let mut out: Vec<BigInt> = if vals.len() == 1 {
        vals[0].clone()
    } else {
        let (mm, e, s) = crt1(&ms);
        let mut combos: Vec<Vec<BigInt>> = vec![vec![]];
        for vs in &vals {
            combos = combos
                .into_iter()
                .flat_map(|c| {
                    vs.iter().map(move |x| {
                        let mut c = c.clone();
                        c.push(x.clone());
                        c
                    })
                })
                .collect();
        }
        combos.iter().map(|u| crt2(&ms, u, &mm, &e, &s)).collect()
    };
    out.sort();
    out.dedup();
    out
}
