//! Python AST/token transport for the engine's unevaluated parser policy.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};
use bela_parsing::sympy::unevaluated;

#[pyfunction]
fn _parser_evaluate_false_policy(py: Python<'_>) -> PyResult<Bound<'_, PyTuple>> {
    let operators = PyDict::new(py);
    for (op, constructor) in unevaluated::OPERATORS {
        operators.set_item(op, constructor)?;
    }
    let relations = PyDict::new(py);
    for (op, constructor) in unevaluated::RELATIONAL_OPERATORS {
        relations.set_item(op, constructor)?;
    }
    PyTuple::new(
        py,
        [
            operators.into_any(),
            PyTuple::new(py, unevaluated::FUNCTIONS)?.into_any(),
            relations.into_any(),
        ],
    )
}

#[pyfunction]
fn _parser_validate_parentheses(py: Python<'_>, operators: Vec<String>) -> PyResult<()> {
    unevaluated::validate_parentheses(operators.iter().map(String::as_str)).map_err(|e| {
        let bela_parsing::sympy::Fail::Token(message) = e else {
            unreachable!()
        };
        match PyModule::import(py, "tokenize")
            .and_then(|m| m.getattr("TokenError")?.call1((message,)))
        {
            Ok(value) => PyErr::from_value(value),
            Err(e) => e,
        }
    })
}

#[pyfunction]
fn _parser_check_sympy_text(tokens: Vec<(u8, String)>) -> PyResult<()> {
    bela_parsing::sympy::check_sympy_lexemes(tokens)
        .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))
}

/// `parse_expr(s)` with the default arguments, by the engine's parser:
/// None when Python's parser must run (see
/// `bela_parsing::sympy::parse_expr_standard`), or under `evaluate(False)`.
#[pyfunction]
fn _parse_expr_standard<'py>(s: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Ok(text) = s.cast_exact::<pyo3::types::PyString>() else {
        return Ok(None);
    };
    if !crate::evaluating() {
        return Ok(None);
    }
    let c = bela_core::Context::global();
    let r = bela_parsing::sympy::parse_expr_standard(c, text.to_str()?.trim());
    crate::core::sympify::parse::native_result(s.py(), r)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_parse_expr_standard, m)?)?;
    m.add_function(wrap_pyfunction!(_parser_check_sympy_text, m)?)?;
    m.add_function(wrap_pyfunction!(_parser_evaluate_false_policy, m)?)?;
    m.add_function(wrap_pyfunction!(_parser_validate_parentheses, m)?)?;
    Ok(())
}
