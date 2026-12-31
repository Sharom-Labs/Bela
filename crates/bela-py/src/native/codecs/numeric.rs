//! Buffer adapter for `compile_numeric`. The shared operation owns compilation.
use super::PyCodec;
use bela_eval::{Complex64, Program, Scalar};
use bela_native::ops::numeric_evaluator::NUMERIC;
use pyo3::{buffer::PyUntypedBuffer, exceptions::PyValueError, prelude::*};
use std::sync::Arc;

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: NUMERIC.descriptor(),
    encode: |host, _, value| {
        Ok(Py::new(
            host.python(),
            NumericProgram(NUMERIC.into_arc(value).expect("numeric codec token")),
        )?
        .into_any())
    },
};

#[pyclass(frozen, module = "sympy_bela._engine_tools")]
struct NumericProgram(Arc<Program>);

/// Run a program that uses the numerical evaluator, with the errors of that
/// which matter: a panic or Ctrl-C. The others belong to values it doesn't have.
pub(super) fn with_evaluator(run: impl FnOnce() -> bela_core::Result<()>) -> PyResult<()> {
    crate::panics::dispatch(|| {
        let result = run();
        let _ = bela_core::take_pending_error();
        result.map_err(crate::err)
    })
}

fn invalid(message: &'static str) -> PyErr {
    PyValueError::new_err(message)
}

#[pymethods]
impl NumericProgram {
    #[getter]
    fn requires_complex(&self) -> bool {
        self.0.requires_complex()
    }
    fn emit_c(&self) -> PyResult<String> {
        self.0.emit_c().map_err(crate::err)
    }
    fn emit_rust(&self) -> PyResult<String> {
        self.0.emit_rust().map_err(crate::err)
    }

    fn dependencies(&self) -> Vec<Vec<usize>> {
        self.0.dependencies()
    }
    fn real_outputs(&self, real: Vec<bool>) -> PyResult<Vec<bool>> {
        if real.len() != self.0.input_count() {
            return Err(invalid("wrong number of evaluator inputs"));
        }
        Ok(self.0.real_outputs(&real))
    }
    fn scalar_function(
        &self,
        inputs: Vec<Bound<'_, PyAny>>,
        outputs: &Bound<'_, PyAny>,
    ) -> PyResult<super::numeric_scalars::ScalarFunction> {
        super::numeric_scalars::ScalarFunction::new(self.0.clone(), &inputs, outputs)
    }

    /// Private transport. The calling wrapper owns the output arrays, and the
    /// caller must not mutate the input storage from another thread.
    fn _batch(
        &self,
        py: Python<'_>,
        points: usize,
        inputs: Vec<Py<PyAny>>,
        outputs: Vec<Py<PyAny>>,
        complex: bool,
    ) -> PyResult<()> {
        if inputs.len() != self.0.input_count() || outputs.len() != self.0.output_registers().len()
        {
            return Err(invalid("wrong number of evaluator columns"));
        }
        let buffers = |items: Vec<Py<PyAny>>| {
            items
                .iter()
                .map(|v| PyUntypedBuffer::get(v.bind(py)))
                .collect::<PyResult<Vec<_>>>()
        };
        let (inputs, outputs) = (buffers(inputs)?, buffers(outputs)?);
        if complex {
            self.run::<Complex64>(py, points, &inputs, &outputs, b"Zd")
        } else {
            self.run::<f64>(py, points, &inputs, &outputs, b"d")
        }
    }
}

impl NumericProgram {
    fn run<T: Scalar + Send + Sync>(
        &self,
        py: Python<'_>,
        points: usize,
        inputs: &[PyUntypedBuffer],
        outputs: &[PyUntypedBuffer],
        format: &[u8],
    ) -> PyResult<()> {
        let check = |b: &PyUntypedBuffer, output: bool| {
            let actual = b.format().to_bytes();
            let real = actual == b"d";
            let promoted = T::COMPLEX && !output && real;
            if b.dimensions() != 1
                || !b.is_c_contiguous()
                || (!promoted && actual != format)
                || (output && b.readonly())
            {
                return Err(invalid(
                    "expected contiguous native float64 or complex128 columns",
                ));
            }
            let n = b.shape()[0];
            let addr = b.buf_ptr().addr();
            let bytes = b.len_bytes();
            let (size, align) = if promoted {
                (size_of::<f64>(), align_of::<f64>())
            } else {
                (size_of::<T>(), align_of::<T>())
            };
            if n.checked_mul(size) != Some(bytes)
                || bytes > isize::MAX as usize
                || (n != points && (output || n != 1))
                || (bytes != 0 && (addr == 0 || addr % align != 0))
            {
                return Err(invalid("invalid numeric buffer shape or alignment"));
            }
            Ok(promoted)
        };
        let promoted = inputs
            .iter()
            .map(|b| check(b, false))
            .collect::<PyResult<Vec<_>>>()?;
        for b in outputs {
            check(b, true)?;
        }
        if points == 0 || outputs.is_empty() {
            return Ok(());
        }
        let width = self.0.transport_tile_width::<T>().min(points);
        let mut values = vec![vec![T::default(); width]; outputs.len()];
        let mut scratch = Default::default();
        for start in (0..points).step_by(width) {
            let n = (points - start).min(width);
            self.0
                .load_tile(n, &mut scratch, |j, dest| {
                    let b = &inputs[j];
                    let scalar = b.shape()[0] == 1;
                    if !scalar && !promoted[j] {
                        // SAFETY: the pinned, validated buffer has these
                        // elements. They are copied while Python is attached,
                        // and never through a Rust reference to memory that
                        // another Python thread can edit.
                        unsafe {
                            let from = b.buf_ptr().cast::<T>().add(start);
                            std::ptr::copy_nonoverlapping(from, dest.as_mut_ptr(), dest.len());
                        }
                        return;
                    }
                    for (i, value) in dest.iter_mut().enumerate() {
                        let k = if scalar { 0 } else { start + i };
                        // SAFETY: the pinned, validated buffer has this element.
                        // Read while Python is attached, and never form a Rust
                        // reference to memory that another Python thread can edit.
                        *value = unsafe {
                            if promoted[j] {
                                T::literal(Complex64::new(
                                    b.buf_ptr().cast::<f64>().add(k).read(),
                                    0.0,
                                ))
                            } else {
                                b.buf_ptr().cast::<T>().add(k).read()
                            }
                        };
                    }
                })
                .map_err(crate::err)?;
            let mut cols: Vec<_> = values.iter_mut().map(|v| &mut v[..n]).collect();
            if self.0.has_numeric() {
                // The numerical evaluator may use what belongs to this thread.
                with_evaluator(|| self.0.evaluate_loaded_tile(&mut scratch, &mut cols))?;
                // Other threads of Python may go on in between.
                py.detach(|| {});
                py.check_signals()?;
            } else {
                py.detach(|| self.0.evaluate_loaded_tile(&mut scratch, &mut cols))
                    .map_err(crate::err)?;
            }
            for (b, col) in outputs.iter().zip(&values) {
                // SAFETY: writable export and checked bounds. Source is a
                // private Rust allocation, disjoint from every Python buffer.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        col.as_ptr(),
                        b.buf_ptr().cast::<T>().add(start),
                        n,
                    );
                }
            }
        }
        Ok(())
    }
}
