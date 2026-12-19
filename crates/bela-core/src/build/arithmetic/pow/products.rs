use super::*;

impl Context {
    /// `Mul._eval_power`.
    pub(super) fn mul_power(&self, m: &Expr, expt: &Expr) -> Option<Expr> {
        // Don't break up noncommutative factors: (A*B)**3 is A*B*A*B*A*B.
        let (cargs, nc) = crate::order::args_cnc(m);
        match Coeff::of(expt) {
            Some(Coeff::Num(Number::Integer(_))) => {
                let pows: Vec<Expr> = cargs.iter().map(|b| self.raw_pow(b, expt)).collect();
                let a = self.mul_(pows);
                // `Pow(Mul._from_args(nc), e, evaluate=False)`, which the
                // quantum postprocessors see.
                let base = self.raw_mul(nc);
                let mut one = self.raw_pow(&base, expt);
                if let Some(ext) =
                    crate::ext::opaque::flagged(&base, crate::ext::opaque_flags::POSTPROCESS_POW)
                {
                    one = ext.postprocess_pow(self, &one).unwrap_or_else(|err| {
                        super::super::defer_error(err);
                        self.nan()
                    });
                }
                Some(self.mul_(vec![a, one]))
            }
            Some(Coeff::Num(n @ (Number::Rational(_) | Number::Float(_)))) => {
                if let Number::Rational(r) = &n {
                    if r.denom() == &Integer::Small(2) {
                        if let Some(v) = self.imaginary_sqrt(m, r.numer()) {
                            return Some(v);
                        }
                    }
                }
                Some(self.expand_power_base(m, expt))
            }
            _ => Some(self.raw_pow(m, expt)),
        }
    }

    /// The `q == 2` case of `Mul._eval_power` for an imaginary product
    /// `a*I` with rational `a`: `(a*I)**(p/2) = r**p * (1 + sign(a)*I)**p`.
    fn imaginary_sqrt(&self, m: &Expr, p: &Integer) -> Option<Expr> {
        if facts(m).imaginary() != Some(true) {
            return None;
        }
        let (c, rest) = self.as_coeff_mul(m);
        if !matches!(rest.node(), Node::Special(Special::ImaginaryUnit)) {
            return None;
        }
        let (an, ad) = c.as_fraction()?;
        // abs(a/2).as_numer_denom()
        let half = Number::rational(an.abs(), ad.mul(&Integer::Small(2))).unwrap();
        let (n, d) = half.as_fraction().unwrap();
        let (n, nt) = n.nth_root(2);
        let (d, dt) = d.nth_root(2);
        if !(nt && dt) {
            return None;
        }
        let r = self.rat(n, d);
        let pe = self.number(Number::Integer(p.clone()));
        let sign = if an.is_negative() { -1 } else { 1 };
        let unit = self.add_(vec![
            self.one(),
            self.mul_(vec![self.int(sign), self.imaginary_unit()]),
        ]);
        let rp = self.pow_(&r, &pe);
        let up = self.pow_(&unit, &pe);
        Some(self.unevaluated_mul(vec![rp, up]))
    }
}
