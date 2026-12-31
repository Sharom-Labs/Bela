//! Calls of a numeric program with plain numbers, without NumPy arrays.
use bela_eval::{Complex64, Program, Scalar, Scratch};
use pyo3::buffer::PyUntypedBuffer;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyComplex, PyFloat, PyInt, PyList, PyString, PyTuple};
use std::cell::RefCell;
use std::sync::Arc;

/// What an argument or a result looks like.
enum Shape {
    Number,
    List(Vec<Shape>),
    Tuple(Vec<Shape>),
    Matrix(usize, usize),
}

impl Shape {
    /// `None` for a number, a list or tuple of shapes, and a string
    /// `"rows,columns"` for a matrix.
    fn new(shape: &Bound<'_, PyAny>) -> PyResult<Self> {
        let all = |items: &Bound<'_, PyAny>| {
            let items = items.try_iter()?;
            items.map(|s| Self::new(&s?)).collect::<PyResult<Vec<_>>>()
        };
        if shape.is_none() {
            return Ok(Self::Number);
        }
        if shape.is_instance_of::<PyList>() {
            return all(shape).map(Self::List);
        }
        if shape.is_instance_of::<PyString>() {
            let text: String = shape.extract()?;
            let sizes = text.split_once(',');
            let sizes = sizes.and_then(|(r, c)| Some((r.parse().ok()?, c.parse().ok()?)));
            let (rows, columns) = sizes.ok_or_else(|| PyValueError::new_err("invalid shape"))?;
            return Ok(Self::Matrix(rows, columns));
        }
        all(shape).map(Self::Tuple)
    }

    fn count(&self) -> usize {
        match self {
            Self::Number => 1,
            Self::List(items) | Self::Tuple(items) => items.iter().map(Self::count).sum(),
            Self::Matrix(rows, columns) => rows * columns,
        }
    }
}

struct Input {
    value: Complex64,
    complex: bool,
}

/// The number `value`, unless `f64` can't hold it or it isn't a plain one.
fn number(value: &Bound<'_, PyAny>) -> Option<Input> {
    let real = |x: f64| Input {
        value: x.into(),
        complex: false,
    };
    if let Ok(x) = value.cast::<PyFloat>() {
        return Some(real(x.value()));
    }
    if value.is_instance_of::<PyInt>() {
        const EXACT: u64 = 1 << 53;
        let n: i64 = value.extract().ok()?;
        return (n.unsigned_abs() <= EXACT).then_some(real(n as f64));
    }
    let z = value.cast::<PyComplex>().ok()?;
    Some(Input {
        value: Complex64::new(z.real(), z.imag()),
        complex: true,
    })
}

fn read(shape: &Shape, value: &Bound<'_, PyAny>, out: &mut Vec<Input>) -> PyResult<bool> {
    let items = match shape {
        Shape::List(items) | Shape::Tuple(items) => items,
        _ => {
            let number = number(value);
            let plain = number.is_some();
            out.extend(number);
            return Ok(plain);
        }
    };
    let values = value.try_iter()?.collect::<PyResult<Vec<_>>>()?;
    if values.len() != items.len() {
        return Err(PyValueError::new_err(format!(
            "expected {} values in an argument, got {}",
            items.len(),
            values.len()
        )));
    }
    for (shape, value) in items.iter().zip(&values) {
        if !read(shape, value, out)? {
            return Ok(false);
        }
    }
    Ok(true)
}

