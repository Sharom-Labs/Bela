//! The integer helpers of `diophantine.py`: gcd removal, square factors,
//! `sqf_normal`, `reconstruct`, sums of two/three/four squares, `cornacchia`
//! and SymPy's `sqrt_mod` / `sqrt_mod_iter` root order.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};
use bela_ntheory::factorint;
use bela_ntheory::modular::{crt1, crt2};
use bela_ntheory::primetest::jacobi;
use bela_ntheory::residue::sqrt_mod_parts;

use crate::error::{Error, Result};
use bela_ntheory::util::PowMod as _;

pub(crate) type Z = BigInt;

pub(crate) fn z(i: i64) -> Z {
    BigInt::from(i)
}

/// SymPy's `sign` of an integer.
pub(crate) fn sgn(a: &Z) -> Z {
    z(match a.sign() {
        num_bigint::Sign::Minus => -1,
        num_bigint::Sign::NoSign => 0,
        num_bigint::Sign::Plus => 1,
    })
}

/// `igcd(*args)` of integers (`gcd` of the absolute values).
pub(crate) fn igcd(xs: &[Z]) -> Z {
    xs.iter().fold(Z::zero(), |g, x| g.gcd(x))
}

/// `ilcm(*args)`.
pub(crate) fn ilcm(xs: &[Z]) -> Z {
    if xs.iter().any(|x| x.is_zero()) {
        return Z::zero();
    }
    xs.iter().fold(Z::one(), |l, x| l.lcm(x))
}

/// Python's `a // b`.
pub(crate) fn floordiv(a: &Z, b: &Z) -> Result<Z> {
    if b.is_zero() {
        return Err(Error::ZeroDivision(
            "integer division or modulo by zero".into(),
        ));
    }
    Ok(a.div_floor(b))
}

/// Python's `a % b`.
pub(crate) fn pymod(a: &Z, b: &Z) -> Result<Z> {
    if b.is_zero() {
        return Err(Error::ZeroDivision("integer modulo by zero".into()));
    }
    Ok(a.mod_floor(b))
}

/// `divisible(a, b)`: `not a % b`.
pub fn divisible(a: &Z, b: &Z) -> Result<bool> {
    Ok(pymod(a, b)?.is_zero())
}

/// `_remove_gcd(*x)` of integers.
pub fn remove_gcd(xs: &[Z]) -> Result<Vec<Z>> {
    if xs.len() < 2 {
        return Err(Error::Type(
            "_remove_gcd(a,b,c) or _remove_gcd(*container)".into(),
        ));
    }
    let g = igcd(xs);
    if g.is_one() {
        return Ok(xs.to_vec());
    }
    xs.iter().map(|i| floordiv(i, &g)).collect()
}

/// `_rational_pq(a, b)`: `(numer, denom)` of `a/b`, the sign in the
/// numerator and the gcd removed.
pub fn rational_pq(a: &Z, b: &Z) -> Result<(Z, Z)> {
    let r = remove_gcd(&[sgn(b) * a, b.abs()])?;
    Ok((r[0].clone(), r[1].clone()))
}

/// `_nint_or_floor(p, q)`: the integer nearest `p/q`, the floor on a tie.
pub fn nint_or_floor(p: &Z, q: &Z) -> Result<Z> {
    if q.is_zero() {
        return Err(Error::ZeroDivision(
            "integer division or modulo by zero".into(),
        ));
    }
    let (w, r) = p.div_mod_floor(q);
    if r.abs() <= q.abs().div_floor(&z(2)) {
        Ok(w)
    } else {
        Ok(w + 1)
    }
}

/// `factorint(a)` as SymPy gives it (`0` is `{0: 1}`, `1` is `{}`, a
/// negative number has `-1`).
pub(crate) fn factorint_py(a: &Z) -> Vec<(Z, u32)> {
    if a.is_zero() {
        return vec![(Z::zero(), 1)];
    }
    if a.is_one() {
        return vec![];
    }
    factorint(a)
}

