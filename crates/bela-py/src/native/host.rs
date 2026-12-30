//! The Python host of the shared native API: SymPy's Python semantics for
//! the services the shared kernels ask for (`sympify`, `bool()`, `str()`,
//! duck-typed method calls, callbacks), each one Python operation.

use bela_core::foreign::ForeignError;
use bela_core::matrix_data::Matrix;
use bela_core::{Context, Error, Expr, Integer};
use bela_native::{Host, NativeError, Value};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use pyo3::prelude::*;

use super::convert::{foreign, to_py};
use crate::foreign_errors::PythonException;

/// A Python exception raised in a host service, carried unchanged.
pub(super) fn py_err(e: PyErr) -> NativeError {
    NativeError::Core(Error::Foreign(ForeignError::new(PythonException::new(e))))
}

mod name_cache;
pub(super) use name_cache::attribute_name;

/// Shared metadata proof, never a cache of field contents.
pub(super) fn string_keyed(dictionary: &Bound<'_, pyo3::types::PyDict>) -> bool {
    protocol_modules::string_keys(dictionary)
}

/// Inert scan of an attached, pinned dictionary. Borrow its keys only: creating
/// owned key/value wrappers is unnecessary when inspecting exact key types.
pub(super) fn transient_string_keyed(dictionary: &Bound<'_, pyo3::types::PyDict>) -> bool {
    let mut position = 0;
    let mut key = std::ptr::null_mut();
    let mut value = std::ptr::null_mut();
    // SAFETY: dictionary is live and the GIL remains held. PyDict_Next and the
    // exact builtin type predicate cannot run Python or mutate the dictionary;
    // borrowed references are neither retained nor decref'd.
    unsafe {
        while pyo3::ffi::PyDict_Next(dictionary.as_ptr(), &mut position, &mut key, &mut value) != 0
        {
            if pyo3::ffi::PyUnicode_CheckExact(key) == 0 {
                return false;
            }
        }
    }
    true
}

pub(crate) struct PyHost<'py> {
    py: Python<'py>,
    receiver: Option<Bound<'py, PyAny>>,
    /// The expression objects host calls returned during this operation,
    /// kept alive so that a later service on the same value (`f.func`
    /// after `f = func(*args)`) finds the object itself, as Python code
    /// holding `f` would, instead of building another wrapper.
    returned: std::cell::RefCell<Vec<Py<PyAny>>>,
}

impl<'py> PyHost<'py> {
    /// Whether `class(*args)` is the native constructor's (`baseline` is
    /// `(class, __new__, __init__)`): the default metaclass `__call__` and the
    /// baseline `__new__`. Otherwise the class is called in its runtime.
    fn native_construction(
        &self,
        class: &Bound<'py, PyAny>,
        baseline: &Bound<'py, PyAny>,
    ) -> Result<bool, NativeError> {
        let meta_call = class.get_type().getattr("__call__").map_err(py_err)?;
        let default_call = self
            .py
            .get_type::<pyo3::types::PyType>()
            .getattr("__call__")
            .map_err(py_err)?;
        Ok(meta_call.is(&default_call)
            && class
                .getattr("__new__")
                .map_err(py_err)?
                .is(&baseline.get_item(1).map_err(py_err)?))
    }

    /// A caller-replaced `__init__` (not `baseline[2]`) runs on the new
    /// object, with CPython's check that it returns None.
    fn initialize(
        &self,
        class: &Bound<'py, PyAny>,
        object: &Bound<'py, PyAny>,
        baseline: &Bound<'py, PyAny>,
        args: &[Value],
    ) -> Result<(), NativeError> {
        let initializer = class.getattr("__init__").map_err(py_err)?;
        if initializer.is(&baseline.get_item(2).map_err(py_err)?) {
            return Ok(());
        }
        let mut values = vec![super::free_groups::raw(object.clone())];
        values.extend_from_slice(args);
        let returned = dispatch::call_object(self, &super::free_groups::raw(initializer), values)?;
        if !self.obj(&returned)?.is_none() {
            return Err(bela_core::Error::Type(format!(
                "__init__() should return None, not '{}'",
                bela_native::Host::type_name(self, &returned)
            ))
            .into());
        }
        Ok(())
    }

