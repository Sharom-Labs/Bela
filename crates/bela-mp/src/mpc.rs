//! Complex numbers as `(re, im)` pairs of mpfs: mpmath's `libmpc.py`,
//! ported function by function.

use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::elefun::*;
use crate::int::{Int, giant_steps, lshift, rshift, shl};
use crate::mpf::*;
use crate::wide_mpf::{add_products, div_pair};

/// A complex mpf value `(re, im)`.
pub type Mpc = (Mpf, Mpf);

fn reciprocal_rnd(rnd: Rnd) -> Rnd {
    match rnd {
        Rnd::Down => Rnd::Up,
        Rnd::Up => Rnd::Down,
        Rnd::Floor => Rnd::Ceiling,
        Rnd::Ceiling => Rnd::Floor,
        Rnd::Nearest => Rnd::Nearest,
    }
}

pub fn mpc_one() -> Mpc {
    (Mpf::one(), Mpf::zero())
}

pub fn mpc_zero() -> Mpc {
    (Mpf::zero(), Mpf::zero())
}

/// `mpc_is_inf(z)`: either part infinite.
pub fn mpc_is_inf(z: &Mpc) -> bool {
    z.0.is_inf() || z.0.is_ninf() || z.1.is_inf() || z.1.is_ninf()
}

/// `mpc_is_infnan(z)`: either part infinite or nan.
pub fn mpc_is_infnan(z: &Mpc) -> bool {
    mpc_is_inf(z) || z.0.is_nan() || z.1.is_nan()
}

pub fn mpc_conjugate(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    (z.0.clone(), mpf_neg(&z.1, prec, rnd))
}

pub fn mpc_add(z: &Mpc, w: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    (
        mpf_add(&z.0, &w.0, prec, rnd),
        mpf_add(&z.1, &w.1, prec, rnd),
    )
}

pub fn mpc_add_mpf(z: &Mpc, x: &Mpf, prec: i64, rnd: Rnd) -> Mpc {
    (mpf_add(&z.0, x, prec, rnd), z.1.clone())
}

pub fn mpc_sub(z: &Mpc, w: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    (
        mpf_sub(&z.0, &w.0, prec, rnd),
        mpf_sub(&z.1, &w.1, prec, rnd),
    )
}

pub fn mpc_sub_mpf(z: &Mpc, p: &Mpf, prec: i64, rnd: Rnd) -> Mpc {
    (mpf_sub(&z.0, p, prec, rnd), z.1.clone())
}

pub fn mpc_pos(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    (mpf_pos(&z.0, prec, rnd), mpf_pos(&z.1, prec, rnd))
}

pub fn mpc_neg(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    (mpf_neg(&z.0, prec, rnd), mpf_neg(&z.1, prec, rnd))
}

pub fn mpc_shift(z: &Mpc, n: impl Into<crate::exponent::Exponent>) -> Mpc {
    let n = n.into();
    (mpf_shift(&z.0, n.clone()), mpf_shift(&z.1, n))
}

/// `mpc_abs(z)`: `|z|` as an mpf.
pub fn mpc_abs(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    mpf_hypot(&z.0, &z.1, prec, rnd)
}

/// `mpc_arg(z)`.
pub fn mpc_arg(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    mpf_atan2(&z.1, &z.0, prec, rnd)
}

pub fn mpc_floor(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    (mpf_floor(&z.0, prec, rnd), mpf_floor(&z.1, prec, rnd))
}

pub fn mpc_ceil(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    (mpf_ceil(&z.0, prec, rnd), mpf_ceil(&z.1, prec, rnd))
}

pub fn mpc_nint(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    (mpf_nint(&z.0, prec, rnd), mpf_nint(&z.1, prec, rnd))
}

pub fn mpc_mul(z: &Mpc, w: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let (a, b) = z;
    let (c, d) = w;
    let p = mpf_mul(a, c, 0, ROUND_FAST);
    let q = mpf_mul(b, d, 0, ROUND_FAST);
    let r = mpf_mul(a, d, 0, ROUND_FAST);
    let s = mpf_mul(b, c, 0, ROUND_FAST);
    (
        add_products(p, q, prec, rnd, true),
        add_products(r, s, prec, rnd, false),
    )
}

