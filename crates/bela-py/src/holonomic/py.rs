//! The Python classes of `sympy.holonomic`.

use std::sync::Arc;

use crate::native::convert::retained_value as raw;
use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};
use bela_core::Expr;
use bela_native::ops::holonomic_policy as policy;

use super::convert;
use super::errors::herr;
use super::sequence::{HSeq, HfSeries, HyperOut, SeqSol, SeriesOut};
use super::util::coerce;
use super::util::{self as u, py_expr, py_list, sstr, sympify};
use crate::polys::domains::{dom_of, wrap_dom};
use bela_holonomic::function::{Hf, Ics, Val};
use bela_holonomic::operator::{Alg, Op};
use bela_holonomic::poly::{Base, Dup};

type Obj<'py> = Bound<'py, PyAny>;

/// The generator symbol of `DifferentialOperators(base, generator)`.
fn gen_symbol(py: Python<'_>, generator: &Obj<'_>, shift: bool) -> PyResult<Expr> {
    crate::native::with_ctx(py, |c| {
        policy::generator(c, &raw(generator), shift, &|value| {
            let codec = || -> PyResult<String> {
                let object = crate::native::value_to_py(py, value.clone(), None)?;
                Ok(object.cast::<PyString>()?.to_string())
            };
            codec().map_err(|error| crate::foreign_errors::foreign(error).into())
        })
    })
}

fn algebra(py: Python<'_>, base: &Obj<'_>, generator: &Obj<'_>, shift: bool) -> PyResult<Arc<Alg>> {
    let base = Base::new(dom_of(base)?).map_err(herr)?;
    let gen_symbol = gen_symbol(py, generator, shift)?;
    Ok(Arc::new(Alg {
        base,
        gen_symbol,
        shift,
    }))
}

/// The coefficients of `list_of_poly`.
fn coeff_list(alg: &Alg, l: &Obj<'_>) -> PyResult<Vec<Dup>> {
    l.try_iter()?.map(|o| coerce(&alg.base, &o?)).collect()
}

fn ring_elems<'py>(py: Python<'py>, op: &Op) -> PyResult<Bound<'py, PyList>> {
    let b = op.base();
    let items: Vec<Obj<'py>> = op
        .coeffs
        .iter()
        .map(|c| crate::polys::domains::convert::to_py(py, &b.elem(c), &b.ring))
        .collect::<PyResult<_>>()?;
    PyList::new(py, items)
}

