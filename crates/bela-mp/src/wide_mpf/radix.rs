// ---------------------------------------------------------------------------
// Radix conversion

/// Python's `math.log(10, 2)`, computed as `log(10)/log(2)`.
fn log_10_2() -> f64 {
    10f64.ln() / 2f64.ln()
}

// For very wide exponents, reduce the logarithm rather than raise ten
// to a huge integer. Repeated squaring needs O(bits(exp)) mantissa bits
// in each of O(bits(exp)) multiplications. Only the range reduction
// needs that precision: its remainder is small.
fn scale_wide_decimal(s: &Mpf, bitprec: i64, exp_bits: i64) -> (Mpf, Exponent) {
    let work = bitprec + exp_bits + 24;
    let log_power = Int::from(s.exp.clone()) * crate::elefun::ln2_fixed(work);
    let (exponent, remainder) = log_power.div_mod_floor(&crate::elefun::ln10_fixed(work));
    let remainder = from_man_exp(remainder, -work, bitprec + 10, ROUND_FAST);
    let scale = mpf_exp(&remainder, bitprec + 10, ROUND_FAST)
        .expect("decimal scaling uses a bounded real exponent");
    let mantissa = Mpf::new(0, s.man.clone(), 0, s.bc);
    (
        mpf_mul(&mantissa, &scale, bitprec, ROUND_FAST),
        Exponent::from(exponent),
    )
}

/// `to_digits_exp(s, dps)`: `(sign, digits, exponent)`, rounded toward
/// zero.
pub fn to_digits_exp(s: &Mpf, dps: i64) -> (String, String, Exponent) {
    let (sign, s) = if s.sign == 1 {
        ("-".to_string(), mpf_neg(s, 0, ROUND_FAST))
    } else {
        (String::new(), s.clone())
    };
    if s.man.is_zero() {
        return (String::new(), "0".into(), Exponent::ZERO);
    }
    let bitprec = ((dps as f64) * log_10_2()) as i64 + 10;
    // In i128: near the end of the exponent range `exp + bc` overflows an
    // i64 (`Float(2)**(2**63 - 1)`), and the wrapped value sent this to
    // `to_fixed`, which shifted by about 2**63 bits.
    let exp_from_1 = &s.exp + s.bc;
    let large_magnitude = exp_from_1.abs() > 3500;
    let exp_bits = if large_magnitude {
        bitcount(&Int::from(s.exp.abs()))
    } else {
        0
    };
    let (s, mut exponent) = if exp_bits > 1024 {
        scale_wide_decimal(&s, bitprec, exp_bits)
    } else if large_magnitude {
        let expprec = exp_bits + 5;
        let tmp = from_int(s.exp.clone(), 0, ROUND_FAST);
        let tmp = mpf_mul(
            &tmp,
            &from_legacy(crate::elefun::mpf_ln2(expprec, ROUND_FAST)),
            0,
            ROUND_FAST,
        );
        let tmp = mpf_div(
            &tmp,
            &from_legacy(crate::elefun::mpf_ln10(expprec, ROUND_FAST)),
            expprec,
            ROUND_FAST,
        )
        .expect("ln10 is nonzero");
        let b = to_int(&tmp, None).expect("finite");
        let p = mpf_pow_int(&Mpf::ten(), &b, bitprec, ROUND_FAST).expect("ten is finite");
        let s = mpf_div(&s, &p, bitprec, ROUND_FAST).expect("power is nonzero");
        (s, Exponent::from(b))
    } else {
        (s, Exponent::ZERO)
    };
    let fixprec = (bitprec - &s.exp - s.bc)
        .max(Exponent::ZERO)
        .to_i64()
        .expect("scaled decimal mantissa");
    let fixdps = ((fixprec as f64) / log_10_2() + 0.5) as i64;
    let sf = to_fixed(&s, fixprec).expect("scaled decimal mantissa");
    let sd = shr(
        &(sf * num_traits::pow::Pow::pow(&Int::from(10), u64::try_from(fixdps).expect("nonnegative decimal scale"))),
        fixprec,
    );
    let digits = crate::int::numeral(&sd);
    exponent += digits.len() as i64 - fixdps - 1;
    (sign, digits, exponent)
}

