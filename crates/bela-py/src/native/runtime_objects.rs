//! Mechanical named-field codecs. No parser or hypergeometric mathematics.
use super::convert::{to_py, to_value};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::sync::Arc;
use bela_core::kind::Kind;
use bela_native::{Value, runtime_object::RuntimeObject};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub(super) fn kind<'py>(
    py: Python<'py>,
    value: &bela_core::kind::Kind,
) -> PyResult<Bound<'py, PyAny>> {
    match value {
        Kind::Undefined => py.import("sympy_bela.kind")?.getattr("UndefinedKind"),
        Kind::Number => py.import("sympy_bela.kind")?.getattr("NumberKind"),
        Kind::Boolean => py.import("sympy_bela.kind")?.getattr("BooleanKind"),
        Kind::Matrix => py
            .import("sympy_bela.matrices.kind")?
            .getattr("MatrixKind")?
            .call1((kind(py, &Kind::Number)?,)),
        Kind::Tuple(elements) => {
            let elements = elements
                .iter()
                .map(|k| kind(py, k))
                .collect::<PyResult<Vec<_>>>()?;
            py.import("sympy_bela.core.containers")?
                .getattr("TupleKind")?
                .call1(pyo3::types::PyTuple::new(py, elements)?)
        }
        Kind::Set(element) => {
            let element = element.as_ref().map(|k| kind(py, k)).transpose()?;
            py.import("sympy_bela.sets.sets")?
                .getattr("SetKind")?
                .call1((element,))
        }
        Kind::Ket | Kind::Bra | Kind::Operator => py
            .import("sympy_bela.physics.quantum.kind")?
            .getattr(match value {
                Kind::Ket => "KetKind",
                Kind::Bra => "BraKind",
                _ => "OperatorKind",
            }),
    }
}

fn hyper_fields(class: &str) -> Option<&'static [&'static str]> {
    match class {
        "sympy.simplify.hyperexpand.Hyper_Function" => Some(&["ap", "bq"]),
        "sympy.simplify.hyperexpand.G_Function" => Some(&["an", "ap", "bm", "bq"]),
        _ => None,
    }
}

pub(super) fn is_instance(value: &Bound<'_, PyAny>, class: &str) -> PyResult<bool> {
    if hyper_fields(class).is_some() {
        let name = class.rsplit('.').next().unwrap();
        return value.is_instance(
            &value
                .py()
                .import("sympy_bela.simplify.hyperexpand")?
                .getattr(name)?,
        );
    }
    let (module, name) = match class {
        "lark.Token" => ("lark", "Token"),
        "lark.Tree" => ("lark", "Tree"),
        "lark.tree.Meta" => ("lark.tree", "Meta"),
        "sympy.core.exprtools.Factors" => {
            return Ok(value.cast::<crate::core::factors::Factors>().is_ok());
        }
        bela_native::ops::polys::domain_scalar::CLASS => {
            return Ok(value
                .cast::<crate::polys::matrices::scalar::DomainScalar>()
                .is_ok());
        }
        _ => return Ok(false),
    };
    value.is_instance(&value.py().import(module)?.getattr(name)?)
}

