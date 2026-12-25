//! Bindings for `bela_codegen` (SymPy's `sympy.codegen`): the
//! constructors, fields and methods of the AST classes, bound by
//! `python/sympy_bela/codegen`. The extension module `sympy_bela._sympy_bela.codegen`.
//!
//! Each class of `python/sympy_bela/codegen` registers itself with
//! `register_classes`, which records its `CodegenClass` on it and gives it
//! SymPy's class attributes (`_fields`, `defaults`, `not_in_args`, the
//! `_construct_<field>` constructors) and a property per field. A Python
//! subclass the user writes is a user class (an opaque node): its
//! instances are built by the same `Token.__new__`, reading its class
//! attributes.
use bela_codegen::prelude::TokenContext as _;
#[allow(unused_imports)]
use bela_codegen::prelude::*;

mod args;
mod methods;
mod printing;
mod rewriting;

use bela_codegen::CodegenClass;
use bela_codegen::fields::Ctor;
use bela_codegen::fields::FieldDefault;
use bela_codegen::fields::{self};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple, PyType};

pub(crate) use args::{PyEnv, done, to_arg};

use crate::{Out, ctx};

/// The attribute holding a native class's `CodegenClass` index, in the
/// class's own dict (a user subclass doesn't have its own).
const CLASS_ATTR: &str = "_bela_codegen";

/// The `CodegenClass` of a registered class (`None` for a user class).
pub(crate) fn native_class(cls: &Bound<'_, PyType>) -> PyResult<Option<CodegenClass>> {
    let d = crate::core::basic::vars(cls.as_any())?;
    Ok(match d.get_item(CLASS_ATTR) {
        Ok(v) if !v.is_none() => {
            let i: usize = v.extract()?;
            CodegenClass::ALL.get(i).copied()
        }
        _ => None,
    })
}

/// A field's constructor, SymPy's `_construct_<field>`: a callable class
/// attribute.
#[pyclass(
    frozen,
    module = "sympy_bela._sympy_bela.codegen",
    name = "constructor"
)]
struct Constructor {
    class: CodegenClass,
    field: usize,
}

#[pymethods]
impl Constructor {
    fn __call__(&self, py: Python<'_>, arg: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let a = to_arg(arg)?;
        let env = PyEnv { py };
        match bela_codegen::legacy::construct_field(ctx(), self.class, self.field, a, &env)
            .map_err(crate::err)?
        {
            bela_codegen::legacy::FieldConstruction::Text(value) => {
                Ok(PyString::new(py, &value.map_err(crate::err)?)
                    .into_any()
                    .unbind())
            }
            bela_codegen::legacy::FieldConstruction::Expr(result) => {
                Ok(Out(done(py, result)?).into_pyobject(py)?.unbind())
            }
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "<constructor of {}.{}>",
            self.class.name(),
            fields::fields(self.class)[self.field].name
        )
    }
}

/// A field of a native class as a property.
#[pyclass(frozen, module = "sympy_bela._sympy_bela.codegen", name = "field")]
struct FieldGetter {
    name: String,
}

#[pymethods]
impl FieldGetter {
    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _cls: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match obj {
            None => Ok(slf.clone().into_any()),
            Some(o) => getfield(o, &slf.get().name),
        }
    }
}

/// The default value of a field.
fn default_value(py: Python<'_>, d: FieldDefault) -> PyResult<Py<PyAny>> {
    let c = ctx();
    let e = match d {
        FieldDefault::Required | FieldDefault::NoneToken => c.none_token(),
        FieldDefault::EmptyTuple => c.tuple(&[]).map_err(crate::err)?,
        FieldDefault::Untyped => c.codegen_type(CodegenClass::Type, "untyped"),
        FieldDefault::One => c.one(),
        FieldDefault::False => c.special(bela_core::Special::False),
    };
    Ok(Out(e).into_pyobject(py)?.unbind())
}

