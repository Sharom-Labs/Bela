// Conversions

/// `from_man_exp(man, exp, prec, rnd)`; `prec == 0` stores it exactly.
pub fn from_man_exp(man: Int, exp: impl Into<Exponent>, prec: i64, rnd: Rnd) -> Mpf {
    let exp: Exponent = exp.into();
    let (sign, man) = if man.is_negative() {
        (1, -man)
    } else {
        (0, man)
    };
    let bc = bitcount(&man);
    if prec == 0 {
        if man.is_zero() {
            return Mpf::zero();
        }
        return strip(sign, man, exp, bc);
    }
    normalize(sign, man, exp, bc, prec, rnd)
}

/// `from_int(n, prec, rnd)`.
pub fn from_int(n: impl Into<Int>, prec: i64, rnd: Rnd) -> Mpf {
    from_man_exp(n.into(), 0, prec, rnd)
}

/// `to_int(s, rnd)`: `None` rounds toward zero, like `int(float)`.
pub fn to_int(s: &Mpf, rnd: Option<Rnd>) -> MpResult<Int> {
    if s.is_special() {
        return Err(MpError::Value("cannot convert inf or nan to int"));
    }
    let man = if s.sign == 1 {
        -s.man.clone()
    } else {
        s.man.clone()
    };
    if s.exp.clone() >= 0 {
        return left_shift(&man, &s.exp);
    }
    Ok(match rnd {
        None => {
            if s.sign == 1 {
                -right_shift(&s.man, &-&s.exp)
            } else {
                right_shift(&s.man, &-&s.exp)
            }
        }
        Some(r) => {
            if -&s.exp > s.bc + 1 {
                match r {
                    Rnd::Floor if s.sign == 1 => -Int::one(),
                    Rnd::Ceiling if s.sign == 0 => Int::one(),
                    Rnd::Up if !s.man.is_zero() => {
                        if s.sign == 1 {
                            -Int::one()
                        } else {
                            Int::one()
                        }
                    }
                    _ => Int::zero(),
                }
            } else {
                round_int(&man, (-&s.exp).to_i64().expect("bounded by mantissa"), r)
            }
        }
    })
}

/// `round_int(x, n, rnd)`: the integer `x` divided by `2**n`, rounded.
pub fn round_int(x: &Int, n: i64, rnd: Rnd) -> Int {
    match rnd {
        Rnd::Nearest => {
            if !x.is_negative() {
                let t = shr(x, n - 1);
                let mask = (Int::one() << usize::try_from(n - 1).expect("rounding shift fits usize")) - 1;
                if t.is_odd() && ((&t & Int::from(2)) != Int::zero() || !(x & &mask).is_zero()) {
                    shr(&t, 1) + 1
                } else {
                    shr(&t, 1)
                }
            } else {
                -round_int(&-x, n, rnd)
            }
        }
        Rnd::Floor => shr(x, n),
        Rnd::Ceiling => shr_ceil(x, n),
        Rnd::Down => {
            if !x.is_negative() {
                shr(x, n)
            } else {
                shr_ceil(x, n)
            }
        }
        Rnd::Up => {
            if !x.is_negative() {
                shr_ceil(x, n)
            } else {
                shr(x, n)
            }
        }
    }
}

/// `mpf_round_int(s, rnd)`.
pub fn mpf_round_int(s: &Mpf, rnd: Rnd) -> Mpf {
    if s.is_special() || s.exp.clone() >= 0 {
        return s.clone();
    }
    let mag = s.exp.clone() + s.bc;
    if mag < 1 {
        return match rnd {
            Rnd::Ceiling => {
                if s.sign == 1 {
                    Mpf::zero()
                } else {
                    Mpf::one()
                }
            }
            Rnd::Floor => {
                if s.sign == 1 {
                    Mpf::none()
                } else {
                    Mpf::zero()
                }
            }
            Rnd::Nearest => {
                if mag < 0 || s.man.is_one() {
                    Mpf::zero()
                } else if s.sign == 1 {
                    Mpf::none()
                } else {
                    Mpf::one()
                }
            }
            _ => unimplemented!("mpf_round_int with this rounding"),
        };
    }
    mpf_pos(
        s,
        mag.to_i64()
            .expect("positive magnitude bounded by mantissa"),
        rnd,
    )
}

pub fn mpf_floor(s: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    let v = mpf_round_int(s, Rnd::Floor);
    if prec != 0 { mpf_pos(&v, prec, rnd) } else { v }
}

pub fn mpf_ceil(s: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    let v = mpf_round_int(s, Rnd::Ceiling);
    if prec != 0 { mpf_pos(&v, prec, rnd) } else { v }
}

pub fn mpf_nint(s: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    let v = mpf_round_int(s, Rnd::Nearest);
    if prec != 0 { mpf_pos(&v, prec, rnd) } else { v }
}

pub fn mpf_frac(s: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    mpf_sub(s, &mpf_floor(s, 0, ROUND_FAST), prec, rnd)
}

