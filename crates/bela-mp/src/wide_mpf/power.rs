/// `mpf_mod(s, t, prec, rnd)`: the remainder with the sign of `t`.
pub fn mpf_mod(s: &Mpf, t: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if s.is_special() || t.is_special() {
        return Ok(Mpf::nan());
    }
    if s.sign == t.sign && t.exp.clone() > s.exp.clone() + s.bc {
        return Ok(s.clone());
    }
    if t.man.is_one() && s.exp.clone() > t.exp.clone() + t.bc {
        return Ok(Mpf::zero());
    }
    if t.man.is_zero() {
        // Python's integer % 0
        return Err(MpError::ZeroDivision);
    }
    let base = s.exp.clone().min(t.exp.clone());
    let sman = if s.sign == 1 {
        -s.man.clone()
    } else {
        s.man.clone()
    };
    let tman = if t.sign == 1 {
        -t.man.clone()
    } else {
        t.man.clone()
    };
    let man =
        left_shift(&sman, &(&s.exp - &base))?.mod_floor(&left_shift(&tman, &(&t.exp - &base))?);
    let (sign, man) = if !man.is_negative() {
        (0, man)
    } else {
        (1, -man)
    };
    let bc = bitcount(&man);
    Ok(normalize(sign, man, base, bc, prec, rnd))
}

fn reciprocal_rnd(rnd: Rnd) -> Rnd {
    match rnd {
        Rnd::Down => Rnd::Up,
        Rnd::Up => Rnd::Down,
        Rnd::Floor => Rnd::Ceiling,
        Rnd::Ceiling => Rnd::Floor,
        Rnd::Nearest => Rnd::Nearest,
    }
}

/// `negative_rnd[rnd]`: the rounding of `-x` that rounds `x` as `rnd`.
pub fn negative_rnd(rnd: Rnd) -> Rnd {
    match rnd {
        Rnd::Floor => Rnd::Ceiling,
        Rnd::Ceiling => Rnd::Floor,
        r => r,
    }
}

/// `mpf_pow_int(s, n, prec, rnd)`: `s**n` for an integer `n`.
pub fn mpf_pow_int(s: &Mpf, n: &Int, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if s.is_special() {
        if s.is_inf() {
            if n.is_positive() {
                return Ok(s.clone());
            }
            if n.is_zero() {
                return Ok(Mpf::nan());
            }
            return Ok(Mpf::zero());
        }
        if s.is_ninf() {
            if n.is_positive() {
                return Ok(if n.is_odd() { Mpf::ninf() } else { Mpf::inf() });
            }
            if n.is_zero() {
                return Ok(Mpf::nan());
            }
            return Ok(Mpf::zero());
        }
        return Ok(Mpf::nan());
    }
    if n.is_zero() {
        return Ok(Mpf::one());
    }
    if n.is_one() {
        return Ok(mpf_pos(s, prec, rnd));
    }
    if *n == Int::from(2) {
        if s.man.is_zero() {
            return Ok(Mpf::zero());
        }
        let man = &s.man * &s.man;
        if man.is_one() {
            return Ok(Mpf::new(0, Int::one(), &s.exp + &s.exp, 1));
        }
        let bc = bitcount(&man);
        return Ok(normalize1(0, man, &s.exp + &s.exp, bc, prec, rnd));
    }
    if *n == Int::from(-1) {
        return mpf_div(&Mpf::one(), s, prec, rnd);
    }
    if n.is_negative() {
        let inverse = mpf_pow_int(s, &-n.clone(), prec + 5, reciprocal_rnd(rnd))?;
        return mpf_div(&Mpf::one(), &inverse, prec, rnd);
    }
    let result_sign = s.sign & u8::from(n.is_odd());
    if s.man.is_one() {
        let e = Int::from(s.exp.clone()) * n;
        return Ok(Mpf::new(result_sign, Int::one(), e, 1));
    }
    if s.man.is_zero() {
        // `bc*n < 1000` holds for any `n`: `man **= n` is zero.
        return Ok(normalize1(
            result_sign,
            Int::zero(),
            Exponent::ZERO,
            0,
            prec,
            rnd,
        ));
    }
    if let Some(nn) = n.to_i64() {
        if s.bc.checked_mul(nn).is_some_and(|v| v < 1000) {
            let man = num_traits::pow::Pow::pow(&s.man, u64::try_from(nn).expect("positive exponent"));
            let bc = bitcount(&man);
            let e = &s.exp * nn;
            return Ok(normalize1(result_sign, man, e, bc, prec, rnd));
        }
    }
    let rounds_down = rnd == Rnd::Nearest || shifts_down(rnd, result_sign);
    let workprec = prec + 4 * bitcount(n) + 4;
    let (mut pm, mut pe, mut pbc) = (Int::one(), Exponent::ZERO, 1i64);
    let (mut man, mut exp) = (s.man.clone(), s.exp.clone());
    // The integer exponent need not fit a machine integer: near-unit bases
    // can have perfectly ordinary results even for powers above 2**64.
    // Read its bits directly, preserving mpmath's multiplication order.
    for bit in 0..n.bits() {
        if n.bit(bit) {
            pm = &pm * &man;
            pe += &exp;
            pbc = bitcount(&pm);
            if pbc > workprec {
                pm = if rounds_down {
                    shr(&pm, pbc - workprec)
                } else {
                    shr_ceil(&pm, pbc - workprec)
                };
                pe += pbc - workprec;
                pbc = workprec;
            }
            if bit + 1 == n.bits() {
                break;
            }
        }
        man = &man * &man;
        exp = &exp + &exp;
        let bc = bitcount(&man);
        if bc > workprec {
            man = if rounds_down {
                shr(&man, bc - workprec)
            } else {
                shr_ceil(&man, bc - workprec)
            };
            exp += bc - workprec;
        }
    }
    Ok(normalize(result_sign, pm, pe, pbc, prec, rnd))
}

/// `mpf_perturb(x, eps_sign, prec, rnd)`.
pub fn mpf_perturb(x: &Mpf, eps_sign: u8, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if rnd == Rnd::Nearest {
        return Ok(mpf_pos(x, prec, rnd));
    }
    let eps = Mpf::new(eps_sign, Int::one(), x.exp.clone() + x.bc - prec - 1, 1);
    let away = if x.sign == 1 {
        matches!(rnd, Rnd::Down | Rnd::Ceiling) ^ (eps_sign == 1)
    } else {
        matches!(rnd, Rnd::Up | Rnd::Ceiling) ^ (eps_sign == 1)
    };
    if away {
        mpf_add(x, &eps, prec, rnd)
    } else {
        Ok(mpf_pos(x, prec, rnd))
    }
}
