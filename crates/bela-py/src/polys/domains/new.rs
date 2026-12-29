//! Making domains (`RealField(prec)`, `FiniteField(p)`, `PolynomialRing(K,
//! symbols)`, ...) and their elements (`K(*args)`).
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use bela_polys::domain::{Coef, Dom};
use bela_polys::ff::FFDom;
use bela_polys::rings::PolyRing;
use num_bigint::BigInt;
use num_traits::Signed as _;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};

use super::convert::{self, convert as conv};
use super::elements::{Expression, Gaussian, ModInt};
use super::mpq::Mpq;
use super::{Domain, dom_of, errors, wrap_dom};
use crate::polys::errors::perr;
use crate::{ctx, require};

fn kwarg<'py>(
    kwargs: Option<&Bound<'py, PyDict>>,
    name: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    match kwargs {
        Some(k) => Ok(k.get_item(name)?.filter(|v| !v.is_none())),
        None => Ok(None),
    }
}

/// The `i`-th positional argument or the keyword `name`.
fn arg<'py>(
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
    i: usize,
    name: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    if args.len() > i {
        let v = args.get_item(i)?;
        return Ok((!v.is_none()).then_some(v));
    }
    kwarg(kwargs, name)
}

/// `GF(p)`'s modulus: a positive integer.
fn modulus(m: &Bound<'_, PyAny>) -> PyResult<BigInt> {
    let bad = || {
        PyValueError::new_err(format!(
            "modulus must be a positive integer, got {}",
            convert::py_str(m)
        ))
    };
    if m.is_instance_of::<pyo3::types::PyFloat>() {
        return Err(bad());
    }
    match conv(m, &Dom::ZZ) {
        Ok(Coef::Int(n)) if n.is_positive() => Ok(n),
        _ => Err(bad()),
    }
}

/// `RealField(prec=None, dps=None, tol=None)`'s precision.
fn float_prec(args: &Bound<'_, PyTuple>, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<i64> {
    let prec = arg(args, kwargs, 0, "prec")?;
    let dps = arg(args, kwargs, 1, "dps")?;
    match (prec, dps) {
        (None, None) => Ok(53),
        (Some(p), None) => p.extract(),
        (None, Some(d)) => Ok(bela_core::bela_mp::mpf::dps_to_prec(d.extract()?)),
        (Some(_), Some(_)) => Err(PyTypeError::new_err("Cannot set both prec and dps")),
    }
}

/// The generators of a composite domain, from SymPy's `symbols` argument
/// (a sequence of expressions or one).
fn gens(symbols: Option<Bound<'_, PyAny>>) -> PyResult<Vec<bela_polys::rings::Gen>> {
    let Some(s) = symbols else { return Ok(vec![]) };
    let items: Vec<Bound<'_, PyAny>> =
        if s.is_instance_of::<PyTuple>() || s.is_instance_of::<pyo3::types::PyList>() {
            s.try_iter()?.collect::<PyResult<_>>()?
        } else if s.is_instance_of::<pyo3::types::PyString>() {
            let symbols = s.py().import("sympy_bela.sympy")?.getattr("symbols")?;
            let r = symbols.call1((s,))?;
            if r.is_instance_of::<PyTuple>() {
                r.try_iter()?.collect::<PyResult<_>>()?
            } else {
                vec![r]
            }
        } else {
            vec![s]
        };
    let c = ctx();
    items.iter().map(|g| Ok(c.expr_gen(&require(g)?))).collect()
}

/// `K(gens)` or `K[gens]` over the ground domain `k`.
pub(crate) fn composite_dom(k: &Dom, gs: Vec<bela_polys::rings::Gen>, frac: bool) -> Dom {
    let r = PolyRing::new(gs, k.clone());
    if frac { Dom::Frac(r) } else { Dom::Poly(r) }
}

