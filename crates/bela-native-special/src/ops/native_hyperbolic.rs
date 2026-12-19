//! Native hyperbolic functions and their inverses, with the `arc` names of
//! NumPy (`arcsinh`, not SymPy's `asinh`).
use super::native_trigonometric::unary;
use bela_core::Func;

use crate::op::{Ty, pos};
use crate::{Op, Value};

unary! {
    SINH = Sinh, "sinh", "The hyperbolic sine.";
    COSH = Cosh, "cosh", "The hyperbolic cosine.";
    TANH = Tanh, "tanh", "The hyperbolic tangent.";
    COTH = Coth, "coth", "The hyperbolic cotangent.";
    SECH = Sech, "sech", "The hyperbolic secant.";
    CSCH = Csch, "csch", "The hyperbolic cosecant.";
    ARCSINH = Asinh, "arcsinh", "The inverse hyperbolic sine (principal branch).";
    ARCCOSH = Acosh, "arccosh", "The inverse hyperbolic cosine (principal branch).";
    ARCTANH = Atanh, "arctanh", "The inverse hyperbolic tangent (principal branch).";
    ARCCOTH = Acoth, "arccoth", "The inverse hyperbolic cotangent (principal branch).";
    ARCSECH = Asech, "arcsech", "The inverse hyperbolic secant (principal branch).";
    ARCCSCH = Acsch, "arccsch", "The inverse hyperbolic cosecant (principal branch).";
}

crate::register_ops! {
    SINH, COSH, TANH, COTH, SECH, CSCH, ARCSINH, ARCCOSH, ARCTANH, ARCCOTH, ARCSECH, ARCCSCH
}
