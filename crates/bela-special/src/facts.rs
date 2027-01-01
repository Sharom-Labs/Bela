//! The `_eval_is_<fact>` handlers of the special functions: `None` where
//! the class has no handler for the fact. (Those of `exp_polar`, `sinc`
//! and `Rem` are the kernel's, `build/special_hook.rs`.)
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask, fuzzy_or};
use crate::expr::{Context, Expr, Func};

fn is(e: &Expr, f: Fact) -> Option<bool> {
    ask(e, f)
}

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// Python's `a and b` on fuzzy values.
fn py_and(a: Option<bool>, b: impl FnOnce() -> Option<bool>) -> Option<bool> {
    match a {
        Some(true) => b(),
        other => other,
    }
}

/// The handler of `func(*args)` for `f`.
pub(crate) fn fact(c: &Context, func: Func, args: &[Expr], f: Fact) -> Option<Option<bool>> {
    use Fact::*;
    use Func as F;
    if func == F::LambertW {
        return c.lambertw_fact(args, f);
    }
    if func.is_bessel() {
        return c.bessel_fact(func, args, f);
    }
    match (func, f) {
        (F::Airyai | F::Airybi | F::Airyaiprime | F::Airybiprime, ExtendedReal) => {
            return Some(is(&args[0], ExtendedReal));
        }
        (F::Marcumq, Zero) => return Some(c.marcumq_is_zero(args)),
        (F::EllipticK | F::EllipticF, Zero) => return Some(c.elliptic_is_zero(func, args)),
        // SingularityFunction.is_real = True
        (F::SingularityFunction, Real | ExtendedReal | Complex) => return Some(Some(true)),
        // LeviCivita.is_integer = True
        (F::LeviCivita, Integer | Rational | Real | ExtendedReal | Complex | Finite) => {
            return Some(Some(true));
        }
        (_, Commutative) => {}
        (F::Subfactorial, _) => return Some(c.subfactorial_fact(&args[0], f)),
        (F::Multigamma, Real) => {
            return Some(c.multigamma_is_real(&args[0], &args[1]).unwrap_or(None));
        }
        (F::Digamma | F::Trigamma, _) => return Some(c.digamma_fact(func, &args[0], f)),
        (
            F::SingularityFunction
            | F::LeviCivita
            | F::Ynm
            | F::Znm
            | F::Multigamma
            | F::Mathieus
            | F::Mathieuc
            | F::Mathieusprime
            | F::Mathieucprime,
            _,
        ) => return Some(None),
        _ => {}
    }
    let z = args.first()?;
    let ext_real = || t(z, ExtendedReal);
    Some(match (func, f) {
        // erf
        (F::Erf, Real) => ext_real().then_some(true),
        (F::Erf, Imaginary) => t(z, Imaginary).then_some(true),
        (F::Erf, Finite) => fuzzy_or([is(z, Finite), is(z, ExtendedReal)]),
        (F::Erf, Zero) => {
            if !ext_real() {
                return Some(None);
            }
            is(z, Zero)
        }
        (F::Erf, Positive) => {
            if !ext_real() {
                return Some(None);
            }
            is(z, ExtendedPositive)
        }
        (F::Erf, Negative) => {
            if !ext_real() {
                return Some(None);
            }
            is(z, ExtendedNegative)
        }
        // erfc
        (F::Erfc, Real) => {
            if ext_real() {
                Some(true)
            } else if t(z, Imaginary) {
                Some(false)
            } else {
                None
            }
        }
        // erfi, the Fresnel integrals
        (F::Erfi | F::Fresnels | F::Fresnelc, ExtendedReal) => is(z, ExtendedReal),
        (F::Fresnels | F::Fresnelc, Finite) => is(z, ExtendedReal),
        (F::Erfi | F::Erfinv | F::Fresnels | F::Fresnelc, Zero) => is(z, Zero),
        (F::OwensT, _) => return crate::owens_t::fact(z, &args[1], f),
        // erf2
        (F::Erf2, ExtendedReal) => py_and(is(z, ExtendedReal), || is(&args[1], ExtendedReal)),
        (F::Erf2, Zero) => c.is_eq(z, &args[1]),
        // erfcinv
        (F::Erfcinv, Zero) => is(&c.sub_(z, &c.one()), Zero),
        (F::Erfcinv, Infinite) => fuzzy_or([is(z, Zero), c.is_eq(z, &c.int(2))]),
        // erf2inv
        (F::Erf2inv, Zero) => (t(z, Zero) && t(&args[1], Zero)).then_some(true),
        // li, Si, Shi
        (F::LogIntegral | F::Si | F::Shi, Zero) => t(z, Zero).then_some(true),
        // lowergamma, polylog
        (F::Lowergamma | F::Polylog, Zero) => t(&args[1], Zero).then_some(true),
        // betainc, betainc_regularized
        (F::Betainc | F::BetaincRegularized, Real) => {
            args.iter().all(|a| t(a, Real)).then_some(true)
        }
        _ => return None,
    })
}