/// `to_str(s, dps, strip_zeros, min_fixed, max_fixed, show_zero_exponent)`.
pub fn to_str(
    s: &Mpf,
    dps: i64,
    strip_zeros: bool,
    min_fixed: Option<i64>,
    max_fixed: Option<i64>,
    show_zero_exponent: bool,
) -> String {
    if s.man.is_zero() {
        if *s == Mpf::zero() {
            let mut t = if dps != 0 {
                "0.0".to_string()
            } else {
                ".0".to_string()
            };
            if show_zero_exponent {
                t.push_str("e+0");
            }
            return t;
        }
        if s.is_inf() {
            return "+inf".into();
        }
        if s.is_ninf() {
            return "-inf".into();
        }
        if s.is_nan() {
            return "nan".into();
        }
        // Negative zero prints like the tuple it is.
        return if dps != 0 { "0.0".into() } else { ".0".into() };
    }
    let min_fixed = min_fixed.unwrap_or_else(|| (-(dps.div_euclid(3))).min(-5));
    let max_fixed = max_fixed.unwrap_or(dps);
    let (sign, mut digits, mut exponent) = to_digits_exp(s, dps + 3);
    if dps == 0 {
        if "56789".contains(&digits[..1]) {
            exponent += 1;
        }
        digits = ".0".into();
    } else {
        let d = usize::try_from(dps).expect("positive decimal precision fits usize");
        if digits.len() > d && "56789".contains(&digits[d..d + 1]) {
            let mut ds: Vec<u8> = digits.as_bytes()[..d].to_vec();
            if let Some(i) = ds.iter().rposition(|&digit| digit != b'9') {
                ds[i] += 1;
                for c in ds.iter_mut().skip(i + 1) {
                    *c = b'0';
                }
                digits = String::from_utf8(ds).unwrap();
            } else {
                digits = "1".to_string() + &"0".repeat(d - 1);
                exponent += 1;
            }
        } else {
            digits.truncate(d.min(digits.len()));
        }
        let split;
        if min_fixed < exponent && exponent < max_fixed {
            if exponent < 0 {
                digits = "0".repeat((-&exponent).to_usize().expect("fixed-format bound")) + &digits;
                split = 1;
            } else {
                split = (&exponent + 1).to_usize().expect("fixed-format bound");
                if split > d {
                    digits.push_str(&"0".repeat(split - d));
                }
            }
            exponent = Exponent::ZERO;
        } else {
            split = 1;
        }
        digits = format!("{}.{}", &digits[..split], &digits[split..]);
        if strip_zeros {
            let trimmed = digits.trim_end_matches('0').to_string();
            digits = if trimmed.ends_with('.') {
                trimmed + "0"
            } else {
                trimmed
            };
        }
    }
    if exponent == 0 && dps != 0 && !show_zero_exponent {
        return sign + &digits;
    }
    if exponent >= 0 {
        return format!("{sign}{digits}e+{exponent}");
    }
    format!("{sign}{digits}e{exponent}")
}

/// `str_to_man_exp(x)`: a decimal literal as `(man, exp)` with value
/// `man * 10**exp`.
fn str_to_man_exp(x: &str) -> MpResult<(Int, Exponent)> {
    let x = x.to_lowercase();
    let x = x.trim_end_matches('l');
    let (mantissa, mut exp) = match x.split_once('e') {
        Some((m, e)) => (
            m.to_string(),
            e.parse::<Int>()
                .map(Exponent::from)
                .map_err(|_| MpError::Value("bad literal"))?,
        ),
        None => (x.to_string(), Exponent::ZERO),
    };
    let digits = match mantissa.split_once('.') {
        Some((a, b)) => {
            let b = b.trim_end_matches('0');
            exp -= i64::try_from(b.len()).map_err(|_| MpError::Overflow)?;
            format!("{a}{b}")
        }
        None => mantissa,
    };
    let digits = if digits.is_empty() || digits == "-" || digits == "+" {
        format!("{digits}0")
    } else {
        digits
    };
    let man: Int = digits.parse().map_err(|_| MpError::Value("bad literal"))?;
    Ok((man, exp))
}

