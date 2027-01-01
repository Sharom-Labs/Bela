//! Native function mapping shared by language definitions and extension helpers.
use crate::NativeFail as Fail;
use bela_core::{Context, Expr, Func};
use num_bigint::BigInt;
/// Mathematica function names with a direct bela counterpart.
pub fn func_of(name: &str) -> Option<Func> {
    Some(match name {
        "hyper" | "Hypergeometric2F1" | "HypergeometricPFQ" => Func::Hyper,
        "Log" => Func::Log,
        "Exp" => Func::Exp,
        "Sin" => Func::Sin,
        "Sinc" => Func::Sinc,
        "Cos" => Func::Cos,
        "Tan" => Func::Tan,
        "Cot" => Func::Cot,
        "Sec" => Func::Sec,
        "Csc" => Func::Csc,
        "ArcSin" => Func::Asin,
        "ArcCos" => Func::Acos,
        "ArcTan" => Func::Atan,
        "ArcCot" => Func::Acot,
        "ArcSec" => Func::Asec,
        "ArcCsc" => Func::Acsc,
        "ArcSinh" => Func::Asinh,
        "ArcCosh" => Func::Acosh,
        "ArcTanh" => Func::Atanh,
        "ArcCoth" => Func::Acoth,
        "ArcSech" => Func::Asech,
        "ArcCsch" => Func::Acsch,
        "Sinh" => Func::Sinh,
        "Cosh" => Func::Cosh,
        "Tanh" => Func::Tanh,
        "Coth" => Func::Coth,
        "Sech" => Func::Sech,
        "Csch" => Func::Csch,
        "LogGamma" => Func::LogGamma,
        "Abs" => Func::Abs,
        "Gamma" => Func::Gamma,
        "Erf" => Func::Erf,
        "Erfc" => Func::Erfc,
        "FresnelS" => Func::Fresnels,
        "FresnelC" => Func::Fresnelc,
        "ExpIntegralE" => Func::Expint,
        "SinIntegral" => Func::Si,
        "CosIntegral" => Func::Ci,
        "SinhIntegral" => Func::Shi,
        "CoshIntegral" => Func::Chi,
        "PolyGamma" => Func::Polygamma,
        "ProductLog" => Func::LambertW,
        "Zeta" => Func::Zeta,
        "Erfi" => Func::Erfi,
        "ExpIntegralEi" => Func::Ei,
        "LogIntegral" => Func::LogIntegral,
        "PolyLog" => Func::Polylog,
        "EllipticE" => Func::EllipticE,
        "EllipticF" => Func::EllipticF,
        "EllipticPi" => Func::EllipticPi,
        "AppellF1" => Func::Appellf1,
        "OwenT" => Func::OwensT,
        _ => return None,
    })
}

pub fn number(c: &Context, s: &str) -> Result<Expr, Fail> {
    if let Ok(i) = s.parse::<i64>() {
        return Ok(c.integer(i));
    }
    if let Ok(b) = s.parse::<BigInt>() {
        return Ok(c.integer(bela_core::Integer::from(b)));
    }
    bela_parsing::sympy::parse_expr(c, s).map_err(|_| Fail::Unsupported(format!("number {s}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An expression with a function whose name is not read back would be an
    /// unknown call to the rules.
    #[test]
    fn printed_names_are_read_back() {
        let session = crate::Session::with_context(Context::new());
        for f in Func::ALL {
            let name = crate::math::func_name(f);
            if let Some(back) = func_of(name) {
                // Functions of one or two arguments share some names.
                assert_eq!(crate::math::func_name(back), name);
            }
        }
        for name in ["Sinh", "Cosh", "Tanh", "Coth", "Sech", "Csch", "LogGamma"] {
            assert_eq!(crate::math::func_name(func_of(name).unwrap()), name);
            assert!(session.is_system_symbol(name), "{name}");
        }
    }
}
