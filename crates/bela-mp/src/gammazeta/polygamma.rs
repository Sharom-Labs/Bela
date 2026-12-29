use super::*;

// Polygamma functions

/// `mpf_harmonic(x, prec, rnd)`: the harmonic number `H(x)`.
pub fn mpf_harmonic(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if x.is_zero() || x.is_nan() || x.is_inf() {
        return Ok(x.clone());
    }
    let a = mpf_psi0(
        &mpf_add(&Mpf::one(), x, prec + 5, ROUND_FAST),
        prec,
        ROUND_FAST,
    )?;
    Ok(mpf_add(&a, &mpf_euler(prec + 5, rnd), prec, rnd))
}

/// `mpc_harmonic(z, prec, rnd)`.
pub fn mpc_harmonic(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    if z.1.is_zero() {
        return Ok((mpf_harmonic(&z.0, prec, rnd)?, Mpf::zero()));
    }
    let a = mpc_psi0(
        &mpc_add_mpf(z, &Mpf::one(), prec + 5, ROUND_FAST),
        prec,
        ROUND_FAST,
    )?;
    Ok(mpc_add_mpf(&a, &mpf_euler(prec + 5, rnd), prec, rnd))
}

/// `mpf_psi0(x, prec, rnd)`: the digamma function of a real argument.
pub fn mpf_psi0(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    let (sign, exp, bc) = (x.sign, x.exp.clone(), x.bc);
    let wp = prec + 10;
    if x.man.is_zero() {
        if x.is_inf() {
            return Ok(x.clone());
        }
        if x.is_ninf() || x.is_nan() {
            return Ok(Mpf::nan());
        }
    }
    if x.is_zero() || (exp >= 0 && sign == 1) {
        return Err(PSI_POLE);
    }
    // Near 0: fixed-point arithmetic becomes bad
    if exp.clone() + bc < -5 {
        let v = mpf_psi0(&mpf_add(x, &Mpf::one(), prec, rnd), prec, rnd)?;
        return Ok(mpf_sub(&v, &mpf_div(&Mpf::one(), x, wp, rnd)?, prec, rnd));
    }
    // Reflection formula
    if sign == 1 && exp.clone() + bc > 3 {
        let (c, s) = mpf_cos_sin_pi(x, wp, ROUND_FAST);
        let q = mpf_mul(
            &mpf_div(&c, &s, wp, ROUND_FAST)?,
            &mpf_pi(wp, ROUND_FAST),
            wp,
            ROUND_FAST,
        );
        let p = mpf_psi0(&mpf_sub(&Mpf::one(), x, wp, ROUND_FAST), wp, ROUND_FAST)?;
        return Ok(mpf_sub(&p, &q, prec, rnd));
    }
    // The logarithmic term is accurate enough
    if sign == 0 && bc + exp > wp {
        return mpf_log(&mpf_sub(x, &Mpf::one(), wp, ROUND_FAST), prec, rnd);
    }
    // Initial recurrence to obtain a large enough x
    let m = to_int(x, None)?;
    let n = (0.11 * wp as f64) as i64 + 2;
    let mut s = Int::zero();
    let mut xf = to_fixed(x, wp);
    let one = shl(&Int::one(), wp);
    if m < int(n) {
        let mut k = i64_of(&m);
        while k < n {
            if xf.is_zero() {
                return Err(MpError::ZeroDivision);
            }
            s -= fdiv(&shl(&one, wp), &xf);
            xf += &one;
            k += 1;
        }
    }
    xf -= &one;
    // Logarithmic term
    s += to_fixed(
        &mpf_log(
            &from_man_exp(xf.clone(), -wp, wp, ROUND_FAST),
            wp,
            ROUND_FAST,
        )?,
        wp,
    );
    // Endpoint term in Euler-Maclaurin expansion
    s += fdiv(&shl(&one, wp), &(&xf * 2));
    // Euler-Maclaurin remainder sum
    let x2 = shr(&(&xf * &xf), wp);
    let mut t = one.clone();
    let mut prev = Int::zero();
    let mut k = 1i64;
    loop {
        t = shr(&(&t * &x2), wp);
        let b = mpf_bernoulli(2 * k, wp, None)?;
        let offset = b.exp.clone() + 2 * wp;
        let den = &t * int(2 * k);
        let term = if offset >= 0 {
            fdiv(&shl(&b.man, offset), &den)
        } else {
            fdiv(&shr(&b.man, -offset), &den)
        };
        if k & 1 == 1 {
            s -= &term;
        } else {
            s += &term;
        }
        if k > 2 && term >= prev {
            break;
        }
        prev = term;
        k += 1;
    }
    Ok(from_man_exp(s, -wp, wp, rnd))
}

