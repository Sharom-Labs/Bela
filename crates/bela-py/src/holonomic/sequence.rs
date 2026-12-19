//! Binding codecs for engine-owned series/closed-form algorithms.
use super::errors::herr;
use pyo3::prelude::*;
use bela_core::Expr;
pub(crate) use bela_holonomic::sequence::{HSeq, SeqSol};
use bela_holonomic::series::{HfSeries as EngineSeries, Series};
pub(crate) use bela_holonomic::series::{HyperOut, Limits, SeriesOut};
use bela_holonomic::{Hf, Val};
use bela_native::ops::slim_ho1_series::Runtime;

fn run<T>(
    function: &Hf,
    work: impl FnOnce(&Series<'_>) -> bela_holonomic::Result<T>,
) -> PyResult<T> {
    crate::host_attach(|py| {
        crate::native::with_ctx(py, |c| Ok(work(&Series::new(function, &Runtime(c)))))?
            .map_err(herr)
    })
}
pub(crate) trait HfSeries {
    fn change_x(&self, z: &Expr) -> PyResult<Hf>;
    fn to_sequence(&self, lb: bool) -> PyResult<Vec<SeqSol>>;
    fn frobenius(&self, lb: bool) -> PyResult<Vec<SeqSol>>;
    fn series(
        &self,
        n: i64,
        coefficient: bool,
        order: bool,
        recur: Option<Vec<SeqSol>>,
    ) -> PyResult<SeriesOut>;
    fn to_hyper(&self, as_list: bool, recur: Option<Vec<SeqSol>>) -> PyResult<HyperOut>;
    fn to_expr(&self) -> PyResult<Expr>;
    fn to_meijerg(&self) -> PyResult<Expr>;
    fn change_ics(&self, b: &Expr, lenics: Option<usize>) -> PyResult<Hf>;
    fn integrate(&self, limits: &Limits, initcond: bool) -> PyResult<Val>;
}
impl HfSeries for Hf {
    fn change_x(&self, z: &Expr) -> PyResult<Hf> {
        run(self, |s| s.change_x(z))
    }
    fn to_sequence(&self, lb: bool) -> PyResult<Vec<SeqSol>> {
        run(self, |s| s.to_sequence(lb))
    }
    fn frobenius(&self, lb: bool) -> PyResult<Vec<SeqSol>> {
        run(self, |s| s.frobenius(lb))
    }
    fn series(
        &self,
        n: i64,
        coefficient: bool,
        order: bool,
        recur: Option<Vec<SeqSol>>,
    ) -> PyResult<SeriesOut> {
        run(self, |s| s.series(n, coefficient, order, recur))
    }
    fn to_hyper(&self, as_list: bool, recur: Option<Vec<SeqSol>>) -> PyResult<HyperOut> {
        run(self, |s| s.to_hyper(as_list, recur))
    }
    fn to_expr(&self) -> PyResult<Expr> {
        run(self, |s| s.to_expr())
    }
    fn to_meijerg(&self) -> PyResult<Expr> {
        run(self, |s| s.to_meijerg())
    }
    fn change_ics(&self, b: &Expr, lenics: Option<usize>) -> PyResult<Hf> {
        run(self, |s| s.change_ics(b, lenics))
    }
    fn integrate(&self, limits: &Limits, initcond: bool) -> PyResult<Val> {
        run(self, |s| s.integrate(limits, initcond))
    }
}
