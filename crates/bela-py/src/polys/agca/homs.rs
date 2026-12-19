//! `sympy.polys.agca.homomorphisms` in Python: the homomorphism classes
//! over `bela_polys::agca::hom::Hom`, and `homomorphism`.
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::PyList;
use bela_polys::agca::hom::{Hom, HomKind, target};
use bela_polys::domain::PolyError;

use super::modules::{elem_of, input, is_coercion, wrap_module};
use crate::polys::conv::convert_py;
use crate::polys::domains::wrap_dom;
use crate::polys::errors::perr;

type Obj<'py> = Bound<'py, PyAny>;

/// `ModuleHomomorphism`: the base of the homomorphism classes.
#[pyclass(
    subclass,
    frozen,
    name = "ModuleHomomorphism",
    module = "sympy_bela._sympy_bela.polys.agca"
)]
pub struct PyHom {
    pub(crate) h: Arc<Hom>,
    pub(crate) state: bela_native::shared::Shared<Arc<Hom>>,
}

#[pyclass(extends = PyHom, subclass, frozen, name = "MatrixHomomorphism", module = "sympy_bela._sympy_bela.polys.agca")]
pub struct PyMatrixHom;

#[pyclass(extends = PyMatrixHom, frozen, name = "FreeModuleHomomorphism", module = "sympy_bela._sympy_bela.polys.agca")]
pub struct PyFreeModuleHom;

#[pyclass(extends = PyMatrixHom, frozen, name = "SubModuleHomomorphism", module = "sympy_bela._sympy_bela.polys.agca")]
pub struct PySubModuleHom;

impl PyHom {
    pub(crate) fn wrap(py: Python<'_>, h: Arc<Hom>) -> PyResult<Obj<'_>> {
        Self::from_shared(py, bela_native::ops::polys::agca_homs::shared(h))
    }
    pub(crate) fn from_shared(
        py: Python<'_>,
        state: bela_native::shared::Shared<Arc<Hom>>,
    ) -> PyResult<Obj<'_>> {
        let h = state
            .lock()
            .map_err(|_| {
                pyo3::exceptions::PyRuntimeError::new_err("shared homomorphism state poisoned")
            })?
            .clone();
        let class = match h.kind {
            HomKind::Free => "FreeModuleHomomorphism",
            HomKind::Sub => "SubModuleHomomorphism",
        };
        let domain = wrap_module(py, h.domain.clone())?;
        let codomain = wrap_module(py, h.codomain.clone())?;
        let target = target(&h.codomain);
        let matrix = h
            .matrix
            .iter()
            .map(|row| super::modules::elem_of(py, &target, row.clone()))
            .collect::<PyResult<Vec<_>>>()?;
        let result = py
            .import("sympy_bela.polys.agca.homomorphisms")?
            .getattr(class)?
            .call1((domain, codomain, pyo3::types::PyTuple::new(py, matrix)?))?;
        let (kernel, image) = h.cached_results();
        if let Some(kernel) = kernel {
            result.setattr("_ker", wrap_module(py, kernel)?)?;
        }
        if let Some(image) = image {
            result.setattr("_img", wrap_module(py, image)?)?;
        }
        Ok(result)
    }

    /// `self._mul_scalar(c)` of a ring element.
    fn scaled<'py>(&self, py: Python<'py>, c: &bela_polys::domain::Coef) -> PyResult<Obj<'py>> {
        PyHom::wrap(py, self.h.mul_scalar(c).map_err(perr)?)
    }
}

/// `_sympy_matrix()`: the matrix as a SymPy `Matrix`, one column per
/// image of a generator.
fn sympy_matrix<'py>(py: Python<'py>, h: &Hom) -> PyResult<Obj<'py>> {
    let rows: Vec<Vec<crate::Out>> = h
        .matrix
        .iter()
        .map(|v| {
            v.iter()
                .map(|x| crate::Out(crate::ctx().domain_to_sympy(x, &h.codomain.ring)))
                .collect()
        })
        .collect();
    let matrix = py.import("sympy_bela.sympy")?.getattr("Matrix")?;
    if rows.is_empty() {
        matrix.call1((0, 0, PyList::empty(py)))
    } else {
        matrix.call1((rows,))?.getattr("T")
    }
}

