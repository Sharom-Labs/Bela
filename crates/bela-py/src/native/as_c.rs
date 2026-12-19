//! `_native_call_as_c`: run a table operation as the C adapter runs it,
//! from Python, so tests can compare the two adapters on any input the C
//! API can express (not only what the C string parser builds).
//!
//! The arguments become the values C would pass (strings, floats, dicts
//! and sets as their native kinds, a matrix as its immutable expression)
//! and the kernel runs with [`bela_native::NativeHost`], the C adapter's
//! host. An object C has no value for is a `TypeError`.
#[allow(unused_imports)]
use bela_native::matrix_owner;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyFrozenSet, PyList, PySet, PyString, PyTuple};
use bela_native::{Ctx, OPS, Value};

use super::{convert, index_of};

#[derive(Default)]
struct SnapshotMemo {
    // Keep pointer keys alive, including temporary objects boxed by encoders.
    owners: Vec<Py<PyAny>>,
    dense: std::collections::HashMap<usize, Value>,
    matrices: std::collections::HashMap<usize, Value>,
    coefficients: std::collections::HashMap<
        (usize, bela_polys::domain::Dom, bela_polys::domain::Coef),
        Value,
    >,
}

/// `obj` as the C adapter's value, independently of any other snapshot call.
pub(super) fn to_c_value(obj: &Bound<'_, PyAny>) -> PyResult<Value> {
    snapshot(obj, &mut SnapshotMemo::default())
}

