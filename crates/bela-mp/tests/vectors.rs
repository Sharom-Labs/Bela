//! Bit-exact agreement with mpmath, on vectors from `gen/vectors.py`.

use bela_mp::elefun::*;
use bela_mp::gammazeta::*;
use bela_mp::int::Int;
use bela_mp::mpc::*;
use bela_mp::mpf::*;

fn rnd(s: &str) -> Rnd {
    match s {
        "n" => Rnd::Nearest,
        "f" => Rnd::Floor,
        "c" => Rnd::Ceiling,
        "u" => Rnd::Up,
        "d" => Rnd::Down,
        _ => panic!("bad rounding {s}"),
    }
}

fn mpf(s: &str) -> Mpf {
    let p: Vec<&str> = s.split(',').collect();
    Mpf::new(
        p[0].parse().unwrap(),
        p[1].parse().unwrap(),
        bela_mp::exponent::Exponent::from(p[2].parse::<Int>().unwrap()),
        p[3].parse().unwrap(),
    )
}

fn mpc(s: &str) -> Mpc {
    let inner = s.strip_prefix('(').unwrap().strip_suffix(')').unwrap();
    let (a, b) = inner.split_once(';').unwrap();
    (mpf(a), mpf(b))
}

fn encc(z: &Mpc) -> String {
    format!("({};{})", enc(&z.0), enc(&z.1))
}

fn resc(r: MpResult<Mpc>) -> String {
    match r {
        Ok(z) => encc(&z),
        Err(e) => format!("err:{}", err_name(&e)),
    }
}

fn enc(x: &Mpf) -> String {
    format!("{},{},{},{}", x.sign, x.man, x.exp, x.bc)
}

fn err_name(e: &MpError) -> &'static str {
    match e {
        MpError::Memory => "MemoryError",
        MpError::Overflow | MpError::ShiftOverflow | MpError::OverflowMessage(_) => "OverflowError",
        MpError::ZeroDivision | MpError::ZeroDivisionMessage(_) => "ZeroDivisionError",
        MpError::ComplexResult => "ComplexResult",
        MpError::Value(_) => "ValueError",
        MpError::Type(_) => "TypeError",
        MpError::NoConvergence(_) => "NoConvergence",
        MpError::UnboundLocal(_) => "UnboundLocalError",
    }
}

fn res(r: MpResult<Mpf>) -> String {
    match r {
        Ok(x) => enc(&x),
        Err(e) => format!("err:{}", err_name(&e)),
    }
}

fn int_arg(s: &str) -> i64 {
    s.strip_prefix("i:").unwrap().parse().unwrap()
}