pub fn mpc_square(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let (a, b) = z;
    let p = mpf_mul(a, a, 0, ROUND_FAST);
    let q = mpf_mul(b, b, 0, ROUND_FAST);
    let r = mpf_mul(a, b, prec, rnd);
    (mpf_sub(&p, &q, prec, rnd), mpf_shift(&r, 1))
}

pub fn mpc_mul_mpf(z: &Mpc, p: &Mpf, prec: i64, rnd: Rnd) -> Mpc {
    (mpf_mul(&z.0, p, prec, rnd), mpf_mul(&z.1, p, prec, rnd))
}

/// `mpc_mul_imag_mpf(z, x)`: `z * I*x`.
pub fn mpc_mul_imag_mpf(z: &Mpc, x: &Mpf, prec: i64, rnd: Rnd) -> Mpc {
    (
        mpf_neg(&mpf_mul(&z.1, x, prec, rnd), 0, ROUND_FAST),
        mpf_mul(&z.0, x, prec, rnd),
    )
}

pub fn mpc_mul_int(z: &Mpc, n: &Int, prec: i64, rnd: Rnd) -> Mpc {
    (
        mpf_mul_int(&z.0, n, prec, rnd),
        mpf_mul_int(&z.1, n, prec, rnd),
    )
}

pub fn mpc_div(z: &Mpc, w: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = z;
    let (c, d) = w;
    let wp = prec + 10;
    let f = |x: &Mpf, y: &Mpf| mpf_mul(x, y, 0, ROUND_FAST);
    let mag = add_products(f(c, c), f(d, d), wp, ROUND_FAST, false);
    let t = add_products(f(a, c), f(b, d), wp, ROUND_FAST, false);
    let u = add_products(f(b, c), f(a, d), wp, ROUND_FAST, true);
    div_pair(&t, &u, &mag, prec, rnd)
}

pub fn mpc_div_mpf(z: &Mpc, p: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    Ok((mpf_div(&z.0, p, prec, rnd)?, mpf_div(&z.1, p, prec, rnd)?))
}

pub fn mpc_reciprocal(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = z;
    let m = mpf_add(
        &mpf_mul(a, a, 0, ROUND_FAST),
        &mpf_mul(b, b, 0, ROUND_FAST),
        prec + 10,
        ROUND_FAST,
    );
    let re = mpf_div(a, &m, prec, rnd)?;
    let im = mpf_neg(&mpf_div(b, &m, prec, rnd)?, 0, ROUND_FAST);
    Ok((re, im))
}

/// `mpc_mpf_div(p, z)`: the real `p` divided by `z`.
pub fn mpc_mpf_div(p: &Mpf, z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = z;
    let m = mpf_add(
        &mpf_mul(a, a, 0, ROUND_FAST),
        &mpf_mul(b, b, 0, ROUND_FAST),
        prec + 10,
        ROUND_FAST,
    );
    let re = mpf_div(&mpf_mul(a, p, 0, ROUND_FAST), &m, prec, rnd)?;
    let im = mpf_div(
        &mpf_neg(&mpf_mul(b, p, 0, ROUND_FAST), 0, ROUND_FAST),
        &m,
        prec,
        rnd,
    )?;
    Ok((re, im))
}

/// `complex_int_pow(a, b, n)`: `(a + b*I)**n` exactly, for `n >= 0`.
pub fn complex_int_pow(a: &Int, b: &Int, n: i64) -> (Int, Int) {
    let (mut wre, mut wim) = (Int::one(), Int::zero());
    let (mut a, mut b) = (a.clone(), b.clone());
    let mut n = n;
    while n != 0 {
        if n & 1 == 1 {
            let nre = &wre * &a - &wim * &b;
            let nim = &wim * &a + &wre * &b;
            wre = nre;
            wim = nim;
            n -= 1;
        }
        let na = &a * &a - &b * &b;
        let nb = Int::from(2) * &a * &b;
        a = na;
        b = nb;
        n /= 2;
    }
    (wre, wim)
}

pub fn mpc_pow(z: &Mpc, w: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    if w.1 == Mpf::zero() {
        return mpc_pow_mpf(z, &w.0, prec, rnd);
    }
    let l = mpc_log(z, prec + 10, ROUND_FAST)?;
    Ok(mpc_exp(&mpc_mul(&l, w, prec + 10, ROUND_FAST), prec, rnd))
}