/// `from_float(x, prec, rnd)`.
pub fn from_float(x: f64, prec: i64, rnd: Rnd) -> Mpf {
    if x.is_nan() {
        return Mpf::nan();
    }
    if x == f64::INFINITY {
        return Mpf::inf();
    }
    if x == f64::NEG_INFINITY {
        return Mpf::ninf();
    }
    let (m, e) = frexp(x);
    // int(m*(1<<53)) is exact.
    from_man_exp(
        Int::from((m * (1u64 << 53) as f64) as i64),
        e - 53,
        prec,
        rnd,
    )
}

/// C's `frexp`: `x = m * 2**e` with `0.5 <= |m| < 1`.
pub fn frexp(x: f64) -> (f64, i64) {
    if x == 0.0 || !x.is_finite() {
        return (x, 0);
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64;
    if exp == 0 {
        // subnormal: scale up first
        let (m, e) = frexp(x * 2f64.powi(64));
        return (m, e - 64);
    }
    let m = f64::from_bits((bits & !(0x7ffu64 << 52)) | (1022u64 << 52));
    (m, exp - 1022)
}

/// C's `ldexp(m, e)` for an integer-valued `m` with at most 53 bits: one
/// rounding, at the end, as the C function rounds.
pub fn ldexp(m: f64, e: i64) -> f64 {
    if m == 0.0 || !m.is_finite() {
        return m;
    }
    let mut x = m;
    let mut e = e;
    // Scale in steps that stay exact while the result is normal.
    while e > 1000 {
        x *= 2f64.powi(1000);
        e -= 1000;
        if x.is_infinite() {
            return x;
        }
    }
    while e < -1000 {
        // Stop before the result leaves the normal range, then do the
        // final (possibly rounding) step at once.
        let (_, xe) = frexp(x);
        if xe + e >= -1021 {
            break;
        }
        if xe - 1000 < -1021 {
            break;
        }
        x *= 2f64.powi(-1000);
        e += 1000;
    }
    if e < -1074 - 64 {
        // Below the smallest subnormal by far: split once more exactly.
        let (_, xe) = frexp(x);
        let step = (-1021 - xe).max(e);
        x *= pow2(step);
        e -= step;
        return x * pow2(e);
    }
    x * pow2(e)
}

/// An exact power of two (possibly subnormal) for `-1074 <= e <= 1023`,
/// computed in at most two exact steps outside that range.
fn pow2(e: i64) -> f64 {
    if (-1022..=1023).contains(&e) {
        f64::from_bits(((e + 1023) as u64) << 52)
    } else if (-1074..-1022).contains(&e) {
        f64::from_bits(1u64 << (e + 1074))
    } else if e > 1023 {
        f64::INFINITY
    } else {
        0.0
    }
}

/// `to_float(s, strict, rnd)`.
pub fn to_float(s: &Mpf, rnd: Rnd) -> f64 {
    if s.man.is_zero() {
        if *s == Mpf::zero() {
            return 0.0;
        }
        if s.is_inf() {
            return f64::INFINITY;
        }
        if s.is_ninf() {
            return f64::NEG_INFINITY;
        }
        return f64::NAN;
    }
    let s = if s.bc > 53 {
        normalize1(s.sign, s.man.clone(), s.exp.clone(), s.bc, 53, rnd)
    } else {
        s.clone()
    };
    let m = s.man.to_f64().unwrap();
    let v = ldexp(
        m,
        s.exp.to_i64().unwrap_or(if s.exp.is_negative() {
            i64::MIN
        } else {
            i64::MAX
        }),
    );
    if s.sign == 1 { -v } else { v }
}

/// `from_rational(p, q, prec, rnd)`.
pub fn from_rational(p: &Int, q: &Int, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    mpf_div(
        &from_int(p.clone(), 0, ROUND_FAST),
        &from_int(q.clone(), 0, ROUND_FAST),
        prec,
        rnd,
    )
}

/// `to_rational(s)`: `(p, q)` with `s = p/q` exactly.
pub fn to_rational(s: &Mpf) -> MpResult<(Int, Int)> {
    if s.bc == -1 {
        return Err(MpError::Value("cannot convert nan to a rational number"));
    }
    let man = if s.sign == 1 {
        -s.man.clone()
    } else {
        s.man.clone()
    };
    if s.exp.clone() >= 0 {
        Ok((left_shift(&man, &s.exp)?, Int::one()))
    } else {
        Ok((man, left_shift(&Int::one(), &-&s.exp)?))
    }
}

/// `to_fixed(s, prec)`: `s * 2**prec` as an integer, floor-shifted.
pub fn to_fixed(s: &Mpf, prec: i64) -> MpResult<Int> {
    let man = if s.sign == 1 {
        -s.man.clone()
    } else {
        s.man.clone()
    };
    let offset = s.exp.clone() + prec;
    if offset >= 0 {
        left_shift(&man, &offset)
    } else {
        Ok(right_shift(&man, &-offset))
    }
}

// ---------------------------------------------------------------------------
