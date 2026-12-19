//! Native Python view of an engine expression, independent of the SymPy
//! class registry. The dialect view remains `PyExpr` and its subclasses.

use bela_assumptions_checked::native_conditions;
use bela_core::{Compound, Context, Expr, Node, Result, Special};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::pyclass::CompareOp;

use crate::{PyExpr, ctx, err};

/// `build()` under the native construction profile: the native operators
/// build with the native construction rules (see
/// `bela_core::build::memo::profile`). Converting the operands and
/// wrapping the result stay outside, under the caller's profile.
fn native_construction<T>(build: impl FnOnce() -> T) -> T {
    bela_core::build::memo::profile::with(bela_core::build::memo::Profile::Native, build)
}

/// An immutable native view of an expression. Construct from a number or
/// use `to_native` to view an existing bela expression without rebuilding it.
#[pyclass(frozen, subclass, module = "sympy_bela")]
pub(crate) struct Expression(Payload);

enum Payload {
    Engine(Expr),
    // A node with Python-owned state keeps that state's existing GC owner.
    // Retaining a second bare engine handle would hide its reference cycle
    // from the dialect wrapper's collector traversal.
    Managed(Py<PyExpr>),
}

impl Expression {
    pub(crate) fn node<'a>(&'a self, py: Python<'a>) -> &'a Expr {
        match &self.0 {
            Payload::Engine(expr) => expr,
            Payload::Managed(view) => &view.bind(py).get().inner,
        }
    }

    fn from_dialect(view: &Bound<'_, PyExpr>) -> Self {
        match view.get().inner.get() {
            Some(expr) if !expr.has_opaque() && !crate::node_state::stateful(expr) => {
                Self(Payload::Engine(expr.clone()))
            }
            // A lazy node need not be built just to switch views.
            _ => Self(Payload::Managed(view.clone().unbind())),
        }
    }

    /// The base part of a subclass view (such as `Polynomial`) of `expr`.
    pub(crate) fn base(py: Python<'_>, expr: Expr) -> PyResult<Self> {
        crate::take_callback_error()?;
        if expr.has_opaque() || crate::node_state::stateful(&expr) {
            let dialect = crate::Out(expr).into_pyobject(py)?;
            return Ok(Self::from_dialect(dialect.cast::<PyExpr>()?));
        }
        Ok(Self(Payload::Engine(expr)))
    }

    pub(crate) fn wrap(py: Python<'_>, expr: Expr) -> PyResult<Bound<'_, PyAny>> {
        crate::take_callback_error()?;
        if expr.has_opaque() || crate::node_state::stateful(&expr) {
            let dialect = crate::Out(expr).into_pyobject(py)?;
            return Ok(Bound::new(py, Self::from_dialect(dialect.cast::<PyExpr>()?))?.into_any());
        }
        Ok(Bound::new(py, Self(Payload::Engine(expr)))?.into_any())
    }

    pub(crate) fn dialect_view<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match &self.0 {
            Payload::Engine(expr) => crate::Out(expr.clone()).into_pyobject(py),
            Payload::Managed(view) => Ok(view.bind(py).clone().into_any()),
        }
    }

    /// `self OP other` (`other OP self` when reflected). With a vector, matrix,
    /// polynomial or another operand that is not a scalar expression, that
    /// operand's class decides: `t * Vector(1, 2)` is a vector.
    fn arithmetic<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        reflected: bool,
        python: PythonOperator<'py>,
        op: char,
    ) -> PyResult<Bound<'py, PyAny>> {
        if other.is_instance_of::<PyExpr>() && !is_scalar(other)? {
            let view = self.dialect_view(other.py())?;
            return if reflected {
                python(other, &view)
            } else {
                python(&view, other)
            };
        }
        self.binary(other, reflected, |c, a, b| c.native_binary(op, a, b))
    }

    fn binary<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        reflected: bool,
        op: impl FnOnce(&Context, &Expr, &Expr) -> Result<Expr>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = other.py();
        let Some(rhs) = native_operand(other)? else {
            return Ok(py.NotImplemented().into_bound(py));
        };
        let lhs = self.node(py);
        let (a, b) = if reflected { (&rhs, lhs) } else { (lhs, &rhs) };
        let built = native_construction(|| op(ctx(), a, b));
        Self::wrap(py, built.map_err(err)?)
    }

    fn combine_conditions<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        and: bool,
        reflected: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        if other.is_instance_of::<pyo3::types::PyBool>() {
            return Err(PyTypeError::new_err(
                "a Python bool is not a symbolic condition; use .equal_to(...) or .not_equal_to(...) instead of == or !=",
            ));
        }
        self.binary(other, reflected, |c, a, b| {
            native_conditions::require_condition(c, a)?;
            native_conditions::require_condition(c, b)?;
            c.and_or(and, vec![a.clone(), b.clone()])
        })
    }
}

