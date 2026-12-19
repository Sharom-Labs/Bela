use super::*;

// ---------------------------------------------------------------------------
// Powers and roots

fn reciprocal_rnd(rnd: Rnd) -> Rnd {
    match rnd {
        Rnd::Down => Rnd::Up,
        Rnd::Up => Rnd::Down,
        Rnd::Floor => Rnd::Ceiling,
        Rnd::Ceiling => Rnd::Floor,
        Rnd::Nearest => Rnd::Nearest,
    }
}

/// `mpf_pow(s, t, prec, rnd)`.
pub fn mpf_pow(s: &Mpf, t: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    crate::wide_mpf::mpf_pow(s, t, prec, rnd)
}

/// `int_pow_fixed(y, n, prec)`: `(man, exp)` with `man * 2**exp ~= y**n`.
fn int_pow_fixed(y: &Int, n: i64, prec: i64) -> (Int, i64) {
    if n == 2 {
        return (y * y, 0);
    }
    let mut y = y.clone();
    let mut bc = bitcount(&y);
    let mut exp = 0i64;
    let workprec = 2 * (prec + 4 * bitcount(&int(n)) + 4);
    let (mut pm, mut pe, mut pbc) = (Int::one(), 0i64, 1i64);
    let mut n = n;
    loop {
        if n & 1 == 1 {
            pm = &pm * &y;
            pe += exp;
            pbc += bc - 2;
            pbc += bitcount(&shr(&pm, pbc));
            if pbc > workprec {
                pm = shr(&pm, pbc - workprec);
                pe += pbc - workprec;
                pbc = workprec;
            }
            n -= 1;
            if n == 0 {
                break;
            }
        }
        y = &y * &y;
        exp += exp;
        bc = bc + bc - 2;
        bc += bitcount(&shr(&y, bc));
        if bc > workprec {
            y = shr(&y, bc - workprec);
            exp += bc - workprec;
            bc = workprec;
        }
        n /= 2;
    }
    (pm, pe)
}

fn nthroot_fixed(y: &Int, n: i64, prec: i64) -> MpResult<Int> {
    let start = 50;
    let y1 = rshift(y, prec - n * start);
    let f = to_f(&y1);
    let mut r = if f.is_finite() {
        trunc_int(f.powf(1.0 / n as f64))
    } else {
        let y1 = from_int(y1, start, ROUND_FAST);
        let fnn = from_int(n, 0, ROUND_FAST);
        let fnn = mpf_rdiv_int(&Int::one(), &fnn, start, ROUND_FAST)?;
        let r = mpf_pow(&y1, &fnn, start, ROUND_FAST)?;
        to_int(&r, None)?
    };
    let extra = 10;
    let extra1 = n;
    let mut prevp = start;
    for p in giant_steps(start, prec + extra, 2) {
        let (pm, pe) = int_pow_fixed(&r, n - 1, prevp);
        let r2 = rshift(&pm, (n - 1) * prevp - p - pe - extra1);
        let b = floordiv(&lshift(y, 2 * p - prec + extra1), &r2);
        r = floordiv(&(b + int(n - 1) * lshift(&r, p - prevp)), &int(n));
        prevp = p;
    }
    Ok(r)
}

/// `mpf_nthroot(s, n, prec, rnd)`.
pub fn mpf_nthroot(s: &Mpf, n: i64, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if s.sign == 1 {
        return Err(MpError::ComplexResult);
    }
    if s.man.is_zero() {
        if s.is_nan() {
            return Ok(Mpf::nan());
        }
        if *s == Mpf::zero() {
            if n > 0 {
                return Ok(Mpf::zero());
            }
            if n == 0 {
                return Ok(Mpf::one());
            }
            return Ok(Mpf::inf());
        }
        if n == 0 {
            return Ok(Mpf::nan());
        }
        if n < 0 {
            return Ok(Mpf::zero());
        }
        return Ok(Mpf::inf());
    }
    let mut flag_inverse = false;
    let (mut rnd, mut prec, mut n) = (rnd, prec, n);
    let extra_inverse = 5;
    if n < 2 {
        if n == 0 {
            return Ok(Mpf::one());
        }
        if n == 1 {
            return Ok(mpf_pos(s, prec, rnd));
        }
        if n == -1 {
            return mpf_div(&Mpf::one(), s, prec, rnd);
        }
        rnd = reciprocal_rnd(rnd);
        flag_inverse = true;
        prec += extra_inverse;
        n = -n;
    }
    if n > 20 && (n >= 20000 || prec < (233.0 + 28.3 * (n as f64).powf(0.62)) as i64) {
        let prec2 = prec + 10;
        let fnn = from_int(n, 0, ROUND_FAST);
        let nth = mpf_rdiv_int(&Int::one(), &fnn, prec2, ROUND_FAST)?;
        let r = mpf_pow(s, &nth, prec2, rnd)?;
        let s = normalize(r.sign, r.man, r.exp.clone(), r.bc, prec, rnd);
        if flag_inverse {
            return mpf_div(&Mpf::one(), &s, prec - extra_inverse, rnd);
        }
        return Ok(s);
    }
    let mut prec2 = prec + 2 * n - prec.rem_euclid(n);
    if n > 10 {
        prec2 += prec2.div_euclid(10);
        prec2 -= prec2.rem_euclid(n);
    }
    let mut shift = s.bc - prec2;
    let mut es = s.exp.clone() + shift;
    let sign1 = es < 0;
    if sign1 {
        es = -es;
    }
    if sign1 {
        shift += es.rem_euclid(n);
    } else {
        shift -= es.rem_euclid(n);
    }
    let man = rshift(&s.man, shift);
    let extra = 10;
    let exp1 = (s.exp.clone() + shift - (n - 1) * prec2).div_euclid(n) - extra;
    let rnd_shift = if flag_inverse {
        i64::from(matches!(rnd, Rnd::Up | Rnd::Ceiling))
    } else {
        i64::from(matches!(rnd, Rnd::Down | Rnd::Floor))
    };
    let man = nthroot_fixed(&(man + rnd_shift), n, prec2)?;
    let s = from_man_exp(man, exp1, prec, rnd);
    if flag_inverse {
        return mpf_div(&Mpf::one(), &s, prec - extra_inverse, rnd);
    }
    Ok(s)
}

pub fn mpf_cbrt(s: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    mpf_nthroot(s, 3, prec, rnd)
}
