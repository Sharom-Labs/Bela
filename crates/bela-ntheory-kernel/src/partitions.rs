//! `sympy.ntheory.partitions_`: the partition numbers `p(n)`, by Euler's
//! pentagonal recurrence for small `n` and the Hardy-Ramanujan-Rademacher
//! series (in mpmath's arithmetic, `bela-mp`) for large `n`.

use std::cell::RefCell;
use std::sync::OnceLock;

use num_bigint::BigInt;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};
use bela_mp::Mpf;
use bela_mp::elefun::{mpf_cos, mpf_cosh_sinh, mpf_pi, mpf_sin};
use bela_mp::int::bitcount;
use bela_mp::mpf::{
    ROUND_FAST as R, from_int, from_rational, mpf_add, mpf_div, mpf_mul, mpf_sqrt, mpf_sub, to_int,
};

use crate::NResult;
use crate::residue::{is_quad_residue, sqrt_mod_prime_power};
use crate::util::PowMod as _;

thread_local! {
    static CACHE: RefCell<Vec<BigInt>> = RefCell::new(vec![BigInt::one(), BigInt::one()]);
}

/// `_partition_rec(n)`: `p(n)` by the pentagonal number recurrence.
pub fn partition_rec(n: usize) -> BigInt {
    CACHE.with(|c| {
        let mut prev = c.borrow_mut();
        while prev.len() <= n {
            let m = prev.len();
            let mut v = BigInt::zero();
            let mut penta = 0usize;
            for i in 0.. {
                penta += 3 * i + 1;
                if penta > m {
                    break;
                }
                let np = m - penta;
                let mut s = prev[np].clone();
                if np > i {
                    s += &prev[np - i - 1];
                }
                if i % 2 == 1 {
                    v -= s;
                } else {
                    v += s;
                }
            }
            prev.push(v);
        }
        prev[n].clone()
    })
}

fn cache_length() -> usize {
    CACHE.with(|c| c.borrow().len())
}

struct Tables {
    factor: Vec<u32>,
    totient: Vec<u64>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let maxn = 100_000usize;
        let mut factor = vec![0u32; maxn];
        let mut totient = vec![1u64; maxn];
        let lim = (maxn as f64).sqrt() as usize + 5;
        for i in 2..lim {
            if factor[i] == 0 {
                let mut j = i * i;
                while j < maxn {
                    if factor[j] == 0 {
                        factor[j] = i as u32;
                    }
                    j += i;
                }
            }
        }
        for i in 2..maxn {
            if factor[i] == 0 {
                factor[i] = i as u32;
                totient[i] = i as u64 - 1;
                continue;
            }
            let x = factor[i] as usize;
            let y = i / x;
            totient[i] = if y % x == 0 {
                totient[y] * x as u64
            } else {
                totient[y] * (x as u64 - 1)
            };
        }
        Tables { factor, totient }
    })
}

fn fi(n: i64) -> Mpf {
    from_int(BigInt::from(n), 0, R)
}

fn pow_mod_u(b: i64, e: u64, m: i64) -> i64 {
    BigInt::from(b)
        .pow_mod(&BigInt::from(e), &BigInt::from(m))
        .to_i64()
        .unwrap_or(0)
}

fn rem(a: i64, m: i64) -> i64 {
    a.rem_euclid(m)
}

