//! Generic runtime executor for owner-defined object programs.
//! No owner names, mathematical rules or argument parsing live in this adapter.
use super::{PyHost, py_err};
use crate::native as adapter;
use pyo3::{
    prelude::*,
    types::{PyList, PyTuple},
};
use bela_native::{
    Result, Value,
    object::program::{Expr, Program, Statement},
};

pub(super) fn run<'py>(
    host: &PyHost<'py>,
    c: &bela_native::Ctx<'_>,
    program: &'static Program,
    args: &[Value],
) -> Result<Value> {
    // Owner callbacks already accept these native operands. Do not export and
    // immediately re-box every operand merely to cross this entry point.
    if let Some(body) = program.native_body
        && let Some(value) = body(c, args)?
    {
        return host.obj(&value).map(adapter::free_groups::raw);
    }
    let args = args
        .iter()
        .map(|value| host.obj(value))
        .collect::<Result<Vec<_>>>()?;
    let result = Frame::source(host, c, program, args)?;
    Ok(adapter::free_groups::raw(result))
}
pub(super) fn run_objects<'py>(
    host: &PyHost<'py>,
    c: &bela_native::Ctx<'_>,
    program: &'static Program,
    args: Vec<Bound<'py, PyAny>>,
) -> Result<Bound<'py, PyAny>> {
    Frame::run(host, c, program, args)
}