fn snapshot(obj: &Bound<'_, PyAny>, memo: &mut SnapshotMemo) -> PyResult<Value> {
    let py = obj.py();
    if obj.get_type().is(&py.import("re")?.getattr("Pattern")?) {
        // The legacy translator's native regex dialect is its existing
        // VERBOSE|UNICODE compiled-pattern snapshot, not a Python callback.
        let flags = obj.getattr("flags")?.extract::<i64>()?;
        let pattern = obj.getattr("pattern")?;
        if flags != 96 || pattern.cast::<PyString>().is_err() {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "C regex snapshots require a text VERBOSE|UNICODE pattern",
            ));
        }
        return Ok(Value::RuntimeObject(std::sync::Arc::new(
            bela_native::runtime_object::RuntimeObject {
                class: "re.Pattern".into(),
                fields: vec![
                    ("pattern".into(), snapshot(&pattern, memo)?),
                    ("flags".into(), Value::int(flags)),
                ],
                text: None,
                original: None,
            },
        )));
    }
    // Closed mathematical leaves have C value codecs of their own. A broad
    // Basic-backed family registration must not adopt them as generic views.
    if let Ok(expr) = obj.cast::<crate::PyExpr>()
        && expr.get().inner.poly_rep().is_some()
    {
        return convert::to_value(obj);
    }
    if let Ok(prime) = obj.cast_exact::<crate::polys::numberfields::primes::PrimeIdeal>() {
        use bela_native::ops::slim_po4_nf_primes::{PRIME, PrimeRecord};
        let state = prime.borrow().state.clone();
        let view = convert::to_py(py, state.zk.clone(), None)?;
        let zk = snapshot(&view, memo)?;
        return Ok(PRIME.value(std::sync::Arc::new(PrimeRecord {
            inner: state.inner.clone(),
            zk,
            context: state.context.clone(),
        })));
    }
    let host = super::host::PyHost::new(py);
    let source = super::free_groups::raw(obj.clone());
    if obj.is_instance(
        &py.import("sympy_bela.matrices.matrixbase")?
            .getattr("MatrixBase")?,
    )? {
        let key = obj.as_ptr() as usize;
        if let Some(value) = memo.matrices.get(&key) {
            return Ok(value.clone());
        }
        if obj.cast::<crate::PyExpr>().is_ok()
            && !super::shared_map::portable_snapshot_expression(obj)?
        {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "C expression snapshots cannot encode custom runtime hash/equality",
            ));
        }
        let classes = py.import("sympy_bela.matrices")?;
        let immutable = obj.is_instance(&classes.getattr("ImmutableDenseMatrix")?)?
            || obj.is_instance(&classes.getattr("ImmutableSparseMatrix")?)?;
        if !immutable && let Some(storage) = super::shared::matrix_storage(obj)? {
            let value = Value::Shared(storage);
            memo.owners.push(obj.clone().unbind());
            memo.matrices.insert(key, value.clone());
            return Ok(value);
        }
        let matrix = bela_native::matrix_owner::MatrixHost::matrix(&host, &source)
            .map_err(|e| super::error(py, e))?;
        let sparse = obj.is_instance(&classes.getattr("MutableSparseMatrix")?)?
            || obj.is_instance(&classes.getattr("ImmutableSparseMatrix")?)?;
        let value = if immutable {
            matrix_owner::values::from_arc(std::sync::Arc::new((
                matrix,
                if sparse {
                    bela_native::MatrixClass::ImmutableSparse
                } else {
                    bela_native::MatrixClass::ImmutableDense
                },
            )))
        } else {
            Value::Shared(
                bela_native::shared::Shared::new(
                    if sparse {
                        "MutableSparseMatrix"
                    } else {
                        "MutableDenseMatrix"
                    },
                    bela_core::matrix_data::MatrixStorage::new(matrix, true),
                )
                .object(),
            )
        };
        memo.owners.push(obj.clone().unbind());
        memo.matrices.insert(key, value.clone());
        return Ok(value);
    }
    if let Some(array_snapshot) = crate::tensor::array::native_snapshot(obj)? {
        let class = py
            .import("sympy_bela.tensor.array")?
            .getattr(array_snapshot.class.name())?;
        if !obj.get_type().is(&class) {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "C array snapshots do not encode Python subclasses",
            ));
        }
        let raw = crate::tensor::array::native_raw_cells(obj)?
            .into_iter()
            .map(|(i, value)| {
                let value = convert::to_py(py, value, None)?;
                Ok((i, snapshot(&value, memo)?))
            })
            .collect::<PyResult<_>>()?;
        return Ok(bela_native_tensor_support::value(std::sync::Arc::new(
            bela_native::arrays::ArrayValue {
                live: Default::default(),
                snapshot: array_snapshot,
                source: None,
                raw,
            },
        )));
    }
    // A registered Basic-backed view is an instance, not just its immutable
    // expression projection. C can retain its general Hosted handle just as
    // it does a plain native-class view; otherwise mutable fields disappear.
    // Generic extraction deliberately keeps expressions as values, so ask the
    // object-model adoption service explicitly at this identity boundary.
    if obj.cast::<crate::PyExpr>().is_ok()
        && let Some(handle) = super::object::adopt(obj)?
    {
        return Ok(Value::Shared(handle));
    }
    // Immutable tuples retain the ordinary value codec. A record can own a
    // tuple view (notably the global () singleton) without changing the C
    // representation of unrelated arguments referencing that same tuple.
    // Mutable children still go through their own shared-owner encoders.
    if let Ok(tuple) = obj.cast_exact::<PyTuple>() {
        return Ok(Value::Tuple(
            tuple
                .iter()
                .map(|item| snapshot(&item, memo))
                .collect::<PyResult<_>>()?,
        ));
    }
    if let Some(shared) = super::shared::extract(obj)? {
        // A7 instances retain their live Hosted owner, not a legacy record
        // snapshot. Their descriptors, slots and user methods are supported by
        // the generic object protocols; record-only rejection rules below do
        // not apply to them, even when their public class name matches a record.
        let value = Value::Shared(shared.clone());
        if bela_native::object::instance::of(&value).is_some() {
            return Ok(value);
        }
        if shared.kind() == "TransferFunctionMatrix" && obj.cast::<super::record::Record>().is_err()
        {
            let baseline = py
                .import("sympy_bela.physics.control.lti")?
                .getattr("_transfer_matrix_native_fields")?;
            for (name, expected) in baseline.cast::<PyDict>()?.iter() {
                if !obj
                    .get_type()
                    .getattr(name.extract::<String>()?.as_str())?
                    .is(&expected)
                {
                    return Err(pyo3::exceptions::PyTypeError::new_err(
                        "C value cannot represent runtime TransferFunctionMatrix descriptors",
                    ));
                }
            }
        }
        if shared.kind() == "StateSpace" && obj.cast::<super::record::Record>().is_err() {
            let module = py.import("sympy_bela.physics.control.lti")?;
            let baselines = module.getattr("_state_space_native_fields")?;
            let baselines = baselines.cast::<PyDict>()?;
            for (name, expected) in baselines.iter() {
                let name = name.extract::<String>()?;
                if !obj.get_type().getattr(name.as_str())?.is(&expected) {
                    return Err(pyo3::exceptions::PyTypeError::new_err(
                        "C value cannot represent runtime StateSpace descriptors",
                    ));
                }
            }
            let host = super::host::PyHost::new(py);
            let value = super::to_value(obj)?;
            if ["controllability_matrix", "observability_matrix"]
                .into_iter()
                .any(|name| bela_native::Host::overrides(&host, &value, name))
            {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "C value cannot represent runtime StateSpace methods",
                ));
            }
        }
        if matches!(shared.kind(), "Beam" | "Beam3D") {
            let base = py
                .import("sympy_bela.physics.continuum_mechanics.beam")?
                .getattr(shared.kind())?;
            if obj.is_instance(&base)? {
                let host = super::host::PyHost::new(py);
                let value = super::to_value(obj)?;
                let overridden_method = [
                    "shear_force",
                    "bending_moment",
                    "slope",
                    "deflection",
                    "apply_load",
                    "_get_I",
                    "polar_moment",
                    "angular_deflection",
                    "apply_moment_load",
                    "axial_force",
                    "_max_shear_force",
                    "_max_bending_moment",
                    "_max_deflection",
                ]
                .into_iter()
                .filter(|name| {
                    shared.kind() == "Beam3D"
                        || matches!(
                            *name,
                            "shear_force"
                                | "bending_moment"
                                | "slope"
                                | "deflection"
                                | "apply_load"
                                | "_get_I"
                        )
                })
                .any(|name| bela_native::Host::overrides(&host, &value, name));
                let overridden_field = [
                    "load",
                    "variable",
                    "area",
                    "length",
                    "elastic_modulus",
                    "second_moment",
                    "_load",
                    "_original_load",
                    "_applied_loads",
                    "_boundary_conditions",
                    "_base_char",
                    "_joined_beam",
                    "__getattribute__",
                    "_shear_modulus",
                    "_load_vector",
                    "_moment_load_vector",
                    "_torsion_moment",
                    "_load_Singularity",
                    "_slope",
                    "_deflection",
                    "_angular_deflection",
                ]
                .into_iter()
                .filter(|name| {
                    shared.kind() == "Beam3D"
                        || !matches!(
                            *name,
                            "_shear_modulus"
                                | "_load_vector"
                                | "_moment_load_vector"
                                | "_torsion_moment"
                                | "_load_Singularity"
                                | "_slope"
                                | "_deflection"
                                | "_angular_deflection"
                        )
                })
                .any(|name| {
                    match (obj.get_type().getattr(name), base.getattr(name)) {
                        (Ok(a), Ok(b)) => !a.is(&b),
                        _ => true,
                    }
                });
                if overridden_method || overridden_field {
                    return Err(pyo3::exceptions::PyTypeError::new_err(
                        "C snapshot cannot represent runtime beam overrides",
                    ));
                }
            }
        }
        if matches!(shared.kind(), "RootSystem" | "WeylGroup")
            && obj.cast::<super::record::Record>().is_err()
        {
            let module = if shared.kind() == "RootSystem" {
                "sympy_bela.liealgebras.root_system"
            } else {
                "sympy_bela.liealgebras.weyl_group"
            };
            let base = py.import(module)?.getattr(shared.kind())?;
            for name in ["cartan_type", "__getattribute__"] {
                if !obj.get_type().getattr(name)?.is(&base.getattr(name)?) {
                    return Err(pyo3::exceptions::PyTypeError::new_err(
                        "C snapshot cannot represent runtime Lie child-field overrides",
                    ));
                }
            }
            let child = obj.getattr("cartan_type")?;
            // Validate retained child views too, rather than silently projecting
            // their user methods to the record's default Cartan class.
            if super::shared::extract(&child)?
                .is_some_and(|state| matches!(state.kind(), "RootSystem" | "WeylGroup"))
            {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "C snapshot cannot represent a non-Cartan Lie child view",
                ));
            }
            let encoded = snapshot(&child, memo)?;
            if let bela_native::Value::Shared(child_state) = encoded {
                if bela_native::record::is_cartan(child_state.kind()) {
                    for name in ["cartan_matrix", "dynkin_diagram", "rank"] {
                        let function = child.getattr(name)?;
                        let owner = bela_native::record::method_owner(child_state.kind(), name)
                            .unwrap_or(child_state.kind());
                        let expected = format!("{owner}.{name}");
                        if !super::bound_operation(&function).is_some_and(
                            |(operation, receiver)| operation == expected && receiver.is(&child),
                        ) {
                            return Err(pyo3::exceptions::PyTypeError::new_err(
                                "C snapshot cannot represent runtime Lie child-method overrides",
                            ));
                        }
                    }
                }
            }
        }
        if bela_native::record::is_cartan(shared.kind())
            && obj.cast::<super::record::Record>().is_err()
        {
            let base = py
                .import("sympy_bela.liealgebras.cartan_type")?
                .getattr("Standard_Cartan")?;
            for name in ["n", "__getattribute__"] {
                if !obj.get_type().getattr(name)?.is(&base.getattr(name)?) {
                    return Err(pyo3::exceptions::PyTypeError::new_err(
                        "C snapshot cannot represent runtime Cartan field overrides",
                    ));
                }
            }
            if matches!(
                shared.kind(),
                "TypeA" | "TypeB" | "TypeC" | "TypeD" | "TypeE" | "TypeF"
            ) {
                let method = obj.getattr("basic_root")?;
                let expected = format!("{}.basic_root", shared.kind());
                if !super::bound_operation(&method)
                    .is_some_and(|(name, receiver)| name == expected && receiver.is(obj))
                {
                    return Err(pyo3::exceptions::PyTypeError::new_err(
                        "C snapshot cannot represent runtime Cartan method overrides",
                    ));
                }
            }
        }
        if shared.kind() == "RewritingSystem" && obj.hasattr("make_confluent")? {
            let host = super::host::PyHost::new(py);
            let value = super::to_value(obj)?;
            if bela_native::Host::overrides(&host, &value, "make_confluent") {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "C snapshot cannot represent runtime rewriting overrides",
                ));
            }
        }
        return Ok(Value::Shared(shared));
    }
    if let Ok(matrix) = obj.cast_exact::<crate::polymatrix::PyPolyMatrix>() {
        return Ok(bela_native::ops::risch_values::matrix_value(
            crate::ctx(),
            matrix.get().inner.clone(),
        ));
    }
    let matrix_class = py
        .import("sympy_bela._polymatrix")?
        .getattr("MutablePolyDenseMatrix")?;
    if obj.is_instance(&matrix_class)? {
        let carrier = obj.getattr("_m")?;
        let carrier = carrier.cast_exact::<crate::polymatrix::PyPolyMatrix>()?;
        return Ok(bela_native::ops::risch_values::matrix_value(
            crate::ctx(),
            carrier.get().inner.clone(),
        ));
    }
    if let Ok(de) = obj.cast_exact::<crate::integrals::de::PyDE>() {
        return Ok(bela_native_integrals_support::diffext::value(
            de.get().inner.clone(),
        ));
    }
    let de_class = py
        .import("sympy_bela.integrals.risch")?
        .getattr("DifferentialExtension")?;
    if obj.is_instance(&de_class)? {
        let carrier = obj.getattr("_de")?;
        let carrier = carrier.cast_exact::<crate::integrals::de::PyDE>()?;
        return Ok(bela_native_integrals_support::diffext::value(
            carrier.get().inner.clone(),
        ));
    }
    // Pictures have an existing storage codec, independent of overridden
    // Python properties. Their plain record is expressible by the C API.
    if let Some(picture) =
        super::runtime_objects::snapshot(obj, bela_native::ops::slim_pr2_pretty::CLASS)?
    {
        let mut picture = (*picture).clone();
        picture.original = None;
        return Ok(Value::RuntimeObject(std::sync::Arc::new(picture)));
    }
    // This test bridge snapshots data, never an interpreter-owned Lark
    // object. Check Token before the string-subclass conversion below.
    if let Ok(lark) = py.import("lark") {
        for (class, cls) in [
            ("lark.Token", lark.getattr("Token")?),
            ("lark.Tree", lark.getattr("Tree")?),
            ("lark.tree.Meta", py.import("lark.tree")?.getattr("Meta")?),
        ] {
            if obj.is_instance(&cls)? {
                let class = class.to_string();
                let source = super::runtime_objects::snapshot(obj, &class)?.expect("checked class");
                let fields = source
                    .fields
                    .iter()
                    .map(|(n, v)| {
                        let obj = convert::to_py(py, v.clone(), None)?;
                        Ok((n.clone(), snapshot(&obj, memo)?))
                    })
                    .collect::<PyResult<Vec<_>>>()?;
                return Ok(Value::RuntimeObject(std::sync::Arc::new(
                    bela_native::runtime_object::RuntimeObject {
                        class,
                        fields,
                        text: source.text.clone(),
                        original: None,
                    },
                )));
            }
        }
    }
    if obj.is_instance_of::<pyo3::types::PySlice>() {
        return Ok(Value::Slice(std::sync::Arc::new(
            bela_native::slice::Slice {
                start: snapshot(&obj.getattr("start")?, memo)?,
                stop: snapshot(&obj.getattr("stop")?, memo)?,
                step: snapshot(&obj.getattr("step")?, memo)?,
                original: None,
            },
        )));
    }
    if let Ok(p) = obj.cast_exact::<crate::polys::rings::PyPolyElement>() {
        let p = p.borrow();
        return Ok(Value::element(
            &bela_polys::domain::Dom::Poly(p.value.ring().clone()),
            p.value.coefficient(),
        ));
    }
    if let Ok(f) = obj.cast_exact::<crate::polys::fields::PyFracElement>() {
        return Ok(Value::element(
            &bela_polys::domain::Dom::Frac(f.get().ring(py)),
            f.get().coefficient(py),
        ));
    }
    if let Ok(r) = obj.cast::<crate::polys::puiseux::PyPuiseuxRing>() {
        return Ok(Value::PuiseuxRing(r.get().ring.clone()));
    }
    if let Ok(p) = obj.cast::<crate::polys::puiseux::PyPuiseuxPoly>() {
        return Ok(Value::Puiseux(std::sync::Arc::new(
            bela_native::ops::polys::ring_series::PuiseuxValue {
                p: p.get().p.clone(),
                source: None,
            },
        )));
    }
    if let Some(value) = super::combinatorics::snapshot(obj, |v| snapshot(v, memo))? {
        return Ok(value);
    }
    if let Ok(polynomial) = obj.cast_exact::<crate::polys::polyclasses::PyDMP>() {
        let key = obj.as_ptr() as usize;
        if let Some(value) = memo.dense.get(&key) {
            return Ok(value.clone());
        }
        let polynomial = polynomial.get();
        let value = Value::DensePolynomial(std::sync::Arc::new(
            bela_native::dense_polynomial::DensePolynomialValue {
                rep: polynomial.rep.clone(),
                lev: polynomial.lev,
                dom: polynomial.dom.clone(),
                raw_rep: polynomial
                    .raw_rep
                    .as_ref()
                    .map(|raw| dense_raw(py, &polynomial.rep, raw, &polynomial.dom, memo))
                    .transpose()?,
                source: None,
            },
        ));
        memo.owners.push(obj.clone().unbind());
        memo.dense.insert(key, value.clone());
        return Ok(value);
    }
    if let Ok(f) = obj.cast_exact::<crate::polys::polyclasses::anp::PyANP>() {
        return Ok(Value::Anp(f.get().inner.clone()));
    }
    if let Ok(element) = obj.cast_exact::<crate::polys::domains::elements::Anp>() {
        let element = element.get();
        return Ok(Value::element(
            &bela_polys::domain::Dom::Alg(element.field.clone()),
            bela_polys::domain::Coef::Alg(std::sync::Arc::new(element.rep.clone())),
        ));
    }
    if let Ok(domain) = crate::polys::domains::dom_of(obj) {
        return Ok(Value::Domain(domain));
    }
    if let Ok(m) = obj.cast::<crate::polys::agca::modules::PyModuleBase>() {
        return Ok(Value::AgcaModule(m.get().m.clone()));
    }

    // QQ coefficients have complete parent metadata, including rational
    // monomial exponents returned by Puiseux term views. Never freeze a
    // user subclass and thereby discard its behavior.
    if obj.cast_exact::<crate::polys::domains::mpq::Mpq>().is_ok() {
        return convert::to_value(obj);
    }
    // A `GroebnerBasis`: C's basis value (what C's `groebner` returns).
    if let Ok(interval) = obj.cast::<crate::plotting::intervalmath::Interval>() {
        return Ok(bela_native::ops::tier1_intervals::value(
            interval.borrow().0.clone(),
        ));
    }
    if let Some(g) = crate::polys::groebner::groebner_of_py(obj)? {
        return Ok(Value::Groebner(g));
    }
    // A Medium is a Basic/PyExpr subclass, but its optical meaning is an
    // owned class/field record, not a scalar expression. Match the standalone
    // C _optical_medium_new fixtures before the generic expression path.
    // Reuse the Python host's metadata-only extraction: in particular, never
    // evaluate MediumPP.n/refractive_index through the legacy Python kernel.
    if obj.cast::<crate::PyExpr>().is_ok() {
        let host = super::host::PyHost::new(py);
        let source = super::free_groups::raw(obj.clone());
        if let Some(medium) = bela_native::Host::optical_medium_metadata(&host, &source)
            .map_err(|e| super::error(py, e))?
        {
            let fields = medium
                .fields
                .iter()
                .map(|(name, value)| {
                    let field = convert::to_py(py, value.clone(), None)?;
                    Ok((name.clone(), snapshot(&field, memo)?))
                })
                .collect::<PyResult<_>>()?;
            return Ok(Value::RuntimeObject(std::sync::Arc::new(
                bela_native::runtime_object::RuntimeObject {
                    class: medium.class.clone(),
                    fields,
                    text: None,
                    original: None,
                },
            )));
        }
    }
    if obj.cast::<crate::PyExpr>().is_ok() && !super::shared_map::portable_snapshot_expression(obj)?
    {
        return Err(pyo3::exceptions::PyTypeError::new_err(
            "C expression snapshots cannot encode custom runtime hash/equality",
        ));
    }
    if obj.cast::<crate::PyExpr>().is_ok()
        || obj.is_none()
        || obj.cast_exact::<PyBool>().is_ok()
        || crate::core::exact_integer(obj)?.is_some()
    {
        return convert::to_value(obj);
    }
    if obj.cast::<pyo3::types::PyBytes>().is_ok()
        || obj.cast::<super::random::RandomStream>().is_ok()
    {
        return convert::to_value(obj);
    }
    if let Ok(s) = obj.cast_exact::<PyString>() {
        return Ok(Value::str(s.to_str()?));
    }
    if let Ok(x) = obj.cast_exact::<PyFloat>() {
        return Ok(Value::Float(x.value()));
    }
    let mut items = |it: &Bound<'_, PyAny>| -> PyResult<Vec<Value>> {
        it.try_iter()?.map(|x| snapshot(&x?, memo)).collect()
    };
    if obj.cast_exact::<PyList>().is_ok() {
        return Ok(Value::List(items(obj)?));
    }
    if obj.cast_exact::<PySet>().is_ok() {
        return Ok(Value::Set(items(obj)?));
    }
    if obj.cast_exact::<PyFrozenSet>().is_ok() {
        return Ok(Value::FrozenSet(items(obj)?));
    }
    if let Ok(d) = obj.cast_exact::<PyDict>() {
        return Ok(Value::Dict(
            d.iter()
                .map(|(k, v)| Ok((snapshot(&k, memo)?, snapshot(&v, memo)?)))
                .collect::<PyResult<_>>()?,
        ));
    }
    if obj.cast::<PyTuple>().is_ok()
        && let Some(word) = super::free_groups::freeze_word(obj)?
    {
        return Ok(word);
    }
    // IntegralInfo is an immutable two-field namedtuple, represented by C's
    // ordinary owned tuple storage, without interpreter identity.
    if let Ok(info) = obj.cast::<PyTuple>()
        && obj.get_type().name()?.to_str()? == "IntegralInfo"
    {
        return Ok(Value::Tuple(
            info.iter()
                .map(|x| snapshot(&x, memo))
                .collect::<PyResult<_>>()?,
        ));
    }
    // An owned manual integration rule tree (C's public snapshot constructor).
    if obj.get_type().hasattr("_bela_manual_rule")? {
        return Ok(bela_native_integrals_support::value(std::sync::Arc::new(
            crate::integrals::manual::native_of(obj)?,
        )));
    }
    // A SymPy class: C names it (`bela_val_class`).
    if let Ok(t) = obj.cast::<pyo3::types::PyType>() {
        // General classes (including caller subclasses) have retained type
        // identity, not a lossy legacy class-pattern name. Their shared
        // static/class operations can use the class's owning runtime.
        for base in t.mro().iter() {
            let base = base.cast::<pyo3::types::PyType>()?;
            let dictionary = py
                .get_type::<pyo3::types::PyType>()
                .getattr("__getattribute__")?
                .call1((base, "__dict__"))?;
            let module = dictionary.call_method1("get", ("__module__",))?;
            let Ok(module) = module.extract::<String>() else {
                continue;
            };
            let module = module
                .strip_prefix("sympy_bela.")
                .map(|s| format!("sympy.{s}"))
                .unwrap_or(module);
            let name = base.name()?;
            if bela_native::object::class::spec(&format!("{module}.{}", name.to_str()?)).is_some()
            {
                return Ok(Value::ClassIdentity(super::class_identity::capture(obj)?));
            }
        }
        if t.name()?.to_str()? == "TransferFunction" {
            let module = py.import("sympy_bela.physics.control.lti")?;
            let baseline = module
                .getattr("_control_native_constructors")?
                .get_item("TransferFunction")?;
            let meta_call = t.get_type().getattr("__call__")?;
            let default_call = py.get_type::<pyo3::types::PyType>().getattr("__call__")?;
            if !obj.is(baseline.get_item(0)?)
                || !t.getattr("__new__")?.is(baseline.get_item(1)?)
                || !t.getattr("__init__")?.is(baseline.get_item(2)?)
                || !meta_call.is(default_call)
            {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "C snapshot cannot represent runtime control constructor overrides",
                ));
            }
        }
        // A registered family can carry an actual class identity through the
        // general handle codec. A name alone loses local subclasses and their
        // constructor/helper overrides. Unregistered type patterns keep the
        // ordinary C name representation below.
        if super::object::native_class_spec(t)?.is_some() {
            return super::class_identity::capture(obj).map(Value::ClassIdentity);
        }
        if let Some(function @ bela_core::raw::FunctionRef::Head(_)) =
            crate::core::sympify::function_class::function_ref(obj)?
        {
            return Ok(Value::Function(function));
        }
        return Ok(Value::Class(t.name()?.to_str()?.into()));
    }
    if obj.hasattr(pyo3::intern!(py, "as_immutable"))? {
        let m = obj.call_method0(pyo3::intern!(py, "as_immutable"))?;
        if m.cast::<crate::PyExpr>().is_ok() {
            return convert::to_value(&m);
        }
    }
    Err(pyo3::exceptions::PyTypeError::new_err(format!(
        "no C value for a '{}'",
        obj.get_type().name()?
    )))
}

