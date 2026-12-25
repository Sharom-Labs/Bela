//! Engine errors as the Python exceptions SymPy raises.
//!
//! The class and message come from the shared table
//! (`bela_native::core_exception`), which the C API reports too; this
//! module only maps a class name to its Python class. The few errors that
//! carry an object (a host exception, a key expression, a chained
//! `SyntaxError`) or a version-dependent class are raised by [`err`]
//! itself.

use bela_core::Error;
use pyo3::exceptions::{
    PyAssertionError, PyAttributeError, PyIndexError, PyKeyError, PyMemoryError,
    PyNotImplementedError, PyOverflowError, PyRecursionError, PyRuntimeError, PyStopIteration,
    PyTypeError, PyUnboundLocalError, PyValueError, PyZeroDivisionError,
};
use pyo3::prelude::*;

use crate::polys::errors as perr;
use crate::{
    CoercionFailed, DomainError, ExactQuotientFailed, GeneratorsError, GeneratorsNeeded,
    MultivariatePolynomialError, NotAlgebraic, NotInvertible, Out, PoleError, PolynomialError,
    RefinementFailed, cpython_messages, error_messages, foreign_errors,
};

/// `cls(*args)` for the class `name` of Python module `module`.
fn imported(module: &str, name: &str, msg: &str, empty_call: bool) -> PyErr {
    crate::host_attach(|py| {
        let made = py
            .import(module)
            .and_then(|m| m.getattr(name))
            .and_then(|c| {
                if empty_call && msg.is_empty() {
                    c.call0()
                } else {
                    c.call1((msg,))
                }
            });
        match made {
            Ok(exc) => PyErr::from_value(exc),
            Err(e) => e,
        }
    })
}

/// SymPy's `InconsistentAssumptions(kb, fact, value)` from the engine's
/// legacy deduction text (`{\n\tfact: value,...}, fact=value`): the
/// knowledge base as a `StdFactKB` holding the facts known when the
/// contradiction was found, the fact name and its told value, so the
/// source `__str__` (`kb, fact, value = self.args`) reads them. Any other
/// text keeps its one argument.
fn inconsistent_assumptions(msg: &str) -> PyErr {
    let parsed = msg.strip_prefix("{").and_then(|rest| {
        let (body, tail) = rest.rsplit_once("}, ")?;
        let (fact, value) = tail.split_once('=')?;
        let value = match value {
            "True" => true,
            "False" => false,
            _ => return None,
        };
        let mut known = Vec::new();
        for line in body.split(",\n").map(str::trim).filter(|l| !l.is_empty()) {
            let (k, v) = line.split_once(": ")?;
            known.push((k.to_string(), v == "True"));
        }
        Some((known, fact.to_string(), value))
    });
    let Some((known, fact, value)) = parsed else {
        return imported(
            "sympy_bela.core.facts",
            "InconsistentAssumptions",
            msg,
            false,
        );
    };
    crate::host_attach(|py| {
        let made = (|| -> PyResult<Bound<'_, PyAny>> {
            let facts = py.import("sympy_bela.core.facts")?;
            let kb_class = facts.getattr("StdFactKB")?;
            let kb = kb_class.call_method1("__new__", (&kb_class,))?;
            let items = pyo3::types::PyDict::new(py);
            for (k, v) in known {
                items.set_item(k, v)?;
            }
            py.import("builtins")?
                .getattr("dict")?
                .call_method1("update", (&kb, items))?;
            facts
                .getattr("InconsistentAssumptions")?
                .call1((kb, fact, value))
        })();
        match made {
            Ok(exc) => PyErr::from_value(exc),
            Err(e) => e,
        }
    })
}

/// SymPy's `ArgumentIndexError(function, argindex)` of the engine's
/// message (`ARGUMENT_INDEX_ERROR`, the index, ` for Function `, the
/// function): the exception's text is the message.
fn argument_index_error(msg: &str) -> PyErr {
    let rest = msg
        .strip_prefix(bela_core::ARGUMENT_INDEX_ERROR)
        .unwrap_or(msg);
    let (index, function) = rest.split_once(" for Function ").unwrap_or((rest, ""));
    crate::host_attach(|py| {
        let made = py
            .import("sympy_bela.core.function")
            .and_then(|m| m.getattr("ArgumentIndexError"))
            .and_then(|c| match index.parse::<i64>() {
                Ok(i) => c.call1((function, i)),
                Err(_) => c.call1((function, index)),
            });
        match made {
            Ok(exc) => PyErr::from_value(exc),
            Err(e) => e,
        }
    })
}