macro_rules! op_algebra {
    ($alg:ident, $op:ident, $name:literal, $opname:literal, $module:literal, $shift:expr, $genattr:ident, { $($extra:tt)* }) => {
        #[pyclass(frozen, name = $name, module = $module)]
        pub struct $alg {
            pub(crate) alg: Arc<Alg>,
        }

        #[pymethods]
        impl $alg {
            #[new]
            fn py_new(py: Python<'_>, base: &Obj<'_>, generator: &Obj<'_>) -> PyResult<Self> {
                Ok($alg {
                    alg: algebra(py, base, generator, $shift)?,
                })
            }

            #[getter]
            fn base<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
                wrap_dom(py, self.alg.base.ring.clone())
            }

            #[getter]
            fn $genattr(&self) -> $op {
                $op {
                    op: Op::generator(&self.alg),
                }
            }

            #[getter]
            fn gen_symbol<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
                py_expr(py, &self.alg.gen_symbol)
            }

            fn __str__(&self) -> String {
                self.alg.name()
            }

            fn __repr__(&self) -> String {
                self.alg.name()
            }

            fn __eq__(&self, other: &Obj<'_>) -> PyResult<bool> {
                match other.cast::<$alg>() {
                    Ok(o) => Ok(*self.alg == *o.get().alg),
                    Err(_) => Err(pyo3::exceptions::PyAttributeError::new_err(format!(
                        "'{}' object has no attribute 'base'",
                        other.get_type().name()?
                    ))),
                }
            }
        }

        #[pyclass(frozen, name = $opname, module = $module)]
        #[derive(Clone)]
        pub struct $op {
            pub(crate) op: Op,
        }

        impl $op {
            fn wrap(&self, op: Op) -> $op {
                $op { op }
            }

            /// The coefficients of an operand: an operator's, or a base
            /// ring element.
            fn operand(&self, other: &Obj<'_>) -> PyResult<Result<Op, Dup>> {
                if let Ok(o) = other.cast::<$op>() {
                    return Ok(Ok(o.get().op.clone()));
                }
                Ok(Err(coerce(self.op.base(), other)?))
            }
        }

        #[pymethods]
        impl $op {
            #[new]
            fn py_new(list_of_poly: &Obj<'_>, parent: &Bound<'_, $alg>) -> PyResult<Self> {
                let alg = parent.get().alg.clone();
                let coeffs = coeff_list(&alg, list_of_poly)?;
                Ok($op {
                    op: Op::new(coeffs, &alg),
                })
            }

            #[getter]
            fn parent(&self) -> $alg {
                $alg {
                    alg: self.op.alg.clone(),
                }
            }

            #[getter]
            fn listofpoly<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
                ring_elems(py, &self.op)
            }

            #[getter]
            fn order(&self) -> usize {
                self.op.order()
            }

            #[classattr]
            fn _op_priority() -> i64 {
                20
            }

            fn __mul__(&self, other: &Obj<'_>) -> PyResult<$op> {
                Ok(match self.operand(other)? {
                    Ok(o) => self.wrap(self.op.mul(&o.coeffs)),
                    Err(c) => self.wrap(self.op.mul(&[c])),
                })
            }

            fn __rmul__<'py>(&self, py: Python<'py>, other: &Obj<'py>) -> PyResult<Obj<'py>> {
                match self.operand(other)? {
                    Ok(_) => Ok(py.None().into_bound(py)),
                    Err(c) => self.wrap(self.op.rmul(&c)).into_bound_py_any(py),
                }
            }

            fn __add__(&self, other: &Obj<'_>) -> PyResult<$op> {
                Ok(match self.operand(other)? {
                    Ok(o) => self.wrap(self.op.add(&o)),
                    Err(c) => self.wrap(self.op.add_scalar(&c)),
                })
            }

            fn __radd__(&self, other: &Obj<'_>) -> PyResult<$op> {
                self.__add__(other)
            }

            fn __sub__(&self, other: &Obj<'_>) -> PyResult<$op> {
                if let Ok(o) = other.cast::<$op>() {
                    return Ok(self.wrap(self.op.add(&o.get().op.neg())));
                }
                let m = (-1i64).into_pyobject(other.py())?.mul(other)?;
                self.__add__(&m)
            }

            fn __rsub__(&self, other: &Obj<'_>) -> PyResult<$op> {
                let c = coerce(self.op.base(), other)?;
                Ok(self.wrap(self.op.neg().add_scalar(&c)))
            }

            fn __pow__(&self, n: u64, _modulo: Option<&Obj<'_>>) -> $op {
                self.wrap(self.op.pow(n))
            }

            fn __str__(&self) -> String {
                self.op.to_str()
            }

            fn __repr__(&self) -> String {
                self.op.to_str()
            }

            fn __eq__(&self, py: Python<'_>, other: &Obj<'_>) -> PyResult<bool> {
                if let Ok(o) = other.cast::<$op>() {
                    return Ok(self.op == o.get().op);
                }
                if self.op.coeffs.len() != 1 {
                    return Ok(false);
                }
                ring_elems(py, &self.op)?.get_item(0)?.eq(other)
            }

            fn __ne__(&self, py: Python<'_>, other: &Obj<'_>) -> PyResult<bool> {
                Ok(!self.__eq__(py, other)?)
            }

            $($extra)*
        }
    };
}

op_algebra!(
    DifferentialOperatorAlgebra,
    DifferentialOperator,
    "DifferentialOperatorAlgebra",
    "DifferentialOperator",
    "sympy_bela._sympy_bela.holonomic.holonomic",
    false,
    derivative_operator,
    {
        #[getter]
        fn x<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
            py_expr(py, &self.op.base().x)
        }

        fn __neg__(&self) -> DifferentialOperator {
            self.wrap(self.op.neg())
        }

        fn __truediv__(&self, other: &Obj<'_>) -> PyResult<DifferentialOperator> {
            let py = other.py();
            let inv = py_expr(py, &u::int(1))?.div(other)?;
            self.__mul__(&inv)
        }
    }
);

