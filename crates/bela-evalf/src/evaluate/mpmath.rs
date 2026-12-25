//! Built-in mpmath adapters: real/complex dispatch and reciprocal wrappers.

use super::*;
use bela_mp::mpf::MpResult;

// Numeric values and arithmetic are shared below the expression evaluator.
pub(super) use bela_mp::context::{MpNum, wrapped};

/// An argument of a memoized value, compared exactly.
#[derive(PartialEq, Eq, Hash)]
enum Arg {
    R(Mpf),
    C(Mpf, Mpf),
}

type Values = std::collections::HashMap<(Func, i64, Vec<Arg>), MpNum>;

thread_local! {
    /// The values of elementary functions during one evaluation request.
    /// Measuring a value at several precisions asks for the same function
    /// values many times (`asin(5)` 25000 times in one comparison). As in
    /// `DIRECT_EVAL`, nothing survives the request.
    static VALUES: std::cell::RefCell<Option<Values>> = const { std::cell::RefCell::new(None) };
}

/// Opens the request's memo of function values, unless one is open.
pub(super) struct ValuesScope(bool);
impl ValuesScope {
    pub(super) fn new() -> Self {
        Self(VALUES.with_borrow_mut(|slot| {
            if slot.is_some() {
                return false;
            }
            *slot = Some(Values::new());
            true
        }))
    }
}
impl Drop for ValuesScope {
    fn drop(&mut self) {
        if self.0 {
            VALUES.with_borrow_mut(|slot| *slot = None);
        }
    }
}

/// Functions whose values depend on their arguments and precision only: no
/// table of theirs is kept at one precision and reused at another.
fn memoized(f: Func) -> bool {
    matches!(
        f,
        Func::Sin
            | Func::Cos
            | Func::Tan
            | Func::Asin
            | Func::Acos
            | Func::Atan
            | Func::Log
            | Func::Exp
    )
}

/// Reducing an argument of size `2**m` modulo pi or log(2) takes `m` more bits
/// of the constant. Past this many the call stays unevaluated:
/// exp(exp(exp(exp(E)))) would need millions.
pub(super) const MAX_REDUCTION_BITS: i64 = 1 << 20;

fn reduces_argument(f: Func) -> bool {
    matches!(
        f,
        Func::Exp | Func::Sin | Func::Cos | Func::Tan | Func::Sinh | Func::Cosh
    )
}

fn huge(x: &MpNum) -> bool {
    let huge = |m: &Mpf| !m.man.is_zero() && &m.exp + m.bc > MAX_REDUCTION_BITS;
    match x {
        MpNum::R(m) => huge(m),
        MpNum::C((re, im)) => huge(re) || huge(im),
    }
}

/// `mpmath_call`, remembered for the evaluation request. A failure, which
/// defers its error, is computed again each time.
pub(super) fn memo_mpmath_call(f: Func, args: &[MpNum], prec: i64) -> Option<MpNum> {
    if !memoized(f) || VALUES.with_borrow(Option::is_none) {
        return mpmath_call(f, args, prec);
    }
    let key = (
        f,
        prec,
        args.iter()
            .map(|x| match x {
                MpNum::R(x) => Arg::R(x.clone()),
                MpNum::C((re, im)) => Arg::C(re.clone(), im.clone()),
            })
            .collect::<Vec<_>>(),
    );
    if let Some(v) = VALUES.with_borrow(|slot| slot.as_ref()?.get(&key).cloned()) {
        return Some(v);
    }
    let v = mpmath_call(f, args, prec)?;
    VALUES.with_borrow_mut(|slot| {
        if let Some(values) = slot
            && values.len() < 4096
        {
            values.insert(key, v.clone());
        }
    });
    Some(v)
}

/// Reciprocal argument of the inverse reciprocal functions. A failed
/// division is an mpmath error, not a missing numerical implementation.
fn inverse_input(f: Func, x: &MpNum, prec: i64) -> Option<MpResult<MpNum>> {
    match x.recip(prec) {
        Ok(y) => mpmath_call(f, &[y], prec).map(Ok),
        Err(error) => Some(Err(error)),
    }
}

