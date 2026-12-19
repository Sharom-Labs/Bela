//! Domain elements between Python and Rust: each domain's Python element
//! type (`int` for `ZZ`, `PythonMPQ` for `QQ`, ...) and [`Coef`], and
//! SymPy's `K.convert(a)`.
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use num_bigint::BigInt;
use num_rational::BigRational;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyComplex, PyFloat, PyInt, PyTuple};
use bela_core::Expr;
use bela_core::bela_mp::Mpf;
use bela_polys::domain::{Coef, Dom};

use super::elements::{Expression, ExtElem, Gaussian, ModInt, alg_element, alg_rep};
use super::errors::coercion_failed;
use super::mpq::Mpq;
use crate::pyint::big_to_py;
use crate::{Out, PyExpr, ctx};

/// The Python object of an element of `dom`.
pub(crate) fn to_py<'py>(py: Python<'py>, c: &Coef, dom: &Dom) -> PyResult<Bound<'py, PyAny>> {
    if let Dom::Agca(_) = dom {
        return crate::polys::agca::elements::to_py(py, c, dom);
    }
    Ok(match c {
        Coef::Int(n) => match dom {
            Dom::QQ => Bound::new(py, Mpq::new(BigRational::from_integer(n.clone())))?.into_any(),
            _ => big_to_py(py, n)?,
        },
        Coef::Rat(q) => match dom {
            Dom::ZZ => big_to_py(py, &q.to_integer())?,
            _ => Bound::new(py, Mpq::new(q.clone()))?.into_any(),
        },
        Coef::Mod(v) => match dom {
            Dom::FF(f) => ModInt::wrap(py, v.clone(), f.clone())?,
            _ => big_to_py(py, v)?,
        },
        Coef::GInt(g) => Gaussian::wrap(
            py,
            BigRational::from_integer(g.0.clone()),
            BigRational::from_integer(g.1.clone()),
            false,
        )?,
        Coef::GRat(g) => Gaussian::wrap(py, g.0.clone(), g.1.clone(), true)?,
        Coef::Ex(e) => {
            let x = ctx().ex_elem_expr(e);
            if dom.is_exraw() {
                Out(x).into_pyobject(py)?
            } else {
                Bound::new(py, Expression::new(x))?.into_any()
            }
        }
        Coef::Real(x, p) => make_mpf(py, x, *p)?,
        Coef::Cplx(z, p) => make_mpc(py, &z.0, &z.1, *p)?,
        Coef::Alg(a) => match dom {
            Dom::Alg(k) => alg_element(py, a, k)?,
            _ => {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "an algebraic number needs its field",
                ));
            }
        },
        Coef::Poly(_) | Coef::Frac(_) | Coef::BigPoly(_) | Coef::BigFrac(_) => {
            super::rings::to_py(py, c, dom)?
        }
        Coef::FinExt(r) => match dom {
            Dom::FinExt(e) => ExtElem::wrap(py, r.to_vec(), e.clone())?,
            _ => {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "an extension element needs its extension",
                ));
            }
        },
        Coef::Quot(_) => {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "a quotient ring element needs its ring",
            ));
        }
    })
}

fn mp_tuple(x: &Mpf) -> (u8, BigInt, BigInt, i64) {
    (x.sign, x.man.clone(), x.exp.to_big(), x.bc)
}

fn realfield(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    py.import("sympy_bela.polys.domains.realfield")
}

/// An mpmath `mpf` in the context of precision `prec` (`RealField(prec)`'s
/// elements).
pub(crate) fn make_mpf<'py>(py: Python<'py>, x: &Mpf, prec: i64) -> PyResult<Bound<'py, PyAny>> {
    realfield(py)?.call_method1("_make_mpf", (prec, mp_tuple(x)))
}

pub(crate) fn make_mpc<'py>(
    py: Python<'py>,
    x: &Mpf,
    y: &Mpf,
    prec: i64,
) -> PyResult<Bound<'py, PyAny>> {
    realfield(py)?.call_method1("_make_mpc", (prec, mp_tuple(x), mp_tuple(y)))
}

