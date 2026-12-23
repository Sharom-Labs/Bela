//! arithmetic adapter support.
#[allow(unused_imports)]
use bela_vector::prelude::*;

use crate::*;

// The operators, as `Expr.__add__` and friends build them: evaluated, or
// with `evaluate(False)` the unevaluated `Add(a, b)`, `Add(a, -b)`,
// `Mul(a, b)`, `Mul(a, Pow(b, -1))` and `Pow(a, b)`.

/// An operator between two numbers, at least one a Float, as SymPy's
/// `Float.__add__` and friends compute it (`Float._new` makes a zero result
/// `Integer(0)`).
pub(crate) fn float_op(
    c: &Context,
    a: &Expr,
    b: &Expr,
    f: fn(&Number, &Number) -> Option<Number>,
) -> Option<Expr> {
    let (Some(x), Some(y)) = (a.as_number(), b.as_number()) else {
        return None;
    };
    if !(matches!(x, Number::Float(_)) || matches!(y, Number::Float(_))) {
        return None;
    }
    f(x, y).map(|n| c.number(n))
}

pub(crate) fn op_add(c: &Context, a: &Expr, b: &Expr) -> Result<Expr, Error> {
    if let Some(r) = evaluating()
        .then(|| float_op(c, a, b, |x, y| x.add(y)))
        .flatten()
    {
        return Ok(r);
    }
    if evaluating() {
        c.add([a.clone(), b.clone()])
    } else {
        c.assoc_constructor(
            vec![a.clone(), b.clone()],
            false,
            false,
            bela_core::AssocSignature::Default,
        )
    }
}

pub(crate) fn op_sub(c: &Context, a: &Expr, b: &Expr) -> Result<Expr, Error> {
    if let Some(r) = evaluating()
        .then(|| float_op(c, a, b, |x, y| x.add(&y.neg())))
        .flatten()
    {
        return Ok(r);
    }
    if evaluating() {
        c.sub(a, b)
    } else {
        c.assoc_constructor(
            vec![a.clone(), op_neg(c, b)?],
            false,
            false,
            bela_core::AssocSignature::Default,
        )
    }
}

pub(crate) fn op_mul(c: &Context, a: &Expr, b: &Expr) -> Result<Expr, Error> {
    if let Some(r) = evaluating()
        .then(|| float_op(c, a, b, |x, y| x.mul(y)))
        .flatten()
    {
        return Ok(r);
    }
    if evaluating() {
        c.mul([a.clone(), b.clone()])
    } else {
        c.assoc_constructor(
            vec![a.clone(), b.clone()],
            true,
            false,
            bela_core::AssocSignature::Default,
        )
    }
}

pub(crate) fn op_div(c: &Context, a: &Expr, b: &Expr) -> Result<Expr, Error> {
    if evaluating() {
        // NaN overrides Expr.__truediv__: do not construct a reciprocal
        // (notably of bounds with symbolic endpoints) before returning it.
        if matches!(a.node(), Node::Special(Special::NaN)) {
            return Ok(a.clone());
        }
        return c.div(a, b);
    }
    let inv = c.pow_unevaluated(b, &c.integer(-1))?;
    if a.is_one() {
        Ok(inv)
    } else {
        c.assoc_constructor(
            vec![a.clone(), inv],
            true,
            false,
            bela_core::AssocSignature::Default,
        )
    }
}

pub(crate) fn op_pow(c: &Context, a: &Expr, b: &Expr) -> Result<Expr, Error> {
    if evaluating() {
        c.pow(a, b)
    } else {
        c.pow_unevaluated(a, b)
    }
}

/// `-e`: numbers and the infinities negate even unevaluated, as their
/// `__neg__` methods do; anything else is `Mul(-1, e)`.
pub(crate) fn op_neg(c: &Context, e: &Expr) -> Result<Expr, Error> {
    let numeric = matches!(
        e.node(),
        Node::Number(_)
            | Node::Special(
                Special::Infinity
                    | Special::NegativeInfinity
                    | Special::NaN
                    | Special::ComplexInfinity
            )
    );
    if evaluating() || numeric {
        c.neg(e)
    } else {
        // Expr.__neg__ uses Mul._from_args, not the cached constructor.
        c.mul_unevaluated(vec![c.integer(-1), e.clone()])
    }
}