/// The domain a shell class's constructor makes from SymPy's arguments.
pub(crate) fn construct(
    cls: &Bound<'_, PyType>,
    args: &Bound<'_, PyTuple>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Domain> {
    let kind: String = cls.getattr("_kind")?.extract()?;
    let c = ctx();
    Domain::encoded(
        args.py(),
        match kind.as_str() {
            "ZZ" => Dom::ZZ,
            "QQ" => Dom::QQ,
            "ZZ_I" => Dom::ZZ_I,
            "QQ_I" => Dom::QQ_I,
            "EX" => c.domain_ex(),
            "EXRAW" => c.domain_exraw(),
            "RR" => Dom::RR(float_prec(args, kwargs)?),
            "CC" => Dom::CC(float_prec(args, kwargs)?),
            "FF" => {
                let m = arg(args, kwargs, 0, "mod")?
                    .ok_or_else(|| PyTypeError::new_err("FiniteField() missing the modulus"))?;
                let sym = match arg(args, kwargs, 1, "symmetric")? {
                    Some(s) => s.is_truthy()?,
                    None => true,
                };
                Dom::FF(Arc::new(FFDom::new(modulus(&m)?, sym)))
            }
            "Poly" | "Frac" => {
                // Pass the original containers to the owner; argument selection
                // and source-family recognition do not belong to this codec.
                let py = args.py();
                let op = &bela_native::ops::polys::compound_domain_owned::INITIALIZER;
                let values = vec![
                    bela_native::Value::str(&kind),
                    crate::native::convert::retained_value(args.as_any()),
                    kwargs
                        .map(|kwargs| crate::native::convert::retained_value(kwargs.as_any()))
                        .unwrap_or(bela_native::Value::None),
                ];
                let host = crate::native::PyHost::new(py);
                let context = bela_native::Ctx::new(c, &host);
                let arguments =
                    bela_native::bind(op, values, Vec::<(String, bela_native::Value)>::new())
                        .map_err(|error| crate::native::error(py, error))?;
                let retained = op
                    .run(&context, &arguments)
                    .map_err(|error| crate::native::error(py, error))?;
                if let Some(data) =
                    bela_native::ops::polys::compound_domain_owned::DOMAIN.get(&retained)
                {
                    return super::compound_initializer(py, data);
                }
                let k = arg(args, kwargs, 0, "domain_or_ring")?
                    .ok_or_else(|| PyTypeError::new_err("missing the ground domain"))?;
                let frac = kind == "Frac";
                if let Ok(d) = k.cast::<Domain>() {
                    let gs = gens(arg(args, kwargs, 1, "symbols")?)?;
                    composite_dom(&d.get().dom, gs, frac)
                } else if let Ok(d) = k.getattr("to_domain").and_then(|f| f.call0()) {
                    // A `PolyRing` or `FracField`.
                    let d = dom_of(&d)?;
                    match (d, frac) {
                        (Dom::Poly(r), false) | (Dom::Frac(r), true) => {
                            if frac {
                                Dom::Frac(r)
                            } else {
                                Dom::Poly(r)
                            }
                        }
                        (Dom::Poly(r) | Dom::Frac(r), _) => {
                            if frac {
                                Dom::Frac(r)
                            } else {
                                Dom::Poly(r)
                            }
                        }
                        _ => return Err(PyTypeError::new_err("expected a ring")),
                    }
                } else {
                    return Err(PyTypeError::new_err("expected a domain"));
                }
            }
            "Alg" => {
                let k = args.get_item(0)?;
                let ext: Vec<Bound<'_, PyAny>> = args.iter().skip(1).collect();
                let alias = kwarg(kwargs, "alias")?;
                return super::structure::algebraic_field(&dom_of(&k)?, &ext, alias.as_ref())
                    .map(Domain::plain);
            }
            "FinExt" => {
                let m = arg(args, kwargs, 0, "mod")?
                    .ok_or_else(|| PyTypeError::new_err("modulus must be a univariate Poly"))?;
                super::super::extensions::finite_extension(&m)?
            }
            "GlobalPoly" | "LocalPoly" | "OldFrac" => {
                let k = args
                    .get_item(0)
                    .map_err(|_| PyTypeError::new_err("missing the ground domain"))?;
                let gens = PyTuple::new(args.py(), args.iter().skip(1))?;
                let gs = crate::polys::agca::rings::gens_of(&gens)?;
                let k = dom_of(&k)?;
                if kind == "OldFrac" {
                    bela_polys::agca::old_frac_field(k, gs).map_err(perr)?
                } else {
                    let order = kwarg(kwargs, "order")?;
                    let o = crate::polys::agca::rings::order_in(order.as_ref(), &gs)?;
                    bela_polys::agca::old_poly_ring(k, gs, o).map_err(perr)?
                }
            }
            "Quot" => {
                let ring = arg(args, kwargs, 0, "ring")?
                    .ok_or_else(|| PyTypeError::new_err("missing the ring"))?;
                let ideal = arg(args, kwargs, 1, "ideal")?
                    .ok_or_else(|| PyTypeError::new_err("missing the ideal"))?;
                let i = crate::polys::agca::ideals::PyIdeal::snapshot(&ideal)?;
                crate::polys::agca::rings::quotient_ring_of(
                    args.py(),
                    &dom_of(&ring)?,
                    i.m.clone(),
                )?
            }
            _ => return Err(PyTypeError::new_err(format!("unknown domain kind {kind}"))),
        },
    )
}