type PythonOperator<'py> =
    fn(&Bound<'py, PyAny>, &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>;

fn python_pow<'py>(
    base: &Bound<'py, PyAny>,
    exponent: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    base.pow(exponent, base.py().None())
}

/// Whether the dialect object `value` is an ordinary scalar expression. The
/// classes with arithmetic of their own (matrices, vectors, polynomials,
/// quaternions) have a higher `_op_priority` than `Expr`'s 10, and the ones
/// that are not expressions at all (points, transforms, sets) have none.
fn is_scalar(value: &Bound<'_, PyAny>) -> PyResult<bool> {
    let priority = value.getattr_opt(pyo3::intern!(value.py(), "_op_priority"))?;
    Ok(match priority {
        Some(priority) => priority.extract::<f64>()? <= 10.0,
        None => false,
    })
}

/// Transport a native arithmetic operand without using dialect coercion for
/// a binary complex. The engine decides which complex inputs are exact.
pub(crate) fn native_operand(value: &Bound<'_, PyAny>) -> PyResult<Option<Expr>> {
    use bela_native::bind::floats::{bare_complex_error, bare_float_error, exact_complex};
    if let Some(x) = crate::native::convert::bare_float(value) {
        return Err(err(bare_float_error(x)));
    }
    match crate::native::convert::bare_complex(value) {
        Some((re, im)) if value.is_instance_of::<pyo3::types::PyComplex>() => {
            exact_complex(ctx(), re, im).map(Some).map_err(err)
        }
        Some((re, im)) => Err(err(bare_complex_error(re, im))),
        None => crate::convert(value),
    }
}

