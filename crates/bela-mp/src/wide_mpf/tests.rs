//! Reuse the production arithmetic oracle corpus, plus arbitrary-exponent vectors.
use super::*;

fn decode(s: &str) -> Mpf {
    let p: Vec<_> = s.split(',').collect();
    Mpf::new(
        p[0].parse().unwrap(),
        p[1].parse().unwrap(),
        Exponent::from(p[2].parse::<Int>().unwrap()),
        p[3].parse().unwrap(),
    )
}
fn encode(x: &Mpf) -> String {
    format!("{},{},{},{}", x.sign, x.man, x.exp, x.bc)
}
fn outcome(x: MpResult<Mpf>) -> String {
    match x {
        Ok(x) => encode(&x),
        Err(e) => format!(
            "err:{}",
            match e {
                MpError::ZeroDivision | MpError::ZeroDivisionMessage(_) => "ZeroDivisionError",
                MpError::ComplexResult => "ComplexResult",
                MpError::Value(_) => "ValueError",
                MpError::Memory => "MemoryError",
                MpError::Overflow | MpError::ShiftOverflow | MpError::OverflowMessage(_) =>
                    "OverflowError",
                MpError::Type(_) => "TypeError",
                MpError::UnboundLocal(_) => "UnboundLocalError",
                MpError::NoConvergence(_) => "NoConvergence",
            }
        ),
    }
}
fn evaluate(line: &str) -> Option<(String, &str)> {
    let (lhs, want) = line.split_once(" => ")?;
    let p: Vec<_> = lhs.split(' ').collect();
    let prec = p[1].parse().unwrap();
    let rnd = match p[2] {
        "n" => Rnd::Nearest,
        "f" => Rnd::Floor,
        "c" => Rnd::Ceiling,
        "u" => Rnd::Up,
        "d" => Rnd::Down,
        _ => return None,
    };
    let a = &p[3..];
    let got = match p[0] {
        "add" => outcome(mpf_add(&decode(a[0]), &decode(a[1]), prec, rnd)),
        "sub" => outcome(mpf_sub(&decode(a[0]), &decode(a[1]), prec, rnd)),
        "mul" => encode(&mpf_mul(&decode(a[0]), &decode(a[1]), prec, rnd)),
        "div" => outcome(mpf_div(&decode(a[0]), &decode(a[1]), prec, rnd)),
        "mod" => outcome(mpf_mod(&decode(a[0]), &decode(a[1]), prec, rnd)),
        "exp" => outcome(mpf_exp(&decode(a[0]), prec, rnd)),
        "log" => outcome(mpf_log(&decode(a[0]), prec, rnd)),
        "pow" => outcome(mpf_pow(&decode(a[0]), &decode(a[1]), prec, rnd)),
        "sqrt" => outcome(mpf_sqrt(&decode(a[0]), prec, rnd)),
        "hypot" => outcome(mpf_hypot(&decode(a[0]), &decode(a[1]), prec, rnd)),
        "pos" => encode(&mpf_pos(&decode(a[0]), prec, rnd)),
        "floor" => encode(&mpf_floor(&decode(a[0]), prec, rnd)),
        "nint" => encode(&mpf_nint(&decode(a[0]), prec, rnd)),
        "pow_int" => outcome(mpf_pow_int(
            &decode(a[0]),
            &a[1][2..].parse().unwrap(),
            prec,
            rnd,
        )),
        "from_str" => outcome(from_str(&a[0][2..], prec, rnd)),
        "to_str" => format!("s:{}", to_str(&decode(a[0]), prec, true, None, None, false)),
        "from_float" => encode(&from_float(a[0][2..].parse().unwrap(), prec, rnd)),
        "to_float" => {
            let got = to_float(&decode(a[0]), rnd);
            let want: f64 = want.strip_prefix("s:").unwrap().parse().unwrap();
            return Some((
                (got.to_bits() == want.to_bits() || (got.is_nan() && want.is_nan())).to_string(),
                "true",
            ));
        }
        "to_int" => match to_int(&decode(a[0]), Some(rnd)) {
            Ok(n) => format!("i:{n}"),
            Err(e) => outcome(Err(e)),
        },
        "sum" => outcome(mpf_sum(
            &a.iter().map(|s| decode(s)).collect::<Vec<_>>(),
            prec,
            rnd,
            false,
        )),
        _ => return None,
    };
    Some((got, want))
}

#[test]
fn arithmetic_oracle_vectors() {
    let mut count = 0;
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    for file in ["vectors.txt", "wide.txt"] {
        let path = fixtures.join(file);
        let data = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("read vector fixture {}: {error}", path.display()));
        let before = count;
        for line in data.lines() {
            if let Some((got, want)) = evaluate(line) {
                assert_eq!(got, want, "{line}");
                count += 1;
            }
        }
        assert!(
            count - before > 1000,
            "missing or truncated arithmetic corpus"
        );
    }
    assert!(
        count > 10000,
        "unexpectedly narrow oracle coverage: {count}"
    );
}

#[test]
fn division_rounds_at_and_on_both_sides_of_a_midpoint() {
    let exact = |n| from_int(n, 0, Rnd::Nearest);
    let lower = Mpf::one();
    let upper = from_man_exp(Int::from(9), -3, 0, Rnd::Nearest);
    // 17/16 is a midpoint at four bits. The inexact ratios are
    // 1/16400 below and 15/16400 above it, respectively.
    for (p, q, nearest) in [(1089, 1025, &lower), (17, 16, &lower), (1090, 1025, &upper)] {
        for (rnd, expected) in [
            (Rnd::Nearest, nearest),
            (Rnd::Floor, &lower),
            (Rnd::Ceiling, &upper),
            (Rnd::Down, &lower),
            (Rnd::Up, &upper),
        ] {
            assert_eq!(mpf_div(&exact(p), &exact(q), 4, rnd).unwrap(), *expected);
        }
    }
    assert_eq!(
        mpf_div(&exact(-1089), &exact(1025), 4, Rnd::Ceiling).unwrap(),
        Mpf::none()
    );
    assert_eq!(
        mpf_div(&exact(-1089), &exact(1025), 4, Rnd::Floor).unwrap(),
        mpf_neg(&upper, 0, Rnd::Nearest)
    );
}

#[test]
fn huge_shifts_are_checked_or_saturate_without_allocation() {
    let huge = Exponent::from(Int::from(10).pow(1084));
    let big = Mpf::new(0, Int::one(), huge.clone(), 1);
    let tiny = Mpf::new(0, Int::one(), -huge, 1);
    assert_eq!(to_int(&big, None), Err(MpError::Overflow));
    assert_eq!(to_rational(&big), Err(MpError::Overflow));
    assert_eq!(to_rational(&tiny), Err(MpError::Overflow));
    assert_eq!(to_fixed(&tiny, 53), Ok(Int::zero()));
    assert_eq!(
        mpf_add(&big, &Mpf::one(), 0, Rnd::Nearest),
        Err(MpError::Overflow)
    );
    for rnd in [Rnd::Nearest, Rnd::Floor, Rnd::Ceiling, Rnd::Up, Rnd::Down] {
        assert!(to_int(&tiny, Some(rnd)).unwrap() <= Int::one());
        assert!(to_int(&mpf_neg(&tiny, 0, rnd), Some(rnd)).unwrap() >= -Int::one());
    }
}