fn mpf_of(t: &Bound<'_, PyAny>) -> PyResult<Mpf> {
    let (s, m, e, b): (u8, BigInt, BigInt, i64) = t.extract()?;
    Ok(Mpf::new(s, m, e, b))
}

/// The `_mpf_` of an mpmath `mpf`, if `obj` is one.
pub(crate) fn as_mpf(obj: &Bound<'_, PyAny>) -> PyResult<Option<Mpf>> {
    match obj.getattr("_mpf_") {
        Ok(t) if t.is_instance_of::<PyTuple>() => Ok(Some(mpf_of(&t)?)),
        _ => Ok(None),
    }
}

/// The `_mpc_` of an mpmath `mpc`, if `obj` is one.
pub(crate) fn as_mpc(obj: &Bound<'_, PyAny>) -> PyResult<Option<(Mpf, Mpf)>> {
    // An expression (`1 + 2*I`, with SymPy's `_mpc_`) is no `mpc`.
    if obj.is_instance_of::<PyExpr>() {
        return Ok(None);
    }
    match obj.getattr("_mpc_") {
        Ok(t) if t.is_instance_of::<PyTuple>() => {
            let (a, b): (Bound<'_, PyAny>, Bound<'_, PyAny>) = t.extract()?;
            Ok(Some((mpf_of(&a)?, mpf_of(&b)?)))
        }
        _ => Ok(None),
    }
}

/// `K.of_type(a)`: whether `a` is an element of `dom`'s Python type.
pub(crate) fn of_type(obj: &Bound<'_, PyAny>, dom: &Dom) -> bool {
    match dom {
        Dom::ZZ => obj.is_instance_of::<PyInt>(),
        Dom::QQ => obj.is_instance_of::<Mpq>(),
        Dom::FF(f) => obj.cast::<ModInt>().is_ok_and(|m| m.get().ff.p == f.p),
        Dom::ZZ_I => obj.cast::<Gaussian>().is_ok_and(|g| !g.get().field),
        Dom::QQ_I => obj.cast::<Gaussian>().is_ok_and(|g| g.get().field),
        Dom::RR(_) => as_mpf(obj).is_ok_and(|x| x.is_some()),
        Dom::CC(_) => as_mpc(obj).is_ok_and(|x| x.is_some()),
        Dom::EX(_) => obj.is_instance_of::<Expression>(),
        Dom::EXRAW(_) => obj.is_instance_of::<PyExpr>(),
        Dom::Alg(k) => alg_rep(obj, k).is_some(),
        Dom::Poly(_) | Dom::Frac(_) => super::rings::of_type(obj, dom),
        Dom::FinExt(e) => obj.cast::<ExtElem>().is_ok_and(|x| x.get().ext == *e),
        Dom::Agca(_) => crate::polys::agca::elements::of_type(obj, dom),
    }
}

/// An element of `dom` from its Python object (no conversion between
/// domains, but an `int` stands for an integer of any domain).
pub(crate) fn from_py(obj: &Bound<'_, PyAny>, dom: &Dom) -> PyResult<Coef> {
    if let Some(c) = try_from_py(obj, dom)? {
        return Ok(c);
    }
    Err(coercion_failed(format!(
        "{} is not an element of {}",
        py_str(obj),
        dom.name()
    )))
}

