/// `mpf_mul(s, t, prec, rnd)` (the pure-Python version).
pub fn mpf_mul(s: &Mpf, t: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    let sign = s.sign ^ t.sign;
    let man = &s.man * &t.man;
    if !man.is_zero() {
        // Unlike Python integers, BigInt exposes the stored limb bit length.
        // Don't allocate a shifted copy just to read the leading bit.
        let bc = bitcount(&man);
        crate::int::may_stop(bc);
        if prec != 0 {
            return normalize1(sign, man, s.exp.clone() + t.exp.clone(), bc, prec, rnd);
        }
        return Mpf {
            sign,
            man,
            exp: s.exp.clone() + t.exp.clone(),
            bc,
        };
    }
    let s_special = s.is_special();
    let t_special = t.is_special();
    if !s_special && !t_special {
        return Mpf::zero();
    }
    if s.is_nan() || t.is_nan() {
        return Mpf::nan();
    }
    let (s, t) = if t.is_special() { (t, s) } else { (s, t) };
    if *t == Mpf::zero() {
        return Mpf::nan();
    }
    if mpf_sign(s) * mpf_sign(t) == 1 {
        Mpf::inf()
    } else {
        Mpf::ninf()
    }
}

/// `mpf_mul_int(s, n, prec, rnd)` (the pure-Python version).
pub fn mpf_mul_int(s: &Mpf, n: &Int, prec: i64, rnd: Rnd) -> Mpf {
    if s.man.is_zero() {
        return mpf_mul(s, &from_int(n.clone(), 0, ROUND_FAST), prec, rnd);
    }
    if n.is_zero() {
        return Mpf::zero();
    }
    let (mut sign, n) = (s.sign, n.clone());
    let n = if n.is_negative() {
        sign ^= 1;
        -n
    } else {
        n
    };
    let man = &s.man * &n;
    let bc = bitcount(&man);
    normalize(sign, man, s.exp.clone(), bc, prec, rnd)
}

/// `mpf_shift(s, n)`: `s * 2**n`, exactly.
pub fn mpf_shift(s: &Mpf, n: impl Into<Exponent>) -> Mpf {
    let n = n.into();
    if s.man.is_zero() {
        return s.clone();
    }
    Mpf {
        exp: s.exp.clone() + n,
        ..s.clone()
    }
}

/// `mpf_frexp(x)`.
pub fn mpf_frexp(x: &Mpf) -> MpResult<(Mpf, Exponent)> {
    if x.man.is_zero() {
        if *x == Mpf::zero() {
            return Ok((Mpf::zero(), Exponent::ZERO));
        }
        return Err(MpError::Value("frexp of nan or inf"));
    }
    Ok((mpf_shift(x, -x.bc - x.exp.clone()), x.bc + x.exp.clone()))
}

