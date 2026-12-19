//! constructors adapter support.

use crate::*;

/// `Tuple(*args)`.
#[pyfunction]
pub(crate) fn make_tuple(args: &Bound<'_, PyAny>) -> PyResult<Out> {
    ctx().tuple(&exprs(args)?).map(Out).map_err(err)
}

pub(crate) fn apply(f: Func, args: &[Expr]) -> PyResult<Out> {
    ctx().func(f, args).map(Out).map_err(err)
}

/// The key of a symbol made by `Context::symbol_subclass_keyed`, else None.
#[pyfunction]
pub(crate) fn _symbol_subclass_key(e: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    Ok(match require(e)?.node() {
        Node::Symbol(s) => s.subclass_key().cloned().map(Out),
        _ => None,
    })
}

/// SymPy's `Str(name)`.
#[pyfunction]
pub(crate) fn _str_atom(name: &str) -> Out {
    Out(ctx().str_atom(name))
}

/// Convert an int, float or Expr to an Expr.
#[pyfunction]
pub(crate) fn sympify(value: &Bound<'_, PyAny>) -> PyResult<Out> {
    require(value).map(Out)
}

#[pyfunction]
#[pyo3(name = "Integer")]
pub(crate) fn integer(value: BigInt) -> Out {
    Out(ctx().integer(integer_from_py(value)))
}

#[pyfunction]
#[pyo3(name = "Rational")]
pub(crate) fn rational(p: BigInt, q: BigInt) -> PyResult<Out> {
    ctx()
        .rational(integer_from_py(p), integer_from_py(q))
        .map(Out)
        .map_err(err)
}

#[pyfunction]
#[pyo3(name = "Float")]
pub(crate) fn float(value: f64) -> Out {
    Out(ctx().float(value))
}

/// Whether `name` is a relational or logic class bela builds natively.
pub(crate) fn is_logic_class(name: &str) -> bool {
    bela_core::logic_kind(name).is_some()
}

/// A relational or logic function by class name: `logic("And", [x, y])`,
/// evaluated as its SymPy class does, or built as given.
#[pyfunction]
#[pyo3(signature = (name, args, evaluate=true))]
pub(crate) fn logic(name: &str, args: &Bound<'_, PyAny>, evaluate: bool) -> PyResult<Out> {
    logic_of(name, exprs(args)?, evaluate)
}

/// [`logic`] of the arguments `args` (`Context::logic_new`).
pub(crate) fn logic_of(name: &str, args: Vec<Expr>, evaluate: bool) -> PyResult<Out> {
    ctx().logic_new(name, args, evaluate).map(Out).map_err(err)
}

/// SymPy's `_unevaluated_Add(*args)` and `_unevaluated_Mul(*args)`.
#[pyfunction]
pub(crate) fn unevaluated_add(args: &Bound<'_, PyAny>) -> PyResult<Out> {
    Ok(Out(ctx().unevaluated_add(exprs(args)?)))
}

#[pyfunction]
pub(crate) fn unevaluated_mul(args: &Bound<'_, PyAny>) -> PyResult<Out> {
    Ok(Out(ctx().unevaluated_mul(exprs(args)?)))
}

/// Sum of an iterable of expressions; with expressions as the arguments,
/// SymPy's `add(*args, evaluate=True)`.
#[pyfunction]
#[pyo3(signature = (*args, evaluate=true))]
pub(crate) fn add(args: &Bound<'_, PyTuple>, evaluate: bool) -> PyResult<Out> {
    matrices::assoc(args, evaluate, false)
}

/// Product of an iterable of expressions; with expressions as the
/// arguments, SymPy's `mul(*args, evaluate=True)`.
#[pyfunction]
#[pyo3(signature = (*args, evaluate=true))]
pub(crate) fn mul(args: &Bound<'_, PyTuple>, evaluate: bool) -> PyResult<Out> {
    matrices::assoc(args, evaluate, true)
}

#[pyfunction]
pub(crate) fn pow(base: &Bound<'_, PyAny>, exp: &Bound<'_, PyAny>) -> PyResult<Out> {
    ctx()
        .pow(&require(base)?, &require(exp)?)
        .map(Out)
        .map_err(err)
}

/// Build without evaluating, as SymPy's `evaluate=False`: `kind` is "Add",
/// "Mul", "Pow" or a built-in function's name.
#[pyfunction]
pub(crate) fn raw(kind: &str, args: &Bound<'_, PyAny>) -> PyResult<Out> {
    raw_of(kind, exprs(args)?)
}

/// [`raw`] of the arguments `args`.
pub(crate) fn raw_of(kind: &str, args: Vec<Expr>) -> PyResult<Out> {
    let c = ctx();
    let r = match kind {
        "Add" => c.add_unevaluated(args),
        "Mul" => c.mul_unevaluated(args),
        "Pow" => match &args[..] {
            [b, e] => c.pow_unevaluated(b, e),
            _ => return Err(PyTypeError::new_err("Pow takes 2 arguments")),
        },
        "ExprCondPair" => match &args[..] {
            [e, cond] => c.expr_cond_pair_new(e, cond),
            _ => return Err(PyTypeError::new_err("ExprCondPair takes 2 arguments")),
        },
        _ => {
            let f = Func::from_name(kind)
                .ok_or_else(|| PyValueError::new_err(format!("unknown function {kind:?}")))?;
            c.func_unevaluated(f, &args)
        }
    };
    r.map(Out).map_err(err)
}

/// Apply a built-in function by its SymPy name, e.g. `func("sin", [x])`.
#[pyfunction]
pub(crate) fn func(name: &str, args: &Bound<'_, PyAny>) -> PyResult<Out> {
    let f = Func::from_name(name)
        .ok_or_else(|| PyValueError::new_err(format!("unknown function {name:?}")))?;
    apply(f, &exprs(args)?)
}