/// `square_factor(a)` from a factorization.
pub fn square_factor_of(f: &[(Z, u32)]) -> Z {
    f.iter()
        .map(|(p, e)| num_traits::pow(p.clone(), (e / 2) as usize))
        .product()
}

/// `square_factor(a)`: the largest `b` with `b**2 | a`.
pub fn square_factor(a: &Z) -> Z {
    square_factor_of(&factorint_py(a))
}

/// `reconstruct(A, B, z)`: `z` times the primes of `gcd(A, B)`.
pub fn reconstruct(a: &Z, b: &Z, zz: &Z) -> Result<Z> {
    let mut zz = zz.clone();
    for (p, e) in factorint_py(&igcd(&[a.clone(), b.clone()])) {
        if e != 1 {
            return Err(Error::InvalidArgument(
                "a and b should be square-free".into(),
            ));
        }
        zz *= p;
    }
    Ok(zz)
}

/// `sqf_normal(a, b, c, steps=True)`: the square parts, the square-free
/// parts, and the normal coefficients.
pub fn sqf_normal(a: &Z, b: &Z, c: &Z) -> Result<([Z; 3], [Z; 3], [Z; 3])> {
    let abc = remove_gcd(&[a.clone(), b.clone(), c.clone()])?;
    let sq: Vec<Z> = abc.iter().map(square_factor).collect();
    let sqf: Vec<Z> = abc
        .iter()
        .zip(&sq)
        .map(|(i, j)| floordiv(i, &(j * j)))
        .collect::<Result<_>>()?;
    let (mut aa, mut bb, mut cc) = (sqf[0].clone(), sqf[1].clone(), sqf[2].clone());
    let pc = igcd(&[aa.clone(), bb.clone()]);
    aa = exact(&aa, &pc)?;
    bb = exact(&bb, &pc)?;
    let pa = igcd(&[bb.clone(), cc.clone()]);
    bb = exact(&bb, &pa)?;
    cc = exact(&cc, &pa)?;
    let pb = igcd(&[aa.clone(), cc.clone()]);
    aa = exact(&aa, &pb)?;
    // SymPy's `B /= pb` then `B *= pb` (through a Rational): B is unchanged
    aa *= &pa;
    cc *= &pc;
    Ok((
        [sq[0].clone(), sq[1].clone(), sq[2].clone()],
        [sqf[0].clone(), sqf[1].clone(), sqf[2].clone()],
        [aa, bb, cc],
    ))
}

/// `a / b` for a divisor `b` (SymPy's `Integer / int`).
fn exact(a: &Z, b: &Z) -> Result<Z> {
    if b.is_zero() {
        return Err(Error::ZeroDivision("division by zero".into()));
    }
    Ok(a / b)
}

/// The prime test SymPy's helpers use.
pub(crate) fn isprime(n: &Z) -> bool {
    bela_ntheory::isprime(n)
}

/// `prime_as_sum_of_two_squares(p)`: `(a, b)` with `a**2 + b**2 == p`,
/// `None` when `p % 4 != 1`.
pub fn prime_as_sum_of_two_squares(p: &Z) -> Result<Option<(Z, Z)>> {
    if p.mod_floor(&z(4)) != Z::one() {
        return Ok(None);
    }
    if let Some(pu) = p.to_u64() {
        if !bela_ntheory::isprime_u64(pu) {
            return Err(Error::InvalidArgument("p should be a prime number".into()));
        }
        let (a, b) = two_squares_u64(pu);
        return Ok(Some((Z::from(a), Z::from(b))));
    }
    if !isprime(p) {
        return Err(Error::InvalidArgument("p should be a prime number".into()));
    }
    let mut b = if p.mod_floor(&z(8)) == z(5) {
        z(2)
    } else if p.mod_floor(&z(12)) == z(5) {
        z(3)
    } else if matches!(p.mod_floor(&z(5)).to_i64(), Some(2 | 3)) {
        z(5)
    } else {
        let mut b = z(7);
        while jacobi(&b, p) == 1 {
            b = bela_ntheory::nextprime(&b);
        }
        b
    };
    b = b.pow_mod(&(p >> 2u32), p);
    let mut a = p.clone();
    while &b * &b > *p {
        let r = a.mod_floor(&b);
        a = std::mem::replace(&mut b, r);
    }
    Ok(Some((a.mod_floor(&b), b)))
}