/// SymPy's `call_highest_priority`: an operand of a user class with a
/// higher `_op_priority` than the other (10, `Expr`'s, for a bela
/// expression) handles the operation with its own method
/// (`other.__radd__(self)` for `self.__add__(other)`).
pub(crate) fn defer_to_priority<'py>(
    lhs: &Expr,
    other: &Bound<'py, PyAny>,
    reflected: bool,
    name: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = other.py();
    let priority = |o: &Bound<'py, PyAny>| -> f64 {
        o.getattr("_op_priority")
            .and_then(|p| p.extract::<f64>())
            .unwrap_or(10.0)
    };
    let theirs = priority(other);
    if theirs <= 10.0 {
        return Ok(None);
    }
    let lhs_obj = Out(lhs.clone()).into_pyobject(py)?;
    let ours = if matches!(
        lhs.node(),
        Node::Opaque(..)
            | Node::Compound(
                bela_core::Compound::Ext(bela_core::ext::ExtHead {
                    family: bela_core::ext::families::UNITS,
                    ..
                }),
                _
            )
    ) {
        priority(&lhs_obj)
    } else {
        10.0
    };
    if theirs <= ours {
        return Ok(None);
    }
    let method = if reflected {
        format!("__{name}__")
    } else {
        format!("__r{name}__")
    };
    // The native method (Expr's) computes the operation here.
    let Ok(own) = other.get_type().getattr(method.as_str()) else {
        return Ok(None);
    };
    if own.is(&py.get_type::<PyExpr>().getattr(method.as_str())?) {
        return Ok(None);
    }
    other.call_method1(method.as_str(), (lhs_obj,)).map(Some)
}

/// Whether `lhs` is of a user class with a higher `_op_priority` than
/// `other` that defines the operator `__{name}__` (`__r{name}__` when
/// `reflected`) itself. Python reaches
/// the native operator with such an `lhs` only when the class's own method
/// declined (returned `NotImplemented`) and Python tries `other`'s
/// reflected one, which shares the native slot: `other` then defers back
/// to `lhs` (SymPy's `call_highest_priority`), so the operation is not
/// supported.
pub(crate) fn overridden(
    lhs: &Expr,
    other: &Bound<'_, PyAny>,
    name: &str,
    reflected: bool,
) -> PyResult<bool> {
    let py = other.py();
    let priority = |o: &Bound<'_, PyAny>| -> f64 {
        o.getattr("_op_priority")
            .and_then(|p| p.extract::<f64>())
            .unwrap_or(10.0)
    };
    let lhs_obj = Out(lhs.clone()).into_pyobject(py)?;
    if priority(&lhs_obj) <= priority(other) {
        return Ok(false);
    }
    let method = if reflected {
        format!("__r{name}__")
    } else {
        format!("__{name}__")
    };
    let own = lhs_obj.get_type().getattr(method.as_str())?;
    let native = py.get_type::<PyExpr>().getattr(method.as_str())?;
    if own.is(&native) {
        return Ok(false);
    }
    // The class's own method calling the native one explicitly
    // (`Number.__mul__(self, other)`, as PyTorch's `int_oo` does) reaches
    // it the same way; SymPy's `Expr.__mul__` then computes the product.
    // Then that method is the running Python frame.
    Ok(!running(&own)?)
}

/// Whether the innermost running Python frame is (a layer of) the
/// function `f`, as unwrapped through `__wrapped__` (decorators such as
/// `_sympifyit` wrap it).
fn running(f: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = f.py();
    let Some(frame) = crate::frames::running_frame(py) else {
        return Ok(false);
    };
    let code = frame.getattr(pyo3::intern!(py, "f_code"))?;
    let mut f = f.clone();
    for _ in 0..8 {
        if f.getattr(pyo3::intern!(py, "__code__"))
            .is_ok_and(|c| c.is(&code))
        {
            return Ok(true);
        }
        match f.getattr(pyo3::intern!(py, "__wrapped__")) {
            Ok(inner) => f = inner,
            Err(_) => return Ok(false),
        }
    }
    Ok(false)
}