    /// The Basic view of a node-carrying record (`record::View::Node`) as an
    /// instance of `class`, registered as the record's public view.
    fn record_node_view(
        &self,
        class: &Bound<'py, PyAny>,
        node: bela_core::Expr,
        state: bela_native::record::State,
    ) -> Result<Bound<'py, PyAny>, NativeError> {
        let object = crate::wrappers::new_instance_raw(
            self.py,
            class
                .cast::<pyo3::types::PyType>()
                .map_err(|e| py_err(e.into()))?,
            node,
        )
        .map_err(py_err)?;
        let record = Bound::new(self.py, super::record::Record { state }).map_err(py_err)?;
        object.setattr("_shared_state", record).map_err(py_err)?;
        super::shared::extract(&object).map_err(py_err)?;
        Ok(object)
    }

    pub(super) fn object_program(
        &self,
        c: &bela_native::Ctx<'_>,
        program: &'static bela_native::object::program::Program,
        args: Vec<Bound<'py, PyAny>>,
    ) -> Result<Bound<'py, PyAny>, NativeError> {
        object_program::run_objects(self, c, program, args)
    }

    pub(super) fn receiver(&self) -> Option<&Bound<'py, PyAny>> {
        self.receiver.as_ref()
    }
    pub(super) fn python(&self) -> Python<'py> {
        self.py
    }

    pub(crate) fn new(py: Python<'py>) -> Self {
        PyHost {
            py,
            receiver: None,
            returned: std::cell::RefCell::new(Vec::new()),
        }
    }

    pub(crate) fn with_receiver(py: Python<'py>, receiver: Option<&Bound<'py, PyAny>>) -> Self {
        let mut host = Self::new(py);
        host.receiver = receiver.cloned();
        host
    }

    /// Bounded immutable name metadata, never a module or binding cache.
    /// Reusing exact strings avoids UTF-8 decoding/hashing on every service;
    /// every lookup still reads the current module dictionary or descriptor.
    fn name(&self, name: &str) -> Bound<'py, pyo3::types::PyString> {
        attribute_name(self.py, name)
    }

    /// Globals normally belong to an already loaded module. Avoid running
    /// Python's complete import machinery for every name in a composition;
    /// PyImport_GetModule still observes sys.modules and initialization locks.
    fn module(&self, name: &str) -> PyResult<Bound<'py, pyo3::types::PyModule>> {
        module_cache::resolve(self, name, false)
    }

    fn module_slow(&self, name: &str) -> PyResult<Bound<'py, pyo3::types::PyModule>> {
        let key = self.name(name);
        let loaded = unsafe {
            Bound::from_owned_ptr_or_opt(self.py, pyo3::ffi::PyImport_GetModule(key.as_ptr()))
        };
        if let Some(loaded) = loaded {
            if let Ok(module) = loaded.cast_into::<pyo3::types::PyModule>() {
                return Ok(module);
            }
        } else if PyErr::occurred(self.py) {
            return Err(PyErr::fetch(self.py));
        }
        self.py.import(name)
    }

    /// Live LOAD_GLOBAL/module lookup, before wrapping a selected binding.
    fn binding(
        &self,
        module: &str,
        name: &str,
        native: Value,
    ) -> Result<Bound<'py, PyAny>, NativeError> {
        let module = module_cache::resolve(self, module, true).map_err(py_err)?;
        let name = self.name(name);
        // A source builtin fallback is LOAD_GLOBAL: inspect the globals
        // dictionary, then builtins. Module __getattr__ (including generated
        // lazy reexports) and module-subclass attribute hooks are not part
        // of that protocol. The selected binding remains a runtime object.
        // Value::Builtin also carries native mathematical helper tokens;
        // those may be module reexports, not language builtin fallbacks.
        let language_fallback = matches!(
            native,
            Value::Builtin(
                "abs"
                    | "all"
                    | "any"
                    | "bool"
                    | "bytes"
                    | "callable"
                    | "delattr"
                    | "dict"
                    | "divmod"
                    | "enumerate"
                    | "filter"
                    | "float"
                    | "frozenset"
                    | "getattr"
                    | "hasattr"
                    | "hash"
                    | "int"
                    | "isinstance"
                    | "issubclass"
                    | "iter"
                    | "len"
                    | "list"
                    | "map"
                    | "max"
                    | "min"
                    | "next"
                    | "object"
                    | "pow"
                    | "range"
                    | "repr"
                    | "reversed"
                    | "round"
                    | "set"
                    | "setattr"
                    | "slice"
                    | "sorted"
                    | "str"
                    | "sum"
                    | "tuple"
                    | "type"
                    | "zip"
            )
        );
        let value = if language_fallback {
            match module.dict().get_item(&name).map_err(py_err)? {
                Some(value) => Ok(value),
                None => self.module("builtins").and_then(|m| m.getattr(&name)),
            }
        } else {
            match module.getattr(&name) {
                Err(error)
                    if matches!(native, Value::Builtin(_))
                        && error.is_instance_of::<pyo3::exceptions::PyAttributeError>(self.py) =>
                {
                    self.module("builtins").and_then(|m| m.getattr(&name))
                }
                other => other,
            }
        }
        .map_err(py_err)?;
        Ok(value)
    }

    /// The Python object of a value (expressions get their wrapper).
    fn obj(&self, v: &Value) -> Result<Bound<'py, PyAny>, NativeError> {
        if let Some(o) = foreign(self.py, v) {
            return Ok(o);
        }
        // An expression whose object is alive (a receiver, an argument):
        // that object, without the general conversion.
        if let Value::Expr(e) = v
            && let Some(o) = crate::wrappers::cached(self.py, e)
        {
            return Ok(o);
        }
        // An already hosted source instance owns its physical view. Reading
        // that existing projection needs neither publication nor the general
        // Shared-owner catalog. Native instances still use the ordinary codec.
        if let Some(state) = bela_native::object::instance::of(v)
            && let Some(view) = bela_native::object::instance::view(&state)?
            && let Some(object) = foreign(self.py, &view.object()?)
        {
            return Ok(object);
        }
        // A source-owned cached callable already retains its exact runtime
        // function (including caller metadata). Avoid the general shared-view
        // catalog when that projection is present; other runtimes still use
        // the normal codec. Do not call into the shared codec for scalar leaves.
        if matches!(v, Value::Shared(_))
            && let Some(view) = bela_native::object::callable::retained_projection(v)
            && let Some(object) = foreign(self.py, &view)
        {
            return Ok(object);
        }
        to_py(self.py, v.clone(), self.receiver.as_ref()).map_err(py_err)
    }
}