pub fn mpc_pow_mpf(z: &Mpc, p: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    if p.exp.clone() >= 0 {
        let n = shl(&p.man, p.exp.clone());
        let n = if p.sign == 1 { -n } else { n };
        return mpc_pow_int(z, &n, prec, rnd);
    }
    if p.exp.clone() == -1 {
        let sqrtz = mpc_sqrt(z, prec + 10, ROUND_FAST)?;
        let n = if p.sign == 1 {
            -p.man.clone()
        } else {
            p.man.clone()
        };
        return mpc_pow_int(&sqrtz, &n, prec, rnd);
    }
    let l = mpc_log(z, prec + 10, ROUND_FAST)?;
    Ok(mpc_exp(
        &mpc_mul_mpf(&l, p, prec + 10, ROUND_FAST),
        prec,
        rnd,
    ))
}

pub fn mpc_pow_int(z: &Mpc, n: &Int, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = z;
    if *b == Mpf::zero() {
        return Ok((mpf_pow_int(a, n, prec, rnd)?, Mpf::zero()));
    }
    if *a == Mpf::zero() {
        let v = mpf_pow_int(b, n, prec, rnd)?;
        let m = n.mod_floor_i64(4);
        return Ok(match m {
            0 => (v, Mpf::zero()),
            1 => (Mpf::zero(), v),
            2 => (mpf_neg(&v, 0, ROUND_FAST), Mpf::zero()),
            _ => (Mpf::zero(), mpf_neg(&v, 0, ROUND_FAST)),
        });
    }
    if n.is_zero() {
        return Ok(mpc_one());
    }
    if n.is_one() {
        return Ok(mpc_pos(z, prec, rnd));
    }
    if *n == Int::from(2) {
        return Ok(mpc_square(z, prec, rnd));
    }
    if *n == Int::from(-1) {
        return mpc_reciprocal(z, prec, rnd);
    }
    if n.is_negative() {
        let p = mpc_pow_int(z, &-n.clone(), prec + 4, ROUND_FAST)?;
        return mpc_reciprocal(&p, prec, rnd);
    }
    let mut aman = if a.sign == 1 {
        -a.man.clone()
    } else {
        a.man.clone()
    };
    let mut bman = if b.sign == 1 {
        -b.man.clone()
    } else {
        b.man.clone()
    };
    let (mut aexp, mut bexp) = (a.exp.clone(), b.exp.clone());
    let de = &aexp - &bexp;
    let abs_de = de.abs();
    // Choose the bounded exact path before narrowing the integer power.
    // Large powers use log/exp and do not need a machine-word exponent.
    let exact_size = crate::exponent::Exponent::from(n.clone()) * (abs_de + a.bc.max(b.bc));
    if exact_size < 10000 {
        let nn = n.to_i64().ok_or(MpError::Value("exponent overflow"))?;
        if de > 0 {
            aman = shl(&aman, de);
            aexp = bexp.clone();
        } else {
            bman = shl(&bman, -de);
            bexp = aexp.clone();
        }
        let (re, im) = complex_int_pow(&aman, &bman, nn);
        return Ok((
            from_man_exp(re, nn * aexp, prec, rnd),
            from_man_exp(im, nn * bexp, prec, rnd),
        ));
    }
    let l = mpc_log(z, prec + 10, ROUND_FAST)?;
    Ok(mpc_exp(
        &mpc_mul_int(&l, n, prec + 10, ROUND_FAST),
        prec,
        rnd,
    ))
}

trait ModFloor4 {
    fn mod_floor_i64(&self, m: i64) -> i64;
}

impl ModFloor4 for Int {
    fn mod_floor_i64(&self, m: i64) -> i64 {
        num_integer::Integer::mod_floor(self, &Int::from(m))
            .to_i64()
            .unwrap()
    }
}

