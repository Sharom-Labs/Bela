use super::*;

/// `mod_pi2(man, exp, mag, wp)`: reduce modulo `pi/2`.
fn mod_pi2(
    man: &Int,
    exp: &crate::exponent::Exponent,
    mag: &crate::exponent::Exponent,
    wp: i64,
) -> MpResult<(Int, i64, i64)> {
    let mag = crate::mpf::precision(mag)?;
    let exp = exp.to_i64().ok_or(MpError::Overflow)?;
    if mag > 0 {
        let mut i = 0;
        loop {
            let cancellation_prec = 20i64 << i;
            let wpmod = wp + mag + cancellation_prec;
            let pi2 = pi_fixed(wpmod - 1);
            let pi4 = shr(&pi2, 1);
            let offset = wpmod + exp;
            let t = if offset >= 0 {
                shl(man, offset)
            } else {
                shr(man, -offset)
            };
            let (n, y) = t.div_mod_floor(&pi2);
            let small = if y > pi4 { &pi2 - &y } else { y.clone() };
            if !shr(&small, wp + mag - 10).is_zero() {
                // Only the quadrant n mod 4 is used.
                let n = n.mod_floor(&Int::from(4)).to_i64().unwrap();
                let t = shr(&y, mag);
                return Ok((t, n, wpmod - mag));
            }
            i += 1;
        }
    }
    let wp = wp + -mag;
    let offset = exp + wp;
    let t = if offset >= 0 {
        shl(man, offset)
    } else {
        shr(man, -offset)
    };
    Ok((t, 0, wp))
}

/// What `mpf_cos_sin` computes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CosSin {
    Both,
    Cos,
    Sin,
    Tan,
}

pub enum CosSinOut {
    Pair(Mpf, Mpf),
    One(Mpf),
}

impl CosSinOut {
    pub fn one(self) -> Mpf {
        match self {
            CosSinOut::One(v) => v,
            CosSinOut::Pair(..) => unreachable!(),
        }
    }
    pub fn pair(self) -> (Mpf, Mpf) {
        match self {
            CosSinOut::Pair(c, s) => (c, s),
            CosSinOut::One(_) => unreachable!(),
        }
    }
}

/// `mpf_cos_sin(x, prec, rnd, which, pi)`.
pub fn mpf_cos_sin(x: &Mpf, prec: i64, rnd: Rnd, which: CosSin, pi: bool) -> MpResult<CosSinOut> {
    let pick = |c: Mpf, s: Mpf| match which {
        CosSin::Both => CosSinOut::Pair(c, s),
        CosSin::Cos => CosSinOut::One(c),
        CosSin::Sin | CosSin::Tan => CosSinOut::One(s),
    };
    let (sign, man, exp, bc) = (x.sign, &x.man, x.exp.clone(), x.bc);
    if man.is_zero() {
        let (c, s) = if exp != 0 {
            (Mpf::nan(), Mpf::nan())
        } else {
            (Mpf::one(), Mpf::zero())
        };
        return Ok(pick(c, s));
    }
    let mag = bc + &exp;
    let mut wp = prec + 10;
    if mag < 0 && mag < -wp {
        let x = if pi {
            mpf_mul(x, &mpf_pi(wp, ROUND_FAST), 0, ROUND_FAST)
        } else {
            x.clone()
        };
        let c = mpf_perturb(&Mpf::one(), 1, prec, rnd);
        let s = mpf_perturb(&x, 1 - sign, prec, rnd);
        if which == CosSin::Tan {
            return Ok(CosSinOut::One(mpf_perturb(&x, sign, prec, rnd)));
        }
        return Ok(pick(c, s));
    }
    let (t, n) = if pi {
        if exp >= -1 {
            let (c, s) = if exp == -1 {
                let odd = (man & Int::from(2)) != Int::zero();
                (
                    Mpf::zero(),
                    if odd ^ (sign == 1) {
                        Mpf::none()
                    } else {
                        Mpf::one()
                    },
                )
            } else if exp == 0 {
                (Mpf::none(), Mpf::zero())
            } else {
                (Mpf::one(), Mpf::zero())
            };
            if which == CosSin::Tan {
                return Ok(CosSinOut::One(mpf_div(&s, &c, prec, rnd)?));
            }
            return Ok(pick(c, s));
        }
        let exp = exp
            .to_i64()
            .expect("fractional pi argument bounded by mantissa and precision");
        let n = shr(&(shr(man, -exp - 2) + 1), 1);
        let man = man - shl(&n, -exp - 1);
        let mag2 = bitcount(&man) + exp;
        wp = prec + 10 - mag2;
        let offset = exp + wp;
        let t = if offset >= 0 {
            shl(&man, offset)
        } else {
            shr(&man, -offset)
        };
        let t = shr(&(t * pi_fixed(wp)), wp);
        (t, n.mod_floor(&Int::from(4)).to_i64().unwrap())
    } else {
        let (t, n, w) = mod_pi2(man, &exp, &mag, wp)?;
        wp = w;
        (t, n)
    };
    let (mut c, mut s) = cos_sin_basecase(&t, wp);
    match n.rem_euclid(4) {
        1 => {
            let (cc, ss) = (-s, c);
            c = cc;
            s = ss;
        }
        2 => {
            c = -c;
            s = -s;
        }
        3 => {
            let (cc, ss) = (s, -c);
            c = cc;
            s = ss;
        }
        _ => {}
    }
    if sign == 1 {
        s = -s;
    }
    Ok(match which {
        CosSin::Both => CosSinOut::Pair(
            from_man_exp(c, -wp, prec, rnd),
            from_man_exp(s, -wp, prec, rnd),
        ),
        CosSin::Cos => CosSinOut::One(from_man_exp(c, -wp, prec, rnd)),
        CosSin::Sin => CosSinOut::One(from_man_exp(s, -wp, prec, rnd)),
        CosSin::Tan => CosSinOut::One(from_rational(&s, &c, prec, rnd)?),
    })
}

