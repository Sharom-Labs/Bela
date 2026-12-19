use super::*;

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
            let z = self.complex_int_power(&re, &im, &ep);
            return Some(self.mul_(vec![root, z]));
        }
        None
    }

    /// `expand_multinomial((re + im*I)**k)` for an integer `k`.
    fn complex_int_power(&self, re: &Number, im: &Number, k: &Integer) -> Expr {
        let z = |a: &Number, b: &Number| {
            let b = self.mul_(vec![self.number(b.clone()), self.imaginary_unit()]);
            self.add_(vec![self.number(a.clone()), b])
        };
        let n = k.abs().to_u32().unwrap_or(1);
        let (mut a, mut b) = (Number::one(), Number::zero());
        for _ in 0..n {
            let na = a.mul(re).unwrap().add(&b.mul(im).unwrap().neg()).unwrap();
            let nb = a.mul(im).unwrap().add(&b.mul(re).unwrap()).unwrap();
            (a, b) = (na, nb);
        }
        let w = z(&a, &b);
        if k.is_negative() {
            self.pow_(&w, &self.int(-1))
        } else {
            w
        }
    }
}
