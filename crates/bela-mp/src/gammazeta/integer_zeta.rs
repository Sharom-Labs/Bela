use super::*;

// Integer zeta values

static BORWEIN_CACHE: OnceLock<Mutex<HashMap<i64, Vec<Int>>>> = OnceLock::new();

/// `borwein_coefficients(n)`.
pub(super) fn borwein_coefficients(n: i64) -> Vec<Int> {
    let mut cache = lock(&BORWEIN_CACHE, HashMap::new);
    if let Some(v) = cache.get(&n) {
        return v.clone();
    }
    let mut ds = vec![Int::zero(); n as usize + 1];
    let mut d = Int::one();
    let mut s = Int::one();
    ds[0] = Int::one();
    for i in 1..=n {
        crate::int::may_stop(2 * n);
        d = d * 4 * int(n + i - 1) * int(n - i + 1);
        d = fdiv(&d, &int((2 * i) * (2 * i - 1)));
        s += &d;
        ds[i as usize] = s.clone();
    }
    cache.insert(n, ds.clone());
    ds
}

static ZETA_INT_CACHE: OnceLock<Mutex<HashMap<i64, (i64, Mpf)>>> = OnceLock::new();

/// `mpf_zeta_int(s, prec, rnd)`: `zeta(s)` for an integer `s`.
pub fn mpf_zeta_int(s: i64, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    let wp = prec + 20;
    {
        let cache = lock(&ZETA_INT_CACHE, HashMap::new);
        if let Some((cwp, v)) = cache.get(&s) {
            if *cwp >= wp {
                return Ok(mpf_pos(v, prec, rnd));
            }
        }
    }
    if s < 2 {
        if s == 1 {
            return Err(MpError::Value("zeta(1) pole"));
        }
        if s == 0 {
            return Ok(mpf_neg(&Mpf::half(), 0, ROUND_FAST));
        }
        return mpf_div(
            &mpf_bernoulli(-s + 1, wp, None)?,
            &from_int(s - 1, 0, ROUND_FAST),
            prec,
            rnd,
        );
    }
    // 2^-s term vanishes?
    if s >= wp {
        return Ok(mpf_perturb(&Mpf::one(), 0, prec, rnd));
    }
    // 5^-s term vanishes?
    if s as f64 >= wp as f64 * 0.431 {
        let one = shl(&Int::one(), wp);
        let mut t = one.clone();
        t += shl(&Int::one(), wp - s);
        t += fdiv(&one, &num_traits::pow::Pow::pow(&int(3), s as u64));
        t += shl(&Int::one(), (wp - s * 2).max(0));
        return Ok(from_man_exp(t, -wp, prec, rnd));
    }
    // Fast enough to sum directly? Use the Euler product.
    let m = wp as f64 / (s - 1) as f64 + 1.0;
    if m < 30.0 {
        let needed_terms = (2f64.powf(m) + 1.0) as i64;
        if (needed_terms as f64) < ((wp as f64 / 2.54 + 5.0) as i64) as f64 / 10.0 {
            let mut t = Mpf::one();
            for k in list_primes(needed_terms as u64) {
                let powprec = (wp as f64 - s as f64 * log2_py(&int(k as i64))) as i64;
                if powprec < 2 {
                    break;
                }
                let p = mpf_pow_int(&from_int(k, 0, ROUND_FAST), &int(-s), powprec, ROUND_FAST)?;
                let a = mpf_sub(&Mpf::one(), &p, wp, ROUND_FAST);
                t = mpf_mul(&t, &a, wp, ROUND_FAST);
            }
            return mpf_div(&Mpf::one(), &t, wp, ROUND_FAST);
        }
    }
    // Borwein's algorithm
    let n = (wp as f64 / 2.54 + 5.0) as i64;
    let d = borwein_coefficients(n);
    let dn = &d[n as usize];
    let mut t = Int::zero();
    for k in 0..n {
        let mut num = &d[k as usize] - dn;
        if k & 1 == 1 {
            num = -num;
        }
        t += fdiv(
            &shl(&num, wp),
            &num_traits::pow::Pow::pow(&int(k + 1), s as u64),
        );
    }
    t = fdiv(&shl(&t, wp), &(-dn));
    t = fdiv(
        &shl(&t, wp),
        &(shl(&Int::one(), wp) - shl(&Int::one(), wp + 1 - s)),
    );
    {
        let mut cache = lock(&ZETA_INT_CACHE, HashMap::new);
        let store = cache.get(&s).is_none_or(|(cwp, _)| *cwp < wp);
        if store {
            cache.insert(s, (wp, from_man_exp(t.clone(), -wp - wp, 0, ROUND_FAST)));
        }
    }
    Ok(from_man_exp(t, -wp - wp, prec, rnd))
}

// ---------------------------------------------------------------------------