/// `register_classes(module, classes)`: record the native classes of a
/// `sympy.codegen` module (a dict from class name to class) and give them
/// SymPy's class attributes.
#[pyfunction]
fn register_classes(module: &str, classes: &Bound<'_, PyDict>) -> PyResult<()> {
    let py = classes.py();
    let more = PyDict::new(py);
    let set = py.get_type::<PyType>().getattr("__setattr__")?;
    let mut natives = vec![];
    for (name, cls) in classes.iter() {
        let name: String = name.extract()?;
        let cls = cls.cast_into::<PyType>()?;
        let c = CodegenClass::from_module_name(module, &name).ok_or_else(|| {
            PyValueError::new_err(format!("{module}.{name} is not a codegen class"))
        })?;
        let index = CodegenClass::ALL
            .iter()
            .position(|k| *k == c)
            .expect("listed");
        set.call1((&cls, CLASS_ATTR, index))?;
        more.set_item(c.registry_key(), &cls)?;
        natives.push((c, cls));
    }
    // The classes are registered before their defaults are made.
    crate::_register_more(&more)?;
    for (c, cls) in natives {
        if !c.is_token() {
            continue;
        }
        let fs = fields::fields(c);
        let names: Vec<&str> = fs.iter().map(|f| f.name).collect();
        set.call1((&cls, "_fields", PyTuple::new(py, &names)?))?;
        let defaults = PyDict::new(py);
        for f in fields::defaults_order(c) {
            defaults.set_item(f.name, default_value(py, f.default)?)?;
        }
        set.call1((&cls, "defaults", defaults))?;
        let not_in: Vec<&str> = if c.is_string() { vec!["text"] } else { vec![] };
        set.call1((&cls, "not_in_args", PyList::new(py, not_in)?))?;
        let own = crate::core::basic::vars(cls.as_any())?;
        for (i, f) in fs.iter().enumerate() {
            if f.ctor != Ctor::Raw {
                let k = format!("_construct_{}", f.name);
                let ctor = Bound::new(py, Constructor { class: c, field: i })?;
                set.call1((&cls, k, ctor))?;
            }
            if !own.contains(f.name)? {
                let g = Bound::new(
                    py,
                    FieldGetter {
                        name: f.name.to_string(),
                    },
                )?;
                set.call1((&cls, f.name, g))?;
            }
        }
    }
    Ok(())
}

/// The value of field `name` of a codegen object (or `AttributeError`).
pub(crate) fn getfield<'py>(obj: &Bound<'py, PyAny>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    let value = crate::native::convert::retained_value(obj);
    let value = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_vc1_codegen_fields::getfield_with(
            c,
            &value,
            name,
            &printing::Codec(py),
        )
    })?;
    crate::native::value_to_py(py, value, None)
}

/// `Token.__getattr__`: a field of a user subclass.
#[pyfunction]
#[pyo3(name = "getfield")]
fn getfield_py<'py>(obj: &Bound<'py, PyAny>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    getfield(obj, name)
}

/// `cls(*args, **kwargs)` for a codegen class (`Token.__new__` and the
/// other classes' `__new__`).
#[pyfunction]
#[pyo3(signature = (cls, *args, **kwargs))]
fn codegen_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let Some(c) = native_class(cls)? else {
        return user_token_new(cls, args, kwargs);
    };
    let env = PyEnv { py };
    let raw = crate::native::convert::retained_value;
    let a: Vec<_> = args.iter().map(|value| raw(&value)).collect();
    let kw = kwargs
        .map(|kwargs| {
            kwargs
                .iter()
                .map(|(key, value)| Ok((key.extract::<String>()?, raw(&value))))
                .collect::<PyResult<Vec<_>>>()
        })
        .transpose()?
        .unwrap_or_default();
    let r = crate::native::with_ctx(py, |context| {
        bela_native::ops::slim_vc1_codegen_arguments::construct_with(
            context,
            c,
            &a,
            &kw,
            &crate::geometry::Codec(py),
            &env,
        )
    })?;
    let e = done(py, r)?;
    Out(e).into_pyobject(py)
}