op_algebra!(
    RecurrenceOperatorAlgebra,
    RecurrenceOperator,
    "RecurrenceOperatorAlgebra",
    "RecurrenceOperator",
    "sympy_bela._sympy_bela.holonomic.recurrence",
    true,
    shift_operator,
    {}
);

// `DifferentialOperators(base, generator)`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__holonomic__holonomic__DifferentialOperators!()]
#[pyfunction]
fn DifferentialOperators(
    py: Python<'_>,
    base: &Obj<'_>,
    generator: &Obj<'_>,
) -> PyResult<(DifferentialOperatorAlgebra, DifferentialOperator)> {
    let alg = algebra(py, base, generator, false)?;
    let d = Op::generator(&alg);
    Ok((
        DifferentialOperatorAlgebra { alg },
        DifferentialOperator { op: d },
    ))
}

// `RecurrenceOperators(base, generator)`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__holonomic__recurrence__RecurrenceOperators!()]
#[pyfunction]
fn RecurrenceOperators(
    py: Python<'_>,
    base: &Obj<'_>,
    generator: &Obj<'_>,
) -> PyResult<(RecurrenceOperatorAlgebra, RecurrenceOperator)> {
    let alg = algebra(py, base, generator, true)?;
    let s = Op::generator(&alg);
    Ok((
        RecurrenceOperatorAlgebra { alg },
        RecurrenceOperator { op: s },
    ))
}

/// Initial conditions from Python.
fn ics_in(y0: &Obj<'_>) -> PyResult<Ics> {
    let value = crate::native::convert::retained_value(y0);
    crate::native::with_ctx(y0.py(), |c| {
        bela_native::ops::slim_ho1_series::initial_conditions(c, &value)
    })
}

/// Initial conditions as Python.
fn ics_out<'py>(py: Python<'py>, y0: &Ics) -> PyResult<Obj<'py>> {
    Ok(match y0 {
        Ics::None => py.None().into_bound(py),
        Ics::List(v) => py_list(py, v)?.into_any(),
        Ics::Dict(v) => {
            let d = PyDict::new(py);
            for (k, vals) in v {
                d.set_item(py_expr(py, k)?, py_list(py, vals)?)?;
            }
            d.into_any()
        }
        Ics::Other(e) => py_expr(py, e)?,
    })
}

/// A holonomic function.
#[pyclass(
    name = "HolonomicFunction",
    module = "sympy_bela._sympy_bela.holonomic.holonomic"
)]
#[derive(Clone)]
pub struct HolonomicFunction {
    pub(crate) f: Hf,
}

impl HolonomicFunction {
    pub(crate) fn wrap(f: Hf) -> HolonomicFunction {
        HolonomicFunction { f }
    }
}

fn val_out<'py>(py: Python<'py>, v: Val) -> PyResult<Obj<'py>> {
    match v {
        Val::F(f) => HolonomicFunction::wrap(f).into_bound_py_any(py),
        Val::E(e) => py_expr(py, &e),
    }
}

fn seq_out<'py>(py: Python<'py>, s: Vec<SeqSol>) -> PyResult<Bound<'py, PyList>> {
    let mut out = vec![];
    for r in s {
        let seq = HolonomicSequence { s: r.seq }.into_bound_py_any(py)?;
        let item = match (r.p, r.n0) {
            (None, None) => seq,
            (None, Some(n)) => (seq, n).into_bound_py_any(py)?,
            (Some(p), Some(n)) => (seq, py_expr(py, &p)?, n).into_bound_py_any(py)?,
            (Some(p), None) => (seq, py_expr(py, &p)?).into_bound_py_any(py)?,
        };
        out.push(item);
    }
    PyList::new(py, out)
}

fn series_out<'py>(py: Python<'py>, s: SeriesOut) -> PyResult<Obj<'py>> {
    match s {
        SeriesOut::E(e) => py_expr(py, &e),
        SeriesOut::Coeffs(v) => Ok(py_list(py, &v)?.into_any()),
        SeriesOut::List(v) => {
            let items: Vec<Obj<'py>> = v
                .into_iter()
                .map(|s| series_out(py, s))
                .collect::<PyResult<_>>()?;
            Ok(PyList::new(py, items)?.into_any())
        }
    }
}