/// The Python exception of SymPy's (or Python's) class `class`.
pub(crate) fn raise(class: &str, msg: String) -> PyErr {
    match class {
        "TypeError" => PyTypeError::new_err(msg),
        "ValueError" => PyValueError::new_err(msg),
        "IndexError" => PyIndexError::new_err(msg),
        "KeyError" => PyKeyError::new_err(msg),
        "AttributeError" => PyAttributeError::new_err(msg),
        "StopIteration" => PyStopIteration::new_err(msg),
        "RuntimeError" => PyRuntimeError::new_err(msg),
        "RecursionError" => PyRecursionError::new_err(msg),
        "ImportError" => pyo3::exceptions::PyImportError::new_err(msg),
        "AssertionError" => PyAssertionError::new_err(msg),
        "OverflowError" => PyOverflowError::new_err(msg),
        "NameError" => pyo3::exceptions::PyNameError::new_err(msg),
        "UnboundLocalError" => PyUnboundLocalError::new_err(msg),
        "ZeroDivisionError" => PyZeroDivisionError::new_err(msg),
        "NotImplementedError" => PyNotImplementedError::new_err(msg),
        "ArgumentIndexError" => argument_index_error(&msg),
        "PoleError" => PoleError::new_err(msg),
        "NameConflict" => crate::NameConflict::new_err(msg),
        "PolynomialError" => PolynomialError::new_err(msg),
        "ExactQuotientFailed" => ExactQuotientFailed::new_err(msg),
        "CoercionFailed" => CoercionFailed::new_err(msg),
        "GeneratorsNeeded" => GeneratorsNeeded::new_err(msg),
        "GeneratorsError" => GeneratorsError::new_err(msg),
        "MultivariatePolynomialError" => MultivariatePolynomialError::new_err(msg),
        "DomainError" => DomainError::new_err(msg),
        "NotInvertible" => NotInvertible::new_err(msg),
        "NotAlgebraic" => NotAlgebraic::new_err(msg),
        "RefinementFailed" => RefinementFailed::new_err(msg),
        "UnificationFailed" => perr::UnificationFailed::new_err(msg),
        "PolynomialDivisionFailed" => perr::PolynomialDivisionFailed::new_err(msg),
        "HeuristicGCDFailed" => perr::HeuristicGCDFailed::new_err(msg),
        "HomomorphismFailed" => perr::HomomorphismFailed::new_err(msg),
        "EvaluationFailed" => perr::EvaluationFailed::new_err(msg),
        "ExtraneousFactors" => perr::ExtraneousFactors::new_err(msg),
        "NotReversible" => perr::NotReversible::new_err(msg),
        "UnsolvableFactorError" => imported("sympy_bela.polys", class, &msg, false),
        "OptionError" => crate::OptionError::new_err(msg),
        "FlagError" => perr::FlagError::new_err(msg),
        "PolificationFailed" => perr::PolificationFailed::new_err(msg),
        "DMNonSquareMatrixError"
        | "DMShapeError"
        | "DMBadInputError"
        | "DMDomainError"
        | "DMNotAField"
        | "DMFormatError"
        | "DMNonInvertibleMatrixError"
        | "DMRankError"
        | "DMValueError" => imported("sympy_bela.polys.matrices.exceptions", class, &msg, false),
        "ComputationFailed" => imported("sympy_bela.polys", "_computation_failed", &msg, false),
        "ShapeError"
        | "NonSquareMatrixError"
        | "NonInvertibleMatrixError"
        | "NonPositiveDefiniteMatrixError"
        | "MatrixError" => imported("sympy_bela.matrices.exceptions", class, &msg, true),
        "NoConvergence" => crate::host_attach(|py| {
            match crate::core::classes::no_convergence(py).and_then(|cls| cls.call1((msg,))) {
                Ok(error) => PyErr::from_value(error),
                Err(error) => error,
            }
        }),
        "PrecisionExhausted" => crate::host_attach(|py| {
            match crate::core::classes::precision_exhausted(py).and_then(|cls| cls.call1((msg,))) {
                Ok(error) => PyErr::from_value(error),
                Err(error) => error,
            }
        }),
        "GeometryError" => imported("sympy_bela.geometry.exceptions", class, &msg, false),
        "Undecidable" => imported("sympy_bela.utilities.misc", class, &msg, false),
        "InconsistentAssumptions" => inconsistent_assumptions(&msg),
        "QuantumError" | "HilbertSpaceError" => {
            imported("sympy_bela.physics.quantum.hilbert", class, &msg, false)
        }
        "PrintMethodNotImplementedError" | "AssignmentError" => {
            imported("sympy_bela.printing.codeprinter", class, &msg, false)
        }
        "NonlinearError" => imported("sympy_bela.solvers.solveset", class, &msg, false),
        "UnhandledInput" => imported("sympy_bela.logic.algorithms.lra_theory", class, &msg, false),
        "BadSignatureError" | "BadArgumentsError" => {
            imported("sympy_bela.lambda_function", class, &msg, false)
        }
        "IntegralTransformError" => imported(
            "sympy_bela.integrals.transforms",
            "_transform_error",
            &msg,
            false,
        ),
        "_CoeffExpValueError" => imported("sympy_bela.integrals.meijerint", class, &msg, false),
        "IndexException" | "IndexConformanceException" => crate::tensor::error_of(class, msg),
        "SympifyError" => {
            crate::host_attach(|py| crate::core::sympify::sympify_error(py, msg, None))
        }
        _ => cpython_messages::value_error(msg),
    }
}

