//! The native side of `PolyMatrix` (`PolyMatrixRep`), used by
//! `python/sympy_bela/_polymatrix.py`.
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::PolymatrixContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use pyo3::prelude::*;
use bela_core::Expr;
use bela_polytools::polymatrix::PolyMatrix;

use super::{Out, PyPoly, ctx, domain_spec, err, pp, require};

/// A matrix over `K[gens]`.
#[pyclass(frozen, name = "PolyMatrixRep", module = "sympy_bela._sympy_bela")]
pub(crate) struct PyPolyMatrix {
    pub(crate) inner: PolyMatrix,
}

fn wrap(m: PolyMatrix) -> PyPolyMatrix {
    PyPolyMatrix { inner: m }
}

fn exprs(items: &[Bound<'_, PyAny>]) -> PyResult<Vec<Expr>> {
    items.iter().map(require).collect()
}

// Mechanical private-carrier codec; interpretation/unification is native.
fn poly_input(value: &Bound<'_, PyAny>) -> bela_native::Value {
    match value.cast::<PyPoly>() {
        Ok(poly) => bela_native::Value::poly(poly.get().inner.clone(), false),
        Err(_) => crate::native::convert::retained_value(value),
    }
}

#[pymethods]
impl PyPolyMatrix {
    /// `PolyMatrix(rows, cols, items, *gens)` of expressions.
    #[staticmethod]
    fn from_exprs(
        rows: usize,
        cols: usize,
        items: Vec<Bound<'_, PyAny>>,
        gens: Vec<Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let (items, gens) = (exprs(&items)?, exprs(&gens)?);
        ctx()
            .pm_from_exprs(rows, cols, &items, &gens)
            .map(wrap)
            .map_err(err)
    }

    /// `PolyMatrix(rows, cols, polys)`.
    #[staticmethod]
    fn from_polys(rows: usize, cols: usize, items: Vec<PyRef<'_, PyPoly>>) -> PyResult<Self> {
        let ps: Vec<_> = items.iter().map(|p| p.inner.clone()).collect();
        ctx().pm_from_polys(rows, cols, &ps).map(wrap).map_err(err)
    }

    /// `PolyMatrix(rows, cols, items, ring=K[gens])`, `K` given as a
    /// domain spec.
    #[staticmethod]
    fn with_ring(
        py: Python<'_>,
        rows: usize,
        cols: usize,
        items: Vec<Bound<'_, PyAny>>,
        gens: Vec<Bound<'_, PyAny>>,
        kind: &str,
        dgens: Vec<Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let dom = ctx().domain_of(&domain_spec(kind, exprs(&dgens)?)?);
        let items = bela_native::Value::List(items.iter().map(poly_input).collect());
        let gens = bela_native::Value::List(
            gens.iter()
                .map(crate::native::convert::retained_value)
                .collect(),
        );
        crate::native::with_ctx(py, |c| {
            bela_native::ops::slim_ma1::polymatrix::with_ring_data(
                c, rows, cols, &items, &gens, &dom,
            )
        })
        .map(wrap)
    }

    #[staticmethod]
    fn zeros(m: usize, n: usize, gens: Vec<Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(wrap(ctx().pm_zeros(m, n, &exprs(&gens)?)))
    }

    #[staticmethod]
    fn eye(n: usize, gens: Vec<Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(wrap(ctx().pm_eye(n, &exprs(&gens)?)))
    }

    fn shape(&self) -> (usize, usize) {
        (self.inner.rows, self.inner.cols)
    }

    fn ring_name(&self) -> String {
        self.inner.ring_name()
    }

    fn ground_name(&self) -> String {
        self.inner.dom.name()
    }

    fn gens(&self) -> Vec<Out> {
        self.inner.gens.iter().cloned().map(Out).collect()
    }

    fn get(&self, i: usize, j: usize) -> PyPoly {
        pp(self.inner.get(i, j).clone())
    }

    fn flat(&self) -> Vec<PyPoly> {
        self.inner.data.iter().cloned().map(pp).collect()
    }

    fn slice(&self, rows: Vec<usize>, cols: Vec<usize>) -> Self {
        wrap(ctx().pm_slice(&self.inner, &rows, &cols))
    }

    fn add(&self, o: &PyPolyMatrix) -> PyResult<Self> {
        ctx().pm_add(&self.inner, &o.inner).map(wrap).map_err(err)
    }

    fn sub(&self, o: &PyPolyMatrix) -> PyResult<Self> {
        ctx().pm_sub(&self.inner, &o.inner).map(wrap).map_err(err)
    }

    fn mul(&self, o: &PyPolyMatrix) -> PyResult<Self> {
        ctx().pm_mul(&self.inner, &o.inner).map(wrap).map_err(err)
    }

    fn neg(&self) -> Self {
        wrap(ctx().pm_neg(&self.inner))
    }

    fn scale(&self, e: &Bound<'_, PyAny>) -> PyResult<Self> {
        ctx()
            .pm_scale(&self.inner, &require(e)?)
            .map(wrap)
            .map_err(err)
    }

    fn div(&self, e: &Bound<'_, PyAny>) -> PyResult<Self> {
        ctx()
            .pm_div(&self.inner, &require(e)?)
            .map(wrap)
            .map_err(err)
    }

    fn transpose(&self) -> Self {
        wrap(ctx().pm_transpose(&self.inner))
    }

    fn row_join(&self, o: &PyPolyMatrix) -> PyResult<Self> {
        ctx()
            .pm_row_join(&self.inner, &o.inner)
            .map(wrap)
            .map_err(err)
    }

    fn col_join(&self, o: &PyPolyMatrix) -> PyResult<Self> {
        ctx()
            .pm_col_join(&self.inner, &o.inner)
            .map(wrap)
            .map_err(err)
    }

    fn rref(&self) -> PyResult<(Self, Vec<usize>)> {
        let (m, p) = ctx().pm_rref(&self.inner).map_err(err)?;
        Ok((wrap(m), p))
    }

    fn nullspace(&self) -> PyResult<Vec<Self>> {
        Ok(ctx()
            .pm_nullspace(&self.inner)
            .map_err(err)?
            .into_iter()
            .map(wrap)
            .collect())
    }

    fn rank(&self) -> PyResult<usize> {
        ctx().pm_rank(&self.inner).map_err(err)
    }

    fn exprs(&self) -> Vec<Out> {
        ctx().pm_exprs(&self.inner).into_iter().map(Out).collect()
    }

    fn repr(&self) -> String {
        ctx().pm_repr(&self.inner)
    }

    fn same(&self, o: &PyPolyMatrix) -> bool {
        self.inner == o.inner
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyPolyMatrix>()?;
    Ok(())
}