/// `mpf_div(s, t, prec, rnd)`.
pub fn mpf_div(s: &Mpf, t: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if s.man.is_zero() || t.man.is_zero() {
        if *s == Mpf::zero() {
            if *t == Mpf::zero() {
                return Err(MpError::ZeroDivision);
            }
            if t.is_nan() {
                return Ok(Mpf::nan());
            }
            return Ok(Mpf::zero());
        }
        if *t == Mpf::zero() {
            return Err(MpError::ZeroDivision);
        }
        let s_special = s.is_special();
        let t_special = t.is_special();
        if s_special && t_special {
            return Ok(Mpf::nan());
        }
        if s.is_nan() || t.is_nan() {
            return Ok(Mpf::nan());
        }
        if !t_special {
            if *t == Mpf::zero() {
                return Ok(Mpf::nan());
            }
            return Ok(if mpf_sign(s) * mpf_sign(t) == 1 {
                Mpf::inf()
            } else {
                Mpf::ninf()
            });
        }
        return Ok(Mpf::zero());
    }
    let sign = s.sign ^ t.sign;
    if t.man.is_one() {
        return Ok(normalize1(
            sign,
            s.man.clone(),
            s.exp.clone() - t.exp.clone(),
            s.bc,
            prec,
            rnd,
        ));
    }
    // For positive precision, one quotient guard bit and the integer
    // remainder are sufficient. By bit length the scaled numerator is at
    // least 2^(prec + t.bc), while the divisor is smaller than 2^t.bc.
    let extra = if prec > 0 {
        (prec - s.bc + t.bc + 1).max(0)
    } else {
        (prec - s.bc + t.bc + 5).max(5)
    };
    let (quot, rem) = shl(&s.man, extra).div_rem(&t.man);
    let bc = bitcount(&quot);
    if !rem.is_zero() {
        let exp = s.exp.clone() - t.exp.clone() - extra;
        if prec > 0 && bc > prec {
            // The remainder is a sticky bit below the quotient. It makes a
            // guard bit of one strictly above the midpoint and makes directed
            // rounding away from zero advance even if all discarded bits are
            // zero. Use it directly rather than shifting and extending quot.
            let drop = bc - prec;
            let increment = match rnd {
                Rnd::Nearest => quot.magnitude().bit((drop - 1) as u64),
                _ => !shifts_down(rnd, sign),
            };
            let mut rounded = quot >> drop as u64;
            if increment {
                rounded += 1;
            }
            return Ok(strip(sign, rounded, exp + drop, prec));
        }
        let quot = shl(&quot, 1) + 1;
        return Ok(normalize1(sign, quot, exp - 1, bc + 1, prec, rnd));
    }
    Ok(normalize(
        sign,
        quot,
        s.exp.clone() - t.exp.clone() - extra,
        bc,
        prec,
        rnd,
    ))
}

/// Round two real quotients with a common divisor (the parts of complex
/// division). Align a multi-limb divisor once so that the bigint division
/// does not need to normalize it again for each quotient.
pub(crate) fn div_pair(s: &Mpf, t: &Mpf, d: &Mpf, prec: i64, rnd: Rnd) -> MpResult<(Mpf, Mpf)> {
    // num-bigint uses a limb of this width on the respective pointer-width
    // targets. The adjustment is an exact change of representation, not a
    // different arithmetic precision. No padding is needed for one limb.
    let word = i64::from(usize::BITS);
    let pad = (word - d.bc % word) % word;
    if prec > 0 && d.bc > word && pad != 0 && !s.man.is_zero() && !t.man.is_zero() {
        let d = Mpf {
            sign: d.sign,
            man: &d.man << pad as u64,
            exp: &d.exp - pad,
            bc: d.bc + pad,
        };
        Ok((mpf_div(s, &d, prec, rnd)?, mpf_div(t, &d, prec, rnd)?))
    } else {
        Ok((mpf_div(s, d, prec, rnd)?, mpf_div(t, d, prec, rnd)?))
    }
}

/// `mpf_rdiv_int(n, t, prec, rnd)`: `n / t`.
pub fn mpf_rdiv_int(n: &Int, t: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if n.is_zero() || t.man.is_zero() {
        return mpf_div(&from_int(n.clone(), 0, ROUND_FAST), t, prec, rnd);
    }
    let (mut sign, n) = (t.sign, n.clone());
    let n = if n.is_negative() {
        sign ^= 1;
        -n
    } else {
        n
    };
    let mut extra = prec + t.bc + 5;
    let (quot, rem) = shl(&n, extra).div_rem(&t.man);
    if !rem.is_zero() {
        let quot = shl(&quot, 1) + 1;
        extra += 1;
        let bc = bitcount(&quot);
        return Ok(normalize1(
            sign,
            quot,
            -t.exp.clone() - extra,
            bc,
            prec,
            rnd,
        ));
    }
    let bc = bitcount(&quot);
    Ok(normalize(sign, quot, -t.exp.clone() - extra, bc, prec, rnd))
}