/// `mpc_psi0(z, prec, rnd)`: the digamma function of a complex argument.
pub fn mpc_psi0(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (re, im) = z;
    if im.is_zero() {
        return Ok((mpf_psi0(re, prec, rnd)?, Mpf::zero()));
    }
    // As for the other orders: the remainder sum below would never end.
    if re.is_special() || im.is_special() {
        return Ok((Mpf::nan(), Mpf::nan()));
    }
    let wp = prec + 20;
    let (sign, exp, bc) = (re.sign, re.exp.clone(), re.bc);
    // Reflection formula
    if sign == 1 && exp.clone() + bc > 3 {
        let c = mpc_cos_pi(z, wp, ROUND_FAST);
        let s = mpc_sin_pi(z, wp, ROUND_FAST);
        let q = mpc_mul_mpf(
            &mpc_div(&c, &s, wp, ROUND_FAST)?,
            &mpf_pi(wp, ROUND_FAST),
            wp,
            ROUND_FAST,
        );
        let p = mpc_psi0(&mpc_sub(&mpc_one(), z, wp, ROUND_FAST), wp, ROUND_FAST)?;
        return Ok(mpc_sub(&p, &q, prec, rnd));
    }
    // Just the logarithmic term
    if sign == 0 && bc + exp > wp {
        return mpc_log(&mpc_sub(z, &mpc_one(), wp, ROUND_FAST), prec, rnd);
    }
    // Initial recurrence to obtain a large enough z
    let w = to_int(re, None)?;
    let n = (0.11 * wp as f64) as i64 + 2;
    let mut s = mpc_zero();
    let mut z = z.clone();
    if w < int(n) {
        let mut k = i64_of(&w);
        while k < n {
            s = mpc_sub(&s, &mpc_reciprocal(&z, wp, ROUND_FAST)?, wp, ROUND_FAST);
            z = mpc_add_mpf(&z, &Mpf::one(), wp, ROUND_FAST);
            k += 1;
        }
    }
    let z = mpc_sub(&z, &mpc_one(), wp, ROUND_FAST);
    // Logarithmic and endpoint term
    s = mpc_add(&s, &mpc_log(&z, wp, ROUND_FAST)?, wp, ROUND_FAST);
    let half = (Mpf::half(), Mpf::zero());
    s = mpc_add(&s, &mpc_div(&half, &z, wp, ROUND_FAST)?, wp, ROUND_FAST);
    // Euler-Maclaurin remainder sum
    let z2 = mpc_square(&z, wp, ROUND_FAST);
    let mut t = mpc_one();
    let mut szprev = Mpf::zero();
    let mut k = 1i64;
    let eps = mpf_shift(&Mpf::one(), -wp + 2);
    loop {
        t = mpc_mul(&t, &z2, wp, ROUND_FAST);
        let bern = mpf_bernoulli(2 * k, wp, None)?;
        let term = mpc_mpf_div(
            &bern,
            &mpc_mul_int(&t, &int(2 * k), wp, ROUND_FAST),
            wp,
            ROUND_FAST,
        )?;
        s = mpc_sub(&s, &term, wp, ROUND_FAST);
        let szterm = mpc_abs(&term, 10, ROUND_FAST)?;
        if k > 2 && (mpf_le(&szterm, &eps) || mpf_le(&szprev, &szterm)) {
            break;
        }
        szprev = szterm;
        k += 1;
    }
    Ok(s)
}

/// `mpf_psi(m, x, prec, rnd)`: the polygamma function of order `m >= 0`
/// of a real argument.
pub fn mpf_psi(m: i64, x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if m == 0 {
        return mpf_psi0(x, prec, ROUND_FAST);
    }
    Ok(mpc_psi(m, &(x.clone(), Mpf::zero()), prec, rnd)?.0)
}