#[pymethods]
impl PyHom {
    #[getter]
    fn domain<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        wrap_module(py, self.h.domain.clone())
    }

    #[getter]
    fn codomain<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        wrap_module(py, self.h.codomain.clone())
    }

    #[getter]
    fn ring<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        wrap_dom(py, self.h.domain.ring.clone())
    }

    #[getter]
    fn matrix<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let t = target(&self.h.codomain);
        let items = self
            .h
            .matrix
            .iter()
            .map(|v| elem_of(py, &t, v.clone()))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(pyo3::types::PyTuple::new(py, items)?.into_any())
    }

    fn _sympy_matrix<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        sympy_matrix(py, &self.h)
    }

    fn __call__<'py>(&self, py: Python<'py>, elem: &Obj<'py>) -> PyResult<Obj<'py>> {
        let i = input(elem, &self.h.domain.ring)?;
        let v = self.h.call(i.as_input()).map_err(perr)?;
        let c = wrap_module(py, self.h.codomain.clone())?;
        super::modules::wrap_elem(&c, &self.h.codomain, v)
    }

    fn __mul__<'py>(&self, py: Python<'py>, oth: &Obj<'py>) -> PyResult<Obj<'py>> {
        if let Ok(o) = oth.cast::<PyHom>() {
            let o = o.get();
            if self.h.domain.equals(&o.h.codomain).map_err(perr)? {
                return PyHom::wrap(py, o.h.compose(&self.h).map_err(perr)?);
            }
        }
        match convert_py(oth, &self.h.domain.ring) {
            Ok(c) => self.scaled(py, &c),
            Err(e) if is_coercion(py, &e) => Ok(py.NotImplemented().into_bound(py)),
            Err(e) => Err(e),
        }
    }

    fn __rmul__<'py>(slf: &Bound<'py, Self>, oth: &Obj<'py>) -> PyResult<Obj<'py>> {
        // Python reflects `*` only for operands of different types.
        let py = slf.py();
        if oth.get_type().is(slf.get_type()) {
            return Ok(py.NotImplemented().into_bound(py));
        }
        slf.get().__mul__(py, oth)
    }

    fn __truediv__<'py>(&self, py: Python<'py>, oth: &Obj<'py>) -> PyResult<Obj<'py>> {
        let ring = &self.h.domain.ring;
        match convert_py(oth, ring) {
            Ok(c) => {
                let inv = ring.revert(&c).map_err(perr)?;
                self.scaled(py, &inv)
            }
            Err(e) if is_coercion(py, &e) => Ok(py.NotImplemented().into_bound(py)),
            Err(e) => Err(e),
        }
    }

    fn __add__<'py>(&self, py: Python<'py>, oth: &Obj<'py>) -> PyResult<Obj<'py>> {
        let Ok(o) = oth.cast::<PyHom>() else {
            return Ok(py.NotImplemented().into_bound(py));
        };
        match self.h.add(&o.get().h) {
            Ok(h) => PyHom::wrap(py, h),
            Err(PolyError::Type(_)) => Ok(py.NotImplemented().into_bound(py)),
            Err(e) => Err(perr(e)),
        }
    }

    fn __sub__<'py>(&self, py: Python<'py>, oth: &Obj<'py>) -> PyResult<Obj<'py>> {
        let Ok(o) = oth.cast::<PyHom>() else {
            return Ok(py.NotImplemented().into_bound(py));
        };
        match self.h.sub(&o.get().h) {
            Ok(h) => PyHom::wrap(py, h),
            Err(PolyError::Type(_)) => Ok(py.NotImplemented().into_bound(py)),
            Err(e) => Err(perr(e)),
        }
    }

    fn __eq__(&self, oth: &Obj<'_>) -> PyResult<bool> {
        let Ok(o) = oth.cast::<PyHom>() else {
            return Ok(false);
        };
        match self.h.equals(&o.get().h) {
            Ok(b) => Ok(b),
            Err(PolyError::Type(_)) => Ok(false),
            Err(e) => Err(perr(e)),
        }
    }

    fn __ne__(&self, oth: &Obj<'_>) -> PyResult<bool> {
        Ok(!self.__eq__(oth)?)
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        bela_native::ops::polys::agca_homs::repr(&self.h).map_err(|e| crate::native::error(py, e))
    }
}

pub fn register(m: &Bound<'_, pyo3::types::PyModule>) -> PyResult<()> {
    m.add_class::<PyHom>()?;
    m.add_class::<PyMatrixHom>()?;
    m.add_class::<PyFreeModuleHom>()?;
    m.add_class::<PySubModuleHom>()?;
    Ok(())
}
