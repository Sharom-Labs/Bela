//! Typed conversion codecs; runtime variable/domain policy is native.
use super::errors::herr;
use pyo3::prelude::*;
use bela_core::Expr;
use bela_holonomic::Hf;
use bela_polys::domain::Dom;

pub(crate) fn from_hyper(func: &Expr, x0: &Expr, evalf: bool) -> PyResult<Hf> {
    bela_holonomic::convert::from_hyper(func, x0, evalf).map_err(herr)
}
pub(crate) fn from_meijerg(
    func: &Expr,
    x0: &Expr,
    evalf: bool,
    initcond: bool,
    domain: &Dom,
) -> PyResult<Hf> {
    bela_holonomic::convert::from_meijerg(func, x0, evalf, initcond, domain).map_err(herr)
}