fn hf_of(o: &Obj<'_>) -> PyResult<Hf> {
    o.cast::<HolonomicFunction>()
        .map(|h| h.borrow().f.clone())
        .map_err(|_| {
            pyo3::exceptions::PyAttributeError::new_err(format!(
                "'{}' object has no attribute 'annihilator'",
                o.get_type()
                    .name()
                    .map(|n| n.to_string())
                    .unwrap_or_default()
            ))
        })
}

#[pymethods]
impl HolonomicFunction {
    #[new]
    #[pyo3(signature = (annihilator, x, x0=None, y0=None))]
    #[pyo3(text_signature = "(annihilator, x, x0=0, y0=None)")]
    fn py_new(
        annihilator: &Bound<'_, DifferentialOperator>,
        x: &Obj<'_>,
        x0: Option<&Obj<'_>>,
        y0: Option<&Obj<'_>>,
    ) -> PyResult<Self> {
        let (point, values) = (x0.map(raw), y0.map(raw));
        let (x0, y0) = crate::native::with_ctx(x.py(), |c| {
            policy::function_initial(c, point.as_ref(), values.as_ref())
        })?;
        Ok(HolonomicFunction {
            f: Hf::new(annihilator.get().op.clone(), &sympify(x)?, x0, y0),
        })
    }

    #[classattr]
    fn _op_priority() -> i64 {
        20
    }

    #[getter]
    fn annihilator(&self) -> DifferentialOperator {
        DifferentialOperator {
            op: self.f.ann.clone(),
        }
    }

