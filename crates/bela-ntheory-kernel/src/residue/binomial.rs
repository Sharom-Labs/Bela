//! `binomial_mod(n, m, k)`: binomial coefficients modulo `k`, by Granville's
//! generalization of Lucas' theorem to prime powers.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::NResult;
use crate::factor::factorint;
use crate::modular::crt;
use crate::util::PowMod as _;
use crate::util::{big, invert};

struct PrimePower {
    p: BigInt,
    q: u64,
    modulo: BigInt,
    facts: Vec<BigInt>,
}

impl PrimePower {
    fn factorial(&mut self, v: usize) -> BigInt {
        while self.facts.len() <= v {
            let k = self.facts.len();
            let next = (BigInt::from(k) * self.facts.last().expect("nonempty")) % &self.modulo;
            self.facts.push(next);
        }
        self.facts[v].clone()
    }

    fn bj(&self, u: &BigInt, j: u64, r: u64) -> BigInt {
        let mut prod = u.clone();
        for i in 1..=r {
            if i != j {
                prod *= u * u - BigInt::from(i * i);
            }
        }
        for i in 1..=r {
            if i != j {
                prod = prod.div_floor(&(BigInt::from(j * j) - BigInt::from(i * i)));
            }
        }
        prod.div_floor(&BigInt::from(j))
    }

    fn up_factorial(&self, u: &BigInt) -> BigInt {
        let p = &self.p;
        let q = self.q;
        let mut r = q / 2;
        let (modulo, div);
        let two_r1 = BigInt::from(2 * r + 1);
        if (r == 1 && *p == big(2)) || two_r1 == *p || two_r1 == p * p {
            if q % 2 == 1 {
                r += 1;
            }
            modulo = num_traits::pow(p.clone(), (2 * r) as usize);
            div = num_traits::pow(p.clone(), (2 * r - q) as usize);
        } else {
            modulo = num_traits::pow(p.clone(), (2 * r + 1) as usize);
            div = num_traits::pow(p.clone(), (2 * r + 1 - q) as usize);
        }
        let (mut fac, mut prod) = (BigInt::one(), BigInt::one());
        for j in 1..=r {
            let lo: BigInt = BigInt::from(j - 1) * p + 1;
            let hi: BigInt = BigInt::from(j) * p;
            let mut mul = lo;
            while mul < hi {
                fac = (fac * &mul) % &modulo;
                mul += 1;
            }
            let bj = self.bj(u, j, r);
            prod = (prod * crate::util::pow_mod(&fac, &bj, &modulo).unwrap_or_default()) % &modulo;
        }
        if *p == big(2) {
            let mut sm: BigInt = u / 2;
            for j in 1..=r {
                sm += BigInt::from(j / 2) * self.bj(u, j, r);
            }
            if sm.is_odd() {
                prod = -prod;
            }
        }
        prod = prod.mod_floor(&(&modulo / &div));
        prod.mod_floor(&modulo)
    }

    fn up_plus_v_binom(&mut self, u: &BigInt, v: usize) -> BigInt {
        let modulo = self.modulo.clone();
        let p = self.p.clone();
        let q = self.q;
        let mut prod = BigInt::one();
        let div = invert(&self.factorial(v), &modulo).unwrap_or_default();
        for j in 1..q {
            let mut b = div.clone();
            let base: BigInt = BigInt::from(j) * &p;
            for v_ in 1..=v {
                b = (b * (&base + v_)) % &modulo;
            }
            let mut aj = u.clone();
            for i in 1..q {
                if i != j {
                    aj *= u - BigInt::from(i);
                }
            }
            for i in 1..q {
                if i != j {
                    aj = aj.div_floor(&(BigInt::from(j as i64 - i as i64)));
                }
            }
            aj = aj.div_floor(&BigInt::from(j));
            prod = (prod * crate::util::pow_mod(&b, &aj, &modulo).unwrap_or_default()) % &modulo;
        }
        prod
    }