// Only immutable instruction/name metadata is cached. No attribute lookup
// result, class, module, argument, callback or mathematical value is retained.
struct Names(Vec<(&'static str, Py<pyo3::types::PyString>)>);
impl Names {
    fn collect(py: Python<'_>, program: &'static Program) -> Self {
        fn name(names: &mut Vec<&'static str>, name: &'static str) {
            if !names.iter().any(|old| std::ptr::eq(*old, name)) {
                names.push(name);
            }
        }
        fn expression(names: &mut Vec<&'static str>, expr: &'static Expr) {
            match expr {
                Expr::Attribute(object, key) => {
                    expression(names, object);
                    name(names, key);
                }
                Expr::CallMethod(object, key, args) => {
                    expression(names, object);
                    name(names, key);
                    for arg in *args {
                        expression(names, arg);
                    }
                }
                Expr::Hash(value) => expression(names, value),
                Expr::Call(function, args) => {
                    expression(names, function);
                    for arg in *args {
                        expression(names, arg);
                    }
                }
                Expr::Tuple(items) | Expr::List(items) => {
                    for item in *items {
                        expression(names, item);
                    }
                }
                Expr::RepeatList(items, count) => {
                    for item in *items {
                        expression(names, item);
                    }
                    expression(names, count);
                }
                _ => {}
            }
        }
        fn block(names: &mut Vec<&'static str>, statements: &'static [Statement]) {
            for statement in statements {
                match statement {
                    Statement::Assign(_, value)
                    | Statement::ReturnIfNotNone(value)
                    | Statement::Return(value) => expression(names, value),
                    Statement::SetItem(object, key, value) => {
                        expression(names, object);
                        expression(names, key);
                        expression(names, value);
                    }
                    Statement::SetAttribute(object, key, value) => {
                        expression(names, object);
                        name(names, key);
                        expression(names, value);
                    }
                    Statement::CallSuper { method, .. } => name(names, method),
                    Statement::ListAppend(object, value) => {
                        expression(names, object);
                        expression(names, value);
                    }
                    Statement::For { iterable, body, .. } => {
                        expression(names, iterable);
                        block(names, body);
                    }
                }
            }
        }
        let mut names = Vec::new();
        block(&mut names, program.body);
        Self(
            names
                .into_iter()
                .map(|key| (key, pyo3::types::PyString::new(py, key).unbind()))
                .collect(),
        )
    }
    fn get(py: Python<'_>, program: &'static Program) -> std::sync::Arc<Self> {
        use std::collections::HashMap;
        use std::sync::{Arc, Mutex, OnceLock};
        static CACHE: OnceLock<Mutex<HashMap<usize, Arc<Names>>>> = OnceLock::new();
        let mut cache = CACHE
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let key = program as *const Program as usize;
        if let Some(names) = cache.get(&key) {
            return names.clone();
        }
        let names = Arc::new(Self::collect(py, program));
        if cache.len() >= 256 {
            cache.clear();
        }
        cache.insert(key, names.clone());
        names
    }
}

struct Frame<'a, 'py, 'c> {
    host: &'a PyHost<'py>,
    c: &'a bela_native::Ctx<'c>,
    args: Vec<Bound<'py, PyAny>>,
    locals: Vec<Bound<'py, PyAny>>,
    names: std::sync::Arc<Names>,
}
impl<'a, 'py, 'c> Frame<'a, 'py, 'c> {
    fn run(
        host: &'a PyHost<'py>,
        c: &'a bela_native::Ctx<'c>,
        program: &'static Program,
        args: Vec<Bound<'py, PyAny>>,
    ) -> Result<Bound<'py, PyAny>> {
        if let Some(body) = program.native_body {
            let values = args
                .iter()
                .cloned()
                .map(adapter::free_groups::raw)
                .collect::<Vec<_>>();
            if let Some(value) = body(c, &values)? {
                return host.obj(&value);
            }
        }
        Self::source(host, c, program, args)
    }
    fn source(
        host: &'a PyHost<'py>,
        c: &'a bela_native::Ctx<'c>,
        program: &'static Program,
        args: Vec<Bound<'py, PyAny>>,
    ) -> Result<Bound<'py, PyAny>> {
        let mut frame = Self {
            host,
            c,
            args,
            names: Names::get(host.py, program),
            locals: (0..program.locals)
                .map(|_| host.py.None().into_bound(host.py))
                .collect(),
        };
        Ok(frame
            .block(program.body)?
            .unwrap_or_else(|| host.py.None().into_bound(host.py)))
    }
    fn name(&self, key: &str) -> Bound<'py, pyo3::types::PyString> {
        self.names
            .0
            .iter()
            .find_map(|(name, value)| {
                std::ptr::eq(*name, key).then(|| value.bind(self.host.py).clone())
            })
            .unwrap_or_else(|| self.host.name(key))
    }
    fn call(
        &self,
        function: Bound<'py, PyAny>,
        args: Vec<Bound<'py, PyAny>>,
    ) -> Result<Bound<'py, PyAny>> {
        // Inline only immutable entry-point metadata. Name attributes and user
        // method descriptors never select a program; replacements call normally.
        if let Some((operation, receiver)) = adapter::bound_operation_entry(&function) {
            if operation.receiver.is_some()
                && let Some(program) = adapter::positional_object_program(operation, args.len() + 1)
                && adapter::method::default_slots(self.host.py)
                && adapter::program_receiver_matches(operation, &receiver).map_err(py_err)?
            {
                let args = std::iter::once(receiver).chain(args).collect();
                let result = Self::run(self.host, self.c, program, args)?;
                crate::take_callback_error().map_err(py_err)?;
                return Ok(result);
            }
        }
        if let Ok(class) = function.cast::<pyo3::types::PyType>()
            && plain_dict_allocator(class)
        {
            let positional = PyTuple::new(self.host.py, &args).map_err(py_err)?;
            if native_initializer(class, args.len() + 1)
                .map_err(py_err)?
                .is_some()
            {
                // Allocate with the proven builtin slot, retaining the actual
                // argument tuple. No initializer or user new is skipped.
                // SAFETY: attached, live type and tuple; the preceding proof
                // selected dict's non-null, documented ternary new slot.
                let object = unsafe {
                    let slot = pyo3::ffi::PyType_GetSlot(class.as_type_ptr(), pyo3::ffi::Py_tp_new);
                    let new: unsafe extern "C" fn(
                        *mut pyo3::ffi::PyTypeObject,
                        *mut pyo3::ffi::PyObject,
                        *mut pyo3::ffi::PyObject,
                    ) -> *mut pyo3::ffi::PyObject = std::mem::transmute(slot);
                    Bound::from_owned_ptr_or_err(
                        self.host.py,
                        new(
                            class.as_type_ptr(),
                            positional.as_ptr(),
                            std::ptr::null_mut(),
                        ),
                    )
                }
                .map_err(py_err)?;
                // Allocation can run GC, replace init, or even change the
                // private candidate's class. Match type_call's subtype test.
                // SAFETY: both references are attached, live type objects.
                if unsafe {
                    pyo3::ffi::PyType_IsSubtype(
                        object.get_type().as_type_ptr(),
                        class.as_type_ptr(),
                    )
                } == 0
                {
                    return Ok(object);
                }
                if object.get_type().is(class)
                    && let Some(program) =
                        native_initializer(class, args.len() + 1).map_err(py_err)?
                {
                    let arguments = std::iter::once(object.clone()).chain(args).collect();
                    Self::run(self.host, self.c, program, arguments)?;
                    crate::take_callback_error().map_err(py_err)?;
                } else {
                    // SAFETY: attached, live instance/argument tuple; init's
                    // documented slot signature is used only when non-null.
                    unsafe {
                        let slot = pyo3::ffi::PyType_GetSlot(
                            object.get_type().as_type_ptr(),
                            pyo3::ffi::Py_tp_init,
                        );
                        if !slot.is_null() {
                            let init: unsafe extern "C" fn(
                                *mut pyo3::ffi::PyObject,
                                *mut pyo3::ffi::PyObject,
                                *mut pyo3::ffi::PyObject,
                            )
                                -> std::ffi::c_int = std::mem::transmute(slot);
                            if init(object.as_ptr(), positional.as_ptr(), std::ptr::null_mut()) < 0
                            {
                                return Err(py_err(PyErr::fetch(self.host.py)));
                            }
                        }
                    }
                }
                return Ok(object);
            }
        }
        super::dispatch::positional_call(&function, &args).map_err(py_err)
    }
    fn expression(&mut self, expression: &Expr) -> Result<Bound<'py, PyAny>> {
        Ok(match expression {
            Expr::Argument(index) => self.args[*index].clone(),
            Expr::Local(index) => self.locals[*index].clone(),
            Expr::Attribute(object, name) => {
                let object = self.expression(object)?;
                object.getattr(self.name(name)).map_err(py_err)?
            }
            Expr::CallMethod(object, name, args) => {
                let object = self.expression(object)?;
                let function = object.getattr(self.name(name)).map_err(py_err)?;
                let args = args
                    .iter()
                    .map(|arg| self.expression(arg))
                    .collect::<Result<Vec<_>>>()?;
                self.call(function, args)?
            }
            Expr::Global(module, name, builtin) => {
                self.host.binding(module, name, Value::Builtin(builtin))?
            }
            Expr::GlobalClass(module, name, _) => self.host.binding(module, name, Value::None)?,
            Expr::Tuple(items) => {
                let items = items
                    .iter()
                    .map(|item| self.expression(item))
                    .collect::<Result<Vec<_>>>()?;
                PyTuple::new(self.host.py, items)
                    .map_err(py_err)?
                    .into_any()
            }
            Expr::Hash(value) => {
                let value = self.expression(value)?;
                value
                    .hash()
                    .map_err(py_err)?
                    .into_pyobject(self.host.py)
                    .expect("integer conversion is infallible")
                    .into_any()
            }
            Expr::Call(function, args) => {
                let function = self.expression(function)?;
                let args = args
                    .iter()
                    .map(|arg| self.expression(arg))
                    .collect::<Result<Vec<_>>>()?;
                self.call(function, args)?
            }
            Expr::Integer(value) => value
                .into_pyobject(self.host.py)
                .expect("integer conversion is infallible")
                .into_any(),
            Expr::RepeatList(items, count) => {
                let items = items
                    .iter()
                    .map(|item| self.expression(item))
                    .collect::<Result<Vec<_>>>()?;
                let list = PyList::new(self.host.py, items).map_err(py_err)?;
                let count = self.expression(count)?;
                // Documented builtin index/repetition APIs: count hooks run once;
                // overflow, negative counts and allocation errors stay Python's.
                unsafe {
                    let count = pyo3::ffi::PyNumber_AsSsize_t(
                        count.as_ptr(),
                        pyo3::ffi::PyExc_OverflowError,
                    );
                    if count == -1 && !pyo3::ffi::PyErr_Occurred().is_null() {
                        return Err(py_err(PyErr::fetch(self.host.py)));
                    }
                    Bound::from_owned_ptr_or_err(
                        self.host.py,
                        pyo3::ffi::PySequence_Repeat(list.as_ptr(), count),
                    )
                    .map_err(py_err)?
                }
            }
            Expr::List(items) => {
                let items = items
                    .iter()
                    .map(|item| self.expression(item))
                    .collect::<Result<Vec<_>>>()?;
                PyList::new(self.host.py, items).map_err(py_err)?.into_any()
            }
        })
    }
    fn block(&mut self, statements: &[Statement]) -> Result<Option<Bound<'py, PyAny>>> {
        for statement in statements {
            match statement {
                Statement::Assign(index, expression) => {
                    self.locals[*index] = self.expression(expression)?
                }
                Statement::SetItem(object, key, value) => {
                    let value = self.expression(value)?;
                    let object = self.expression(object)?;
                    let key = self.expression(key)?;
                    object.set_item(key, value).map_err(py_err)?;
                }
                Statement::SetAttribute(object, name, value) => {
                    let value = self.expression(value)?;
                    let object = self.expression(object)?;
                    object.setattr(self.name(name), value).map_err(py_err)?;
                }
                Statement::CallSuper {
                    defined_in,
                    receiver,
                    method,
                    arguments,
                } => {
                    let receiver = self.args[*receiver].clone();
                    let mut args: Vec<_> = arguments
                        .iter()
                        .map(|index| self.args[*index].clone())
                        .collect();
                    if let Some(class) =
                        adapter::classes::get(self.host.py, defined_in.name).map_err(py_err)?
                    {
                        let constructor = self
                            .host
                            .module("builtins")
                            .and_then(|module| module.getattr("super"))
                            .map_err(py_err)?;
                        let proxy = constructor.call1((class, &receiver)).map_err(py_err)?;
                        let function = proxy.getattr(self.name(method)).map_err(py_err)?;
                        if *method == "__new__" {
                            args.insert(0, receiver);
                        }
                        self.call(function, args)?;
                    } else {
                        // Missing canonical metadata retains the shared resolver's
                        // module fallback, rather than introducing an error policy.
                        bela_native::object::base::call_super(
                            self.c,
                            &adapter::free_groups::raw(receiver),
                            bela_native::object::base::Base::Native(defined_in),
                            method,
                            args.into_iter().map(adapter::free_groups::raw).collect(),
                            vec![],
                        )?;
                    }
                }
                Statement::ListAppend(object, value) => {
                    let object = self.expression(object)?;
                    let value = self.expression(value)?;
                    object
                        .cast_exact::<PyList>()
                        .map_err(|error| py_err(error.into()))?
                        .append(value)
                        .map_err(py_err)?;
                }
                Statement::For {
                    local,
                    iterable,
                    body,
                } => {
                    let iterable = self.expression(iterable)?;
                    let iterator = iterable.try_iter().map_err(py_err)?;
                    for value in iterator {
                        self.host.py.check_signals().map_err(py_err)?;
                        self.locals[*local] = value.map_err(py_err)?;
                        if let Some(value) = self.block(body)? {
                            return Ok(Some(value));
                        }
                    }
                }
                Statement::ReturnIfNotNone(expression) => {
                    let value = self.expression(expression)?;
                    if !value.is_none() {
                        return Ok(Some(value));
                    }
                }
                Statement::Return(expression) => return Ok(Some(self.expression(expression)?)),
            }
        }
        Ok(None)
    }
}