    #[getter]
    fn x<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        py_expr(py, &self.f.x)
    }

    #[getter]
    fn x0<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        py_expr(py, &self.f.x0)
    }

    #[setter]
    fn set_x0(&mut self, v: &Obj<'_>) -> PyResult<()> {
        self.f.x0 = sympify(v)?;
        Ok(())
    }

    #[getter]
    fn y0<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        ics_out(py, &self.f.y0)
    }

    #[setter]
    fn set_y0(&mut self, v: &Obj<'_>) -> PyResult<()> {
        self.f.y0 = ics_in(v)?;
        Ok(())
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        let f = &self.f;
        let ann = f.ann.to_str();
        let x = sstr(&py_expr(py, &f.x)?)?;
        if f.have_init_cond() {
            Ok(format!(
                "HolonomicFunction({ann}, {x}, {}, {})",
                sstr(&py_expr(py, &f.x0)?)?,
                sstr(&ics_out(py, &f.y0)?)?
            ))
        } else {
            Ok(format!("HolonomicFunction({ann}, {x})"))
        }
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.__str__(py)
    }

    fn unify(&self, other: &Obj<'_>) -> PyResult<(HolonomicFunction, HolonomicFunction)> {
        let (a, b) = self.f.unify(&hf_of(other)?).map_err(herr)?;
        Ok((Self::wrap(a), Self::wrap(b)))
    }

    fn _have_init_cond(&self) -> bool {
        self.f.have_init_cond()
    }

    fn _singularics_to_ord(&self) -> PyResult<Option<HolonomicFunction>> {
        Ok(self.f.singularics_to_ord().map_err(herr)?.map(Self::wrap))
    }

    fn __add__(&self, other: &Obj<'_>) -> PyResult<HolonomicFunction> {
        Ok(Self::wrap(self.f.add(&hf_of(other)?).map_err(herr)?))
    }

    fn __mul__(&self, other: &Obj<'_>) -> PyResult<HolonomicFunction> {
        if let Ok(o) = other.cast::<HolonomicFunction>() {
            let o = o.borrow().f.clone();
            return Ok(Self::wrap(self.f.mul(&o).map_err(herr)?));
        }
        Ok(Self::wrap(self.f.mul_expr(&sympify(other)?).map_err(herr)?))
    }

    fn __rmul__(&self, other: &Obj<'_>) -> PyResult<HolonomicFunction> {
        self.__mul__(other)
    }

    fn __sub__(&self, other: &Obj<'_>) -> PyResult<HolonomicFunction> {
        let m = other.mul(-1i64)?;
        self.__add__(&m)
    }

    fn __rsub__<'py>(&self, other: &Obj<'py>) -> PyResult<Obj<'py>> {
        let py = other.py();
        let m = self.__mul__(&(-1i64).into_bound_py_any(py)?)?;
        m.into_bound_py_any(py)?.add(other)
    }

    fn __neg__(&self, py: Python<'_>) -> PyResult<HolonomicFunction> {
        self.__mul__(&(-1i64).into_bound_py_any(py)?)
    }

    fn __truediv__(&self, other: &Obj<'_>) -> PyResult<HolonomicFunction> {
        let py = other.py();
        let inv = py_expr(py, &u::int(1))?.div(other)?;
        self.__mul__(&inv)
    }

    fn __pow__(&self, n: &Obj<'_>, _modulo: Option<&Obj<'_>>) -> PyResult<HolonomicFunction> {
        Ok(Self::wrap(self.f.pow(&sympify(n)?).map_err(herr)?))
    }

    fn __eq__(&self, other: &Obj<'_>) -> PyResult<bool> {
        Ok(self.f.eq(&hf_of(other)?))
    }

    fn __ne__(&self, other: &Obj<'_>) -> PyResult<bool> {
        Ok(!self.__eq__(other)?)
    }

    #[pyo3(signature = (limits, initcond=false))]
    fn integrate<'py>(
        &self,
        py: Python<'py>,
        limits: &Obj<'py>,
        initcond: bool,
    ) -> PyResult<Obj<'py>> {
        let limits = crate::native::with_ctx(py, |c| policy::limits(c, &raw(limits)))?;
        val_out(py, self.f.integrate(&limits, initcond)?)
    }

    #[pyo3(signature = (*args, **kwargs))]
    fn diff<'py>(
        &self,
        py: Python<'py>,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Obj<'py>> {
        let _ = kwargs;
        let args: Vec<Expr> = args.iter().map(|a| sympify(&a)).collect::<PyResult<_>>()?;
        val_out(py, self.f.diff(&args).map_err(herr)?)
    }

    #[pyo3(signature = (expr, *args, **kwargs))]
    fn composition(
        &self,
        expr: &Obj<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<HolonomicFunction> {
        let _ = kwargs;
        let result = crate::native::with_ctx(expr.py(), |c| {
            Ok(policy::composition(
                c,
                &self.f,
                &raw(expr),
                &raw(args.as_any()),
            ))
        })?;
        Ok(Self::wrap(result.map_err(herr)?))
    }

    #[pyo3(signature = (lb=true))]
    fn to_sequence<'py>(&self, py: Python<'py>, lb: bool) -> PyResult<Bound<'py, PyList>> {
        seq_out(py, self.f.to_sequence(lb)?)
    }

    #[pyo3(signature = (lb=true))]
    fn _frobenius<'py>(&self, py: Python<'py>, lb: bool) -> PyResult<Bound<'py, PyList>> {
        seq_out(py, self.f.frobenius(lb)?)
    }

    #[pyo3(signature = (n=6, coefficient=false, order=true, _recur=None))]
    fn series<'py>(
        &self,
        py: Python<'py>,
        n: i64,
        coefficient: bool,
        order: bool,
        _recur: Option<&Obj<'py>>,
    ) -> PyResult<Obj<'py>> {
        series_out(py, self.f.series(n, coefficient, order, None)?)
    }

    fn _indicial<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        for (k, m) in self.f.indicial().map_err(herr)? {
            d.set_item(py_expr(py, &k)?, m)?;
        }
        Ok(d)
    }

    #[pyo3(signature = (points, method="RK4", h=0.05, derivatives=false))]
    fn evalf<'py>(
        &self,
        py: Python<'py>,
        points: &Obj<'py>,
        method: &str,
        h: f64,
        derivatives: bool,
    ) -> PyResult<Obj<'py>> {
        let result = crate::native::with_ctx(py, |c| {
            Ok(policy::evalf(
                c,
                &self.f,
                &raw(points),
                method,
                h,
                derivatives,
            ))
        })?
        .map_err(herr)?;
        crate::native::value_to_py(py, result, None)
    }

    fn change_x(&self, z: &Obj<'_>) -> PyResult<HolonomicFunction> {
        Ok(Self::wrap(self.f.change_x(&sympify(z)?)?))
    }

    fn shift_x(&self, a: &Obj<'_>) -> PyResult<HolonomicFunction> {
        Ok(Self::wrap(self.f.shift_x(&sympify(a)?).map_err(herr)?))
    }

    #[pyo3(signature = (as_list=false, _recur=None))]
    fn to_hyper<'py>(
        &self,
        py: Python<'py>,
        as_list: bool,
        _recur: Option<&Obj<'py>>,
    ) -> PyResult<Obj<'py>> {
        match self.f.to_hyper(as_list, None)? {
            HyperOut::E(e) => py_expr(py, &e),
            HyperOut::List(v) => {
                let items: Vec<Obj<'py>> = v
                    .iter()
                    .map(|t| {
                        let es: Vec<Obj<'py>> =
                            t.iter().map(|e| py_expr(py, e)).collect::<PyResult<_>>()?;
                        Ok(PyTuple::new(py, es)?.into_any())
                    })
                    .collect::<PyResult<_>>()?;
                Ok(PyList::new(py, items)?.into_any())
            }
        }
    }

    fn to_expr<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        py_expr(py, &self.f.to_expr()?)
    }

    #[pyo3(signature = (b, lenics=None))]
    fn change_ics(&self, b: &Obj<'_>, lenics: Option<usize>) -> PyResult<HolonomicFunction> {
        Ok(Self::wrap(self.f.change_ics(&sympify(b)?, lenics)?))
    }

    fn to_meijerg<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        py_expr(py, &self.f.to_meijerg()?)
    }
}

