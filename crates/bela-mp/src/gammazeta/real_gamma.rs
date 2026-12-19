use super::*;

/// `mpf_gamma(x, prec, rnd)`: the gamma function.
pub fn mpf_gamma(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    mpf_gamma_type(x, prec, rnd, 0)
}

/// `mpf_gamma(x, prec, rnd, type)`: `type` 0 is `gamma(x)`, 1 is `x!`,
/// 2 is `1/gamma(x)` and 3 is `log(|gamma(x)|)`.
pub fn mpf_gamma_type(x: &Mpf, prec: i64, rnd: Rnd, typ: u8) -> MpResult<Mpf> {
    let (sign, man, exp, bc) = (x.sign, &x.man, x.exp.clone(), x.bc);
    // Special values
    if man.is_zero() {
        if x.is_zero() {
            if typ == 1 {
                return Ok(Mpf::one());
            }
            if typ == 2 {
                return Ok(Mpf::zero());
            }
            return Err(POLE);
        }
        if x.is_inf() {
            if typ == 2 {
                return Ok(Mpf::zero());
            }
            return Ok(Mpf::inf());
        }
        return Ok(Mpf::nan());
    }
    // Log gamma of huge numbers, before converting to fixed point
    if typ == 3 {
        let wp = prec + 20;
        if exp.clone() + bc > wp && sign == 0 {
            return Ok(mpf_sub(
                &mpf_mul(x, &mpf_log(x, wp, ROUND_FAST)?, wp, ROUND_FAST),
                x,
                prec,
                rnd,
            ));
        }
    }
    // Special-case small integers
    let is_integer = exp >= 0;
    let n: Int;
    if is_integer {
        // Poles
        if sign == 1 {
            if typ == 2 {
                return Ok(Mpf::zero());
            }
            return Err(POLE);
        }
        // This shift is part of gamma's argument validation. Propagate its
        // concrete failure rather than substituting zero and entering the
        // small-factorial branch with n-1 == -1.
        n = crate::int::try_shl(man, exp.clone())?;
        if n < int(SMALL_FACTORIAL_CACHE_SIZE) {
            let ni = i64_of(&n);
            match typ {
                0 => return Ok(mpf_pos(&small_factorial(ni - 1), prec, rnd)),
                1 => return Ok(mpf_pos(&small_factorial(ni), prec, rnd)),
                2 => return mpf_div(&Mpf::one(), &small_factorial(ni - 1), prec, rnd),
                _ => return mpf_log(&small_factorial(ni - 1), prec, rnd),
            }
        }
    } else {
        // floor(abs(x))
        n = shr(man, -exp.clone());
    }

    // Estimate size and precision: log(gamma(|x|),2) ~ x*log(x,2)
    let mag = exp.clone() + bc;
    let gamma_size = &n * int(mag.clone());
    let mut wp = if typ == 3 {
        prec + 20
    } else {
        prec + bitcount(&gamma_size) + 20
    };

    // Very close to 0, pole
    if mag < -wp {
        return match typ {
            0 => Ok(mpf_sub(
                &mpf_div(&Mpf::one(), x, wp, ROUND_FAST)?,
                &mpf_shift(&Mpf::one(), -wp),
                prec,
                rnd,
            )),
            1 => Ok(mpf_sub(&Mpf::one(), x, prec, rnd)),
            2 => Ok(mpf_add(
                x,
                &mpf_shift(&Mpf::one(), mag.clone() - wp),
                prec,
                rnd,
            )),
            _ => Ok(mpf_neg(
                &mpf_log(&mpf_abs(x, 0, ROUND_FAST), prec, rnd)?,
                0,
                ROUND_FAST,
            )),
        };
    }

    // From now on, we assume having a gamma function
    if typ == 1 {
        return mpf_gamma_type(&mpf_add(x, &Mpf::one(), 0, ROUND_FAST), prec, rnd, 0);
    }

    // Integers too large for the cache but cheap exactly, and half-integers
    if exp >= -1 {
        let ten_wp = int(10 * wp);
        if is_integer && gamma_size < ten_wp {
            let f = ifac(i64_of(&n) as u64 - 1);
            match typ {
                0 => return Ok(from_int(f, prec, rnd)),
                2 => return from_rational(&Int::one(), &f, prec, rnd),
                _ => return mpf_log(&from_int(f, 0, ROUND_FAST), prec, rnd),
            }
        }
        // half-integer
        if n < int(100) || gamma_size < ten_wp {
            let ni = i64_of(&n);
            if sign == 1 {
                let w = sqrtpi_fixed(wp);
                let f2 = ifac2((2 * ni + 1) as u64);
                let f = if ni % 2 == 1 { f2 } else { -f2 };
                match typ {
                    0 => return Ok(mpf_shift(&from_rational(&w, &f, prec, rnd)?, -wp + ni + 1)),
                    2 => return Ok(mpf_shift(&from_rational(&f, &w, prec, rnd)?, wp - ni - 1)),
                    _ => {
                        return mpf_log(
                            &mpf_shift(&from_rational(&w, &f.abs(), prec, rnd)?, -wp + ni + 1),
                            prec,
                            rnd,
                        );
                    }
                }
            } else if ni == 0 {
                match typ {
                    0 => return Ok(mpf_sqrtpi(prec, rnd)),
                    2 => return mpf_div(&Mpf::one(), &mpf_sqrtpi(wp, ROUND_FAST), prec, rnd),
                    _ => return mpf_log(&mpf_sqrtpi(wp, ROUND_FAST), prec, rnd),
                }
            } else {
                let w = sqrtpi_fixed(wp);
                let w = from_man_exp(w * ifac2((2 * ni - 1) as u64), -wp - ni, 0, ROUND_FAST);
                match typ {
                    0 => return Ok(mpf_pos(&w, prec, rnd)),
                    2 => return mpf_div(&Mpf::one(), &w, prec, rnd),
                    _ => return mpf_log(&mpf_abs(&w, 0, ROUND_FAST), prec, rnd),
                }
            }
        }
    }

    // Convert to fixed point
    let fixed = |wp: i64| {
        let offset = exp.clone() + wp;
        if offset >= 0 {
            shl(man, offset)
        } else {
            shr(man, -offset)
        }
    };
    let mut absxman = fixed(wp);

    // For log gamma, accurate evaluation for x = 1+eps and 2+eps
    if typ == 3 && sign == 0 {
        let one = shl(&Int::one(), wp);
        let one_dist = (&absxman - &one).abs();
        let two_dist = (&absxman - shl(&one, 1)).abs();
        let cancellation = wp - bitcount(&one_dist.min(two_dist));
        if cancellation > 10 {
            let xsub1 = mpf_sub(&Mpf::one(), x, 0, ROUND_FAST);
            let xsub2 = mpf_sub(&Mpf::two(), x, 0, ROUND_FAST);
            let xsub1mag = xsub1.exp.clone() + xsub1.bc;
            let xsub2mag = xsub2.exp.clone() + xsub2.bc;
            if xsub1mag < -wp {
                return Ok(mpf_mul(
                    &mpf_euler(wp, ROUND_FAST),
                    &mpf_sub(&Mpf::one(), x, 0, ROUND_FAST),
                    prec,
                    rnd,
                ));
            }
            if xsub2mag < -wp {
                return Ok(mpf_mul(
                    &mpf_sub(&Mpf::one(), &mpf_euler(wp, ROUND_FAST), 0, ROUND_FAST),
                    &mpf_sub(x, &Mpf::two(), 0, ROUND_FAST),
                    prec,
                    rnd,
                ));
            }
            // Proceed but increase precision
            wp += crate::mpf::precision(&(-xsub1mag).max(-xsub2mag))?;
            absxman = fixed(wp);
        }
    }

    // Use Taylor series if appropriate
    let n_for_stirling = (GAMMA_STIRLING_BETA * wp as f64) as i64;
    if n < int(100.max(n_for_stirling)) && wp < MAX_GAMMA_TAYLOR_PREC {
        if sign == 1 {
            absxman = -absxman;
        }
        return gamma_fixed_taylor(x, absxman, wp, prec, rnd, typ);
    }

    // Use Stirling's series
    let xorig = x;
    // Argument reduction
    let mut r = Int::zero();
    let xabs = if n < int(n_for_stirling) {
        let one = shl(&Int::one(), wp);
        r = one.clone();
        let d = n_for_stirling - i64_of(&n);
        for _ in 0..d {
            r = shr(&(&r * &absxman), wp);
            absxman += &one;
        }
        from_man_exp(absxman.clone(), -wp, 0, ROUND_FAST)
    } else {
        mpf_abs(x, 0, ROUND_FAST)
    };

    // Asymptotic series
    let mut y = real_stirling_series(&absxman, wp);
    let u = to_fixed(&mpf_log(&xabs, wp, ROUND_FAST)?, wp);
    let u = shr(&((&absxman - shl(&Int::one(), wp - 1)) * u), wp);
    y += u;
    let w = from_man_exp(y, -wp, 0, ROUND_FAST);
    let has_r = !r.is_zero();
    let rf = || from_man_exp(r.clone(), -wp, 0, ROUND_FAST);

    // Compute final value
    if sign == 1 {
        // Reflection formula
        let a = mpf_mul(&mpf_sin_pi(xorig, wp, ROUND_FAST), xorig, wp, ROUND_FAST);
        let mut b = mpf_neg(&mpf_pi(wp, ROUND_FAST), 0, ROUND_FAST);
        if typ == 0 || typ == 2 {
            let a = mpf_mul(&a, &mpf_exp(&w, wp, ROUND_FAST), 0, ROUND_FAST);
            if has_r {
                b = mpf_mul(&b, &rf(), wp, ROUND_FAST);
            }
            if typ == 0 {
                return mpf_div(&b, &a, prec, rnd);
            }
            return mpf_div(&a, &b, prec, rnd);
        }
        if has_r {
            b = mpf_mul(&b, &rf(), wp, ROUND_FAST);
        }
        let a = mpf_add(
            &mpf_log(&mpf_abs(&a, 0, ROUND_FAST), wp, ROUND_FAST)?,
            &w,
            wp,
            ROUND_FAST,
        );
        Ok(mpf_sub(
            &mpf_log(&mpf_abs(&b, 0, ROUND_FAST), wp, ROUND_FAST)?,
            &a,
            prec,
            rnd,
        ))
    } else {
        match typ {
            0 => {
                if has_r {
                    return mpf_div(&mpf_exp(&w, wp, ROUND_FAST), &rf(), prec, rnd);
                }
                Ok(mpf_exp(&w, prec, rnd))
            }
            2 => {
                if has_r {
                    return mpf_div(&rf(), &mpf_exp(&w, wp, ROUND_FAST), prec, rnd);
                }
                Ok(mpf_exp(&mpf_neg(&w, 0, ROUND_FAST), prec, rnd))
            }
            _ => {
                if has_r {
                    return Ok(mpf_sub(&w, &mpf_log(&rf(), wp, ROUND_FAST)?, prec, rnd));
                }
                Ok(mpf_pos(&w, prec, rnd))
            }
        }
    }
}