/// SymPy's `sympify_return([('other', 'Expr')], NotImplemented)` for an
/// operand [`convert`] doesn't take: `_sympify(other)` (the number types of
/// mpmath, gmpy2 and numpy, `Fraction`, `Decimal`, an object with
/// `_sympy_`), if that is an `Expr`; None (`NotImplemented`) otherwise.
pub(crate) fn sympify_operand(other: &Bound<'_, PyAny>) -> PyResult<Option<Expr>> {
    use pyo3::types::{PyDict, PyList, PySet, PyString, PyTuple};
    let py = other.py();
    // Never an Expr: answer without the converter lookup.
    if other.is_none()
        || other.is_instance_of::<PyString>()
        || other.is_instance_of::<PyList>()
        || other.is_instance_of::<PyTuple>()
        || other.is_instance_of::<PyDict>()
        || other.is_instance_of::<PySet>()
        || other.is_instance_of::<PyExpr>()
        // `sympify_return` leaves an object with an `_op_priority` (a
        // mutable matrix) as it is, so it handles the operation itself.
        || other.has_attr(pyo3::intern!(py, "_op_priority"))?
    {
        return Ok(None);
    }
    match core::sympify::sympify_strict(other) {
        Ok(v) if v.is_instance(&core::classes::expr(py)?)? => {
            Ok(v.cast::<PyExpr>().ok().map(|e| e.get().inner.clone()))
        }
        Ok(_) => Ok(None),
        Err(e) if core::sympify::is_sympify_error(py, &e)? => Ok(None),
        Err(e) => Err(e),
    }
}

/// Apply a binary operation, returning `NotImplemented` for foreign types.
/// The `p`/`q` slot of an instance of a user subclass of `Rational` (kept
/// in its instance dict), or None.
pub(crate) fn opaque_slot<'py>(
    slf: &Bound<'py, PyExpr>,
    name: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    if !matches!(slf.get().inner.node(), Node::Opaque(..)) {
        return Ok(None);
    }
    let Ok(d) = slf.getattr(pyo3::intern!(slf.py(), "__dict__")) else {
        return Ok(None);
    };
    d.get_item(name).map(Some).or(Ok(None))
}

/// Sets the `p`/`q` slot of an instance of a user subclass of `Rational`
/// (`obj = Expr.__new__(cls); obj.p = 1`); a native number is immutable.
pub(crate) fn set_opaque_slot(
    slf: &Bound<'_, PyExpr>,
    name: &str,
    value: Option<Bound<'_, PyAny>>,
) -> PyResult<()> {
    let py = slf.py();
    let dict = matches!(slf.get().inner.node(), Node::Opaque(..))
        .then(|| slf.getattr(pyo3::intern!(py, "__dict__")).ok())
        .flatten();
    let Some(d) = dict else {
        return Err(pyo3::exceptions::PyAttributeError::new_err(format!(
            "attribute '{name}' of '{}' objects is not writable",
            slf.get_type().name()?
        )));
    };
    match value {
        Some(v) => d.set_item(name, v),
        None => d.del_item(name),
    }
}

/// An instance of a user subclass of `Rational` given a value by setting
/// `p` (and `q`), as the number it stands for: SymPy's arithmetic reads
/// `other.p` and `other.q` (`Integer.__mul__`, `Mul.flatten`'s numeric
/// coefficient), so `x*obj` is `x` times that number.
pub(crate) fn number_subclass_value(
    rhs: &Expr,
    other: &Bound<'_, PyAny>,
) -> PyResult<Option<Expr>> {
    static RATIONAL: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    if !matches!(rhs.node(), Node::Opaque(..)) {
        return Ok(None);
    }
    let py = other.py();
    let rational = core::core_attr(py, &RATIONAL, "numbers", "Rational")?;
    if !other.is_instance(&rational)? {
        return Ok(None);
    }
    let (Ok(p), Ok(q)) = (other.getattr("p"), other.getattr("q")) else {
        return Ok(None);
    };
    let (Ok(p), Ok(q)) = (
        p.extract::<num_bigint::BigInt>(),
        q.extract::<num_bigint::BigInt>(),
    ) else {
        return Ok(None);
    };
    if q == num_bigint::BigInt::from(0) {
        return Ok(None);
    }
    ctx().rational(p, q).map(Some).map_err(err)
}

