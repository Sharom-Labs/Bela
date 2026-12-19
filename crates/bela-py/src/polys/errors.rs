//! The exceptions of `sympy.polys.polyerrors` that the extension module
//! doesn't define at its root, and the mapping from `bela-polys` errors.

use crate::attr::AttrExt as _;
use pyo3::exceptions::{PyTypeError, PyZeroDivisionError};
use pyo3::prelude::*;
use bela_polys::domain::PolyError;

use crate::{
    BasePolynomialError, DomainError, ExactQuotientFailed, NotInvertible, PolynomialError,
};

macro_rules! poly_exceptions {
    ($($name:ident: $base:ty),* $(,)?) => {
        $(pyo3::create_exception!(
            polyerrors,
            $name,
            $base,
            concat!("SymPy's `", stringify!($name), "`.")
        );)*

        pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
            let py = m.py();
            $(m.add(stringify!($name), py.get_type::<$name>())?;)*
            install_constructors(m)
        }
    };
}

poly_exceptions! {
    PolynomialDivisionFailed: BasePolynomialError,
    OperationNotSupported: BasePolynomialError,
    HeuristicGCDFailed: BasePolynomialError,
    ModularGCDFailed: BasePolynomialError,
    HomomorphismFailed: BasePolynomialError,
    IsomorphismFailed: BasePolynomialError,
    ExtraneousFactors: BasePolynomialError,
    EvaluationFailed: BasePolynomialError,
    NotReversible: BasePolynomialError,
    UnificationFailed: BasePolynomialError,
    UnivariatePolynomialError: PolynomialError,
    PolificationFailed: PolynomialError,
    FlagError: crate::OptionError,
}

/// The error of `K.revert`, with `Field.revert`'s or `Ring.revert`'s message.
pub fn revert_err(e: PolyError, k: &bela_polys::domain::Dom) -> PyErr {
    match e {
        PolyError::NotReversible => NotReversible::new_err(if k.is_field() {
            "zero is not reversible"
        } else {
            "only units are reversible in a ring"
        }),
        e => perr(e),
    }
}

/// The Python exception for a `bela-polys` error.
pub fn perr(e: PolyError) -> PyErr {
    let msg = e.to_string();
    match e {
        PolyError::ExactQuotientFailed => ExactQuotientFailed::new_err(msg),
        PolyError::NotInvertible => NotInvertible::new_err(msg),
        PolyError::NotReversible => NotReversible::new_err(msg),
        PolyError::Domain(_) => DomainError::new_err(msg),
        // `densearith`'s and `rings`' `ZeroDivisionError("polynomial division")`.
        PolyError::ZeroDivision => PyZeroDivisionError::new_err("polynomial division"),
        PolyError::PolynomialDivisionFailed => PolynomialDivisionFailed::new_err(msg),
        PolyError::HeuristicGCDFailed => HeuristicGCDFailed::new_err(msg),
        PolyError::Memory => pyo3::exceptions::PyMemoryError::new_err(()),
        PolyError::ShiftOverflow => crate::cpython_messages::shift_overflow(),
        PolyError::Overflow(_) => pyo3::exceptions::PyOverflowError::new_err(msg),
        PolyError::Value(_) => crate::cpython_messages::value_error(msg),
        PolyError::Type(_) => PyTypeError::new_err(msg),
        PolyError::EvaluationFailed => EvaluationFailed::new_err(msg),
        PolyError::ExtraneousFactors => ExtraneousFactors::new_err(msg),
        PolyError::NotImplemented(_) => pyo3::exceptions::PyNotImplementedError::new_err(msg),
        PolyError::Other(m) => {
            if let Some(k) = m.strip_prefix("KeyError: ") {
                pyo3::exceptions::PyKeyError::new_err(k.to_string())
            } else if let Some(k) = m.strip_prefix("PoleError: ") {
                crate::PoleError::new_err(k.to_string())
            } else if let Some(k) = m.strip_prefix("AttributeError: ") {
                pyo3::exceptions::PyAttributeError::new_err(k.to_string())
            } else if let Some(k) = m.strip_prefix("AssertionError: ") {
                pyo3::exceptions::PyAssertionError::new_err(k.to_string())
            } else {
                crate::polynomial_error(&m)
            }
        }
    }
}

/// `CoercionFailed(msg)`.
pub fn coercion(msg: impl Into<String>) -> PyErr {
    crate::CoercionFailed::new_err(msg.into())
}