/// `mpc_sqrt(z)`: the principal square root.
pub fn mpc_sqrt(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = z;
    if *b == Mpf::zero() {
        if *a == Mpf::zero() {
            return Ok(z.clone());
        }
        if a.sign == 1 {
            let im = mpf_sqrt(&mpf_neg(a, 0, ROUND_FAST), prec, rnd)?;
            return Ok((Mpf::zero(), im));
        }
        return Ok((mpf_sqrt(a, prec, rnd)?, Mpf::zero()));
    }
    let wp = prec + 20;
    if a.sign == 0 {
        let t = mpf_add(&mpc_abs(z, wp, ROUND_FAST)?, a, wp, ROUND_FAST);
        let u = mpf_shift(&t, -1);
        let re = mpf_sqrt(&u, prec, rnd)?;
        let v = mpf_shift(&t, 1);
        let w = mpf_sqrt(&v, wp, ROUND_FAST)?;
        let im = mpf_div(b, &w, prec, rnd)?;
        Ok((re, im))
    } else {
        let t = mpf_sub(&mpc_abs(z, wp, ROUND_FAST)?, a, wp, ROUND_FAST);
        let u = mpf_shift(&t, -1);
        let mut im = mpf_sqrt(&u, prec, rnd)?;
        let v = mpf_shift(&t, 1);
        let w = mpf_sqrt(&v, wp, ROUND_FAST)?;
        let mut re = mpf_div(b, &w, prec, rnd)?;
        if b.sign == 1 {
            re = mpf_neg(&re, 0, ROUND_FAST);
            im = mpf_neg(&im, 0, ROUND_FAST);
        }
        Ok((re, im))
    }
}

/// CPython's `complex.__pow__` for a real exponent (`_Py_c_pow`).
fn py_complex_pow(re: f64, im: f64, e: f64) -> (f64, f64) {
    if e == 0.0 {
        return (1.0, 0.0);
    }
    if re == 0.0 && im == 0.0 {
        return (0.0, 0.0);
    }
    let vabs = re.hypot(im);
    let len = vabs.powf(e);
    let at = im.atan2(re);
    let phase = at * e;
    (len * phase.cos(), len * phase.sin())
}

fn trunc_int(f: f64) -> Int {
    let t = f.trunc();
    if t.abs() < 9.0e15 {
        return Int::from(t as i64);
    }
    let bits = t.to_bits();
    let e = ((bits >> 52) & 0x7ff) as i64 - 1075;
    let m = Int::from((bits & ((1u64 << 52) - 1)) | (1u64 << 52));
    let v = if e >= 0 {
        shl(&m, e)
    } else {
        crate::int::shr(&m, -e)
    };
    if t < 0.0 { -v } else { v }
}

fn mpc_nthroot_fixed(a: &Int, b: &Int, n: i64, prec: i64) -> MpResult<(Int, Int)> {
    let start = 50;
    let a1 = rshift(a, prec - n * start);
    let b1 = rshift(b, prec - n * start);
    let (fa, fb) = (
        a1.to_f64().unwrap_or(f64::INFINITY),
        b1.to_f64().unwrap_or(f64::INFINITY),
    );
    let (mut re, mut im) = if fa.is_finite() && fb.is_finite() {
        let (r, i) = py_complex_pow(fa, fb, 1.0 / n as f64);
        (trunc_int(r), trunc_int(i))
    } else {
        let a1 = from_int(a1, start, ROUND_FAST);
        let b1 = from_int(b1, start, ROUND_FAST);
        let fnn = from_int(n, 0, ROUND_FAST);
        let nth = mpf_rdiv_int(&Int::one(), &fnn, start, ROUND_FAST)?;
        let (r, i) = mpc_pow(&(a1, b1), &(nth, Mpf::zero()), start, ROUND_FAST)?;
        (to_int(&r, None)?, to_int(&i, None)?)
    };
    let extra = 10;
    let mut prevp = start;
    let extra1 = n;
    let fl = |x: &Int, y: &Int| num_integer::Integer::div_floor(x, y);
    for p in giant_steps(start, prec + extra, 2) {
        let (re2, im2) = complex_int_pow(&re, &im, n - 1);
        let re2 = rshift(&re2, (n - 1) * prevp - p - extra1);
        let im2 = rshift(&im2, (n - 1) * prevp - p - extra1);
        let r4 = crate::int::shr(&(&re2 * &re2 + &im2 * &im2), p + extra1);
        let ap = rshift(a, prec - p);
        let bp = rshift(b, prec - p);
        let rec = crate::int::shr(&(&ap * &re2 + &bp * &im2), p);
        let imc = crate::int::shr(&(-&ap * &im2 + &bp * &re2), p);
        let reb = fl(&shl(&rec, p), &r4);
        let imb = fl(&shl(&imc, p), &r4);
        re = fl(
            &(reb + Int::from(n - 1) * lshift(&re, p - prevp)),
            &Int::from(n),
        );
        im = fl(
            &(imb + Int::from(n - 1) * lshift(&im, p - prevp)),
            &Int::from(n),
        );
        prevp = p;
    }
    Ok((re, im))
}

