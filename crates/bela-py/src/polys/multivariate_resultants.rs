//! `sympy.polys.multivariate_resultants`: `DixonResultant` and
//! `MacaulayResultant` over `bela_resultants::multivariate_resultants`.
//! Matrices cross as `Matrix` objects (their `rows`, `cols`, `_flat`).
use bela_resultants::prelude::MultivariateResultantsDixonContext as _;
use bela_resultants::prelude::MultivariateResultantsMacaulayContext as _;
#[allow(unused_imports)]
use bela_resultants::prelude::*;

use pyo3::prelude::*;
use pyo3::types::PyList;
use bela_core::Expr;
use bela_core::matrix_data::Matrix;
use bela_resultants::multivariate_resultants::macaulay::Macaulay;

use crate::{Out, PyPoly, ctx, err, pp, require};

type Obj<'py> = Bound<'py, PyAny>;

fn exprs(o: &Obj<'_>) -> PyResult<Vec<Expr>> {
    o.try_iter()?.map(|e| require(&e?)).collect()
}

fn list<'py>(py: Python<'py>, es: &[Expr]) -> PyResult<Bound<'py, PyList>> {
    PyList::new(py, es.iter().map(|e| Out(e.clone())))
}

fn matrix_in(m: &Obj<'_>) -> PyResult<Matrix> {
    let (rows, cols): (usize, usize) =
        (m.getattr("rows")?.extract()?, m.getattr("cols")?.extract()?);
    let data = exprs(&m.getattr("_flat")?)?;
    Ok(Matrix::new(rows, cols, data))
}

fn matrix_out<'py>(py: Python<'py>, m: Matrix) -> PyResult<Obj<'py>> {
    let flat = list(py, &m.data)?;
    py.import("sympy_bela.matrices.dense")?
        .getattr("MutableDenseMatrix")?
        .call_method1("_fromflat", (m.rows, m.cols, flat))
}

fn poly_in(f: &Obj<'_>) -> PyResult<bela_polytools::poly::Poly> {
    Ok(f.getattr("_rep")?.cast::<PyPoly>()?.get().inner.clone())
}

/// A degree, `-oo` for `None`.
fn degree<'py>(py: Python<'py>, d: Option<i64>) -> PyResult<Obj<'py>> {
    match d {
        Some(d) => Ok(d.into_pyobject(py)?.into_any()),
        None => py
            .import("sympy_bela.sympy")?
            .getattr("S")?
            .getattr("NegativeInfinity"),
    }
}

fn degrees<'py>(py: Python<'py>, ds: &[Option<i64>]) -> PyResult<Bound<'py, PyList>> {
    PyList::new(
        py,
        ds.iter()
            .map(|d| degree(py, *d))
            .collect::<PyResult<Vec<_>>>()?,
    )
}

fn deprecated(py: Python<'_>, message: &str) -> PyResult<()> {
    let kw = pyo3::types::PyDict::new(py);
    kw.set_item("deprecated_since_version", "1.5")?;
    kw.set_item(
        "active_deprecations_target",
        "deprecated-dixonresultant-properties",
    )?;
    py.import("sympy_bela.utilities.exceptions")?
        .getattr("sympy_deprecation_warning")?
        .call((message,), Some(&kw))?;
    Ok(())
}

/// `DixonResultant(polynomials, variables)`.
#[pyclass(
    name = "DixonResultant",
    module = "sympy_bela.polys.multivariate_resultants"
)]
struct DixonResultant {
    polys: Vec<Expr>,
    vars: Vec<Expr>,
    dummies: Vec<Expr>,
    max_degrees: Vec<Option<i64>>,
}

#[pymethods]
impl DixonResultant {
    #[new]
    fn new(polynomials: &Obj<'_>, variables: &Obj<'_>) -> PyResult<Self> {
        let (polys, vars) = (exprs(polynomials)?, exprs(variables)?);
        let c = ctx();
        let dummies = c.dixon_dummy_variables(vars.len()).map_err(err)?;
        let max_degrees = c.dixon_max_degrees(&polys, vars.len()).map_err(err)?;
        Ok(DixonResultant {
            polys,
            vars,
            dummies,
            max_degrees,
        })
    }

