//! Bit-exact agreement of the Bessel, Airy and elliptic functions of
//! `bela_mp::special` with mpmath, on vectors from
//! `gen/bessel_vectors.py`. The vectors are replayed in order in one
//! thread, as mpmath's memoized constants and intervals depend on the
//! evaluation history. Where `R_J` starts with a numerical integration the
//! nodes differ, so there (`=> ~value`) only the leading 45 bits must agree.

mod common;

use bela_mp::mpf::{MpError, MpResult, Mpf};
use bela_mp::special::{self as sp, Num};

fn mpf(s: &str) -> Mpf {
    let p: Vec<&str> = s.split(',').collect();
    Mpf::new(
        p[0].parse().unwrap(),
        p[1].parse().unwrap(),
        bela_mp::exponent::Exponent::from(p[2].parse::<bela_mp::int::Int>().unwrap()),
        p[3].parse().unwrap(),
    )
}

fn num(s: &str) -> Num {
    match s.strip_prefix('(') {
        Some(inner) => {
            let (a, b) = inner.strip_suffix(')').unwrap().split_once(';').unwrap();
            Num::C((mpf(a), mpf(b)))
        }
        None => Num::R(mpf(s)),
    }
}

fn opt(s: &str) -> Option<Num> {
    (s != "none").then(|| num(s))
}

fn enc(x: &Mpf) -> String {
    format!("{},{},{},{}", x.sign, x.man, x.exp, x.bc)
}

fn res(r: MpResult<Num>) -> String {
    match r {
        Ok(Num::R(x)) => enc(&x),
        Ok(Num::C((a, b))) => format!("({};{})", enc(&a), enc(&b)),
        Err(e) if e == sp::NO_CONVERGENCE => "err:NoConvergence".into(),
        Err(e) if e == sp::NOT_IMPLEMENTED => "err:NotImplementedError".into(),
        Err(MpError::Memory) => "err:MemoryError".into(),
        Err(MpError::Overflow | MpError::ShiftOverflow | MpError::OverflowMessage(_)) => {
            "err:OverflowError".into()
        }
        Err(MpError::ZeroDivision | MpError::ZeroDivisionMessage(_)) => {
            "err:ZeroDivisionError".into()
        }
        Err(MpError::ComplexResult) => "err:ComplexResult".into(),
        Err(MpError::Value("TypeError")) => "err:TypeError".into(),
        Err(MpError::Type(_)) => "err:TypeError".into(),
        Err(MpError::NoConvergence(_)) => "err:NoConvergence".into(),
        Err(MpError::UnboundLocal(_)) => "err:UnboundLocalError".into(),
        Err(MpError::Value(_)) => "err:ValueError".into(),
    }
}

fn complex(s: &str) -> Option<(f64, f64)> {
    let value = |x: &Mpf| Some(bela_mp::mpf::to_float(x, bela_mp::mpf::Rnd::Nearest));
    (!s.starts_with("err")).then(|| match num(s) {
        Num::R(x) => Some((value(&x)?, 0.0)),
        Num::C((a, b)) => Some((value(&a)?, value(&b)?)),
    })?
}

fn close(got: &str, want: &str) -> bool {
    let (Some(a), Some(b)) = (complex(got), complex(want)) else {
        return false;
    };
    (a.0 - b.0).hypot(a.1 - b.1) <= 2f64.powi(-45) * b.0.hypot(b.1)
}

fn eval(line: &str) -> Option<(String, String)> {
    let (lhs, want) = line.split_once(" => ")?;
    let parts: Vec<&str> = lhs.split(' ').collect();
    let (op, prec) = (parts[0], parts[1].parse::<i64>().unwrap());
    let a = &parts[2..];
    let got = match op {
        "besselj" => sp::besselj(&num(a[0]), &num(a[1]), prec),
        "bessely" => sp::bessely(&num(a[0]), &num(a[1]), prec),
        "besseli" => sp::besseli(&num(a[0]), &num(a[1]), prec),
        "besselk" => sp::besselk(&num(a[0]), &num(a[1]), prec),
        "hankel1" => sp::hankel1(&num(a[0]), &num(a[1]), prec),
        "hankel2" => sp::hankel2(&num(a[0]), &num(a[1]), prec),
        "airyai" => sp::airyai(&num(a[0]), a[1].parse().unwrap(), prec),
        "airybi" => sp::airybi(&num(a[0]), a[1].parse().unwrap(), prec),
        "besseljzero" => sp::besseljzero(&num(a[0]), a[1].parse().unwrap(), prec),
        "ellipk" => sp::ellipk(&num(a[0]), prec),
        "ellipf" => sp::ellipf(&num(a[0]), &num(a[1]), prec),
        "ellipe" => sp::ellipe(opt(a[0]).as_ref(), &num(a[1]), prec),
        "ellippi" => sp::ellippi(&num(a[0]), opt(a[1]).as_ref(), &num(a[2]), prec),
        _ => panic!("unknown op {op}"),
    };
    Some((res(got), want.to_string()))
}

#[test]
fn bessel_vectors() {
    let data = include_str!("data/bessel.txt");
    let mut failures = Vec::new();
    let mut n = 0;
    let mut timings = common::VectorTimings::new("bessel");
    for (line_number, line) in data.lines().enumerate() {
        let start = timings.start();
        let Some((got, want)) = eval(line) else {
            continue;
        };
        timings.record(start, line_number + 1, line);
        n += 1;
        let same = match want.strip_prefix('~') {
            Some(want) => close(&got, want),
            None => got == want,
        };
        if !same {
            failures.push(format!("{line}\n    got  {got}"));
        }
    }
    timings.report();
    for f in failures.iter().take(60) {
        eprintln!("{f}");
    }
    assert!(
        failures.is_empty(),
        "{} of {n} vectors differ",
        failures.len()
    );
}
