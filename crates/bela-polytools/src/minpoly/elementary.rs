use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MinpolyElementaryContextInternal {
    /// `Add(*[x**(n - i)*a[i] for i in range(len)])`.
    fn mp_dense(&self, a: &[BigInt], x: &Expr, top: usize) -> Expr;
    /// `ex.args[0].as_coeff_Mul()` when the rest is `pi`: the rational
    /// coefficient as `(p, q)`. `Err` is `NotAlgebraic`.
    fn mp_pi_coeff(&self, ex: &Expr, rest: &Expr) -> Result<(BigInt, BigInt)>;
    /// `_minpoly_sin(ex, x)`.
    fn mp_sin(&self, ex: &Expr, x: &Expr) -> Result<Expr>;
    /// A polynomial in `x` from small coefficients, highest first.
    fn mp_poly_i64(&self, cs: &[i64], x: &Expr) -> Result<Expr>;
    /// `_minpoly_cos(ex, x)`.
    fn mp_cos(&self, ex: &Expr, x: &Expr) -> Result<Expr>;
    /// `_minpoly_tan(ex, x)`.
    fn mp_tan(&self, ex: &Expr, x: &Expr) -> Result<Expr>;
    /// `_minpoly_exp(ex, x)`.
    fn mp_exp(&self, ex: &Expr, x: &Expr) -> Result<Expr>;
}

