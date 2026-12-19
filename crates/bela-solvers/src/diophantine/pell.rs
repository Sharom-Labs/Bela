//! The generalized Pell equation `x**2 - D*y**2 = N`: `diop_DN`,
//! `_special_diop_DN`, `PQa`, `length`, `diop_bf_DN` and `equivalent`.
#[allow(unused_imports)]
use crate::prelude::*;

use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, Zero as _};
use bela_ntheory::factor::divisors_unsorted;
use bela_ntheory::modular::symmetric_residue;

use super::numbers::{
    Z, cornacchia, divisible, float_to_int, floordiv, iroot_opt, sgn, sqrt_mod_all, square_factor,
    true_div, z,
};
use crate::error::{Error, Result};

/// A solution of `x**2 - D*y**2 = N`, possibly in the parameter `t`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DnSol {
    Pair(Z, Z),
    /// `(c*t, t)`.
    LinT(Z),
    /// `(c, t)`.
    ConstT(Z),
}

/// `divisors(n, generator=True)` (of `abs(n)`).
fn divisors_gen(n: &Z) -> Vec<Z> {
    divisors_unsorted(&n.abs(), false)
}

/// The `PQa(P_0, Q_0, D)` generator: `(P_i, Q_i, a_i, A_i, B_i, G_i)`.
pub struct Pqa {
    d: Z,
    sqd: Z,
    a1: Z,
    a2: Z,
    b1: Z,
    b2: Z,
    g1: Z,
    g2: Z,
    p: Z,
    q: Z,
    started: bool,
}

impl Pqa {
    pub fn new(p0: &Z, q0: &Z, d: &Z) -> Pqa {
        Pqa {
            d: d.clone(),
            sqd: d.sqrt(),
            a2: Z::zero(),
            b1: Z::zero(),
            a1: Z::one(),
            b2: Z::one(),
            g1: q0.clone(),
            g2: -p0,
            p: p0.clone(),
            q: q0.clone(),
            started: false,
        }
    }
}

impl Iterator for Pqa {
    type Item = (Z, Z, Z, Z, Z, Z);

    fn next(&mut self) -> Option<Self::Item> {
        if self.started {
            // P_i = a_i*Q_i - P_i; Q_i = (D - P_i**2) // Q_i
            let a = (&self.p + &self.sqd).div_floor(&self.q);
            self.p = &a * &self.q - &self.p;
            self.q = (&self.d - &self.p * &self.p).div_floor(&self.q);
        }
        self.started = true;
        let a = (&self.p + &self.sqd).div_floor(&self.q);
        let na1 = &a * &self.a1 + &self.a2;
        self.a2 = std::mem::replace(&mut self.a1, na1);
        let nb1 = &a * &self.b1 + &self.b2;
        self.b2 = std::mem::replace(&mut self.b1, nb1);
        let ng1 = &a * &self.g1 + &self.g2;
        self.g2 = std::mem::replace(&mut self.g1, ng1);
        Some((
            self.p.clone(),
            self.q.clone(),
            a,
            self.a1.clone(),
            self.b1.clone(),
            self.g1.clone(),
        ))
    }
}

/// `length(P, Q, D)`: the length of the continued fraction of
/// `(P + sqrt(D))/Q`, its period included.
pub fn length(p: &Z, q: &Z, d: &Z) -> Result<usize> {
    let (terms, period) =
        bela_ntheory::continued_fraction::continued_fraction_periodic(p, q, d, &Z::one())
            .map_err(Error::InvalidArgument)?;
    Ok(terms.len() + period.len())
}

