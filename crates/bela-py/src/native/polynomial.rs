//! Python transport for the engine's polynomial view: a `Polynomial` class
//! extending `Expression` and the table's `Polynomial.*` methods.
//! No polynomial logic lives here.
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};
use bela_native::payload::{self, Attempt, BinaryOp, OperandSide, UnaryOp};
use bela_native::{Ctx, NativeHost, OPS, Op, Value};
use bela_native_polys::ops::polynomial::{self as engine, POLYNOMIAL};

use super::codecs::PyCodec;
use super::convert::{to_native_view, to_value};
use crate::bindings::expression::Expression;

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: POLYNOMIAL.descriptor(),
    encode: |host, _, value| Ok(object(host.python(), value)?.unbind()),
};

/// A polynomial in listed variables over a coefficient ring. It is an
/// `Expression`: equality and hashing are those of its expression.
#[pyclass(extends = Expression, frozen, module = "sympy_bela")]
pub(crate) struct Polynomial(Value);

fn object(py: Python<'_>, value: Value) -> PyResult<Bound<'_, PyAny>> {
    let expression = POLYNOMIAL
        .get(&value)
        .ok_or_else(|| PyTypeError::new_err("expected a polynomial"))?
        .expression
        .clone();
    let init =
        PyClassInitializer::from(Expression::base(py, expression)?).add_subclass(Polynomial(value));
    Ok(Bound::new(py, init)?.into_any())
}

/// A `Polynomial` argument: the view itself for the polynomial family, its
/// expression for every other operation.
pub(super) fn argument(op: &Op, obj: &Bound<'_, PyAny>) -> Option<Value> {
    if let Some(basis) = super::groebner_basis::argument(obj) {
        return Some(basis);
    }
    let p = obj.cast_exact::<Polynomial>().ok()?;
    let value = &p.get().0;
    Some(if engine::takes_view(op) {
        value.clone()
    } else {
        Value::Expr(POLYNOMIAL.get(value)?.expression.clone())
    })
}

/// A view's expression, where no operation decides.
pub(super) fn expression(obj: &Bound<'_, PyAny>) -> Option<Value> {
    let p = obj.cast_exact::<Polynomial>().ok()?;
    Some(Value::Expr(POLYNOMIAL.get(&p.get().0)?.expression.clone()))
}

fn operand(other: &Bound<'_, PyAny>) -> PyResult<Value> {
    match other.cast_exact::<Polynomial>() {
        Ok(p) => Ok(p.get().0.clone()),
        Err(_) => to_value(other),
    }
}

pub(super) fn call<'py>(
    py: Python<'py>,
    op: &'static Op,
    receiver: Option<&Bound<'py, PyAny>>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Value> {
    let positional = receiver
        .into_iter()
        .cloned()
        .chain(args.iter())
        .map(|x| super::convert::argument(op, &x))
        .collect::<PyResult<Vec<_>>>()?;
    let mut keywords = Vec::new();
    if let Some(kw) = kwargs {
        for (key, value) in kw.iter() {
            keywords.push((
                key.extract::<String>()?,
                super::convert::argument(op, &value)?,
            ));
        }
    }
    let args = bela_native::bind(op, positional, keywords).map_err(|e| super::error(py, e))?;
    super::run_value(py, op, &args, receiver)
}

impl Polynomial {
    fn binary<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        op: BinaryOp,
        side: OperandSide,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = other.py();
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        let result = payload::binary(&ctx, &self.0, &operand(other)?, op, side);
        finish(py, result)
    }
}

fn finish(
    py: Python<'_>,
    result: Option<bela_native::Result<Attempt<Value>>>,
) -> PyResult<Bound<'_, PyAny>> {
    match result.transpose().map_err(|e| super::error(py, e))? {
        Some(Attempt::Handled(value)) => to_native_view(py, value),
        _ => Ok(py.NotImplemented().into_bound(py)),
    }
}

