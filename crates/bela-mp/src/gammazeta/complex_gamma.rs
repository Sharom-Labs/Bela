use super::*;

/// `mpc_gamma(z, prec, rnd)`: the gamma function of a complex argument.
pub fn mpc_gamma(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    mpc_gamma_type(z, prec, rnd, 0)
}

/// `mpc_gamma(z, prec, rnd, type)`; `type` as for [`mpf_gamma_type`].
///
/// Results are kept for a while (per thread, within a budget of bits):
/// hypergeometric combinations evaluate the gamma functions of the same
/// parameters at the same precision many times.
pub fn mpc_gamma_type(z: &Mpc, prec: i64, rnd: Rnd, typ: u8) -> MpResult<Mpc> {
    type Key = (Mpc, i64, Rnd, u8);
    #[derive(Default)]
    struct Cache {
        map: HashMap<Key, MpResult<Mpc>>,
        order: std::collections::VecDeque<(Key, u64)>,
        bits: u64,
    }
    // At most this many bits of keys and values are kept.
    const BUDGET: u64 = 1 << 24;
    thread_local! {
        static GAMMA: std::cell::RefCell<Cache> = std::cell::RefCell::new(Cache::default());
    }
    let key = (z.clone(), prec, rnd, typ);
    if let Some(v) = GAMMA.with(|c| c.borrow().map.get(&key).cloned()) {
        return v;
    }
    let v = mpc_gamma_type_uncached(z, prec, rnd, typ);
    // Deferred arithmetic errors must reach every caller, not be hidden in a cache.
    if !crate::mpf::arithmetic_error_pending() {
        let bits = |m: &Mpf| m.man.bits() + 128;
        let size = bits(&z.0) + bits(&z.1) + v.as_ref().map_or(0, |(a, b)| bits(a) + bits(b));
        GAMMA.with(|c| {
            let mut c = c.borrow_mut();
            while c.bits + size > BUDGET {
                let Some((old, n)) = c.order.pop_front() else {
                    return;
                };
                c.map.remove(&old);
                c.bits -= n;
            }
            c.bits += size;
            c.order.push_back((key.clone(), size));
            c.map.insert(key, v.clone());
        });
    }
    v
}

