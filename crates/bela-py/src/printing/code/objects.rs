//! Runtime-object conversion for code printer methods. Dispatch policy is
//! engine-owned; host-bound algorithms use the shared native object protocol.
use pyo3::prelude::*;
use bela_code_printing::code::Class;
use bela_code_printing::code::slim_pr1::{ObjectMethod, object_method};

pub(crate) type Method = fn(&Bound<'_, PyAny>, &Bound<'_, PyAny>) -> PyResult<String>;

fn call(
    printer: &Bound<'_, PyAny>,
    object: &Bound<'_, PyAny>,
    method: ObjectMethod,
) -> PyResult<String> {
    let printer_value = crate::native::convert::retained_value(printer);
    let object_value = crate::native::convert::retained_value(object);
    crate::native::with_ctx(printer.py(), |c| {
        bela_native::ops::slim_pr1_objects::call(c, method, &printer_value, &object_value)
    })
}

pub(crate) fn method(class: Class, name: &str) -> Option<Method> {
    use ObjectMethod::*;
    Some(match object_method(class, name)? {
        Blacklisted => |p, e| call(p, e, Blacklisted),
        PythonMatrix => |p, e| call(p, e, PythonMatrix),
        ForwardMatrix => |p, e| call(p, e, ForwardMatrix),
        NumpyMatrix => |p, e| call(p, e, NumpyMatrix),
        NumpyArray => |p, e| call(p, e, NumpyArray),
        NumpySeq => |p, e| call(p, e, NumpySeq),
        AsImmutable => |p, e| call(p, e, AsImmutable),
        NotSupported => |p, e| call(p, e, NotSupported),
    })
}