/// `mpc_psi(m, z, prec, rnd)`: the polygamma function of order `m >= 0`
/// of a complex argument.
pub fn mpc_psi(m: i64, z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    if m == 0 {
        return mpc_psi0(z, prec, rnd);
    }
    let (re, im) = z;
    let wp = prec + 20;
    if im.man.is_zero() && (im.is_inf() || im.is_ninf() || im.is_nan()) {
        return Ok((Mpf::nan(), Mpf::nan()));
    }
    if re.man.is_zero() {
        if re.is_inf() && im.is_zero() {
            return Ok((Mpf::zero(), Mpf::zero()));
        }
        if re.is_nan() {
            return Ok((Mpf::nan(), Mpf::nan()));
        }
    }
    // Recurrence
    let w = to_int(re, None)?;
    let n = (0.4 * wp as f64 + (4 * m) as f64) as i64;
    // Left of the origin, reflect first. The upward recurrence below takes
    // |re z| steps there (trigamma(-172500000000/5451) ran ~3e7 complex
    // powers and could not be interrupted), and its terms on either side of
    // 0 cancel (polygamma(12, -61/2) kept 3 digits of 15).
    if re.sign == 1 {
        return mpc_psi_reflect(m, z, prec, rnd);
    }
    let mut s = mpc_zero();
    let mut z = z.clone();
    if w < int(n) {
        let mut k = i64_of(&w);
        while k < n {
            let t = mpc_pow_int(&z, &int(-m - 1), wp, ROUND_FAST)?;
            s = mpc_add(&s, &t, wp, ROUND_FAST);
            z = mpc_add_mpf(&z, &Mpf::one(), wp, ROUND_FAST);
            k += 1;
        }
    }
    let mut zm = mpc_pow_int(&z, &int(-m), wp, ROUND_FAST)?;
    let z2 = mpc_pow_int(&z, &int(-2), wp, ROUND_FAST)?;
    // 1/m*(z+N)^m
    let integral_term = mpc_div_mpf(&zm, &from_int(m, 0, ROUND_FAST), wp, ROUND_FAST)?;
    s = mpc_add(&s, &integral_term, wp, ROUND_FAST);
    // 1/2*(z+N)^(-(m+1))
    s = mpc_add(
        &s,
        &mpc_mul_mpf(
            &mpc_div(&zm, &z, wp, ROUND_FAST)?,
            &Mpf::half(),
            wp,
            ROUND_FAST,
        ),
        wp,
        ROUND_FAST,
    );
    let mut a = int(m + 1);
    let mut b = int(2);
    let mut k = 1i64;
    // Sum up to the relative error: psi^(m)(z) might be tiny
    let magn = mpc_abs(&s, 10, ROUND_FAST)?;
    let magn = magn.exp.clone() + magn.bc;
    let eps = mpf_shift(&Mpf::one(), magn - wp + 2);
    loop {
        zm = mpc_mul(&zm, &z2, wp, ROUND_FAST);
        let bern = mpf_bernoulli(2 * k, wp, None)?;
        let scal = mpf_mul_int(&bern, &a, wp, ROUND_FAST);
        let scal = mpf_div(&scal, &from_int(b.clone(), 0, ROUND_FAST), wp, ROUND_FAST)?;
        let term = mpc_mul_mpf(&zm, &scal, wp, ROUND_FAST);
        s = mpc_add(&s, &term, wp, ROUND_FAST);
        let szterm = mpc_abs(&term, 10, ROUND_FAST)?;
        if k > 2 && mpf_le(&szterm, &eps) {
            break;
        }
        a *= int((m + 2 * k) * (m + 2 * k + 1));
        b *= int((2 * k + 1) * (2 * k + 2));
        k += 1;
    }
    // Scale and sign factor
    let g = mpf_gamma(&from_int(m + 1, 0, ROUND_FAST), wp, Rnd::Down)?;
    let v = mpc_mul_mpf(&s, &g, prec, rnd);
    if m & 1 == 0 {
        return Ok((mpf_neg(&v.0, 0, ROUND_FAST), mpf_neg(&v.1, 0, ROUND_FAST)));
    }
    Ok(v)
}

/// The coefficients (lowest degree first) of the polynomial `P_m` with
/// `d^m/du^m cot(u) = P_m(cot u)`: `P_0(c) = c` and
/// `P_{k+1}(c) = -(1 + c^2) P_k'(c)`.
pub(super) fn cot_derivative_poly(m: i64) -> Vec<Int> {
    let mut p = vec![Int::zero(), Int::one()];
    for _ in 0..m {
        let d: Vec<Int> = (1..p.len()).map(|j| &p[j] * int(j as i64)).collect();
        let mut q = vec![Int::zero(); d.len() + 2];
        for (j, dj) in d.iter().enumerate() {
            q[j] -= dj;
            q[j + 2] -= dj;
        }
        p = q;
    }
    p
}

