use super::*;

/// Whether the residues of `n`, a number of more than a word, show that it
/// is no power `k`.
fn large_and_no_power(n: &Integer, k: u32) -> bool {
    match n {
        Integer::Small(_) => false,
        Integer::Big(n) => !bela_ntheory::factor::may_be_power(n, u64::from(k)),
    }
}

/// The power `x**e`, whose work counts as about that of its last product.
/// `None` where a limit on the work doesn't allow it.
fn counted_power(x: &Integer, e: u32) -> Option<Integer> {
    bela_par::work::charge_with(|| {
        let words = (x.to_big().bits() as usize).saturating_mul(e as usize) / 64;
        words.saturating_mul(words.isqrt()) / 256
    });
    (!bela_par::work::stop()).then(|| x.pow(e))
}

impl Context {
    /// `Zero._eval_power`.
    pub(super) fn zero_power(&self, e: &Expr) -> Option<Expr> {
        let f = facts(e);
        if f.extended_positive() == Some(true) {
            return Some(self.zero());
        }
        if f.extended_negative() == Some(true) {
            return Some(self.zoo());
        }
        if f.extended_real() == Some(false) {
            return Some(self.nan());
        }
        if f.zero() == Some(true) {
            return Some(self.one());
        }
        let (coeff, terms) = self.as_coeff_mul(e);
        // Zero._eval_power tests is_negative, not extended negativity:
        // -oo is discarded like other coefficients, not turned into zoo.
        if facts(&coeff.expr(self)).negative() == Some(true) {
            return Some(self.pow_(&self.zoo(), &terms));
        }
        if !coeff.is_one() {
            return Some(self.pow_(&self.zero(), &terms));
        }
        None
    }

    /// `NegativeOne._eval_power`.
    pub(super) fn neg_one_power(&self, e: &Expr) -> Option<Expr> {
        let f = facts(e);
        if f.odd() == Some(true) {
            return Some(self.int(-1));
        }
        if f.even() == Some(true) {
            return Some(self.one());
        }
        match Coeff::of(e)? {
            // NegativeOne._eval_power uses Float(-1.0), whose default
            // precision is 53 bits, rather than Rational's exponent precision.
            Coeff::Num(Number::Float(_)) => self.float_power(&Float::new(-1.0)?, e),
            Coeff::NaN | Coeff::Inf | Coeff::NegInf => Some(self.nan()),
            Coeff::Num(Number::Rational(r)) => {
                let (p, q) = (r.numer().clone(), r.denom().clone());
                if q == Integer::Small(2) {
                    return Some(
                        self.pow_(&self.imaginary_unit(), &self.number(Number::Integer(p))),
                    );
                }
                let (i, rem) = p.div_mod_floor(&q);
                if !i.is_zero() {
                    let m1 = self.int(-1);
                    let a = self.pow_(&m1, &self.number(Number::Integer(i)));
                    let b = self.pow_(&m1, &self.rat(rem, q));
                    return Some(self.mul_(vec![a, b]));
                }
                None
            }
            _ => None,
        }
    }

    /// `Integer._eval_power`, for integers other than 0, 1 and -1.
    pub(super) fn integer_power(&self, n: &Integer, e: &Expr) -> Option<Expr> {
        let ec = Coeff::of(e);
        match ec {
            Some(Coeff::Inf) => {
                return Some(if *n > Integer::ONE {
                    self.special(Special::Infinity)
                } else {
                    let oo = self.special(Special::Infinity);
                    let ioo = self.mul_(vec![self.imaginary_unit(), oo.clone()]);
                    self.add_(vec![oo, ioo])
                });
            }
            Some(Coeff::NegInf) => {
                let r = self.rat(Integer::ONE, n.clone());
                return Some(self.pow_(&r, &self.special(Special::Infinity)));
            }
            _ => {}
        }
        let Some(Coeff::Num(en)) = ec.filter(Coeff::is_number_class) else {
            if n.is_negative() && facts(e).even() == Some(true) {
                return Some(self.pow_(&self.number(Number::Integer(n.neg())), e));
            }
            return None;
        };
        if let Number::Float(_) = en {
            // Rational._eval_power: evaluate the base as a float.
            return self.evalf_power(&Number::Integer(n.clone()), e);
        }
        let (ep, eq) = en.as_fraction().unwrap();
        let half = eq == Integer::Small(2) && ep.is_one();
        if half && n.is_negative() {
            let p = self.pow_(&self.number(Number::Integer(n.neg())), e);
            return Some(self.mul_(vec![self.imaginary_unit(), p]));
        }
        if ep.is_negative() {
            let ne = self.number(en.neg());
            if n.is_negative() {
                let a = self.pow_(&self.int(-1), e);
                let b = self.pow_(&self.rat(Integer::ONE, n.neg()), &ne);
                return Some(self.mul_(vec![a, b]));
            }
            return Some(self.pow_(&self.rat(Integer::ONE, n.clone()), &ne));
        }
        self.integer_root_power(n, &ep, &eq, e)
    }

