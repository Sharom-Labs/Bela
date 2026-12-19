//! Runtime exception construction only; secondquant policy is shared native.
use crate::{Out, err};
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_core::Error;
use bela_physics::secondquant::{SqErrorArg, sq_exception};

/// A secondquant error as its Python exception class.
pub(crate) fn sq_err(e: Error) -> PyErr {
    let Some(x) = sq_exception(&e) else {
        return err(e);
    };
    crate::host_attach(|py| {
        let made = (|| -> PyResult<PyErr> {
            let module = PyModule::import(py, "sympy_bela.physics.secondquant")?;
            let cls = module.getattr(format!("{:?}", x.kind))?;
            let args = x
                .args
                .iter()
                .map(|a| match a {
                    SqErrorArg::Expr(e) => Out(e.clone()).into_pyobject(py),
                    SqErrorArg::Bool(b) => {
                        Ok(pyo3::types::PyBool::new(py, *b).to_owned().into_any())
                    }
                })
                .collect::<PyResult<Vec<_>>>()?;
            let exc = cls.call1(PyTuple::new(py, args)?)?;
            Ok(PyErr::from_value(exc))
        })();
        made.unwrap_or_else(|e| e)
    })
}