/// `mpc_nthroot(z, n)`.
pub fn mpc_nthroot(z: &Mpc, n: i64, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = z;
    if a.sign == 0 && *b == Mpf::zero() {
        return Ok((mpf_nthroot(a, n, prec, rnd)?, Mpf::zero()));
    }
    if n < 2 {
        if n == 0 {
            return Ok(mpc_one());
        }
        if n == 1 {
            return Ok(mpc_pos(z, prec, rnd));
        }
        if n == -1 {
            return mpc_div(&mpc_one(), z, prec, rnd);
        }
        let inverse = mpc_nthroot(z, -n, prec + 5, reciprocal_rnd(rnd))?;
        return mpc_div(&mpc_one(), &inverse, prec, rnd);
    }
    if n <= 20 {
        let prec2 = (1.2 * (prec + 10) as f64) as i64;
        let pf = mpc_abs(z, prec, ROUND_FAST)?;
        if pf.exp.clone() + pf.bc > -10 && pf.exp.clone() + pf.bc < prec {
            let af = to_fixed(a, prec2);
            let bf = to_fixed(b, prec2);
            let (re, im) = mpc_nthroot_fixed(&af, &bf, n, prec2)?;
            let extra = 10;
            let re = from_man_exp(re, -prec2 - extra, prec2, rnd);
            let im = from_man_exp(im, -prec2 - extra, prec2, rnd);
            return Ok((re, im));
        }
    }
    let fnn = from_int(n, 0, ROUND_FAST);
    let prec2 = prec + 10 + 10;
    let nth = mpf_rdiv_int(&Int::one(), &fnn, prec2, ROUND_FAST)?;
    let (re, im) = mpc_pow(z, &(nth, Mpf::zero()), prec2, rnd)?;
    let re = normalize(re.sign, re.man, re.exp.clone(), re.bc, prec, rnd);
    let im = normalize(im.sign, im.man, im.exp.clone(), im.bc, prec, rnd);
    Ok((re, im))
}

pub fn mpc_cbrt(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    mpc_nthroot(z, 3, prec, rnd)
}

/// `mpc_exp(z)`: `exp(a) * (cos(b) + I*sin(b))`.
pub fn mpc_exp(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let (a, b) = z;
    if *a == Mpf::zero() {
        return mpf_cos_sin_pair(b, prec, rnd);
    }
    if *b == Mpf::zero() {
        return (mpf_exp(a, prec, rnd), Mpf::zero());
    }
    let mag = mpf_exp(a, prec + 4, rnd);
    let (c, s) = mpf_cos_sin_pair(b, prec + 4, rnd);
    (mpf_mul(&mag, &c, prec, rnd), mpf_mul(&mag, &s, prec, rnd))
}

/// `mpc_log(z)`: `log|z| + I*arg(z)`.
pub fn mpc_log(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let re = mpf_log_hypot(&z.0, &z.1, prec, rnd)?;
    let im = mpc_arg(z, prec, rnd)?;
    Ok((re, im))
}

pub fn mpc_cos(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let (a, b) = z;
    if *b == Mpf::zero() {
        return (mpf_cos(a, prec, rnd), Mpf::zero());
    }
    if *a == Mpf::zero() {
        return (mpf_cosh(b, prec, rnd), Mpf::zero());
    }
    let wp = prec + 6;
    let (c, s) = mpf_cos_sin_pair(a, wp, ROUND_FAST);
    let (ch, sh) = mpf_cosh_sinh(b, wp, ROUND_FAST);
    let re = mpf_mul(&c, &ch, prec, rnd);
    let im = mpf_mul(&s, &sh, prec, rnd);
    (re, mpf_neg(&im, 0, ROUND_FAST))
}