#[pymethods]
impl Polynomial {
    #[new]
    #[pyo3(signature = (*args, **kwargs))]
    fn new(
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let py = args.py();
        let op = OPS[super::index_of("native.Polynomial")?];
        let value = call(py, op, None, args, kwargs)?;
        let expression = POLYNOMIAL
            .get(&value)
            .ok_or_else(|| PyTypeError::new_err("expected a polynomial"))?
            .expression
            .clone();
        Ok(PyClassInitializer::from(Expression::base(py, expression)?).add_subclass(Self(value)))
    }

    fn __getattr__(&self, name: &str) -> PyResult<Py<PyAny>> {
        Err(super::missing_attribute(
            "sympy_bela.Polynomial",
            "polynomial",
            name,
        ))
    }

    fn __add__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::Add, OperandSide::Left)
    }
    fn __radd__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::Add, OperandSide::Right)
    }
    fn __sub__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::Sub, OperandSide::Left)
    }
    fn __rsub__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::Sub, OperandSide::Right)
    }
    fn __mul__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::Mul, OperandSide::Left)
    }
    fn __rmul__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::Mul, OperandSide::Right)
    }
    fn __truediv__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::TrueDiv, OperandSide::Left)
    }
    fn __rtruediv__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::TrueDiv, OperandSide::Right)
    }
    fn __floordiv__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::FloorDiv, OperandSide::Left)
    }
    fn __rfloordiv__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::FloorDiv, OperandSide::Right)
    }
    fn __mod__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::Mod, OperandSide::Left)
    }
    fn __rmod__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(o, BinaryOp::Mod, OperandSide::Right)
    }
    fn __rdivmod__<'py>(&self, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = o.py();
        let q = self.binary(o, BinaryOp::FloorDiv, OperandSide::Right)?;
        if q.is(py.NotImplemented()) {
            return Ok(q);
        }
        let r = self.binary(o, BinaryOp::Mod, OperandSide::Right)?;
        Ok(PyTuple::new(py, [q, r])?.into_any())
    }
    fn __pow__<'py>(
        &self,
        o: &Bound<'py, PyAny>,
        modulo: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if modulo.is_some_and(|m| !m.is_none()) {
            return Ok(o.py().NotImplemented().into_bound(o.py()));
        }
        self.binary(o, BinaryOp::Pow, OperandSide::Left)
    }
    fn __rpow__<'py>(
        &self,
        o: &Bound<'py, PyAny>,
        modulo: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if modulo.is_some_and(|m| !m.is_none()) {
            return Ok(o.py().NotImplemented().into_bound(o.py()));
        }
        self.binary(o, BinaryOp::Pow, OperandSide::Right)
    }
    fn __neg__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        finish(py, payload::unary(&ctx, &self.0, UnaryOp::Neg))
    }
    fn __pos__<'py>(slf: &Bound<'py, Self>) -> Bound<'py, Self> {
        slf.clone()
    }
}

/// A `Polynomial.*` table operation as a method (or, unbound, a function
/// such as `PolynomialRoot`) whose results are native views.
#[pyclass(frozen, module = "sympy_bela")]
pub(super) struct PolynomialMethod {
    op: &'static Op,
    variants: Vec<(&'static str, Py<PolynomialMethod>)>,
    is_variant: bool,
    receiver: Option<Py<PyAny>>,
    /// Read as an attribute (`P.variables`): instance access calls it.
    getter: bool,
}

impl PolynomialMethod {
    /// The unbound method (or function) of `op`.
    pub(super) fn unbound(op: &'static Op) -> Self {
        Self {
            op,
            variants: Vec::new(),
            is_variant: false,
            receiver: None,
            getter: false,
        }
    }

    /// Unbound variants are stable public descriptors (including for
    /// pickle); instance access attaches only the receiver.
    pub(super) fn with_variants(
        mut self,
        py: Python<'_>,
        variants: &[(&'static str, &'static str)],
    ) -> PyResult<Self> {
        for &(name, op) in variants {
            let op = bela_native::find(op).expect("registered method variant");
            let variant = Py::new(
                py,
                Self {
                    is_variant: true,
                    ..Self::unbound(op)
                },
            )?;
            self.variants.push((name, variant));
        }
        Ok(self)
    }