pub(crate) fn binop<'py>(
    lhs: &Expr,
    other: &Bound<'py, PyAny>,
    reflected: bool,
    name: &str,
    f: impl FnOnce(&Context, &Expr, &Expr) -> Result<Expr, Error>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = other.py();
    // `NaN.__add__`, `__sub__`, `__mul__` and `__truediv__` (`_sympifyit`)
    // return nan for an object with an `_op_priority` (a matrix) and for
    // anything strict sympify accepts (a set, a tuple), even when not
    // evaluating.
    if !reflected
        && matches!(lhs.node(), Node::Special(Special::NaN))
        && matches!(name, "add" | "sub" | "mul" | "truediv")
    {
        if other.has_attr(pyo3::intern!(py, "_op_priority"))? {
            return Out(lhs.clone()).into_pyobject(py);
        }
        return match core::sympify::sympify_strict(other) {
            Ok(_) => Out(lhs.clone()).into_pyobject(py),
            Err(e) if core::sympify::is_sympify_error(py, &e)? => {
                Ok(py.NotImplemented().into_bound(py))
            }
            Err(e) => Err(e),
        };
    }
    // Integer's evaluated add/mul accept Python int subclasses before
    // sympification (notably bool, unlike symbolic BooleanAtom).
    if evaluating()
        && matches!(lhs.node(), Node::Number(Number::Integer(_)))
        && other.is_instance_of::<pyo3::types::PyBool>()
        && matches!(name, "add" | "mul")
    {
        let rhs = ctx().integer(if other.is_truthy()? { 1 } else { 0 });
        return Out(f(ctx(), lhs, &rhs).map_err(err)?).into_pyobject(py);
    }
    let rhs = match convert(other)? {
        Some(rhs) => rhs,
        None => match sympify_operand(other)? {
            Some(rhs) => rhs,
            None => return Ok(py.NotImplemented().into_bound(py)),
        },
    };
    // A sequence (`_op_priority` 15) handles the operation itself.
    let seq = matches!(
        rhs.node(),
        Node::Compound(bela_core::Compound::Ext(h), _) if h.family == bela_core::ext::families::SERIES
    );
    // `Float.__add__` (`__sub__`, `__mul__`) and the infinities' operators
    // compute with any `Number` themselves, a user subclass's too, before
    // `Expr`'s `call_highest_priority` could defer to it.
    let number_handles = !reflected
        && evaluating()
        && matches!(name, "add" | "sub" | "mul")
        && matches!(rhs.node(), Node::Opaque(c, _) if c.is_number_class())
        && (matches!(lhs.as_number(), Some(Number::Float(_)))
            || matches!(
                lhs.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity)
            ));
    if !number_handles && matches!(rhs.node(), Node::Opaque(..))
        || (bela_core::calculus::accumbounds::is_accum(&rhs)
            && !(!reflected && matches!(lhs.node(), Node::Special(Special::NaN))))
        || bela_core::set_node::is_setexpr(&rhs)
        || (!bela_matrices::is_matrix(lhs) && bela_matrices::expressions::is_explicit(&rhs))
        || seq
        || matches!(
            rhs.node(),
            Node::Compound(
                bela_core::Compound::Ext(bela_core::ext::ExtHead {
                    family: bela_core::ext::families::TENS | bela_core::ext::families::UNITS,
                    ..
                }) | bela_core::Compound::Poly
                    | bela_core::Compound::PurePoly,
                _
            )
        )
    {
        if let Some(r) = defer_to_priority(lhs, other, reflected, name)? {
            return Ok(r);
        }
    }
    if matches!(lhs.node(), Node::Opaque(..)) && overridden(lhs, other, name, reflected)? {
        return Ok(py.NotImplemented().into_bound(py));
    }
    let rhs = number_subclass_value(&rhs, other)?.unwrap_or(rhs);
    let lhs = &match lhs.node() {
        Node::Opaque(..) => {
            let obj = Out(lhs.clone()).into_pyobject(py)?;
            number_subclass_value(lhs, &obj)?.unwrap_or_else(|| lhs.clone())
        }
        _ => lhs.clone(),
    };
    if let Some(r) = matrices::binop(py, lhs, &rhs, reflected, name)? {
        return Ok(r);
    }
    // Arithmetic is only for expressions: an instance of a user class that
    // is not an Expr leaves it to the other operand (SymPy's
    // `sympify_return([('other', 'Expr')], NotImplemented)`).
    let non_expr =
        |e: &Expr| matches!(e.node(), Node::Opaque(c, _) if !c.is_expr()) || is_native_non_expr(e);
    // Expr's operators don't take sets either (SymPy's `sympify_return`).
    if non_expr(lhs)
        || non_expr(&rhs)
        || bela_core::set_node::is_set(lhs)
        || bela_core::set_node::is_set(&rhs)
    {
        return Ok(py.NotImplemented().into_bound(py));
    }
    // `Rational.__radd__ = __add__` (`__rmul__` too) and the same for the
    // infinities, whose `__rsub__` is `(-self) + other`: the number first,
    // which shows when unevaluated.
    let self_first = reflected
        && matches!(
            lhs.node(),
            Node::Number(Number::Integer(_) | Number::Rational(_))
                | Node::Special(Special::Infinity | Special::NegativeInfinity)
        );
    if self_first && name == "sub" && matches!(lhs.node(), Node::Special(_)) {
        let c = ctx();
        let neg = op_neg(c, lhs).map_err(err)?;
        return Out(op_add(c, &neg, &rhs).map_err(err)?).into_pyobject(py);
    }
    let (a, b) = if reflected && !(self_first && (name == "add" || name == "mul")) {
        (&rhs, lhs)
    } else {
        (lhs, &rhs)
    };
    // Vectors and dyadics: SymPy's operator methods of `BasisDependent`.
    let vector_op = bela_vector::basis::arith::Op::from_name(name)
        .filter(|_| bela_vector::family(a).is_some() || bela_vector::family(b).is_some());
    // Float has no `__radd__`/`__rsub__`: `0 + Float(0.0)` is
    // `Expr.__radd__`, `Add(0, 0.0)`, keeping the Float (not `Float._new`'s
    // integer 0).
    let float_reflected = reflected
        && matches!(name, "add" | "sub")
        && matches!(lhs.as_number(), Some(Number::Float(_)))
        && evaluating();
    let r = match vector_op {
        Some(op) => ctx().vec_py_op(op, a, b),
        None if float_reflected && name == "add" => ctx().add([a.clone(), b.clone()]),
        None if float_reflected => op_neg(ctx(), b).and_then(|nb| ctx().add([a.clone(), nb])),
        None => f(ctx(), a, b),
    };
    if name == "pow" && pow_is_none(&r, a, b) {
        return Ok(py.None().into_bound(py));
    }
    let r = r.map_err(err)?;
    // A sum, product or power the operator built: SymPy's cached
    // `AssocOp.__new__` (`Pow.__new__`) makes a new object after
    // `clear_cache()`. An operand handed back stays the same object.
    let obj =
        if matches!(r.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_)) && r != *a && r != *b {
            wrappers::constructed(py, r)?
        } else {
            Out(r).into_pyobject(py)?
        };
    core::basic::postprocess_deep(obj.into_any())
}

