// ---------------------------------------------------------------------------
// Rounding

/// `shifts_down[rnd][sign]`: whether `>>` rounds in the wanted direction.
fn shifts_down(rnd: Rnd, sign: u8) -> bool {
    match rnd {
        Rnd::Floor => sign == 0,
        Rnd::Ceiling => sign == 1,
        Rnd::Down => true,
        Rnd::Up => false,
        Rnd::Nearest => unreachable!(),
    }
}

/// The mantissa `man` (positive) shifted right by `n > 0` bits with
/// rounding `rnd` for sign `sign`.
fn round_man(mut man: Int, n: i64, sign: u8, rnd: Rnd) -> Int {
    let increment = if rnd == Rnd::Nearest {
        // The first discarded bit is half an ulp. Any set bit below it
        // makes the result strictly above the midpoint; at a tie, round
        // toward an even mantissa. Neither check needs a bigint mask.
        let half = (n - 1) as u64;
        man.magnitude().bit(half) && (man.magnitude().bit(n as u64) || trailing(&man) < n - 1)
    } else {
        !shifts_down(rnd, sign) && trailing(&man) < n
    };
    man >>= n as u64;
    if increment {
        man += 1;
    }
    man
}

/// Strip trailing zero bits (the end of `normalize`).
fn strip(sign: u8, man: Int, exp: impl Into<Exponent>, bc: i64) -> Mpf {
    let exp: Exponent = exp.into();
    let mut man = man;
    let (mut exp, mut bc) = (exp, bc);
    if man.is_even() {
        let t = trailing(&man);
        man >>= t as u64;
        exp += t;
        bc -= t;
    }
    if man.is_one() {
        bc = 1;
    }
    Mpf { sign, man, exp, bc }
}

/// `normalize(sign, man, exp, bc, prec, rnd)`.
pub fn normalize(
    sign: u8,
    man: Int,
    exp: impl Into<Exponent>,
    bc: i64,
    prec: i64,
    rnd: Rnd,
) -> Mpf {
    let exp: Exponent = exp.into();
    if man.is_zero() {
        return Mpf::zero();
    }
    let (mut man, mut exp, mut bc) = (man, exp, bc);
    let n = bc - prec;
    if n > 0 {
        man = round_man(man, n, sign, rnd);
        exp += n;
        bc = prec;
    }
    strip(sign, man, exp, bc)
}

/// `normalize1`: as `normalize` for an odd mantissa, returned unchanged
/// when it already fits.
pub fn normalize1(
    sign: u8,
    man: Int,
    exp: impl Into<Exponent>,
    bc: i64,
    prec: i64,
    rnd: Rnd,
) -> Mpf {
    let exp: Exponent = exp.into();
    if man.is_zero() {
        return Mpf::zero();
    }
    if bc <= prec {
        return Mpf { sign, man, exp, bc };
    }
    let n = bc - prec;
    let man = round_man(man, n, sign, rnd);
    strip(sign, man, exp + n, prec)
}

// ---------------------------------------------------------------------------
