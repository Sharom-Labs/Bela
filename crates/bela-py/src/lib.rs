//! Python bindings, exposed as the `sympy_bela._sympy_bela` extension module.
//!
//! All Python-built expressions live in the global context, as SymPy has no
//! notion of separate contexts.

// This Apple debug target exceeds the linker's 16 MiB compact-unwind
// offset limit. Keep its DWARF unwind data despite the linker note.
#![cfg_attr(
    all(test, target_os = "macos", debug_assertions),
    allow(linker_messages)
)]
// PyO3 signatures (Bound<'py, PyAny> tuples in PyResult<Vec<...>>) are
// long by nature; naming each one would not make the bindings clearer.
#![allow(clippy::type_complexity)]
// Python docstrings are verbatim SymPy reStructuredText, not Rust Markdown;
// empty doc attributes deliberately preserve SymPy's missing docstrings.
#![allow(clippy::doc_lazy_continuation, clippy::empty_docs)]

// Process-local Rust allocations made by the extension. This does not
// replace CPython's own allocator or the allocator in WASM builds.
#[cfg(all(feature = "mimalloc", not(target_family = "wasm")))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod external;
mod foreign_errors;

use crate::attr::AttrExt as _;
use bela_codegen::JacobianMode;
use bela_core::assume::Fact;
use bela_core::function::{FunctionDef, FunctionHead};
use bela_core::hash::ExprMap;
use bela_core::{
    Context, Error, Expr, Func, Integer, Node, Number, Special, diff, eval, subs, traverse,
};
use num_bigint::BigInt;
use pyo3::basic::CompareOp;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};

mod assumptions;
mod attr;
mod boolalg;
mod cpython_complex;
mod cpython_messages;
mod epath;
mod exceptions;
mod frames;
mod hyperexpand;
mod lra;
pub(crate) mod naming;
mod node_state;
mod opaque;
mod panics;
mod parsing;
mod physics;
mod plotting;
mod printing;
mod probability;
mod pyint;
mod rewrite;
mod series;
mod simplify;
mod simplify_helpers;
mod utilities;
mod wrappers;

use wrappers::{Out, new_instance};

mod bindings;
pub use bindings::exception_types::*;
pub(crate) use bindings::*;

fn ctx() -> &'static Context {
    Context::global()
}

pub(crate) use exceptions::{err, polynomial_error};

mod calculus;
mod categories;
mod codegen;
mod combinatorics;
mod concrete;
mod core;
mod cse;
mod cse_diff;
mod diffgeom;
mod error_messages;
mod functions;
mod geometry;
mod holonomic;
mod integrals;
pub(crate) mod matching;
mod matrices;
mod multipledispatch;
mod native;
mod nesting;
mod ntheory;
mod numbers;
mod polymatrix;
mod polys;
mod rootof;
mod sequence;
mod sets;
mod solvers;
mod special_fns;
mod strategies;
mod submodule;
pub(crate) mod sympy_docs;
mod unify;
mod vector;

/// How a thread waits for a parallel region's workers: with the GIL
/// released (a callback a worker makes into Python can take it), running
/// the signal handlers every 20 ms so that Ctrl-C cancels the region and
/// raises `KeyboardInterrupt` here, the only thread CPython runs handlers on.
fn parallel_wait(
    poll: &mut dyn FnMut(std::time::Duration) -> bool,
    cancel: &dyn Fn(),
) -> bela_core::Result<()> {
    /// The poll and cancel move into `detach`'s closure, which runs on this
    /// thread.
    struct OnThisThread<'a>(&'a mut dyn FnMut(std::time::Duration) -> bool, &'a dyn Fn());
    // SAFETY: `detach` runs the closure on the calling thread, before it
    // returns; neither reference leaves this thread.
    unsafe impl Send for OnThisThread<'_> {}
    let parts = OnThisThread(poll, cancel);
    let r = crate::host_attach(|py| {
        py.detach(move || {
            let parts = parts;
            let mut raised: Option<PyErr> = None;
            // Until the workers are done, with the GIL released: after a
            // signal handler raises, they may still need the GIL to reach
            // their next interrupt check.
            while !(parts.0)(std::time::Duration::from_millis(20)) {
                if raised.is_none()
                    && let Err(e) = crate::host_attach(|py| py.check_signals())
                {
                    (parts.1)();
                    raised = Some(e);
                }
            }
            raised.map_or(Ok(()), Err)
        })
    });
    r.map_err(|e: PyErr| {
        Error::Foreign(bela_core::foreign::ForeignError::new(
            foreign_errors::PythonException::new(e),
        ))
    })
}

