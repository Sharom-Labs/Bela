use super::*;

impl Context {
    /// `Pow(b, e)._eval_expand_power_base()` for a product `b`.
    pub(crate) fn expand_power_base(&self, b: &Expr, e: &Expr) -> Expr {
        self.expand_power_base_f(b, e, false)
    }

    /// `Pow(b, e)._eval_expand_power_base(force=force)` for a product `b`.
    pub(crate) fn expand_power_base_f(&self, b: &Expr, e: &Expr, force: bool) -> Expr {
        let mut cargs = sympy_args(b);
        let mut nc_part: Vec<Expr> = Vec::new();
        if b.maybe_nc() {
            let (c, nc) = crate::order::args_cnc(b);
            cargs = c;
            if !nc.is_empty() {
                // Each noncommutative factor's own `_eval_expand_power_base`.
                let nc: Vec<Expr> = nc
                    .into_iter()
                    .map(|f| match f.node() {
                        Node::Pow([fb, fe]) if matches!(fb.node(), Node::Mul(_)) => {
                            self.expand_power_base_f(fb, fe, force)
                        }
                        _ => f,
                    })
                    .collect();
                if let Some(k) = e
                    .as_number()
                    .and_then(Number::as_integer)
                    .and_then(|k| k.to_i64())
                {
                    // (A*B)**2 -> A*B*A*B; (A*B)**-1 -> B**-1*A**-1
                    let unit: Vec<Expr> = if k > 0 {
                        nc
                    } else {
                        nc.iter()
                            .rev()
                            .map(|f| self.pow_(f, &self.int(-1)))
                            .collect()
                    };
                    let mut factors = Vec::new();
                    for _ in 0..k.unsigned_abs() {
                        factors.extend(unit.iter().cloned());
                    }
                    let mut rv = self.mul_(factors);
                    if !cargs.is_empty() {
                        rv = self.mul_(vec![rv, self.pow_(&self.mul_(cargs), e)]);
                    }
                    return rv;
                }
                if cargs.is_empty() {
                    return self.raw_pow(&self.mul_(nc), e);
                }
                nc_part.push(self.mul_(nc));
            }
        }
        let mut other: Vec<Expr> = Vec::new();
        let mut maybe_real: Vec<Expr> = Vec::new();
        let pending =
            super::super::deferred_error_pending() || super::super::func::eval_error_pending();
        for x in cargs {
            let real = facts(&x).extended_real();
            // `sift(cargs, ..., binary=True)` turns a TypeError the query
            // raises into "keyfunc gave non-binary output".
            if !pending && let Some(err) = super::super::take_deferred_error() {
                super::super::func::raise_eval(match err {
                    crate::Error::Type(_) => {
                        crate::Error::InvalidArgument("keyfunc gave non-binary output".into())
                    }
                    err => err,
                });
                return self.raw_pow(b, e);
            }
            if real == Some(false) && !is_special(&x, Special::ImaginaryUnit) {
                other.push(x);
            } else if is_special(&x, Special::ImaginaryUnit) {
                // I is not extended-real; it is sifted out below.
                other.push(x);
            } else {
                maybe_real.push(x);
            }
        }
        // `I` sorts into `other` by the first sift in SymPy (I.is_extended_real
        // is False), so the imaginary branch below never sees it there.
        let mut nonneg = Vec::new();
        let mut neg = Vec::new();
        for x in maybe_real {
            // pred(x): `is_polar` is False (not unknown) for products and
            // their powers, which then go to `other` unsplit.
            match is_polar(&x) {
                Some(false) => {
                    other.push(x);
                    continue;
                }
                Some(true) => {
                    nonneg.push(x);
                    continue;
                }
                None => {}
            }
            match facts(&x).extended_nonnegative() {
                Some(true) => nonneg.push(x),
                Some(false) => neg.push(x),
                None => other.push(x),
            }
        }
        let e_integer = facts(e).integer() == Some(true);
        let cargs = if force || e_integer {
            let mut c = nonneg;
            c.extend(neg);
            c.append(&mut other);
            other = nc_part;
            c
        } else {
            if neg.len() > 1 {
                let mut o = Coeff::int(1);
                if other.is_empty() && is_number_class(&neg[0]) {
                    o = o.mul(&Coeff::of(&neg.remove(0)).unwrap());
                }
                if neg.len() % 2 == 1 {
                    o = o.neg();
                }
                for n in &neg {
                    nonneg.push(self.neg_(n));
                }
                if !o.is_one() {
                    other.push(o.expr(self));
                }
            } else if !neg.is_empty() && !other.is_empty() {
                if is_number_class(&neg[0]) && !neg[0].as_number().is_some_and(Number::is_minus_one)
                {
                    other.push(self.int(-1));
                    nonneg.push(self.neg_(&neg[0]));
                } else {
                    other.extend(neg);
                }
            } else {
                other.extend(neg);
            }
            other.extend(nc_part);
            nonneg
        };
        let mut rv = self.one();
        if !cargs.is_empty() {
            let erat = Coeff::of(e).is_some_and(|c| c.is_rational());
            let (npow, rest): (Vec<Expr>, Vec<Expr>) = if erat {
                cargs.into_iter().partition(|x| match x.node() {
                    Node::Pow([pb, pe]) => {
                        Coeff::of(pe).is_some_and(|c| c.is_rational())
                            && crate::assume::is_number(pb)
                    }
                    _ => false,
                })
            } else {
                (Vec::new(), cargs)
            };
            if erat {
                let parts = npow
                    .iter()
                    .map(|x| {
                        let rebuilt = self.rebuild_or_defer(x.node(), x.args().to_vec());
                        self.pow_(&rebuilt, e)
                    })
                    .collect();
                rv = self.mul_(parts);
            }
            let raw: Vec<Expr> = rest.iter().map(|x| self.raw_pow(x, e)).collect();
            let raw = self.mul_(raw);
            rv = self.mul_(vec![rv, raw]);
        }
        if !other.is_empty() {
            let o = self.mul_(other);
            let p = self.raw_pow(&o, e);
            rv = self.mul_(vec![rv, p]);
        }
        rv
    }
}
