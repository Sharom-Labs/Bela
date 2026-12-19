//! `cos._eval_rewrite_as_sqrt`: `cos(p*pi/q)` in square roots.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::Integer;

use super::Target;

/// `fermat_coords(n)`: the distinct Fermat primes whose product is `n`,
/// or None.
fn fermat_coords(mut n: i64) -> Option<Vec<i64>> {
    let mut primes = Vec::new();
    for p in [3, 5, 17, 257, 65537] {
        if n % p == 0 {
            n /= p;
            primes.push(p);
            if n == 1 {
                return Some(primes);
            }
        }
    }
    None
}

/// `igcdex(a, b)` for nonnegative `a` and `b`, not both zero.
fn igcdex(a: i128, b: i128) -> (i128, i128, i128) {
    if a == 0 {
        return (0, b.signum(), b.abs());
    }
    if b == 0 {
        return (a.signum(), 0, a.abs());
    }
    let (mut a, xs) = if a < 0 { (-a, -1) } else { (a, 1) };
    let (mut b, ys) = if b < 0 { (-b, -1) } else { (b, 1) };
    let (mut x, mut y, mut r, mut s) = (1i128, 0i128, 0i128, 1i128);
    while b != 0 {
        let (c, q) = (a.rem_euclid(b), a.div_euclid(b));
        (a, b, r, s, x, y) = (b, c, x - q * r, y - q * s, r, s);
    }
    (x * xs, y * ys, a)
}

/// `migcdex(*x)`: the coefficients of the extended gcd.
fn migcdex(x: &[i128]) -> (Vec<i128>, i128) {
    match x.len() {
        0 => (vec![], 0),
        1 => (vec![1], x[0]),
        2 => {
            let (u, v, h) = igcdex(x[0], x[1]);
            (vec![u, v], h)
        }
        _ => {
            let (y, g) = migcdex(&x[1..]);
            let (u, v, h) = igcdex(x[0], g);
            let mut out = vec![u];
            out.extend(y.into_iter().map(|i| v * i));
            (out, h)
        }
    }
}