/// `from_str(x, prec, rnd)`.
pub fn from_str(x: &str, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    let x = x.trim().to_lowercase();
    match x.as_str() {
        "inf" | "+inf" => return Ok(Mpf::inf()),
        "-inf" => return Ok(Mpf::ninf()),
        "nan" => return Ok(Mpf::nan()),
        _ => {}
    }
    if let Some((p, q)) = x.split_once('/') {
        let p: Int = p
            .trim_end_matches('l')
            .parse()
            .map_err(|_| MpError::Value("bad literal"))?;
        let q: Int = q
            .trim_end_matches('l')
            .parse()
            .map_err(|_| MpError::Value("bad literal"))?;
        return from_rational(&p, &q, prec, rnd);
    }
    if x.parse::<f64>().is_err() && !x.contains('_') {
        return Err(MpError::Value("bad literal"));
    }
    let (man, exp) = str_to_man_exp(&x)?;
    from_decimal_parts(man, Int::from(exp), prec, rnd)
}

/// Round `man * 10**exp` without allocating in proportion to a wide scale.
pub fn from_decimal_parts(man: Int, exp: Int, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if man.is_zero() || exp.is_zero() {
        return Ok(from_int(man, prec, rnd));
    }
    // Exact arithmetic handles the small scales, as well as potential exact
    // rounding boundaries. For positive scales the odd part contains 5**exp,
    // so it cannot fit in prec+1 bits when exp > prec+1. For negative scales
    // a dyadic result requires the input to contain 5**(-exp) as a factor.
    let magnitude = exp.magnitude();
    let exact_limit = if exp.is_negative() { bitcount(&man) } else { prec.saturating_add(1) };
    if let Some(n) = magnitude.to_u64()
        && n <= u64::try_from(exact_limit.max(400)).expect("positive exact limit")
    {
        let power = num_traits::pow::Pow::pow(&Int::from(10), n);
        return if exp.is_negative() { from_rational(&man, &power, prec, rnd) }
        else { Ok(from_int(man * power, prec, rnd)) };
    }

    // Directed bounds certify the final rounding, including cases close to a
    // rounding boundary. The working size depends on precision and the bit
    // length of the exponent, not its magnitude.
    let prec = prec.max(1);
    let negative = man.is_negative();
    let man = from_int(man.abs(), 0, ROUND_FAST);
    let rounding = if negative { negative_rnd(rnd) } else { rnd };
    let guard = bitcount(&exp).checked_mul(4).and_then(|n| n.checked_add(32))
        .ok_or(MpError::Overflow)?;
    let mut work = prec.checked_add(24).ok_or(MpError::Overflow)?;
    loop {
        work.checked_add(guard).ok_or(MpError::Overflow)?;
        let lower = mpf_pow_int(&Mpf::ten(), &exp, work, Rnd::Floor)?;
        let upper = mpf_pow_int(&Mpf::ten(), &exp, work, Rnd::Ceiling)?;
        let a = mpf_pos(&mpf_mul(&man, &lower, work, Rnd::Floor), prec, rounding);
        let b = mpf_pos(&mpf_mul(&man, &upper, work, Rnd::Ceiling), prec, rounding);
        if a == b {
            return Ok(if negative { mpf_neg(&a, 0, ROUND_FAST) } else { a });
        }
        work = work.checked_mul(2).ok_or(MpError::Overflow)?;
    }
}