trait Number: Scalar {
    const DTYPE: &str;
    fn object(self, py: Python<'_>, real: bool) -> Bound<'_, PyAny>;
    fn scratch(run: impl FnOnce(&mut Scratch<Self>) -> PyResult<()>) -> PyResult<()>;
}

macro_rules! number {
    ($t:ty, $dtype:literal, $object:expr) => {
        impl Number for $t {
            const DTYPE: &str = $dtype;
            fn object(self, py: Python<'_>, real: bool) -> Bound<'_, PyAny> {
                $object(self, py, real)
            }
            fn scratch(run: impl FnOnce(&mut Scratch<Self>) -> PyResult<()>) -> PyResult<()> {
                thread_local! {
                    static SCRATCH: RefCell<Scratch<$t>> = RefCell::default();
                }
                SCRATCH.with(|scratch| match scratch.try_borrow_mut() {
                    Ok(mut scratch) => run(&mut scratch),
                    Err(_) => run(&mut Scratch::default()),
                })
            }
        }
    };
}
number!(f64, "float64", |x, py, _| PyFloat::new(py, x).into_any());
number!(Complex64, "complex128", |z: Complex64, py, real| if real {
    PyFloat::new(py, z.re).into_any()
} else {
    PyComplex::from_doubles(py, z.re, z.im).into_any()
});

/// A program with the forms of its arguments and its result.
#[pyclass(frozen, module = "sympy_bela._engine_tools")]
pub(super) struct ScalarFunction {
    program: Arc<Program>,
    inputs: Vec<Shape>,
    output: Shape,
}

impl ScalarFunction {
    pub(super) fn new(
        program: Arc<Program>,
        inputs: &[Bound<'_, PyAny>],
        output: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let inputs = inputs
            .iter()
            .map(Shape::new)
            .collect::<PyResult<Vec<_>>>()?;
        let output = Shape::new(output)?;
        if inputs.iter().map(Shape::count).sum::<usize>() != program.input_count()
            || output.count() != program.output_registers().len()
        {
            return Err(PyValueError::new_err("shapes don't fit the program"));
        }
        Ok(Self {
            program,
            inputs,
            output,
        })
    }

    fn run<'py, T: Number>(
        &self,
        py: Python<'py>,
        inputs: &[T],
        real: &[bool],
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut values = vec![T::default(); self.output.count()];
        T::scratch(|scratch| {
            let mut run = || self.program.evaluate_into(inputs, &mut values, scratch);
            if self.program.has_numeric() {
                super::numeric::with_evaluator(run)
            } else {
                run().map_err(crate::err)
            }
        })?;
        build(py, &self.output, &mut &values[..], &mut &real[..])
    }
}

fn build<'py, T: Number>(
    py: Python<'py>,
    shape: &Shape,
    values: &mut &[T],
    real: &mut &[bool],
) -> PyResult<Bound<'py, PyAny>> {
    // `real` is empty where all numbers are.
    let mut all = |items: &[Shape]| {
        let items = items.iter().map(|s| build(py, s, values, real));
        items.collect::<PyResult<Vec<_>>>()
    };
    match shape {
        Shape::List(items) => Ok(PyList::new(py, all(items)?)?.into_any()),
        Shape::Tuple(items) => Ok(PyTuple::new(py, all(items)?)?.into_any()),
        Shape::Number => {
            let real = real.split_off_first().copied().unwrap_or(true);
            let value = values.split_off_first().expect("one value for each number");
            Ok(value.object(py, real))
        }
        Shape::Matrix(rows, columns) => {
            let count = rows * columns;
            let values = values.split_off(..count).expect("one value for each entry");
            let real = real.split_off(..count).unwrap_or_default();
            matrix(py, (*rows, *columns), values, real.iter().all(|&r| r))
        }
    }
}

/// A NumPy array, or a matrix of Bela where there is no NumPy.
fn matrix<'py, T: Number>(
    py: Python<'py>,
    size: (usize, usize),
    values: &[T],
    real: bool,
) -> PyResult<Bound<'py, PyAny>> {
    static EMPTY: PyOnceLock<Option<Py<PyAny>>> = PyOnceLock::new();
    let empty = EMPTY.get_or_init(py, || {
        let numpy = py.import("numpy").ok()?;
        Some(numpy.getattr("empty").ok()?.unbind())
    });
    let Some(empty) = empty else {
        let numbers = values.iter().map(|v| v.object(py, real));
        let numbers = PyList::new(py, numbers.collect::<Vec<_>>())?;
        let class = py.import("sympy_bela.matrices")?.getattr("Matrix")?;
        return class.call1((size.0, size.1, numbers));
    };
    if real && T::COMPLEX {
        let values: Vec<f64> = values.iter().map(|v| v.to_complex().re).collect();
        return matrix(py, size, &values, true);
    }
    let array = empty.bind(py).call1((size, T::DTYPE))?;
    if !values.is_empty() {
        let buffer = PyUntypedBuffer::get(&array)?;
        if buffer.readonly()
            || !buffer.is_c_contiguous()
            || buffer.len_bytes() != size_of_val(values)
        {
            return Err(PyValueError::new_err("unexpected NumPy array"));
        }
        // SAFETY: a writable, contiguous buffer of just this size, which
        // nothing else knows yet. The bytes of any `T` are a valid entry.
        unsafe {
            std::ptr::copy_nonoverlapping(
                values.as_ptr().cast::<u8>(),
                buffer.buf_ptr().cast::<u8>(),
                size_of_val(values),
            );
        }
    }
    Ok(array)
}

#[pymethods]
impl ScalarFunction {
    /// The result for plain numbers, and `None` for other arguments.
    #[pyo3(signature = (*values))]
    fn __call__<'py>(
        &self,
        py: Python<'py>,
        values: &Bound<'py, PyTuple>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let mut inputs = Vec::with_capacity(self.program.input_count());
        for (shape, value) in self.inputs.iter().zip(values.iter_borrowed()) {
            if !read(shape, &value, &mut inputs)? {
                return Ok(None);
            }
        }
        if self.program.requires_complex() || inputs.iter().any(|x| x.complex) {
            let real: Vec<bool> = inputs.iter().map(|x| !x.complex).collect();
            let real = self.program.real_outputs(&real);
            let inputs: Vec<Complex64> = inputs.iter().map(|x| x.value).collect();
            self.run(py, &inputs, &real).map(Some)
        } else {
            let inputs: Vec<f64> = inputs.iter().map(|x| x.value.re).collect();
            self.run(py, &inputs, &[]).map(Some)
        }
    }
}