    #[getter]
    fn polynomials<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        list(py, &self.polys)
    }

    #[getter]
    fn variables<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        list(py, &self.vars)
    }

    #[getter]
    fn n(&self) -> usize {
        self.vars.len()
    }

    #[getter]
    fn m(&self) -> usize {
        self.polys.len()
    }

    #[getter]
    fn dummy_variables<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        list(py, &self.dummies)
    }

    #[getter]
    fn _max_degrees<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        degrees(py, &self.max_degrees)
    }

    #[getter(max_degrees)]
    fn deprecated_max_degrees<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        deprecated(
            py,
            "\n            The max_degrees property of DixonResultant is deprecated.\n            ",
        )?;
        degrees(py, &self.max_degrees)
    }

    fn get_dixon_polynomial<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let f = ctx()
            .dixon_polynomial(&self.polys, &self.vars, &self.dummies)
            .map_err(err)?;
        py.import("sympy_bela.polys")?
            .getattr("Poly")?
            .call_method1("_new", (pp(f),))
    }

    /// The total degree of `prod(x_i**d_i)`, `d_i` the largest degrees.
    fn get_upper_degree(&self, py: Python<'_>) -> PyResult<i64> {
        deprecated(
            py,
            "\n            The get_upper_degree() method of DixonResultant is deprecated. Use\n            get_max_degrees() instead.\n            ",
        )?;
        Ok(self.max_degrees.iter().map(|d| d.unwrap_or(0).max(0)).sum())
    }

    fn get_max_degrees<'py>(
        &self,
        py: Python<'py>,
        polynomial: &Obj<'py>,
    ) -> PyResult<Bound<'py, PyList>> {
        let ds = ctx()
            .dixon_coeff_max_degrees(&poly_in(polynomial)?, &self.vars)
            .map_err(err)?;
        degrees(py, &ds)
    }

    fn get_dixon_matrix<'py>(&self, py: Python<'py>, polynomial: &Obj<'py>) -> PyResult<Obj<'py>> {
        let m = ctx()
            .dixon_matrix(&poly_in(polynomial)?, &self.vars)
            .map_err(err)?;
        matrix_out(py, m)
    }

    #[pyo3(name = "KSY_precondition")]
    fn ksy_precondition(&self, matrix: &Obj<'_>) -> PyResult<bool> {
        ctx().ksy_precondition(&matrix_in(matrix)?).map_err(err)
    }

    fn delete_zero_rows_and_columns<'py>(
        &self,
        py: Python<'py>,
        matrix: &Obj<'py>,
    ) -> PyResult<Obj<'py>> {
        matrix_out(py, ctx().delete_zero_rows_and_columns(&matrix_in(matrix)?))
    }

    fn product_leading_entries(&self, matrix: &Obj<'_>) -> PyResult<Out> {
        Ok(Out(ctx().product_leading_entries(&matrix_in(matrix)?)))
    }

    #[pyo3(name = "get_KSY_Dixon_resultant")]
    fn get_ksy_dixon_resultant(&self, matrix: &Obj<'_>) -> PyResult<Out> {
        ctx()
            .ksy_dixon_resultant(&matrix_in(matrix)?)
            .map(Out)
            .map_err(err)
    }
}

/// `MacaulayResultant(polynomials, variables)`.
#[pyclass(
    name = "MacaulayResultant",
    module = "sympy_bela.polys.multivariate_resultants"
)]
struct MacaulayResultant {
    s: Macaulay,
}

#[pymethods]
impl MacaulayResultant {
    #[new]
    fn new(polynomials: &Obj<'_>, variables: &Obj<'_>) -> PyResult<Self> {
        let (polys, vars) = (exprs(polynomials)?, exprs(variables)?);
        let s = ctx().macaulay_new(&polys, &vars).map_err(err)?;
        Ok(MacaulayResultant { s })
    }

    #[getter]
    fn polynomials<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        list(py, &self.s.polys)
    }

    #[getter]
    fn variables<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        list(py, &self.s.vars)
    }

    #[getter]
    fn n(&self) -> usize {
        self.s.vars.len()
    }

    #[getter]
    fn degrees(&self) -> Vec<usize> {
        self.s.degrees.clone()
    }

    #[getter]
    fn degree_m(&self) -> usize {
        self.s.degree_m
    }

    #[getter]
    fn monomials_size(&self) -> Out {
        Out(ctx().macaulay_size(&self.s))
    }

    #[getter]
    fn monomial_set<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        list(
            py,
            &ctx().macaulay_monomials(&self.s.vars, &self.s.monomial_set),
        )
    }

    fn _get_degree_m(&self) -> usize {
        self.s.degree_m
    }

    fn get_size(&self) -> Out {
        Out(ctx().macaulay_size(&self.s))
    }

    fn get_monomials_of_certain_degree<'py>(
        &self,
        py: Python<'py>,
        degree: usize,
    ) -> PyResult<Bound<'py, PyList>> {
        let ms = bela_resultants::multivariate_resultants::macaulay::monomials_of_degree(
            self.s.vars.len(),
            degree,
        );
        list(py, &ctx().macaulay_monomials(&self.s.vars, &ms))
    }

    fn get_row_coefficients<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let c = ctx();
        let rows = c.macaulay_row_coefficients(&self.s).map_err(err)?;
        let out = PyList::empty(py);
        for r in rows {
            out.append(list(py, &c.macaulay_monomials(&self.s.vars, &r))?)?;
        }
        Ok(out)
    }

    fn get_matrix<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        matrix_out(py, ctx().macaulay_matrix(&self.s).map_err(err)?)
    }

    fn get_reduced_nonreduced(&self) -> PyResult<(Vec<usize>, Vec<usize>)> {
        ctx().macaulay_reduced_nonreduced(&self.s).map_err(err)
    }

    fn get_submatrix<'py>(&self, py: Python<'py>, matrix: &Obj<'py>) -> PyResult<Obj<'py>> {
        let m = ctx()
            .macaulay_submatrix(&self.s, &matrix_in(matrix)?)
            .map_err(err)?;
        matrix_out(py, m)
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<DixonResultant>()?;
    m.add_class::<MacaulayResultant>()
}