/// The wait of a region with no interrupt checks (`bela_par::ReleaseWait`:
/// the number theory and polys loops): the GIL released until the workers
/// are done, no signal handlers (a pending one runs when the operation
/// returns, as after the serial loop).
fn parallel_release_wait(poll: &mut dyn FnMut(std::time::Duration) -> bool) {
    struct OnThisThread<'a>(&'a mut dyn FnMut(std::time::Duration) -> bool);
    // SAFETY: `detach` runs the closure on the calling thread, before it
    // returns; the reference never leaves this thread.
    unsafe impl Send for OnThisThread<'_> {}
    let parts = OnThisThread(poll);
    crate::host_attach(|py| {
        py.detach(move || {
            let parts = parts;
            while !(parts.0)(std::time::Duration::from_millis(20)) {}
        })
    });
}

#[pymodule]
fn _sympy_bela(m: &Bound<'_, PyModule>) -> PyResult<()> {
    panics::install_hook();
    // Every subsystem (extension families, kernel hooks) before any object
    // is built.
    bela_engine::install_table_by_name(bela_native::parser_call);
    bela_engine::install_all();
    bela_core::cpython::set_minor(m.py().version_info().minor);
    cpython_complex::follow(m.py())?;
    bela_core::python_hash::install_string_hash(|text| {
        crate::host_attach(|py| {
            pyo3::types::PyString::new(py, text)
                .hash()
                .expect("built-in strings have a hash") as u64
        })
    });
    bela_core::interrupt::install(|| {
        crate::host_attach(|py| py.check_signals()).map_err(|e| {
            Error::Foreign(bela_core::foreign::ForeignError::new(
                foreign_errors::PythonException::new(e),
            ))
        })
    });
    bela_core::interrupt::install_wait(parallel_wait);
    bela_native::rewriting::install_interrupt();
    // A conflicting declaration first collects Python's unreachable cycles,
    // so a name held only by garbage is free deterministically.
    bela_core::install_name_release_hook(|| {
        crate::host_attach(|py| {
            if let Ok(gc) = py.import("gc") {
                let _ = gc.call_method0("collect");
            }
        })
    });
    bela_core::par::install_release_wait(parallel_release_wait);
    printing::digits::install(m.py())?;
    m.add_function(wrap_pyfunction!(panics::_panic_for_testing, m)?)?;
    m.add_function(wrap_pyfunction!(_construction_profile, m)?)?;
    m.add("__version__", bela_core::VERSION)?;
    m.add_class::<PyExpr>()?;
    bindings::expression::register(m)?;
    core::signature::install(m)?;
    m.add_function(wrap_pyfunction!(_register, m)?)?;
    m.add_function(wrap_pyfunction!(_register_more, m)?)?;
    m.add_function(wrap_pyfunction!(_set_deferred_loader, m)?)?;
    m.add_function(wrap_pyfunction!(_set_deferred_loading, m)?)?;
    m.add_function(wrap_pyfunction!(_registry_snapshot, m)?)?;
    m.add_class::<PyHead>()?;
    m.add_function(wrap_pyfunction!(defined_function, m)?)?;
    m.add_function(wrap_pyfunction!(_register_function, m)?)?;
    m.add_function(wrap_pyfunction!(_hyperrep_head, m)?)?;
    m.add_function(wrap_pyfunction!(_fact_names, m)?)?;
    m.add_function(wrap_pyfunction!(_get_evaluate, m)?)?;
    m.add_function(wrap_pyfunction!(_set_evaluate, m)?)?;
    m.add_function(wrap_pyfunction!(_get_exp_is_pow, m)?)?;
    m.add_function(wrap_pyfunction!(_set_exp_is_pow, m)?)?;
    m.add_function(wrap_pyfunction!(_get_distribute, m)?)?;
    m.add_function(wrap_pyfunction!(_set_distribute, m)?)?;
    m.add_function(wrap_pyfunction!(make_tuple, m)?)?;
    m.add_function(wrap_pyfunction!(doit, m)?)?;
    m.add_function(wrap_pyfunction!(subs_doit, m)?)?;
    m.add_function(wrap_pyfunction!(free_symbols, m)?)?;
    m.add_function(wrap_pyfunction!(raw, m)?)?;
    m.add_class::<PyProgram>()?;
    m.add_function(wrap_pyfunction!(_symbol_subclass_key, m)?)?;
    m.add_function(wrap_pyfunction!(_str_atom, m)?)?;
    m.add_function(wrap_pyfunction!(sympify, m)?)?;
    m.add_function(wrap_pyfunction!(integer, m)?)?;
    m.add_function(wrap_pyfunction!(rational, m)?)?;
    m.add_function(wrap_pyfunction!(float, m)?)?;
    m.add_function(wrap_pyfunction!(_float_new, m)?)?;
    m.add_function(wrap_pyfunction!(logic, m)?)?;
    m.add_function(wrap_pyfunction!(_mpf_to_str, m)?)?;
    m.add_function(wrap_pyfunction!(str_with, m)?)?;
    m.add_function(wrap_pyfunction!(unevaluated_add, m)?)?;
    m.add_function(wrap_pyfunction!(unevaluated_mul, m)?)?;
    m.add_function(wrap_pyfunction!(sort_by_key, m)?)?;
    m.add_function(wrap_pyfunction!(ordered, m)?)?;
    m.add_function(wrap_pyfunction!(sort_key_cmp, m)?)?;
    m.add_function(wrap_pyfunction!(_float_from_str, m)?)?;
    m.add_function(wrap_pyfunction!(_float_from_f64, m)?)?;
    m.add_function(wrap_pyfunction!(_prec_to_dps, m)?)?;
    m.add_function(wrap_pyfunction!(_dps_to_prec, m)?)?;
    m.add_function(wrap_pyfunction!(special, m)?)?;
    m.add_function(wrap_pyfunction!(add, m)?)?;
    m.add_function(wrap_pyfunction!(mul, m)?)?;
    m.add_function(wrap_pyfunction!(pow, m)?)?;
    m.add_function(wrap_pyfunction!(func, m)?)?;
    m.add_function(wrap_pyfunction!(post_order, m)?)?;
    m.add_function(wrap_pyfunction!(stats, m)?)?;
    m.add_function(wrap_pyfunction!(live_nodes, m)?)?;
    m.add_function(wrap_pyfunction!(diff_fn, m)?)?;
    m.add_function(wrap_pyfunction!(jacobian, m)?)?;
    m.add_function(wrap_pyfunction!(xreplace, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_floats, m)?)?;
    m.add_function(wrap_pyfunction!(sin, m)?)?;
    m.add_function(wrap_pyfunction!(cos, m)?)?;
    m.add_function(wrap_pyfunction!(tan, m)?)?;
    m.add_function(wrap_pyfunction!(asin, m)?)?;
    m.add_function(wrap_pyfunction!(acos, m)?)?;
    m.add_function(wrap_pyfunction!(atan, m)?)?;
    m.add_function(wrap_pyfunction!(sinh, m)?)?;
    m.add_function(wrap_pyfunction!(cosh, m)?)?;
    m.add_function(wrap_pyfunction!(tanh, m)?)?;
    m.add_function(wrap_pyfunction!(exp, m)?)?;
    m.add_function(wrap_pyfunction!(log, m)?)?;
    m.add_function(wrap_pyfunction!(abs, m)?)?;
    m.add_function(wrap_pyfunction!(asinh, m)?)?;
    m.add_function(wrap_pyfunction!(acosh, m)?)?;
    m.add_function(wrap_pyfunction!(atanh, m)?)?;
    m.add_function(wrap_pyfunction!(re, m)?)?;
    m.add_function(wrap_pyfunction!(im, m)?)?;
    m.add_function(wrap_pyfunction!(conjugate, m)?)?;
    m.add_function(wrap_pyfunction!(arg, m)?)?;
    m.add_function(wrap_pyfunction!(sign, m)?)?;
    m.add_function(wrap_pyfunction!(cot, m)?)?;
    m.add_function(wrap_pyfunction!(coth, m)?)?;
    m.add_function(wrap_pyfunction!(acot, m)?)?;
    m.add_function(wrap_pyfunction!(acoth, m)?)?;
    m.add_function(wrap_pyfunction!(sec, m)?)?;
    m.add_function(wrap_pyfunction!(csc, m)?)?;
    m.add_function(wrap_pyfunction!(sech, m)?)?;
    m.add_function(wrap_pyfunction!(csch, m)?)?;
    m.add_function(wrap_pyfunction!(asec, m)?)?;
    m.add_function(wrap_pyfunction!(acsc, m)?)?;
    m.add_function(wrap_pyfunction!(asech, m)?)?;
    m.add_function(wrap_pyfunction!(acsch, m)?)?;
    m.add_function(wrap_pyfunction!(atan2, m)?)?;
    m.add_function(wrap_pyfunction!(sqrt, m)?)?;
    m.add_function(wrap_pyfunction!(expand, m)?)?;
    m.add_function(wrap_pyfunction!(expand_hints, m)?)?;
    m.add_function(wrap_pyfunction!(expand_func, m)?)?;
    m.add_function(wrap_pyfunction!(_expand_log, m)?)?;
    m.add_function(wrap_pyfunction!(_fraction, m)?)?;
    native::register(m)?;
    m.add_function(wrap_pyfunction!(_minpoly_choose_factor, m)?)?;
    m.add_function(wrap_pyfunction!(_minpoly_separate_sq, m)?)?;
    m.add_function(wrap_pyfunction!(_minpoly_op, m)?)?;
    m.add_function(wrap_pyfunction!(_minpoly_groebner, m)?)?;
    m.add_function(wrap_pyfunction!(_sqrt_numeric_denest, m)?)?;
    m.add_function(wrap_pyfunction!(_sqrt_match, m)?)?;
    m.add_function(wrap_pyfunction!(sqrt_depth, m)?)?;
    m.add_function(wrap_pyfunction!(_mp_pslq, m)?)?;
    m.add_function(wrap_pyfunction!(_mp_findpoly, m)?)?;
    m.add_function(wrap_pyfunction!(_mp_identify, m)?)?;
    m.add_function(wrap_pyfunction!(_fu_rule, m)?)?;
    m.add_function(wrap_pyfunction!(_osborne, m)?)?;
    m.add_function(wrap_pyfunction!(_hyper_as_trig, m)?)?;
    m.add_function(wrap_pyfunction!(_hyper_as_trig_back, m)?)?;
    ntheory::register(m)?;
    combinatorics::register(m)?;
    rewrite::register(m)?;
    printing::register(m)?;
    boolalg::register(m)?;
    assumptions::register(m)?;
    lra::register(m)?;
    series::register(m)?;
    probability::register(m)?;
    parsing::register(m)?;
    physics::register(m)?;
    plotting::register(m)?;
    m.add("PoleError", m.py().get_type::<PoleError>())?;
    m.add("NameConflict", m.py().get_type::<NameConflict>())?;
    matrices::register(m)?;
    matching::register(m)?;
    opaque::register(m)?;
    node_state::register(m)?;
    sets::register(m)?;
    solvers::register(m)?;
    calculus::register(m)?;
    categories::register(m)?;
    codegen::register(m)?;
    concrete::register(m)?;
    integrals::register(m)?;
    polymatrix::register(m)?;
    diffgeom::register(m)?;
    rootof::register(m)?;
    vector::register(m)?;
    geometry::register(m)?;
    holonomic::register(m)?;
    numbers::register(m)?;
    special_fns::register(m)?;
    multipledispatch::register(m)?;
    strategies::register(m)?;
    core::register(m)?;
    functions::register(m)?;
    simplify::register(m)?;
    utilities::register(m)?;
    external::register(m)?;
    tensor::register(m)?;
    unify::register(m)?;
    polys::register(m)?;
    naming::register(m)?;
    m.add_function(wrap_pyfunction!(_mask_nc, m)?)?;
    for f in [
        wrap_pyfunction!(gcd, m)?,
        wrap_pyfunction!(lcm, m)?,
        wrap_pyfunction!(cancel, m)?,
        wrap_pyfunction!(together, m)?,
        wrap_pyfunction!(_poly_gens, m)?,
        wrap_pyfunction!(_poly_new, m)?,
        wrap_pyfunction!(wrappers::_poly_basic, m)?,
    ] {
        m.add_function(f)?;
    }
    m.add("PolynomialError", m.py().get_type::<PolynomialError>())?;
    m.add(
        "BasePolynomialError",
        m.py().get_type::<BasePolynomialError>(),
    )?;
    m.add(
        "ExactQuotientFailed",
        m.py().get_type::<ExactQuotientFailed>(),
    )?;
    m.add("CoercionFailed", m.py().get_type::<CoercionFailed>())?;
    m.add("GeneratorsError", m.py().get_type::<GeneratorsError>())?;
    m.add("GeneratorsNeeded", m.py().get_type::<GeneratorsNeeded>())?;
    m.add("OptionError", m.py().get_type::<OptionError>())?;
    m.add("DomainError", m.py().get_type::<DomainError>())?;
    m.add("NotInvertible", m.py().get_type::<NotInvertible>())?;
    m.add("NotAlgebraic", m.py().get_type::<NotAlgebraic>())?;
    m.add("RefinementFailed", m.py().get_type::<RefinementFailed>())?;
    m.add(
        "MultivariatePolynomialError",
        m.py().get_type::<MultivariatePolynomialError>(),
    )?;
    m.add_class::<PyPoly>()?;
    m.add_function(wrap_pyfunction!(srepr, m)?)?;
    m.add_function(wrap_pyfunction!(round_compare, m)?)?;
    m.add_function(wrap_pyfunction!(approximation_interval, m)?)?;
    m.add_function(wrap_pyfunction!(number_floor, m)?)?;
    m.add_function(wrap_pyfunction!(number_mod, m)?)?;
    m.add_function(wrap_pyfunction!(number_divmod, m)?)?;
    Ok(())
}

mod tensor;