/// `diop_DN(D, N)`.
pub fn diop_dn(d: &Z, n: &Z) -> Result<Vec<DnSol>> {
    use DnSol::*;
    if d.is_negative() {
        if n.is_zero() {
            return Ok(vec![Pair(z(0), z(0))]);
        }
        if n.is_negative() {
            return Ok(vec![]);
        }
        let mut sol = vec![];
        for dd in divisors_gen(&square_factor(n)) {
            let found = cornacchia(&z(1), &-d, &floordiv(n, &(&dd * &dd))?)?;
            for (x, y) in super::pyset::py_set_order(&found) {
                sol.push(Pair(&dd * &x, &dd * &y));
                if *d == z(-1) {
                    sol.push(Pair(&dd * &y, &dd * &x));
                }
            }
        }
        return Ok(sol);
    }
    if d.is_zero() {
        if n.is_negative() {
            return Ok(vec![]);
        }
        if n.is_zero() {
            return Ok(vec![ConstT(z(0))]);
        }
        let (sn, exact) = bela_ntheory::integer_nthroot(n, 2);
        return Ok(if exact { vec![ConstT(sn)] } else { vec![] });
    }
    let (sd, exact) = bela_ntheory::integer_nthroot(d, 2);
    if exact {
        if n.is_zero() {
            return Ok(vec![LinT(sd)]);
        }
        let mut sol = vec![];
        // range(floor(sign(N)*(N - 1)/(2*sD)) + 1): a SymPy Rational
        let top: Z = (sgn(n) * (n - Z::one())).div_floor(&(&sd * 2));
        let mut y = Z::zero();
        while y <= top {
            if let Some((sq, true)) = iroot_opt(&(d * &y * &y + n), 2) {
                sol.push(Pair(sq, y.clone()));
            }
            y += 1;
        }
        return Ok(sol);
    }
    let n2 = n * n;
    if Z::one() < n2 && n2 < *d {
        return Ok(special_diop_dn(d, n)
            .into_iter()
            .map(|(a, b)| Pair(a, b))
            .collect());
    }
    if n.is_zero() {
        return Ok(vec![Pair(z(0), z(0))]);
    }
    let mut sol = vec![];
    if n.abs().is_one() {
        let mut pqa = Pqa::new(&z(0), &z(1), d);
        let first = pqa.next().expect("infinite");
        let (mut prev_b, mut prev_g) = (first.4, first.5);
        let mut j = 0usize;
        let mut last = (Z::zero(), Z::zero());
        for (i, (_, _, a, _, b, g)) in (&mut pqa).enumerate() {
            j = i;
            if a == &sd * 2 {
                last = (b, g);
                break;
            }
            prev_b = b;
            prev_g = g;
        }
        if j % 2 == 1 {
            if n.is_one() {
                sol.push(Pair(prev_g, prev_b));
            }
            return Ok(sol);
        }
        if *n == z(-1) {
            return Ok(vec![Pair(prev_g, prev_b)]);
        }
        for _ in 0..j {
            let t = pqa.next().expect("infinite");
            last = (t.4, t.5);
        }
        return Ok(vec![Pair(last.1, last.0)]);
    }
    for f in divisors_gen(&square_factor(n)) {
        let m = n.div_floor(&(&f * &f));
        let am = m.abs();
        for sqm in sqrt_mod_all(d, &am) {
            let zz = symmetric_residue(&sqm, &am);
            let mut pqa = Pqa::new(&zz, &am, d);
            let first = pqa.next().expect("infinite");
            let (mut prev_b, mut prev_g) = (first.4, first.5);
            let len = length(&zz, &am, d)?;
            for _ in 0..len.saturating_sub(1) {
                let (_, q, _, _, b, g) = pqa.next().expect("infinite");
                if q.abs().is_one() {
                    if &prev_g * &prev_g - d * &prev_b * &prev_b == m {
                        sol.push(Pair(&f * &prev_g, &f * &prev_b));
                    } else {
                        let a = diop_dn(d, &z(-1))?;
                        if let Some(Pair(a0, a1)) = a.first() {
                            sol.push(Pair(
                                &f * (&prev_g * a0 + &prev_b * d * a1),
                                &f * (&prev_g * a1 + &prev_b * a0),
                            ));
                        }
                    }
                    break;
                }
                prev_b = b;
                prev_g = g;
            }
        }
    }
    Ok(sol)
}