fn try_from_py(obj: &Bound<'_, PyAny>, dom: &Dom) -> PyResult<Option<Coef>> {
    let int = || -> PyResult<Option<BigInt>> {
        if obj.is_instance_of::<PyInt>() {
            Ok(Some(crate::core::bigint_from_py(obj)?))
        } else {
            Ok(None)
        }
    };
    Ok(match dom {
        Dom::ZZ => int()?.map(Coef::Int),
        Dom::QQ => match obj.cast::<Mpq>() {
            Ok(m) => Some(Coef::Rat(m.get().q.clone())),
            Err(_) => int()?.map(|n| Coef::Rat(BigRational::from_integer(n))),
        },
        Dom::FF(f) => match obj.cast::<ModInt>() {
            Ok(m) if m.get().ff.p == f.p => Some(Coef::Mod(m.get().val.clone())),
            _ => int()?.map(|n| Coef::Mod(f.reduce(&n))),
        },
        Dom::ZZ_I | Dom::QQ_I => match obj.cast::<Gaussian>() {
            Ok(g) => {
                let g = g.get();
                if *dom == Dom::ZZ_I && !g.field {
                    Some(Coef::GInt(Box::new((g.x.to_integer(), g.y.to_integer()))))
                } else if *dom == Dom::QQ_I {
                    Some(Coef::GRat(Box::new((g.x.clone(), g.y.clone()))))
                } else {
                    None
                }
            }
            Err(_) => None,
        },
        Dom::RR(p) => as_mpf(obj)?.map(|x| Coef::Real(Box::new(x), *p)),
        Dom::CC(p) => as_mpc(obj)?.map(|z| Coef::Cplx(Box::new(z), *p)),
        Dom::EX(_) => match obj.cast::<Expression>() {
            Ok(e) => Some(Coef::Ex(ctx().expr_ex_elem(e.get().ex.clone()))),
            Err(_) => None,
        },
        Dom::EXRAW(_) => match obj.cast::<PyExpr>() {
            Ok(e) => Some(Coef::Ex(ctx().expr_ex_elem(e.get().inner.clone()))),
            Err(_) => int()?.map(|n| dom.from_int(n)),
        },
        Dom::Alg(k) => alg_rep(obj, k).map(|a| Coef::Alg(Arc::new(a))),
        Dom::Poly(_) | Dom::Frac(_) => super::rings::from_py(obj, dom)?,
        Dom::FinExt(e) => match obj.cast::<ExtElem>() {
            Ok(x) if x.get().ext == *e => Some(Coef::FinExt(Arc::new(x.get().rep.clone()))),
            _ => int()?.map(|n| dom.from_int(n)),
        },
        Dom::Agca(_) => crate::polys::agca::elements::try_from_py(obj, dom)?,
    })
}

/// `str(obj)`.
pub(crate) fn py_str(obj: &Bound<'_, PyAny>) -> String {
    obj.str()
        .map(|s| s.to_string())
        .unwrap_or_else(|_| "?".into())
}

/// `type(obj)` as Python prints it.
pub(crate) fn py_type(obj: &Bound<'_, PyAny>) -> String {
    obj.get_type()
        .str()
        .map(|s| s.to_string())
        .unwrap_or_else(|_| "?".into())
}

/// SymPy's `_not_a_coeff`: `nan`, the infinities and `zoo`, as expressions
/// or floats.
pub(crate) fn not_a_coeff(obj: &Bound<'_, PyAny>) -> bool {
    if let Ok(f) = obj.cast::<PyFloat>() {
        return !f.value().is_finite();
    }
    if let Ok(e) = obj.cast::<PyExpr>() {
        let c = ctx();
        let e = &e.get().inner;
        use bela_core::Special as S;
        return [S::NaN, S::Infinity, S::NegativeInfinity, S::ComplexInfinity]
            .iter()
            .any(|s| *e == c.special(*s));
    }
    false
}

/// The domain a domain element belongs to, from its Python type
/// (`DomainElement.parent()`, and the ground types of `ZZ` and `QQ`).
pub(crate) fn element_parent(obj: &Bound<'_, PyAny>) -> Option<Dom> {
    if obj.is_instance_of::<PyBool>() {
        return None;
    }
    if obj.is_instance_of::<PyInt>() {
        return Some(Dom::ZZ);
    }
    if obj.is_instance_of::<Mpq>() {
        return Some(Dom::QQ);
    }
    if let Ok(m) = obj.cast::<ModInt>() {
        return Some(Dom::FF(m.get().ff.clone()));
    }
    if let Ok(g) = obj.cast::<Gaussian>() {
        return Some(if g.get().field { Dom::QQ_I } else { Dom::ZZ_I });
    }
    if obj.is_instance_of::<Expression>() {
        return Some(ctx().domain_ex());
    }
    if let Some(d) = super::elements::alg_parent(obj) {
        return Some(d);
    }
    if let Ok(x) = obj.cast::<ExtElem>() {
        return Some(Dom::FinExt(x.get().ext.clone()));
    }
    if let Some(d) = crate::polys::agca::elements::parent(obj) {
        return Some(d);
    }
    super::rings::parent(obj)
}