/// `mpmath.<name>(*args)` at precision `prec` (round to nearest), for the
/// built-in functions SymPy evaluates through mpmath.
pub(super) fn mpmath_call(f: Func, args: &[MpNum], prec: i64) -> Option<MpNum> {
    let x = &args[0];
    if (reduces_argument(f) || f == Func::Tanh && matches!(x, MpNum::C(_))) && huge(x) {
        return None;
    }
    let ok = |v: Mpf| Ok(v);
    let okc = |v: Mpc| Ok(v);
    let r = match f {
        Func::Sin => wrapped(
            x,
            prec,
            |m, p, r| ok(ef::mpf_sin(m, p, r)),
            |z, p, r| okc(mc::mpc_sin(z, p, r)),
        ),
        Func::Cos => wrapped(
            x,
            prec,
            |m, p, r| ok(ef::mpf_cos(m, p, r)),
            |z, p, r| okc(mc::mpc_cos(z, p, r)),
        ),
        Func::Tan => wrapped(x, prec, ef::mpf_tan, mc::mpc_tan),
        Func::Sinh => wrapped(
            x,
            prec,
            |m, p, r| Ok(ef::mpf_sinh(m, p, r)),
            |z, p, r| Ok(mc::mpc_sinh(z, p, r)),
        ),
        Func::Cosh => wrapped(
            x,
            prec,
            |m, p, r| Ok(ef::mpf_cosh(m, p, r)),
            |z, p, r| Ok(mc::mpc_cosh(z, p, r)),
        ),
        Func::Tanh => wrapped(x, prec, |m, p, r| ok(ef::mpf_tanh(m, p, r)), mc::mpc_tanh),
        Func::Asin => wrapped(x, prec, ef::mpf_asin, mc::mpc_asin),
        Func::Acos => wrapped(x, prec, ef::mpf_acos, mc::mpc_acos),
        Func::Atan => wrapped(x, prec, |m, p, r| ok(ef::mpf_atan(m, p, r)), mc::mpc_atan),
        Func::Asinh => wrapped(x, prec, ef::mpf_asinh, mc::mpc_asinh),
        Func::Acosh => wrapped(x, prec, ef::mpf_acosh, mc::mpc_acosh),
        Func::Atanh => wrapped(x, prec, ef::mpf_atanh, mc::mpc_atanh),
        Func::Exp => wrapped(
            x,
            prec,
            |m, p, r| Ok(ef::mpf_exp(m, p, r)),
            |z, p, r| Ok(mc::mpc_exp(z, p, r)),
        ),
        Func::Log => wrapped(x, prec, ef::mpf_log, mc::mpc_log),
        Func::Atan2 => {
            let (MpNum::R(y), MpNum::R(xx)) = (&args[0], &args[1]) else {
                return None;
            };
            ef::mpf_atan2(y, xx, prec, RND).map(MpNum::R)
        }
        // fabs: abs(x)
        Func::Abs => match x {
            MpNum::R(m) => Ok(MpNum::R(mp::mpf_abs(m, prec, RND))),
            MpNum::C(z) => mc::mpc_abs(z, prec, RND).map(MpNum::R),
        },
        Func::Re => Ok(match x {
            MpNum::R(m) => MpNum::R(m.clone()),
            MpNum::C(z) => MpNum::R(z.0.clone()),
        }),
        Func::Im => Ok(match x {
            MpNum::R(_) => MpNum::R(Mpf::zero()),
            MpNum::C(z) => MpNum::R(z.1.clone()),
        }),
        Func::Transpose => Ok(x.clone()),
        Func::Conjugate | Func::Adjoint => Ok(match x {
            MpNum::R(m) => MpNum::R(m.clone()),
            MpNum::C(z) => MpNum::C(mc::mpc_conjugate(z, prec, RND)),
        }),
        // atan2(im(x), re(x))
        Func::Arg => match x {
            MpNum::R(m) => ef::mpf_atan2(&Mpf::zero(), m, prec, RND).map(MpNum::R),
            MpNum::C(z) => ef::mpf_atan2(&z.1, &z.0, prec, RND).map(MpNum::R),
        },
        Func::Sign => {
            if x.is_zero() || matches!(x, MpNum::R(m) if m.is_nan()) {
                Ok(x.clone())
            } else {
                match x {
                    MpNum::R(m) => Ok(MpNum::R(if mp::mpf_gt(m, &Mpf::zero()) {
                        Mpf::one()
                    } else {
                        Mpf::none()
                    })),
                    MpNum::C(z) => {
                        let a = mc::mpc_abs(z, prec, RND);
                        a.and_then(|a| mc::mpc_div_mpf(z, &a, prec, RND))
                            .map(MpNum::C)
                    }
                }
            }
        }
        // No mpmath function: `Function._eval_evalf` gives up.
        Func::Heaviside | Func::DiracDelta | Func::Min | Func::Max | Func::Piecewise => {
            return None;
        }
        // mpmath's floor, ceil and frac: componentwise on complex values.
        Func::Floor => wrapped(
            x,
            prec,
            |m, p, r| ok(mp::mpf_floor(m, p, r)),
            |z, p, r| okc(mc::mpc_floor(z, p, r)),
        ),
        Func::Ceiling => wrapped(
            x,
            prec,
            |m, p, r| ok(mp::mpf_ceil(m, p, r)),
            |z, p, r| okc(mc::mpc_ceil(z, p, r)),
        ),
        Func::Frac => wrapped(
            x,
            prec,
            |m, p, r| ok(mp::mpf_frac(m, p, r)),
            |z, p, r| okc((mp::mpf_frac(&z.0, p, r), mp::mpf_frac(&z.1, p, r))),
        ),
        Func::TruncatedFrac => {
            let MpNum::R(m) = x else { return None };
            if m.is_special() {
                return None;
            }
            let r = Rnd::Nearest;
            let frac = mp::mpf_frac(&mp::mpf_abs(m, 0, r), prec, r);
            Ok(MpNum::R(if m.sign == 0 {
                frac
            } else {
                mp::mpf_neg(&frac, prec, r)
            }))
        }
        // mpmath has no `Mod`: Function._eval_evalf gives None.
        Func::Mod => return None,
        Func::Factorial
        | Func::Factorial2
        | Func::Binomial
        | Func::RisingFactorial
        | Func::FallingFactorial
        | Func::Gamma
        | Func::LogGamma
        | Func::Polygamma
        | Func::Zeta
        | Func::Beta
        | Func::Catalan => return kernel::ext::special_functions::get()?.mpmath(f, args, prec),
        // mpmath's harmonic and zeta(m) - zeta(m, n + 1) aren't ported.
        Func::Harmonic => return None,
        // No mpmath values here: `function_eval_evalf` reports them.
        Func::Jacobi
        | Func::Gegenbauer
        | Func::ChebyshevT
        | Func::ChebyshevU
        | Func::ChebyshevTRoot
        | Func::ChebyshevURoot
        | Func::Legendre
        | Func::AssocLegendre
        | Func::Hermite
        | Func::HermiteProb
        | Func::Laguerre
        | Func::AssocLaguerre => return None,
        // `build/special` evaluates these.
        f if f.is_special_fn() => return None,
        // The C99 functions of `sympy.codegen.cfunctions` mpmath has.
        Func::Expm1 => codegen_mp::expm1(x, prec),
        Func::Log1p => codegen_mp::log1p(x, prec),
        Func::Log10 => codegen_mp::log10(x, prec),
        Func::Hypot => codegen_mp::hypot(x, &args[1], prec),
        f if f.is_codegen_fn() || f.is_transform() => return None,
        // `build/numbers` evaluates these.
        Func::Fibonacci
        | Func::Lucas
        | Func::Tribonacci
        | Func::Bernoulli
        | Func::Bell
        | Func::Euler
        | Func::Genocchi
        | Func::Andre
        | Func::Partition
        | Func::Motzkin
        | Func::Totient
        | Func::ReducedTotient
        | Func::Mobius
        | Func::Primenu
        | Func::Primeomega
        | Func::Primepi
        | Func::DivisorSigma
        | Func::UdivisorSigma
        | Func::LegendreSymbol
        | Func::JacobiSymbol
        | Func::KroneckerSymbol
        | Func::KroneckerDelta => return None,
        // defun_wrapped: ten extra bits, then rounded with `+`;
        // sec(z) = 1/cos(z), asec(z) = acos(1/z) and so on.
        Func::Sec
        | Func::Csc
        | Func::Sech
        | Func::Csch
        | Func::Asec
        | Func::Acsc
        | Func::Asech
        | Func::Acsch => {
            let wp = prec + 10;
            let inverse_of = |g: Func| inverse_input(g, x, wp);
            let r = match f {
                Func::Sec => mpmath_call(Func::Cos, args, wp).map(|t| t.recip(wp)),
                Func::Csc => mpmath_call(Func::Sin, args, wp).map(|t| t.recip(wp)),
                Func::Sech => mpmath_call(Func::Cosh, args, wp).map(|t| t.recip(wp)),
                Func::Csch => mpmath_call(Func::Sinh, args, wp).map(|t| t.recip(wp)),
                Func::Asec => inverse_of(Func::Acos),
                Func::Acsc => inverse_of(Func::Asin),
                Func::Asech => inverse_of(Func::Acosh),
                _ => inverse_of(Func::Asinh),
            }?;
            r.map(|v| v.pos(prec))
        }
        // defun_wrapped: ten extra bits, then rounded with `+`.
        Func::Cot | Func::Coth | Func::Acot | Func::Acoth => {
            let wp = prec + 10;
            // mpmath's inverse cotangents explicitly handle zero before
            // dividing; cot/coth instead let reciprocal division raise.
            if x.is_zero() && matches!(f, Func::Acot | Func::Acoth) {
                let half_pi = mp::mpf_shift(&ef::mpf_pi(wp, RND), -1);
                let value = if f == Func::Acot {
                    MpNum::R(half_pi)
                } else {
                    MpNum::C((Mpf::zero(), half_pi))
                };
                return Some(value.pos(prec));
            }
            let r = match f {
                Func::Cot => mpmath_call(Func::Tan, args, wp).map(|t| t.recip(wp)),
                Func::Coth => mpmath_call(Func::Tanh, args, wp).map(|t| t.recip(wp)),
                Func::Acot => inverse_input(Func::Atan, x, wp),
                _ => inverse_input(Func::Atanh, x, wp),
            }?;
            r.map(|v| v.pos(prec))
        }
        _ => unreachable!("special functions are handled above"),
    };
    match r {
        Ok(value) => Some(value),
        Err(error) => {
            kernel::build::defer_error(error.into());
            None
        }
    }
}