#[pymethods]
impl Expression {
    #[new]
    #[pyo3(signature = (value, /))]
    fn new(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        if let Ok(view) = value.cast::<PyExpr>() {
            return Ok(Self::from_dialect(view));
        }
        if let Some(syntax) =
            crate::native::held_syntax(value).or_else(|| crate::native::set_expression(value))
        {
            if syntax.has_opaque() || crate::node_state::stateful(&syntax) {
                let view = crate::Out(syntax).into_pyobject(value.py())?;
                return Ok(Self::from_dialect(view.cast::<PyExpr>()?));
            }
            return Ok(Self(Payload::Engine(syntax)));
        }
        if value.is_instance_of::<pyo3::types::PyString>() {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "Parse text with sympy_bela.sympy.sympify(text) before constructing an expression",
            ));
        }
        let payload = if let Ok(view) = value.cast_exact::<Self>() {
            match &view.get().0 {
                Payload::Engine(expr) => Payload::Engine(expr.clone()),
                Payload::Managed(view) => Payload::Managed(view.clone_ref(value.py())),
            }
        } else {
            Payload::Engine(native_operand(value)?.ok_or_else(|| {
                PyTypeError::new_err(format!(
                    "cannot convert {} to an sympy_bela expression",
                    value
                        .get_type()
                        .name()
                        .map_or("?".into(), |n| n.to_string())
                ))
            })?)
        };
        crate::take_callback_error()?;
        Ok(Self(payload))
    }

    fn __getattr__(&self, name: &str) -> PyResult<Py<PyAny>> {
        Err(crate::native::missing_attribute(
            "sympy_bela.Expression",
            "expression",
            name,
        ))
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        let _digits = crate::printing::digits::scope(py)?;
        let text = bela_printing::native::unicode(self.node(py));
        crate::take_callback_error()?;
        Ok(text)
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let _digits = crate::printing::digits::scope(py)?;
        crate::native::expression_repr(py, self.node(py))
    }

    fn _repr_pretty_(&self, printer: &Bound<'_, PyAny>, cycle: bool) -> PyResult<()> {
        let text = if cycle {
            "…".into()
        } else {
            self.__str__(printer.py())?
        };
        printer.call_method1("text", (text,))?;
        Ok(())
    }

    fn _repr_html_(&self, py: Python<'_>) -> PyResult<String> {
        let e = self.node(py);
        let math = bela_printing::mathml::to_html_mathml(e);
        crate::take_callback_error()?;
        let full = format!(
            r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block">{math}</math>"#
        );
        if bela_printing::native::display_is_large(e) {
            let preview = py
                .import("html")?
                .getattr("escape")?
                .call1((self.__str__(py)?,))?
                .extract::<String>()?;
            Ok(format!(
                "<details><summary>{preview}</summary>{full}</details>"
            ))
        } else {
            Ok(full)
        }
    }

    fn __hash__(&self, py: Python<'_>) -> isize {
        crate::expression_hash(self.node(py))
    }

    fn __richcmp__<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        op: CompareOp,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = other.py();
        let kind = match op {
            CompareOp::Lt => Compound::StrictLessThan,
            CompareOp::Le => Compound::LessThan,
            CompareOp::Gt => Compound::StrictGreaterThan,
            CompareOp::Ge => Compound::GreaterThan,
            CompareOp::Eq | CompareOp::Ne => {
                use bela_native::value_hash::numeric::{is_nan, keys_equal};
                let this = self.node(py);
                let equal = if is_nan(this) && !crate::is_expression(other) {
                    false
                } else if let Some(literal) = crate::numeric_literal(other)? {
                    if let Some(equal) = keys_equal(this, &literal) {
                        equal
                    } else if native_conditions::provably_distinct_from_number(
                        ctx(),
                        this,
                        &literal,
                    )
                    .map_err(err)?
                    {
                        false
                    } else {
                        let message = format!(
                            "can't decide whether this is {literal}; use ask(a.equal_to(b))"
                        );
                        return Err(crate::native::error(
                            py,
                            bela_native::NativeError::Raised {
                                module: "sympy_bela._errors",
                                class: "UndecidableComparison",
                                args: vec![bela_native::Value::str(&message)],
                                message,
                            },
                        ));
                    }
                } else {
                    let rhs = if crate::native::convert::bare_complex(other).is_some() {
                        native_operand(other)?
                    } else {
                        crate::convert(other)?
                    };
                    let Some(other) = rhs else {
                        return Ok(py.NotImplemented().into_bound(py));
                    };
                    *this == other || bela_polytools::pure_eq(this, &other)
                };
                crate::take_callback_error()?;
                return Ok(
                    pyo3::types::PyBool::new(py, equal == matches!(op, CompareOp::Eq))
                        .to_owned()
                        .into_any(),
                );
            }
        };
        self.binary(other, false, |c, lhs, rhs| {
            native_conditions::ordering(c, kind, lhs, rhs)
        })
    }

    /// Only a pattern variable unpacks: `*u` is its run marker
    /// (`f(first, *rest)`); other expressions raise TypeError.
    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        crate::native::run_named(
            py,
            "native.pattern_run",
            vec![bela_native::Value::Expr(self.node(py).clone())],
        )
    }

    fn __bool__(&self, py: Python<'_>) -> PyResult<bool> {
        let value = self.node(py);
        match value.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ if bela_core::kind::kind(value) == bela_core::kind::Kind::Boolean => {
                Err(PyTypeError::new_err(
                    "cannot determine truth of a symbolic condition; use ask(...)",
                ))
            }
            _ => self.dialect_view(py)?.is_truthy(),
        }
    }

    /// A conjunction: `(eq1 & eq2)` is a system of equations.
    fn __and__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.combine_conditions(other, true, false)
    }

    fn __rand__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.combine_conditions(other, true, true)
    }

    fn __or__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.combine_conditions(other, false, false)
    }

    fn __ror__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.combine_conditions(other, false, true)
    }

    fn __invert__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let value = self.node(py);
        native_conditions::require_condition(ctx(), value).map_err(err)?;
        let built = native_construction(|| ctx().not(value));
        Self::wrap(py, built.map_err(err)?)
    }

    fn __add__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.arithmetic(other, false, |a, b| a.add(b), '+')
    }
    fn __radd__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.arithmetic(other, true, |a, b| a.add(b), '+')
    }
    fn __sub__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.arithmetic(other, false, |a, b| a.sub(b), '-')
    }
    fn __rsub__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.arithmetic(other, true, |a, b| a.sub(b), '-')
    }
    fn __mul__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.arithmetic(other, false, |a, b| a.mul(b), '*')
    }
    fn __rmul__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.arithmetic(other, true, |a, b| a.mul(b), '*')
    }
    fn __truediv__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.arithmetic(other, false, |a, b| a.div(b), '/')
    }
    fn __rtruediv__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.arithmetic(other, true, |a, b| a.div(b), '/')
    }
    fn __pow__<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        modulo: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if modulo.is_some() {
            return Ok(other.py().NotImplemented().into_bound(other.py()));
        }
        self.arithmetic(other, false, python_pow, '^')
    }
    fn __rpow__<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        modulo: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if modulo.is_some() {
            return Ok(other.py().NotImplemented().into_bound(other.py()));
        }
        self.arithmetic(other, true, python_pow, '^')
    }
    fn __neg__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let value = self.node(py);
        let built = native_construction(|| {
            if bela_core::parameters::evaluate() {
                ctx().neg(value)
            } else {
                ctx().mul_unevaluated(vec![ctx().integer(-1), value.clone()])
            }
        });
        Self::wrap(py, built.map_err(err)?)
    }
    /// `abs(e)`: the absolute value. Native has no `Abs` function.
    fn __abs__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let node = self.node(py).clone();
        let built = native_construction(|| ctx().func(bela_core::Func::Abs, &[node]));
        Self::wrap(py, built.map_err(err)?)
    }
    fn __pos__<'py>(slf: &Bound<'py, Self>) -> Bound<'py, Self> {
        slf.clone()
    }

    fn __traverse__(
        &self,
        visit: pyo3::PyVisit<'_>,
    ) -> std::result::Result<(), pyo3::PyTraverseError> {
        match &self.0 {
            Payload::Engine(_) => Ok(()),
            Payload::Managed(view) => visit.call(view),
        }
    }
}