/// `psi^(m)(z)` for `re z` below zero, through the reflection formula
/// `psi^(m)(z) = (-1)^m psi^(m)(1 - z) - pi^(m+1) P_m(cot(pi z))`
/// ([`cot_derivative_poly`]); `1 - z` lies far right, where the
/// asymptotic series converges at once. `P_m` has terms of one parity
/// only, all of one sign, so its evaluation doesn't cancel for real `z`.
/// Off the real axis `cot(pi z)` approaches `-+i`, the zeros of every
/// `P_m`, and the terms cancel down to about `exp(-2 pi |im z|)`: the
/// working precision covers that loss as far as it can show beside
/// `psi^(m)(1 - z)`, about `(m - 1)!/|1 - z|^m`.
fn mpc_psi_reflect(m: i64, z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    const SLACK: i64 = 20;
    let mut extra = 0;
    loop {
        let (psi, cot_term) = reflection_terms(m, z, prec + SLACK + extra)?;
        let v = mpc_sub(&psi, &cot_term, prec, rnd);
        // Near a zero of psi^(m) the two terms cancel: repeat with the lost
        // bits added, until a bound only a zero itself would reach.
        let size = |x: &Mpc| -> MpResult<f64> {
            let x = mpc_abs(x, 10, ROUND_FAST)?;
            Ok((x.exp.clone() + x.bc).to_f64())
        };
        let limit = 4 * prec + 1024;
        let lost = if v.0.is_zero() && v.1.is_zero() {
            limit
        } else {
            ((size(&psi)? - size(&v)?).max(0.0) as i64).min(limit)
        };
        if lost <= SLACK + extra || extra == limit {
            return Ok(v);
        }
        extra = lost;
    }
}

/// `(-1)^m psi^(m)(1 - z)` and `pi^(m+1) P_m(cot(pi z))` to about `prec`
/// bits of their larger one.
fn reflection_terms(m: i64, z: &Mpc, prec: i64) -> MpResult<(Mpc, Mpc)> {
    let base = prec + 10 + 2 * m;
    let one_minus_z = mpc_sub(&(Mpf::one(), Mpf::zero()), z, base, ROUND_FAST);
    let size = |x: &Mpf| (x.exp.clone() + x.bc).to_f64();
    let mut psi = mpc_psi(m, &one_minus_z, base, ROUND_FAST)?;
    if m & 1 == 1 {
        psi = mpc_neg(&psi, base, ROUND_FAST);
    }
    let psi_bits = m as f64 * (size(&mpc_abs(&one_minus_z, 10, ROUND_FAST)?) + 1.0);
    // log2(exp(2 pi |im z|)) < 9.07 |im z|, and log2(m!) < m log2(m + 1).
    let decay_bits = if z.1.is_zero() {
        0.0
    } else {
        9.07 * size(&z.1).exp2()
    };
    let factorial_bits = m as f64 * ((m + 1) as f64).log2();
    if decay_bits > 2.0 * (base as f64 + psi_bits + factorial_bits) {
        // The cotangent term is below the last bit of the result.
        return Ok((psi, mpc_zero()));
    }
    let wp = base + (decay_bits.min(psi_bits) + factorial_bits) as i64;
    let c = mpc_div(
        &mpc_cos_pi(z, wp, ROUND_FAST),
        &mpc_sin_pi(z, wp, ROUND_FAST),
        wp,
        ROUND_FAST,
    )?;
    let mut acc = mpc_zero();
    for coeff in cot_derivative_poly(m).iter().rev() {
        acc = mpc_mul(&acc, &c, wp, ROUND_FAST);
        acc = mpc_add_mpf(
            &acc,
            &from_int(coeff.clone(), 0, ROUND_FAST),
            wp,
            ROUND_FAST,
        );
    }
    let pi = mpf_pi(wp, ROUND_FAST);
    let mut pim = pi.clone();
    for _ in 0..m {
        pim = mpf_mul(&pim, &pi, wp, ROUND_FAST);
    }
    let cot_term = mpc_mul_mpf(&acc, &pim, wp, ROUND_FAST);
    Ok((psi, cot_term))
}

// ---------------------------------------------------------------------------
