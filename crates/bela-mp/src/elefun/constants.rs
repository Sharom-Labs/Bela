use super::*;

// ---------------------------------------------------------------------------
// Constants

fn bsp_acot(q: &Int, a: i64, b: i64, hyperbolic: bool) -> (Int, Int, Int) {
    if b - a == 1 {
        let a1 = int(2 * a + 3);
        let q2 = &a1 * q * q;
        let p = if hyperbolic || a & 1 == 1 {
            Int::one()
        } else {
            -Int::one()
        };
        return (p, q2, a1);
    }
    let m = (a + b).div_euclid(2);
    let (p1, q1, r1) = bsp_acot(q, a, m, hyperbolic);
    let (p2, q2, r2) = bsp_acot(q, m, b, hyperbolic);
    (&q2 * &p1 + &r1 * &p2, q1 * q2, r1 * r2)
}

fn acot_fixed(a: &Int, prec: i64, hyperbolic: bool) -> Int {
    let n = (0.35 * (prec as f64) / to_f(a).ln() + 20.0) as i64;
    let (p, q, _) = bsp_acot(a, 0, n, hyperbolic);
    floordiv(&shl(&(p + &q), prec), &(q * a))
}

fn machin(coefs: &[(i64, i64)], prec: i64, hyperbolic: bool) -> Int {
    let extraprec = 10;
    let mut s = Int::zero();
    for &(a, b) in coefs {
        s += int(a) * acot_fixed(&int(b), prec + extraprec, hyperbolic);
    }
    shr(&s, extraprec)
}

fn ln2_raw(prec: i64) -> Int {
    machin(&[(18, 26), (-2, 4801), (8, 8749)], prec, true)
}
fn ln10_raw(prec: i64) -> Int {
    machin(&[(46, 31), (34, 49), (20, 161)], prec, true)
}

/// `ln2_fixed(prec)`.
pub fn ln2_fixed(prec: i64) -> Int {
    static M: Mutex<Option<Memo>> = Mutex::new(None);
    constant_memo(&M, ln2_raw, prec)
}

/// `ln10_fixed(prec)`.
pub fn ln10_fixed(prec: i64) -> Int {
    static M: Mutex<Option<Memo>> = Mutex::new(None);
    constant_memo(&M, ln10_raw, prec)
}

fn bs_chudnovsky(a: i64, b: i64) -> (Int, Int, Int) {
    let ca = int(13591409);
    let cb = int(545140134);
    let cc = int(640320);
    if b - a == 1 {
        let g = int(6 * b - 5) * int(2 * b - 1) * int(6 * b - 1);
        let p = floordiv(&(int(b).pow(3) * cc.pow(3)), &int(24));
        let sign = if b % 2 == 0 { Int::one() } else { -Int::one() };
        let q = sign * &g * (ca + cb * int(b));
        return (g, p, q);
    }
    let mid = (a + b).div_euclid(2);
    let (g1, p1, q1) = bs_chudnovsky(a, mid);
    let (g2, p2, q2) = bs_chudnovsky(mid, b);
    let p = &p1 * &p2;
    crate::int::may_stop(crate::int::bitcount(&p));
    let g = &g1 * &g2;
    let q = q1 * p2 + q2 * g1;
    (g, p, q)
}

fn pi_raw(prec: i64) -> Int {
    // mpmath's literal constants, not LOG2_10: they decide the term count.
    #[allow(clippy::approx_constant)]
    let n = ((prec as f64) / 3.3219280948 / 14.181647462 + 2.0) as i64;
    let (_, p, q) = bs_chudnovsky(0, n);
    let cc = int(640320);
    let sqrt_c = isqrt_fast(&shl(&cc, 2 * prec));
    floordiv(&(&p * &cc * sqrt_c), &((q + int(13591409) * &p) * int(12)))
}

/// `pi_fixed(prec)`: floor(pi * 2**prec).
pub fn pi_fixed(prec: i64) -> Int {
    static M: Mutex<Option<Memo>> = Mutex::new(None);
    constant_memo(&M, pi_raw, prec)
}

fn bspe(a: i64, b: i64) -> (Int, Int) {
    if b - a == 1 {
        return (Int::one(), int(b));
    }
    let m = (a + b).div_euclid(2);
    let (p1, q1) = bspe(a, m);
    let (p2, q2) = bspe(m, b);
    (p1 * &q2 + p2, q1 * q2)
}

fn e_raw(prec: i64) -> Int {
    let n = (1.1 * (prec as f64) / (prec as f64).ln() + 20.0) as i64;
    let (p, q) = bspe(0, n);
    floordiv(&shl(&(p + &q), prec), &q)
}

/// `e_fixed(prec)`.
pub fn e_fixed(prec: i64) -> Int {
    static M: Mutex<Option<Memo>> = Mutex::new(None);
    constant_memo(&M, e_raw, prec)
}

fn phi_raw(prec: i64) -> Int {
    let prec = prec + 10;
    let a = isqrt_fast(&shl(&int(5), 2 * prec)) + shl(&Int::one(), prec);
    shr(&a, 11)
}

/// `phi_fixed(prec)`.
pub fn phi_fixed(prec: i64) -> Int {
    static M: Mutex<Option<Memo>> = Mutex::new(None);
    constant_memo(&M, phi_raw, prec)
}

