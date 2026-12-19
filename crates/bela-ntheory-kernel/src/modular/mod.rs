//! `sympy.ntheory.modular`: the Chinese remainder theorem (`crt`, `crt1`,
//! `crt2`, `gf_crt`) and `solve_congruence`.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Zero as _};

use crate::primetest::isprime;
use crate::util::gcdext;

mod inverse;
pub use inverse::{invert, matrix_inv_mod};

/// `symmetric_residue(a, m)`.
pub fn symmetric_residue(a: &BigInt, m: &BigInt) -> BigInt {
    if *a <= m.div_floor(&BigInt::from(2)) {
        a.clone()
    } else {
        a - m
    }
}

/// `gf_crt1(M)`: `(prod(M), E, S)`.
pub fn crt1(ms: &[BigInt]) -> (BigInt, Vec<BigInt>, Vec<BigInt>) {
    let p: BigInt = ms.iter().product();
    let mut es = vec![];
    let mut ss = vec![];
    for m in ms {
        let e = &p / m;
        let s = gcdext(&e, m).1.mod_floor(m);
        es.push(e);
        ss.push(s);
    }
    (p, es, ss)
}

/// `gf_crt2(U, M, p, E, S)`.
pub fn crt2(ms: &[BigInt], us: &[BigInt], p: &BigInt, es: &[BigInt], ss: &[BigInt]) -> BigInt {
    let mut v = BigInt::zero();
    for (((u, m), e), s) in us.iter().zip(ms).zip(es).zip(ss) {
        v += e * (u * s).mod_floor(m);
    }
    v.mod_floor(p)
}

/// `gf_crt(U, M)`.
pub fn gf_crt(us: &[BigInt], ms: &[BigInt]) -> BigInt {
    let (p, es, ss) = crt1(ms);
    crt2(ms, us, &p, &es, &ss)
}

/// `crt(m, v)` (with `check=True`): `(x, M)` with `x = v[i] (mod m[i])`,
/// or None without a solution. For coprime moduli `M = prod(m)`, else
/// the lcm from `solve_congruence`.
pub fn crt(m: &[BigInt], v: &[BigInt]) -> Option<(BigInt, BigInt)> {
    if m.iter().any(|x| x.is_zero()) {
        return solve_lcm(m, v);
    }
    let result = gf_crt(v, m);
    let mm: BigInt = m.iter().product();
    if !v
        .iter()
        .zip(m)
        .all(|(vi, mi)| vi.mod_floor(mi) == result.mod_floor(mi))
    {
        let pairs: Vec<(BigInt, BigInt)> = v.iter().cloned().zip(m.iter().cloned()).collect();
        return solve_congruence(&pairs, false);
    }
    // A checked candidate can satisfy every input even if the moduli
    // overlap. The differences of any two solutions are exactly the
    // multiples of their lcm, not necessarily of their product.
    if m.iter().all(|mi| mi > &BigInt::zero()) {
        let period = m.iter().fold(BigInt::one(), |period, mi| period.lcm(mi));
        return Some((result.mod_floor(&period), period));
    }
    Some((result, mm))
}

/// `solve_congruence(*pairs, check=check)` without `symmetric`.
pub fn solve_congruence(pairs: &[(BigInt, BigInt)], check: bool) -> Option<(BigInt, BigInt)> {
    let mut rm: Vec<(BigInt, BigInt)> = pairs.to_vec();
    if check {
        let mut uniq: Vec<(BigInt, BigInt)> = vec![];
        for (r, m) in &rm {
            let r = r.mod_floor(m);
            match uniq.iter().find(|(mm, _)| mm == m) {
                Some((_, rr)) => {
                    if *rr != r {
                        return None;
                    }
                }
                None => uniq.push((m.clone(), r)),
            }
        }
        rm = uniq.into_iter().map(|(m, r)| (r, m)).collect();
        if rm.iter().all(|(_, m)| isprime(m)) {
            let ms: Vec<BigInt> = rm.iter().map(|x| x.1.clone()).collect();
            let rs: Vec<BigInt> = rm.iter().map(|x| x.0.clone()).collect();
            return Some((gf_crt(&rs, &ms), ms.iter().product()));
        }
    }
    let (mut n, mut m) = (BigInt::zero(), BigInt::one());
    for (a2, m2) in &rm {
        let (a1, m1) = (n.clone(), m.clone());
        let (a, b, c) = (m1.clone(), a2 - &a1, m2.clone());
        let g = a.gcd(&b).gcd(&c);
        let (a, mut b, c) = (&a / &g, &b / &g, &c / &g);
        if !a.is_one() {
            let (g, inv_a, _) = gcdext(&a, &c);
            if !g.is_one() {
                return None;
            }
            b *= inv_a;
        }
        n = &a1 + &m1 * &b;
        m = &m1 * &c;
        n = n.mod_floor(&m);
    }
    Some((n, m))
}

/// `(x, lcm(m))` by successive combination, for moduli SymPy's formula
/// can't take (a zero modulus).
fn solve_lcm(m: &[BigInt], v: &[BigInt]) -> Option<(BigInt, BigInt)> {
    let (mut x, mut l) = (BigInt::zero(), BigInt::one());
    for (mi, vi) in m.iter().zip(v) {
        let g = l.extended_gcd(mi);
        let d = g.gcd.clone();
        if d.is_zero() || !(vi - &x).is_multiple_of(&d) {
            return None;
        }
        let lcm = &l / &d * mi;
        let md = mi / &d;
        let t = if md.is_zero() {
            BigInt::zero()
        } else {
            ((vi - &x) / &d * g.x).mod_floor(&md)
        };
        x = &x + &l * t;
        if !lcm.is_zero() {
            x = x.mod_floor(&lcm);
        }
        l = lcm;
    }
    Some((x, l))
}