pub(super) fn snapshot(
    value: &Bound<'_, PyAny>,
    class: &str,
) -> PyResult<Option<Arc<RuntimeObject>>> {
    let record_fields = if class == bela_native::ops::slim_pr2_pretty_objects::PERMUTATION {
        let array = crate::combinatorics::cycle::array_form(value)?;
        Some(vec![(
            "array_form".into(),
            Value::List(
                array
                    .into_iter()
                    .map(|i| Value::int_u64(i as u64))
                    .collect(),
            ),
        )])
    } else if class == bela_native::ops::slim_pr2_pretty::CLASS {
        let Ok(pict) = value.cast::<crate::printing::pretty::form::PictBase>() else {
            return Ok(None);
        };
        let Value::RuntimeObject(record) =
            bela_native::ops::slim_pr2_pretty::encode(&pict.borrow().pict)
        else {
            unreachable!()
        };
        Some(record.fields.clone())
    } else if class == bela_native::ops::tier1_intervals::CLASS {
        let Ok(interval) = value.cast::<crate::plotting::intervalmath::Interval>() else {
            return Ok(None);
        };
        let Value::RuntimeObject(record) =
            bela_native::ops::tier1_intervals::value(interval.borrow().0.clone())
        else {
            unreachable!()
        };
        Some(record.fields.clone())
    } else if let Some(names) = hyper_fields(class) {
        if !is_instance(value, class)? {
            return Ok(None);
        }
        Some(
            names
                .iter()
                .map(|name| Ok(((*name).into(), to_value(&value.getattr(*name)?)?)))
                .collect::<PyResult<Vec<_>>>()?,
        )
    } else if class == bela_native::ops::polys::domain_scalar::CLASS {
        let Ok(scalar) = value.cast::<crate::polys::matrices::scalar::DomainScalar>() else {
            return Ok(None);
        };
        let domain = scalar.get().dom(value.py())?;
        let element = scalar.get().coef(value.py())?;
        Some(vec![
            ("element".into(), Value::element(&domain, element)),
            (
                "domain".into(),
                super::free_groups::raw(scalar.get().domain.bind(value.py()).clone()),
            ),
        ])
    } else if class == "sympy.core.exprtools.Factors" {
        let Ok(f) = value.cast::<crate::core::factors::Factors>() else {
            return Ok(None);
        };
        Some(vec![(
            "factors".into(),
            Value::Dict(
                f.get()
                    .inner
                    .0
                    .iter()
                    .map(|(k, v)| (Value::Expr(k.clone()), Value::Expr(v.clone())))
                    .collect(),
            ),
        )])
    } else {
        None
    };
    if let Some(fields) = record_fields {
        return Ok(Some(Arc::new(RuntimeObject {
            class: class.into(),
            fields,
            text: None,
            original: Some(super::free_groups::raw(value.clone())),
        })));
    }
    let short = match class {
        "lark.Token" => "Token",
        "lark.Tree" => "Tree",
        "lark.tree.Meta" => "Meta",
        _ => return Ok(None),
    };
    let lark = value.py().import("lark")?;
    let cls = if short == "Meta" {
        value.py().import("lark.tree")?.getattr("Meta")?
    } else {
        lark.getattr(short)?
    };
    if !value.is_instance(&cls)? {
        return Ok(None);
    }
    if short == "Meta" {
        let dict = value.getattr("__dict__")?;
        let dict = dict.cast::<PyDict>()?;
        let fields = dict
            .iter()
            .map(|(k, v)| Ok((k.extract()?, to_value(&v)?)))
            .collect::<PyResult<Vec<_>>>()?;
        return Ok(Some(Arc::new(RuntimeObject {
            class: class.into(),
            fields,
            text: None,
            original: Some(super::free_groups::raw(value.clone())),
        })));
    }
    let names: &[&str] = if short == "Token" {
        &[
            "type",
            "value",
            "start_pos",
            "line",
            "column",
            "end_line",
            "end_column",
            "end_pos",
        ]
    } else {
        &["data", "children"]
    };
    let mut fields = Vec::new();
    for name in names {
        let field = value.getattr(*name)?;
        let field = if *name == "children" {
            let mut children = Vec::new();
            for child in field.try_iter()? {
                let child = child?;
                let codec = if child.is_instance(&lark.getattr("Tree")?)? {
                    snapshot(&child, "lark.Tree")?
                } else if child.is_instance(&lark.getattr("Token")?)? {
                    snapshot(&child, "lark.Token")?
                } else {
                    None
                };
                children.push(match codec {
                    Some(o) => Value::RuntimeObject(o),
                    None => to_value(&child)?,
                });
            }
            Value::List(children)
        } else {
            to_value(&field)?
        };
        fields.push((name.to_string(), field));
    }
    if short == "Tree" {
        let meta = value.getattr("_meta")?;
        let field = match snapshot(&meta, "lark.tree.Meta")? {
            Some(o) => Value::RuntimeObject(o),
            None => to_value(&meta)?,
        };
        fields.push(("meta".into(), field));
    }
    Ok(Some(Arc::new(RuntimeObject {
        class: class.into(),
        fields,
        text: if short == "Token" {
            Some(value.str()?.extract()?)
        } else {
            None
        },
        original: Some(super::free_groups::raw(value.clone())),
    })))
}