/// The class of `k` and the `from_*` method it lacks for elements of `k0`
/// (`convert_from` then raises SymPy's `AttributeError`).
fn missing_from(k: &Dom, k0: &Dom) -> Option<(&'static str, &'static str)> {
    let method = match k0 {
        Dom::ZZ_I => "from_GaussianIntegerRing",
        Dom::QQ_I => "from_GaussianRationalField",
        _ => return None,
    };
    let cls = match k {
        Dom::ZZ if matches!(k0, Dom::QQ_I) => "IntegerRing",
        Dom::QQ if matches!(k0, Dom::ZZ_I) => "RationalField",
        Dom::FF(_) => "FiniteField",
        Dom::RR(_) => "RealField",
        _ => return None,
    };
    Some((cls, method))
}

/// Whether the field's primitive element is `I` (`K0.ext.args[0] == I`).
fn root_is_i(f: &bela_polys::anp::AlgDom) -> bool {
    let c = ctx();
    c.ex_elem_expr(&f.generator) == c.special(bela_core::Special::ImaginaryUnit)
}

/// Whether an algebraic field is the domain or its ground domain.
fn has_alg(d: &Dom) -> bool {
    match d {
        Dom::Alg(_) => true,
        Dom::Poly(r) | Dom::Frac(r) => has_alg(&r.dom),
        Dom::FinExt(e) => has_alg(&e.dom),
        _ => false,
    }
}

/// `K.convert_from(a, K0)` for Python objects.
pub(crate) fn convert_from(obj: &Bound<'_, PyAny>, k: &Dom, k0: &Dom) -> PyResult<Coef> {
    if let Some((cls, method)) = missing_from(k, k0) {
        return Err(pyo3::exceptions::PyAttributeError::new_err(format!(
            "'{cls}' object has no attribute '{method}'"
        )));
    }
    let a = from_py(obj, k0)?;
    let direct = k.convert_from(&a, k0);
    // `from_ExpressionDomain` and the algebraic fields' `from_*`: through
    // the expression.
    let via_sympy = k0.is_ex()
        || k0.is_exraw()
        || (matches!(k, Dom::Alg(_))
            && matches!(k0, Dom::Alg(_) | Dom::ZZ_I | Dom::QQ_I | Dom::RR(_)))
        // Algebraic numbers into a ring over another field, or a ring over
        // one into another (`AlgebraicField.from_AlgebraicField` of each
        // coefficient).
        || (matches!(k, Dom::Poly(_) | Dom::Frac(_)) && (has_alg(k0) || has_alg(k)))
        // `ComplexField.from_AlgebraicField` (and `RealField`'s): the
        // value; the Gaussian domains' from `QQ<I>` only.
        || (matches!(k, Dom::RR(_) | Dom::CC(_)) && matches!(k0, Dom::Alg(_)))
        || (matches!(k, Dom::ZZ_I | Dom::QQ_I) && matches!(k0, Dom::Alg(f) if root_is_i(f)));
    let direct = match direct {
        Err(
            e @ (bela_polys::domain::PolyError::Memory
            | bela_polys::domain::PolyError::ShiftOverflow
            | bela_polys::domain::PolyError::Overflow(_)),
        ) => Err(crate::polys::domains::errors::poly_error(e)),
        Err(_) if via_sympy => from_sympy(&to_sympy(&a, k0), k),
        r => r.map_err(crate::polys::domains::errors::poly_error),
    };
    direct.map_err(|error| {
        if error.is_instance_of::<pyo3::exceptions::PyMemoryError>(obj.py())
            || error.is_instance_of::<pyo3::exceptions::PyOverflowError>(obj.py())
        {
            return error;
        }
        coercion_failed(format!(
            "Cannot convert {} of type {} from {} to {}",
            py_str(obj),
            py_type(obj),
            k0.name(),
            k.name()
        ))
    })
}