/// `remove(n, 4)` with `v = 1 << multiplicity`.
fn remove4(n: &Z) -> (Z, Z) {
    let (m, v) = bela_ntheory::util::remove(n, &z(4));
    (m, Z::one() << v)
}

/// `pow(b, e, m)` on machine words.
fn powmod_u64(b: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1u128 % m as u128;
    let mut bb = b as u128 % m as u128;
    while e > 0 {
        if e & 1 == 1 {
            r = r * bb % m as u128;
        }
        bb = bb * bb % m as u128;
        e >>= 1;
    }
    r as u64
}

/// `prime_as_sum_of_two_squares(p)` for a word-size prime `p = 1 (mod 4)`.
fn two_squares_u64(p: u64) -> (u64, u64) {
    let mut b = if p % 8 == 5 {
        2
    } else if p % 12 == 5 {
        3
    } else if matches!(p % 5, 2 | 3) {
        5
    } else {
        let pz = Z::from(p);
        let mut b = z(7);
        while jacobi(&b, &pz) == 1 {
            b = bela_ntheory::nextprime(&b);
        }
        b.to_u64().expect("a small prime")
    };
    b = powmod_u64(b, p >> 2, p);
    let mut a = p;
    while (b as u128) * (b as u128) > p as u128 {
        let r = a % b;
        a = std::mem::replace(&mut b, r);
    }
    (a % b, b)
}

/// The body of `sum_of_three_squares` after the powers of 4 and the
/// special cases, for `n < 2**62`.
fn three_squares_u64(n: u64) -> Option<[u64; 3]> {
    let mut s = (n as f64).sqrt() as u64;
    while s * s > n {
        s -= 1;
    }
    while (s + 1) * (s + 1) <= n {
        s += 1;
    }
    if s * s == n {
        return Some([0, 0, s]);
    }
    let sorted3 = |mut t: [u64; 3]| {
        t.sort_unstable();
        t
    };
    if n % 8 == 3 {
        if s % 2 == 0 {
            s -= 1;
        }
        let mut x = s as i64;
        while x >= 0 {
            let xu = x as u64;
            let nn = (n - xu * xu) / 2;
            if bela_ntheory::isprime_u64(nn) {
                let (y, zz) = two_squares_u64(nn);
                return Some(sorted3([xu, y + zz, y.abs_diff(zz)]));
            }
            x -= 2;
        }
        return None;
    }
    if (n % 2 == 1) == (s % 2 == 1) {
        s -= 1;
    }
    let mut x = s as i64;
    while x >= 0 {
        let xu = x as u64;
        let nn = n - xu * xu;
        if bela_ntheory::isprime_u64(nn) {
            let (y, zz) = two_squares_u64(nn);
            return Some(sorted3([xu, y, zz]));
        }
        x -= 2;
    }
    None
}

