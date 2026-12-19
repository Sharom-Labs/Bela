//! Vector primitive codecs and Python callable/matrix views. Mathematical
//! projections live in bela-vector; method policy is in shared native kernels.
mod methods;
mod nodes;
mod systems;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_native::MatrixClass;
use bela_native::ops::slim_vc1_vector::{self as kernel, Output};

type PyR<'py> = PyResult<Bound<'py, PyAny>>;

fn view<'py>(py: Python<'py>, output: Output) -> PyR<'py> {
    match output {
        Output::Directional(direction) => methods::directional(py, direction),
        Output::Inverse(system) => systems::inverse_function(py, system),
        Output::Value(value) if bela_native::matrix_owner::get(&value).is_some() => {
            let matrix = bela_native::matrix_owner::get(&value).expect("matrix vector view");
            let class = if matches!(matrix.1, MatrixClass::MutableDense) {
                "MutableDenseMatrix"
            } else {
                "ImmutableDenseMatrix"
            };
            let flat = (
                matrix.0.rows,
                matrix.0.cols,
                matrix
                    .0
                    .data
                    .iter()
                    .cloned()
                    .map(crate::Out)
                    .collect::<Vec<_>>(),
            );
            py.import("sympy_bela.matrices")?
                .getattr(class)?
                .call_method1("_fromrs", (flat,))
        }
        Output::Value(value) => crate::native::value_to_py(py, value, None),
    }
}

#[pyfunction]
#[pyo3(signature = (name, obj, *args))]
fn _vec<'py>(
    py: Python<'py>,
    name: &str,
    obj: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
) -> PyR<'py> {
    let raw = crate::native::convert::retained_value;
    let args: Vec<_> = args.iter().map(|value| raw(&value)).collect();
    let output = crate::native::with_ctx(py, |c| {
        kernel::invoke_with(c, name, &raw(obj), &args, &crate::geometry::Codec(py))
    })?;
    view(py, output)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_vec, m)?)?;
    nodes::register(m)
}