fn mpc_gamma_type_uncached(z: &Mpc, prec: i64, rnd: Rnd, typ: u8) -> MpResult<Mpc> {
    let (a0, b0) = z;
    if b0.is_zero() {
        // Imaginary part on negative half-axis for log-gamma function
        if typ == 3 && a0.sign == 1 {
            let re = mpf_gamma_type(a0, prec, rnd, 3)?;
            let n = if a0.exp.clone() < 0 {
                shr(&-a0.man.clone(), -a0.exp.clone())
            } else {
                return Err(MpError::Value("negative shift count"));
            };
            let im = mpf_mul_int(&mpf_pi(prec + 10, ROUND_FAST), &n, prec, rnd);
            return Ok((re, im));
        }
        return Ok((mpf_gamma_type(a0, prec, rnd, typ)?, Mpf::zero()));
    }
    // Some kind of complex inf/nan
    if a0.is_special() || b0.is_special() {
        return Ok((Mpf::nan(), Mpf::nan()));
    }
    // Initial working precision
    let mut wp = prec + 20;
    let amag = a0.exp.clone() + a0.bc;
    let bmag = b0.exp.clone() + b0.bc;
    let mag = if !a0.man.is_zero() {
        amag.clone().max(bmag.clone())
    } else {
        bmag.clone()
    };

    // Close to 0
    if mag < -8 {
        if mag < -wp {
            // 1/gamma(z) = z + euler*z^2 + O(z^3)
            let v = mpc_add(
                z,
                &mpc_mul_mpf(
                    &mpc_mul(z, z, wp, ROUND_FAST),
                    &mpf_euler(wp, ROUND_FAST),
                    wp,
                    ROUND_FAST,
                ),
                wp,
                ROUND_FAST,
            );
            return match typ {
                0 => mpc_reciprocal(&v, prec, rnd),
                1 => mpc_div(z, &v, prec, rnd),
                2 => Ok(mpc_pos(&v, prec, rnd)),
                _ => mpc_log(&mpc_reciprocal(&v, prec, ROUND_FAST)?, prec, rnd),
            };
        } else if typ != 1 {
            wp += crate::mpf::precision(&-&mag.clone())?;
        }
    }

    // Huge log-gamma values, before converting to fixed point
    if typ == 3 && mag > wp && (a0.sign == 0 || bmag >= amag.clone()) {
        return Ok(mpc_sub(
            &mpc_mul(z, &mpc_log(z, wp, ROUND_FAST)?, wp, ROUND_FAST),
            z,
            prec,
            rnd,
        ));
    }

    // From now on, we assume having a gamma function
    if typ == 1 {
        return mpc_gamma_type(
            &(mpf_add(a0, &Mpf::one(), 0, ROUND_FAST), b0.clone()),
            prec,
            rnd,
            0,
        );
    }

    let an = to_int(a0, None)?.abs();
    let bn = to_int(b0, None)?.abs();
    let absn = an.clone().max(bn.clone());
    let gamma_size = &absn * int(mag.clone());
    if typ != 3 {
        wp += bitcount(&gamma_size);
    }

    // Reflect to the right half-plane.
    let need_reflection = a0.sign == 1;
    let zorig = z;
    let mut z = z.clone();
    if need_reflection {
        z = mpc_neg(&z, 0, ROUND_FAST);
    }
    let mut a = z.0.clone();
    let b = z.1.clone();

    // Imaginary part very small compared to real one?
    let mut yfinal: Option<Mpc> = None;
    let mut balance_prec = 0;
    if bmag < -10 {
        // Check z ~= 1 and z ~= 2 for loggamma
        if typ == 3 {
            let zsub1 = mpc_sub_mpf(&z, &Mpf::one(), 0, ROUND_FAST);
            let cancel1 = if zsub1.0.is_zero() {
                -&bmag
            } else {
                -(zsub1.0.exp.clone() + zsub1.0.bc).max(bmag.clone())
            };
            if cancel1 > wp {
                let pi = mpf_pi(wp, ROUND_FAST);
                let x = mpc_mul_mpf(&zsub1, &pi, wp, ROUND_FAST);
                let x = mpc_mul(&x, &x, wp, ROUND_FAST);
                let x = mpc_div_mpf(&x, &from_int(12, 0, ROUND_FAST), wp, ROUND_FAST)?;
                let y = mpc_mul_mpf(
                    &zsub1,
                    &mpf_neg(&mpf_euler(wp, ROUND_FAST), 0, ROUND_FAST),
                    wp,
                    ROUND_FAST,
                );
                let yf = mpc_add(&x, &y, wp, ROUND_FAST);
                if !need_reflection {
                    return Ok(mpc_pos(&yf, prec, rnd));
                }
                yfinal = Some(yf);
            } else if cancel1 > 0 {
                wp += crate::mpf::precision(&cancel1)?;
            }
            let zsub2 = mpc_sub_mpf(&z, &Mpf::two(), 0, ROUND_FAST);
            let cancel2 = if zsub2.0.is_zero() {
                -&bmag
            } else {
                -(zsub2.0.exp.clone() + zsub2.0.bc).max(bmag.clone())
            };
            if cancel2 > wp {
                let pi = mpf_pi(wp, ROUND_FAST);
                let t = mpf_sub(
                    &mpf_mul(&pi, &pi, 0, ROUND_FAST),
                    &from_int(6, 0, ROUND_FAST),
                    0,
                    ROUND_FAST,
                );
                let x = mpc_mul_mpf(&mpc_mul(&zsub2, &zsub2, wp, ROUND_FAST), &t, wp, ROUND_FAST);
                let x = mpc_div_mpf(&x, &from_int(12, 0, ROUND_FAST), wp, ROUND_FAST)?;
                let y = mpc_mul_mpf(
                    &zsub2,
                    &mpf_sub(&Mpf::one(), &mpf_euler(wp, ROUND_FAST), 0, ROUND_FAST),
                    wp,
                    ROUND_FAST,
                );
                let yf = mpc_add(&x, &y, wp, ROUND_FAST);
                if !need_reflection {
                    return Ok(mpc_pos(&yf, prec, rnd));
                }
                yfinal = Some(yf);
            } else if cancel2 > 0 {
                wp += crate::mpf::precision(&cancel2)?;
            }
        }
        if bmag < -wp {
            // Compute directly from the real gamma function.
            let pp = 2 * (wp + 10);
            let aabs = mpf_abs(&a, 0, ROUND_FAST);
            let eps = mpf_shift(&Mpf::one(), amag.clone() - wp);
            let x1 = mpf_gamma_type(&aabs, pp, Rnd::Down, typ)?;
            let x2 = mpf_gamma_type(&mpf_add(&aabs, &eps, 0, ROUND_FAST), pp, Rnd::Down, typ)?;
            let xprime = mpf_div(&mpf_sub(&x2, &x1, pp, ROUND_FAST), &eps, pp, ROUND_FAST)?;
            let y = mpf_mul(&b, &xprime, prec, rnd);
            let yf = (x1, y);
            if !need_reflection {
                return Ok(mpc_pos(&yf, prec, rnd));
            }
            yfinal = Some(yf);
        } else {
            balance_prec += crate::mpf::precision(&-bmag.clone())?;
        }
    }

    wp += balance_prec;
    let n_for_stirling = (GAMMA_STIRLING_BETA * wp as f64) as i64;

    let mut afix = to_fixed(&a, wp);
    let bfix = to_fixed(&b, wp);

    let mut r: Option<Mpc> = None;
    let mut y = mpc_zero();
    if yfinal.is_none() {
        let zprered = z.clone();
        // Argument reduction
        if absn < int(n_for_stirling) {
            let anf = an.to_f64().unwrap();
            let rad = (int(1) + int(n_for_stirling) * int(n_for_stirling) - &bn * &bn)
                .to_f64()
                .unwrap();
            let d = (rad.powf(0.5) - anf) as i64;
            let one = shl(&Int::one(), wp);
            let mut rre = one.clone();
            let mut rim = Int::zero();
            for _ in 0..d {
                let nre = shr(&(&afix * &rre - &bfix * &rim), wp);
                let nim = shr(&(&afix * &rim + &bfix * &rre), wp);
                rre = nre;
                rim = nim;
                afix += &one;
            }
            r = Some((
                from_man_exp(rre, -wp, 0, ROUND_FAST),
                from_man_exp(rim, -wp, 0, ROUND_FAST),
            ));
            a = from_man_exp(afix.clone(), -wp, 0, ROUND_FAST);
            z = (a.clone(), b.clone());
        }

        let (mut yre, mut yim) = complex_stirling_series(&afix, &bfix, wp);
        // (z-1/2)*log(z) + S
        let (lre, lim) = mpc_log(&z, wp, ROUND_FAST)?;
        let lre = to_fixed(&lre, wp);
        let lim = to_fixed(&lim, wp);
        yre = shr(&(&lre * &afix - &lim * &bfix), wp) - shr(&lre, 1) + yre;
        yim = shr(&(&lre * &bfix + &lim * &afix), wp) - shr(&lim, 1) + yim;
        y = (
            from_man_exp(yre, -wp, 0, ROUND_FAST),
            from_man_exp(yim, -wp, 0, ROUND_FAST),
        );

        if let (Some(rr), true) = (&r, typ == 3) {
            // If re(z) > 0 and abs(z) <= 4, the branches of loggamma(z)
            // and log(gamma(z)) coincide. Otherwise, use the zeroth order
            // Stirling expansion to compute the correct imaginary part.
            y = mpc_sub(&y, &mpc_log(rr, wp, ROUND_FAST)?, wp, ROUND_FAST);
            let zfa = to_float(&zprered.0, ROUND_FAST);
            let zfb = to_float(&zprered.1, ROUND_FAST);
            let zfabs = zfa.hypot(zfb);
            let yfb = to_float(&y.1, ROUND_FAST);
            let u = zfb.atan2(zfa);
            let gi = if zfabs <= 0.5 {
                0.577216 * zfb - u
            } else {
                -zfb - 0.5 * u + zfa * u + zfb * zfabs.ln()
            };
            let n = ((gi - yfb) / (2.0 * std::f64::consts::PI) + 0.5).floor() as i64;
            y = (
                y.0,
                mpf_add(
                    &y.1,
                    &mpf_mul_int(&mpf_pi(wp, ROUND_FAST), &int(2 * n), wp, ROUND_FAST),
                    wp,
                    ROUND_FAST,
                ),
            );
        }
    }

    if need_reflection {
        if typ == 0 || typ == 2 {
            let mut aa = mpc_mul(&mpc_sin_pi(zorig, wp, ROUND_FAST), zorig, wp, ROUND_FAST);
            let mut bb = (mpf_neg(&mpf_pi(wp, ROUND_FAST), 0, ROUND_FAST), Mpf::zero());
            if let Some(yf) = &yfinal {
                if typ == 2 {
                    aa = mpc_div(&aa, yf, wp, ROUND_FAST)?;
                } else {
                    aa = mpc_mul(&aa, yf, wp, ROUND_FAST);
                }
            } else {
                aa = mpc_mul(&aa, &mpc_exp(&y, wp, ROUND_FAST), wp, ROUND_FAST);
            }
            if let Some(rr) = &r {
                bb = mpc_mul(&bb, rr, wp, ROUND_FAST);
            }
            if typ == 0 {
                return mpc_div(&bb, &aa, prec, rnd);
            }
            return mpc_div(&aa, &bb, prec, rnd);
        }
        // Reflection formula for the log-gamma function with correct branch
        let mut s1 = mpc_neg(yfinal.as_ref().unwrap_or(&y), 0, ROUND_FAST);
        // s -= log(-z)
        s1 = mpc_sub(
            &s1,
            &mpc_log(&mpc_neg(zorig, 0, ROUND_FAST), wp, ROUND_FAST)?,
            wp,
            ROUND_FAST,
        );
        // floor(re(z))
        let rezfloor = mpf_floor(&zorig.0, 0, ROUND_FAST);
        let imzsign = mpf_sign(&zorig.1);
        let pi = mpf_pi(wp, ROUND_FAST);
        let t = mpf_mul(&pi, &rezfloor, 0, ROUND_FAST);
        let t = mpf_mul_int(&t, &int(imzsign as i64), wp, ROUND_FAST);
        s1 = (s1.0, mpf_add(&s1.1, &t, wp, ROUND_FAST));
        s1 = mpc_add_mpf(&s1, &mpf_log(&pi, wp, ROUND_FAST)?, wp, ROUND_FAST);
        let t = mpc_sin_pi(
            &mpc_sub_mpf(zorig, &rezfloor, 0, ROUND_FAST),
            wp,
            ROUND_FAST,
        );
        let t = mpc_log(&t, wp, ROUND_FAST)?;
        s1 = mpc_sub(&s1, &t, wp, ROUND_FAST);
        if imzsign == 0 {
            let t = mpf_mul(&pi, &mpf_floor(&rezfloor, 0, ROUND_FAST), wp, ROUND_FAST);
            s1 = (s1.0.clone(), mpf_sub(&s1.1, &t, wp, ROUND_FAST));
        }
        Ok(mpc_pos(&s1, prec, rnd))
    } else {
        match typ {
            0 => {
                if let Some(rr) = &r {
                    return mpc_div(&mpc_exp(&y, wp, ROUND_FAST), rr, prec, rnd);
                }
                Ok(mpc_exp(&y, prec, rnd))
            }
            2 => {
                if let Some(rr) = &r {
                    return mpc_div(rr, &mpc_exp(&y, wp, ROUND_FAST), prec, rnd);
                }
                Ok(mpc_exp(&mpc_neg(&y, 0, ROUND_FAST), prec, rnd))
            }
            _ => Ok(mpc_pos(&y, prec, rnd)),
        }
    }
}