pub fn mpf_cos(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    mpf_cos_sin(x, prec, rnd, CosSin::Cos, false)
        .map(CosSinOut::one)
        .unwrap_or_else(|e| {
            crate::mpf::defer(e);
            Mpf::nan()
        })
}
pub fn mpf_sin(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    mpf_cos_sin(x, prec, rnd, CosSin::Sin, false)
        .map(CosSinOut::one)
        .unwrap_or_else(|e| {
            crate::mpf::defer(e);
            Mpf::nan()
        })
}
pub fn mpf_tan(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    Ok(mpf_cos_sin(x, prec, rnd, CosSin::Tan, false)?.one())
}
pub fn mpf_cos_sin_pair(x: &Mpf, prec: i64, rnd: Rnd) -> (Mpf, Mpf) {
    mpf_cos_sin(x, prec, rnd, CosSin::Both, false)
        .map(CosSinOut::pair)
        .unwrap_or_else(|e| {
            crate::mpf::defer(e);
            (Mpf::nan(), Mpf::nan())
        })
}
pub fn mpf_cos_pi(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    mpf_cos_sin(x, prec, rnd, CosSin::Cos, true)
        .map(CosSinOut::one)
        .unwrap_or_else(|e| {
            crate::mpf::defer(e);
            Mpf::nan()
        })
}
/// `mpf_cos_sin_pi(x, prec, rnd)`: `(cos(pi*x), sin(pi*x))`.
pub fn mpf_cos_sin_pi(x: &Mpf, prec: i64, rnd: Rnd) -> (Mpf, Mpf) {
    mpf_cos_sin(x, prec, rnd, CosSin::Both, true)
        .map(CosSinOut::pair)
        .unwrap_or_else(|e| {
            crate::mpf::defer(e);
            (Mpf::nan(), Mpf::nan())
        })
}

pub fn mpf_sin_pi(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    mpf_cos_sin(x, prec, rnd, CosSin::Sin, true)
        .map(CosSinOut::one)
        .unwrap_or_else(|e| {
            crate::mpf::defer(e);
            Mpf::nan()
        })
}

/// `cos_sin_fixed(x, prec, pi2)`.
pub fn cos_sin_fixed(x: &Int, prec: i64, pi2: Option<&Int>) -> (Int, Int) {
    let owned;
    let pi2 = match pi2 {
        Some(p) => p,
        None => {
            owned = pi_fixed(prec - 1);
            &owned
        }
    };
    let (n, t) = x.div_mod_floor(pi2);
    let (c, s) = cos_sin_basecase(&t, prec);
    match n.mod_floor(&Int::from(4)).to_i64().unwrap() {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    }
}

/// `exp_fixed(x, prec, ln2)`.
pub fn exp_fixed(x: &Int, prec: i64, ln2: Option<&Int>) -> Int {
    let owned;
    let ln2 = match ln2 {
        Some(l) => l,
        None => {
            owned = ln2_fixed(prec);
            &owned
        }
    };
    let (n, t) = x.div_mod_floor(ln2);
    let v = exp_basecase(&t, prec);
    let n = n.to_i64().expect("x/ln(2) of a fixed-point x fits");
    if n >= 0 { shl(&v, n) } else { shr(&v, -n) }
}