    /// An attribute read through `op`.
    pub(super) fn attribute(op: &'static Op) -> Self {
        Self {
            getter: true,
            ..Self::unbound(op)
        }
    }

    /// The Python qualified name: `Polynomial.degree` for a method, the
    /// short name for a function.
    fn qualified(&self) -> &'static str {
        if self.op.receiver.is_some() || self.is_variant {
            self.op.name
        } else {
            self.op.short_name()
        }
    }
}

#[pymethods]
impl PolynomialMethod {
    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        instance: Option<&Bound<'py, PyAny>>,
        _owner: Option<&Bound<'py, PyType>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let state = slf.get();
        let py = slf.py();
        match instance {
            Some(instance)
                if state.receiver.is_none()
                    && state.op.receiver.is_some()
                    && !state.op.staticmethod =>
            {
                if state.getter {
                    let value = call(py, state.op, Some(instance), &PyTuple::empty(py), None)?;
                    return to_native_view(py, value);
                }
                Ok(Bound::new(
                    py,
                    Self {
                        op: state.op,
                        variants: state
                            .variants
                            .iter()
                            .map(|(name, v)| (*name, v.clone_ref(py)))
                            .collect(),
                        is_variant: state.is_variant,
                        receiver: Some(instance.clone().unbind()),
                        getter: false,
                    },
                )?
                .into_any())
            }
            _ => Ok(slf.clone().into_any()),
        }
    }

    fn __getattr__<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, Self>> {
        let (_, variant) = self
            .variants
            .iter()
            .find(|(key, _)| *key == name)
            .ok_or_else(|| pyo3::exceptions::PyAttributeError::new_err(name.to_owned()))?;
        let Some(receiver) = &self.receiver else {
            return Ok(variant.bind(py).clone());
        };
        Bound::new(
            py,
            Self {
                receiver: Some(receiver.clone_ref(py)),
                is_variant: true,
                ..Self::unbound(variant.bind(py).get().op)
            },
        )
    }

    #[getter]
    fn __name__(&self) -> &'static str {
        self.op.short_name()
    }

    #[getter]
    fn __qualname__(&self) -> &'static str {
        self.qualified()
    }

    #[getter]
    fn __doc__(&self) -> Option<&'static str> {
        self.op.documentation(crate::sympy_docs::sympy_doc)
    }

    /// Pickled by reference to its public name.
    fn __reduce__(&self) -> &'static str {
        self.qualified()
    }

    #[getter]
    fn __signature__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        super::signature_with_receiver(py, self.op, self.receiver.is_some())
    }

    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = args.py();
        let receiver = self.receiver.as_ref().map(|r| r.bind(py));
        let value = call(py, self.op, receiver, args, kwargs)?;
        to_native_view(py, value)
    }

    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        for (_, variant) in &self.variants {
            visit.call(variant)?;
        }
        visit.call(self.receiver.as_ref())
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add_class::<Polynomial>()?;
    let cls = py.get_type::<Polynomial>();
    for op in bela_native::methods_of("Polynomial") {
        let short = op.short_name();
        let method = if matches!(short, "variables" | "coefficient_ring") {
            PolynomialMethod::attribute(op)
        } else {
            PolynomialMethod::unbound(op)
        };
        cls.setattr(short, Bound::new(py, method)?)?;
    }
    // The constructor shows the table's signature.
    let new = OPS[super::index_of("native.Polynomial")?];
    cls.setattr(
        "__signature__",
        super::signature_with_receiver(py, new, false)?,
    )?;
    for (name, op) in [
        ("PolynomialRoot", "native.PolynomialRoot"),
        ("groebner_basis", "native.groebner_basis"),
    ] {
        let op = OPS[super::index_of(op)?];
        m.add(name, Bound::new(py, PolynomialMethod::unbound(op))?)?;
    }
    super::groebner_basis::register(m)
}