fn eval(line: &str) -> Option<(String, String)> {
    let (lhs, want) = line.split_once(" => ")?;
    let parts: Vec<&str> = lhs.split(' ').collect();
    let (op, prec) = (parts[0], parts[1].parse::<i64>().unwrap());
    let args = &parts[3..];
    if op == "bernoulli" {
        let r = (parts[2] != "none").then(|| rnd(parts[2]));
        return Some((res(mpf_bernoulli(int_arg(args[0]), prec, r)), want.into()));
    }
    let r = rnd(parts[2]);
    let got = match op {
        "add" => enc(&mpf_add(&mpf(args[0]), &mpf(args[1]), prec, r)),
        "sub" => enc(&mpf_sub(&mpf(args[0]), &mpf(args[1]), prec, r)),
        "mul" => enc(&mpf_mul(&mpf(args[0]), &mpf(args[1]), prec, r)),
        "div" => res(mpf_div(&mpf(args[0]), &mpf(args[1]), prec, r)),
        "mod" => res(mpf_mod(&mpf(args[0]), &mpf(args[1]), prec, r)),
        "atan2" => res(mpf_atan2(&mpf(args[0]), &mpf(args[1]), prec, r)),
        "pow" => res(mpf_pow(&mpf(args[0]), &mpf(args[1]), prec, r)),
        "hypot" => res(mpf_hypot(&mpf(args[0]), &mpf(args[1]), prec, r)),
        "log_hypot" => res(mpf_log_hypot(&mpf(args[0]), &mpf(args[1]), prec, r)),
        "sqrt" => res(mpf_sqrt(&mpf(args[0]), prec, r)),
        "exp" => enc(&mpf_exp(&mpf(args[0]), prec, r)),
        "log" => res(mpf_log(&mpf(args[0]), prec, r)),
        "sin" => enc(&mpf_sin(&mpf(args[0]), prec, r)),
        "cos" => enc(&mpf_cos(&mpf(args[0]), prec, r)),
        "tan" => res(mpf_tan(&mpf(args[0]), prec, r)),
        "atan" => enc(&mpf_atan(&mpf(args[0]), prec, r)),
        "asin" => res(mpf_asin(&mpf(args[0]), prec, r)),
        "acos" => res(mpf_acos(&mpf(args[0]), prec, r)),
        "sinh" => enc(&mpf_sinh(&mpf(args[0]), prec, r)),
        "cosh" => enc(&mpf_cosh(&mpf(args[0]), prec, r)),
        "tanh" => enc(&mpf_tanh(&mpf(args[0]), prec, r)),
        "asinh" => res(mpf_asinh(&mpf(args[0]), prec, r)),
        "acosh" => res(mpf_acosh(&mpf(args[0]), prec, r)),
        "atanh" => res(mpf_atanh(&mpf(args[0]), prec, r)),
        "cbrt" => res(mpf_cbrt(&mpf(args[0]), prec, r)),
        "cos_pi" => enc(&mpf_cos_pi(&mpf(args[0]), prec, r)),
        "sin_pi" => enc(&mpf_sin_pi(&mpf(args[0]), prec, r)),
        "pos" => enc(&mpf_pos(&mpf(args[0]), prec, r)),
        "floor" => enc(&mpf_floor(&mpf(args[0]), prec, r)),
        "nint" => enc(&mpf_nint(&mpf(args[0]), prec, r)),
        "pow_int" => {
            let n: Int = args[1].strip_prefix("i:").unwrap().parse().unwrap();
            res(mpf_pow_int(&mpf(args[0]), &n, prec, r))
        }
        "nthroot" => {
            let n: i64 = args[1].strip_prefix("i:").unwrap().parse().unwrap();
            res(mpf_nthroot(&mpf(args[0]), n, prec, r))
        }
        "pi" => enc(&mpf_pi(prec, r)),
        "e" => enc(&mpf_e(prec, r)),
        "ln2" => enc(&mpf_ln2(prec, r)),
        "ln10" => enc(&mpf_ln10(prec, r)),
        "euler" => enc(&mpf_euler(prec, r)),
        "catalan" => enc(&mpf_catalan(prec, r)),
        "phi" => enc(&mpf_phi(prec, r)),
        "to_str" => format!("s:{}", to_str(&mpf(args[0]), prec, true, None, None, false)),
        "from_str" => res(from_str(args[0].strip_prefix("s:").unwrap(), prec, r)),
        "from_float" => {
            let x: f64 = args[0].strip_prefix("s:").unwrap().parse().unwrap();
            enc(&from_float(x, prec, r))
        }
        "to_float" => {
            // Compare the bits of the float, not its printed form.
            let got = to_float(&mpf(args[0]), r);
            let want: f64 = want.strip_prefix("s:").unwrap().parse().unwrap();
            let same = got.to_bits() == want.to_bits() || (got.is_nan() && want.is_nan());
            return Some((same.to_string(), "true".into()));
        }
        "c_sqrt" => resc(mpc_sqrt(&mpc(args[0]), prec, r)),
        "c_exp" => encc(&mpc_exp(&mpc(args[0]), prec, r)),
        "c_log" => resc(mpc_log(&mpc(args[0]), prec, r)),
        "c_cos" => encc(&mpc_cos(&mpc(args[0]), prec, r)),
        "c_sin" => encc(&mpc_sin(&mpc(args[0]), prec, r)),
        "c_tan" => resc(mpc_tan(&mpc(args[0]), prec, r)),
        "c_cosh" => encc(&mpc_cosh(&mpc(args[0]), prec, r)),
        "c_sinh" => encc(&mpc_sinh(&mpc(args[0]), prec, r)),
        "c_tanh" => resc(mpc_tanh(&mpc(args[0]), prec, r)),
        "c_atan" => resc(mpc_atan(&mpc(args[0]), prec, r)),
        "c_asin" => resc(mpc_asin(&mpc(args[0]), prec, r)),
        "c_acos" => resc(mpc_acos(&mpc(args[0]), prec, r)),
        "c_asinh" => resc(mpc_asinh(&mpc(args[0]), prec, r)),
        "c_acosh" => resc(mpc_acosh(&mpc(args[0]), prec, r)),
        "c_atanh" => resc(mpc_atanh(&mpc(args[0]), prec, r)),
        "c_abs" => res(mpc_abs(&mpc(args[0]), prec, r)),
        "c_arg" => res(mpc_arg(&mpc(args[0]), prec, r)),
        "c_cos_pi" => encc(&mpc_cos_pi(&mpc(args[0]), prec, r)),
        "c_sin_pi" => encc(&mpc_sin_pi(&mpc(args[0]), prec, r)),
        "c_cbrt" => resc(mpc_cbrt(&mpc(args[0]), prec, r)),
        "c_reciprocal" => resc(mpc_reciprocal(&mpc(args[0]), prec, r)),
        "c_square" => encc(&mpc_square(&mpc(args[0]), prec, r)),
        "c_add" => encc(&mpc_add(&mpc(args[0]), &mpc(args[1]), prec, r)),
        "c_sub" => encc(&mpc_sub(&mpc(args[0]), &mpc(args[1]), prec, r)),
        "c_mul" => encc(&mpc_mul(&mpc(args[0]), &mpc(args[1]), prec, r)),
        "c_div" => resc(mpc_div(&mpc(args[0]), &mpc(args[1]), prec, r)),
        "c_pow" => resc(mpc_pow(&mpc(args[0]), &mpc(args[1]), prec, r)),
        "c_pow_int" => {
            let n: Int = args[1].strip_prefix("i:").unwrap().parse().unwrap();
            resc(mpc_pow_int(&mpc(args[0]), &n, prec, r))
        }
        "c_pow_mpf" => resc(mpc_pow_mpf(&mpc(args[0]), &mpf(args[1]), prec, r)),
        "c_nthroot" => {
            let n: i64 = args[1].strip_prefix("i:").unwrap().parse().unwrap();
            resc(mpc_nthroot(&mpc(args[0]), n, prec, r))
        }
        "gamma" => res(mpf_gamma(&mpf(args[0]), prec, r)),
        "rgamma" => res(mpf_rgamma(&mpf(args[0]), prec, r)),
        "factorial" => res(mpf_factorial(&mpf(args[0]), prec, r)),
        "loggamma" => res(mpf_loggamma(&mpf(args[0]), prec, r)),
        "psi0" => res(mpf_psi0(&mpf(args[0]), prec, r)),
        "harmonic" => res(mpf_harmonic(&mpf(args[0]), prec, r)),
        "psi" => res(mpf_psi(int_arg(args[0]), &mpf(args[1]), prec, r)),
        "zeta_int" => res(mpf_zeta_int(int_arg(args[0]), prec, r)),
        "zeta" => res(mpf_zeta(&mpf(args[1]), prec, r, int_arg(args[0]) != 0)),
        "bernfrac" => {
            let (p, q) = bernfrac(int_arg(args[0]));
            format!("(i:{p};i:{q})")
        }
        "c_gamma" => resc(mpc_gamma(&mpc(args[0]), prec, r)),
        "c_rgamma" => resc(mpc_rgamma(&mpc(args[0]), prec, r)),
        "c_factorial" => resc(mpc_factorial(&mpc(args[0]), prec, r)),
        "c_loggamma" => resc(mpc_loggamma(&mpc(args[0]), prec, r)),
        "c_psi0" => resc(mpc_psi0(&mpc(args[0]), prec, r)),
        "c_harmonic" => resc(mpc_harmonic(&mpc(args[0]), prec, r)),
        "c_psi" => resc(mpc_psi(int_arg(args[0]), &mpc(args[1]), prec, r)),
        _ => panic!("unknown op {op}"),
    };
    Some((got, want.to_string()))
}

#[test]
fn bit_exact_against_mpmath() {
    // BELA_MP_VECTORS names another vector file, e.g. from another seed.
    let path = std::env::var("BELA_MP_VECTORS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/vectors.txt")
        });
    let data = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read vector fixture {}: {error}", path.display()));
    let mut failures = Vec::new();
    let mut n = 0;
    std::panic::set_hook(Box::new(|_| {}));
    for line in data.lines() {
        let Ok(r) = std::panic::catch_unwind(|| eval(line)) else {
            failures.push(format!("{line}\n    PANIC"));
            n += 1;
            continue;
        };
        let Some((got, want)) = r else { continue };
        n += 1;
        if got != want {
            failures.push(format!("{line}\n    got  {got}"));
        }
    }
    for f in failures.iter().take(25) {
        eprintln!("{f}");
    }
    assert!(
        failures.is_empty(),
        "{} of {n} vectors differ",
        failures.len()
    );
}