/// A holonomic sequence.
#[pyclass(
    frozen,
    name = "HolonomicSequence",
    module = "sympy_bela._sympy_bela.holonomic.recurrence"
)]
#[derive(Clone)]
pub struct HolonomicSequence {
    pub(crate) s: HSeq,
}

#[pymethods]
impl HolonomicSequence {
    #[new]
    #[pyo3(signature = (recurrence, u0=None))]
    #[pyo3(text_signature = "(recurrence, u0=[])")]
    fn py_new(recurrence: &Bound<'_, RecurrenceOperator>, u0: Option<&Obj<'_>>) -> PyResult<Self> {
        let value = u0.map(raw);
        let u0 = crate::native::with_ctx(recurrence.py(), |c| {
            policy::sequence_initial(c, value.as_ref())
        })?;
        Ok(HolonomicSequence {
            s: HSeq {
                rec: recurrence.get().op.clone(),
                u0,
            },
        })
    }

    #[getter]
    fn recurrence(&self) -> RecurrenceOperator {
        RecurrenceOperator {
            op: self.s.rec.clone(),
        }
    }

    #[getter]
    fn u0<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        py_list(py, &self.s.u0)
    }

    #[getter]
    fn n<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        py_expr(py, self.s.n())
    }

    #[getter]
    fn _have_init_cond(&self) -> bool {
        self.s.have_init_cond()
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let mut s = format!(
            "HolonomicSequence({}, {})",
            self.s.rec.to_str(),
            sstr(&py_expr(py, self.s.n())?)?
        );
        for (i, v) in self.s.u0.iter().enumerate() {
            s += &format!(", u({i}) = {}", sstr(&py_expr(py, v)?)?);
        }
        Ok(s)
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        self.__repr__(py)
    }

    fn __eq__(&self, other: &Obj<'_>) -> PyResult<bool> {
        match other.cast::<HolonomicSequence>() {
            Ok(o) => Ok(self.s.eq(&o.get().s)),
            Err(_) => Err(pyo3::exceptions::PyAttributeError::new_err(format!(
                "'{}' object has no attribute 'recurrence'",
                other.get_type().name()?
            ))),
        }
    }
}