pub(super) fn object<'py>(py: Python<'py>, o: &RuntimeObject) -> PyResult<Bound<'py, PyAny>> {
    if let Some(original) = &o.original {
        return to_py(py, original.clone(), None);
    }
    if o.class == bela_native::ops::slim_pr2_pretty::CLASS {
        let native =
            bela_native::Ctx::new(bela_core::Context::global(), &bela_native::NativeHost);
        let pict = bela_native::ops::slim_pr2_pretty::decode(&native, o)
            .map_err(|e| super::error(py, e))?;
        return crate::printing::pretty::form::to_py(py, pict);
    }
    if bela_native::ops::tier1_poly_finish::is_mp(&o.class) {
        let field = if o.class == bela_native::ops::tier1_poly_finish::MPF {
            "_mpf_"
        } else {
            "_mpc_"
        };
        let data = to_py(
            py,
            o.attribute(field).map_err(|e| super::error(py, e))?,
            None,
        )?;
        return py.import("mpmath")?.getattr("mp")?.call_method1(
            if field == "_mpf_" {
                "make_mpf"
            } else {
                "make_mpc"
            },
            (data,),
        );
    }
    if let Some(name) = o.class.strip_prefix("builtins.")
        && let Ok(arguments) = o.attribute("args")
    {
        let arguments = to_py(py, arguments, None)?;
        return py
            .import("builtins")?
            .getattr(name)?
            .call(arguments.cast::<pyo3::types::PyTuple>()?, None);
    }
    if bela_native::ops::tier1_hyper::operator_class(&o.class) {
        // Restore a checked operator's already-built polynomial and label;
        // allocation must not invoke its mathematical constructor again.
        let cls = py
            .import("sympy_bela.simplify.hyperexpand")?
            .getattr(o.class.rsplit('.').next().unwrap())?;
        let result = py
            .import("builtins")?
            .getattr("object")?
            .getattr("__new__")?
            .call1((cls,))?;
        for (name, field) in &o.fields {
            result.setattr(name.as_str(), to_py(py, field.clone(), None)?)?;
        }
        return Ok(result);
    }
    if o.class == bela_native::ops::tier1_intervals::CLASS {
        let c = bela_native::Ctx::new(crate::ctx(), &bela_native::NativeHost);
        let interval =
            bela_native::ops::tier1_intervals::decode(&c, o).map_err(|e| super::error(py, e))?;
        return Ok(
            Py::new(py, crate::plotting::intervalmath::Interval(interval))?
                .into_bound(py)
                .into_any(),
        );
    }
    if o.class == bela_native::ops::polys::domain_scalar::CLASS {
        let domain_value = o.attribute("domain").map_err(|e| super::error(py, e))?;
        // Reconstructed built-in domains use their canonical runtime objects;
        // foreign domain fields retain the exact original parent object.
        let canonical =
            if let Some(d) = bela_native_polys::models::transport::domain(&(&domain_value)) {
                use bela_polys::domain::Dom;
                match d {
                    Dom::ZZ => Some("ZZ"),
                    Dom::QQ => Some("QQ"),
                    Dom::ZZ_I => Some("ZZ_I"),
                    Dom::QQ_I => Some("QQ_I"),
                    Dom::RR(53) => Some("RR"),
                    Dom::CC(53) => Some("CC"),
                    Dom::EX(_) => Some("EX"),
                    Dom::EXRAW(_) => Some("EXRAW"),
                    _ => None,
                }
            } else {
                None
            };
        let domain = if let Some(name) = canonical {
            py.import("sympy_bela.sympy")?.getattr(name)?
        } else {
            to_py(py, domain_value, None)?
        };
        return Ok(Bound::new(
            py,
            crate::polys::matrices::scalar::DomainScalar {
                element: to_py(
                    py,
                    o.attribute("element").map_err(|e| super::error(py, e))?,
                    None,
                )?
                .unbind(),
                domain: domain.unbind(),
            },
        )?
        .into_any());
    }
    if o.class == bela_native::ops::risch_values::MATRIX_CLASS {
        let matrix =
            bela_native::ops::risch_values::decode_matrix(o).map_err(|e| super::error(py, e))?;
        let carrier = Bound::new(py, crate::polymatrix::PyPolyMatrix { inner: matrix })?;
        return py
            .import("sympy_bela._polymatrix")?
            .getattr("MutablePolyDenseMatrix")?
            .getattr("_new")?
            .call1((carrier,));
    }
    if let Some(names) = hyper_fields(&o.class) {
        // Reconstitute the expression with its actual helper class, without
        // calling its parameter-expanding constructor or evaluating it.
        let cls = py
            .import("sympy_bela.simplify.hyperexpand")?
            .getattr(o.class.rsplit('.').next().unwrap())?;
        let tuple = py.import("sympy_bela.core")?.getattr("Tuple")?;
        let mut args = vec![cls];
        for name in names {
            let field = o.attribute(name).map_err(|e| super::error(py, e))?;
            let value = to_py(py, field, None)?;
            let items = value.try_iter()?.collect::<PyResult<Vec<_>>>()?;
            args.push(tuple.call1(pyo3::types::PyTuple::new(py, items)?)?);
        }
        let kw = PyDict::new(py);
        kw.set_item("evaluate", false)?;
        return py
            .import("sympy_bela.core.function")?
            .getattr("Function")?
            .getattr("__new__")?
            .call(pyo3::types::PyTuple::new(py, args)?, Some(&kw));
    }
    if o.class == "sympy.core.exprtools.Factors" {
        let Value::Dict(fields) = o.attribute("factors").map_err(|e| super::error(py, e))? else {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "invalid Factors payload",
            ));
        };
        let mut pairs = Vec::new();
        for (k, v) in fields {
            pairs.push((
                bela_native::Host::convert(&bela_native::NativeHost, crate::ctx(), &k)
                    .map_err(|e| super::error(py, e))?,
                bela_native::Host::convert(&bela_native::NativeHost, crate::ctx(), &v)
                    .map_err(|e| super::error(py, e))?,
            ));
        }
        return Ok(Py::new(
            py,
            crate::core::factors::Factors::of(bela_core::Factors(pairs)),
        )?
        .into_bound(py)
        .into_any());
    }
    if let Some((module, name)) = o.class.rsplit_once('.')
        && module.starts_with("sympy.liealgebras.")
        && matches!(
            name,
            "TypeA" | "TypeB" | "TypeC" | "TypeD" | "TypeE" | "TypeF" | "TypeG" | "WeylGroup"
        )
    {
        // The native constructor already validated the class/rank. Restore
        // the checked atom and its slots, not an undefined expression head.
        let module = module.replacen("sympy.", "sympy_bela.", 1);
        let cls = py.import(&module)?.getattr(name)?;
        let result = py
            .import("sympy_bela.core")?
            .getattr("Basic")?
            .getattr("__new__")?
            .call1((cls,))?;
        for (name, value) in &o.fields {
            result.setattr(name.as_str(), to_py(py, value.clone(), None)?)?;
        }
        return Ok(result);
    }
    if o.class == "sympy_bela.solvers.solvers._WithConditions" {
        let field = |name| {
            to_py(
                py,
                o.attribute(name).map_err(|e| super::error(py, e))?,
                None,
            )
        };
        return py
            .import("sympy_bela.solvers.solvers")?
            .getattr("_WithConditions")?
            .call1((field("result")?, field("conditions")?));
    }
    if o.class == "types.SimpleNamespace" {
        let fields = PyDict::new(py);
        for (name, value) in &o.fields {
            fields.set_item(name, to_py(py, value.clone(), None)?)?;
        }
        return py
            .import("types")?
            .getattr("SimpleNamespace")?
            .call((), Some(&fields));
    }
    let lark = py.import("lark")?;
    let kw = PyDict::new(py);
    for (name, value) in &o.fields {
        kw.set_item(name, to_py(py, value.clone(), None)?)?;
    }
    match o.class.as_str() {
        "lark.Token" => {
            // Positional core fields work with both old and new Lark's
            // spelling of the first constructor parameter.
            let kind = kw.get_item("type")?.expect("validated token type");
            let value = kw.get_item("value")?.expect("validated token value");
            kw.del_item("type")?;
            kw.del_item("value")?;
            let spelling = match &o.text {
                Some(s) => s.clone().into_pyobject(py)?.into_any(),
                None => value.clone(),
            };
            let result = lark.getattr("Token")?.call((kind, spelling), Some(&kw))?;
            result.setattr("value", value)?;
            Ok(result)
        }
        "lark.Tree" => lark.getattr("Tree")?.call((), Some(&kw)),
        "lark.tree.Meta" => {
            let result = py.import("lark.tree")?.getattr("Meta")?.call0()?;
            for (name, value) in kw.iter() {
                result.setattr(name.cast::<pyo3::types::PyString>()?, value)?;
            }
            Ok(result)
        }
        _ => Err(pyo3::exceptions::PyTypeError::new_err(
            "unsupported runtime object class",
        )),
    }
}
