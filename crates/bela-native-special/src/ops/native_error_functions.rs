//! Native Fresnel integrals under descriptive names (`fresnel_sine`, not
//! SymPy's `fresnels`; native API design, "Functions sweep"). Both use the
//! normalized argument pi*t**2/2, as SymPy, SciPy, Mathematica and DLMF do.
use super::native_trigonometric::unary;
use bela_core::Func;

use crate::op::{Ty, pos};
use crate::{Op, Value};

unary! {
    FRESNEL_SINE = Fresnels, "fresnel_sine",
        "The Fresnel sine integral S(x), the integral of sin(pi*t**2/2) from 0 to x.";
    FRESNEL_COSINE = Fresnelc, "fresnel_cosine",
        "The Fresnel cosine integral C(x), the integral of cos(pi*t**2/2) from 0 to x.";
}

crate::register_ops! { FRESNEL_SINE, FRESNEL_COSINE }
