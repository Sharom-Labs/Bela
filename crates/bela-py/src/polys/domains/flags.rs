//! The `is_*` and `has_*` flags of SymPy's domain classes.

use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyType};
use bela_polys::domain::Dom;

/// The flag `name` of `d`, or `None` when it isn't a flag.
pub(crate) fn flag(d: &Dom, name: &str) -> Option<bool> {
    use bela_polys::agca::AgcaRing;
    let old = d.agca();
    let composite = matches!(d, Dom::Poly(_) | Dom::Frac(_))
        || old.is_some_and(|r| !matches!(r, AgcaRing::Quot(_)));
    let ground = match d {
        Dom::Poly(r) | Dom::Frac(r) => Some(&r.dom),
        Dom::Agca(r) => Some(r.ground_dom()),
        _ => None,
    };
    Some(match name {
        "is_Ring" => true,
        "is_Field" => d.is_field(),
        "has_assoc_Ring" => d.has_assoc_ring(),
        "has_assoc_Field" => true,
        "is_Exact" => d.is_exact(),
        "is_Numerical" => matches!(
            d,
            Dom::ZZ
                | Dom::QQ
                | Dom::FF(_)
                | Dom::ZZ_I
                | Dom::QQ_I
                | Dom::RR(_)
                | Dom::CC(_)
                | Dom::Alg(_)
        ),
        "is_Simple" => matches!(
            d,
            Dom::ZZ
                | Dom::QQ
                | Dom::FF(_)
                | Dom::RR(_)
                | Dom::CC(_)
                | Dom::EX(_)
                | Dom::EXRAW(_)
                | Dom::Alg(_)
        ),
        "is_Composite" => composite,
        "is_PID" => match d {
            Dom::RR(_) => false,
            Dom::Agca(r) => matches!(**r, AgcaRing::Frac(_)),
            Dom::Poly(r) => r.dom.is_field() && r.dom.is_exact() && r.symbols.len() == 1,
            Dom::Frac(_) => true,
            _ => true,
        },
        "has_CharacteristicZero" => match ground {
            Some(g) => !matches!(g, Dom::FF(_)) && flag(g, name) == Some(true),
            None => !matches!(d, Dom::FF(_)),
        },
        "is_ZZ" | "is_IntegerRing" => matches!(d, Dom::ZZ),
        "is_QQ" | "is_RationalField" => matches!(d, Dom::QQ),
        "is_FF" | "is_FiniteField" => matches!(d, Dom::FF(_)),
        "is_ZZ_I" | "is_GaussianRing" => matches!(d, Dom::ZZ_I),
        "is_QQ_I" | "is_GaussianField" => matches!(d, Dom::QQ_I),
        "is_RR" | "is_RealField" => matches!(d, Dom::RR(_)),
        "is_CC" | "is_ComplexField" => matches!(d, Dom::CC(_)),
        "is_EX" | "is_SymbolicDomain" => matches!(d, Dom::EX(_)),
        "is_EXRAW" | "is_SymbolicRawDomain" => matches!(d, Dom::EXRAW(_)),
        "is_Algebraic" | "is_AlgebraicField" => matches!(d, Dom::Alg(_)),
        "is_Poly" | "is_PolynomialRing" => {
            matches!(d, Dom::Poly(_)) || old.is_some_and(|r| matches!(r, AgcaRing::Global(_)))
        }
        "is_Frac" | "is_FractionField" => {
            matches!(d, Dom::Frac(_)) || old.is_some_and(|r| matches!(r, AgcaRing::Frac(_)))
        }
        "is_FiniteExtension" => matches!(d, Dom::FinExt(_)),
        _ => return None,
    })
}

/// The flags `flag` knows, in SymPy's order.
const FLAGS: [&str; 35] = [
    "is_Ring",
    "is_Field",
    "has_assoc_Ring",
    "has_assoc_Field",
    "is_FiniteField",
    "is_FF",
    "is_IntegerRing",
    "is_ZZ",
    "is_RationalField",
    "is_QQ",
    "is_GaussianRing",
    "is_ZZ_I",
    "is_GaussianField",
    "is_QQ_I",
    "is_RealField",
    "is_RR",
    "is_ComplexField",
    "is_CC",
    "is_AlgebraicField",
    "is_Algebraic",
    "is_PolynomialRing",
    "is_Poly",
    "is_FractionField",
    "is_Frac",
    "is_SymbolicDomain",
    "is_EX",
    "is_SymbolicRawDomain",
    "is_EXRAW",
    "is_FiniteExtension",
    "is_Exact",
    "is_Numerical",
    "is_Simple",
    "is_Composite",
    "is_PID",
    "has_CharacteristicZero",
];

/// A domain class's flag: on a domain, the flag of what it is; on the
/// class, the descriptor itself.
#[pyclass(frozen, module = "sympy_bela._sympy_bela")]
struct DomainFlag {
    name: &'static str,
}

#[pymethods]
impl DomainFlag {
    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        owner: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let _ = owner;
        let name = slf.get().name;
        match obj.filter(|o| !o.is_none()) {
            None => Ok(slf.clone().into_any()),
            Some(o) => match o.cast::<super::Domain>() {
                Ok(d) => Ok(
                    PyBool::new(slf.py(), flag(&d.get().dom, name) == Some(true))
                        .to_owned()
                        .into_any(),
                ),
                Err(_) => Err(PyAttributeError::new_err(name)),
            },
        }
    }

    fn __repr__(&self) -> String {
        format!("<domain flag {}>", self.name)
    }
}

/// Give the domain class `cls` the flags as attributes.
#[pyfunction]
fn _install_flags(cls: &Bound<'_, PyType>) -> PyResult<()> {
    let py = cls.py();
    for name in FLAGS {
        cls.setattr(name, Bound::new(py, DomainFlag { name })?)?;
    }
    Ok(())
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_install_flags, m)?)
}