/// `QQ(*args)`: `PythonMPQ(*args)`, which takes only Python's own integers.
/// In SageMath every number that is typed in is an integer of another class,
/// which SymPy's `QQ` accepts there, so exact integers (`__index__`) are too.
fn rational<'py>(args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyAny>> {
    let py = args.py();
    let class = py.get_type::<Mpq>();
    let refused = match class.call1(args) {
        Err(error) if error.is_instance_of::<PyTypeError>(py) => error,
        made => return made,
    };
    let integers: Option<Vec<BigInt>> = args
        .iter()
        .map(|a| {
            (!crate::is_expression(&a))
                .then(|| a.extract().ok())
                .flatten()
        })
        .collect();
    match integers {
        Some(integers) => class.call1(PyTuple::new(py, integers)?),
        None => Err(refused),
    }
}

/// `K(*args)` (`K.new`): an element made as SymPy's `K.dtype(*args)`.
pub(crate) fn call(slf: &Bound<'_, Domain>, args: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
    let py = slf.py();
    if let Some(dtype) = slf.get().owned_attribute(py, "dtype")? {
        return dtype.bind(py).call1(args).map(Bound::unbind);
    }
    let d = &slf.get().dom;
    let a0 = || args.get_item(0);
    let r: Bound<'_, PyAny> = match d {
        // `int(x)` is `x` itself for an exact int.
        Dom::ZZ if args.len() == 1 && a0()?.is_exact_instance_of::<pyo3::types::PyInt>() => a0()?,
        Dom::ZZ => py.get_type::<pyo3::types::PyInt>().call1(args)?,
        Dom::QQ => rational(args)?,
        Dom::FF(f) => {
            let v = a0()?;
            let val = match v.cast::<ModInt>() {
                Ok(m) => m.get().val.clone(),
                Err(_) => match conv(&v, &Dom::ZZ)? {
                    Coef::Int(n) => n,
                    _ => unreachable!(),
                },
            };
            ModInt::wrap(py, f.reduce(&val), f.clone())?
        }
        Dom::ZZ_I => py
            .get_type::<super::elements::GaussianInteger>()
            .call1(args)?,
        Dom::QQ_I => py
            .get_type::<super::elements::GaussianRational>()
            .call1(args)?,
        Dom::RR(p) | Dom::CC(p) => {
            let m = py.import("sympy_bela.polys.domains.realfield")?;
            let f = if matches!(d, Dom::RR(_)) {
                "_rr_new"
            } else {
                "_cc_new"
            };
            let mut items = vec![p.into_pyobject(py)?.into_any()];
            items.extend(args.iter());
            m.getattr(f)?.call1(PyTuple::new(py, items)?)?
        }
        Dom::EX(_) => Bound::new(py, Expression::of_obj(&a0()?)?)?.into_any(),
        Dom::EXRAW(_) => py
            .import("sympy_bela.sympy")?
            .getattr("sympify")?
            .call1((a0()?,))?,
        Dom::Alg(k) => super::structure::alg_new(py, k, args)?,
        Dom::Agca(_) => {
            if args.len() == 1 {
                crate::polys::agca::elements::call(py, d, &a0()?)?
            } else {
                return Err(PyTypeError::new_err("expected one argument"));
            }
        }
        Dom::Poly(_) | Dom::Frac(_) | Dom::FinExt(_) => {
            if args.len() == 1 {
                let c = conv(&a0()?, d)?;
                convert::to_py(py, &c, d)?
            } else {
                return Err(PyTypeError::new_err("expected one argument"));
            }
        }
    };
    let _ = Gaussian::wrap;
    Ok(r.unbind())
}

/// `pickle` support: rebuild the domain from its kind and parameters.
pub(crate) fn reduce<'py>(slf: &Bound<'py, Domain>) -> PyResult<Bound<'py, PyAny>> {
    let py = slf.py();
    let d = &slf.get().dom;
    let m = py.import("sympy_bela.polys.domains")?;
    let f = m.getattr("_unpickle_domain")?;
    let args: Bound<'_, PyTuple> = match d {
        Dom::FF(ff) => (super::kind(d), (ff.p.clone(), ff.sym)).into_pyobject(py)?,
        Dom::RR(p) | Dom::CC(p) => (super::kind(d), (*p,)).into_pyobject(py)?,
        Dom::Poly(r) | Dom::Frac(r) => {
            let g = wrap_dom(py, r.dom.clone())?;
            let c = ctx();
            let syms: Vec<crate::Out> = r
                .symbols
                .iter()
                .map(|s| crate::Out(c.gen_expr(s)))
                .collect();
            (super::kind(d), (g, syms)).into_pyobject(py)?
        }
        // `AlgebraicField(dom, *orig_ext, alias=ext.alias)`.
        Dom::Alg(_) => {
            let dom = slf.getattr("dom")?;
            let orig = slf.getattr("orig_ext")?;
            let alias = slf.getattr("ext")?.getattr("alias")?;
            (super::kind(d), (dom, orig, alias)).into_pyobject(py)?
        }
        _ => (super::kind(d), ()).into_pyobject(py)?,
    };
    let _ = errors::coercion_failed;
    (f, args).into_pyobject(py).map(|t| t.into_any())
}
