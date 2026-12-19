// ---------------------------------------------------------------------------
// Arithmetic

/// `mpf_pos(s, prec, rnd)`: round `s` to `prec` bits.
pub fn mpf_pos(s: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    if prec != 0 {
        if s.is_special() {
            return s.clone();
        }
        return normalize1(s.sign, s.man.clone(), s.exp.clone(), s.bc, prec, rnd);
    }
    s.clone()
}

/// `mpf_neg(s, prec, rnd)`.
pub fn mpf_neg(s: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    if s.man.is_zero() {
        if s.exp.clone() != 0 {
            if s.is_inf() {
                return Mpf::ninf();
            }
            if s.is_ninf() {
                return Mpf::inf();
            }
        }
        return s.clone();
    }
    if prec == 0 {
        return Mpf {
            sign: 1 - s.sign,
            ..s.clone()
        };
    }
    normalize1(1 - s.sign, s.man.clone(), s.exp.clone(), s.bc, prec, rnd)
}

/// `mpf_abs(s, prec, rnd)`.
pub fn mpf_abs(s: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    if s.is_special() {
        if s.is_ninf() {
            return Mpf::inf();
        }
        return s.clone();
    }
    if prec == 0 {
        if s.sign == 1 {
            return Mpf {
                sign: 0,
                ..s.clone()
            };
        }
        return s.clone();
    }
    normalize1(0, s.man.clone(), s.exp.clone(), s.bc, prec, rnd)
}

/// `mpf_add(s, t, prec, rnd, _sub)`.
fn add_impl(s: &Mpf, t: &Mpf, prec: i64, rnd: Rnd, sub: bool) -> MpResult<Mpf> {
    let (ssign, sman, sexp, sbc) = (s.sign, &s.man, s.exp.clone(), s.bc);
    let (mut tsign, tman, texp, tbc) = (t.sign, &t.man, t.exp.clone(), t.bc);
    if sub {
        tsign ^= 1;
    }
    if !sman.is_zero() && !tman.is_zero() {
        let offset = &sexp - &texp;
        if offset != 0 {
            if offset > 0 {
                if offset > 100 && prec != 0 {
                    let delta = sbc + &sexp - tbc - &texp;
                    if delta > prec + 4 {
                        let offset = prec + 4;
                        let mut m = shl(sman, offset);
                        if tsign == ssign {
                            m += 1;
                        } else {
                            m -= 1;
                        }
                        let bc = bitcount(&m);
                        return Ok(normalize1(ssign, m, sexp - offset, bc, prec, rnd));
                    }
                }
                let (sign, man) = if ssign == tsign {
                    (ssign, tman + left_shift(sman, &offset)?)
                } else {
                    let m = if ssign == 1 {
                        tman - left_shift(sman, &offset)?
                    } else {
                        left_shift(sman, &offset)? - tman
                    };
                    if m.is_negative() { (1, -m) } else { (0, m) }
                };
                let bc = bitcount(&man);
                return Ok(normalize1(
                    sign,
                    man,
                    texp,
                    bc,
                    if prec != 0 { prec } else { bc },
                    rnd,
                ));
            } else {
                if offset < -100 && prec != 0 {
                    let delta = tbc + &texp - sbc - &sexp;
                    if delta > prec + 4 {
                        let offset = prec + 4;
                        let mut m = shl(tman, offset);
                        if ssign == tsign {
                            m += 1;
                        } else {
                            m -= 1;
                        }
                        let bc = bitcount(&m);
                        return Ok(normalize1(tsign, m, texp - offset, bc, prec, rnd));
                    }
                }
                let (sign, man) = if ssign == tsign {
                    (ssign, sman + left_shift(tman, &-&offset)?)
                } else {
                    let m = if tsign == 1 {
                        sman - left_shift(tman, &-&offset)?
                    } else {
                        left_shift(tman, &-&offset)? - sman
                    };
                    if m.is_negative() { (1, -m) } else { (0, m) }
                };
                let bc = bitcount(&man);
                return Ok(normalize1(
                    sign,
                    man,
                    sexp,
                    bc,
                    if prec != 0 { prec } else { bc },
                    rnd,
                ));
            }
        }
        let (sign, man) = if ssign == tsign {
            (ssign, tman + sman)
        } else {
            let m = if ssign == 1 { tman - sman } else { sman - tman };
            if m.is_negative() { (1, -m) } else { (0, m) }
        };
        let bc = bitcount(&man);
        return Ok(normalize(
            sign,
            man,
            texp,
            bc,
            if prec != 0 { prec } else { bc },
            rnd,
        ));
    }
    // Zeros and special numbers.
    let t = if sub {
        mpf_neg(t, 0, ROUND_FAST)
    } else {
        t.clone()
    };
    if sman.is_zero() {
        if sexp != 0 {
            if *s == t || !t.man.is_zero() || t.exp.clone() == 0 {
                return Ok(s.clone());
            }
            return Ok(Mpf::nan());
        }
        if !t.man.is_zero() {
            let p = if prec != 0 { prec } else { t.bc };
            return Ok(normalize1(
                t.sign,
                t.man.clone(),
                t.exp.clone(),
                t.bc,
                p,
                rnd,
            ));
        }
        return Ok(t);
    }
    if t.exp.clone() != 0 {
        return Ok(t);
    }
    if !sman.is_zero() {
        let p = if prec != 0 { prec } else { sbc };
        return Ok(normalize1(ssign, sman.clone(), sexp, sbc, p, rnd));
    }
    Ok(s.clone())
}

