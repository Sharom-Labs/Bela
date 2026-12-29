//! The Python classes and objects of `sympy_bela.core` (and the printers) that
//! the bindings test against or call, each looked up once.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

use super::core_attr;

/// `pub(crate) fn name(py)`: `sympy_bela.core.<module>.<attr>`, cached.
macro_rules! core_objects {
    ($($fn:ident = $module:literal . $name:literal;)*) => {$(
        pub(crate) fn $fn(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
            static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
            core_attr(py, &CELL, $module, $name)
        }
    )*};
}

core_objects! {
    basic = "basic"."Basic";
    atom = "basic"."Atom";
    expr = "expr"."Expr";
    atomic_expr = "expr"."AtomicExpr";
    boolean = "_boolalg"."Boolean";
    symbol = "symbol"."Symbol";
    number = "numbers"."Number";
    number_symbol = "numbers"."NumberSymbol";
    float = "numbers"."Float";
    integer = "numbers"."Integer";
    rational = "numbers"."Rational";
    as_int = "intfunc"."_as_int";
    precision_exhausted = "evalf"."PrecisionExhausted";
    add = "add"."Add";
    tuple = "containers"."Tuple";
    dict_ = "containers"."Dict";
    mul = "mul"."Mul";
    pow = "power"."Pow";
    assoc_op = "operations"."AssocOp";
    lattice_op = "operations"."LatticeOp";
    function = "function"."Function";
    function_class = "function"."FunctionClass";
    defined_function = "function"."DefinedFunction";
    undefined_function = "function"."UndefinedFunction";
    applied_undef = "function"."AppliedUndef";
    undefined_sage_helper = "function"."_current_sage_helper";
    derivative = "function"."Derivative";
    subs = "function"."Subs";
    singleton = "singleton"."S";
}

/// An attribute of a module outside `sympy_bela.core`, cached.
macro_rules! module_objects {
    ($($fn:ident = $module:literal . $name:literal;)*) => {$(
        pub(crate) fn $fn(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
            static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
            CELL.get_or_try_init(py, || {
                Ok::<_, PyErr>(py.import($module)?.getattr($name)?.unbind())
            })
            .map(|o| o.bind(py).clone())
        }
    )*};
}

module_objects! {
    no_convergence = "mpmath.libmp.libhyper"."NoConvergence";
    str_printer = "sympy_bela.printing.str"."StrPrinter";
    finite_set = "sympy_bela.sets"."FiniteSet";
    repr_printer = "sympy_bela.printing.repr"."ReprPrinter";
    abc_mapping = "collections.abc"."Mapping";
    numbers_integral = "numbers"."Integral";
    exp = "sympy_bela.functions.elementary.exponential"."exp";
    log = "sympy_bela.functions.elementary.exponential"."log";
    deprecation_warning = "sympy_bela.utilities.exceptions"."sympy_deprecation_warning";
    py_abs = "builtins"."abs";
    py_property = "builtins"."property";
    math_log10 = "math"."log10";
    math_log = "math"."log";
    math_ceil = "math"."ceil";
    matrix_base = "sympy_bela.matrices.matrixbase"."MatrixBase";
    matrix_expr = "sympy_bela.matrices.expressions"."MatrixExpr";
    ndim_array = "sympy_bela.tensor.array"."NDimArray";
}

/// `S.<name>`: the numbers and constants built natively (their objects
/// are the singletons), anything else looked up on `S`.
pub(crate) fn s<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    match super::singleton::native(py, name)? {
        Some(v) => Ok(v),
        None => singleton(py)?.getattr(name),
    }
}

/// The truth of the class attribute `name` (`is_Number`, ...) of the
/// class a node comes back as, without building its object.
pub(crate) fn truthy_class_attr(py: Python<'_>, e: &bela_core::Expr, name: &str) -> PyResult<bool> {
    crate::wrappers::class_of(py, e).getattr(name)?.is_truthy()
}
