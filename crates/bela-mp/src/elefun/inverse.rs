use super::*;

// ---------------------------------------------------------------------------
// Inverse tangent

fn atan_newton(x: &Int, prec: i64) -> Int {
    let r = if prec >= 100 {
        (to_f(&shr(x, prec - 53)) / 2f64.powi(53)).atan()
    } else {
        (to_f(x) / 2f64.powf(prec as f64)).atan()
    };
    let mut prevp = 50i64;
    let mut r = shr(&trunc_int(r * 2f64.powi(53)), 53 - prevp);
    let extra_p = 50;
    for wp in giant_steps(prevp, prec, 2) {
        let wp = wp + extra_p;
        r = shl(&r, wp - prevp);
        let (cos, sin) = cos_sin_fixed(&r, wp, None);
        let tan = floordiv(&shl(&sin, wp), &cos);
        let num = shl(&(&tan - rshift(x, prec - wp)), wp);
        let den = shl(&Int::one(), wp) + shr(&(&tan * &tan), wp);
        let a = floordiv(&num, &den);
        r -= a;
        prevp = wp;
    }
    rshift(&r, prevp - prec)
}

fn atan_taylor_get_cached(n: &Int, prec: i64) -> (Int, Int) {
    static CACHE: OnceLock<Mutex<LogCache>> = OnceLock::new();
    let prec2 = (1i64 << bitcount(&int(prec - 1))) + 20;
    let dprec = prec2 - prec;
    let c = CACHE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let key = (n.clone(), prec2);
    let (a, atan_a) = if let Some(v) = c.get(&key) {
        v.clone()
    } else {
        let a = shl(n, prec2 - ATAN_TAYLOR_SHIFT);
        drop(c);
        let atan_a = atan_newton(&a, prec2);
        let mut c = CACHE
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        c.insert(key, (a.clone(), atan_a.clone()));
        (a, atan_a)
    };
    (shr(&a, dprec), shr(&atan_a, dprec))
}

fn atan_taylor(x: &Int, prec: i64) -> Int {
    let n = shr(x, prec - ATAN_TAYLOR_SHIFT);
    let (a, atan_a) = atan_taylor_get_cached(&n, prec);
    let d = x - &a;
    let den = shr(&(&a * &a), prec) + shr(&(&a * &d), prec) + shl(&Int::one(), prec);
    let mut v = floordiv(&shl(&d, prec), &den);
    let mut s0 = v.clone();
    let v2 = shr(&(&v * &v), prec);
    let v4 = shr(&(&v2 * &v2), prec);
    let mut s1 = floordiv(&v, &int(3));
    v = shr(&(&v * &v4), prec);
    let mut k = 5i64;
    while !v.is_zero() {
        s0 += floordiv(&v, &int(k));
        k += 2;
        s1 += floordiv(&v, &int(k));
        v = shr(&(&v * &v4), prec);
        k += 2;
    }
    s1 = shr(&(s1 * &v2), prec);
    atan_a + (s0 - s1)
}

fn atan_inf(sign: u8, prec: i64, rnd: Rnd) -> Mpf {
    if sign == 0 {
        return mpf_shift(&mpf_pi(prec, rnd), -1);
    }
    mpf_neg(
        &mpf_shift(&mpf_pi(prec, negative_rnd(rnd)), -1),
        0,
        ROUND_FAST,
    )
}

/// `mpf_atan(x, prec, rnd)`.
pub fn mpf_atan(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    if x.man.is_zero() {
        if *x == Mpf::zero() {
            return Mpf::zero();
        }
        if x.is_inf() {
            return atan_inf(0, prec, rnd);
        }
        if x.is_ninf() {
            return atan_inf(1, prec, rnd);
        }
        return Mpf::nan();
    }
    let sign = x.sign;
    let mag = x.exp.clone() + x.bc;
    if mag > prec + 20 {
        return atan_inf(sign, prec, rnd);
    }
    if -&mag > prec + 20 {
        return mpf_perturb(x, 1 - sign, prec, rnd);
    }
    let wp = prec
        + 30
        + mag
            .abs()
            .to_i64()
            .expect("atan magnitude bounded by requested precision");
    let (x, reciprocal) = if mag >= 2 {
        (
            mpf_rdiv_int(&Int::one(), x, wp, ROUND_FAST).expect("x is nonzero"),
            true,
        )
    } else {
        (x.clone(), false)
    };
    let mut t = to_fixed(&x, wp);
    if sign == 1 {
        t = -t;
    }
    let mut a = if wp < ATAN_TAYLOR_PREC {
        atan_taylor(&t, wp)
    } else {
        atan_newton(&t, wp)
    };
    if reciprocal {
        a = (shr(&pi_fixed(wp), 1) + 1) - a;
    }
    if sign == 1 {
        a = -a;
    }
    from_man_exp(a, -wp, prec, rnd)
}

