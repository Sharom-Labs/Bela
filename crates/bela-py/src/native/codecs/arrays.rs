//! Array snapshot codec, including raw cells and retained runtime subclasses.
use pyo3::prelude::*;

use super::{PyCapability, PyCodec};
use bela_native::{Value, payload::Attempt};
use bela_native_tensor_support::{ARRAY, SNAPSHOT};

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: ARRAY.descriptor(),
    encode: |host, _, value| {
        let py = host.python();
        let array = ARRAY.get(&value).expect("array codec token");
        let current = bela_native_tensor_support::arrays::mutable::current(array);
        let array = current.as_ref().unwrap_or(array);
        let source = array
            .source
            .as_ref()
            .map(|v| crate::native::convert::to_py(py, v.clone(), None))
            .transpose()?;
        let class = source.as_ref().map(|obj| obj.get_type().into_any());
        let result = crate::tensor::array::native_from_snapshot(
            py,
            &array.snapshot,
            &array.raw,
            class.as_ref(),
        )?;
        Ok(result.unbind())
    },
};

pub(super) static CAPABILITY: PyCapability = PyCapability {
    capability: &SNAPSHOT,
    decode: |_, _, object, _| {
        let snapshot =
            crate::tensor::array::native_snapshot(object).map_err(crate::native::host::py_err)?;
        let raw = if snapshot.is_some() {
            crate::tensor::array::native_raw_cells(object).map_err(crate::native::host::py_err)?
        } else {
            Default::default()
        };
        Ok(match snapshot {
            Some(snapshot) => Attempt::Handled(ARRAY.value(std::sync::Arc::new(
                bela_native_tensor_support::arrays::ArrayValue {
                    live: Default::default(),
                    snapshot,
                    raw,
                    source: Some(Value::Foreign(std::sync::Arc::new(
                        crate::native::convert::PyObj(object.clone().unbind()),
                    ))),
                },
            ))),
            None => Attempt::Declined,
        })
    },
};
