//! `MonomialOps(ngens)` of `sympy.polys.monomials`: the monomial
//! arithmetic functions for a fixed number of generators. SymPy generates
//! and `exec`s their source; here each is a native callable doing what
//! that source does, on Python objects, with the same unpacking errors.

use pyo3::exceptions::{PySyntaxError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyTuple};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Mul,
    Pow,
    MulPow,
    LDiv,
    Div,
    Lcm,
    Gcd,
}

impl Op {
    const ALL: [Op; 7] = [
        Op::Mul,
        Op::Pow,
        Op::MulPow,
        Op::LDiv,
        Op::Div,
        Op::Lcm,
        Op::Gcd,
    ];

    fn name(self) -> &'static str {
        match self {
            Op::Mul => "monomial_mul",
            Op::Pow => "monomial_pow",
            Op::MulPow => "monomial_mulpow",
            Op::LDiv => "monomial_ldiv",
            Op::Div => "monomial_div",
            Op::Lcm => "monomial_lcm",
            Op::Gcd => "monomial_gcd",
        }
    }

    fn arity(self) -> usize {
        match self {
            Op::MulPow => 3,
            _ => 2,
        }
    }
}

/// `MonomialOps(ngens)`: one instance per `ngens` (SymPy's `@cacheit`),
/// each function built once.
#[pyclass(
    frozen,
    name = "MonomialOps",
    module = "sympy_bela._sympy_bela.polys.monomials"
)]
pub(crate) struct MonomialOps {
    #[pyo3(get)]
    ngens: Py<PyAny>,
    n: usize,
    built: [PyOnceLock<Py<MonomialOp>>; 7],
}

fn cache(py: Python<'_>) -> &Bound<'_, PyDict> {
    static CACHE: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    CACHE.get_or_init(py, || PyDict::new(py).unbind()).bind(py)
}

#[pymethods]
impl MonomialOps {
    #[new]
    fn new(py: Python<'_>, ngens: Bound<'_, PyAny>) -> PyResult<Py<Self>> {
        if let Some(found) = cache(py).get_item(&ngens)? {
            return Ok(found.cast_into::<Self>()?.unbind());
        }
        let ops = Py::new(
            py,
            MonomialOps {
                n: ngens.extract()?,
                ngens: ngens.clone().unbind(),
                built: std::array::from_fn(|_| PyOnceLock::new()),
            },
        )?;
        cache(py).set_item(ngens, &ops)?;
        Ok(ops)
    }

    fn __getnewargs__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, [self.ngens.bind(py)])
    }

    fn mul(&self, py: Python<'_>) -> PyResult<Py<MonomialOp>> {
        self.build(py, Op::Mul)
    }

    fn pow(&self, py: Python<'_>) -> PyResult<Py<MonomialOp>> {
        self.build(py, Op::Pow)
    }

    fn mulpow(&self, py: Python<'_>) -> PyResult<Py<MonomialOp>> {
        self.build(py, Op::MulPow)
    }

    fn ldiv(&self, py: Python<'_>) -> PyResult<Py<MonomialOp>> {
        self.build(py, Op::LDiv)
    }

    fn div(&self, py: Python<'_>) -> PyResult<Py<MonomialOp>> {
        self.build(py, Op::Div)
    }

    fn lcm(&self, py: Python<'_>) -> PyResult<Py<MonomialOp>> {
        self.build(py, Op::Lcm)
    }

    fn gcd(&self, py: Python<'_>) -> PyResult<Py<MonomialOp>> {
        self.build(py, Op::Gcd)
    }
}

impl MonomialOps {
    fn build(&self, py: Python<'_>, op: Op) -> PyResult<Py<MonomialOp>> {
        if self.n == 0 {
            // The generated `(,) = A` doesn't compile.
            return Err(PySyntaxError::new_err("invalid syntax"));
        }
        let i = Op::ALL.iter().position(|o| *o == op).unwrap_or(0);
        self.built[i]
            .get_or_try_init(py, || Py::new(py, MonomialOp { op, n: self.n }))
            .map(|f| f.clone_ref(py))
    }
}

/// One of the functions `MonomialOps` builds.
#[pyclass(
    frozen,
    name = "function",
    module = "sympy_bela._sympy_bela.polys.monomials"
)]
pub(crate) struct MonomialOp {
    op: Op,
    n: usize,
}

/// `(a0, ..., a{n-1},) = A`.
fn unpack<'py>(a: &Bound<'py, PyAny>, n: usize) -> PyResult<Vec<Bound<'py, PyAny>>> {
    let mut out = Vec::with_capacity(n);
    for x in a.try_iter()? {
        if out.len() == n {
            return Err(PyValueError::new_err(format!(
                "too many values to unpack (expected {n})"
            )));
        }
        out.push(x?);
    }
    if out.len() < n {
        return Err(PyValueError::new_err(format!(
            "not enough values to unpack (expected {n}, got {})",
            out.len()
        )));
    }
    Ok(out)
}

#[pymethods]
impl MonomialOp {
    #[getter]
    fn __name__(&self) -> &'static str {
        self.op.name()
    }

    #[getter]
    fn __qualname__(&self) -> &'static str {
        self.op.name()
    }

    fn __repr__(&self) -> String {
        format!("<function {}>", self.op.name())
    }

    #[pyo3(signature = (*args))]
    fn __call__<'py>(&self, args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyAny>> {
        let py = args.py();
        let want = self.op.arity();
        if args.len() != want {
            let names = match self.op {
                Op::Pow => "'A' and 'k'",
                Op::MulPow => "'A', 'B', and 'k'",
                _ => "'A' and 'B'",
            };
            return Err(pyo3::exceptions::PyTypeError::new_err(format!(
                "{}() missing {} required positional argument{}: {names}",
                self.op.name(),
                want - args.len().min(want),
                if want - args.len().min(want) == 1 {
                    ""
                } else {
                    "s"
                }
            )));
        }
        let a = unpack(&args.get_item(0)?, self.n)?;
        let out: Vec<Bound<'py, PyAny>> = match self.op {
            Op::Pow => {
                let k = args.get_item(1)?;
                a.iter().map(|x| x.mul(&k)).collect::<PyResult<_>>()?
            }
            _ => {
                let b = unpack(&args.get_item(1)?, self.n)?;
                let mut out = Vec::with_capacity(self.n);
                for (x, y) in a.iter().zip(&b) {
                    out.push(match self.op {
                        Op::Mul => x.add(y)?,
                        Op::MulPow => x.add(y.mul(args.get_item(2)?)?)?,
                        Op::LDiv => x.sub(y)?,
                        Op::Div => {
                            let r = x.sub(y)?;
                            if r.lt(0)? {
                                return Ok(py.None().into_bound(py));
                            }
                            r
                        }
                        Op::Lcm => {
                            if x.ge(y)? {
                                x.clone()
                            } else {
                                y.clone()
                            }
                        }
                        _ => {
                            if x.le(y)? {
                                x.clone()
                            } else {
                                y.clone()
                            }
                        }
                    });
                }
                out
            }
        };
        Ok(PyTuple::new(py, out)?.into_any())
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<MonomialOps>()?;
    Ok(())
}
