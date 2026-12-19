use super::*;

// ---------------------------------------------------------------------------
// Logarithms

/// `agm_fixed(a, b, prec)` (the precision is unused).
pub(crate) fn agm_fixed(a: &Int, b: &Int) -> Int {
    let (mut a, mut b) = (a.clone(), b.clone());
    let mut i = 0;
    loop {
        let anew = shr(&(&a + &b), 1);
        if i > 4 && (&a - &anew).abs() < int(8) {
            return a;
        }
        b = isqrt_fast(&(&a * &b));
        a = anew;
        i += 1;
    }
}

pub(crate) fn log_agm(x: &Int, prec: i64) -> Int {
    let x2 = shr(&(x * x), prec);
    let (mut s, mut a, mut b) = (x2.clone(), x2.clone(), x2.clone());
    while !a.is_zero() {
        b = shr(&(&b * &x2), prec);
        a = shr(&(&a * &b), prec);
        s += &a;
    }
    s += shl(&Int::one(), prec);
    s = shr(&(&s * &s), prec - 2);
    s = shr(&(&s * isqrt_fast(&shl(x, prec))), prec);
    let (mut t, mut a, mut b) = (x.clone(), x.clone(), x.clone());
    while !a.is_zero() {
        b = shr(&(&b * &x2), prec);
        a = shr(&(&a * &b), prec);
        t += &a;
    }
    t = shl(&Int::one(), prec) + shl(&t, 1);
    t = shr(&(&t * &t), prec);
    let p = agm_fixed(&s, &t);
    floordiv(&shl(&pi_fixed(prec), prec), &p)
}

fn log_taylor(x: &Int, prec: i64, r: i64) -> Int {
    let mut x = x.clone();
    for _ in 0..r {
        x = isqrt_fast(&shl(&x, prec));
    }
    let one = shl(&Int::one(), prec);
    let mut v = floordiv(&shl(&(&x - &one), prec), &(&x + &one));
    let sign = v.is_negative();
    if sign {
        v = -v;
    }
    let v2 = shr(&(&v * &v), prec);
    let v4 = shr(&(&v2 * &v2), prec);
    let mut s0 = v.clone();
    let mut s1 = floordiv(&v, &int(3));
    v = shr(&(&v * &v4), prec);
    let mut k = 5i64;
    while !v.is_zero() {
        s0 += floordiv(&v, &int(k));
        k += 2;
        s1 += floordiv(&v, &int(k));
        v = shr(&(&v * &v4), prec);
        k += 2;
    }
    s1 = shr(&(s1 * &v2), prec);
    let s = shl(&(s0 + s1), 1 + r);
    if sign { -s } else { s }
}

pub(crate) fn log_taylor_cached(x: &Int, prec: i64) -> Int {
    static CACHE: OnceLock<Mutex<LogCache>> = OnceLock::new();
    let n = shr(x, prec - LOG_TAYLOR_SHIFT);
    let cached_prec = cache_prec_step(prec);
    let dprec = cached_prec - prec;
    let (a, log_a) = {
        let mut c = CACHE
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let key = (n.clone(), cached_prec);
        if let Some(v) = c.get(&key) {
            v.clone()
        } else {
            let a = shl(&n, cached_prec - LOG_TAYLOR_SHIFT);
            let log_a = log_taylor(&a, cached_prec, 8);
            c.insert(key, (a.clone(), log_a.clone()));
            (a, log_a)
        }
    };
    let a = shr(&a, dprec);
    let log_a = shr(&log_a, dprec);
    let u = floordiv(&shl(&(x - &a), prec), &a);
    let mut v = floordiv(&shl(&u, prec), &(shl(&int(2), prec) + &u));
    let v2 = shr(&(&v * &v), prec);
    let v4 = shr(&(&v2 * &v2), prec);
    let mut s0 = v.clone();
    let mut s1 = floordiv(&v, &int(3));
    v = shr(&(&v * &v4), prec);
    let mut k = 5i64;
    while !v.is_zero() {
        s0 += floordiv(&v, &int(k));
        k += 2;
        s1 += floordiv(&v, &int(k));
        v = shr(&(&v * &v4), prec);
        k += 2;
    }
    s1 = shr(&(s1 * &v2), prec);
    let s = shl(&(s0 + s1), 1);
    log_a + s
}

/// `mpf_log(x, prec, rnd)`.
pub fn mpf_log(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    crate::wide_mpf::mpf_log(x, prec, rnd)
}

/// `mpf_log_hypot(a, b, prec, rnd)`: `log(sqrt(a**2 + b**2))`.
pub fn mpf_log_hypot(a: &Mpf, b: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    let (a, b) = if b.man.is_zero() { (b, a) } else { (a, b) };
    if a.man.is_zero() {
        if b.man.is_zero() {
            if *a == Mpf::zero() && *b == Mpf::zero() {
                return Ok(Mpf::ninf());
            }
            if a.is_nan() || b.is_nan() {
                return Ok(Mpf::nan());
            }
            return Ok(Mpf::inf());
        }
        if *a == Mpf::zero() {
            return mpf_log(&mpf_abs(b, 0, ROUND_FAST), prec, rnd);
        }
        if a.is_nan() {
            return Ok(Mpf::nan());
        }
        return Ok(Mpf::inf());
    }
    let a2 = mpf_mul(a, a, 0, ROUND_FAST);
    let b2 = mpf_mul(b, b, 0, ROUND_FAST);
    let extra = 20;
    let mut h2 = mpf_add(&a2, &b2, prec + extra, ROUND_FAST);
    let cancelled = mpf_add(&h2, &Mpf::none(), 10, ROUND_FAST);
    let mag_cancelled = cancelled.exp.clone() + cancelled.bc;
    if cancelled == Mpf::zero() || mag_cancelled < (-extra).div_euclid(2) {
        h2 = mpf_add(
            &a2,
            &b2,
            crate::mpf::precision(&(prec + extra - a2.exp.clone().min(b2.exp.clone())))?,
            ROUND_FAST,
        );
    }
    Ok(mpf_shift(&mpf_log(&h2, prec, rnd)?, -1))
}

const MAX_LOG_INT_CACHE: u64 = 2000;

/// `log_int_fixed(n, prec, ln2)`: `log(n)` in fixed point, cached for
/// small `n` (intended for zeta sums).
pub fn log_int_fixed(n: u64, prec: i64, ln2: Option<&Int>) -> Int {
    static CACHE: OnceLock<Mutex<HashMap<u64, (Int, i64)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((value, vprec)) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&n) {
        if *vprec >= prec {
            return shr(value, vprec - prec);
        }
    }
    let wp = prec + 10;
    let v = if wp <= LOG_TAYLOR_SHIFT {
        let ln2 = match ln2 {
            Some(l) => l.clone(),
            None => ln2_fixed(wp),
        };
        let nb = int(n as i64);
        let r = bitcount(&nb);
        let x = shl(&nb, wp - r);
        log_taylor_cached(&x, wp) + int(r) * ln2
    } else {
        let l = mpf_log(&from_int(int(n as i64), 0, ROUND_FAST), wp + 5, ROUND_FAST)
            .expect("log of a positive integer");
        to_fixed(&l, wp)
    };
    if n < MAX_LOG_INT_CACHE {
        cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(n, (v.clone(), wp));
    }
    shr(&v, wp - prec)
}