// DMP's domain-tagged canonical snapshot supplies the parent metadata that
// standalone ANP/PolyElement coefficient objects do not carry in Value::Foreign.
// Snapshot only the exact native storage types; actual user objects still need
// an explicit C capability rather than silently losing their behavior.
fn dense_raw(
    py: Python<'_>,
    rep: &bela_polys::densebasic::Dmp,
    raw: &Value,
    dom: &bela_polys::domain::Dom,
    memo: &mut SnapshotMemo,
) -> PyResult<Value> {
    use bela_polys::densebasic::Dmp;
    let container = if matches!(raw, Value::Tuple(_)) {
        Value::Tuple
    } else {
        Value::List
    };
    match (rep, raw) {
        (Dmp::L(coefficients), Value::List(values) | Value::Tuple(values))
            if coefficients.len() == values.len() =>
        {
            Ok(container(
                values
                    .iter()
                    .zip(coefficients)
                    .map(|(value, coefficient)| {
                        if matches!(value, Value::Foreign(_)) {
                            let obj = convert::to_py(py, value.clone(), None)?;
                            // Match only the exact default runtime coefficient
                            // type. Its engine snapshot carries complete parent
                            // metadata; user subclasses keep their behavior.
                            let canonical = crate::polys::conv::coef_out(py, coefficient, dom)?;
                            if obj.get_type().is(canonical.get_type()) {
                                // Identity is preserved only when both parent and
                                // canonical storage agree: do not merge coercions.
                                let key = (obj.as_ptr() as usize, dom.clone(), coefficient.clone());
                                if let Some(value) = memo.coefficients.get(&key) {
                                    return Ok(value.clone());
                                }
                                let value = Value::element(dom, coefficient.clone());
                                memo.owners.push(obj.clone().unbind());
                                memo.coefficients.insert(key, value.clone());
                                return Ok(value);
                            }
                            return snapshot(&obj, memo);
                        }
                        Ok(value.clone())
                    })
                    .collect::<PyResult<_>>()?,
            ))
        }
        (Dmp::N(children), Value::List(values) | Value::Tuple(values))
            if children.len() == values.len() =>
        {
            Ok(container(
                values
                    .iter()
                    .zip(children)
                    .map(|(raw, rep)| dense_raw(py, rep, raw, dom, memo))
                    .collect::<PyResult<_>>()?,
            ))
        }
        _ => Err(pyo3::exceptions::PyTypeError::new_err(
            "C dense snapshots require matching sequence storage",
        )),
    }
}