fn catalan_raw(prec: i64) -> Int {
    // gammazeta.py: a hypergeometric series for Catalan's constant
    let prec = prec + 20;
    let mut a = shl(&Int::one(), prec);
    let (mut s, mut t, mut n) = (Int::zero(), Int::one(), 1i64);
    while !t.is_zero() {
        crate::int::may_stop(prec);
        let nb = int(n);
        a *= int(32) * nb.pow(3) * int(2 * n - 1);
        a = floordiv(&a, &int(3 - 16 * n + 16 * n * n).pow(2));
        let sign = if (n - 1) % 2 == 0 {
            Int::one()
        } else {
            -Int::one()
        };
        t = floordiv(
            &(&a * sign * int(40 * n * n - 24 * n + 3)),
            &(nb.pow(3) * int(2 * n - 1)),
        );
        s += &t;
        n += 1;
    }
    shr(&s, 20 + 6)
}

/// `catalan_fixed(prec)` (from mpmath's `gammazeta.py`).
pub fn catalan_fixed(prec: i64) -> Int {
    static M: Mutex<Option<Memo>> = Mutex::new(None);
    constant_memo(&M, catalan_raw, prec)
}

fn euler_raw(prec: i64) -> Int {
    // gammazeta.py: the Brent-McMillan algorithm
    let extra = 30;
    let prec = prec + extra;
    let p =
        (((prec as f64 / 4.0) * std::f64::consts::LN_2).ln() / std::f64::consts::LN_2) as i64 + 1;
    let n = shl(&Int::one(), p);
    let n2 = &n * &n;
    let mut a = -(int(p) * ln2_fixed(prec));
    let mut u = a.clone();
    let mut b = shl(&Int::one(), prec);
    let mut v = b.clone();
    let mut k = 1i64;
    loop {
        crate::int::may_stop(prec);
        let kb = int(k);
        b = floordiv(&(&b * &n2), &(&kb * &kb));
        a = floordiv(&(floordiv(&(&a * &n2), &kb) + &b), &kb);
        u += &a;
        v += &b;
        if a.abs().max(b.abs()) < int(100) {
            break;
        }
        k += 1;
    }
    floordiv(&shl(&u, prec - extra), &v)
}

/// `euler_fixed(prec)` (from mpmath's `gammazeta.py`).
pub fn euler_fixed(prec: i64) -> Int {
    static M: Mutex<Option<Memo>> = Mutex::new(None);
    constant_memo(&M, euler_raw, prec)
}

pub fn mpf_euler(prec: i64, rnd: Rnd) -> Mpf {
    mpf_constant(euler_fixed, prec, rnd)
}
pub fn mpf_catalan(prec: i64, rnd: Rnd) -> Mpf {
    mpf_constant(catalan_fixed, prec, rnd)
}

pub fn mpf_pi(prec: i64, rnd: Rnd) -> Mpf {
    mpf_constant(pi_fixed, prec, rnd)
}
pub fn mpf_e(prec: i64, rnd: Rnd) -> Mpf {
    mpf_constant(e_fixed, prec, rnd)
}
pub fn mpf_ln2(prec: i64, rnd: Rnd) -> Mpf {
    mpf_constant(ln2_fixed, prec, rnd)
}
pub fn mpf_ln10(prec: i64, rnd: Rnd) -> Mpf {
    mpf_constant(ln10_fixed, prec, rnd)
}
pub fn mpf_phi(prec: i64, rnd: Rnd) -> Mpf {
    mpf_constant(phi_fixed, prec, rnd)
}
pub fn mpf_degree(prec: i64, rnd: Rnd) -> Mpf {
    mpf_constant(|p| floordiv(&pi_fixed(p), &int(180)), prec, rnd)
}

fn ln_sqrt2pi_raw(prec: i64) -> Int {
    let wp = prec + 10;
    // ln(sqrt(2*pi)) = ln(2*pi)/2
    let v = mpf_log(&mpf_shift(&mpf_pi(wp, ROUND_FAST), 1), wp, ROUND_FAST).expect("log of 2*pi");
    to_fixed(&v, prec - 1)
}

/// `ln_sqrt2pi_fixed(prec)`: `log(sqrt(2*pi))` in fixed point.
pub fn ln_sqrt2pi_fixed(prec: i64) -> Int {
    static M: Mutex<Option<Memo>> = Mutex::new(None);
    constant_memo(&M, ln_sqrt2pi_raw, prec)
}

fn sqrtpi_raw(prec: i64) -> Int {
    crate::int::sqrt_fixed(&pi_fixed(prec), prec)
}

/// `sqrtpi_fixed(prec)`: `sqrt(pi)` in fixed point.
pub fn sqrtpi_fixed(prec: i64) -> Int {
    static M: Mutex<Option<Memo>> = Mutex::new(None);
    constant_memo(&M, sqrtpi_raw, prec)
}

pub fn mpf_sqrtpi(prec: i64, rnd: Rnd) -> Mpf {
    mpf_constant(sqrtpi_fixed, prec, rnd)
}
pub fn mpf_ln_sqrt2pi(prec: i64, rnd: Rnd) -> Mpf {
    mpf_constant(ln_sqrt2pi_fixed, prec, rnd)
}