/// View a bela expression through the native API, without rebuilding it.
#[pyfunction]
#[pyo3(signature = (expression, /))]
fn to_native<'py>(expression: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if expression.is_instance_of::<Expression>() {
        return Ok(expression.clone());
    }
    let view = Expression::from_dialect(expression.cast::<PyExpr>()?);
    Ok(Bound::new(expression.py(), view)?.into_any())
}

/// View a bela expression through its SymPy-compatible class. This does not
/// import or construct objects from the external SymPy package.
#[pyfunction]
#[pyo3(signature = (expression, /))]
fn to_sympy<'py>(expression: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if let Ok(view) = expression.cast::<Expression>() {
        return view.get().dialect_view(expression.py());
    }
    if let Some(set) = crate::native::set_expression(expression) {
        return crate::Out(set).into_pyobject(expression.py());
    }
    expression.cast::<PyExpr>()?;
    Ok(expression.clone())
}

/// [`crate::native::convert::dialect_object`] for the dialect functions whose
/// glue is Python (`lambdify`, `parse_expr`).
#[pyfunction]
#[pyo3(signature = (value, /))]
fn _dialect_object<'py>(value: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    crate::native::convert::dialect_object(value)
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Expression>()?;
    module.add_function(wrap_pyfunction!(_dialect_object, module)?)?;
    module.add_function(wrap_pyfunction!(to_native, module)?)?;
    module.add_function(wrap_pyfunction!(to_sympy, module)?)
}