mod collections;
mod construction;
mod conversion;
mod dispatch;
mod hooks;
mod inspection;
mod matrices;
mod module_cache;
mod object_program;
mod operators;
mod optics;
mod polys;
mod polys_assembly;
mod protocol_modules;
mod record_protocol;
mod runtime;

// Service groups expand into this one impl in the original method order.
// Existing helpers preserve object, exception and callback-lifetime rules.
mod services;

impl Host for PyHost<'_> {
    fn parameter_count(&self, f: &Value) -> Result<Option<usize>, NativeError> {
        let f = self.obj(f)?;
        let Ok(signature) = self
            .py
            .import("inspect")
            .and_then(|m| m.call_method1("signature", (f,)))
        else {
            return Ok(None);
        };
        let mut count = 0;
        for p in signature
            .getattr("parameters")
            .and_then(|p| p.call_method0("values"))
            .and_then(|v| v.try_iter())
            .map_err(py_err)?
        {
            let kind: String = p
                .and_then(|p| p.getattr("kind"))
                .and_then(|k| k.getattr("name"))
                .and_then(|n| n.extract())
                .map_err(py_err)?;
            match kind.as_str() {
                "POSITIONAL_ONLY" | "POSITIONAL_OR_KEYWORD" => count += 1,
                _ => return Ok(None),
            }
        }
        Ok(Some(count))
    }

    fn trace_index_formula(
        &self,
        f: &Value,
        indices: &[Expr],
    ) -> Result<Option<Value>, NativeError> {
        let f = self.obj(f)?;
        let indices = indices
            .iter()
            .map(|i| self.obj(&Value::Expr(i.clone())))
            .collect::<Result<Vec<_>, _>>()?;
        let indices = pyo3::types::PyTuple::new(self.py, indices).map_err(py_err)?;
        let body = self
            .module("sympy_bela._formula_trace")
            .map_err(py_err)?
            .getattr("_trace_index_formula")
            .map_err(py_err)?
            .call1((f, indices))
            .map_err(py_err)?;
        if body.is_none() {
            return Ok(None);
        }
        Ok(Some(super::convert::to_value(&body).map_err(py_err)?))
    }

    fn rational_ground_zero_division(&self) -> Option<&'static str> {
        // SymPy's FLINT ground types word this diagnostic differently.
        self.flint_ground_types().then_some("fmpq division by zero")
    }

    fn flint_ground_types(&self) -> bool {
        crate::external::flint_ground_types(self.py)
    }

    fn owner_service(
        &self,
        spec: &'static bela_native::payload::CapabilitySpec,
        arguments: &[Value],
    ) -> Option<bela_native::Result<Value>> {
        if std::ptr::eq(
            spec,
            &bela_native_polys::ops::slim_po3_factories::FLAT_RESULT,
        ) && matches!(arguments[0], Value::Foreign(_))
        {
            return Some(polys_assembly::flat_result(self, &arguments[0]).map_err(py_err));
        }
        if std::ptr::eq(spec, &bela_native_polys::ops::slim_po3_assembly::RING) {
            return Some(polys_assembly::ring(self, arguments).map_err(py_err));
        }
        if std::ptr::eq(
            spec,
            &bela_native_polys::ops::polys::order_object15::PREPARE_KEY,
        ) {
            return Some(polys_assembly::prepare_key(self, arguments).map_err(py_err));
        }
        if std::ptr::eq(spec, &bela_native_polys::ops::slim_po3_assembly::ALIASES) {
            return Some(polys_assembly::aliases(self, arguments).map_err(py_err));
        }
        if std::ptr::eq(
            spec,
            &bela_native_polys::ops::slim_po3_assembly::RING_PREFIX,
        ) {
            return Some(polys_assembly::ring_prefix(self, arguments).map_err(py_err));
        }
        if std::ptr::eq(
            spec,
            &bela_native_polys::ops::polys::benchmarks::INTEGER_LITERAL,
        ) {
            let terms = bela_native_polys::ops::polys::benchmarks::integer_literal(&arguments[1])
                .expect("native fixture literal selection");
            return Some(
                polys_assembly::sparse_integer_terms(self, &arguments[0], terms).map_err(py_err),
            );
        }
        if std::ptr::eq(
            spec,
            &bela_native_polys::ops::slim_po3_assembly::SPARSE_INTEGER,
        ) {
            return Some(polys_assembly::sparse_integer(self, arguments).map_err(py_err));
        }
        if std::ptr::eq(spec, &bela_native_polys::ops::slim_po3_assembly::GENERATORS) {
            return Some(polys_assembly::generators(self, arguments).map_err(py_err));
        }
        use bela_native_polys::runtime::host_polynomials as owner;
        if std::ptr::eq(spec, &owner::MATRIX_REP) {
            return Some(
                self.matrix_rep(&arguments[0])
                    .and_then(owner::encode_matrix_rep),
            );
        }
        if std::ptr::eq(spec, &owner::DOMAIN_MATRIX) {
            return Some(
                self.domain_matrix(&arguments[0])
                    .and_then(owner::encode_domain_matrix),
            );
        }

        if std::ptr::eq(spec, &owner::AGCA_ELEMENT) {
            let (argument_0,) = owner::decode_agca_element_arguments(arguments);
            return Some(
                self.agca_element(argument_0)
                    .map(owner::encode_agca_element_result),
            );
        }
        if std::ptr::eq(spec, &owner::AGCA_IDEAL) {
            let (argument_0,) = owner::decode_agca_ideal_arguments(arguments);
            return Some(
                self.agca_ideal(argument_0)
                    .map(owner::encode_agca_ideal_result),
            );
        }
        if std::ptr::eq(spec, &owner::AGCA_MODULE) {
            let (argument_0,) = owner::decode_agca_module_arguments(arguments);
            return Some(
                self.agca_module(argument_0)
                    .map(owner::encode_agca_module_result),
            );
        }
        if std::ptr::eq(spec, &owner::ALGEBRAIC_FIELD) {
            let (argument_0,) = owner::decode_algebraic_field_arguments(arguments);
            return Some(
                self.algebraic_field(argument_0)
                    .map(owner::encode_algebraic_field_result),
            );
        }
        if std::ptr::eq(spec, &owner::ALGEBRAIC_FIELD_OVER) {
            let (argument_0, argument_1, argument_2) =
                owner::decode_algebraic_field_over_arguments(arguments);
            return Some(
                self.algebraic_field_over(argument_0, argument_1, argument_2)
                    .map(owner::encode_algebraic_field_over_result),
            );
        }
        if std::ptr::eq(spec, &owner::ANP_VALUE) {
            let (argument_0,) = owner::decode_anp_value_arguments(arguments);
            return Some(
                self.anp_value(argument_0)
                    .map(owner::encode_anp_value_result),
            );
        }
        if std::ptr::eq(spec, &owner::DENSE_FRACTION) {
            let (argument_0,) = owner::decode_dense_fraction_arguments(arguments);
            return Some(
                self.dense_fraction(argument_0)
                    .map(owner::encode_dense_fraction_result),
            );
        }
        if std::ptr::eq(spec, &owner::DENSE_POLYNOMIAL_SNAPSHOT) {
            let (argument_0,) = owner::decode_dense_polynomial_snapshot_arguments(arguments);
            return Some(
                self.dense_polynomial_snapshot(argument_0)
                    .map(owner::encode_dense_polynomial_snapshot_result),
            );
        }
        if std::ptr::eq(spec, &owner::DOMAIN_ELEMENT) {
            let (argument_0,) = owner::decode_domain_element_arguments(arguments);
            return Some(
                self.domain_element(argument_0)
                    .map(owner::encode_domain_element_result),
            );
        }
        if std::ptr::eq(spec, &owner::DOMAIN_ELEMENT_IN) {
            let (argument_0, argument_1) = owner::decode_domain_element_in_arguments(arguments);
            return Some(
                self.domain_element_in(argument_0, argument_1)
                    .map(owner::encode_domain_element_in_result),
            );
        }
        if std::ptr::eq(spec, &owner::DOMAIN_OBJECT) {
            let (argument_0,) = owner::decode_domain_object_arguments(arguments);
            return Some(
                self.domain_object(argument_0)
                    .map(owner::encode_domain_object_result),
            );
        }
        if std::ptr::eq(spec, &owner::GROEBNER_BASIS) {
            let (argument_0,) = owner::decode_groebner_basis_arguments(arguments);
            return Some(
                self.groebner_basis(argument_0)
                    .map(owner::encode_groebner_basis_result),
            );
        }
        if std::ptr::eq(spec, &owner::INTRINSIC_DOMAIN) {
            let (argument_0,) = owner::decode_intrinsic_domain_arguments(arguments);
            return Some(
                self.intrinsic_domain(argument_0)
                    .map(owner::encode_intrinsic_domain_result),
            );
        }
        if std::ptr::eq(spec, &owner::OWN_DOMAIN) {
            let (argument_0,) = owner::decode_own_domain_arguments(arguments);
            return Some(
                self.own_domain(argument_0)
                    .map(owner::encode_own_domain_result),
            );
        }
        if std::ptr::eq(spec, &owner::OWN_POLYNOMIAL_RECORD) {
            let (argument_0,) = owner::decode_own_polynomial_record_arguments(arguments);
            return Some(
                self.own_polynomial_record(argument_0)
                    .map(owner::encode_own_polynomial_record_result),
            );
        }
        if std::ptr::eq(spec, &owner::POLY_DOMAIN) {
            let (argument_0,) = owner::decode_poly_domain_arguments(arguments);
            return Some(
                self.poly_domain(argument_0)
                    .map(owner::encode_poly_domain_result),
            );
        }
        if std::ptr::eq(spec, &owner::POLY_RING) {
            let (argument_0,) = owner::decode_poly_ring_arguments(arguments);
            return Some(
                self.poly_ring(argument_0)
                    .map(owner::encode_poly_ring_result),
            );
        }
        if std::ptr::eq(spec, &owner::POLYNOMIAL_RECORD) {
            let (argument_0,) = owner::decode_polynomial_record_arguments(arguments);
            return Some(
                self.polynomial_record(argument_0)
                    .map(owner::encode_polynomial_record_result),
            );
        }
        if std::ptr::eq(spec, &owner::PUISEUX_RING) {
            let (argument_0,) = owner::decode_puiseux_ring_arguments(arguments);
            return Some(
                self.puiseux_ring(argument_0)
                    .map(owner::encode_puiseux_ring_result),
            );
        }
        if std::ptr::eq(spec, &owner::PUISEUX_VALUE) {
            let (argument_0,) = owner::decode_puiseux_value_arguments(arguments);
            return Some(
                self.puiseux_value(argument_0)
                    .map(owner::encode_puiseux_value_result),
            );
        }
        if std::ptr::eq(spec, &owner::ROOT_INTERVAL) {
            let (argument_0,) = owner::decode_root_interval_arguments(arguments);
            return Some(
                self.root_interval(argument_0)
                    .map(owner::encode_root_interval_result),
            );
        }
        None
    }

    fn capability_into(
        &self,
        _core: &bela_core::Context,
        source: &Value,
        request: bela_native::payload::CapabilityRequest<'_>,
        output: &mut dyn std::any::Any,
    ) -> Result<bela_native::payload::Attempt<()>, NativeError> {
        match super::codecs::matrices::capability_into(self, source, &request, output)? {
            bela_native::payload::Attempt::Declined => {
                super::codecs::files::capability_into(self, source, &request, output)
            }
            handled => Ok(handled),
        }
    }
    fn capability(
        &self,
        core: &Context,
        source: &Value,
        request: bela_native::payload::CapabilityRequest<'_>,
    ) -> Result<bela_native::payload::Attempt<Value>, NativeError> {
        if let Some(result) = super::codecs::matrices::capability(self, core, source, &request) {
            return result;
        }
        if let Some(codec) = super::codecs::capability(request.spec) {
            return (codec.decode)(self, core, &self.obj(source)?, request.arguments);
        }
        (request.spec.native)(
            &bela_native::Ctx::new(core, self),
            source,
            request.arguments,
        )
    }
    services::objects::methods_0!();
    services::containers::methods_0!();
    services::runtime::methods_0!();
    services::physics::methods_0!();
    services::containers::methods_1!();
    services::physics::methods_1!();
    services::containers::methods_2!();
    services::runtime::methods_1!();
    services::physics::methods_2!();
    services::errors::methods_0!();
    services::runtime::methods_2!();
    services::polynomials::methods_0!();
    services::numbers::methods_0!();
    services::iteration::methods_0!();
    services::objects::methods_1!();
    services::polynomials::methods_1!();
    services::comparison::methods_0!();
    services::errors::methods_1!();
    services::iteration::methods_1!();
    services::errors::methods_2!();
    services::containers::methods_3!();
    services::errors::methods_3!();
    services::expressions::methods_0!();
    services::free_groups::methods_0!();
    services::containers::methods_4!();
    services::comparison::methods_1!();
    services::free_groups::methods_1!();
    services::iteration::methods_2!();
    services::arrays::methods_1!();
    services::containers::methods_5!();
    services::calls::methods_0!();
    services::free_groups::methods_2!();
    services::conversion::methods_0!();
    services::runtime::methods_3!();
    services::conversion::methods_1!();
    services::comparison::methods_2!();
    services::calls::methods_1!();
    services::runtime::methods_4!();
    services::calls::methods_2!();
    services::printing::methods_0!();
    services::comparison::methods_3!();
    services::numbers::methods_1!();
    services::conversion::methods_2!();
    services::calls::methods_3!();
    services::expressions::methods_1!();
    services::numbers::methods_2!();
    services::containers::methods_6!();
    services::objects::methods_2!();
    services::arithmetic::methods_0!();
    services::expressions::methods_2!();
    services::containers::methods_7!();
    services::numbers::methods_3!();
    services::containers::methods_8!();
    services::objects::methods_3!();
    services::containers::methods_9!();
    services::printing::methods_1!();
    services::containers::methods_10!();
    services::objects::methods_4!();
    services::containers::methods_11!();
    services::calls::methods_4!();
    services::expressions::methods_3!();
    services::objects::methods_5!();
    services::calls::methods_5!();
    services::physics::methods_3!();
    services::objects::methods_6!();
    services::polynomials::methods_2!();
    services::objects::methods_7!();
    services::polynomials::methods_3!();
    services::calls::methods_6!();
    services::polynomials::methods_4!();
    services::printing::methods_2!();
    services::numbers::methods_4!();
    services::matrices::methods_2!();
    services::polynomials::methods_5!();
    services::expressions::methods_4!();
    services::errors::methods_4!();
    services::expressions::methods_5!();
    services::arrays::methods_2!();
    services::expressions::methods_6!();
    services::iteration::methods_3!();
    services::expressions::methods_7!();
    services::printing::methods_3!();
    services::errors::methods_5!();
    services::printing::methods_4!();
    services::runtime::methods_5!();
    services::polynomials::methods_6!();
    services::comparison::methods_4!();
    services::expressions::methods_8!();
    services::containers::methods_12!();
    services::calls::methods_7!();
    services::containers::methods_13!();
    services::randomness::methods_0!();
    services::containers::methods_14!();
    services::objects::methods_8!();
    services::iteration::methods_4!();
    services::numbers::methods_5!();
    services::errors::methods_6!();
    services::objects::methods_9!();
    services::expressions::methods_9!();
    services::physics::methods_4!();
    services::expressions::methods_10!();
    services::containers::methods_15!();
    services::objects::methods_10!();
    services::conversion::methods_3!();
    services::comparison::methods_5!();
    services::containers::methods_16!();
    services::expressions::methods_11!();
    services::physics::methods_5!();
    services::calls::methods_8!();
    services::expressions::methods_12!();
    services::arithmetic::methods_1!();
    services::numbers::methods_6!();
    services::arithmetic::methods_2!();
    services::containers::methods_slim_pr1!();
}

impl PyHost<'_> {
    services::matrices::methods_0!();
    services::matrices::methods_1!();
    services::matrices::methods_3!();
    services::matrices::methods_4!();
}

pub(crate) use collections::builtin_dict_storage_iterator;

include!("host/polys_overrides.rs");
