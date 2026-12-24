use super::*;

// The gamma function

/// `zeta_array(N, prec)`: fixed-point `zeta(n)` for `n < N + 2`.
fn zeta_array(nn: i64, prec: i64) -> Vec<Int> {
    let extra = 30;
    let wp = prec + extra;
    let mut zeta_values = vec![Int::zero(); nn as usize + 2];
    let pi = pi_fixed(wp);
    let one = shl(&Int::one(), wp);
    zeta_values[0] = fdiv(&-one.clone(), &int(2));
    let f_2pi = mpf_shift(&mpf_pi(wp, ROUND_FAST), 1);
    let exp_2pi = mpf_exp(&f_2pi, wp, ROUND_FAST);
    let mut exp_2pi_k = exp_2pi.clone();
    let mut exps3: Vec<(Int, Int)> = Vec::new();
    let mut k = 1i64;
    loop {
        let tp = wp - 9 * k;
        if tp < 1 {
            break;
        }
        let q1 = mpf_div(
            &Mpf::one(),
            &mpf_sub(&exp_2pi_k, &Mpf::one(), tp, ROUND_FAST),
            tp,
            ROUND_FAST,
        )
        .expect("nonzero");
        let q2 = mpf_mul(
            &exp_2pi_k,
            &mpf_mul(&q1, &q1, tp, ROUND_FAST),
            tp,
            ROUND_FAST,
        );
        let q1 = to_fixed(&q1, wp);
        let q2 = to_fixed(&q2, wp);
        let q2 = shr(&(int(k) * q2 * &pi), wp);
        exps3.push((q1, q2));
        exp_2pi_k = mpf_mul(&exp_2pi_k, &exp_2pi, wp, ROUND_FAST);
        k += 1;
    }
    // Exponential sum
    let words = 1 + (wp / 64).unsigned_abs() as usize;
    let mut n = 3;
    while n <= nn {
        bela_par::work::charge_with(|| exps3.len() * (1 + words * words / 64));
        let mut s = Int::zero();
        for (k, (e1, e2)) in (1i64..).zip(exps3.iter()) {
            let kn = num_traits::pow::Pow::pow(&int(k), n as u64);
            let t = if n % 4 == 3 {
                fdiv(e1, &kn)
            } else {
                let u = (n - 1) / 4;
                fdiv(&(e1 + fdiv(e2, &int(u))), &kn)
            };
            if t.is_zero() {
                break;
            }
            s += t;
        }
        zeta_values[n as usize] = -2 * s;
        n += 2;
    }
    // Even zeta values
    let b: Vec<Mpf> = (0..nn + 2)
        .map(|k| {
            mpf_abs(
                &mpf_bernoulli(k, wp, None).expect("bernoulli"),
                0,
                ROUND_FAST,
            )
        })
        .collect();
    let fpi = mpf_pow_int(
        &mpf_shift(&mpf_pi(wp, ROUND_FAST), 1),
        &int(2),
        wp,
        ROUND_FAST,
    )
    .expect("pow");
    let mut pi_pow = mpf_div(&fpi, &from_int(4, 0, ROUND_FAST), wp, ROUND_FAST).expect("div");
    let mut n = 2;
    while n < nn + 2 {
        let z = mpf_mul(&b[n as usize], &pi_pow, wp, ROUND_FAST);
        zeta_values[n as usize] = to_fixed(&z, wp);
        pi_pow = mpf_mul(&pi_pow, &fpi, wp, ROUND_FAST);
        pi_pow = mpf_div(
            &pi_pow,
            &from_int((n + 1) * (n + 2), 0, ROUND_FAST),
            wp,
            ROUND_FAST,
        )
        .expect("div");
        n += 2;
    }
    // Zeta sum
    let reciprocal_pi = fdiv(&shl(&one, wp), &pi);
    let mut n = 3;
    while n <= nn {
        let u = (n - 3) / 4;
        let mut s = fdiv(
            &(&zeta_values[(4 * u + 4) as usize] * int(4 * u + 7)),
            &int(4),
        );
        for k in 1..=u {
            s -= shr(
                &(&zeta_values[(4 * k) as usize] * &zeta_values[(4 * u + 4 - 4 * k) as usize]),
                wp,
            );
        }
        let add = shr(&(2 * s * &reciprocal_pi), wp);
        zeta_values[n as usize] += add;
        n += 4;
    }
    let mut n = 5;
    while n <= nn {
        let u = (n - 1) / 4;
        let mut s = &zeta_values[(4 * u + 2) as usize] * int(2 * u + 1);
        for k in 1..=2 * u {
            let sg = if k & 1 == 1 { -1 } else { 1 };
            s += shr(
                &(int(sg * 2 * k)
                    * &zeta_values[(2 * k) as usize]
                    * &zeta_values[(4 * u + 2 - 2 * k) as usize]),
                wp,
            );
        }
        let add = fdiv(&shr(&(s * &reciprocal_pi), wp), &int(2 * u));
        zeta_values[n as usize] += add;
        n += 4;
    }
    zeta_values.into_iter().map(|x| shr(&x, extra)).collect()
}