impl MinpolyElementaryContextInternal for crate::Context {
    fn mp_dense(&self, a: &[BigInt], x: &Expr, top: usize) -> Expr {
        let terms = a
            .iter()
            .enumerate()
            .map(|(i, c)| self.mp_m2(&self.mp_powi(x, top - i), &self.mp_int(c.clone())))
            .collect();
        self.add_(terms)
    }
    fn mp_pi_coeff(&self, ex: &Expr, rest: &Expr) -> Result<(BigInt, BigInt)> {
        let arg = &ex.args()[0];
        let (c, a) = self.as_coeff_mul(arg);
        if a == *rest {
            if let Some(f) = c.as_number().and_then(|n| match n {
                Number::Integer(_) | Number::Rational(_) => fraction(&self.number(n.clone())),
                _ => None,
            }) {
                return Ok(f);
            }
        }
        Err(not_algebraic(ex))
    }
    fn mp_sin(&self, ex: &Expr, x: &Expr) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        let (p, q) = self.mp_pi_coeff(ex, &pi)?;
        let n = q
            .to_usize()
            .ok_or_else(|| not_impl("sin of a huge denominator".into()))?;
        if bela_ntheory::isprime(&q) {
            let a = dup_chebyshevt(n);
            let terms = (0..n)
                .map(|i| self.mp_m2(&self.mp_powi(x, n - i - 1), &self.mp_int(a[i].clone())))
                .collect();
            return Ok(self.add_(terms));
        }
        if p.is_one() && n == 9 {
            return self.mp_poly_i64(&[64, 0, -96, 0, 36, 0, -3], x);
        }
        if n % 2 == 1 {
            let a = dup_chebyshevt(n);
            let r = self.mp_dense(&a, x, n);
            let factors = self.mp_factor_list(&r)?;
            return self.mp_choose_factor(&factors, x, ex, &MinpolyDomain::default());
        }
        // ((1 - cos(2*c*pi))/2)**S.Half
        let c = self.rat(Integer::from_big(p), Integer::from_big(q));
        let arg = self.mp_m2(&self.mp_m2(&self.int(2), &c), &pi);
        let cs = self.func_(Func::Cos, vec![arg]);
        let e = self.div_(&self.sub_(&self.one(), &cs), &self.int(2));
        let e = self.pow_(&e, &self.half());
        self.mp_compose(&e, x, &MinpolyDomain::default())
    }
    fn mp_poly_i64(&self, cs: &[i64], x: &Expr) -> Result<Expr> {
        let n = cs.len() - 1;
        let terms = cs
            .iter()
            .enumerate()
            .filter(|(_, c)| **c != 0)
            .map(|(i, c)| self.mp_m2(&self.int(*c), &self.mp_powi(x, n - i)))
            .collect();
        Ok(self.add_(terms))
    }
    fn mp_cos(&self, ex: &Expr, x: &Expr) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        let (p, q) = self.mp_pi_coeff(ex, &pi)?;
        if p.is_one() {
            if q == BigInt::from(7) {
                return self.mp_poly_i64(&[8, -4, -4, 1], x);
            }
            if q == BigInt::from(9) {
                return self.mp_poly_i64(&[8, 0, -6, -1], x);
            }
        } else if p == BigInt::from(2) && bela_ntheory::isprime(&q) {
            let s = self.mp_sin(ex, x)?;
            let r = self.pow_(
                &self.div_(&self.sub_(&self.one(), x), &self.int(2)),
                &self.half(),
            );
            let s = self.mp_subs(&s, x, &r)?;
            return Ok(self.mp_mexpand(&s, false));
        }
        let n = q
            .to_usize()
            .ok_or_else(|| not_impl("cos of a huge denominator".into()))?;
        let a = dup_chebyshevt(n);
        let sign = if p.is_odd() { self.int(-1) } else { self.one() };
        let r = self.sub_(&self.mp_dense(&a, x, n), &sign);
        let factors = self.mp_factor_list(&r)?;
        self.mp_choose_factor(&factors, x, ex, &MinpolyDomain::default())
    }
    fn mp_tan(&self, ex: &Expr, x: &Expr) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        let (p, q) = self.mp_pi_coeff(ex, &pi)?;
        // c = c*2
        let c = BigRational::new(p * 2, q);
        let (cp, cq) = (c.numer().clone(), c.denom().clone());
        let n = cq
            .to_usize()
            .ok_or_else(|| not_impl("tan of a huge denominator".into()))?;
        let mut a: BigInt = if cp.mod_floor(&BigInt::from(2)).is_zero() {
            BigInt::from(n)
        } else {
            BigInt::one()
        };
        let start = (&cp + 1u32).mod_floor(&BigInt::from(2)).to_usize().unwrap();
        let mut terms = vec![];
        let mut k = start;
        while k <= n {
            terms.push(self.mp_m2(&self.mp_int(a.clone()), &self.mp_powi(x, k)));
            let num =
                -(&a * BigInt::from(n as i64 - k as i64 - 1) * BigInt::from(n as i64 - k as i64));
            a = num.div_floor(&BigInt::from(((k + 1) * (k + 2)) as i64));
            k += 2;
        }
        let r = self.add_(terms);
        let factors = self.mp_factor_list(&r)?;
        self.mp_choose_factor(&factors, x, ex, &MinpolyDomain::default())
    }
    fn mp_exp(&self, ex: &Expr, x: &Expr) -> Result<Expr> {
        let ipi = self.mp_m2(&self.imaginary_unit(), &self.special(Special::Pi));
        let (p, q) = self.mp_pi_coeff(ex, &ipi)?;
        if p.is_one() || p == BigInt::from(-1) {
            let shortcut: Option<&[i64]> = match q.to_i64() {
                Some(3) => Some(&[1, -1, 1]),
                Some(4) => Some(&[1, 0, 0, 0, 1]),
                Some(6) => Some(&[1, 0, -1, 0, 1]),
                Some(8) => Some(&[1, 0, 0, 0, 0, 0, 0, 0, 1]),
                Some(9) => Some(&[1, 0, 0, -1, 0, 0, 1]),
                Some(10) => Some(&[1, 0, -1, 0, 1, 0, -1, 0, 1]),
                _ => None,
            };
            if let Some(cs) = shortcut {
                return self.mp_poly_i64(cs, x);
            }
            if bela_ntheory::isprime(&q) {
                let n = q
                    .to_usize()
                    .ok_or_else(|| not_impl("exp of a huge denominator".into()))?;
                let mx = self.neg_(x);
                let mut s = self.zero();
                for i in 0..n {
                    s = self.mp_a2(&s, &self.mp_powi(&mx, i));
                }
                return Ok(s);
            }
        }
        let mut factors = vec![];
        for d in bela_ntheory::divisors(&(&q * 2), false) {
            let d = d
                .to_u64()
                .ok_or_else(|| not_impl("exp of a huge denominator".into()))?;
            factors.push(self.cyclotomic_poly_expr(d, x)?);
        }
        self.mp_choose_factor(&factors, x, ex, &MinpolyDomain::default())
    }
}
