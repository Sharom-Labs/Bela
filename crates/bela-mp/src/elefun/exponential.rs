use super::*;

// ---------------------------------------------------------------------------
// Exponential-type functions

/// `exponential_series(x, prec, type)`: type 0 gives `exp(x)`; 1 gives
/// `(cosh, sinh)`; 2 gives `(cos, sin)` (the second is `None` for type 0).
///
/// High-precision results are kept for a while (per thread, within a
/// budget of bits): evalf's precision loops and repeated sign queries ask
/// for the same series again.
pub(super) fn exponential_series(x: &Int, prec: i64, ty: u8) -> (Int, Option<Int>) {
    type Key = (Int, i64, u8);
    #[derive(Default)]
    struct Cache {
        map: HashMap<Key, (Int, Option<Int>)>,
        order: std::collections::VecDeque<(Key, u64)>,
        bits: u64,
    }
    // At most this many bits of keys and values are kept.
    const BUDGET: u64 = 1 << 26;
    thread_local! {
        static SERIES: std::cell::RefCell<Cache> = std::cell::RefCell::new(Cache::default());
    }
    if prec < 1000 {
        return exponential_series_uncached(x, prec, ty);
    }
    let key = (x.clone(), prec, ty);
    if let Some(v) = SERIES.with(|c| c.borrow().map.get(&key).cloned()) {
        return v;
    }
    let v = exponential_series_uncached(x, prec, ty);
    SERIES.with(|c| {
        let mut c = c.borrow_mut();
        let size = x.bits() + v.0.bits() + v.1.as_ref().map_or(0, Int::bits);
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
    v
}

fn exponential_series_uncached(x: &Int, prec: i64, ty: u8) -> (Int, Option<Int>) {
    let (mut x, sign) = if x.is_negative() {
        (-x.clone(), true)
    } else {
        (x.clone(), false)
    };
    let r0 = (0.5 * (prec as f64).powf(0.5)) as i64;
    let xmag = bitcount(&x) - prec;
    let r = 0.max(xmag + r0);
    let extra = 10 + 2 * r.max(-xmag);
    let wp = prec + extra;
    x = shl(&x, extra - r);
    let one = shl(&Int::one(), wp);
    let alt = ty == 2;
    let c = if prec < EXP_SERIES_U_CUTOFF {
        let x2 = shr(&(&x * &x), wp);
        let mut a = x2.clone();
        let x4 = shr(&(&x2 * &x2), wp);
        let (mut s0, mut s1) = (Int::zero(), Int::zero());
        let mut k = 2i64;
        while !a.is_zero() {
            a = floordiv(&a, &int((k - 1) * k));
            s0 += &a;
            k += 2;
            a = floordiv(&a, &int((k - 1) * k));
            s1 += &a;
            k += 2;
            a = shr(&(&a * &x4), wp);
        }
        s1 = shr(&(&x2 * s1), wp);
        if alt { s1 - s0 + &one } else { s1 + s0 + &one }
    } else {
        let u = (0.3 * (prec as f64).powf(0.35))
            .to_usize()
            .expect("exponential series count fits usize");
        let x2 = shr(&(&x * &x), wp);
        let mut a = x2.clone();
        let mut xpowers = vec![one.clone(), x2.clone()];
        for _ in 1..u {
            let next = shr(&(xpowers.last().unwrap() * &x2), wp);
            xpowers.push(next);
        }
        let mut sums = vec![Int::zero(); u];
        let mut k = 2i64;
        while !a.is_zero() {
            for s in sums.iter_mut() {
                a = floordiv(&a, &int((k - 1) * k));
                if alt && k & 2 != 0 {
                    *s -= &a;
                } else {
                    *s += &a;
                }
                k += 2;
            }
            a = shr(&(&a * xpowers.last().unwrap()), wp);
        }
        for i in 1..u {
            sums[i] = shr(&(&sums[i] * &xpowers[i]), wp);
        }
        sums.into_iter().fold(Int::zero(), |acc, s| acc + s) + &one
    };
    if ty == 0 {
        let s = isqrt_fast(&(&c * &c - shl(&one, wp)));
        let mut v = if sign { &c - s } else { &c + s };
        for _ in 0..r {
            v = shr(&(&v * &v), wp);
        }
        return (shr(&v, extra), None);
    }
    let pshift = wp - 1;
    let mut c = c;
    for _ in 0..r {
        c = shr(&(&c * &c), pshift) - &one;
    }
    let mut s = isqrt_fast(&(shl(&one, wp) - &c * &c).abs());
    if sign {
        s = -s;
    }
    (shr(&c, extra), Some(shr(&s, extra)))
}

/// `exp_basecase(x, prec)`.
pub(crate) fn exp_basecase(x: &Int, prec: i64) -> Int {
    if prec > EXP_COSH_CUTOFF {
        return exponential_series(x, prec, 0).0;
    }
    let mut r = ((prec as f64).powf(0.5)) as i64;
    let prec = prec + r;
    // Every Taylor coefficient is nonnegative, even for negative x.
    // Unsigned arithmetic avoids signed floor-division bookkeeping and
    // allocating a BigInt denominator for each small factorial factor.
    let shift = usize::try_from(prec).expect("exponential working precision fits usize");
    let mut s0 = num_bigint::BigUint::one() << shift;
    let mut s1 = s0.clone();
    let mut k = 2u64;
    let x2 = (x.magnitude() * x.magnitude()) >> shift;
    let mut a = x2.clone();
    while !a.is_zero() {
        a /= k;
        s0 += &a;
        k += 1;
        a /= k;
        s1 += &a;
        k += 1;
        a = (&a * &x2) >> shift;
    }
    if !x.is_negative() {
        s0 += (s1 * x.magnitude()) >> shift;
        for _ in 0..r {
            s0 = (&s0 * &s0) >> shift;
        }
        return Int::from(s0 >> usize::try_from(r).expect("exponential shift fits usize"));
    }
    // The odd part may be negative: retain Python's floor shift here.
    let s1 = shr(&(Int::from(s1) * x), prec);
    let mut s = Int::from(s0) + s1;
    let u = r;
    while r != 0 {
        s = shr(&(&s * &s), prec);
        r -= 1;
    }
    shr(&s, u)
}

/// `exp_expneg_basecase(x, prec)`: `(exp(x), exp(-x))`.
fn exp_expneg_basecase(x: &Int, prec: i64) -> (Int, Int) {
    if prec > EXP_COSH_CUTOFF {
        let (cosh, sinh) = exponential_series(x, prec, 1);
        let sinh = sinh.unwrap();
        return (&cosh + &sinh, cosh - sinh);
    }
    let a = exp_basecase(x, prec);
    let b = floordiv(&shl(&Int::one(), prec + prec), &a);
    (a, b)
}

/// `cos_sin_basecase(x, prec)` for `x` in `[0, pi/2)`.
pub(super) fn cos_sin_basecase(x: &Int, prec: i64) -> (Int, Int) {
    if prec > COS_SIN_CACHE_PREC {
        let (c, s) = exponential_series(x, prec, 2);
        return (c, s.unwrap());
    }
    static CACHE: OnceLock<Mutex<HashMap<Int, (Int, Int)>>> = OnceLock::new();
    let precs = prec - COS_SIN_CACHE_STEP;
    let t = shr(x, precs);
    let (cos_t, sin_t) = {
        let mut c = CACHE
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(v) = c.get(&t) {
            v.clone()
        } else {
            let w = shl(&t, 10 + COS_SIN_CACHE_PREC - COS_SIN_CACHE_STEP);
            let (cos_w, sin_w) = exponential_series(&w, 10 + COS_SIN_CACHE_PREC, 2);
            let v = (shr(&cos_w, 10), shr(&sin_w.unwrap(), 10));
            c.insert(t.clone(), v.clone());
            v
        }
    };
    let offset = COS_SIN_CACHE_PREC - prec;
    let cos_t = shr(&cos_t, offset);
    let sin_t = shr(&sin_t, offset);
    let x = x - shl(&t, precs);
    let mut cos = shl(&Int::one(), prec);
    let mut sin = x.clone();
    let mut k = 2i64;
    let mut a = -shr(&(&x * &x), prec);
    while !a.is_zero() {
        a = floordiv(&a, &int(k));
        cos += &a;
        k += 1;
        a = shr(&(&a * &x), prec);
        a = floordiv(&a, &int(k));
        sin += &a;
        k += 1;
        a = -shr(&(&a * &x), prec);
    }
    (
        shr(&(&cos * &cos_t - &sin * &sin_t), prec),
        shr(&(&sin * &cos_t + &cos * &sin_t), prec),
    )
}

/// `mpf_exp(x, prec, rnd)`.
pub fn mpf_exp(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    crate::mpf::finish(crate::wide_mpf::mpf_exp(x, prec, rnd))
}

/// `mpf_cosh_sinh(x, prec, rnd)`: `(cosh(x), sinh(x))`.
pub fn mpf_cosh_sinh(x: &Mpf, prec: i64, rnd: Rnd) -> (Mpf, Mpf) {
    match cosh_sinh_impl(x, prec, rnd, false) {
        CoshSinh::Pair(c, s) => (c, s),
        CoshSinh::Tanh(_) => unreachable!(),
    }
}

/// `mpf_tanh(x, prec, rnd)`.
pub fn mpf_tanh(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    match cosh_sinh_impl(x, prec, rnd, true) {
        CoshSinh::Tanh(t) => t,
        CoshSinh::Pair(..) => unreachable!(),
    }
}

pub fn mpf_cosh(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    mpf_cosh_sinh(x, prec, rnd).0
}

pub fn mpf_sinh(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    mpf_cosh_sinh(x, prec, rnd).1
}

enum CoshSinh {
    Pair(Mpf, Mpf),
    Tanh(Mpf),
}

fn cosh_sinh_impl(x: &Mpf, prec: i64, rnd: Rnd, tanh: bool) -> CoshSinh {
    let (sign, man, exp, bc) = (x.sign, &x.man, x.exp.clone(), x.bc);
    if x.is_special() {
        if tanh {
            return CoshSinh::Tanh(if x.is_inf() {
                Mpf::one()
            } else if x.is_ninf() {
                Mpf::none()
            } else {
                Mpf::nan()
            });
        }
        if x.is_inf() {
            return CoshSinh::Pair(Mpf::inf(), Mpf::inf());
        }
        if x.is_ninf() {
            return CoshSinh::Pair(Mpf::inf(), Mpf::ninf());
        }
        return CoshSinh::Pair(Mpf::nan(), Mpf::nan());
    }
    let mag = &exp + bc;
    let mut wp = prec + 14;
    if mag < -4 {
        if mag < -wp {
            if tanh {
                return CoshSinh::Tanh(mpf_perturb(x, 1 - sign, prec, rnd));
            }
            let cosh = mpf_perturb(&Mpf::one(), 0, prec, rnd);
            let sinh = mpf_perturb(x, sign, prec, rnd);
            return CoshSinh::Pair(cosh, sinh);
        }
        wp += (-&mag)
            .to_i64()
            .expect("small magnitude bounded by working precision");
    }
    // mpmath constructs 1 << (mag-1) before taking the saturation
    // shortcut, even for tanh. Preserve its shift-count failure rather than
    // silently returning a mathematically valid rounded +/-1.
    if mag > 10 && (&mag - 1).to_i64().is_none() {
        let error = match crate::int::check_shl(&Int::one(), &mag - 1) {
            Err(crate::mpf::MpError::ShiftOverflow) => crate::mpf::MpError::ShiftOverflow,
            _ => crate::mpf::MpError::Overflow,
        };
        crate::mpf::defer(error);
        return if tanh {
            CoshSinh::Tanh(Mpf::nan())
        } else {
            CoshSinh::Pair(Mpf::nan(), Mpf::nan())
        };
    }
    if mag > 10
        && 3 * (1i128
            << (&mag - 1)
                .min(crate::exponent::Exponent::from(120))
                .to_i64()
                .expect("clamped shift"))
            > wp as i128
    {
        if tanh {
            let v = if sign == 1 { Mpf::none() } else { Mpf::one() };
            return CoshSinh::Tanh(mpf_perturb(&v, 1 - sign, prec, rnd));
        }
        let c = mpf_shift(&mpf_exp(&mpf_abs(x, 0, ROUND_FAST), prec, rnd), -1);
        let s = if sign == 1 {
            mpf_neg(&c, 0, ROUND_FAST)
        } else {
            c.clone()
        };
        return CoshSinh::Pair(c, s);
    }
    let mag = mag.to_i64().expect("large cosh/sinh used exp path");
    let exp = exp.to_i64().expect("moderate cosh/sinh argument");
    let (t, n) = if mag > 1 {
        let wpmod = wp + mag;
        let offset = exp + wpmod;
        let t = if offset >= 0 {
            shl(man, offset)
        } else {
            shr(man, -offset)
        };
        let lg2 = ln2_fixed(wpmod);
        let (n, t) = t.div_mod_floor(&lg2);
        (
            shr(&t, mag),
            n.to_i64().expect("a larger |x| went through mpf_exp above"),
        )
    } else {
        let offset = exp + wp;
        let t = if offset >= 0 {
            shl(man, offset)
        } else {
            shr(man, -offset)
        };
        (t, 0)
    };
    let (a, b) = exp_expneg_basecase(&t, wp);
    let bs = shr(&b, 2 * n);
    let cosh = &a + &bs;
    let mut sinh = &a - &bs;
    if sign == 1 {
        sinh = -sinh;
    }
    if tanh {
        let man = floordiv(&shl(&sinh, wp), &cosh);
        return CoshSinh::Tanh(from_man_exp(man, -wp, prec, rnd));
    }
    let cosh = from_man_exp(cosh, n - wp - 1, prec, rnd);
    let sinh = from_man_exp(sinh, n - wp - 1, prec, rnd);
    CoshSinh::Pair(cosh, sinh)
}