/// An engine error as the exception SymPy raises (an error deferred earlier
/// in the same computation first).
pub(crate) fn err(e: Error) -> PyErr {
    let e = bela_core::take_pending_error().unwrap_or(e);
    match e {
        // An engine quantum exception: its SymPy class.
        Error::Foreign(_) if bela_physics::quantum::q_exception(&e).is_some() => {
            match bela_native::core_exception(&e) {
                Some((class, msg)) => raise(class, msg),
                None => cpython_messages::value_error(e.to_string()),
            }
        }
        Error::Foreign(error) => foreign_errors::restore(&error),
        Error::Memory => PyMemoryError::new_err(()),
        Error::ShiftOverflow => cpython_messages::shift_overflow(),
        Error::ZeroDivision(ref message) if message.is_empty() => PyZeroDivisionError::new_err(()),
        Error::NotImplemented(ref message) if message.is_empty() => {
            PyNotImplementedError::new_err(())
        }
        Error::NotImplementedObject(inner) => crate::host_attach(|py| {
            let inner = err(*inner);
            PyNotImplementedError::new_err((inner.value(py).clone().unbind(),))
        }),
        Error::RelationalTruth(relation) => error_messages::relational_truth(relation),
        Error::KeyExpr(key) => PyKeyError::new_err((Out(key),)),
        Error::Unpack { expected, got } => crate::host_attach(|py| {
            // CPython 3.14 added the actual length for excess elements.
            let message = if got > expected && py.version_info().minor < 14 {
                format!("too many values to unpack (expected {expected})")
            } else {
                e.to_string()
            };
            PyValueError::new_err(message)
        }),
        Error::SympifyType(kind) => crate::host_attach(|py| {
            crate::core::sympify::sympify_error(
                py,
                format!("cannot sympify object of type <class '{kind}'>"),
                None,
            )
        }),
        Error::SympifyParse {
            source,
            message,
            line,
        } => crate::host_attach(|py| {
            let syntax =
                pyo3::exceptions::PySyntaxError::new_err((message, ("<string>", line, 0, "")));
            crate::core::sympify::sympify_error(
                py,
                format!("could not parse '{source}'"),
                Some(syntax.value(py).clone().into_any()),
            )
        }),
        e => match bela_native::core_exception(&e) {
            Some((class, msg)) => raise(class, msg),
            None => cpython_messages::value_error(e.to_string()),
        },
    }
}

/// The SymPy exception for a polynomial error, from its message's prefix
/// (`"ExactQuotientFailed: ..."`).
pub(crate) fn polynomial_error(msg: &str) -> PyErr {
    err(Error::Polynomial(msg.to_string()))
}
