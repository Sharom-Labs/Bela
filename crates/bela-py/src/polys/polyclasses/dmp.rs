//! `DMP`: a dense multivariate polynomial `rep` in `lev + 1` variables over
//! a domain, as SymPy's `DMP_Python`. Its algorithms are the dense
//! functions of `bela-polys`; this file holds the representation and the
//! conversions the methods (in `methods.rs`) share.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};
use bela_polys::densebasic::{self as db, Dmp};
use bela_polys::domain::{Coef, Dom, PResult};

use crate::polys::conv::dmp_in;
use crate::polys::errors::{UnificationFailed, perr};

/// SymPy's `DMP`: the public factory, and the class the methods shared by
/// every backend are installed on. It holds no data: every instance is a
/// [`PyDMP`] (`DMP_Python`), bela's one backend.
#[pyclass(
    subclass,
    frozen,
    name = "DMP",
    module = "sympy_bela._sympy_bela.polys.polyclasses"
)]
pub struct PyDMPBase;

/// A dense polynomial (SymPy's `DMP_Python`).
#[pyclass(
    frozen,
    extends = PyDMPBase,
    name = "DMP_Python",
    module = "sympy_bela._sympy_bela.polys.polyclasses"
)]
#[derive(Clone)]
pub struct PyDMP {
    pub rep: Dmp,
    pub lev: usize,
    pub dom: Dom,
    pub raw_rep: Option<bela_native::Value>,
}

impl From<PyDMP> for pyo3::PyClassInitializer<PyDMP> {
    fn from(value: PyDMP) -> Self {
        pyo3::PyClassInitializer::from(PyDMPBase).add_subclass(value)
    }
}

impl<'py> IntoPyObject<'py> for PyDMP {
    type Target = PyDMP;
    type Output = Bound<'py, PyDMP>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Bound<'py, PyDMP>> {
        Bound::new(py, self)
    }
}

/// `_rec_validate`: the levels at which the leaves of the nested lists sit.
fn levels(g: &Bound<'_, PyAny>, i: usize, out: &mut Vec<usize>) -> PyResult<()> {
    let items: Vec<Bound<'_, PyAny>> = if let Ok(l) = g.cast::<PyList>() {
        l.iter().collect()
    } else {
        out.push(i.saturating_sub(1));
        return Ok(());
    };
    if items.is_empty() {
        out.push(i);
    }
    for c in &items {
        levels(c, i + 1, out)?;
    }
    Ok(())
}

/// `_rec_strip`: strip every level.
fn rec_strip(f: Dmp, u: usize) -> Dmp {
    match f {
        Dmp::L(v) => Dmp::L(db::dup_strip(v)),
        Dmp::N(v) if u > 0 => db::dmp_strip(
            Dmp::N(v.into_iter().map(|c| rec_strip(c, u - 1)).collect()),
            u,
        ),
        f => f,
    }
}

/// `dmp_validate(f)`: the level of a nested list.
pub fn validate(f: &Bound<'_, PyAny>) -> PyResult<usize> {
    if f.cast::<PyList>().is_err() {
        return Err(crate::CoercionFailed::new_err(format!(
            "expected list, got {}",
            f.get_type().name()?
        )));
    }
    let mut out = vec![];
    levels(f, 0, &mut out)?;
    out.sort_unstable();
    out.dedup();
    match out.as_slice() {
        [u] => Ok(*u),
        _ => Err(PyValueError::new_err(
            "invalid data structure for a multivariate polynomial",
        )),
    }
}

impl PyDMP {
    /// `DMP(rep, dom, lev=None)`: a validated, stripped polynomial.
    pub fn construct(
        rep: &Bound<'_, PyAny>,
        dom: &Bound<'_, PyAny>,
        lev: Option<usize>,
    ) -> PyResult<Self> {
        let lev = match lev {
            Some(_) if rep.cast::<PyList>().is_err() => {
                return Err(crate::CoercionFailed::new_err(format!(
                    "expected list, got {}",
                    rep.get_type().repr()?
                )));
            }
            Some(l) => l,
            None => validate(rep)?,
        };
        PyDMP::from_py(rep, lev, crate::polys::conv::dom_of(dom)?)
    }

    pub fn new(rep: Dmp, lev: usize, dom: Dom) -> Self {
        PyDMP {
            rep,
            lev,
            dom,
            raw_rep: None,
        }
    }

    /// A nested list converted into `dom` and stripped.
    pub fn from_py(rep: &Bound<'_, PyAny>, lev: usize, dom: Dom) -> PyResult<Self> {
        let f = dmp_in(rep, lev, &dom)?;
        Ok(PyDMP::new(rec_strip(f, lev), lev, dom))
    }

    /// A result at the same level and domain.
    pub fn per(&self, rep: Dmp) -> Self {
        PyDMP::new(rep, self.lev, self.dom.clone())
    }

    pub fn per_r(&self, rep: PResult<Dmp>) -> PyResult<Self> {
        rep.map(|r| self.per(r)).map_err(perr)
    }

    /// `f.convert(dom)`.
    pub fn convert_to(&self, dom: &Dom) -> Self {
        if *dom == self.dom {
            return self.clone();
        }
        PyDMP::new(
            db::dmp_convert(&self.rep, self.lev, &self.dom, dom),
            self.lev,
            dom.clone(),
        )
    }

    /// `unify_DMP(f, g)`: both at the same level over a common domain.
    pub fn unify(&self, g: &Bound<'_, PyAny>) -> PyResult<(Self, Self)> {
        let g = match g.cast::<PyDMP>() {
            Ok(g) if g.get().lev == self.lev => g.get().clone(),
            _ => {
                return Err(UnificationFailed::new_err(format!(
                    "Cannot unify {} with {}",
                    bela_native::dense_polynomial::DensePolynomialValue {
                        rep: self.rep.clone(),
                        lev: self.lev,
                        dom: self.dom.clone(),
                        raw_rep: self.raw_rep.clone(),
                        source: None,
                    }
                    .py_repr()
                    .map_err(|error| crate::native::error(g.py(), error))?,
                    g.repr()?
                )));
            }
        };
        if g.dom == self.dom {
            return Ok((self.clone(), g));
        }
        let dom = self.dom.unify(&g.dom, None).map_err(perr)?;
        Ok((self.convert_to(&dom), g.convert_to(&dom)))
    }

    /// The level-0 coefficients (univariate methods).
    pub fn univariate(&self) -> PyResult<&Vec<Coef>> {
        if self.lev != 0 {
            return Err(PyValueError::new_err("univariate polynomial expected"));
        }
        Ok(self.rep.leaf())
    }
}

/// An `int` argument, or SymPy's `TypeError`.
pub fn int_arg(x: &Bound<'_, PyAny>) -> PyResult<i64> {
    if x.cast::<pyo3::types::PyInt>().is_err() {
        return Err(PyTypeError::new_err(format!(
            "``int`` expected, got {}",
            x.get_type().repr()?
        )));
    }
    x.extract()
}

/// A variable index `0 <= j <= lev`.
pub fn var_arg(j: &Bound<'_, PyAny>, lev: usize) -> PyResult<usize> {
    let j = int_arg(j)?;
    if j < 0 || j as usize > lev {
        return Err(PyValueError::new_err(format!("invalid variable index {j}")));
    }
    Ok(j as usize)
}

/// A tuple of Python objects.
pub fn tuple<'py>(py: Python<'py>, items: Vec<Bound<'py, PyAny>>) -> PyResult<Bound<'py, PyAny>> {
    Ok(PyTuple::new(py, items)?.into_any())
}
