//! Expression dispatch and error translation for numeric gamma functions.
//!
//! Pure mpmath arithmetic lives in bela-mp, with no Func or kernel errors.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::build::evalf::numeric_errors::numeric_result;
use bela_mp::context::gamma as arithmetic;
use bela_mp::mpf::Mpf;

use super::MpNum;
use crate::expr::Func;

/// `mpmath.<name>(*args)` at precision `prec` for the gamma family.
pub(crate) fn gamma_mpmath_call(f: Func, args: &[MpNum], prec: i64) -> Option<MpNum> {
    let x = &args[0];
    let r = match f {
        Func::Gamma => arithmetic::gamma(x, prec),
        Func::LogGamma => arithmetic::loggamma(x, prec),
        Func::Factorial => arithmetic::factorial(x, prec),
        Func::Binomial => arithmetic::binomial(x, &args[1], prec),
        Func::RisingFactorial => arithmetic::rf(x, &args[1], prec),
        Func::FallingFactorial => arithmetic::ff(x, &args[1], prec),
        Func::Beta => arithmetic::beta(x, args.get(1).unwrap_or(x), prec),
        Func::Zeta => {
            if args.len() > 1 {
                let a1 = matches!(&args[1], MpNum::R(m) if *m == Mpf::one());
                if !a1 {
                    return None;
                }
            }
            arithmetic::zeta(x, prec)
        }
        // factorial2 has no mpmath function; polygamma has its own
        // _eval_evalf.
        _ => return None,
    };
    numeric_result(r)
}

/// Numeric failures are not an unevaluated special function.

/// `Some(None)` for a pole (the caller constructs zoo), `None` where mpmath
/// fails. Preserve optional conversion failures and the deferred-error channel.
pub(crate) fn polygamma_mpmath(s: &MpNum, z: &MpNum, prec: i64) -> Option<Option<MpNum>> {
    numeric_result(arithmetic::polygamma(s, z, prec))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use bela_mp::mpf::MpError;

    #[test]
    fn numeric_errors_still_use_the_kernel_boundary() {
        assert!(crate::take_pending_error().is_none());
        assert!(numeric_result::<()>(Err(MpError::Value("NotImplementedError"))).is_none());
        assert!(crate::take_pending_error().is_none());
        assert!(numeric_result::<()>(Err(MpError::Memory)).is_none());
        assert!(matches!(
            crate::take_pending_error(),
            Some(crate::Error::Memory)
        ));
        let order = MpNum::R(bela_mp::mpf::mpf_shift(&Mpf::one(), 1022));
        assert!(polygamma_mpmath(&order, &MpNum::R(Mpf::one()), 80).is_none());
        assert!(matches!(
            crate::take_pending_error(),
            Some(crate::Error::Overflow(message)) if message == "int too large to convert to float",
        ));
        assert!(matches!(
            polygamma_mpmath(&MpNum::R(Mpf::zero()), &MpNum::R(Mpf::zero()), 80),
            Some(None),
        ));
        assert!(crate::take_pending_error().is_none());
    }
}
