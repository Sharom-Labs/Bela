//! program adapter support.

use crate::*;

/// A straight-line program computing `outputs` from `inputs`, with shared
/// subexpressions computed once. Emit it as C++ or Python source.
#[pyclass(frozen, name = "Program", module = "sympy_bela.engine")]
pub(crate) struct PyProgram {
    inner: bela_codegen::Program,
}

#[pymethods]
impl PyProgram {
    /// `nary_cse` extracts argument subsets shared by several sums or
    /// products; without it only whole shared subexpressions are reused.
    #[new]
    #[pyo3(signature = (inputs, outputs, *, nary_cse = true))]
    fn new(
        py: Python<'_>,
        inputs: &Bound<'_, PyAny>,
        outputs: &Bound<'_, PyAny>,
        nary_cse: bool,
    ) -> PyResult<PyProgram> {
        let (inputs, outputs) = (exprs(inputs)?, exprs(outputs)?);
        let opts = bela_codegen::ProgramOptions { nary_cse };
        let inner = py
            .detach(|| bela_codegen::Program::with_options(&inputs, &outputs, opts))
            .map_err(err)?;
        Ok(PyProgram { inner })
    }

    /// Number of temporaries (shared subexpressions).
    #[getter]
    fn num_temps(&self) -> usize {
        self.inner.temps.len()
    }

    /// Floating-point operation counts, by kind, plus "total".
    fn flops<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let f = self.inner.flops();
        let d = PyDict::new(py);
        for (k, v) in [
            ("add", f.add),
            ("sub", f.sub),
            ("mul", f.mul),
            ("div", f.div),
            ("neg", f.neg),
            ("sqrt", f.sqrt),
            ("pow", f.pow),
            ("call", f.call),
            ("total", f.total()),
        ] {
            d.set_item(k, v)?;
        }
        Ok(d)
    }

    /// C++ source for `void name(const T* in, T* out)`. With `scalar=None`
    /// the function is a template over `T`.
    #[pyo3(signature = (name = "evaluate", scalar = None))]
    fn to_cpp(&self, name: &str, scalar: Option<String>) -> String {
        bela_codegen::to_cpp(
            &self.inner,
            &bela_codegen::CppOptions {
                function_name: name.into(),
                scalar,
            },
        )
    }

    /// Python source for `name(inputs) -> list`, using `math` or `numpy`.
    #[pyo3(signature = (name = "evaluate", module = "math"))]
    fn to_python(&self, name: &str, module: &str) -> PyResult<String> {
        let module = match module {
            "math" => bela_codegen::PyModule::Math,
            "numpy" => bela_codegen::PyModule::Numpy,
            _ => {
                return Err(PyValueError::new_err(format!(
                    "module must be 'math' or 'numpy', not {module:?}"
                )));
            }
        };
        Ok(bela_codegen::to_python(
            &self.inner,
            &bela_codegen::PythonOptions {
                function_name: name.into(),
                module,
            },
        ))
    }

    /// Run the program on a sequence of input values.
    fn evaluate(&self, values: Vec<f64>) -> PyResult<Vec<f64>> {
        if values.len() != self.inner.inputs.len() {
            return Err(PyValueError::new_err(format!(
                "expected {} inputs, got {}",
                self.inner.inputs.len(),
                values.len()
            )));
        }
        Ok(self.inner.evaluate(&values))
    }
}