pub fn mpc_sin(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let (a, b) = z;
    if *b == Mpf::zero() {
        return (mpf_sin(a, prec, rnd), Mpf::zero());
    }
    if *a == Mpf::zero() {
        return (Mpf::zero(), mpf_sinh(b, prec, rnd));
    }
    let wp = prec + 6;
    let (c, s) = mpf_cos_sin_pair(a, wp, ROUND_FAST);
    let (ch, sh) = mpf_cosh_sinh(b, wp, ROUND_FAST);
    (mpf_mul(&s, &ch, prec, rnd), mpf_mul(&c, &sh, prec, rnd))
}

pub fn mpc_tan(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = z;
    if *b == Mpf::zero() {
        return Ok((mpf_tan(a, prec, rnd)?, Mpf::zero()));
    }
    if *a == Mpf::zero() {
        return Ok((Mpf::zero(), mpf_tanh(b, prec, rnd)));
    }
    let wp = prec + 15;
    let a = mpf_shift(a, 1);
    let b = mpf_shift(b, 1);
    let (c, s) = mpf_cos_sin_pair(&a, wp, ROUND_FAST);
    let (ch, sh) = mpf_cosh_sinh(&b, wp, ROUND_FAST);
    let mag = mpf_add(&c, &ch, wp, ROUND_FAST);
    Ok((
        mpf_div(&s, &mag, prec, rnd)?,
        mpf_div(&sh, &mag, prec, rnd)?,
    ))
}

fn cos_sin_pi_pair(x: &Mpf, prec: i64, rnd: Rnd) -> (Mpf, Mpf) {
    mpf_cos_sin(x, prec, rnd, CosSin::Both, true)
        .expect("no poles")
        .pair()
}

pub fn mpc_cos_pi(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let (a, b) = z;
    if *b == Mpf::zero() {
        return (mpf_cos_pi(a, prec, rnd), Mpf::zero());
    }
    let b = mpf_mul(b, &mpf_pi(prec + 5, ROUND_FAST), prec + 5, ROUND_FAST);
    if *a == Mpf::zero() {
        return (mpf_cosh(&b, prec, rnd), Mpf::zero());
    }
    let wp = prec + 6;
    let (c, s) = cos_sin_pi_pair(a, wp, ROUND_FAST);
    let (ch, sh) = mpf_cosh_sinh(&b, wp, ROUND_FAST);
    let re = mpf_mul(&c, &ch, prec, rnd);
    let im = mpf_mul(&s, &sh, prec, rnd);
    (re, mpf_neg(&im, 0, ROUND_FAST))
}

pub fn mpc_sin_pi(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let (a, b) = z;
    if *b == Mpf::zero() {
        return (mpf_sin_pi(a, prec, rnd), Mpf::zero());
    }
    let b = mpf_mul(b, &mpf_pi(prec + 5, ROUND_FAST), prec + 5, ROUND_FAST);
    if *a == Mpf::zero() {
        return (Mpf::zero(), mpf_sinh(&b, prec, rnd));
    }
    let wp = prec + 6;
    let (c, s) = cos_sin_pi_pair(a, wp, ROUND_FAST);
    let (ch, sh) = mpf_cosh_sinh(&b, wp, ROUND_FAST);
    (mpf_mul(&s, &ch, prec, rnd), mpf_mul(&c, &sh, prec, rnd))
}

/// `mpc_cosh(z) = cos(z*I)`.
pub fn mpc_cosh(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    mpc_cos(&(z.1.clone(), mpf_neg(&z.0, 0, ROUND_FAST)), prec, rnd)
}

/// `mpc_sinh(z) = -I*sin(z*I)`.
pub fn mpc_sinh(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let (b, a) = mpc_sin(&(z.1.clone(), z.0.clone()), prec, rnd);
    (a, b)
}

/// `mpc_tanh(z) = -I*tan(z*I)`.
pub fn mpc_tanh(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (b, a) = mpc_tan(&(z.1.clone(), z.0.clone()), prec, rnd)?;
    Ok((a, b))
}