/// SymPy's `K.convert(a)`: an element of `k` from any convertible value.
pub(crate) fn convert(obj: &Bound<'_, PyAny>, k: &Dom) -> PyResult<Coef> {
    let py = obj.py();
    if of_type(obj, k) {
        return from_py(obj, k);
    }
    if not_a_coeff(obj) {
        return Err(coercion_failed(format!(
            "{} is not in any domain",
            py_str(obj)
        )));
    }
    if obj.is_instance_of::<PyInt>() {
        return convert_from(obj, k, &Dom::ZZ);
    }
    if let Ok(f) = obj.cast::<PyFloat>() {
        let x = bela_core::bela_mp::mpf::from_float(
            f.value(),
            53,
            bela_core::bela_mp::Rnd::Nearest,
        );
        let rr = Dom::RR(53);
        let elem = make_mpf(py, &x, 53)?;
        return convert_from(&elem, k, &rr);
    }
    if let Ok(z) = obj.cast::<PyComplex>() {
        let r = bela_core::bela_mp::Rnd::Nearest;
        let x = bela_core::bela_mp::mpf::from_float(z.real(), 53, r);
        let y = bela_core::bela_mp::mpf::from_float(z.imag(), 53, r);
        let elem = make_mpc(py, &x, &y, 53)?;
        return convert_from(&elem, k, &Dom::CC(53));
    }
    if as_mpf(obj)?.is_some() {
        return convert_from(obj, k, &Dom::RR(53));
    }
    if as_mpc(obj)?.is_some() {
        return convert_from(obj, k, &Dom::CC(53));
    }
    // An `ANP` of another field (SymPy's `ANP` is no `DomainElement`): a
    // numerical domain takes a ground element's coefficient.
    if super::elements::alg_parent(obj).is_some()
        && !matches!(k, Dom::Alg(_) | Dom::Poly(_) | Dom::Frac(_))
    {
        let numerical = !matches!(k, Dom::EX(_) | Dom::EXRAW(_));
        if numerical && obj.getattr("is_ground")?.is_truthy()? {
            return convert(&obj.call_method0("LC")?, k);
        }
        return Err(coercion_failed(format!(
            "Cannot convert {} of type {} to {}",
            py_str(obj),
            py_type(obj),
            k.name()
        )));
    }
    // With SymPy's python ground types, a `PythonMPQ` is no `DomainElement`:
    // it is sympified (a `Rational`) and taken by `K.from_sympy`.
    if let Ok(q) = obj.cast::<Mpq>() {
        return from_sympy(&to_sympy(&Coef::Rat(q.get().q.clone()), &Dom::QQ), k);
    }
    if let Some(k0) = element_parent(obj) {
        return convert_from(obj, k, &k0);
    }
    if let Ok(e) = obj.cast::<PyExpr>() {
        return from_sympy(&e.get().inner, k);
    }
    // Anything sympify(strict=True) accepts.
    if !obj.is_instance_of::<pyo3::types::PyList>() && !obj.is_instance_of::<PyTuple>() {
        let sympify = py.import("sympy_bela.sympy")?.getattr("sympify")?;
        let kw = pyo3::types::PyDict::new(py);
        kw.set_item("strict", true)?;
        if let Ok(e) = sympify.call((obj,), Some(&kw)) {
            if let Ok(e) = e.cast::<PyExpr>() {
                return from_sympy(&e.get().inner, k);
            }
        }
    }
    Err(coercion_failed(format!(
        "Cannot convert {} of type {} to {}",
        py_str(obj),
        py_type(obj),
        k.name()
    )))
}

/// `K.from_sympy(a)`.
pub(crate) fn from_sympy(e: &Expr, k: &Dom) -> PyResult<Coef> {
    ctx().domain_from_sympy(e, k).map_err(crate::err)
}

/// `K.to_sympy(a)`.
pub(crate) fn to_sympy(c: &Coef, k: &Dom) -> Expr {
    ctx().domain_to_sympy(c, k)
}
