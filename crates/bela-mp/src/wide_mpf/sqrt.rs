// ---------------------------------------------------------------------------
// Square roots

/// `mpf_sqrt(s, prec, rnd)`: correctly rounded.
pub fn mpf_sqrt(s: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if s.sign == 1 {
        return Err(MpError::ComplexResult);
    }
    if s.man.is_zero() {
        return Ok(s.clone());
    }
    let (mut man, mut exp, mut bc) = (s.man.clone(), s.exp.clone(), s.bc);
    if exp.rem_euclid(2) != 0 {
        exp -= 1;
        man = shl(&man, 1);
        bc += 1;
    } else if man.is_one() {
        return Ok(normalize1(s.sign, man, exp.div_euclid(2), bc, prec, rnd));
    }
    let mut shift = 4.max(2 * prec - bc + 4);
    shift += shift & 1;
    let m = if matches!(rnd, Rnd::Floor | Rnd::Down) {
        isqrt(&shl(&man, shift))
    } else {
        let (m, rem) = sqrtrem(&shl(&man, shift));
        if !rem.is_zero() {
            shift += 2;
            shl(&m, 1) + 1
        } else {
            m
        }
    };
    Ok(from_man_exp(m, (exp - shift).div_euclid(2), prec, rnd))
}

/// `mpf_hypot(x, y, prec, rnd)`.
pub fn mpf_hypot(x: &Mpf, y: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if *y == Mpf::zero() {
        return Ok(mpf_abs(x, prec, rnd));
    }
    if *x == Mpf::zero() {
        return Ok(mpf_abs(y, prec, rnd));
    }
    let h2 = mpf_add(
        &mpf_mul(x, x, 0, ROUND_FAST),
        &mpf_mul(y, y, 0, ROUND_FAST),
        prec + 4,
        ROUND_FAST,
    )?;
    mpf_sqrt(&h2, prec, rnd)
}
