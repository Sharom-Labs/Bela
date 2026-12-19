use crate::{Failure, Result};
use bela_ball::{ComplexBall as C, Precision};
use bela_core::Func;

/// Function shapes with a supported real specialization. Arguments may still
/// fail a branch, singularity or resource check during evaluation.
pub fn supports_special(f: Func, arity: usize) -> bool {
    matches!(
        (f, arity),
        (
            Func::Fresnelc
                | Func::Fresnels
                | Func::Shi
                | Func::Chi
                | Func::Asinh
                | Func::Acosh
                | Func::Atanh
                | Func::Acot
                | Func::Acoth
                | Func::Asec
                | Func::Acsc
                | Func::Erf
                | Func::Erfc
                | Func::Erfi
                | Func::Si
                | Func::Ci
                | Func::Ei
                | Func::LogIntegral
                | Func::EllipticK
                | Func::EllipticE
                | Func::Gamma
                | Func::LogGamma
                | Func::Zeta,
            1
        ) | (
            Func::Lowergamma
                | Func::Uppergamma
                | Func::Beta
                | Func::Polylog
                | Func::Besselj
                | Func::Besseli
                | Func::Bessely
                | Func::Besselk
                | Func::JacobiSn
                | Func::JacobiCn
                | Func::JacobiDn
                | Func::JacobiAmplitude,
            2
        ) | (Func::Hyper, 3)
    )
}

pub(crate) fn evaluate(f: Func, a: &[C], p: Precision) -> Result<C> {
    Ok(match (f, a) {
        (Func::Asinh, [x]) => x.asinh(p)?,
        (Func::Acosh, [x]) => x.acosh(p)?,
        (Func::Atanh, [x]) => x.atanh(p)?,
        (Func::Acot, [x]) => x.acot(p)?,
        (Func::Acoth, [x]) => x.acoth(p)?,
        (Func::Asec, [x]) => x.asec(p)?,
        (Func::Acsc, [x]) => x.acsc(p)?,
        (Func::Fresnelc, [x]) => x.fresnel_c(p)?,
        (Func::Fresnels, [x]) => x.fresnel_s(p)?,
        (Func::Shi, [x]) => x.shi(p)?,
        (Func::Chi, [x]) => x.chi(p)?,
        (Func::Lowergamma, [a, x]) => x.gamma_lower(a, p)?,
        (Func::Uppergamma, [a, x]) => x.gamma_upper(a, p)?,
        (Func::Beta, [a, b]) => a.beta(b, p)?,
        (Func::Erf, [x]) => x.erf(p)?,
        (Func::Erfc, [x]) => x.erfc(p)?,
        (Func::Erfi, [x]) => x.erfi(p)?,
        (Func::Si, [x]) => x.si(p)?,
        (Func::Ci, [x]) => x.ci(p)?,
        (Func::Ei, [x]) => x.ei(p)?,
        (Func::LogIntegral, [x]) => x.li(p)?,
        (Func::Gamma, [x]) => x.gamma(p)?,
        (Func::LogGamma, [x]) => x.log_gamma(p)?,
        (Func::Zeta, [x]) => x.zeta(p)?,
        (Func::EllipticK, [x]) => x.elliptic_k(p)?,
        (Func::EllipticE, [x]) => x.elliptic_e(p)?,
        (Func::JacobiSn | Func::JacobiCn | Func::JacobiDn | Func::JacobiAmplitude, [x, m]) => {
            let [sn, cn, dn, am] = x.jacobi_elliptic(m, p)?;
            match f {
                Func::JacobiSn => sn,
                Func::JacobiCn => cn,
                Func::JacobiDn => dn,
                _ => am,
            }
        }
        (Func::Polylog, [s, x]) => x.polylog(s, p)?,
        (Func::Besselj, [s, x]) => x.bessel_j(s, p)?,
        (Func::Besseli, [s, x]) => x.bessel_i(s, p)?,
        (Func::Bessely, [s, x]) => x.bessel_y(s, p)?,
        (Func::Besselk, [s, x]) => x.bessel_k(s, p)?,
        _ => return Err(Failure::Unsupported("function head")),
    })
}