/// `sum_of_three_squares(n)`: sorted `(a, b, c)` with `a**2 + b**2 + c**2 ==
/// n`, `None` when there is none.
pub fn sum_of_three_squares(n: &Z) -> Result<Option<[Z; 3]>> {
    const SPECIAL: [(i64, [i64; 3]); 18] = [
        (1, [0, 0, 1]),
        (2, [0, 1, 1]),
        (3, [1, 1, 1]),
        (10, [0, 1, 3]),
        (34, [3, 3, 4]),
        (58, [0, 3, 7]),
        (85, [0, 6, 7]),
        (130, [0, 3, 11]),
        (214, [3, 6, 13]),
        (226, [8, 9, 9]),
        (370, [8, 9, 15]),
        (526, [6, 7, 21]),
        (706, [15, 15, 16]),
        (730, [0, 1, 27]),
        (1414, [6, 17, 33]),
        (1906, [13, 21, 36]),
        (2986, [21, 32, 39]),
        (9634, [56, 57, 57]),
    ];
    if n.is_negative() {
        return Err(Error::InvalidArgument(
            "n should be a non-negative integer".into(),
        ));
    }
    if n.is_zero() {
        return Ok(Some([z(0), z(0), z(0)]));
    }
    let (n, v) = remove4(n);
    if n.mod_floor(&z(8)) == z(7) {
        return Ok(None);
    }
    if let Some(small) = n.to_u64().filter(|m| *m < 1 << 62) {
        if let Some((_, t)) = SPECIAL.iter().find(|(k, _)| *k as u64 == small) {
            return Ok(Some(t.map(|i| &v * i)));
        }
        let t = three_squares_u64(small)
            .ok_or_else(|| Error::Unsupported("sum_of_three_squares: no solution".into()))?;
        return Ok(Some(t.map(|i| &v * i)));
    }
    if let Some((_, t)) = SPECIAL.iter().find(|(k, _)| z(*k) == n) {
        return Ok(Some(t.map(|i| &v * i)));
    }
    let (mut s, exact) = bela_ntheory::integer_nthroot(&n, 2);
    if exact {
        return Ok(Some([z(0), z(0), &v * s]));
    }
    let sorted3 = |mut t: [Z; 3]| {
        t.sort();
        t
    };
    if n.mod_floor(&z(8)) == z(3) {
        if s.is_even() {
            s -= 1;
        }
        let mut x = s;
        while !x.is_negative() {
            let nn = (&n - &x * &x).div_floor(&z(2));
            if isprime(&nn) {
                let (y, zz) = prime_as_sum_of_two_squares(&nn)?.expect("N % 4 == 1");
                return Ok(Some(sorted3([
                    &v * &x,
                    &v * (&y + &zz),
                    &v * (&y - &zz).abs(),
                ])));
            }
            x -= 2;
        }
        return Err(Error::Unsupported(
            "sum_of_three_squares: no solution".into(),
        ));
    }
    if !(n.is_odd() ^ s.is_odd()) {
        s -= 1;
    }
    let mut x = s;
    while !x.is_negative() {
        let nn = &n - &x * &x;
        if isprime(&nn) {
            let (y, zz) = prime_as_sum_of_two_squares(&nn)?.expect("N % 4 == 1");
            return Ok(Some(sorted3([&v * &x, &v * y, &v * zz])));
        }
        x -= 2;
    }
    Err(Error::Unsupported(
        "sum_of_three_squares: no solution".into(),
    ))
}

/// `sum_of_four_squares(n)`: sorted `(a, b, c, d)` with the sum of their
/// squares `n`.
pub fn sum_of_four_squares(n: &Z) -> Result<[Z; 4]> {
    if n.is_negative() {
        return Err(Error::InvalidArgument(
            "n should be a non-negative integer".into(),
        ));
    }
    if n.is_zero() {
        return Ok([z(0), z(0), z(0), z(0)]);
    }
    let (mut n, v) = remove4(n);
    let r = n.mod_floor(&z(8));
    let d = if r == z(7) {
        n -= 4;
        z(2)
    } else if r == z(2) || r == z(6) {
        n -= 1;
        z(1)
    } else {
        z(0)
    };
    let [x, y, zz] = sum_of_three_squares(&n)?.expect("a sum of three squares");
    let mut t = [&v * d, &v * x, &v * y, &v * zz];
    t.sort();
    Ok(t)
}

/// What `_can_do_sum_of_squares(n, k)` answers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CanDo {
    No,
    Yes,
    /// `1`: `n` is a prime `4*k + 1` and `k == 2`.
    Prime,
}

