//! elementary adapter support.

use crate::*;

macro_rules! unary {
    ($($name:ident = $py:literal => $f:ident),* $(,)?) => {
        $(
            #[pyfunction]
            #[pyo3(name = $py)]
            pub(crate) fn $name(x: &Bound<'_, PyAny>) -> PyResult<Out> {
                apply(Func::$f, &[require(x)?])
            }
        )*
    };
}

unary!(
    sin = "sin" => Sin, cos = "cos" => Cos, tan = "tan" => Tan, asin = "asin" => Asin,
    acos = "acos" => Acos, atan = "atan" => Atan, sinh = "sinh" => Sinh, cosh = "cosh" => Cosh,
    tanh = "tanh" => Tanh, exp = "exp" => Exp, log = "log" => Log, abs = "Abs" => Abs,
    asinh = "asinh" => Asinh, acosh = "acosh" => Acosh, atanh = "atanh" => Atanh,
    re = "re" => Re, im = "im" => Im, conjugate = "conjugate" => Conjugate, arg = "arg" => Arg,
    sign = "sign" => Sign, cot = "cot" => Cot, coth = "coth" => Coth, acot = "acot" => Acot,
    acoth = "acoth" => Acoth,
    sec = "sec" => Sec, csc = "csc" => Csc, sech = "sech" => Sech, csch = "csch" => Csch,
    asec = "asec" => Asec, acsc = "acsc" => Acsc, asech = "asech" => Asech,
    acsch = "acsch" => Acsch,
);

#[pyfunction]
pub(crate) fn atan2(y: &Bound<'_, PyAny>, x: &Bound<'_, PyAny>) -> PyResult<Out> {
    apply(Func::Atan2, &[require(y)?, require(x)?])
}

#[pyfunction]
pub(crate) fn sqrt(x: &Bound<'_, PyAny>) -> PyResult<Out> {
    ctx().sqrt(&require(x)?).map(Out).map_err(err)
}