// This is a class-call transport proof, not constructor policy. The owner
// still supplies and executes every initializer statement, including super.
struct InitializerProof {
    epoch: u64,
    registrations: u64,
    class: Py<PyAny>, // private exact weak reference, never a caller-class pin
    operation: &'static bela_native::Op,
}
fn initializer_proofs()
-> &'static std::sync::Mutex<std::collections::HashMap<usize, InitializerProof>> {
    static PROOFS: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<usize, InitializerProof>>,
    > = std::sync::OnceLock::new();
    PROOFS.get_or_init(Default::default)
}
fn returns_none(body: &[Statement]) -> bool {
    body.iter().all(|statement| match statement {
        Statement::Return(_) | Statement::ReturnIfNotNone(_) => false,
        Statement::For { body, .. } => returns_none(body),
        _ => true,
    })
}
fn plain_dict_allocator(class: &Bound<'_, pyo3::types::PyType>) -> bool {
    use pyo3::types::{PyDict, PyType};
    // SAFETY: all operands are live types and the documented slot ids are
    // valid. ABCMeta is eligible only while its physical call slot is exactly
    // type_call; a custom metaclass call never enters this transport.
    unsafe {
        pyo3::ffi::PyType_GetSlot(class.get_type().as_type_ptr(), pyo3::ffi::Py_tp_call)
            == pyo3::ffi::PyType_GetSlot(
                class.py().get_type::<PyType>().as_type_ptr(),
                pyo3::ffi::Py_tp_call,
            )
            && pyo3::ffi::PyType_GetSlot(class.as_type_ptr(), pyo3::ffi::Py_tp_new)
                == pyo3::ffi::PyType_GetSlot(
                    class.py().get_type::<PyDict>().as_type_ptr(),
                    pyo3::ffi::Py_tp_new,
                )
    }
}
fn native_initializer(
    class: &Bound<'_, pyo3::types::PyType>,
    arity: usize,
) -> PyResult<Option<&'static Program>> {
    use pyo3::types::{PyType, PyWeakrefReference};
    let py = class.py();
    if !adapter::method::default_slots(py) {
        return Ok(None);
    }
    // Custom allocation and metaclass behavior retain ordinary type_call.
    if !plain_dict_allocator(class) {
        return Ok(None);
    }
    let epoch = adapter::type_watch::epoch();
    let previous = initializer_proofs()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&(class.as_ptr() as usize))
        .filter(|proof| proof.epoch == epoch && proof.registrations == adapter::classes::epoch())
        .map(|proof| (proof.class.clone_ref(py), proof.operation));
    let operation = if let Some((weak, operation)) = previous
        && adapter::type_watch::weak_matches(weak.bind(py), class.as_any())?
    {
        operation
    } else {
        let mro = adapter::record_profile::raw_mro(class)?;
        if mro
            .iter()
            .any(|base| adapter::type_watch::dictionary(&base).is_none())
        {
            return Ok(None);
        }
        let mut watched = true;
        for base in mro.iter() {
            watched &= adapter::type_watch::watch(base.cast::<PyType>()?);
        }
        let epoch = adapter::type_watch::epoch();
        let Some(initializer) = adapter::record_profile::lookup(&mro, "__init__")? else {
            return Ok(None);
        };
        let Some(operation) = adapter::method::operation(&initializer) else {
            return Ok(None);
        };
        if operation.receiver.is_none() {
            return Ok(None);
        }
        let Some(program) = adapter::positional_object_program(operation, arity) else {
            return Ok(None);
        };
        if !returns_none(program.body) {
            return Ok(None);
        }
        let Some((owner, _)) = operation.sympy.rsplit_once('.') else {
            return Ok(None);
        };
        if !adapter::classes::get(py, owner)?.is_some_and(|owner| owner.is(class)) {
            return Ok(None);
        }
        let registrations = adapter::classes::epoch();
        if watched {
            let weak = PyWeakrefReference::new(class)?;
            // Weakref allocation may collect and modify the class. Do not
            // publish or use a proof invalidated during its preparation.
            if adapter::type_watch::epoch() != epoch || adapter::classes::epoch() != registrations {
                return Ok(None);
            }
            initializer_proofs()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(
                    class.as_ptr() as usize,
                    InitializerProof {
                        epoch,
                        registrations,
                        class: weak.into_any().unbind(),
                        operation,
                    },
                );
        }
        operation
    };
    // Registry replacement is separate from type invalidation; both epochs
    // are part of the proof. Warm hits retain no registered class strongly.
    Ok(adapter::positional_object_program(operation, arity))
}
