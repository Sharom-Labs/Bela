//! `sympy.simplify`'s functions as expressions use them: `simplify`,
//! `trigsimp`, `powsimp`, `radsimp`, `collect`, `nsimplify`, ... with
//! SymPy's argument handling over the engine's simplifications. The
//! extension module `sympy_bela._sympy_bela.simplify`, which the modules of
//! `python/sympy_bela/simplify` (`simplify`, `trigsimp`, `powsimp`, `radsimp`,
//! `ratsimp`, `sqrtdenest`, `gammasimp`, `combsimp`) re-export.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

use crate::core::sympify::sympify_value;

/// `sympy_bela._sympy_bela.<name>`: the engine's simplification bindings.
fn r<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    static MODULE: PyOnceLock<Py<PyModule>> = PyOnceLock::new();
    MODULE
        .get_or_try_init(py, || {
            Ok::<_, PyErr>(py.import("sympy_bela._sympy_bela")?.unbind())
        })?
        .bind(py)
        .getattr(name)
}

// `nfloat(expr, n=15, exponent=False, dkeys=False)`: the rational
// numbers of `expr` as Floats of `n` digits (in exponents too with
// `exponent`), through matrices, dicts (their keys too with `dkeys`) and
// other containers.
// Python docstring: SymPy's (see crate::sympy_docs).

// `fraction_expand(expr, **hints)`: `expr.expand(frac=True, **hints)`.

// `numer_expand(expr, **hints)`: the numerator expanded (`numer=True`)
// over the denominator.

// `denom_expand(expr, **hints)`: the numerator over the denominator
// expanded (`denom=True`).

// `sqrt_depth(p)`: the maximum depth of any square root argument.
// Python docstring: SymPy's (see crate::sympy_docs).

/// The nonempty subsets of `range(n)` as 0/1 lists, in SymPy's order.
#[pyfunction]
fn _subsets(n: usize) -> Vec<Vec<i64>> {
    bela_simplify::slim_ca1::subsets(n)
}

/// `_sqrt_numeric_denest(a, b, r, d2)`.
#[pyfunction]
fn _sqrt_numeric_denest<'py>(
    a: &Bound<'py, PyAny>,
    b: &Bound<'py, PyAny>,
    rr: &Bound<'py, PyAny>,
    d2: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    r(a.py(), "_sqrt_numeric_denest")?.call1((
        sympify_value(a)?,
        sympify_value(b)?,
        sympify_value(rr)?,
        sympify_value(d2)?,
    ))
}

/// `_sqrt_match(p)`: `[a, b, r]` with `p = a + b*sqrt(r)`, or `[]`.
#[pyfunction]
fn _sqrt_match<'py>(p: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    r(p.py(), "_sqrt_match")?.call1((sympify_value(p)?,))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(m, "simplify", |m| {
        crate::native::add_functions(
            m,
            &[
                "fraction_expand",
                "numer_expand",
                "denom_expand",
                "sqrt_depth",
            ],
        )?;
        m.setattr("expand_fraction", m.getattr("fraction_expand")?)?;
        m.setattr("expand_numer", m.getattr("numer_expand")?)?;
        m.setattr("expand_denom", m.getattr("denom_expand")?)?;
        crate::native::add_functions(
            m,
            &[
                "_algebraic_number_simplify",
                "_plain_simplify",
                "_split_gcd",
            ],
        )?;
        m.add_function(wrap_pyfunction!(_subsets, m)?)?;
        m.add_function(wrap_pyfunction!(_sqrt_numeric_denest, m)?)?;
        m.add_function(wrap_pyfunction!(_sqrt_match, m)?)?;
        crate::native::add_functions(
            m,
            &[
                "ratsimp",
                "posify",
                "nfloat",
                "exptrigsimp",
                "gammasimp",
                "combsimp",
                "powdenest",
                "logcombine",
                "sqrtdenest",
                "is_algebraic",
                "is_sqrt",
                "signsimp",
                "nc_simplify",
                "besselsimp",
                "kroneckersimp",
                "inversecombine",
                "nthroot",
                "clear_coefficients",
                "hypersimp",
                "hypersimilar",
                "separatevars",
                "radsimp",
                "fraction",
                "numer",
                "denom",
                "rad_rationalize",
                "split_surds",
                "collect_const",
                "collect_sqrt",
                "collect_abs",
                "rcollect",
                "collect",
                "simplify",
                "powsimp",
                "nsimplify",
                "trigsimp",
                "futrig",
                "trigsimp_old",
                "trigsimp_groebner",
            ],
        )?;
        crate::cse::register(m)?;
        crate::cse_diff::register(m)?;
        crate::hyperexpand::register(m)?;
        crate::simplify_helpers::register(m)?;
        crate::epath::register(m)?;
        Ok(())
    })?;
    Ok(())
}