/// `_special_diop_DN(D, N)` for `1 < N**2 < D`, `D` not a square.
fn special_diop_dn(d: &Z, n: &Z) -> Vec<(Z, Z)> {
    let sqrt_d = d.sqrt();
    let fmap: Vec<(Z, Z)> = divisors_gen(&square_factor(&n.abs()))
        .into_iter()
        .map(|f| (n.div_floor(&(&f * &f)), f))
        .collect();
    let (mut p, mut q) = (Z::zero(), Z::one());
    let (mut g0, mut g1) = (Z::zero(), Z::one());
    let (mut b0, mut b1) = (Z::one(), Z::zero());
    let mut solutions = vec![];
    loop {
        for _ in 0..2 {
            let a = (&p + &sqrt_d).div_floor(&q);
            p = &a * &q - &p;
            q = (d - &p * &p).div_floor(&q);
            let ng = &a * &g1 + &g0;
            g0 = std::mem::replace(&mut g1, ng);
            let nb = &a * &b1 + &b0;
            b0 = std::mem::replace(&mut b1, nb);
            let s = &g1 * &g1 - d * &b1 * &b1;
            if let Some((_, f)) = fmap.iter().rev().find(|(k, _)| *k == s) {
                solutions.push((f * &g1, f * &b1));
            }
        }
        if q.is_one() {
            break;
        }
    }
    solutions
}

/// `equivalent(u, v, r, s, D, N)`.
pub fn equivalent(u: &Z, v: &Z, r: &Z, s: &Z, d: &Z, n: &Z) -> Result<bool> {
    Ok(divisible(&(u * r - d * v * s), n)? && divisible(&(u * s - v * r), n)?)
}

/// `diop_bf_DN(D, N)`.
pub fn diop_bf_dn(d: &Z, n: &Z) -> Result<Vec<DnSol>> {
    use DnSol::*;
    let a = diop_dn(d, &z(1))?;
    let u = match a.first() {
        Some(Pair(u, _)) | Some(ConstT(u)) => u.clone(),
        Some(LinT(_)) => {
            return Err(Error::Type("unsupported operand type(s) for -".into()));
        }
        None => return Err(Error::Index("list index out of range".into())),
    };
    if n.is_zero() {
        if d.is_negative() {
            return Ok(vec![Pair(z(0), z(0))]);
        }
        if d.is_zero() {
            return Ok(vec![ConstT(z(0))]);
        }
        let (sd, exact) = bela_ntheory::integer_nthroot(d, 2);
        if exact {
            return Ok(vec![LinT(sd.clone()), LinT(-sd)]);
        }
        return Ok(vec![Pair(z(0), z(0))]);
    }
    if n.abs().is_one() {
        return diop_dn(d, n);
    }
    let sqrt_floor = |v: &Z| -> Result<(Z, bool)> {
        iroot_opt(v, 2).ok_or_else(|| Error::InvalidArgument("y must be nonnegative".into()))
    };
    let (l1, l2) = if *n > Z::one() {
        let v = float_to_int(true_div(&(n * (&u - 1)), &(d * 2))?)?;
        (Z::zero(), sqrt_floor(&v)?.0 + 1)
    } else {
        let v = -float_to_int(true_div(n, d)?)?;
        let (mut l1, exact) = sqrt_floor(&v)?;
        if !exact {
            l1 += 1;
        }
        let w = -float_to_int(true_div(&(n * (&u + 1)), &(d * 2))?)?;
        (l1, sqrt_floor(&w)?.0 + 1)
    };
    let mut sol = vec![];
    let mut y = l1;
    while y < l2 {
        if let Some((x, true)) = iroot_opt(&(n + d * &y * &y), 2) {
            sol.push(Pair(x.clone(), y.clone()));
            if !equivalent(&x, &y, &-&x, &y, d, n)? {
                sol.push(Pair(-x, y.clone()));
            }
        }
        y += 1;
    }
    Ok(sol)
}
