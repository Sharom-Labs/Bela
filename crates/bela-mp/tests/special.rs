//! Bit-exact agreement of `bela_mp::special` with mpmath, on vectors from
//! `gen/special_vectors.py`.

mod common;

use bela_mp::mpf::{MpError, MpResult, Mpf, Rnd, from_float, mpf_sub, to_float};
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

fn list(s: &str) -> Vec<Num> {
    let s = s.strip_prefix("L:").unwrap();
    if s.is_empty() {
        return vec![];
    }
    s.split('|').map(num).collect()
}

fn flag(s: &str) -> bool {
    s == "b:1"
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
        Err(MpError::Value("RecursionError")) => "err:RecursionError".into(),
        Err(MpError::Type(_)) => "err:TypeError".into(),
        Err(MpError::NoConvergence(_)) => "err:NoConvergence".into(),
        Err(MpError::UnboundLocal(_)) => "err:UnboundLocalError".into(),
        Err(MpError::Value(_)) => "err:ValueError".into(),
    }
}

fn eval(line: &str) -> Option<(String, String)> {
    let (lhs, want) = line.split_once(" => ")?;
    let parts: Vec<&str> = lhs.split(' ').collect();
    let (op, prec) = (parts[0], parts[1].parse::<i64>().unwrap());
    let a = &parts[2..];
    let got = match op {
        "erf" => sp::erf(&num(a[0]), prec),
        "erfc" => sp::erfc(&num(a[0]), prec),
        "erfi" => sp::erfi(&num(a[0]), prec),
        "erfinv" => sp::erfinv(&num(a[0]), prec),
        "ei" => sp::ei(&num(a[0]), prec),
        "e1" => sp::e1(&num(a[0]), prec),
        "expint" => sp::expint(&num(a[0]), &num(a[1]), prec),
        "li" => sp::li(&num(a[0]), false, prec),
        "li_offset" => sp::li(&num(a[0]), true, prec),
        "ci" => sp::ci(&num(a[0]), prec),
        "si" => sp::si(&num(a[0]), prec),
        "chi" => sp::chi(&num(a[0]), prec),
        "shi" => sp::shi(&num(a[0]), prec),
        "fresnels" => sp::fresnels(&num(a[0]), prec),
        "fresnelc" => sp::fresnelc(&num(a[0]), prec),
        "gammainc" => sp::gammainc(
            &num(a[0]),
            Some(&num(a[1])),
            Some(&num(a[2])),
            flag(a[3]),
            prec,
        ),
        "hyper" => sp::hyper(&list(a[0]), &list(a[1]), &num(a[2]), prec),
        "meijerg" => sp::meijerg(
            &list(a[0]),
            &list(a[1]),
            &list(a[2]),
            &list(a[3]),
            &num(a[4]),
            &num(a[5]),
            prec,
        ),
        "appellf1" => sp::appellf1(
            &num(a[0]),
            &num(a[1]),
            &num(a[2]),
            &num(a[3]),
            &num(a[4]),
            &num(a[5]),
            prec,
        ),
        "betainc" => sp::betainc(
            &num(a[0]),
            &num(a[1]),
            &num(a[2]),
            &num(a[3]),
            flag(a[4]),
            prec,
        ),
        "zeta" => sp::zeta(&num(a[0]), &num(a[1]), prec),
        "altzeta" => sp::altzeta(&num(a[0]), prec),
        "polylog" => sp::polylog(&num(a[0]), &num(a[1]), prec),
        "lerchphi" => sp::lerchphi(&num(a[0]), &num(a[1]), &num(a[2]), prec),
        "stieltjes" => sp::stieltjes(&num(a[0]), &num(a[1]), prec),
        _ => panic!("unknown op {op}"),
    };
    Some((res(got), want.to_string()))
}

#[test]
fn hypergeometric_wide_negative_magnitude() {
    // At these magnitudes the real series rounds to 1. Its unused asymptotic
    // precision estimate must remain an unbounded exponent, not an i64.
    let one = num("0,1,0,1");
    let two = num("0,1,1,1");
    let three = num("0,3,0,2");
    let four = num("0,1,2,1");
    let five = num("0,5,0,3");
    for exp in ["-100000000000000000000", "-1000000000000000000000000000000"] {
        for sign in [0, 1] {
            let tiny = mpf(&format!("{sign},1,{exp},1"));
            for prec in [53, 103] {
                for (a, b) in [
                    (vec![one.clone()], vec![two.clone(), three.clone()]),
                    (
                        vec![one.clone(), two.clone()],
                        vec![three.clone(), four.clone(), five.clone()],
                    ),
                ] {
                    assert_eq!(
                        sp::hyper(&a, &b, &Num::R(tiny.clone()), prec),
                        Ok(one.clone())
                    );
                    // mpmath's fixed-point summation retains -2**(-prec-50)
                    // for the tiny negative imaginary component, not zero.
                    let imag = if sign == 0 {
                        Mpf::zero()
                    } else {
                        mpf(&format!("1,1,{},1", -prec - 50))
                    };
                    assert_eq!(
                        sp::hyper(&a, &b, &Num::C((tiny.clone(), tiny.clone())), prec),
                        Ok(Num::C((Mpf::one(), imag)))
                    );
                }
            }
        }
    }
}

#[test]
fn hypergeometric_nonfinite_magnitude_errors() {
    for (a, b) in [
        (vec![num("0,1,0,1")], vec![num("0,1,1,1"), num("0,3,0,2")]),
        (
            vec![num("0,1,0,1"), num("0,1,1,1")],
            vec![num("0,3,0,2"), num("0,1,2,1"), num("0,5,0,3")],
        ),
    ] {
        for z in [Mpf::nan(), Mpf::inf(), Mpf::ninf()] {
            assert_eq!(
                sp::hyper(&a, &b, &Num::R(z), 53),
                Err(MpError::Type(
                    "unsupported operand type(s) for //: 'mpf' and 'int'"
                ))
            );
        }
    }
}

