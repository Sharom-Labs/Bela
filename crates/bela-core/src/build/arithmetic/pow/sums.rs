use super::*;
use num_bigint::BigInt;
use num_traits::{One, Zero};

/// The most bits of a power of a complex number that is multiplied out.
const EXPANDED_POWER_BITS: u64 = 1 << 24;

impl Context {
    /// `Add._eval_power`, for numeric `a + b*I` sums.
    pub(super) fn add_power(&self, b: &Expr, e: &Expr) -> Option<Expr> {
        let args = sympy_args(b);
        if args.len() == 2 && args.iter().any(|a| facts(a).infinite() == Some(true)) {
            let fe = facts(e);
            if fe.zero() == Some(false) && self.is_eq(e, &self.one()) == Some(false) {
                let (mut a0, mut b0) = (args[0].clone(), args[1].clone());
                if self.as_coefficient(&a0, Special::ImaginaryUnit).is_some() {
                    std::mem::swap(&mut a0, &mut b0);
                }
                if let Some(ico) = self.as_coefficient(&b0, Special::ImaginaryUnit) {
                    if facts(&ico).extended_real() == Some(true)
                        && facts(&a0).extended_real() == Some(true)
                    {
                        if fe.extended_negative() == Some(true) {
                            return Some(self.zero());
                        }
                        if fe.extended_positive() == Some(true) {
                            return Some(self.zoo());
                        }
                    }
                }
            }
            return None;
        }
        let (ep, eq) = e
            .as_number()
            .filter(|n| n.is_exact())?
            .as_fraction()
            .unwrap();
        if !crate::assume::is_number(b) {
            return None;
        }
        let (r, i) = self.pure_complex(b)?;
        let (r, i) = (r.as_number()?.clone(), i.as_number()?.clone());
        if ep == Integer::Small(-1) && eq.is_one() {
            // _unevaluated_Mul(r - i*I, 1/(r**2 + i**2)), floats included
            let (re, im) = (self.number(r.clone()), self.number(i.clone()));
            let conj = self.sub_(&re, &self.mul_(vec![im.clone(), self.imaginary_unit()]));
            let sq = |x: &Expr| self.pow_(x, &self.int(2));
            let inv = self.div_(&self.one(), &self.add_(vec![sq(&re), sq(&im)]));
            return Some(self.unevaluated_mul(vec![conj, inv]));
        }
        if !(r.is_exact() && i.is_exact()) {
            // `D` below is a float; SymPy's checks need it rational.
            return None;
        }
        let num = |n: &Number| self.number(n.clone());
        let sq = |n: &Number| n.mul(n).unwrap();
        if eq == Integer::Small(2) {
            let d2 = sq(&r).add(&sq(&i)).unwrap();
            let (dp, dq) = d2.as_fraction().unwrap();
            let (dp, t1) = dp.nth_root(2);
            let (dq, t2) = dq.nth_root(2);
            if !(t1 && t2) {
                return None;
            }
            let d = Number::rational(dp, dq).unwrap();
            let pe = self.number(Number::Integer(ep.clone()));
            // ((D + r)/|i| + sign(i)*I)**p, expanded
            let abs_i = if i.is_negative() { i.neg() } else { i.clone() };
            let re = d
                .add(&r)
                .unwrap()
                .mul(
                    &Number::rational(
                        abs_i.as_fraction().unwrap().1,
                        abs_i.as_fraction().unwrap().0,
                    )
                    .unwrap(),
                )
                .unwrap();
            let im = Number::int(if i.is_negative() { -1 } else { 1 });
            let z = self.complex_int_power(&re, &im, &ep)?;
            // root = sqrt((D - r)/2)**p
            let dm = d
                .add(&r.neg())
                .unwrap()
                .mul(&Number::rational(Integer::ONE, Integer::Small(2)).unwrap())
                .unwrap();
            let root = self.pow_(
                &self.pow_(&num(&dm), &self.rat(Integer::ONE, Integer::Small(2))),
                &pe,
            );
            return Some(self.mul_(vec![root, z]));
        }
        None
    }

    /// `expand_multinomial((re + im*I)**k)` for an integer `k`; `None` when the
    /// result would have more than [`EXPANDED_POWER_BITS`].
    fn complex_int_power(&self, re: &Number, im: &Number, k: &Integer) -> Option<Expr> {
        let ((p, q), (r, s)) = (re.as_fraction()?, im.as_fraction()?);
        let [p, q, r, s] = [p, q, r, s].map(|n| n.to_big());
        // (a + b*I)/d
        let (mut a, mut b, mut d) = (&p * &s, &r * &q, q * s);
        let bits = a.bits().max(b.bits()).max(d.bits());
        let mut n = k.to_i64()?.unsigned_abs();
        if bits.checked_mul(n)? > EXPANDED_POWER_BITS {
            return None;
        }
        let (mut re, mut im, mut over) = (BigInt::one(), BigInt::zero(), BigInt::one());
        while n > 0 {
            if n & 1 == 1 {
                (re, im) = (&re * &a - &im * &b, &re * &b + &im * &a);
                over *= &d;
            }
            n >>= 1;
            if n > 0 {
                (a, b) = (&a * &a - &b * &b, (&a * &b) << 1);
                d = &d * &d;
            }
        }
        let over = Integer::from_big(over);
        let part = |n: BigInt| Number::rational(Integer::from_big(n), over.clone());
        let im = self.mul_(vec![self.number(part(im)?), self.imaginary_unit()]);
        let w = self.add_(vec![self.number(part(re)?), im]);
        Some(if k.is_negative() {
            self.pow_(&w, &self.int(-1))
        } else {
            w
        })
    }
}