/// `gamma_taylor_cache`, in dict insertion order.
type TaylorCache = Vec<(i64, Vec<Int>)>;
static GAMMA_TAYLOR_CACHE: OnceLock<Mutex<TaylorCache>> = OnceLock::new();

/// `gamma_taylor_coefficients(inprec)`: the Taylor coefficients of
/// `1/gamma(1+x)` in fixed point, and their precision.
pub(super) fn gamma_taylor_coefficients(inprec: i64) -> (Vec<Int>, i64) {
    let mut prec = if inprec < 400 {
        inprec + (10 - inprec % 10)
    } else if inprec < 1000 {
        inprec + (30 - inprec % 30)
    } else {
        inprec
    };
    let nn = if prec < 1000 {
        ((prec as f64).powf(0.76) + 2.0) as i64
    } else {
        ((prec as f64).powf(0.787) + 2.0) as i64
    };
    {
        let mut cache = lock(&GAMMA_TAYLOR_CACHE, Vec::new);
        if let Some((_, v)) = cache.iter().find(|(p, _)| *p == prec) {
            return (v.clone(), prec);
        }
        // Reuse higher precision values
        if let Some((cprec, v)) = cache.iter().find(|(p, _)| *p > prec) {
            let start = v.len().saturating_sub(nn as usize);
            let coeffs: Vec<Int> = v[start..].iter().map(|x| shr(x, cprec - prec)).collect();
            if inprec < 1000 {
                cache.push((prec, coeffs.clone()));
            }
            return (coeffs, prec);
        }
    }
    // Cache at a higher precision (large case)
    if prec > 1000 {
        prec = (prec as f64 * 1.2) as i64;
    }
    let wp = prec + 20;
    let n = nn as usize;
    let mut a = vec![Int::zero(); n];
    a[1] = shl(&Int::one(), wp);
    a[2] = euler_fixed(wp);
    let zeta_values = zeta_array(nn, wp);
    let words = 1 + (wp / 64).unsigned_abs() as usize;
    for k in 3..n {
        bela_par::work::charge_with(|| k * (1 + words * words / 64));
        let mut v = shr(&(-&a[2] * &a[k - 1]), wp);
        for j in 2..k {
            let t = &zeta_values[j] * &a[k - j];
            v += shr(&if j & 1 == 1 { -t } else { t }, wp);
        }
        v = fdiv(&v, &int(1 - k as i64));
        a[k] = v;
    }
    let mut a: Vec<Int> = a.into_iter().map(|x| shr(&x, 20)).collect();
    a.reverse();
    a.pop();
    {
        let mut cache = lock(&GAMMA_TAYLOR_CACHE, Vec::new);
        if let Some(e) = cache.iter_mut().find(|(p, _)| *p == prec) {
            e.1 = a;
        } else {
            cache.push((prec, a));
        }
    }
    gamma_taylor_coefficients(inprec)
}