#[test]
fn chebyt_wide_hypercomb_magnitude() {
    // mpmath 1.3.0, using the exact input tuples at prec+5. The tiny
    // imaginary residual is observable and must not be rounded away.
    let n = num("0,9765625,11,24");
    for (prec, x, expected) in [
        (
            53,
            "1,20489391903467971,1172425338595432210035,55",
            "(0,2539393270234985,23448506771908644201803714533668,52;1,3988869621172795,23448506771908644201803714533426,52)",
        ),
        (
            57,
            "1,1311321081821950143,1172425338595432210029,61",
            "(0,81260583408149775,23448506771908644201803714533663,57;1,127643825930731989,23448506771908644201803714533417,57)",
        ),
        (
            80,
            "1,11000158517540265545714431,1172425338595432210006,84",
            "(0,681663180735853812890983,23448506771908644201803714533640,80;1,1070754020411204903583647,23448506771908644201803714533371,80)",
        ),
        (
            103,
            "1,46138008870753205939452221375113,1172425338595432209984,106",
            "(0,1429551302806557651166217770603,23448506771908644201803714533619,101;1,4491067870826799489555497205941,23448506771908644201803714533326,102)",
        ),
    ] {
        assert_eq!(
            res(sp::chebyt(&n, &num(x), prec)),
            expected,
            "precision {prec}"
        );
    }
}

#[test]
fn special_vectors() {
    let data = include_str!("data/special.txt");
    let mut failures = Vec::new();
    let mut n = 0;
    let mut timings = common::VectorTimings::new("special");
    for (line_number, line) in data.lines().enumerate() {
        let start = timings.start();
        let Some((got, want)) = eval(line) else {
            continue;
        };
        timings.record(start, line_number + 1, line);
        n += 1;
        if got != want {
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

/// `3F2`, `4F3` beside the circle of convergence, where the series doesn't
/// converge or does so slowly.
#[test]
fn hypergeometric_on_the_unit_circle() {
    let one = || num("0,1,0,1");
    let two = || num("0,1,1,1");
    let half = || num("0,1,-1,1");
    let minus_one = num("1,1,0,1");
    let real = |n: Num| match n {
        Num::R(x) => x,
        Num::C(_) => panic!("complex"),
    };
    for (a, b, value) in [
        // pi**2/12, 3*zeta(3)/4, and (2*K(m)/pi)**2 for m = (1 - sqrt(2))/2.
        (vec![one(); 3], vec![two(); 2], 0.822_467_033_424_113_2),
        (vec![one(); 4], vec![two(); 3], 0.901_542_677_369_695_7),
        (vec![half(); 3], vec![one(); 2], 0.909_172_794_546_929_7),
    ] {
        let short = real(sp::hyper(&a, &b, &minus_one, 53).unwrap());
        assert!((to_float(&short, Rnd::Nearest) - value).abs() < 1e-15);
        let long = real(sp::hyper(&a, &b, &minus_one, 400).unwrap());
        let longer = real(sp::hyper(&a, &b, &minus_one, 500).unwrap());
        let difference = mpf_sub(&long, &longer, 53, Rnd::Nearest);
        assert!(to_float(&difference, Rnd::Nearest).abs() < 1e-118);
    }
}

/// Away from the unit disk, where the function of order 1 was an integral over
/// hundreds of points.
#[test]
fn lerchphi_of_order_one_is_cheap() {
    let (z, a) = (num("0,7,-1,3"), num("0,5,-1,3"));
    let work = |s: Num| {
        let value = || sp::lerchphi(&z, &s, &a, 53).unwrap();
        bela_par::work::limited(u64::MAX / 2, value).unwrap().1
    };
    let (one, two) = (work(num("0,1,0,1")), work(num("0,1,1,1")));
    assert!(20 * one < two, "{one} {two}");
}

/// Against the coefficients of `zeta(s, a)` at `s = 1`, from a contour
/// integral of its sum with the correction of Euler and Maclaurin.
#[test]
fn stieltjes_constants_off_the_positive_axis() {
    let float = |v: f64| from_float(v, 53, Rnd::Nearest);
    for (n, (x, y), (re, im)) in [
        // `-digamma(3 + I)`
        (0, (3.0, 1.0), (-0.9946503206224769, -0.3766740474685812)),
        (0, (1.0, 1.0), (-0.09465032062247698, -1.0766740474685812)),
        (1, (1.0, 1.0), (0.5610186810578667, -0.13447351896987802)),
        (1, (2.0, 3.0), (-0.12224599036884688, -1.3368267463112524)),
        (1, (-0.5, 0.0), (0.0328346803149491, -6.283185307179586)),
        (2, (1.0, -1.0), (0.17030420146858743, -0.37317719575746951)),
        (2, (-3.0, 0.5), (8.544520778776375, 3.6804932465412305)),
    ] {
        let a = if y == 0.0 {
            Num::R(float(x))
        } else {
            Num::C((float(x), float(y)))
        };
        let Num::C((u, v)) = sp::stieltjes(&Num::R(float(f64::from(n))), &a, 53).unwrap() else {
            panic!("stieltjes({n}, {x} + {y}*I) is real")
        };
        for (got, want) in [(u, re), (v, im)] {
            let got = to_float(&got, Rnd::Nearest);
            assert!(
                (got - want).abs() < 1e-13 * (1.0 + want.abs()),
                "{n} {x} {y}: {got} {want}"
            );
        }
    }
}