/// `_native_call_as_c(name, args, kwargs=None)`.
#[pyfunction]
#[pyo3(signature = (name, args, kwargs=None))]
fn _native_call_as_c(
    py: Python<'_>,
    name: &str,
    args: &Bound<'_, PyTuple>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Py<PyAny>> {
    let op = OPS[index_of(name)?];
    let mut memo = SnapshotMemo::default();
    let positional = args
        .iter()
        .enumerate()
        .map(|(i, a)| {
            // A `GroebnerBasis` method's receiver: C's basis value (C makes
            // bases with `groebner`; elsewhere the basis is its node).
            if i == 0
                && op.receiver == Some("GroebnerBasis")
                && let Some(g) = crate::polys::groebner::groebner_of_py(&a)?
            {
                return Ok(Value::Groebner(g));
            }
            // General object-protocol calls request the receiver's identity,
            // just like the Basic-backed identity boundary in snapshot().
            // Adopt builtin containers here too: flattening a Hosted list or
            // dict would mutate a copy and lose aliases/element identities.
            // Ordinary mathematical arguments retain their snapshot codec.
            if i == 0
                && (name.starts_with("_obj_") || name == "_shared_reference")
                && let Some(handle) = super::object::adopt(&a)?
            {
                return Ok(Value::Shared(handle));
            }
            snapshot(&a, &mut memo)
        })
        .collect::<PyResult<Vec<_>>>()?;
    let mut keywords = vec![];
    if let Some(kw) = kwargs {
        for (k, v) in kw.iter() {
            keywords.push((
                k.cast::<PyString>()?.to_str()?.to_owned(),
                snapshot(&v, &mut memo)?,
            ));
        }
    }
    let ctx = Ctx::new(crate::ctx(), &bela_native::NativeHost);
    let r = bela_native::bind(op, positional, keywords)
        .and_then(|args| op.run(&ctx, &args))
        .map_err(c_error)?;
    Ok(convert::to_py(py, r, None)?.unbind())
}

pyo3::create_exception!(
    bela,
    NativeCallError,
    pyo3::exceptions::PyException,
    "What a C caller sees for a failed call: `args == (class, message)`, \
     the class C reports (`bela_last_error_class_copy`, None if unnamed) \
     and the message (`bela_last_error`)."
);

/// The error a C caller sees, as [`NativeCallError`].
fn c_error(e: bela_native::NativeError) -> PyErr {
    let class = bela_native::exception_class(&e).map(str::to_owned);
    let msg = bela_native::error_message(&e);
    NativeCallError::new_err((class, msg))
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_native_call_as_c, m)?)?;
    m.add("NativeCallError", m.py().get_type::<NativeCallError>())
}