/// `mpf_atan2(y, x, prec, rnd)`.
pub fn mpf_atan2(y: &Mpf, x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if y.man.is_zero() {
        if *y == Mpf::zero() && !x.is_nan() {
            if mpf_sign(x) >= 0 {
                return Ok(Mpf::zero());
            }
            return Ok(mpf_pi(prec, rnd));
        }
        if y.is_inf() || y.is_ninf() {
            if x.is_inf() || x.is_ninf() {
                return Ok(Mpf::nan());
            }
            if y.is_inf() {
                return Ok(mpf_shift(&mpf_pi(prec, rnd), -1));
            }
            return Ok(mpf_neg(
                &mpf_shift(&mpf_pi(prec, negative_rnd(rnd)), -1),
                0,
                ROUND_FAST,
            ));
        }
        return Ok(Mpf::nan());
    }
    if y.sign == 1 {
        let r = mpf_atan2(&mpf_neg(y, 0, ROUND_FAST), x, prec, negative_rnd(rnd))?;
        return Ok(mpf_neg(&r, 0, ROUND_FAST));
    }
    if x.man.is_zero() {
        if x.is_nan() {
            return Ok(Mpf::nan());
        }
        if x.is_inf() {
            return Ok(Mpf::zero());
        }
        if x.is_ninf() {
            return Ok(mpf_pi(prec, rnd));
        }
        if *y == Mpf::zero() {
            return Ok(Mpf::zero());
        }
        return Ok(mpf_shift(&mpf_pi(prec, rnd), -1));
    }
    let tquo = mpf_atan(&mpf_div(y, x, prec + 4, ROUND_FAST)?, prec + 4, ROUND_FAST);
    if x.sign == 1 {
        return Ok(mpf_add(&mpf_pi(prec + 4, ROUND_FAST), &tquo, prec, rnd));
    }
    Ok(mpf_pos(&tquo, prec, rnd))
}

/// `mpf_asin(x, prec, rnd)`.
pub fn mpf_asin(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if x.bc + x.exp.clone() > 0 && *x != Mpf::one() && *x != Mpf::none() {
        return Err(MpError::ComplexResult);
    }
    let wp = prec + 15;
    let a = mpf_mul(x, x, 0, ROUND_FAST);
    let b = mpf_add(
        &Mpf::one(),
        &mpf_sqrt(&mpf_sub(&Mpf::one(), &a, wp, ROUND_FAST), wp, ROUND_FAST)?,
        wp,
        ROUND_FAST,
    );
    let c = mpf_div(x, &b, wp, ROUND_FAST)?;
    Ok(mpf_shift(&mpf_atan(&c, prec, rnd), 1))
}

/// `mpf_acos(x, prec, rnd)`.
pub fn mpf_acos(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if x.bc + x.exp.clone() > 0 {
        if *x != Mpf::one() && *x != Mpf::none() {
            return Err(MpError::ComplexResult);
        }
        if *x == Mpf::none() {
            return Ok(mpf_pi(prec, rnd));
        }
    }
    let wp = prec + 15;
    let a = mpf_mul(x, x, 0, ROUND_FAST);
    let b = mpf_sqrt(&mpf_sub(&Mpf::one(), &a, wp, ROUND_FAST), wp, ROUND_FAST)?;
    let c = mpf_div(&b, &mpf_add(&Mpf::one(), x, wp, ROUND_FAST), wp, ROUND_FAST)?;
    Ok(mpf_shift(&mpf_atan(&c, prec, rnd), 1))
}

/// `mpf_asinh(x, prec, rnd)`.
pub fn mpf_asinh(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    let mut wp = prec + 20;
    let mag = x.exp.clone() + x.bc;
    if mag < -8 {
        if mag < -wp {
            return Ok(mpf_perturb(x, 1 - x.sign, prec, rnd));
        }
        wp += (-&mag)
            .to_i64()
            .expect("small magnitude bounded by working precision");
    }
    let q = mpf_sqrt(
        &mpf_add(&mpf_mul(x, x, 0, ROUND_FAST), &Mpf::one(), wp, ROUND_FAST),
        wp,
        ROUND_FAST,
    )?;
    let q = mpf_add(&mpf_abs(x, 0, ROUND_FAST), &q, wp, ROUND_FAST);
    if x.sign == 1 {
        return Ok(mpf_neg(
            &mpf_log(&q, prec, negative_rnd(rnd))?,
            0,
            ROUND_FAST,
        ));
    }
    mpf_log(&q, prec, rnd)
}

/// `mpf_acosh(x, prec, rnd)`.
pub fn mpf_acosh(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    let wp = prec + 15;
    if mpf_cmp(x, &Mpf::one()) == -1 {
        return Err(MpError::ComplexResult);
    }
    let q = mpf_sqrt(
        &mpf_add(&mpf_mul(x, x, 0, ROUND_FAST), &Mpf::none(), wp, ROUND_FAST),
        wp,
        ROUND_FAST,
    )?;
    mpf_log(&mpf_add(x, &q, wp, ROUND_FAST), prec, rnd)
}

/// `mpf_atanh(x, prec, rnd)`.
pub fn mpf_atanh(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if x.is_special() {
        if x.is_nan() {
            return Ok(x.clone());
        }
        return Err(MpError::ComplexResult);
    }
    if x.man.is_zero() {
        return Ok(x.clone());
    }
    let mag = x.bc + x.exp.clone();
    if mag > 0 {
        if mag == 1 && x.man.is_one() {
            return Ok(if x.sign == 0 { Mpf::inf() } else { Mpf::ninf() });
        }
        return Err(MpError::ComplexResult);
    }
    let mut wp = prec + 15;
    if mag < -8 {
        if mag < -wp {
            return Ok(mpf_perturb(x, x.sign, prec, rnd));
        }
        wp += (-&mag)
            .to_i64()
            .expect("small magnitude bounded by working precision");
    }
    let a = mpf_add(x, &Mpf::one(), wp, ROUND_FAST);
    let b = mpf_sub(&Mpf::one(), x, wp, ROUND_FAST);
    Ok(mpf_shift(
        &mpf_log(&mpf_div(&a, &b, wp, ROUND_FAST)?, prec, rnd)?,
        -1,
    ))
}
