//! Containers host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn mapping_iteration_entry(
            &self,
            state: &bela_native::shared_map::State,
            version: (u64, usize),
            index: usize,
        ) -> Result<Option<(Value, Value)>, NativeError> {
            bela_native::shared_map::iteration_entry_runtime(state, version, index, true)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn runtime_mapping_keys(&self) -> bool {
            true
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn mutable_mapping_set(
            &self,
            mapping: &Value,
            key: &Value,
            value: &Value,
        ) -> Result<(), NativeError> {
            let key = self.obj(key)?;
            let value = self.obj(value)?;
            if let Value::Shared(o) = mapping
                && let Some(state) = o.typed::<bela_native::shared_map::Mapping>()
            {
                return super::shared_map::set(&state, &key, &value).map_err(py_err);
            }
            self.obj(mapping)?.set_item(key, value).map_err(py_err)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn unpack_mapping_into(
            &self,
            target: &Value,
            mapping: &Value,
        ) -> Result<bool, NativeError> {
            let target = self.obj(target)?;
            let mapping = self.obj(mapping)?;
            // Exact dicts can be merged without passing through mapping hooks.
            // For other objects use the interpreter's {**mapping} opcode: its
            // handling of AttributeError from keys/subscription changed in 3.15.
            let mapping = if mapping.is_exact_instance_of::<pyo3::types::PyDict>() {
                mapping
            } else {
                static UNPACK: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
                let unpack = UNPACK
                    .get_or_try_init(self.py, || -> PyResult<Py<PyAny>> {
                        let module = pyo3::types::PyModule::from_code(
                            self.py,
                            c"def unpack(mapping):\n    return {**mapping}\n",
                            c"<native mapping unpack>",
                            c"_native_mapping_unpack",
                        )?;
                        Ok(module.getattr("unpack")?.unbind())
                    })
                    .map_err(py_err)?;
                unpack.bind(self.py).call1((mapping,)).map_err(py_err)?
            };
            // SAFETY: obj publishes an engine dictionary as the exact runtime dict;
            // both references remain live. PyDict_Update selects Python's mapping
            // protocol, including dict-subclass iterator fast paths, not pair input.
            let code = unsafe { pyo3::ffi::PyDict_Update(target.as_ptr(), mapping.as_ptr()) };
            if code < 0 {
                return Err(py_err(PyErr::fetch(self.py)));
            }
            Ok(true)
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn is_sequence(&self, value: &Value) -> Result<bool, NativeError> {
            inspection::is_sequence(self, value)
        }

        fn tuple_value(&self, value: &Value) -> Result<Value, NativeError> {
            collections::tuple_value(self, value)
        }

        fn tuple_items(&self, value: &Value) -> Result<Vec<Value>, NativeError> {
            collections::tuple_items(self, value)
        }
        fn is_list_tuple(&self, value: &Value) -> Result<bool, NativeError> {
            let value = self.obj(value)?;
            Ok(value.is_instance_of::<pyo3::types::PyList>()
                || value.is_instance_of::<pyo3::types::PyTuple>())
        }

        fn is_tuple(&self, value: &Value) -> Result<bool, NativeError> {
            Ok(self.obj(value)?.cast::<pyo3::types::PyTuple>().is_ok())
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        fn list_value(&self, value: &Value) -> Result<Value, NativeError> {
            self.py
                .get_type::<pyo3::types::PyList>()
                .call1((self.obj(value)?,))
                .map(super::free_groups::raw)
                .map_err(py_err)
        }

        fn dictionary(&self, items: Vec<(Value, Value)>) -> Result<Value, NativeError> {
            collections::dictionary(self, items)
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
        fn own_container(&self, value: &Value) -> Result<Value, NativeError> {
            if !matches!(
                value,
                Value::Foreign(_) | Value::List(_) | Value::Tuple(_) | Value::Dict(_)
            ) {
                return Ok(value.clone());
            }
            let object = self.obj(value)?;
            if object.is_exact_instance_of::<pyo3::types::PyList>()
                || object.is_exact_instance_of::<pyo3::types::PyTuple>()
                || object.is_exact_instance_of::<pyo3::types::PyDict>()
            {
                super::physics_data::encode(&object).map_err(py_err)
            } else {
                Ok(value.clone())
            }
        }
    };
}

pub(in super::super) use methods_6;

macro_rules! methods_7 {
    () => {
        fn exact_expr_sequence(
            &self,
            value: &Value,
            class: &str,
            child: Option<(usize, &str)>,
        ) -> Result<Option<Vec<Value>>, NativeError> {
            let Some(object) = super::convert::foreign(self.py, value) else {
                return bela_native::NativeHost.exact_expr_sequence(value, class, child);
            };
            let objects: Vec<_> = if let Ok(items) = object.cast_exact::<pyo3::types::PyList>() {
                items.iter().collect()
            } else if let Ok(items) = object.cast_exact::<pyo3::types::PyTuple>() {
                items.iter().collect()
            } else {
                return Ok(None);
            };
            let Some(class) = crate::wrappers::registered_class(self.py, class) else {
                return Ok(None);
            };
            let child_class =
                child.and_then(|(_, name)| crate::wrappers::registered_class(self.py, name));
            if child.is_some() && child_class.is_none() {
                return Ok(None);
            }
            let mut values = Vec::with_capacity(objects.len());
            for object in objects {
                if !object.get_type().is(&class) {
                    return Ok(None);
                }
                let Ok(expr) = object.cast::<crate::PyExpr>() else {
                    return Ok(None);
                };
                let expr = crate::operand(expr);
                if let Some((index, _)) = child {
                    let Some(argument) = expr.args().get(index) else {
                        return Ok(None);
                    };
                    let argument =
                        super::convert::to_py(self.py, Value::Expr(argument.clone()), None)
                            .map_err(py_err)?;
                    if !argument
                        .get_type()
                        .is(child_class.as_ref().expect("checked child class"))
                    {
                        return Ok(None);
                    }
                }
                values.push(Value::Expr(expr));
            }
            Ok(Some(values))
        }
    };
}

pub(in super::super) use methods_7;

macro_rules! methods_8 {
    () => {
        fn allocate_set_class(
            &self,
            class: &Value,
            expression: &bela_core::Expr,
        ) -> Result<Value, NativeError> {
            let class = self.obj(class)?;
            let class = class
                .cast::<pyo3::types::PyType>()
                .map_err(|e| py_err(e.into()))?;
            let arguments = pyo3::types::PyTuple::new(
                self.py,
                expression.args().iter().cloned().map(crate::Out),
            )
            .map_err(py_err)?;
            let value = crate::core::basic::basic_new_from(class, &arguments).map_err(py_err)?;
            Ok(Value::Foreign(std::sync::Arc::new(super::convert::PyObj(
                value.unbind(),
            ))))
        }
    };
}

pub(in super::super) use methods_8;

macro_rules! methods_9 {
    () => {
        fn del_item_object(&self, v: &Value, k: &Value) -> Result<(), NativeError> {
            self.obj(v)?.del_item(self.obj(k)?).map_err(py_err)
        }

        fn contains_object(&self, v: &Value, k: &Value) -> Result<bool, NativeError> {
            self.obj(v)?.contains(self.obj(k)?).map_err(py_err)
        }

        fn len_object(&self, v: &Value) -> Result<usize, NativeError> {
            self.obj(v)?.len().map_err(py_err)
        }
    };
}

pub(in super::super) use methods_9;

macro_rules! methods_10 {
    () => {
        fn exports_containers(&self) -> bool {
            true
        }
    };
}

pub(in super::super) use methods_10;

macro_rules! methods_11 {
    () => {
        fn container_builder(
            &self,
        ) -> Result<Box<dyn bela_native::object::export::Builder + '_>, NativeError> {
            Ok(Box::new(super::object::Builder::new(self.py)))
        }
    };
}

pub(in super::super) use methods_11;

macro_rules! methods_12 {
    () => {
        fn sequence_abc(&self, v: &Value) -> Result<bool, NativeError> {
            let cls = self
                .py
                .import("collections.abc")
                .and_then(|m| m.getattr("Sequence"))
                .map_err(py_err)?;
            self.obj(v)?.is_instance(&cls).map_err(py_err)
        }
        fn sequence_len(&self, v: &Value) -> Result<usize, NativeError> {
            if matches!(
                v,
                Value::List(_)
                    | Value::Tuple(_)
                    | Value::Bytes(_)
                    | Value::Str(_)
                    | Value::Dict(_)
                    | Value::Set(_)
                    | Value::FrozenSet(_)
            ) {
                return bela_native::NativeHost.sequence_len(v);
            }
            self.obj(v)?.len().map_err(py_err)
        }
        fn scalar_sequence(&self, value: &Value) -> Result<Option<Vec<Value>>, NativeError> {
            let Some(object) = super::convert::foreign(self.py, value) else {
                return bela_native::NativeHost.scalar_sequence(value);
            };
            if let Ok(text) = object.cast_exact::<pyo3::types::PyString>() {
                return Ok(text
                    .extract::<String>()
                    .ok()
                    .map(|text| text.chars().map(|ch| Value::str(&ch.to_string())).collect()));
            }
            if let Ok(bytes) = object.cast_exact::<pyo3::types::PyBytes>() {
                return Ok(Some(
                    bytes
                        .as_bytes()
                        .iter()
                        .map(|b| Value::int(i64::from(*b)))
                        .collect(),
                ));
            }
            let items: Vec<_> = if let Ok(items) = object.cast_exact::<pyo3::types::PyList>() {
                items.iter().collect()
            } else if let Ok(items) = object.cast_exact::<pyo3::types::PyTuple>() {
                items.iter().collect()
            } else {
                return Ok(None);
            };
            if !items.iter().all(|item| {
                item.is_none()
                    || item.is_exact_instance_of::<pyo3::types::PyBool>()
                    || item.is_exact_instance_of::<pyo3::types::PyInt>()
                    || item.is_exact_instance_of::<pyo3::types::PyFloat>()
                    || item.is_exact_instance_of::<pyo3::types::PyString>()
                    || item.is_exact_instance_of::<pyo3::types::PyBytes>()
            }) {
                return Ok(None);
            }
            // A lone-surrogate string cannot be projected to UTF-8. Keep the
            // raw sequence in that case instead of changing its equality results.
            Ok(items
                .iter()
                .map(|item| {
                    if item.is_exact_instance_of::<pyo3::types::PyString>() {
                        Ok(Value::str(&item.extract::<String>()?))
                    } else {
                        super::convert::to_value(item)
                    }
                })
                .collect::<PyResult<Vec<_>>>()
                .ok())
        }
    };
}

pub(in super::super) use methods_12;

macro_rules! methods_13 {
    () => {
        fn set_item_object(
            &self,
            ctx: &bela_native::Ctx<'_>,
            value: &mut Value,
            index: &Value,
            item: Value,
        ) -> Result<(), NativeError> {
            if let Some(object) = super::convert::foreign(self.py, value) {
                return object
                    .set_item(self.obj(index)?, self.obj(&item)?)
                    .map_err(py_err);
            }
            let index = if let Some(object) = super::convert::foreign(self.py, index) {
                if object.is_exact_instance_of::<pyo3::types::PyInt>()
                    || object.is_exact_instance_of::<pyo3::types::PyBool>()
                    || object.is_instance_of::<pyo3::types::PySlice>()
                {
                    super::convert::to_value(&object).map_err(py_err)?
                } else {
                    index.clone()
                }
            } else {
                index.clone()
            };
            bela_native::NativeHost.set_item_object(ctx, value, &index, item)
        }

        fn item_object(
            &self,
            _ctx: &bela_native::Ctx<'_>,
            value: &Value,
            index: &Value,
        ) -> Result<Value, NativeError> {
            let item = self
                .obj(value)?
                .get_item(self.obj(index)?)
                .map_err(py_err)?;
            Ok(super::free_groups::raw(item))
        }

        fn sequence_item(&self, v: &Value, i: usize) -> Result<Value, NativeError> {
            if matches!(
                v,
                Value::List(_) | Value::Tuple(_) | Value::Bytes(_) | Value::Str(_)
            ) {
                return bela_native::NativeHost.sequence_item(v, i);
            }
            let item = self.obj(v)?.get_item(i).map_err(py_err)?;
            super::convert::to_value(&item).map_err(py_err)
        }
    };
}

pub(in super::super) use methods_13;

macro_rules! methods_14 {
    () => {
        fn int_defaultdict(&self, items: Vec<(Value, Value)>) -> Result<Value, NativeError> {
            collections::int_defaultdict(self, items)
        }

        fn uint_array(&self, items: Vec<u64>) -> Result<Value, NativeError> {
            collections::uint_array(self, items)
        }
    };
}

pub(in super::super) use methods_14;

macro_rules! methods_15 {
    () => {
        fn integer_tuple_mapping_items(
            &self,
            value: &Value,
        ) -> Result<Option<Vec<(Vec<Integer>, Integer)>>, NativeError> {
            let object = self.obj(value)?;
            static ITEMS: pyo3::sync::PyOnceLock<Py<pyo3::types::PyType>> =
                pyo3::sync::PyOnceLock::new();
            if ITEMS.get(self.py).is_none() {
                // Prepare outside initialization synchronization: allocation
                // can collect objects whose finalizers reenter the transport.
                let dict = pyo3::types::PyDict::new(self.py);
                let class = dict
                    .call_method0(pyo3::intern!(self.py, "items"))
                    .map_err(py_err)?
                    .get_type()
                    .unbind();
                let _ = ITEMS.set(self.py, class);
            }
            if !object
                .get_type()
                .is(ITEMS.get(self.py).expect("dict_items type").bind(self.py))
            {
                return Ok(None);
            }
            let mut decoded = Vec::new();
            for item in object.try_iter().map_err(py_err)? {
                let item = item.map_err(py_err)?;
                let pair = item
                    .cast_exact::<pyo3::types::PyTuple>()
                    .expect("genuine dict_items produces pairs");
                let key = pair.get_item(0).map_err(py_err)?;
                let Ok(key) = key.cast_exact::<pyo3::types::PyTuple>() else {
                    return Ok(None);
                };
                let mut integers = Vec::with_capacity(key.len());
                for integer in key.iter() {
                    let Some(integer) = crate::core::exact_integer(&integer).map_err(py_err)?
                    else {
                        return Ok(None);
                    };
                    integers.push(integer);
                }
                let value = pair.get_item(1).map_err(py_err)?;
                let Some(value) = crate::core::exact_integer(&value).map_err(py_err)? else {
                    return Ok(None);
                };
                decoded.push((integers, value));
            }
            Ok(Some(decoded))
        }

        fn runtime_literal(&self, value: Value) -> Result<Value, NativeError> {
            if let Some(tuple) =
                polys_assembly::symbol_tuple_literal(self, &value).map_err(py_err)?
            {
                return Ok(tuple);
            }
            Ok(super::free_groups::raw(self.obj(&value)?))
        }

        fn mapping_items_revision(&self, value: &Value) -> Result<Option<(u64, u64)>, NativeError> {
            Ok(super::dict_watch::view_revision(&self.obj(value)?))
        }

        fn mapping_revision(&self, value: &Value) -> Result<Option<(u64, u64)>, NativeError> {
            Ok(super::dict_watch::revision(&self.obj(value)?))
        }

        fn exact_integer_tuple(&self, value: &Value) -> Result<Option<Vec<Integer>>, NativeError> {
            let value = self.obj(value)?;
            let Ok(tuple) = value.cast_exact::<pyo3::types::PyTuple>() else {
                return Ok(None);
            };
            let mut items = Vec::with_capacity(tuple.len());
            for item in tuple.iter() {
                let Some(integer) = crate::core::exact_integer(&item).map_err(py_err)? else {
                    return Ok(None);
                };
                items.push(integer);
            }
            Ok(Some(items))
        }
        fn exact_unpack_items(&self, value: &Value) -> Result<Option<Vec<Value>>, NativeError> {
            let object = self.obj(value)?;
            if let Ok(items) = object.cast_exact::<pyo3::types::PyList>() {
                return Ok(Some(items.iter().map(super::free_groups::raw).collect()));
            }
            self.exact_tuple_items(value)
        }

        fn exact_tuple_items(&self, value: &Value) -> Result<Option<Vec<Value>>, NativeError> {
            let value = self.obj(value)?;
            let Ok(tuple) = value.cast_exact::<pyo3::types::PyTuple>() else {
                return Ok(None);
            };
            Ok(Some(tuple.iter().map(super::free_groups::raw).collect()))
        }
        fn sequence_method_override(
            &self,
            value: &Value,
            name: &str,
        ) -> Result<Option<Value>, NativeError> {
            use pyo3::types::PyTuple;
            let object = self.obj(value)?;
            let method = object.getattr(name).map_err(py_err)?;
            let prototype = if object.is_instance_of::<PyTuple>() {
                Some(PyTuple::empty(self.py).getattr(name).map_err(py_err)?)
            } else {
                None
            };
            if let Some(prototype) = prototype {
                let builtin = unsafe {
                    pyo3::ffi::PyCFunction_Check(method.as_ptr()) != 0
                        && pyo3::ffi::PyCFunction_GetSelf(method.as_ptr()) == object.as_ptr()
                        && pyo3::ffi::PyCFunction_GetFunction(method.as_ptr()).map(|f| f as usize)
                            == pyo3::ffi::PyCFunction_GetFunction(prototype.as_ptr())
                                .map(|f| f as usize)
                };
                if builtin {
                    return Ok(None);
                }
            }
            Ok(Some(super::free_groups::raw(method)))
        }
        fn sequence_bound(&self, value: &Value) -> Result<Integer, NativeError> {
            let object = self.obj(value)?;
            if unsafe { pyo3::ffi::PyIndex_Check(object.as_ptr()) } == 0 {
                return Err(Error::Type(
                    "slice indices must be integers or have an __index__ method".into(),
                )
                .into());
            }
            self.index_integer(value)
        }
    };
}

pub(in super::super) use methods_15;

macro_rules! methods_16 {
    () => {
        fn mapping_contains(&self, mapping: &Value, key: &Value) -> Result<bool, NativeError> {
            self.obj(mapping)?.contains(self.obj(key)?).map_err(py_err)
        }

        fn mapping_get(
            &self,
            rule: &Value,
            key: &Value,
        ) -> Result<Option<Option<Value>>, NativeError> {
            collections::mapping_get(self, rule, key)
        }

        fn items(&self, v: &Value) -> Result<Option<bela_native::Items>, NativeError> {
            collections::items(self, v)
        }
    };
}

pub(in super::super) use methods_16;

macro_rules! methods_slim_pr1 {
    () => {
        fn sequence_protocol(&self, value: &Value) -> Result<bool, NativeError> {
            let value = self.obj(value)?;
            // SAFETY: a live object reference; PySequence_Check only reads
            // the type's sequence slot and never fails or calls back.
            Ok(unsafe { pyo3::ffi::PySequence_Check(value.as_ptr()) } == 1)
        }

        fn builtin_type_is(
            &self,
            value: &Value,
            kind: &str,
            exact: bool,
        ) -> Result<bool, NativeError> {
            use pyo3::types::*;
            let value = self.obj(value)?;
            macro_rules! is {
                ($t:ty) => {
                    if exact {
                        value.is_exact_instance_of::<$t>()
                    } else {
                        value.is_instance_of::<$t>()
                    }
                };
            }
            Ok(match kind {
                "dict" => is!(PyDict),
                "list" => is!(PyList),
                "tuple" => is!(PyTuple),
                "set" => is!(PySet),
                "frozenset" => is!(PyFrozenSet),
                "str" => is!(PyString),
                "bytes" => is!(PyBytes),
                "bool" => is!(PyBool),
                "int" => is!(PyInt),
                "float" => is!(PyFloat),
                "slice" => is!(PySlice),
                _ => {
                    return Err(NativeError::Core(Error::Type(format!(
                        "unknown builtin type {kind}"
                    ))));
                }
            })
        }

        fn builtin_dict_iterator(&self, value: &Value) -> Result<Option<Value>, NativeError> {
            let value = self.obj(value)?;
            if !value.is_instance_of::<pyo3::types::PyDict>() {
                return Ok(None);
            }
            // `dict.items` unbound reads the storage of a subclass instance
            // without its overridden `items`/`__iter__`/`__getitem__`; the
            // view's iterator is lazy.
            let items = self
                .py
                .get_type::<pyo3::types::PyDict>()
                .getattr("items")
                .and_then(|items| items.call1((&value,)))
                .and_then(|view| view.try_iter())
                .map_err(py_err)?;
            Ok(Some(super::convert::retained_value(items.as_any())))
        }

        fn builtin_collection_snapshot(&self, value: &Value) -> Result<Value, NativeError> {
            let value = self.obj(value)?;
            let snapshot = if let Ok(dict) = value.cast::<pyo3::types::PyDict>() {
                dict.copy().map_err(py_err)?.into_any()
            } else if value.is_instance_of::<pyo3::types::PySet>() {
                let items: Vec<_> = value
                    .try_iter()
                    .and_then(|it| it.collect::<PyResult<Vec<_>>>())
                    .map_err(py_err)?;
                pyo3::types::PyFrozenSet::new(self.py, &items)
                    .map_err(py_err)?
                    .into_any()
            } else {
                return Err(NativeError::Core(Error::Type(
                    "expected a dict or set".into(),
                )));
            };
            Ok(super::convert::retained_value(&snapshot))
        }
    };
}

pub(in super::super) use methods_slim_pr1;
