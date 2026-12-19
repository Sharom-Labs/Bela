//! Polynomial congruences, from `sympy/polys/galoistools.py`:
//! `linear_congruence`, `csolve_prime` (roots modulo a prime power, lifted
//! by Hensel's lemma) and `gf_csolve` (modulo any integer, by the CRT).

use std::collections::BTreeSet;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{ToPrimitive, Zero};

use crate::domain::PResult;
use crate::galoistools::{self as gf, Gf};

/// `linear_congruence(a, b, m)`: the solutions of `a*x = b (mod m)`.
pub fn linear_congruence(a: &BigInt, b: &BigInt, m: &BigInt) -> Vec<BigInt> {
    if a.mod_floor(m).is_zero() {
        if b.mod_floor(m).is_zero() {
            return num_iter(m);
        }
        return vec![];
    }
    let (r, _, g) = crate::domain::int_gcdex(a, m);
    if !b.mod_floor(&g).is_zero() {
        return vec![];
    }
    let mut out = vec![];
    let mut t = BigInt::zero();
    while t < g {
        out.push((&r * b / &g + &t * m / &g).mod_floor(m));
        t += 1;
    }
    out
}

fn num_iter(m: &BigInt) -> Vec<BigInt> {
    let mut out = vec![];
    let mut i = BigInt::zero();
    while &i < m {
        out.push(i.clone());
        i += 1;
    }
    out
}

/// The roots of `x**2 = a` modulo the prime `p`.
fn sqrt_roots(a: &BigInt, p: u64) -> Vec<u64> {
    let p_big = BigInt::from(p);
    let a = a.mod_floor(&p_big);
    if a.is_zero() {
        return vec![0];
    }
    bela_ntheory::residue::sqrt_mod_prime_power(&a, &p_big, 1)
        .unwrap_or_default()
        .iter()
        .filter_map(|r| r.to_u64())
        .collect()
}

/// `_csolve_prime_las_vegas(f, p)`: the roots of `f` modulo the prime
/// `p`, splitting by random gcds.
pub fn csolve_prime_las_vegas(f: &[u64], p: u64) -> PResult<Vec<u64>> {
    let mut roots = BTreeSet::new();
    let g = gf::gf_pow_mod(&[1, 0], p - 1, f, p)?;
    let g = gf::gf_sub_ground(&g, 1, p);
    let mut factors: Vec<Gf> = vec![gf::gf_gcd(f, &g, p)?];
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut randint = |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    while let Some(f) = factors.pop() {
        match f.len() {
            0 | 1 => {}
            2 => {
                let inv = gf::invert(f[0], p)?;
                let r = (p - (inv as u128 * f[1] as u128 % p as u128) as u64) % p;
                roots.insert(r);
            }
            3 => {
                let inv = gf::invert(f[0], p)? as u128;
                let p2 = p as u128;
                let b = f[1] as u128 * inv % p2;
                let b = (b + p2 * (b % 2)) / 2;
                let c = f[2] as u128 * inv % p2;
                let disc = BigInt::from(b * b) - BigInt::from(c);
                for r in sqrt_roots(&disc, p) {
                    roots.insert(((r as u128 + p2 - b % p2) % p2) as u64);
                }
            }
            _ => loop {
                let a = randint(p);
                let g = gf::gf_pow_mod(&[1, a], (p - 1) / 2, &f, p)?;
                let g = gf::gf_sub_ground(&g, 1, p);
                let g = gf::gf_gcd(&f, &g, p)?;
                if 1 < g.len() && g.len() < f.len() {
                    factors.push(gf::gf_div(&f, &g, p)?.0);
                    factors.push(g);
                    break;
                }
            },
        }
    }
    Ok(roots.into_iter().collect())
}

/// `csolve_prime(f, p, e)`: the roots of `f` modulo `p**e`.
pub fn csolve_prime(f: &[BigInt], p: u64, e: u32) -> PResult<Vec<BigInt>> {
    let pb = BigInt::from(p);
    let mut g: Vec<BigInt> = f.to_vec();
    // x**p = x (mod p): fold the high powers down.
    let n = g.len();
    if n > p as usize {
        for i in 0..n - p as usize {
            let v = g[i].clone();
            g[i + p as usize - 1] += v;
            g[i] = BigInt::zero();
        }
    }
    let mut g: Gf = g
        .iter()
        .map(|c| c.mod_floor(&pb).to_u64().unwrap())
        .collect();
    g = gf::gf_strip(g);
    let k = g.iter().rev().take_while(|&&c| c == 0).count();
    let mut root_zero = vec![];
    if k > 0 {
        g.truncate(g.len() - k);
        root_zero.push(0);
    }
    let x1: Vec<u64> = if g.is_empty() {
        (0..p).collect()
    } else if (g.len() as u64).saturating_mul(g.len() as u64) < p {
        let mut v = root_zero;
        v.extend(csolve_prime_las_vegas(&g, p)?);
        v
    } else {
        let mut v = root_zero;
        v.extend((0..p).filter(|&i| gf::gf_eval(&g, i, p) == 0));
        v
    };
    let x1: Vec<BigInt> = x1.into_iter().map(BigInt::from).collect();
    if e == 1 {
        return Ok(x1);
    }
    let fd: Vec<BigInt> = {
        let n = f.len();
        f.iter()
            .take(n.saturating_sub(1))
            .enumerate()
            .map(|(i, c)| c * BigInt::from(n - 1 - i))
            .collect()
    };
    let mut out = vec![];
    let mut stack: Vec<(BigInt, u32)> = x1.into_iter().map(|x| (x, 1)).collect();
    while let Some((x, s)) = stack.pop() {
        if s == e {
            out.push(x);
            continue;
        }
        let ps = num_traits::pow(pb.clone(), s as usize);
        let alpha = gf::gf_value(&fd, &x);
        let beta = -(gf::gf_value(f, &x).div_floor(&ps));
        for v in linear_congruence(&alpha, &beta, &pb) {
            stack.push((&x + v * &ps, s + 1));
        }
    }
    out.sort();
    Ok(out)
}

/// `gf_csolve(f, n)`: the roots of `f` modulo `n`.
pub fn gf_csolve(f: &[BigInt], n: u64) -> PResult<Vec<BigInt>> {
    let factors = crate::primes::factorint(n);
    let mut pools = vec![];
    let mut moduli = vec![];
    for (p, e) in factors {
        pools.push(csolve_prime(f, p, e)?);
        moduli.push(num_traits::pow(BigInt::from(p), e as usize));
    }
    let mut perms: Vec<Vec<BigInt>> = vec![vec![]];
    for pool in &pools {
        perms = perms
            .iter()
            .flat_map(|x| {
                pool.iter().map(move |y| {
                    let mut v = x.clone();
                    v.push(y.clone());
                    v
                })
            })
            .collect();
    }
    let mut out: Vec<BigInt> = perms.iter().map(|u| gf::gf_crt(u, &moduli)).collect();
    out.sort();
    Ok(out)
}