struct UserCodec<'py> {
    view: printing::Codec<'py>,
}
impl UserCodec<'_> {
    fn object(&self, value: &bela_native::Value) -> PyResult<Bound<'_, PyAny>> {
        crate::native::value_to_py(self.view.0, value.clone(), None)
    }
}
fn user_foreign(error: PyErr) -> bela_native::NativeError {
    crate::foreign_errors::foreign(error).into()
}
impl bela_native::ops::slim_vc1_codegen_user::Codec for UserCodec<'_> {
    fn view(&self) -> &dyn bela_native::ops::slim_vc1_codegen_printing::Codec {
        &self.view
    }
    fn basic_new(&self, _: &bela_native::Ctx<'_>) -> bela_native::Result<bela_native::Value> {
        let value = crate::core::classes::basic(self.view.0)
            .and_then(|class| class.getattr("__new__"))
            .map_err(user_foreign)?;
        Ok(crate::native::convert::retained_value(&value))
    }
    fn subclass(
        &self,
        _: &bela_native::Ctx<'_>,
        class: &bela_native::Value,
        base: &bela_native::Value,
    ) -> bela_native::Result<bool> {
        let class = self.object(class).map_err(user_foreign)?;
        class
            .cast::<PyType>()
            .map_err(|error| user_foreign(error.into()))?
            .is_subclass(&self.object(base).map_err(user_foreign)?)
            .map_err(user_foreign)
    }
    fn copy_dict(
        &self,
        _: &bela_native::Ctx<'_>,
        value: &bela_native::Value,
    ) -> bela_native::Result<bela_native::Value> {
        let value = self.object(value).map_err(user_foreign)?;
        let value = value
            .cast::<PyDict>()
            .map_err(|error| user_foreign(error.into()))?
            .copy()
            .map_err(user_foreign)?;
        Ok(crate::native::convert::retained_value(value.as_any()))
    }
    fn expression(
        &self,
        _: &bela_native::Ctx<'_>,
        expression: bela_core::Expr,
    ) -> bela_native::Result<bela_native::Value> {
        let value = Out(expression)
            .into_pyobject(self.view.0)
            .map_err(user_foreign)?;
        Ok(crate::native::convert::retained_value(&value))
    }
    fn hidden_text(
        &self,
        _: &bela_native::Ctx<'_>,
        value: &bela_native::Value,
    ) -> bela_native::Result<String> {
        self.object(value)
            .map_err(user_foreign)?
            .str()
            .and_then(|value| value.extract())
            .map_err(user_foreign)
    }
    fn keys(
        &self,
        _: &bela_native::Ctx<'_>,
        value: &bela_native::Value,
    ) -> bela_native::Result<Vec<String>> {
        let value = self.object(value).map_err(user_foreign)?;
        value
            .cast::<PyDict>()
            .map_err(|error| user_foreign(error.into()))?
            .keys()
            .iter()
            .map(|value| value.extract().map_err(user_foreign))
            .collect()
    }
}

/// `Token.__new__(cls, *args, **kwargs)` for a user subclass: its
/// `_fields`, `defaults`, `not_in_args` and `_construct_<field>`.
fn user_token_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let raw = crate::native::convert::retained_value;
    let args = args.iter().map(|value| raw(&value)).collect::<Vec<_>>();
    let kwargs = kwargs
        .map(|kwargs| raw(kwargs.as_any()))
        .unwrap_or(bela_native::Value::None);
    let codec = UserCodec {
        view: printing::Codec(py),
    };
    let value = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_vc1_codegen_user::construct(
            c,
            &raw(cls.as_any()),
            &args,
            &kwargs,
            &codec,
        )
    })?;
    crate::native::value_to_py(py, value, None)
}

/// `is_Atom` of a token: no fields (a string is always an atom).
#[pyfunction]
fn is_atom(obj: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = obj.py();
    let value = crate::native::convert::retained_value(obj);
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_vc1_codegen_user::is_atom(c, &value, &printing::Codec(py))
    })
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(m, "codegen", |s| {
        s.add_class::<Constructor>()?;
        s.add_class::<FieldGetter>()?;
        s.add_function(wrap_pyfunction!(register_classes, s)?)?;
        s.add_function(wrap_pyfunction!(codegen_new, s)?)?;
        s.add_function(wrap_pyfunction!(getfield_py, s)?)?;
        s.add_function(wrap_pyfunction!(is_atom, s)?)?;
        s.add_function(wrap_pyfunction!(printing::sympyrepr, s)?)?;
        rewriting::register(s)?;
        methods::register(s)
    })?;
    Ok(())
}