/// `ExactQuotientFailed.__str__`: `"g does not divide f [in dom]"`.
#[pyfunction]
fn exact_quotient_str(slf: &Bound<'_, PyAny>) -> PyResult<String> {
    let Some(g) = slf.get_attr_opt("g")? else {
        return base_str(slf);
    };
    let f = slf.getattr("f")?;
    let dom = slf.getattr("domain")?;
    if dom.is_none() {
        Ok(format!("{} does not divide {}", sstr(&g)?, sstr(&f)?))
    } else {
        Ok(format!(
            "{} does not divide {} in {}",
            sstr(&g)?,
            sstr(&f)?,
            sstr(&dom)?
        ))
    }
}

/// `PolificationFailed.__str__`.
#[pyfunction]
fn polification_str(slf: &Bound<'_, PyAny>) -> PyResult<String> {
    let Some(seq) = slf.get_attr_opt("seq")? else {
        return base_str(slf);
    };
    if !seq.is_truthy()? {
        return Ok(format!(
            "Cannot construct a polynomial from {}",
            slf.getattr("orig")?.str()?
        ));
    }
    let origs = slf
        .getattr("origs")?
        .try_iter()?
        .map(|o| Ok(o?.str()?.to_string()))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(format!(
        "Cannot construct polynomials from {}",
        origs.join(", ")
    ))
}

/// SymPy's constructors and messages of `ExactQuotientFailed` and
/// `PolificationFailed` (native methods on the exception classes).
fn install_constructors(m: &Bound<'_, PyModule>) -> PyResult<()> {
    use crate::polys::matrices::bind::NativeMethod;
    let py = m.py();
    let method = |f: Bound<'_, pyo3::types::PyCFunction>| {
        Bound::new(py, NativeMethod::new(f.into_any().unbind()))
    };
    let eqf = py.get_type::<ExactQuotientFailed>();
    eqf.setattr(
        "__init__",
        method(
            crate::native::function(m.as_any(), "_adapter.ar4.exact_quotient_init")?
                .cast_into::<pyo3::types::PyCFunction>()?,
        )?,
    )?;
    eqf.setattr("__str__", method(wrap_pyfunction!(exact_quotient_str, m)?)?)?;
    eqf.setattr(
        "new",
        method(
            crate::native::function(m.as_any(), "_adapter.ar4.exact_quotient_new")?
                .cast_into::<pyo3::types::PyCFunction>()?,
        )?,
    )?;
    let pf = py.get_type::<PolificationFailed>();
    pf.setattr(
        "__init__",
        method(
            crate::native::function(m.as_any(), "_adapter.ar4.polification_init")?
                .cast_into::<pyo3::types::PyCFunction>()?,
        )?,
    )?;
    pf.setattr("__str__", method(wrap_pyfunction!(polification_str, m)?)?)?;
    Ok(())
}

/// The error of `dmp_exquo(f, g)` (and `dmp_pexquo`): SymPy's
/// `ExactQuotientFailed(f, g)` of the coefficient lists; others as `perr`.
pub fn dense_quotient_err(
    f: &bela_polys::densebasic::Dmp,
    g: &bela_polys::densebasic::Dmp,
    dom: &bela_polys::domain::Dom,
    e: PolyError,
) -> PyErr {
    if !matches!(e, PolyError::ExactQuotientFailed) {
        return perr(e);
    }
    use crate::polys::conv::Py2;
    let _out = crate::polys::conv::with_out_dom(dom);
    crate::host_attach(|py| match (f.clone().py(py), g.clone().py(py)) {
        (Ok(f), Ok(g)) => exact_quotient_failed(&f, &g, None),
        (Err(e), _) | (_, Err(e)) => e,
    })
}

/// SymPy's `ExactQuotientFailed(f, g, dom)` of Python objects.
pub fn exact_quotient_failed(
    f: &Bound<'_, PyAny>,
    g: &Bound<'_, PyAny>,
    dom: Option<&Bound<'_, PyAny>>,
) -> PyErr {
    let py = f.py();
    let dom = dom.map_or_else(|| py.None(), |d| d.clone().unbind());
    PyErr::from_type(
        py.get_type::<ExactQuotientFailed>(),
        (f.clone().unbind(), g.clone().unbind(), dom),
    )
}

fn sstr(o: &Bound<'_, PyAny>) -> PyResult<String> {
    o.py()
        .import("sympy_bela.printing.str")?
        .getattr("sstr")?
        .call1((o,))?
        .extract()
}

fn base_str(slf: &Bound<'_, PyAny>) -> PyResult<String> {
    slf.py()
        .get_type::<pyo3::exceptions::PyBaseException>()
        .getattr("__str__")?
        .call1((slf,))?
        .extract()
}