/// `mpc_atan(z) = (I/2)*(log(1 - I*z) - log(1 + I*z))`.
pub fn mpc_atan(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = z;
    let wp = prec + 15;
    let x = (
        mpf_add(&Mpf::one(), b, wp, ROUND_FAST),
        mpf_neg(a, 0, ROUND_FAST),
    );
    let y = (mpf_sub(&Mpf::one(), b, wp, ROUND_FAST), a.clone());
    let l1 = mpc_log(&x, wp, ROUND_FAST)?;
    let l2 = mpc_log(&y, wp, ROUND_FAST)?;
    let (a, b) = mpc_sub(&l1, &l2, prec, rnd);
    let mut v = (
        mpf_neg(&mpf_shift(&b, -1), 0, ROUND_FAST),
        mpf_shift(&a, -1),
    );
    if v.1.is_nan() && mpc_is_inf(z) {
        v = (v.0, Mpf::zero());
    }
    Ok(v)
}

fn acos_asin(z: &Mpc, prec: i64, rnd: Rnd, n: u8) -> MpResult<Mpc> {
    let beta_crossover = from_float(0.6417, 53, ROUND_FAST);
    let alpha_crossover = from_float(1.5, 53, ROUND_FAST);
    let f = ROUND_FAST;
    let (a, b) = (z.0.clone(), z.1.clone());
    let wp = prec + 10;
    if b == Mpf::zero() {
        let am = mpf_sub(&Mpf::one(), &mpf_abs(&a, 0, f), wp, f);
        if am.sign == 0 {
            if n == 0 {
                return Ok((mpf_acos(&a, prec, rnd)?, Mpf::zero()));
            }
            return Ok((mpf_asin(&a, prec, rnd)?, Mpf::zero()));
        }
        if a.sign == 1 {
            let pi = mpf_pi(prec, rnd);
            let c = mpf_acosh(&mpf_neg(&a, 0, f), prec, rnd)?;
            if n == 0 {
                return Ok((pi, mpf_neg(&c, 0, f)));
            }
            return Ok((mpf_neg(&mpf_shift(&pi, -1), 0, f), c));
        }
        let c = mpf_acosh(&a, prec, rnd)?;
        if n == 0 {
            return Ok((Mpf::zero(), c));
        }
        let pi = mpf_pi(prec, rnd);
        return Ok((mpf_shift(&pi, -1), mpf_neg(&c, 0, f)));
    }
    let (mut a, mut b) = (a, b);
    let (mut asign, mut bsign) = (false, false);
    if a.sign == 1 {
        a = mpf_neg(&a, 0, f);
        asign = true;
    }
    if b.sign == 1 {
        b = mpf_neg(&b, 0, f);
        bsign = true;
    }
    let am = mpf_sub(&Mpf::one(), &a, wp, f);
    let ap = mpf_add(&Mpf::one(), &a, wp, f);
    let r = mpf_hypot(&ap, &b, wp, f)?;
    let s = mpf_hypot(&am, &b, wp, f)?;
    let alpha = mpf_shift(&mpf_add(&r, &s, wp, f), -1);
    let beta = mpf_div(&a, &alpha, wp, f)?;
    let b2 = mpf_mul(&b, &b, wp, f);
    let mut re = if mpf_sub(&beta_crossover, &beta, wp, f).sign == 0 {
        if n == 0 {
            mpf_acos(&beta, wp, f)?
        } else {
            mpf_asin(&beta, wp, f)?
        }
    } else {
        let ax = mpf_add(&alpha, &a, wp, f);
        if am.sign == 0 {
            let c = mpf_div(&b2, &mpf_add(&r, &ap, wp, f), wp, f)?;
            let d = mpf_add(&s, &am, wp, f);
            let re = mpf_shift(&mpf_mul(&ax, &mpf_add(&c, &d, wp, f), wp, f), -1);
            if n == 0 {
                mpf_atan(&mpf_div(&mpf_sqrt(&re, wp, f)?, &a, wp, f)?, wp, f)
            } else {
                mpf_atan(&mpf_div(&a, &mpf_sqrt(&re, wp, f)?, wp, f)?, wp, f)
            }
        } else {
            let c = mpf_div(&ax, &mpf_add(&r, &ap, wp, f), wp, f)?;
            let d = mpf_div(&ax, &mpf_sub(&s, &am, wp, f), wp, f)?;
            let re = mpf_shift(&mpf_add(&c, &d, wp, f), -1);
            let re = mpf_mul(&b, &mpf_sqrt(&re, wp, f)?, wp, f);
            if n == 0 {
                mpf_atan(&mpf_div(&re, &a, wp, f)?, wp, f)
            } else {
                mpf_atan(&mpf_div(&a, &re, wp, f)?, wp, f)
            }
        }
    };
    let mut im = if mpf_sub(&alpha_crossover, &alpha, wp, f).sign == 0 {
        let c1 = mpf_div(&b2, &mpf_add(&r, &ap, wp, f), wp, f)?;
        let am1 = if mpf_neg(&am, 0, f).sign == 1 {
            let c2 = mpf_add(&s, &am, wp, f);
            let c2 = mpf_div(&b2, &c2, wp, f)?;
            mpf_shift(&mpf_add(&c1, &c2, wp, f), -1)
        } else {
            let c2 = mpf_sub(&s, &am, wp, f);
            mpf_shift(&mpf_add(&c1, &c2, wp, f), -1)
        };
        let im = mpf_mul(&am1, &mpf_add(&alpha, &Mpf::one(), wp, f), wp, f);
        let inner = mpf_add(&am1, &mpf_sqrt(&im, wp, f)?, wp, f);
        mpf_log(&mpf_add(&Mpf::one(), &inner, wp, f), wp, f)?
    } else {
        let im = mpf_sqrt(
            &mpf_sub(&mpf_mul(&alpha, &alpha, wp, f), &Mpf::one(), wp, f),
            wp,
            f,
        )?;
        mpf_log(&mpf_add(&alpha, &im, wp, f), wp, f)?
    };
    if asign {
        re = if n == 0 {
            mpf_sub(&mpf_pi(wp, f), &re, wp, f)
        } else {
            mpf_neg(&re, 0, f)
        };
    }
    if !bsign && n == 0 {
        im = mpf_neg(&im, 0, f);
    }
    if bsign && n == 1 {
        im = mpf_neg(&im, 0, f);
    }
    let re = normalize(re.sign, re.man, re.exp.clone(), re.bc, prec, rnd);
    let im = normalize(im.sign, im.man, im.exp.clone(), im.bc, prec, rnd);
    Ok((re, im))
}