/// `_can_do_sum_of_squares(n, k)`.
pub fn can_do_sum_of_squares(n: &Z, k: &Z) -> CanDo {
    let yes = |b: bool| if b { CanDo::Yes } else { CanDo::No };
    if *k < Z::one() || n.is_negative() {
        return CanDo::No;
    }
    if n.is_zero() {
        return CanDo::Yes;
    }
    if k.is_one() {
        return yes(bela_ntheory::primetest::is_square(n));
    }
    if *k == z(2) {
        if n.is_one() || *n == z(2) {
            return CanDo::Yes;
        }
        if isprime(n) {
            return if n.mod_floor(&z(4)) == Z::one() {
                CanDo::Prime
            } else {
                CanDo::No
            };
        }
        return yes(factorint(n)
            .iter()
            .all(|(p, m)| p.mod_floor(&z(4)) != z(3) || m % 2 == 0));
    }
    if *k == z(3) {
        return yes(remove4(n).0.mod_floor(&z(8)) != z(7));
    }
    CanDo::Yes
}

/// `_iproduct2` of two finite lists: SymPy's diagonal enumeration.
fn iproduct2<T: Clone>(a: &[T], b: &[T]) -> Vec<(T, T)> {
    let mut out = vec![];
    let (mut n1, mut n2) = (0usize, 0usize);
    fn take(len: usize, n: &mut usize) {
        if *n < len {
            *n += 1;
        }
    }
    take(a.len(), &mut n1);
    take(b.len(), &mut n2);
    let mut n: i64 = 0;
    while n <= (n1 + n2) as i64 {
        let lo = n - n1 as i64 + 1;
        for m in lo.max(0)..n2 as i64 {
            out.push((a[(n - m) as usize].clone(), b[m as usize].clone()));
        }
        n += 1;
        take(a.len(), &mut n1);
        take(b.len(), &mut n2);
    }
    out
}

/// `iproduct(*lists)` of finite lists.
fn iproduct(lists: &[Vec<Z>]) -> Vec<Vec<Z>> {
    match lists.len() {
        0 => vec![vec![]],
        1 => lists[0].iter().map(|e| vec![e.clone()]).collect(),
        2 => iproduct2(&lists[0], &lists[1])
            .into_iter()
            .map(|(a, b)| vec![a, b])
            .collect(),
        _ => {
            let rest = iproduct(&lists[1..]);
            let idx: Vec<usize> = (0..rest.len()).collect();
            let firsts: Vec<usize> = (0..lists[0].len()).collect();
            iproduct2(&firsts, &idx)
                .into_iter()
                .map(|(i, j)| {
                    let mut v = vec![lists[0][i].clone()];
                    v.extend(rest[j].iter().cloned());
                    v
                })
                .collect()
        }
    }
}

/// `itertools.product(*lists)`.
fn product(lists: &[Vec<Z>]) -> Vec<Vec<Z>> {
    let mut out: Vec<Vec<Z>> = vec![vec![]];
    for l in lists {
        out = out
            .into_iter()
            .flat_map(|c| {
                l.iter().map(move |x| {
                    let mut c = c.clone();
                    c.push(x.clone());
                    c
                })
            })
            .collect();
    }
    out
}

/// `list(sqrt_mod_iter(a, p))`: the roots of `x**2 = a (mod p)` in SymPy's
/// order.
pub fn sqrt_mod_iter(a: &Z, p: &Z) -> Vec<Z> {
    let p = p.abs();
    if p.is_one() {
        return vec![Z::zero()];
    }
    if p.is_zero() {
        return vec![];
    }
    let Some((parts, diag)) = sqrt_mod_parts(a, &p) else {
        return vec![];
    };
    let ms: Vec<Z> = parts.iter().map(|(m, _)| m.clone()).collect();
    let vals: Vec<Vec<Z>> = parts.iter().map(|(_, v)| v.values()).collect();
    if vals.len() == 1 {
        return vals[0].clone();
    }
    let (mm, e, s) = crt1(&ms);
    let combos = if diag {
        iproduct(&vals)
    } else {
        product(&vals)
    };
    combos.iter().map(|u| crt2(&ms, u, &mm, &e, &s)).collect()
}

