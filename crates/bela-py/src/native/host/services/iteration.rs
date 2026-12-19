//! Iteration host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn iterable(&self, value: &Value) -> Result<bool, NativeError> {
            inspection::iterable(self, value)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn supports_iteration(&self, value: &Value) -> Result<bool, NativeError> {
            let value = self.obj(value)?;
            // CPython's iterable unpacking tests tp_iter or the sequence protocol.
            // No descriptor or user iterator is invoked by this metadata query.
            Ok(unsafe {
                !pyo3::ffi::PyType_GetSlot(value.get_type().as_type_ptr(), pyo3::ffi::Py_tp_iter)
                    .is_null()
                    || pyo3::ffi::PySequence_Check(value.as_ptr()) != 0
            })
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn iter_next_object(&self, iterator: &Value) -> Result<Option<Value>, NativeError> {
            if matches!(iterator, Value::Iter(_)) {
                return bela_native::Host::iter_next_object(&bela_native::NativeHost, iterator);
            }
            let mut iterator = self
                .obj(iterator)?
                .cast_into::<pyo3::types::PyIterator>()
                .map_err(|e| py_err(e.into()))?;
            iterator
                .next()
                .transpose()
                .map(|v| v.map(super::free_groups::raw))
                .map_err(py_err)
        }

        fn next_object(&self, iterator: &Value) -> Result<Option<Value>, NativeError> {
            collections::next_object(self, iterator)
        }

        fn next_slot_object(&self, iterator: &Value) -> Result<Option<Value>, NativeError> {
            collections::next_slot_object(self, iterator)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn iter_items(&self, v: &Value, sequence: bool) -> Result<Option<Vec<Value>>, NativeError> {
            collections::iter_items(self, v, sequence)
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn unpack_iterator(&self, v: &Value) -> Result<Value, NativeError> {
            let object = self.obj(v)?;
            // SAFETY: live object/type pointers and stable-ABI protocol queries;
            // neither query executes a Python callback.
            let missing = unsafe {
                pyo3::ffi::PyType_GetSlot(object.get_type().as_type_ptr(), pyo3::ffi::Py_tp_iter)
                    .is_null()
                    && pyo3::ffi::PySequence_Check(object.as_ptr()) == 0
            };
            if missing {
                return Err(bela_core::Error::Type(format!(
                    "cannot unpack non-iterable {} object",
                    self.type_name(v)
                ))
                .into());
            }
            self.iterator(v)
        }

        fn iterator(&self, v: &Value) -> Result<Value, NativeError> {
            collections::iterator(self, v)
        }

        fn next_item(&self, it: &Value) -> Result<Option<Value>, NativeError> {
            collections::next_item(self, it)
        }

        fn is_generator(&self, v: &Value) -> bool {
            collections::is_generator(self, v)
        }

        fn take_items(&self, v: &Value, n: usize) -> Result<Option<Vec<Value>>, NativeError> {
            collections::take_items(self, v, n)
        }
    };
}

pub(in super::super) use methods_4;