/// Combine two owned products without copying the dominant mantissa. Large
/// exponent differences and special values retain the general addition path.
pub(crate) fn add_products(mut s: Mpf, mut t: Mpf, prec: i64, rnd: Rnd, sub: bool) -> Mpf {
    let offset = (&s.exp - &t.exp).to_i64();
    let Some(offset) = offset.filter(|n| (-100..=100).contains(n)) else {
        return crate::mpf::finish(add_impl(&s, &t, prec, rnd, sub));
    };
    if s.man.is_zero() || t.man.is_zero() {
        return crate::mpf::finish(add_impl(&s, &t, prec, rnd, sub));
    }
    t.sign ^= u8::from(sub);
    if offset < 0 {
        std::mem::swap(&mut s, &mut t);
    }
    if offset != 0 {
        s.man <<= offset.unsigned_abs();
    }
    if s.sign == t.sign {
        s.man += &t.man;
    } else {
        s.man -= &t.man;
        if s.man.is_negative() {
            s.man = -s.man;
            s.sign ^= 1;
        }
    }
    let bc = bitcount(&s.man);
    let prec = if prec == 0 { bc } else { prec };
    if offset == 0 {
        normalize(s.sign, s.man, t.exp, bc, prec, rnd)
    } else {
        normalize1(s.sign, s.man, t.exp, bc, prec, rnd)
    }
}

pub fn mpf_add(s: &Mpf, t: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    add_impl(s, t, prec, rnd, false)
}

pub fn mpf_sub(s: &Mpf, t: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    add_impl(s, t, prec, rnd, true)
}

/// `mpf_sum(xs, prec, rnd, absolute)`.
pub fn mpf_sum(xs: &[Mpf], prec: i64, rnd: Rnd, absolute: bool) -> MpResult<Mpf> {
    let mut man = Int::zero();
    let mut exp = Exponent::ZERO;
    let max_extra_prec = if prec != 0 { prec * 2 } else { 1_000_000 };
    let mut special: Option<Mpf> = None;
    for x in xs {
        if !x.man.is_zero() {
            let xman = if x.sign == 1 && !absolute {
                -x.man.clone()
            } else {
                x.man.clone()
            };
            let delta = &x.exp - &exp;
            if x.exp >= exp {
                if delta > max_extra_prec
                    && (man.is_zero() || &delta - bitcount(&man.abs()) > max_extra_prec)
                {
                    man = xman;
                    exp = x.exp.clone();
                } else {
                    man += left_shift(&xman, &delta)?;
                }
            } else {
                let delta = -delta;
                if &delta - x.bc > max_extra_prec {
                    if man.is_zero() {
                        man = xman;
                        exp = x.exp.clone();
                    }
                } else {
                    man = left_shift(&man, &delta)? + xman;
                    exp = x.exp.clone();
                }
            }
        } else if x.exp.clone() != 0 {
            let x = if absolute {
                mpf_abs(x, 0, ROUND_FAST)
            } else {
                x.clone()
            };
            special = Some(mpf_add(
                special.as_ref().unwrap_or(&Mpf::zero()),
                &x,
                1,
                ROUND_FAST,
            )?);
        }
    }
    if let Some(sp) = special {
        if sp != Mpf::zero() {
            return Ok(sp);
        }
    }
    Ok(from_man_exp(man, exp, prec, rnd))
}