/// The Kloosterman-type sum `A_k(n)` of the Rademacher series.
fn a_sum(n: i64, k: i64, prec: i64) -> Mpf {
    if k == 1 {
        return Mpf::one();
    }
    let t = tables();
    let mut k1 = k;
    let mut e = 0i64;
    let p = t.factor[k as usize] as i64;
    while k1 % p == 0 {
        k1 /= p;
        e += 1;
    }
    let k2 = k / k1;
    let mut v = 1 - 24 * n;
    let pi = mpf_pi(prec, R);
    let sqrt_mod0 = |v: i64, p: i64, k: u64| -> i64 {
        sqrt_mod_prime_power(&BigInt::from(v), &BigInt::from(p), k)
            .and_then(|r| r.first().and_then(|x| x.to_i64()))
            .unwrap_or(0)
    };
    if k1 == 1 {
        if p == 2 {
            let m_ = 8 * k;
            v = m_ + rem(v, m_);
            v = (v as i128 * pow_mod_u(9, (k - 1) as u64, m_) as i128 % m_ as i128) as i64;
            let m = sqrt_mod0(v, 2, (e + 3) as u64);
            let arg = mpf_div(&mpf_mul(&fi(4 * m), &pi, prec, R), &fi(m_), prec, R).expect("div");
            let sign = if e % 2 == 0 { 1 } else { -1 };
            return mpf_mul(
                &mpf_mul(
                    &fi(sign * (2 - rem(m, 4))),
                    &mpf_sqrt(&fi(k), prec, R).expect("sqrt"),
                    prec,
                    R,
                ),
                &mpf_sin(&arg, prec, R),
                prec,
                R,
            );
        }
        if p == 3 {
            let m_ = 3 * k;
            v = m_ + rem(v, m_);
            if e > 1 {
                v = (v as i128 * pow_mod_u(64, (k / 3 - 1) as u64, m_) as i128 % m_ as i128) as i64;
            }
            let m = sqrt_mod0(v, 3, (e + 1) as u64);
            let arg = mpf_div(&mpf_mul(&fi(4 * m), &pi, prec, R), &fi(m_), prec, R).expect("div");
            let sign = if (e + 1) % 2 == 0 { 1 } else { -1 };
            return mpf_mul(
                &mpf_mul(
                    &fi(2 * sign * (3 - 2 * rem(m, 3))),
                    &mpf_sqrt(&fi(k / 3), prec, R).expect("sqrt"),
                    prec,
                    R,
                ),
                &mpf_sin(&arg, prec, R),
                prec,
                R,
            );
        }
        v = k + rem(v, k);
        let jacobi3 = if k % 12 == 5 || k % 12 == 7 { -1 } else { 1 };
        if v % p == 0 {
            if e == 1 {
                return mpf_mul(
                    &fi(jacobi3),
                    &mpf_sqrt(&fi(k), prec, R).expect("sqrt"),
                    prec,
                    R,
                );
            }
            return Mpf::zero();
        }
        if !is_quad_residue(&BigInt::from(v), &BigInt::from(p)).unwrap_or(false) {
            return Mpf::zero();
        }
        let phi = p.pow((e - 1) as u32) as u64 * (p as u64 - 1);
        // v * pow(576, phi - 1, k), unreduced.
        let v2 = BigInt::from(v) * BigInt::from(pow_mod_u(576, phi - 1, k));
        let m = sqrt_mod_prime_power(&v2, &BigInt::from(p), e as u64)
            .and_then(|r| r.first().and_then(|x| x.to_i64()))
            .unwrap_or(0);
        let arg = mpf_div(&mpf_mul(&fi(4 * m), &pi, prec, R), &fi(k), prec, R).expect("div");
        return mpf_mul(
            &mpf_mul(
                &fi(2 * jacobi3),
                &mpf_sqrt(&fi(k), prec, R).expect("sqrt"),
                prec,
                R,
            ),
            &mpf_cos(&arg, prec, R),
            prec,
            R,
        );
    }
    let tot = |x: i64| t.totient[x as usize];
    let gcd = |a: i64, b: i64| num_integer::gcd(a, b);
    let inv_pow = |b: i128, e: u64, m: i64| -> i128 {
        BigInt::from(b)
            .pow_mod(&BigInt::from(e), &BigInt::from(m))
            .to_i128()
            .unwrap_or(0)
    };
    if p != 2 || e >= 3 {
        let (d1, d2) = (gcd(k1, 24), gcd(k2, 24));
        let e = 24 / (d1 * d2);
        let n1 = rem(
            ((d2 as i128 * e as i128 * n as i128 + ((k2 * k2 - 1) / d1) as i128)
                * inv_pow((e * k2 * k2 * d2) as i128, tot(k1) - 1, k1))
            .rem_euclid(k1 as i128) as i64,
            k1,
        );
        let n2 = rem(
            ((d1 as i128 * e as i128 * n as i128 + ((k1 * k1 - 1) / d2) as i128)
                * inv_pow((e * k1 * k1 * d1) as i128, tot(k2) - 1, k2))
            .rem_euclid(k2 as i128) as i64,
            k2,
        );
        return mpf_mul(&a_sum(n1, k1, prec), &a_sum(n2, k2, prec), prec, R);
    }
    if e == 2 {
        let n1 =
            ((8 * n as i128 + 5) * inv_pow(128, tot(k1) - 1, k1)).rem_euclid(k1 as i128) as i64;
        let n2 = (4 + rem((n - 2 - (k1 * k1 - 1) / 8) * (k1 * k1), 4)) % 4;
        return mpf_mul(
            &mpf_mul(&fi(-1), &a_sum(n1, k1, prec), prec, R),
            &a_sum(n2, k2, prec),
            0,
            R,
        );
    }
    let n1 = ((8 * n as i128 + 1) * inv_pow(32, tot(k1) - 1, k1)).rem_euclid(k1 as i128) as i64;
    let n2 = (2 + rem(n - (k1 * k1 - 1) / 8, 2)) % 2;
    mpf_mul(&a_sum(n1, k1, prec), &a_sum(n2, k2, prec), prec, R)
}

