//! Objects host services, expanded at the host declaration.

#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
macro_rules! methods_0 {
    () => {
        fn record_protocol(
            &self,
            value: Option<&Value>,
            profile: &'static bela_native::object::record_protocol::Protocol,
        ) -> Result<bool, NativeError> {
            record_protocol::probe(self, value, profile).map_err(py_err)
        }
        fn record_globals(
            &self,
            module: &'static str,
            names: &'static [&'static str],
        ) -> Result<bool, NativeError> {
            Ok(record_protocol::globals(self.py, module, names))
        }
        fn record_batch(
            &self,
            batch: &bela_native::object::record_protocol::DictBatch<'_>,
        ) -> Result<Option<Value>, NativeError> {
            record_protocol::batch(self, batch).map_err(py_err)
        }
        fn closed_record_assembly(
            &self,
            body: &mut dyn FnMut() -> Result<Value, NativeError>,
        ) -> Result<Option<Value>, NativeError> {
            struct Resume(bool);
            impl Drop for Resume {
                fn drop(&mut self) {
                    if self.0 {
                        unsafe {
                            pyo3::ffi::PyGC_Enable();
                        }
                    }
                }
            }
            // SAFETY: attached throughout this synchronous, owner-proved
            // callback-free body. GC state is restored even while unwinding.
            let _resume = Resume(unsafe { pyo3::ffi::PyGC_Disable() } != 0);
            body().map(Some)
        }
        fn immutable_scalar_hash(
            &self,
            value: &Value,
            integer_result: bool,
        ) -> Result<Option<i64>, NativeError> {
            let object = self.obj(value)?;
            let integer = object.is_exact_instance_of::<pyo3::types::PyInt>();
            let scalar = integer
                || (!integer_result
                    && (object.is_exact_instance_of::<pyo3::types::PyBool>()
                        || object.is_exact_instance_of::<pyo3::types::PyFloat>()
                        || object.is_exact_instance_of::<pyo3::types::PyString>()
                        || object.is_exact_instance_of::<pyo3::types::PyBytes>()
                        || object.is_none()));
            if integer_result && integer {
                // A tp_hash result fitting Py_hash_t is accepted directly;
                // only overflow falls back to the integer's numeric hash.
                // Exact int: use its checked machine-word codec directly,
                // without allocating an intermediate arbitrary-precision value.
                // Overflow is reported separately and does not set an error.
                let mut overflow = 0;
                let word = unsafe {
                    pyo3::ffi::PyLong_AsLongLongAndOverflow(object.as_ptr(), &mut overflow)
                };
                if unsafe { !pyo3::ffi::PyErr_Occurred().is_null() } {
                    return Err(py_err(PyErr::fetch(self.py)));
                }
                if overflow == 0 {
                    return Ok(Some(if word == -1 { -2 } else { word }));
                }
            }
            if scalar {
                object.hash().map(|h| Some(h as i64)).map_err(py_err)
            } else {
                Ok(None)
            }
        }
        fn language_builtin(&self, value: &Value, name: &str) -> Result<bool, NativeError> {
            if let Value::Builtin(selected) = value {
                return Ok(*selected == name);
            }
            let object = self.obj(value)?;
            Ok(match name {
                "tuple" => object.is(self.py.get_type::<pyo3::types::PyTuple>()),
                "range" => object.is(self.py.get_type::<pyo3::types::PyRange>()),
                "zip" => object.as_ptr() == std::ptr::addr_of_mut!(pyo3::ffi::PyZip_Type).cast(),
                "sorted" => {
                    use pyo3::ffi;
                    use pyo3::types::PyStringMethods;
                    object.get_type().as_ptr()
                        == std::ptr::addr_of_mut!(ffi::PyCFunction_Type).cast()
                        && self.module("builtins").is_ok_and(|module| {
                            // SAFETY: object is an exact PyCFunction and is live.
                            (unsafe { ffi::PyCFunction_GetSelf(object.as_ptr()) })
                                == module.as_ptr()
                        })
                        && object
                            .getattr(pyo3::intern!(self.py, "__name__"))
                            .is_ok_and(|name| {
                                name.cast::<pyo3::types::PyString>().is_ok_and(|name| {
                                    name.to_str().is_ok_and(|name| name == "sorted")
                                })
                            })
                }
                _ => false,
            })
        }

        fn fresh_list(&self, values: Vec<Value>) -> Result<Value, NativeError> {
            let values = values
                .iter()
                .map(|value| self.obj(value))
                .collect::<Result<Vec<_>, _>>()?;
            let list = pyo3::types::PyList::new(self.py, values).map_err(py_err)?;
            Ok(super::free_groups::raw(list.into_any()))
        }

        fn record_profile(
            &self,
            value: &Value,
            profile: &bela_native::record::Profile<'_>,
        ) -> Result<Option<bela_native::record::State>, NativeError> {
            super::record_profile::probe(&self.obj(value)?, profile).map_err(py_err)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn has_class_member(&self, value: &Value, name: &str) -> Result<bool, NativeError> {
            self.obj(value)?.get_type().hasattr(name).map_err(py_err)
        }

        fn instance_of(&self, value: &Value, class: &Value) -> Result<bool, NativeError> {
            let class = self.obj(class)?;
            if self.obj(value)?.is_instance(&class).map_err(py_err)? {
                return Ok(true);
            }
            // Two existing immutable ANP carriers share the Source mathematical
            // class. Only the canonical sealed Rust class gets this alias bridge;
            // runtime replacements and their __instancecheck__ remain authoritative.
            if class.is(self.py.get_type::<crate::polys::polyclasses::anp::PyANP>()) {
                return Ok(self.anp_value(value)?.is_some());
            }
            Ok(false)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn scalar_slot_is_default(
            &self,
            value: &Value,
            canonical: &Value,
            slot: &str,
        ) -> Result<bool, NativeError> {
            super::scalar_slots::is_default(&self.obj(value)?, &self.obj(canonical)?, slot)
                .map_err(py_err)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn set_member_override(&self, source: &Value, name: &str) -> Result<bool, NativeError> {
            let object = self.obj(source)?;
            let actual = match object.get_type().getattr(name) {
                Ok(member) => member,
                Err(error)
                    if error.is_instance_of::<pyo3::exceptions::PyAttributeError>(self.py) =>
                {
                    return Ok(false);
                }
                Err(error) => return Err(py_err(error)),
            };
            let base = self
                .py
                .import("sympy_bela.sets")
                .and_then(|m| m.getattr("Set"))
                .map_err(py_err)?;
            match base.getattr(name) {
                Ok(default) => Ok(!actual.is(&default)),
                Err(error)
                    if error.is_instance_of::<pyo3::exceptions::PyAttributeError>(self.py) =>
                {
                    Ok(true)
                }
                Err(error) => Err(py_err(error)),
            }
        }

        fn overrides(&self, v: &Value, name: &str) -> bool {
            dispatch::overrides(self, v, name)
        }

        fn set_attribute_batch(
            &self,
            value: &Value,
            fields: &[(&str, Value)],
        ) -> Result<bool, NativeError> {
            // Native instance hooks are dispatched by object::attr, not here.
            if !matches!(value, Value::Foreign(_)) {
                return Ok(false);
            }
            let object = self.obj(value)?;
            for (name, value) in fields {
                let value = self.obj(value)?;
                // This batch is ordinary sequential language setattr, not a
                // native-record descriptor batch. Let CPython select the live
                // setter on EVERY write (and after each value conversion).
                object.setattr(self.name(name), value).map_err(py_err)?;
            }
            Ok(true)
        }

        fn set_attr(&self, v: &Value, name: &str, value: Value) -> Result<(), NativeError> {
            let object = self.obj(v)?;
            let value = self.obj(&value)?;
            if super::record_field::direct_set(&object, name, &value).map_err(py_err)? {
                return Ok(());
            }
            object.setattr(self.name(name), value).map_err(py_err)
        }

        fn del_attr(&self, v: &Value, name: &str) -> Result<(), NativeError> {
            self.obj(v)?.delattr(self.name(name)).map_err(py_err)
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn native_instance_spec(
            &self,
            value: &Value,
        ) -> Result<Option<&'static bela_native::object::class::ClassSpec>, NativeError> {
            if let Some(object) = foreign(self.py, value) {
                return super::classes::native_spec(&object.get_type()).map_err(py_err);
            }
            bela_native::NativeHost.native_instance_spec(value)
        }

        fn native_class_object(
            &self,
            spec: &'static bela_native::object::class::ClassSpec,
        ) -> Result<Option<Value>, NativeError> {
            let class = match super::classes::get(self.py, spec.key).map_err(py_err)? {
                Some(class) => Some(class),
                None => super::classes::get(self.py, spec.name).map_err(py_err)?,
            };
            Ok(class.map(super::free_groups::raw))
        }

        fn adopt(&self, v: &Value) -> Result<Value, NativeError> {
            let Some(object) = super::convert::foreign(self.py, v) else {
                return Ok(v.clone());
            };
            Ok(match super::object::adopt(&object).map_err(py_err)? {
                Some(handle) => Value::Shared(handle),
                None => v.clone(),
            })
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        fn is_runtime_object(&self, v: &Value, class: &str) -> Result<bool, NativeError> {
            if let Value::RuntimeObject(o) = v {
                return Ok(o.class == class);
            }
            super::runtime_objects::is_instance(&self.obj(v)?, class).map_err(py_err)
        }
        fn object_snapshot(
            &self,
            v: &Value,
            class: &str,
        ) -> Result<Option<std::sync::Arc<bela_native::runtime_object::RuntimeObject>>, NativeError>
        {
            if let Value::RuntimeObject(o) = v {
                return Ok((o.class == class).then(|| o.clone()));
            }
            super::runtime_objects::snapshot(&self.obj(v)?, class).map_err(py_err)
        }

        fn borrow_attr(&self, v: &Value, name: &str) -> Result<Value, NativeError> {
            let object = self.obj(v)?;
            let field = crate::polys::agca::stored_field(&object, name)
                .unwrap_or_else(|| object.getattr(self.name(name)))
                .map_err(py_err)?;
            Ok(super::free_groups::raw(field))
        }
        fn optional_attribute(
            &self,
            value: &Value,
            name: &str,
        ) -> Result<Option<Value>, NativeError> {
            let object = self.obj(value)?;
            // PyObject_GetOptionalAttr: an absent attribute is None without an
            // AttributeError being built (other errors still propagate).
            match crate::attr::getattr_opt(&object, &self.name(name)) {
                Ok(field) => Ok(field.map(super::free_groups::raw)),
                Err(error) => Err(py_err(error)),
            }
        }
        fn get_attr(&self, v: &Value, name: &str) -> Result<Value, NativeError> {
            dispatch::get_attr(self, v, name)
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
        fn class_metadata_value(&self, value: Value) -> bela_native::Result<Value> {
            if matches!(value, Value::ClassIdentity(_)) {
                return Ok(value);
            }
            let object = self.obj(&value)?;
            if object.cast::<pyo3::types::PyType>().is_ok() {
                Ok(Value::ClassIdentity(
                    super::class_identity::capture(&object).map_err(py_err)?,
                ))
            } else {
                super::convert::to_value(&object).map_err(py_err)
            }
        }

        fn class_identity(
            &self,
            value: &Value,
        ) -> Result<bela_native::class_identity::Class, NativeError> {
            if let Value::ClassIdentity(class) = value {
                return Ok(class.clone());
            }
            let object = self.obj(value)?;
            super::class_identity::capture(&object).map_err(py_err)
        }

        fn general_instance(
            &self,
            value: &Value,
        ) -> bela_native::Result<Option<bela_native::shared::SharedObject>> {
            if let Value::Shared(object) = value {
                return Ok(bela_native::object::instance::of(value)
                    .is_some()
                    .then(|| object.clone()));
            }
            super::object::adopt_view(&self.obj(value)?).map_err(py_err)
        }

        fn has_general_instance(&self, value: &Value) -> bela_native::Result<bool> {
            let Some(object) = foreign(self.py, value) else {
                return Ok(self.general_instance(value)?.is_some());
            };
            let class = object.get_type();
            let spec = super::classes::native_spec(&class).map_err(py_err)?;
            // Metadata initialization may allocate. If it reentered and changed
            // the actual class, retain the ordinary adoption path's decision.
            if !object.get_type().is(&class) {
                return Ok(self.general_instance(value)?.is_some());
            }
            Ok(spec.is_some_and(|spec| {
                !matches!(
                    bela_native::object::class::layout(spec),
                    bela_native::object::class::Layout::BasicBacked
                        | bela_native::object::class::Layout::BasicSlots { .. }
                )
            }))
        }

        fn shared_object(
            &self,
            v: &Value,
        ) -> bela_native::Result<Option<bela_native::shared::SharedObject>> {
            if let Value::Shared(o) = v {
                return Ok(Some(o.clone()));
            }
            let object = self.obj(v)?;
            if let Some(owner) = super::object::adopt(&object).map_err(py_err)? {
                return Ok(Some(owner));
            }
            super::shared::extract(&object).map_err(py_err)
        }
    };
}

pub(in super::super) use methods_6;

macro_rules! methods_7 {
    () => {
        fn native_attributes(&self, value: &Value, names: &[&str]) -> bool {
            polys::native_attributes(self, value, names)
        }
    };
}

pub(in super::super) use methods_7;

macro_rules! methods_8 {
    () => {
        fn op_attribute(
            &self,
            op: &'static bela_native::Op,
            name: &str,
        ) -> Result<Option<Value>, NativeError> {
            dispatch::op_attribute(self, op, name)
        }
    };
}

pub(in super::super) use methods_8;

macro_rules! methods_9 {
    () => {
        fn has_attr(&self, v: &Value, name: &str) -> bool {
            inspection::has_attr(self, v, name)
        }

        fn flag(&self, v: &Value, name: &str) -> bool {
            inspection::flag(self, v, name)
        }

        fn truthy_class_attribute(&self, v: &Value, name: &str) -> Result<bool, NativeError> {
            if let Value::Expr(expression) = v {
                return crate::core::classes::truthy_class_attr(self.py, expression, name)
                    .map_err(py_err);
            }
            self.obj(v)?
                .get_type()
                .getattr(name)
                .and_then(|value| value.is_truthy())
                .map_err(py_err)
        }

        fn defines(&self, v: &Value, name: &str) -> bool {
            inspection::defines(self, v, name)
        }
    };
}

pub(in super::super) use methods_9;

macro_rules! methods_10 {
    () => {
        fn subclass_of(&self, class: &Value, base: &Value) -> Result<bool, NativeError> {
            let class = self.obj(class)?;
            let base = self.obj(base)?;
            // CPython supplies type/union/custom-__bases__ semantics and the
            // original exception. No mathematical or interval decisions live here.
            let result = unsafe { pyo3::ffi::PyObject_IsSubclass(class.as_ptr(), base.as_ptr()) };
            if result < 0 {
                Err(py_err(PyErr::fetch(self.py)))
            } else {
                Ok(result != 0)
            }
        }
        fn instance_class_name(&self, value: &Value) -> Result<String, NativeError> {
            self.obj(value)?
                .getattr("__class__")
                .and_then(|class| class.getattr("__name__"))
                .and_then(|name| name.extract())
                .map_err(py_err)
        }

        fn type_mro_names(&self, value: &Value) -> Result<Vec<String>, NativeError> {
            let object = self.obj(value)?;
            let result = (|| -> PyResult<Vec<String>> {
                object
                    .get_type()
                    .call_method0("mro")?
                    .try_iter()?
                    .map(|class| class?.getattr("__name__")?.extract())
                    .collect()
            })();
            result.map_err(py_err)
        }

        fn is_type(&self, v: &Value) -> bool {
            inspection::is_type(self, v)
        }

        fn class_of(&self, v: &Value) -> Result<Value, NativeError> {
            inspection::class_of(self, v)
        }

        fn instances(&self, nodes: &[Expr], classes: &[Value]) -> Result<Vec<bool>, NativeError> {
            inspection::instances(self, nodes, classes)
        }
    };
}

pub(in super::super) use methods_10;