/// Evaluate only the low Taylor coefficients near an integer. Propagate an
/// enclosure of the omitted Horner prefix through the *same integer floors*
/// as the full algorithm, and accept only an unambiguous fixed-point result.
pub(super) fn gamma_small_taylor(x: &Int, wp: i64) -> Option<Int> {
    let distance = wp - bitcount(x);
    if wp < 1000 || distance < 16 {
        return None;
    }
    let bucket = if wp < 400 {
        wp + 10 - wp % 10
    } else if wp < 1000 {
        wp + 30 - wp % 30
    } else {
        wp
    };
    // Existing tables preserve their original precision/insertion-order
    // semantics. This shortcut avoids building a new, mostly unused table.
    if lock(&GAMMA_TAYLOR_CACHE, Vec::new)
        .iter()
        .any(|(p, _)| *p >= bucket)
    {
        return None;
    }
    let cwp = if bucket > 1000 {
        (bucket as f64 * 1.2) as i64
    } else {
        bucket
    };
    let count = ((cwp + 16) / (distance - 1) + 3) as usize;
    if !(3..=64).contains(&count) {
        return None;
    }
    let work = cwp + 20;
    let mut a = vec![Int::zero(); count + 1];
    a[1] = shl(&Int::one(), work);
    a[2] = euler_fixed(work);
    let zs = zeta_array(count as i64 + 1, work);
    for k in 3..=count {
        let mut v = shr(&(-&a[2] * &a[k - 1]), work);
        for j in 2..k {
            let t = &zs[j] * &a[k - j];
            v += shr(&if j & 1 == 1 { -t } else { t }, work);
        }
        a[k] = fdiv(&v, &int(1 - k as i64));
    }
    // The recurrence (|zeta(j)| < 2, |Euler| < 1) bounds coefficient k
    // by 2^k. Since |x/2^wp| < 2^-15, the entire omitted Horner prefix
    // is inside +/-2^(cwp+count+2), including integer truncation errors.
    let bound = shl(&Int::one(), cwp + count as i64 + 2);
    let (mut lo, mut hi) = (-&bound, bound.clone());
    for c in a[1..].iter().rev() {
        if x.is_negative() {
            (lo, hi) = (hi, lo);
        }
        let c = shr(c, 20);
        lo = &c + shr(&(x * lo), wp);
        hi = c + shr(&(x * hi), wp);
    }
    let (lo, hi) = (shr(&lo, cwp - wp), shr(&hi, cwp - wp));
    (lo == hi).then_some(lo)
}

/// `gamma_fixed_taylor(xmpf, x, wp, prec, rnd, type)`.
pub(super) fn gamma_fixed_taylor(
    xmpf: &Mpf,
    x: Int,
    wp: i64,
    prec: i64,
    rnd: Rnd,
    typ: u8,
) -> MpResult<Mpf> {
    let mut x = x;
    let nearest_int = shr(&(shr(&x, wp - 1) + 1), 1);
    let one = shl(&Int::one(), wp);
    let taylor = |x: &Int| {
        if let Some(p) = gamma_small_taylor(x, wp) {
            return p;
        }
        let (coeffs, cwp) = gamma_taylor_coefficients(wp);
        let mut p = Int::zero();
        for c in &coeffs {
            p = c + shr(&(x * &p), wp);
        }
        shr(&p, cwp - wp)
    };
    if nearest_int.is_positive() {
        let mut r = one.clone();
        for _ in 0..i64_of(&nearest_int) - 1 {
            x -= &one;
            r = shr(&(&r * &x), wp);
        }
        x -= &one;
        let p = taylor(&x);
        let rw = shl(&r, wp);
        match typ {
            0 => Ok(from_man_exp(fdiv(&rw, &p), -wp, prec, rnd)),
            2 => Ok(mpf_shift(&from_rational(&p, &rw, prec, rnd)?, wp)),
            _ => mpf_log(
                &mpf_abs(
                    &from_man_exp(fdiv(&rw, &p), -wp, 0, ROUND_FAST),
                    0,
                    ROUND_FAST,
                ),
                prec,
                rnd,
            ),
        }
    } else {
        let mut r = one.clone();
        for _ in 0..i64_of(&-&nearest_int) {
            r = shr(&(&r * &x), wp);
            x += &one;
        }
        let p = taylor(&x);
        if wp - bitcount(&x) > 10 {
            // pass very close to 0, so do floating-point multiply
            let g = mpf_add(xmpf, &from_int(-&nearest_int, 0, ROUND_FAST), 0, ROUND_FAST);
            let r = from_man_exp(&p * &r, -wp - wp, 0, ROUND_FAST);
            let r = mpf_mul(&r, &g, wp, ROUND_FAST);
            match typ {
                0 => mpf_div(&Mpf::one(), &r, prec, rnd),
                2 => Ok(mpf_pos(&r, prec, rnd)),
                _ => mpf_log(
                    &mpf_abs(&mpf_div(&Mpf::one(), &r, wp, ROUND_FAST)?, 0, ROUND_FAST),
                    prec,
                    rnd,
                ),
            }
        } else {
            let r = from_man_exp(&x * &p * &r, -3 * wp, 0, ROUND_FAST);
            match typ {
                0 => mpf_div(&Mpf::one(), &r, prec, rnd),
                2 => Ok(mpf_pos(&r, prec, rnd)),
                _ => Ok(mpf_neg(
                    &mpf_log(&mpf_abs(&r, 0, ROUND_FAST), prec, rnd)?,
                    0,
                    ROUND_FAST,
                )),
            }
        }
    }
}