    fn factorial_p(&mut self, n: &BigInt) -> BigInt {
        let (u, v) = n.div_rem(&self.p);
        let v = v.to_usize().expect("small digit");
        // For n < p there are no multiples of p to remove: the
        // p-free factorial is just n!. Both interpolation factors are 1
        // at u=0; do not build q*p products only to raise them to zero.
        if u.is_zero() {
            return self.factorial(v);
        }
        // Interpolation already forms at least floor(q/2) full blocks of
        // p-1 consecutive units. When the requested prefix lies within that
        // span, multiply just those units directly, including the last
        // partial block. This avoids the interpolation exponents and powers.
        if let Some(blocks) = u.to_u64().filter(|&blocks| blocks <= self.q / 2) {
            let mut product = BigInt::one();
            let mut base = BigInt::zero();
            for _ in 0..blocks {
                let end = &base + &self.p;
                let mut k = &base + 1u64;
                while k < end {
                    product = (product * &k) % &self.modulo;
                    k += 1u64;
                }
                base = end;
            }
            for k in 1..=v {
                product = (product * (&base + k)) % &self.modulo;
            }
            return product;
        }
        let a = self.up_factorial(&u);
        let b = self.up_plus_v_binom(&u, v);
        (self.factorial(v) * a * b) % &self.modulo
    }
}

/// `_binomial_mod_prime_power(n, m, p, q)`: `binomial(n, m) % p**q`.
pub fn binomial_mod_prime_power(n: &BigInt, m: &BigInt, p: &BigInt, q: u64) -> BigInt {
    let modulo = num_traits::pow(p.clone(), q as usize);
    let mut pp = PrimePower {
        p: p.clone(),
        q,
        modulo: modulo.clone(),
        facts: vec![BigInt::one()],
    };
    let mut prod = BigInt::one();
    let (mut nj, mut mj, mut rj) = (n.clone(), m.clone(), n - m);
    let (mut e0, mut carry, mut eq_1) = (0u64, BigInt::zero(), 0u64);
    let mut j = 0u64;
    while !nj.is_zero() {
        let numerator = pp.factorial_p(&nj.mod_floor(&modulo));
        let denominator = (pp.factorial_p(&mj.mod_floor(&modulo))
            * pp.factorial_p(&rj.mod_floor(&modulo)))
            % &modulo;
        nj = nj.div_floor(p);
        let (mq, mr) = mj.div_mod_floor(p);
        let (rq, rr) = rj.div_mod_floor(p);
        mj = mq;
        rj = rq;
        carry = (mr + rr + &carry).div_floor(p);
        let c = carry.to_u64().unwrap_or(0);
        e0 += c;
        if j + 1 >= q {
            eq_1 += c;
        }
        prod = (prod * numerator * invert(&denominator, &modulo).unwrap_or_default()) % &modulo;
        j += 1;
    }
    let sign: BigInt = if *p == big(2) && q >= 3 {
        BigInt::one()
    } else {
        BigInt::from(-1)
    };
    let mul = crate::util::pow_mod(&sign, &BigInt::from(eq_1), &modulo).unwrap_or_default();
    (p.pow_mod(&BigInt::from(e0), &modulo) * mul * prod).mod_floor(&modulo)
}

/// `binomial_mod(n, m, k)`.
pub fn binomial_mod(n: &BigInt, m: &BigInt, k: &BigInt) -> NResult<BigInt> {
    if *k < BigInt::one() {
        return Err("k is required to be positive".into());
    }
    if n.is_negative() || m.is_negative() || m > n {
        return Ok(BigInt::zero());
    }
    let fs = factorint(k);
    let residues: Vec<BigInt> = fs
        .iter()
        .map(|(p, e)| binomial_mod_prime_power(n, m, p, *e as u64))
        .collect();
    let ms: Vec<BigInt> = fs
        .iter()
        .map(|(p, e)| num_traits::pow(p.clone(), *e as usize))
        .collect();
    Ok(crt(&ms, &residues).map(|r| r.0).unwrap_or_default())
}

#[cfg(test)]
#[path = "binomial/tests.rs"]
mod tests;