pub fn mpc_acos(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    acos_asin(z, prec, rnd, 0)
}

pub fn mpc_asin(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    acos_asin(z, prec, rnd, 1)
}

/// `mpc_asinh(z) = I*asin(-I*z)`.
pub fn mpc_asinh(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = mpc_asin(&(z.1.clone(), mpf_neg(&z.0, 0, ROUND_FAST)), prec, rnd)?;
    Ok((mpf_neg(&b, 0, ROUND_FAST), a))
}

pub fn mpc_acosh(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = mpc_acos(z, prec, rnd)?;
    if b.sign == 1 || b == Mpf::zero() {
        Ok((mpf_neg(&b, 0, ROUND_FAST), a))
    } else {
        Ok((b, mpf_neg(&a, 0, ROUND_FAST)))
    }
}

/// `mpc_atanh(z) = (log(1 + z) - log(1 - z))/2`.
pub fn mpc_atanh(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let wp = prec + 15;
    let a = mpc_add(z, &mpc_one(), wp, ROUND_FAST);
    let b = mpc_sub(&mpc_one(), z, wp, ROUND_FAST);
    let a = mpc_log(&a, wp, ROUND_FAST)?;
    let b = mpc_log(&b, wp, ROUND_FAST)?;
    let mut v = mpc_shift(&mpc_sub(&a, &b, wp, ROUND_FAST), -1);
    if v.0.is_nan() && mpc_is_inf(z) {
        v = (Mpf::zero(), v.1);
    }
    let _ = rnd;
    Ok(v)
}

/// `mpc_expj(z) = exp(I*z)`.
pub fn mpc_expj(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let (re, im) = z;
    if *im == Mpf::zero() {
        return mpf_cos_sin_pair(re, prec, rnd);
    }
    if *re == Mpf::zero() {
        return (mpf_exp(&mpf_neg(im, 0, ROUND_FAST), prec, rnd), Mpf::zero());
    }
    let ey = mpf_exp(&mpf_neg(im, 0, ROUND_FAST), prec + 10, ROUND_FAST);
    let (c, s) = mpf_cos_sin_pair(re, prec + 10, ROUND_FAST);
    (mpf_mul(&ey, &c, prec, rnd), mpf_mul(&ey, &s, prec, rnd))
}