    /// `n**(p/q)` for `p/q > 0` non-integral, memoized: SymPy caches `Pow`
    /// (`@cacheit`), and solving and checking repeat the same radicals
    /// thousands of times, each one factoring `n` by trial division.
    fn integer_root_power(
        &self,
        n: &Integer,
        ep: &Integer,
        eq: &Integer,
        e: &Expr,
    ) -> Option<Expr> {
        let Some(stamp) = super::super::func::eval_stamp() else {
            return self.integer_root_power_uncached(n, ep, eq, e);
        };
        let ctx = crate::build::memo::ContextKey::of(self);
        let key = (ctx, n.clone(), ep.clone(), eq.clone());
        if let Some(hit) = ROOT_POW.with(|m| m.borrow().get(&key).cloned()) {
            return hit;
        }
        let r = self.integer_root_power_uncached(n, ep, eq, e);
        #[cfg(test)]
        let r = crate::build::memo::profile::test_rule("root_pow", r, || {
            Some(self.symbol("native_root_pow"))
        });
        if super::super::func::eval_stamp() == Some(stamp) {
            ROOT_POW.with(|m| {
                let mut m = m.borrow_mut();
                if m.len() >= ROOT_POW_LIMIT {
                    m.clear();
                }
                m.insert(key, r.clone());
            });
        }
        r
    }

    fn integer_root_power_uncached(
        &self,
        n: &Integer,
        ep: &Integer,
        eq: &Integer,
        e: &Expr,
    ) -> Option<Expr> {
        let (ep, eq) = (ep.clone(), eq.clone());
        let abs_n = n.abs();
        // integer_nthroot: a root index beyond u32 leaves only 1 exact. The
        // residues of a large number rule out most roots without the root.
        let (x, exact) = match eq.to_u32() {
            Some(q) if !large_and_no_power(&abs_n, q) => abs_n.nth_root(q),
            Some(_) => (Integer::ONE, false),
            None => (Integer::ONE, abs_n.is_one()),
        };
        if exact {
            let ep = ep.abs().to_u32()?;
            let mut result = self.number(Number::Integer(counted_power(&x, ep)?));
            if n.is_negative() {
                let s = self.pow_(&self.int(-1), e);
                result = self.mul_(vec![result, s]);
            }
            return Some(result);
        }
        let factors = match perfect_power(&abs_n) {
            Some((b, k)) => vec![(b, k as u64)],
            // Integer(b_pos).factors(limit=2**15) (use_rho=False,
            // use_pm1=False): trial division with SymPy's give-up rule,
            // then the cofactor's primality and perfect powers.
            None => factor::trial_factors(&abs_n)?,
        };
        let mut out_int = Integer::ONE;
        let mut out_rad = self.one();
        let mut sqr_dict: Vec<(Integer, Integer)> = Vec::new();
        for (prime, exponent) in factors {
            let exponent = Integer::from(exponent as i64).mul(&ep);
            let (div_e, div_m) = exponent.div_mod_floor(&eq);
            if div_e > Integer::ZERO {
                out_int = out_int.mul(&counted_power(&prime, div_e.to_u32()?)?);
            }
            if div_m > Integer::ZERO {
                let g = div_m.gcd(&eq);
                if !g.is_one() {
                    let r = self.rat(div_m.div_mod_floor(&g).0, eq.div_mod_floor(&g).0);
                    let p = self.pow_(&self.number(Number::Integer(prime)), &r);
                    out_rad = self.mul_(vec![out_rad, p]);
                } else {
                    sqr_dict.push((prime, div_m));
                }
            }
        }
        let mut sqr_gcd = Integer::ZERO;
        for (_, ex) in &sqr_dict {
            if sqr_gcd.is_zero() {
                sqr_gcd = ex.clone();
            } else {
                sqr_gcd = sqr_gcd.gcd(ex);
                if sqr_gcd.is_one() {
                    break;
                }
            }
        }
        let mut sqr_int = Integer::ONE;
        for (k, v) in &sqr_dict {
            let e = v.div_mod_floor(&sqr_gcd).0.to_u32()?;
            sqr_int = sqr_int.mul(&counted_power(k, e)?);
        }
        if sqr_int == abs_n && out_int.is_one() && out_rad.is_one() {
            return None;
        }
        let rad = self.pow_(
            &self.number(Number::Integer(sqr_int)),
            &self.rat(sqr_gcd, eq),
        );
        let lead = self.mul_(vec![self.number(Number::Integer(out_int)), out_rad]);
        let mut result = self.mul_(vec![lead, rad]);
        if n.is_negative() {
            let s = self.pow_(&self.int(-1), e);
            result = self.mul_(vec![result, s]);
        }
        Some(result)
    }