// `from_hyper(func, x0=0, evalf=False)`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__holonomic__holonomic__from_hyper!()]
#[pyfunction]
#[pyo3(signature = (func, x0=None, evalf=false), text_signature = "(func, x0=0, evalf=False)")]
fn from_hyper(func: &Obj<'_>, x0: Option<&Obj<'_>>, evalf: bool) -> PyResult<HolonomicFunction> {
    let x0 = x0.map(sympify).transpose()?.unwrap_or_else(|| u::int(0));
    Ok(HolonomicFunction::wrap(convert::from_hyper(
        &sympify(func)?,
        &x0,
        evalf,
    )?))
}

/// `from_meijerg(func, x0=0, evalf=False, initcond=True, domain=QQ)`.
#[pyfunction]
#[pyo3(signature = (func, x0=None, evalf=false, initcond=true, domain=None))]
fn from_meijerg(
    func: &Obj<'_>,
    x0: Option<&Obj<'_>>,
    evalf: bool,
    initcond: bool,
    domain: Option<&Obj<'_>>,
) -> PyResult<HolonomicFunction> {
    let x0 = x0.map(sympify).transpose()?.unwrap_or_else(|| u::int(0));
    let domain = match domain {
        Some(d) => dom_of(d)?,
        None => bela_polys::domain::Dom::QQ,
    };
    Ok(HolonomicFunction::wrap(convert::from_meijerg(
        &sympify(func)?,
        &x0,
        evalf,
        initcond,
        &domain,
    )?))
}

// `expr_to_holonomic(func, x=None, x0=0, y0=None, lenics=None,
// domain=None, initcond=True)`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__holonomic__holonomic__expr_to_holonomic!()]
#[pyfunction]
#[pyo3(signature = (func, x=None, x0=crate::core::Arg::Omitted, y0=None, lenics=None, domain=None, initcond=true), text_signature = "(func, x=None, x0=0, y0=None, lenics=None, domain=None, initcond=True)")]
fn expr_to_holonomic(
    func: &Obj<'_>,
    x: Option<&Obj<'_>>,
    x0: crate::core::Arg<'_>,
    y0: Option<&Obj<'_>>,
    lenics: Option<usize>,
    domain: Option<&Obj<'_>>,
    initcond: bool,
) -> PyResult<HolonomicFunction> {
    let py = func.py();
    let raw = crate::native::convert::retained_value;
    let (func, x, x0, y0, domain) = (
        raw(func),
        x.map(raw),
        x0.given().as_ref().map(raw),
        y0.map(raw),
        domain.map(raw),
    );
    let function = crate::native::with_ctx(py, |c| {
        Ok(
            bela_native::ops::slim_ho1_series::expression_constructor_with_domain(
                c,
                &func,
                x.as_ref(),
                x0.as_ref(),
                y0.as_ref(),
                lenics,
                domain.as_ref(),
                initcond,
                &|value| {
                    let codec = || -> PyResult<_> {
                        dom_of(&crate::native::value_to_py(py, value.clone(), None)?)
                    };
                    codec().map_err(|e| crate::foreign_errors::foreign(e).into())
                },
            ),
        )
    })?
    .map_err(herr)?;
    Ok(HolonomicFunction::wrap(function))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    super::errors::install_host();
    let pkg = crate::submodule::add(m, "holonomic", |_| Ok(()))?;
    crate::submodule::add(&pkg, "holonomic.holonomic", |h| {
        h.add_class::<DifferentialOperatorAlgebra>()?;
        h.add_class::<DifferentialOperator>()?;
        h.add_class::<HolonomicFunction>()?;
        h.add_function(wrap_pyfunction!(DifferentialOperators, h)?)?;
        h.add_function(wrap_pyfunction!(from_hyper, h)?)?;
        h.add_function(wrap_pyfunction!(from_meijerg, h)?)?;
        h.add_function(wrap_pyfunction!(expr_to_holonomic, h)?)?;
        Ok(())
    })?;
    crate::submodule::add(&pkg, "holonomic.recurrence", |h| {
        h.add_class::<RecurrenceOperatorAlgebra>()?;
        h.add_class::<RecurrenceOperator>()?;
        h.add_class::<HolonomicSequence>()?;
        h.add_function(wrap_pyfunction!(RecurrenceOperators, h)?)?;
        Ok(())
    })?;
    Ok(())
}