/// Whether `Pow(a, b)` is None in SymPy: a quantum constructor
/// postprocessor of the power itself returned None (see
/// `bela_physics::quantum::transforms::POW_IS_NONE`).
pub(crate) fn pow_is_none(r: &Result<Expr, Error>, a: &Expr, b: &Expr) -> bool {
    use bela_physics::quantum::transforms::POW_IS_NONE;
    use bela_physics::quantum::transforms::postprocesses_pow;
    if !(postprocesses_pow(a) || postprocesses_pow(b)) {
        return false;
    }
    match r {
        Err(Error::Type(m)) => m == POW_IS_NONE,
        // The evaluated power defers the postprocessor's error.
        Ok(_) => match bela_core::take_deferred_error() {
            Some(Error::Type(m)) if m == POW_IS_NONE => true,
            Some(e) => {
                bela_core::defer_error(e);
                false
            }
            None => false,
        },
        Err(_) => false,
    }
}

/// Whether a built-in node is a SymPy `Basic` that is not an `Expr`
/// (relationals and logic functions, `Tuple`, `ExprCondPair`, `Str`,
/// `true`/`false`), which SymPy's arithmetic operators reject.
pub(crate) fn is_native_non_expr(e: &Expr) -> bool {
    match e.node() {
        Node::Compound(k, _) => {
            k.is_boolean()
                || matches!(
                    *k,
                    bela_core::Compound::Tuple
                        | bela_core::Compound::TupleArg
                        | bela_core::Compound::ExprCondPair
                        | bela_core::Compound::Poly
                        | bela_core::Compound::PurePoly
                        | bela_core::Compound::Ordinal
                        | bela_core::Compound::OrdinalZero
                        | bela_core::Compound::OrdinalOmega
                        | bela_core::Compound::OmegaPower
                        | bela_core::Compound::Ext(bela_core::ext::ExtHead {
                            family: bela_core::ext::families::CONTROL,
                            ..
                        })
                        | bela_physics::units::head::DIMENSION_SYSTEM
                )
                || matches!(k, bela_core::Compound::Ext(h) if h.has(bela_core::ext::flags::BASIC))
                || (k.is_vector() && !k.is_vector_expr())
        }
        Node::Str(_) => true,
        Node::Special(s) => s.is_boolean(),
        _ => false,
    }
}