/// `sqrt_mod(a, p)`: the root below `p/2` met first, or None.
pub fn sqrt_mod(a: &Z, p: &Z) -> Option<Z> {
    let p = p.abs();
    let halfp = p.div_floor(&z(2));
    let mut x = None;
    for r in sqrt_mod_iter(a, &p) {
        if r < halfp {
            return Some(r);
        } else if r > halfp {
            return Some(&p - r);
        }
        x = Some(r);
    }
    x
}

/// `sqrt_mod(a, p, all_roots=True)`.
pub fn sqrt_mod_all(a: &Z, p: &Z) -> Vec<Z> {
    let mut v = sqrt_mod_iter(a, p);
    v.sort();
    v
}

/// `cornacchia(a, b, m)`: the `(x, y)` with `a*x**2 + b*y**2 == m`, in the
/// order they are found.
pub fn cornacchia(a: &Z, b: &Z, m: &Z) -> Result<Vec<(Z, Z)>> {
    let mut sols: Vec<(Z, Z)> = vec![];
    let push = |s: (Z, Z), sols: &mut Vec<(Z, Z)>| {
        if !sols.contains(&s) {
            sols.push(s);
        }
    };
    if a + b > *m {
        if a.is_one() {
            let (s, exact) = iroot_checked(&floordiv(m, a)?, 2)?;
            if exact {
                push((s, Z::zero()), &mut sols);
            }
            if a == b {
                return Ok(sols);
            }
        }
        if pymod(m, b)?.is_zero() {
            let (s, exact) = iroot_checked(&floordiv(m, b)?, 2)?;
            if exact {
                push((Z::zero(), s), &mut sols);
            }
        }
        return Ok(sols);
    }
    let inv = bela_ntheory::util::invert(a, m)
        .ok_or_else(|| Error::ZeroDivision("invert() no inverse exists".into()))?;
    let half = m.div_floor(&z(2));
    for t in sqrt_mod_iter(&(-b * inv), m) {
        if t < half {
            continue;
        }
        let (mut u, mut r) = (m.clone(), t);
        let mut m1;
        loop {
            m1 = m - a * &r * &r;
            if m1.is_positive() {
                break;
            }
            let nr = pymod(&u, &r)?;
            u = std::mem::replace(&mut r, nr);
        }
        let (m1, rr) = m1.div_mod_floor(b);
        if !rr.is_zero() {
            continue;
        }
        let (mut s, exact) = iroot_checked(&m1, 2)?;
        if exact {
            if a == b && r < s {
                std::mem::swap(&mut r, &mut s);
            }
            push((r, s), &mut sols);
        }
    }
    Ok(sols)
}

/// `iroot(y, n)`, a `ValueError` for negative `y`.
pub(crate) fn iroot_checked(y: &Z, n: u32) -> Result<(Z, bool)> {
    if y.is_negative() {
        return Err(Error::InvalidArgument("y must be nonnegative".into()));
    }
    Ok(bela_ntheory::integer_nthroot(y, n))
}

/// `integer_nthroot(y, n)` returning `None` for a negative `y` (the
/// `ValueError` SymPy's callers catch).
pub(crate) fn iroot_opt(y: &Z, n: u32) -> Option<(Z, bool)> {
    if y.is_negative() {
        None
    } else {
        Some(bela_ntheory::integer_nthroot(y, n))
    }
}

/// Python's `a / b` (true division) as a float.
pub(crate) fn true_div(a: &Z, b: &Z) -> Result<f64> {
    use num_traits::ToPrimitive;
    if b.is_zero() {
        return Err(Error::ZeroDivision("division by zero".into()));
    }
    Ok(num_rational::BigRational::new(a.clone(), b.clone())
        .to_f64()
        .unwrap_or(f64::NAN))
}

/// `int(x)` of a float.
pub(crate) fn float_to_int(x: f64) -> Result<Z> {
    use num_traits::FromPrimitive;
    Z::from_f64(x.trunc()).ok_or_else(|| Error::InvalidArgument("cannot convert float".into()))
}