/// `ipartfrac(*denoms)`: the numerators `p_i` with
/// `1/prod(q) == sum(p_i/q_i)`.
fn ipartfrac(denoms: &[i64]) -> Vec<i64> {
    if denoms.is_empty() {
        return vec![];
    }
    let denom: i128 = denoms.iter().map(|d| *d as i128).product();
    let a: Vec<i128> = denoms.iter().map(|d| denom / *d as i128).collect();
    migcdex(&a).0.into_iter().map(|h| h as i64).collect()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RewriteRecipesCosSqrtContextInternal {
    /// `cos._eval_rewrite_as_sqrt` (also its `_eval_rewrite_as_pow`).
    fn cos_as_sqrt(&self, arg: &Expr) -> Result<Option<Expr>>;
    /// `cos_table()[q]()`: `cos(pi/q)` in square roots.
    fn cos_table(&self, q: i64) -> Option<Expr>;
}

impl RewriteRecipesCosSqrtContextInternal for crate::Context {
    fn cos_as_sqrt(&self, arg: &Expr) -> Result<Option<Expr>> {
        use crate::number::Number;
        let Some(pc) = self.pi_coeff_pub(arg) else {
            return Ok(None);
        };
        let Some(Number::Rational(_)) = pc.as_number() else {
            // an Integer, or not a Rational
            return Ok(None);
        };
        let (p, q) = pc
            .as_number()
            .and_then(Number::as_fraction)
            .expect("rational");
        let (Some(pi), Some(qi)) = (p.to_i64(), q.to_i64()) else {
            return Ok(None);
        };
        let pi_e = self.special(Special::Pi);
        if let Some(c) = self.cos_table(qi) {
            let rv = self.chebyshev_func(pi, &c, false);
            return Ok(Some(if qi < 257 { self.expand(&rv)? } else { rv }));
        }
        if qi % 2 == 0 {
            // recursively remove factors of 2
            let pico2 = self.rw_mul(&pc, &self.int(2));
            let nval = self.rewrite_(
                &self.rw_func(Func::Cos, &self.rw_mul(&pico2, &pi_e)),
                Target::Sqrt,
            )?;
            let x = self.div_(&self.rw_add(&pico2, &self.one()), &self.int(2));
            // int(x) truncates toward zero
            let (xp, xq) = x
                .as_number()
                .and_then(Number::as_fraction)
                .expect("rational");
            let (xp, xq) = (xp.to_i64().unwrap_or(0), xq.to_i64().unwrap_or(1));
            let sign_cos = if (xp / xq).rem_euclid(2) == 1 { -1 } else { 1 };
            let r = self.rw_sqrt(&self.div_(&self.rw_add(&self.one(), &nval), &self.int(2)));
            return Ok(Some(if sign_cos == 1 {
                r
            } else {
                self.rw_mul(&self.int(-1), &r)
            }));
        }
        let fc = fermat_coords(qi);
        let denoms: Vec<i64> = match &fc {
            Some(f) => f.clone(),
            None => bela_ntheory::factorint_u64(qi as u64)
                .into_iter()
                .map(|(b, e)| (b as i64).pow(e))
                .collect(),
        };
        let apart = ipartfrac(&denoms);
        let zs: Vec<Expr> = (0..denoms.len())
            .map(|k| self.symbol(&format!("z{k}")))
            .collect();
        let mut sum = self.zero();
        for z in &zs {
            sum = self.rw_add(&sum, z);
        }
        let mut pcls =
            self.expand_trig_func(Func::Cos, &sum, &crate::build::expand::Hints::default());
        if !matches!(sum.node(), Node::Add(_)) {
            pcls = self.rw_func(Func::Cos, &sum);
        }
        for ((z, n), d) in zs.iter().zip(&apart).zip(&denoms) {
            let c = self.rw_mul(
                &self.int(pi),
                &self.rat(Integer::from(*n), Integer::from(*d)),
            );
            pcls = self.subs(&pcls, z, &self.rw_mul(&c, &pi_e))?;
        }
        match fc {
            Some(f) if f.len() > 1 => self.rewrite_(&pcls, Target::Sqrt).map(Some),
            _ => Ok(Some(pcls)),
        }
    }
    fn cos_table(&self, q: i64) -> Option<Expr> {
        let sqrt = |a: &Expr| self.rw_sqrt(a);
        let int = |n: i64| self.int(n);
        let add = |a: &Expr, b: &Expr| self.rw_add(a, b);
        let sub = |a: &Expr, b: &Expr| self.sub_(a, b);
        let mul = |a: &Expr, b: &Expr| self.rw_mul(a, b);
        let div = |a: &Expr, b: &Expr| self.div_(a, b);
        Some(match q {
            3 => self.rw_half(),
            5 => div(&add(&sqrt(&int(5)), &int(1)), &int(4)),
            17 => {
                let s17 = sqrt(&int(17));
                let s2 = sqrt(&int(2));
                let a = div(&add(&int(15), &s17), &int(32));
                let m = sub(
                    &mul(&int(-8), &sqrt(&add(&int(17), &s17))),
                    &mul(&sub(&int(1), &s17), &sqrt(&sub(&int(17), &s17))),
                );
                let inner = add(&add(&mul(&s2, &m), &mul(&int(6), &s17)), &int(34));
                let b = add(&sqrt(&sub(&int(17), &s17)), &sqrt(&inner));
                let c = div(&mul(&s2, &b), &int(32));
                sqrt(&add(&a, &c))
            }
            257 => {
                let f1 = |a: &Expr, b: &Expr| {
                    let r = sqrt(&add(&self.rw_sq(a), b));
                    (div(&add(a, &r), &int(2)), div(&sub(a, &r), &int(2)))
                };
                let f2 = |a: &Expr, b: &Expr| {
                    let r = sqrt(&add(&self.rw_sq(a), b));
                    div(&sub(a, &r), &int(2))
                };
                // 4*(5 + t + 2*z)
                let k1 =
                    |t: &Expr, z: &Expr| mul(&int(4), &add(&add(&int(5), t), &mul(&int(2), z)));
                // -4*(t + a + b + 2*c)
                let k2 = |t: &Expr, a: &Expr, b: &Expr, c: &Expr| {
                    mul(&int(-4), &add(&add(&add(t, a), b), &mul(&int(2), c)))
                };
                // -4*(a + b + c + d)
                let k3 = |a: &Expr, b: &Expr, c: &Expr, d: &Expr| {
                    mul(&int(-4), &add(&add(&add(a, b), c), d))
                };
                let (t1, t2) = f1(&int(-1), &int(256));
                let (z1, z3) = f1(&t1, &int(64));
                let (z2, z4) = f1(&t2, &int(64));
                let (y1, y5) = f1(&z1, &k1(&t1, &z1));
                let (y6, y2) = f1(&z2, &k1(&t2, &z2));
                let (y3, y7) = f1(&z3, &k1(&t1, &z3));
                let (y8, y4) = f1(&z4, &k1(&t2, &z4));
                let (x1, x9) = f1(&y1, &k2(&t1, &y1, &y3, &y6));
                let (x2, x10) = f1(&y2, &k2(&t2, &y2, &y4, &y7));
                let (x3, x11) = f1(&y3, &k2(&t1, &y3, &y5, &y8));
                let (x4, x12) = f1(&y4, &k2(&t2, &y4, &y6, &y1));
                let (x5, x13) = f1(&y5, &k2(&t1, &y5, &y7, &y2));
                let (x6, x14) = f1(&y6, &k2(&t2, &y6, &y8, &y3));
                let (x15, x7) = f1(&y7, &k2(&t1, &y7, &y1, &y4));
                let (x8, x16) = f1(&y8, &k2(&t2, &y8, &y2, &y5));
                let _ = (&x4, &x11, &x12, &x13, &x14);
                let v1 = f2(&x1, &k3(&x1, &x2, &x3, &x6));
                let v2 = f2(&x2, &k3(&x2, &x3, &x4, &x7));
                let v3 = f2(&x8, &k3(&x8, &x9, &x10, &x13));
                let v4 = f2(&x9, &k3(&x9, &x10, &x11, &x14));
                let v5 = f2(&x10, &k3(&x10, &x11, &x12, &x15));
                let v6 = f2(&x16, &k3(&x16, &x1, &x2, &x5));
                let u1 = self.neg_(&f2(&self.neg_(&v1), &mul(&int(-4), &add(&v2, &v3))));
                let u2 = self.neg_(&f2(&self.neg_(&v4), &mul(&int(-4), &add(&v5, &v6))));
                let w1 = mul(&int(-2), &f2(&self.neg_(&u1), &mul(&int(-4), &u2)));
                let s = div(&mul(&sqrt(&int(2)), &sqrt(&add(&w1, &int(4)))), &int(8));
                sqrt(&add(&s, &self.rw_half()))
            }
            _ => return None,
        })
    }
}