    /// `Rational._eval_power`, for non-integer rationals.
    pub(super) fn rational_power(&self, b: &Expr, e: &Expr) -> Option<Expr> {
        let (p, q) = b.as_number().unwrap().as_fraction().unwrap();
        match Coeff::of(e).filter(Coeff::is_number_class) {
            Some(Coeff::Num(Number::Float(_))) => {
                return self.evalf_power(b.as_number().unwrap(), e);
            }
            Some(ec) if ec.is_negative() => {
                let ne = ec.neg();
                if ne.is_one() {
                    return Some(self.rat(q, p));
                }
                let ne = ne.expr(self);
                if p.is_negative() {
                    let a = self.pow_(&self.int(-1), e);
                    let r = self.pow_(&self.rat(q, p.neg()), &ne);
                    return Some(self.mul_(vec![a, r]));
                }
                return Some(self.pow_(&self.rat(q, p), &ne));
            }
            Some(Coeff::Inf) => {
                return Some(if p > q {
                    self.special(Special::Infinity)
                } else if p < q.neg() {
                    let oo = self.special(Special::Infinity);
                    let ioo = self.mul_(vec![oo.clone(), self.imaginary_unit()]);
                    self.add_(vec![oo, ioo])
                } else {
                    self.zero()
                });
            }
            Some(Coeff::Num(Number::Integer(k))) => {
                let k = k.to_u32()?;
                // p**k and q**k are coprime as p and q are: no gcd (SymPy's
                // `Rational(p**k, q**k, 1)` does not reduce either).
                return Some(self.number(Number::rational_coprime(p.pow(k), q.pow(k))));
            }
            Some(Coeff::Num(Number::Rational(r))) => {
                let (ep, eq) = (r.numer().clone(), r.denom().clone());
                let intpart = ep.div_mod_floor(&eq).0;
                let int = |v: &Integer| self.number(Number::Integer(v.clone()));
                let (ratfracpart, den) = if !intpart.is_zero() {
                    let intpart = intpart.add(&Integer::ONE);
                    let rem = intpart.mul(&eq).sub(&ep);
                    (self.rat(rem, eq.clone()), q.pow(intpart.to_u32()?))
                } else {
                    (self.rat(eq.sub(&ep), eq.clone()), q.clone())
                };
                let qpart = self.pow_(&int(&q), &ratfracpart);
                let inv = self.rat(Integer::ONE, den);
                return Some(if !p.is_one() {
                    let ppart = self.pow_(&int(&p), e);
                    let pq = self.mul_(vec![ppart, qpart]);
                    self.mul_(vec![pq, inv])
                } else {
                    self.mul_(vec![qpart, inv])
                });
            }
            Some(_) => return None,
            None => {}
        }
        if p.is_negative() && facts(e).even() == Some(true) {
            return Some(self.pow_(&self.rat(p.neg(), q), e));
        }
        None
    }