fn d_term(n: i64, j: i64, prec: i64, sq23pi: &Mpf, sqrt8: &Mpf) -> Mpf {
    let j = fi(j);
    let pi = mpf_pi(prec, R);
    let a = mpf_div(sq23pi, &j, prec, R).expect("div");
    let b = mpf_sub(
        &fi(n),
        &from_rational(&BigInt::from(1), &BigInt::from(24), prec, R).expect("rational"),
        prec,
        R,
    );
    let c = mpf_sqrt(&b, prec, R).expect("sqrt");
    let (ch, sh) = mpf_cosh_sinh(&mpf_mul(&a, &c, 0, R), prec, R);
    let d = mpf_div(
        &mpf_sqrt(&j, prec, R).expect("sqrt"),
        &mpf_mul(&mpf_mul(sqrt8, &b, 0, R), &pi, 0, R),
        prec,
        R,
    )
    .expect("div");
    let e = mpf_sub(
        &mpf_mul(&a, &ch, 0, R),
        &mpf_div(&sh, &c, prec, R).expect("div"),
        prec,
        R,
    );
    mpf_mul(&d, &e, 0, R)
}

/// `_partition(n)`: the number of partitions of `n`.
pub fn partition(n: i64) -> NResult<BigInt> {
    if n < 0 {
        return Ok(BigInt::zero());
    }
    let cl = cache_length() as i64;
    if (n <= 200_000 && n - cl < 70) || (cl == 2 && n < 14400) {
        return Ok(partition_rec(n as usize));
    }
    let nf = n as f64;
    let pi = std::f64::consts::PI;
    let pbits = ((pi * (2.0 * nf / 3.0).sqrt() - (4.0 * nf).ln()) / 10f64.ln() + 1.0).trunc()
        * 10f64.log2();
    let mut p = (pbits * 1.1 + 100.0) as i64;
    let prec = p;
    let c1 = 44.0 * pi * pi / (225.0 * 3f64.sqrt());
    let c2 = pi * 2f64.sqrt() / 75.0;
    let c3 = pi * (2.0f64 / 3.0).sqrt();
    let big_m = |n: f64, nn: f64| {
        c1 / nn.sqrt() + c2 * (nn / (n - 1.0)).sqrt() * (c3 * n.sqrt() / nn).sinh()
    };
    let mut big = 9f64.max(nf.sqrt().ceil()) as i64;
    while big > 40 && big_m(nf, big as f64) < 0.5 {
        big /= 2;
    }
    let small = big;
    let mut small = small;
    let mut big = small * 2;
    while big - small > 1 {
        let nn = (big + small) / 2;
        if big_m(nf, nn as f64) < 0.5 {
            big = nn;
        } else {
            small = nn;
        }
    }
    let m = big;
    if m > 100_000 {
        return Err("Input too big".into());
    }
    let mut s = Mpf::zero();
    let sq23pi = mpf_mul(
        &mpf_sqrt(
            &from_rational(&BigInt::from(2), &BigInt::from(3), p, R).expect("rational"),
            p,
            R,
        )
        .expect("sqrt"),
        &mpf_pi(p, R),
        p,
        R,
    );
    let sqrt8 = mpf_sqrt(&fi(8), p, R).expect("sqrt");
    for q in 1..m {
        let a = a_sum(n, q, p);
        let d = d_term(n, q, p, &sq23pi, &sqrt8);
        s = mpf_add(&s, &mpf_mul(&a, &d, 0, R), prec, R);
        p = bitcount(&to_int(&d, None).expect("finite").abs()) + 50;
    }
    let half = bela_mp::Mpf::half();
    Ok(to_int(&mpf_add(&s, &half, prec, R), None).expect("finite"))
}