    /// `Float._eval_power`.
    pub(super) fn float_power(&self, f: &Float, e: &Expr) -> Option<Expr> {
        let fe = facts(e);
        if f.is_zero() {
            if fe.extended_positive() == Some(true) {
                return Some(self.number(Number::Float(f.clone())));
            }
            if fe.extended_negative() == Some(true) {
                return Some(self.zoo());
            }
        }
        let prec = f.prec();
        match Coeff::of(e).filter(Coeff::is_number_class)? {
            Coeff::Num(Number::Integer(k)) => {
                let r = mpf_pow_int(f.mpf(), &k.to_big(), prec, RND)
                    .map_err(|e| super::super::defer_error(e.into()))
                    .ok()?;
                Some(Coeff::from_mpf(r, prec).expr(self))
            }
            Coeff::Num(Number::Rational(r))
                if r.numer().is_one() && !r.denom().is_even() && f.is_negative() =>
            {
                let s = self.raw_pow(&self.int(-1), e);
                let Number::Float(nf) = Number::Float(f.clone()).neg() else {
                    unreachable!()
                };
                let m = self.float_power(&nf, e)?;
                Some(self.mul_(vec![s, m]))
            }
            ec => {
                let (t, prec) = match &ec {
                    // Every bit of the exponent before its point takes one from
                    // the digits of the power.
                    Coeff::Num(n @ Number::Rational(r)) => {
                        let bits =
                            r.numer().to_big().bits() as i64 - r.denom().to_big().bits() as i64;
                        if bits > 16 {
                            let working = prec + bits + 10;
                            let y = mpf_pow(f.mpf(), &n.to_mpf(working), working, RND);
                            if let Ok(y) = y {
                                return Some(Coeff::from_mpf(y, prec).expr(self));
                            }
                        }
                        ec.as_mpf_op(prec)
                    }
                    _ => ec.as_mpf_op(prec),
                };
                match mpf_pow(f.mpf(), &t, prec, RND) {
                    Ok(y) => Some(Coeff::from_mpf(y, prec).expr(self)),
                    Err(bela_mp::MpError::ComplexResult) => {
                        let zero = bela_mp::Mpf::zero();
                        let (re, im) =
                            mpc_pow(&(f.mpf().clone(), zero.clone()), &(t, zero), prec, RND)
                                .map_err(|e| super::super::defer_error(e.into()))
                                .ok()?;
                        let re = Coeff::from_mpf(re, prec).expr(self);
                        let im = Coeff::from_mpf(im, prec).expr(self);
                        let im = self.mul_(vec![im, self.imaginary_unit()]);
                        Some(self.add_(vec![re, im]))
                    }
                    Err(error) => {
                        super::super::defer_error(error.into());
                        None
                    }
                }
            }
        }
    }

    /// `Rational._eval_power` with a Float exponent:
    /// `self._eval_evalf(expt._prec)**expt`.
    fn evalf_power(&self, n: &Number, e: &Expr) -> Option<Expr> {
        let prec = e.as_number()?.prec();
        let b = Coeff::from_number(crate::number::float_new(n.to_mpf(prec), prec)).expr(self);
        Some(self.pow_(&b, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without a limit, the first power has all its digits; within one, a power
    /// of a billion digits isn't started.
    #[test]
    fn a_huge_root_power_stops_at_the_limit() {
        let c = Context::new();
        let power = |e: i64| c.pow_(&c.int(2), &c.rat(Integer::from(e), Integer::from(2)));
        let half = c.pow_(&c.int(2), &c.half());
        let small = c.mul_(vec![c.pow_(&c.int(2), &c.int(100)), half]);
        assert_eq!(power(201), small);
        let found = bela_par::work::limited(100_000, || power(8_000_000_001));
        assert!(found.is_none());
        let (value, _) = bela_par::work::limited(100_000, || power(203)).expect("a small power");
        assert_eq!(value, c.mul_(vec![c.int(2), power(201)]));
    }
}
