//! Materialization of native-polys' closed, typed source record batches.
//! Generator publication is closed; the header prefix deliberately retains
//! normal collection and live Python operations at every callback boundary.
use super::{PyHost, record_protocol};
use crate::native::{self as adapter, bound_operation, free_groups::raw};
use bela_native::{Host, Value, object::record_protocol::DictBatch};
use bela_native_polys::ops::{slim_po3_assembly as owner, slim_po3_family as family};
use pyo3::{
    prelude::*,
    types::{PyInt, PySet, PyTuple},
};

/// Materialize the native owner's complete tuple return expression, without
/// converting the getter's physical result to an intermediate Value packet.
pub(super) fn flat_result(host: &PyHost<'_>, owner: &Value) -> PyResult<Value> {
    let py = host.python();
    let parent = host.obj(owner).map_err(|e| adapter::error(py, e))?;
    let field = bela_native_polys::ops::slim_po3_factories::GENERATOR_FIELD;
    let gens = crate::polys::agca::stored_field(&parent, field)
        .unwrap_or_else(|| parent.getattr(host.name(field)))?;
    let prefix = PyTuple::new(py, [&parent])?;
    Ok(raw(prefix.add(gens)?))
}

/// Sequential header materialization, not an exact-class shortcut. In
/// particular, publishing the tuple precedes hashing, and every following
/// write selects the live setter again after any hash/setter callback.
pub(super) fn ring_prefix(host: &PyHost<'_>, arguments: &[Value]) -> PyResult<Value> {
    let py = host.python();
    let arguments = arguments
        .iter()
        .map(|v| host.obj(v).map_err(|e| adapter::error(py, e)))
        .collect::<PyResult<Vec<_>>>()?;
    let parent = &arguments[0];
    let name = arguments[1].getattr(pyo3::intern!(py, "__name__"))?;
    let mut hash_items = Vec::with_capacity(5);
    hash_items.push(name);
    hash_items.extend_from_slice(&arguments[2..6]);
    let tuple = PyTuple::new(py, hash_items)?;
    parent.setattr(pyo3::intern!(py, "_hash_tuple"), &tuple)?;
    let hash = if std::mem::size_of::<isize>() == 8 {
        let mut hashes = [0; 5];
        // Do not hoist the last-member proof over an earlier hash callback:
        // that callback can replace the class/namespace used by order.__hash__.
        let member_hash = |index| -> PyResult<i64> {
            // SAFETY: this is our exact five-item tuple. Match tuple_hash's
            // borrowed-item hashing, without extra observable owner refs.
            let hash = unsafe {
                let member = pyo3::ffi::PyTuple_GetItem(tuple.as_ptr(), index);
                pyo3::ffi::PyObject_Hash(member)
            };
            if hash == -1 {
                Err(PyErr::fetch(py))
            } else {
                Ok(hash as i64)
            }
        };
        for (i, lane) in hashes.iter_mut().take(4).enumerate() {
            *lane = member_hash(i as isize)?;
        }
        let lowered = {
            let order = tuple.get_item(4)?;
            closed(host, || {
                if bela_core::bela_mp::mpf::error_maybe_pending()
                    || !record_protocol::probe(
                        host,
                        Some(&raw(order.clone())),
                        &owner::LEX_ORDER_PROTOCOL,
                    )?
                {
                    return Ok(Value::None);
                }
                // Arm immediately after the positive probe, even if a later
                // namespace/metaclass check declines the lowering.
                let class = order.getattr(pyo3::intern!(py, "__class__"))?;
                if !class.get_type().is(py.get_type::<pyo3::types::PyType>())
                    || !record_protocol::globals(py, "sympy.polys.orderings", &["hash"])
                {
                    return Ok(Value::None);
                }
                Ok(Value::int(class.hash()? as i64))
            })?
        };
        // The proof's temporary references are gone before any fallback hash.
        hashes[4] = match lowered {
            Value::Int(hash) => hash.to_i64().expect("runtime hash fits i64"),
            _ => member_hash(4)?,
        };
        owner::header_hash(hashes) as isize
    } else {
        tuple.hash()?
    };
    parent.setattr(pyo3::intern!(py, "_hash"), hash)?;
    for (name, argument) in owner::HEADER_FIELDS {
        parent.setattr(host.name(name), &arguments[*argument])?;
    }
    Ok(Value::None)
}

/// Publish aliases with ordinary, sequential runtime lookups. Unlike the
/// closed generator path this must retain getters, instance checks and setters
/// (including a replacement class' __instancecheck__) at their source boundary.
pub(super) fn aliases(host: &PyHost<'_>, arguments: &[Value]) -> PyResult<Value> {
    let parent = host
        .obj(&arguments[0])
        .map_err(|e| adapter::error(host.python(), e))?;
    let Value::Str(module) = &arguments[1] else {
        unreachable!("native-polys alias packet")
    };
    aliases_with_class(host, parent, module, None)
}

fn aliases_with_class(
    host: &PyHost<'_>,
    parent: Bound<'_, PyAny>,
    module: &str,
    selected: Option<Py<PyAny>>,
) -> PyResult<Value> {
    let py = host.python();
    let (symbols, generators, name) = owner::ALIAS_FIELDS;
    enum Members<'py> {
        Tuple(pyo3::types::iter::BoundTupleIterator<'py>),
        Other(std::vec::IntoIter<Bound<'py, PyAny>>),
    }
    impl<'py> Iterator for Members<'py> {
        type Item = Bound<'py, PyAny>;
        fn next(&mut self) -> Option<Self::Item> {
            match self {
                Self::Tuple(items) => items.next(),
                Self::Other(items) => items.next(),
            }
        }
    }
    fn snapshot(value: Bound<'_, PyAny>) -> PyResult<Members<'_>> {
        if let Ok(tuple) = value.cast_exact::<PyTuple>() {
            // Immutable membership needs no copied vector or length hint.
            Ok(Members::Tuple(tuple.iter()))
        } else {
            Ok(Members::Other(
                value.try_iter()?.collect::<PyResult<Vec<_>>>()?.into_iter(),
            ))
        }
    }
    let symbols = snapshot(parent.getattr(host.name(symbols))?)?;
    let generators = snapshot(parent.getattr(host.name(generators))?)?;
    // binding() is module_value()'s physical-object lookup, without the
    // intermediate foreign Value allocation and immediate decoding.
    let class = match selected {
        Some(class) => class.into_bound(py),
        None => host
            .binding(
                module,
                owner::ALIAS_CLASS,
                Value::Class(owner::ALIAS_CLASS.into()),
            )
            .map_err(|e| adapter::error(py, e))?,
    };
    let alternate = class
        .is(py.get_type::<crate::polys::polyclasses::anp::PyANP>())
        .then(|| raw(class.clone()));
    let name_field = host.name(name);
    for (symbol, generator) in symbols.zip(generators) {
        let instance = if let Some(class) = &alternate {
            host.instance_of(&raw(symbol.clone()), class)
                .map_err(|e| adapter::error(py, e))?
        } else {
            symbol.is_instance(&class)?
        };
        if !instance {
            continue;
        }
        let value = symbol.getattr(&name_field)?;
        let name = if let Ok(text) = value.cast_exact::<pyo3::types::PyString>() {
            text.clone()
        } else {
            // A subclass may override __str__; only exact builtin text is inert.
            value.str()?
        };
        if super::inspection::optional_attribute(&parent, &name)?.is_none() {
            parent.setattr(name, generator)?;
        }
    }
    Ok(Value::None)
}

// Optional CPython implementation API, never a load-time ABI dependency. Only
// the audited 64-bit CPython versions use this signature/known-hash dict-to-set
// path; other runtimes retain ordinary set construction. No layout access.
fn known_hash_set<'py>(
    py: Python<'py>,
    gens: &Bound<'py, PyTuple>,
    hashes: &[i64],
) -> PyResult<Bound<'py, PySet>> {
    use pyo3::{ffi, types::PyDict};
    use std::{
        ffi::{CStr, c_int},
        sync::OnceLock,
    };
    type Insert = unsafe extern "C" fn(
        *mut ffi::PyObject,
        *mut ffi::PyObject,
        *mut ffi::PyObject,
        isize,
    ) -> c_int;
    static INSERT: OnceLock<Option<Insert>> = OnceLock::new();
    // Dict-to-set bulk preallocation changes table size/iteration order at
    // five keys. Keep that case on the exact source tuple construction path.
    if gens.len() > 4 || bela_core::bela_mp::mpf::error_maybe_pending() {
        return PySet::new(py, gens.iter());
    }
    let insert = INSERT.get_or_init(|| {
        if std::mem::size_of::<isize>() != 8 {
            return None;
        }
        let version = unsafe { CStr::from_ptr(ffi::Py_GetVersion()) }
            .to_str()
            .ok()?;
        let mut version = version.split('.');
        if version.next()? != "3" || !matches!(version.next()?, "11" | "12" | "13" | "14") {
            return None;
        }
        let library = adapter::type_watch::process_library()?;
        unsafe {
            library
                .get::<Insert>(b"_PyDict_SetItem_KnownHash\0")
                .ok()
                .map(|f| *f)
        }
    });
    // The caller has proved canonical cached element hashing, fresh instances
    // and distinct hashes. A pending native error still takes the ordinary
    // source hash-slot handoff, rather than skipping that boundary.
    let Some(insert) = insert else {
        return PySet::new(py, gens.iter());
    };
    assert_eq!(gens.len(), hashes.len(), "native generator hash packet");
    let dictionary = PyDict::new(py);
    let none = py.None();
    for (element, &hash) in gens.iter().zip(hashes) {
        let result = unsafe {
            insert(
                dictionary.as_ptr(),
                element.as_ptr(),
                none.as_ptr(),
                hash as isize,
            )
        };
        if result < 0 {
            return Err(PyErr::fetch(py));
        }
    }
    // CPython's exact-dict set constructor reads the stored hashes. These
    // temporary dictionary keys are the fresh generators, never cached keys.
    unsafe { Bound::from_owned_ptr_or_err(py, ffi::PySet_New(dictionary.as_ptr()))? }
        .cast_into::<PySet>()
        .map_err(Into::into)
}

pub(super) fn generators(host: &PyHost<'_>, arguments: &[Value]) -> PyResult<Value> {
    let py = host.python();
    let parent_value = &arguments[0];
    let one = &arguments[1];
    if !record_protocol::probe(host, Some(parent_value), &family::GENERATOR_PARENT_PROTOCOL)?
        || !record_protocol::globals(
            py,
            "sympy.polys.rings",
            &["tuple", "range", "hash", "frozenset", "set"],
        )
        || !record_protocol::globals(py, "builtins", &["super"])
    {
        return Ok(Value::None);
    }
    let parent = host.obj(parent_value).map_err(|e| adapter::error(py, e))?;
    let dtype = parent.getattr(pyo3::intern!(py, "dtype"))?;
    let Some((name, prototype)) = bound_operation(&dtype) else {
        return Ok(Value::None);
    };
    if name != "PolyElement.new"
        || !record_protocol::probe(
            host,
            Some(&raw(prototype.clone())),
            &family::GENERATOR_ELEMENT_PROTOCOL,
        )?
        || !prototype.getattr(pyo3::intern!(py, "ring"))?.is(&parent)
    {
        return Ok(Value::None);
    }
    let count = parent.getattr(pyo3::intern!(py, "ngens"))?;
    if !count.is_exact_instance_of::<PyInt>() {
        return Ok(Value::None);
    }
    let Ok(n) = count.extract::<usize>() else {
        return Ok(Value::None);
    };
    let Some(coefficient_hash) = host
        .immutable_scalar_hash(one, false)
        .map_err(|e| adapter::error(py, e))?
    else {
        return Ok(Value::None);
    };
    let hash = raw(parent.getattr(pyo3::intern!(py, "_hash"))?);
    let Some(parent_hash) = host
        .immutable_scalar_hash(&hash, true)
        .map_err(|e| adapter::error(py, e))?
    else {
        return Ok(Value::None);
    };
    let Some((keys, hashes)) = owner::generator_plan(n, coefficient_hash, parent_hash) else {
        return Ok(Value::None);
    };
    let fields = [("ring", parent_value.clone())];
    let hash_values = hashes.iter().copied().map(Value::int).collect::<Vec<_>>();
    let suffixes = [("_hash", hash_values.as_slice())];
    let batch = DictBatch {
        protocol: &family::GENERATOR_ELEMENT_PROTOCOL,
        fields: &fields,
        keys: &keys,
        item: one,
        suffixes: &suffixes,
        method: None,
    };
    let Some(gens) = record_protocol::batch(host, &batch)? else {
        return Ok(Value::None);
    };
    let gens = host.obj(&gens).map_err(|e| adapter::error(py, e))?;
    // The owner proved ordinary setters and canonical element hashing; no
    // observer can intervene between the source-ordered plain writes.
    parent.setattr(pyo3::intern!(py, "gens"), &gens)?;
    let set = known_hash_set(py, gens.cast::<PyTuple>()?, &hashes)?;
    parent.setattr(pyo3::intern!(py, "_gens_set"), set)?;
    Ok(Value::Bool(true))
}

/// Closed source dictionary materialization. No coefficient conversion or
/// mathematical normalization is performed here; the packet is over ZZ.
pub(super) fn sparse_integer(host: &PyHost<'_>, arguments: &[Value]) -> PyResult<Value> {
    use bela_polys::domain::{Coef, Dom};
    let Value::Payload(payload) = &arguments[1] else {
        unreachable!("native-polys sparse publication packet");
    };
    let Some(element) = bela_native_polys::models::transport::ELEM.borrow(payload) else {
        unreachable!("native-polys sparse publication element");
    };
    let Coef::Poly(poly) = &element.coef else {
        unreachable!("native-polys sparse publication coefficient");
    };
    if poly.ring.dom != Dom::ZZ || poly.terms.values().any(|c| !matches!(c, Coef::Int(_))) {
        return Ok(Value::None);
    }
    sparse_integer_terms(host, &arguments[0], &poly.terms)
}

pub(super) fn sparse_integer_terms(
    host: &PyHost<'_>,
    parent_value: &Value,
    terms: &bela_polys::rings::TermMap,
) -> PyResult<Value> {
    use bela_polys::domain::Coef;
    let py = host.python();
    let mut body = || {
        if !record_protocol::probe(host, Some(parent_value), &owner::SPARSE_PARENT_PROTOCOL)
            .map_err(super::py_err)?
        {
            return Ok(Value::None);
        }
        let parent = host.obj(parent_value)?;
        let dtype = parent
            .getattr(pyo3::intern!(py, "dtype"))
            .map_err(super::py_err)?;
        let Some((name, prototype)) = bound_operation(&dtype) else {
            return Ok(Value::None);
        };
        if name != "PolyElement.new"
            || !record_protocol::probe(
                host,
                Some(&raw(prototype.clone())),
                &family::GENERATOR_ELEMENT_PROTOCOL,
            )
            .map_err(super::py_err)?
            || !prototype
                .getattr(pyo3::intern!(py, "ring"))
                .map_err(super::py_err)?
                .is(&parent)
            || !record_protocol::globals(py, "sympy.polys.rings", &["super"])
            || !record_protocol::globals(py, "builtins", &["super"])
        {
            return Ok(Value::None);
        }
        let fields = [("ring", parent_value.clone())];
        let batch = DictBatch {
            protocol: &family::GENERATOR_ELEMENT_PROTOCOL,
            fields: &fields,
            keys: &[None],
            item: &Value::None,
            suffixes: &[],
            method: None,
        };
        let Some(records) = record_protocol::batch(host, &batch).map_err(super::py_err)? else {
            return Ok(Value::None);
        };
        let records = host.obj(&records)?;
        let object = records.get_item(0).map_err(super::py_err)?;
        let dictionary = object
            .cast::<pyo3::types::PyDict>()
            .map_err(|e| super::py_err(e.into()))?;
        for (monomial, coefficient) in terms.in_order() {
            let Coef::Int(coefficient) = coefficient else {
                unreachable!("checked integer coefficients")
            };
            let key = PyTuple::new(py, monomial.iter().copied()).map_err(super::py_err)?;
            let coefficient = crate::pyint::big_to_py(py, coefficient).map_err(super::py_err)?;
            dictionary
                .set_item(key, coefficient)
                .map_err(super::py_err)?;
        }
        Ok(raw(object))
    };
    host.closed_record_assembly(&mut body)
        .map(|value| value.unwrap_or(Value::None))
        .map_err(|e| adapter::error(py, e))
}

/// Execute the native owner's key-preparation protocol sequentially on its
/// runtime objects. Every global, instance check, conversion, item access and
/// getter remains live; failures return to the owner's formatting continuation.
pub(super) fn prepare_key(host: &PyHost<'_>, arguments: &[Value]) -> PyResult<Value> {
    use bela_native_polys::ops::polys::order_object15 as key;
    use pyo3::types::PyString;
    let py = host.python();
    let binding = |name, fallback| {
        host.binding(key::MODULE, name, fallback)
            .map_err(|e| adapter::error(py, e))
    };
    let instance = |value: &Bound<'_, PyAny>, name, fallback| -> PyResult<bool> {
        let function = binding("isinstance", Value::Builtin("isinstance"))?;
        let class = binding(name, fallback)?;
        function.call1((value, class))?.is_truthy()
    };
    let packet = |tag, order| Value::Tuple(vec![Value::int(tag), raw(order)]);
    let mut order = host.obj(&arguments[0]).map_err(|e| adapter::error(py, e))?;
    let ready = closed(host, || {
        if bela_core::bela_mp::mpf::error_maybe_pending() || !adapter::method::binding_is_inert(py)
        {
            return Ok(Value::Bool(false));
        }
        let namespace = integer_prefix::order_namespace(py, &order);
        if namespace.is_none() && !record_protocol::globals(py, key::MODULE, &["isinstance", "str"])
        {
            return Ok(Value::Bool(false));
        }
        let plain_string = order.get_type().is(py.get_type::<PyString>());
        let class = if plain_string {
            order.get_type().into_any()
        } else {
            if namespace.is_none()
                && !record_protocol::probe(
                    host,
                    Some(&raw(order.clone())),
                    &owner::LEX_ORDER_PROTOCOL,
                )?
            {
                return Ok(Value::Bool(false));
            }
            // Arm immediately after the positive probe.
            order.getattr(pyo3::intern!(py, "__class__"))?
        };
        let module = match namespace {
            Some(module) => module,
            None => {
                let Some(module) =
                    super::protocol_modules::module(py, "sympy_bela.polys.orderings")
                else {
                    return Ok(Value::Bool(false));
                };
                module
            }
        };
        let Some(symbol) = module.dict().get_item(pyo3::intern!(py, "Symbol"))? else {
            return Ok(Value::Bool(false));
        };
        let Ok(symbol) = symbol.cast::<pyo3::types::PyType>() else {
            return Ok(Value::Bool(false));
        };
        if !symbol.get_type().is(py.get_type::<pyo3::types::PyType>()) {
            return Ok(Value::Bool(false));
        }
        let class = class.cast::<pyo3::types::PyType>()?;
        // Builtin isinstance, ordinary __class__, and exact type metaclass:
        // this is an inert negative check, not a skipped user instancecheck.
        let negative =
            unsafe { pyo3::ffi::PyType_IsSubtype(class.as_type_ptr(), symbol.as_type_ptr()) == 0 };
        if negative && plain_string {
            Ok(Value::int(1))
        } else {
            Ok(Value::Bool(negative))
        }
    })?;
    let plain_string = matches!(ready, Value::Int(_));
    if matches!(ready, Value::Bool(true)) {
        return Ok(packet(key::KEY_READY, order));
    }
    if order.is_none() {
        order = binding("lex", key::default_order(0))?;
    }
    if !plain_string && instance(&order, "Symbol", Value::Class("Symbol".into()))? {
        let text = binding("str", Value::Builtin("str"))?.call1((&order,))?;
        let text = if let Ok(string) = text.cast::<PyString>()
            && let Ok(contents) = string.to_str()
        {
            contents.to_owned()
        } else {
            text.str()?.to_string_lossy().into_owned()
        };
        order = PyString::new(py, &text).into_any();
    }
    if plain_string || instance(&order, "str", Value::Builtin("str"))? {
        let mapping = binding("_monomial_key", key::default_order_map())?;
        order = match mapping.get_item(&order) {
            Ok(order) => order,
            Err(error) if error.is_instance_of::<pyo3::exceptions::PyKeyError>(py) => {
                return Ok(packet(key::KEY_MISSING, order));
            }
            Err(error) => return Err(error),
        };
    }
    if crate::attr::getattr_opt(&order, pyo3::intern!(py, "__call__"))?.is_none() {
        return Ok(packet(key::KEY_NOT_CALLABLE, order));
    }
    Ok(packet(key::KEY_READY, order))
}

fn closed(host: &PyHost<'_>, mut body: impl FnMut() -> PyResult<Value>) -> PyResult<Value> {
    host.closed_record_assembly(&mut || body().map_err(super::py_err))
        .map(|value| value.unwrap_or(Value::None))
        .map_err(|e| adapter::error(host.python(), e))
}

/// Source-ordered materialization on already validated constructor operands.
/// Only the prototype/generator batches are closed; all hash, getter, setter,
/// method-cache and alias boundaries remain ordinary sequential operations.
pub(super) fn ring(host: &PyHost<'_>, arguments: &[Value]) -> PyResult<Value> {
    use bela_native_polys::ops::{polys::order_object15, slim_po3_monomials};
    let py = host.python();
    let object = |value: &Value| host.obj(value).map_err(|e| adapter::error(py, e));
    let n = owner::assembly_arity(&arguments[2]);
    let class = object(&arguments[0])?;
    // As in allocate(), object.__new__ precedes materializing the symbol tuple.
    // Use the same checked loaded-module resolution as other host lookups,
    // rather than importing builtins again through the generic value codec.
    let allocator = host
        .module("builtins")?
        .getattr(pyo3::intern!(py, "object"))?;
    let parent = if allocator.is(py.get_type::<PyAny>()) {
        // Immutable implementation metadata of the genuine builtin type, not
        // a cached source binding. Replacements retain ordinary lookup/call.
        static NEW: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
        let new = NEW.get_or_try_init(py, || {
            allocator
                .getattr(pyo3::intern!(py, "__new__"))
                .map(Bound::unbind)
        })?;
        new.bind(py).call1((&class,))?
    } else {
        allocator
            .getattr(pyo3::intern!(py, "__new__"))?
            .call1((&class,))?
    };
    let symbols = object(&arguments[1])?;
    let count = object(&arguments[2])?;
    let domain = object(&arguments[3])?;
    let order = object(&arguments[4])?;
    let parent_value = raw(parent.clone());
    let mut alias_class = None;
    let whole = closed(host, || {
        integer_prefix::run(
            host,
            &parent_value,
            &parent,
            integer_prefix::Header {
                class: &class,
                symbols: &symbols,
                count: &count,
                domain: &domain,
                order: &order,
            },
            n,
            &mut alias_class,
        )
    })?;
    if matches!(whole, Value::Bool(true)) {
        aliases_with_class(host, parent.clone(), "sympy.polys.rings", alias_class)?;
        return Ok(parent_value);
    }
    let header = [
        parent_value.clone(),
        raw(class),
        raw(symbols),
        raw(count),
        raw(domain.clone()),
        raw(order.clone()),
    ];
    ring_prefix(host, &header)?;
    let core = closed(host, || {
        core_assembly(host, &parent_value, &parent, &domain, n)
    })?;
    if !matches!(core, Value::Bool(true)) {
        let dtype = closed(host, || {
            if !record_protocol::probe(host, None, &family::GENERATOR_ELEMENT_PROTOCOL)?
                || !record_protocol::globals(py, "sympy.polys.rings", &["PolyElement", "super"])
            {
                return Ok(Value::None);
            }
            let fields = [("ring", parent_value.clone())];
            let batch = DictBatch {
                protocol: &family::GENERATOR_ELEMENT_PROTOCOL,
                fields: &fields,
                keys: &[None],
                item: &Value::None,
                suffixes: &[],
                method: Some("new"),
            };
            Ok(record_protocol::batch(host, &batch)?.unwrap_or(Value::None))
        })?;
        let dtype = if matches!(dtype, Value::None) {
            let element = host
                .binding("sympy.polys.rings", "PolyElement", Value::None)
                .map_err(|e| adapter::error(py, e))?;
            element
                .call1((&parent, PyTuple::empty(py)))?
                .getattr(pyo3::intern!(py, "new"))?
        } else {
            object(&dtype)?
        };
        parent.setattr(pyo3::intern!(py, "dtype"), dtype)?;
        let zero = PyTuple::new(py, std::iter::repeat_n(0i64, n))?;
        parent.setattr(pyo3::intern!(py, "zero_monom"), zero)?;

        let entry = closed(host, || {
            Ok(Value::Bool(
                record_protocol::probe(
                    host,
                    Some(&parent_value),
                    &family::GENERATOR_ENTRY_PROTOCOL,
                )? && record_protocol::globals(py, "sympy.polys.rings", &[]),
            ))
        })?;
        if matches!(entry, Value::Bool(true)) {
            let ground = parent.getattr(pyo3::intern!(py, "domain"))?;
            let one = raw(ground.getattr(pyo3::intern!(py, "one"))?);
            let assembled = closed(host, || {
                generators(host, &[parent_value.clone(), one.clone()])
            })?;
            if !matches!(assembled, Value::Bool(true)) {
                // Resume the already selected native _gens with its first one;
                // neither that getter nor any preceding source write is repeated.
                return Ok(Value::Tuple(vec![Value::Bool(false), parent_value, one]));
            }
        } else {
            let gens = parent.getattr(pyo3::intern!(py, "_gens"))?.call0()?;
            parent.setattr(pyo3::intern!(py, "gens"), gens)?;
            // LOAD_GLOBAL set precedes reading the possibly replaced gens field.
            let set = host
                .binding("sympy.polys.rings", "set", Value::Builtin("set"))
                .map_err(|e| adapter::error(py, e))?;
            let gens = parent.getattr(pyo3::intern!(py, "gens"))?;
            parent.setattr(pyo3::intern!(py, "_gens_set"), set.call1((gens,))?)?;
        }
        // zero_monom is read before the independent second domain.one getter.
        let zero = parent.getattr(pyo3::intern!(py, "zero_monom"))?;
        let one = domain.getattr(pyo3::intern!(py, "one"))?;
        let pair = PyTuple::new(py, [zero, one])?;
        let one = pyo3::types::PyList::new(py, [pair])?;
        parent.setattr(pyo3::intern!(py, "_one"), one)?;
    }

    let mut methods =
        slim_po3_monomials::constructor_fields(n).map_err(|e| adapter::error(py, e))?;
    for entry in methods.by_ref() {
        let (name, function) = entry.map_err(|e| adapter::error(py, e))?;
        // Do not hoist resolution/publication across a preceding setter: it
        // can clear source caches or run finalizers on function metadata.
        let function = object(&function)?;
        parent.setattr(host.name(name), function)?;
    }
    let lex = host
        .binding("sympy.polys.rings", "lex", order_object15::default_order(0))
        .map_err(|e| adapter::error(py, e))?;
    let leading = if order.is(&lex) {
        host.binding("sympy.polys.rings", "max", Value::Builtin("max"))
            .map_err(|e| adapter::error(py, e))?
    } else {
        object(&family::leading_function(raw(order)))?
    };
    parent.setattr(pyo3::intern!(py, "leading_expv"), leading)?;
    aliases(
        host,
        &[parent_value.clone(), Value::str("sympy.polys.rings")],
    )?;
    Ok(parent_value)
}

// A positive getset proof contains class metadata only. The scalar payload and
// absence of an adopted source parent are checked on every use.
struct IntegerOneProof {
    epoch: u64,
    class: Py<pyo3::types::PyWeakrefReference>,
}
fn canonical_integer_one(object: &Bound<'_, PyAny>) -> PyResult<bool> {
    use pyo3::{ffi, types::PyWeakrefReference};
    use std::sync::{Mutex, OnceLock};
    if !crate::polys::domains::definition_only_integer(object) {
        return Ok(false);
    }
    static PROOF: OnceLock<Mutex<Option<IntegerOneProof>>> = OnceLock::new();
    let cache = PROOF.get_or_init(Default::default);
    let py = object.py();
    let class = object.get_type();
    let epoch = adapter::type_watch::epoch();
    let prior = cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|proof| proof.epoch == epoch)
        .map(|proof| proof.class.clone_ref(py));
    if let Some(prior) = prior
        && prior
            .bind(py)
            .upgrade()
            .is_some_and(|expected| expected.is(&class))
    {
        return Ok(true);
    }
    let mro = adapter::record_profile::raw_mro(&class)?;
    for base in &mro {
        let Some(dictionary) = adapter::type_watch::dictionary(&base) else {
            return Ok(false);
        };
        let Ok(dictionary) = dictionary.cast::<pyo3::types::PyDict>() else {
            return Ok(false);
        };
        if !super::transient_string_keyed(dictionary) {
            return Ok(false);
        }
        let Ok(base) = base.cast::<pyo3::types::PyType>() else {
            return Ok(false);
        };
        if !adapter::type_watch::watch(base) {
            return Ok(false);
        }
    }
    let epoch = adapter::type_watch::epoch();
    let Some(getter) = adapter::record_profile::lookup(&mro, "one")? else {
        return Ok(false);
    };
    if crate::polys::domains::native_one_descriptor(py).is_none_or(|expected| !getter.is(expected))
    {
        return Ok(false);
    }
    let object_type = py.get_type::<PyAny>();
    let expected = object_type.getattr(pyo3::intern!(py, "__getattribute__"))?;
    if adapter::record_profile::lookup(&mro, "__getattribute__")?
        .is_none_or(|member| !member.is(&expected))
    {
        return Ok(false);
    }
    // Arm watched MRO versions with a proven inert ordinary lookup.
    unsafe {
        let value =
            ffi::PyObject_GenericGetAttr(object.as_ptr(), pyo3::intern!(py, "__class__").as_ptr());
        if value.is_null() {
            return Err(PyErr::fetch(py));
        }
        ffi::Py_DECREF(value);
    }
    if adapter::type_watch::epoch() != epoch {
        return Ok(false);
    }
    let weak = PyWeakrefReference::new(&class)?.unbind();
    let retired = cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(IntegerOneProof { epoch, class: weak });
    drop(retired);
    Ok(true)
}

/// Mechanical allocation under GENERATOR_ELEMENT_PROTOCOL. Only called in
/// the closed integer assembly after the genuine dict_new slot, ordinary ring
/// field and absence of caller allocation/initialization have been proved.
fn integer_record<'py>(
    class: &Bound<'py, pyo3::types::PyType>,
    parent: &Bound<'py, PyAny>,
) -> PyResult<(Bound<'py, PyAny>, Bound<'py, pyo3::types::PyDict>)> {
    let py = class.py();
    let empty = PyTuple::empty(py);
    // SAFETY: attached exact class, preflighted non-null genuine dict_new slot.
    let record = unsafe {
        let slot = pyo3::ffi::PyType_GetSlot(class.as_type_ptr(), pyo3::ffi::Py_tp_new);
        let new: unsafe extern "C" fn(
            *mut pyo3::ffi::PyTypeObject,
            *mut pyo3::ffi::PyObject,
            *mut pyo3::ffi::PyObject,
        ) -> *mut pyo3::ffi::PyObject = std::mem::transmute(slot);
        Bound::from_owned_ptr_or_err(
            py,
            new(class.as_type_ptr(), empty.as_ptr(), std::ptr::null_mut()),
        )?
    };
    let attributes = attribute_dictionary(&record)?;
    attributes.set_item(pyo3::intern!(py, "ring"), parent)?;
    Ok((record, attributes))
}

/// Preflight is passive and does not perform a source getter. Once all guards
/// pass, native getsets and fresh ordinary writes form one closed region.
fn core_assembly(
    host: &PyHost<'_>,
    parent_value: &Value,
    parent: &Bound<'_, PyAny>,
    original_domain: &Bound<'_, PyAny>,
    original_n: usize,
) -> PyResult<Value> {
    let py = host.python();
    // A pending callback AttributeError could enter a caller's __getattr__
    // through the native getset's error handoff. Keep that case (and cold
    // Python-based MethodType discovery) on the ordinary open source path.
    if bela_core::bela_mp::mpf::error_maybe_pending() || !adapter::method::binding_is_inert(py) {
        return Ok(Value::Bool(false));
    }
    if !record_protocol::probe(host, Some(parent_value), &family::CORE_ASSEMBLY_PROTOCOL)?
        || !record_protocol::probe(host, None, &family::GENERATOR_ELEMENT_PROTOCOL)?
        || !record_protocol::globals(
            py,
            "sympy.polys.rings",
            &[
                "PolyElement",
                "super",
                "tuple",
                "range",
                "hash",
                "frozenset",
                "set",
            ],
        )
        || !record_protocol::globals(py, "builtins", &["super"])
    {
        return Ok(Value::Bool(false));
    }
    let ground = parent.getattr(pyo3::intern!(py, "domain"))?;
    if !canonical_integer_one(&ground)?
        || (!ground.is(original_domain) && !canonical_integer_one(original_domain)?)
    {
        return Ok(Value::Bool(false));
    }
    let count = parent.getattr(pyo3::intern!(py, "ngens"))?;
    if !count.is_exact_instance_of::<PyInt>() {
        return Ok(Value::Bool(false));
    }
    let Ok(n) = count.extract::<usize>() else {
        return Ok(Value::Bool(false));
    };
    let hash = raw(parent.getattr(pyo3::intern!(py, "_hash"))?);
    let Some(parent_hash) = host
        .immutable_scalar_hash(&hash, true)
        .map_err(|e| adapter::error(py, e))?
    else {
        return Ok(Value::Bool(false));
    };
    // The proven integer-domain getset returns the immutable coefficient one.
    // Compute the closed native plan before starting source writes, so a
    // declined plan has no continuation or getter-replay problem.
    let Some((keys, hashes)) = owner::integer_generator_plan(n, parent_hash) else {
        return Ok(Value::Bool(false));
    };
    // All records use the same already-proved exact class, and no callback
    // can replace its slots or registration inside this closed region.
    let Some(element_class) =
        adapter::classes::get(py, family::GENERATOR_ELEMENT_PROTOCOL.class.key)?
    else {
        return Ok(Value::Bool(false));
    };
    let element_class = element_class.cast::<pyo3::types::PyType>()?;
    integer_core(
        host,
        parent,
        &attribute_dictionary(parent)?,
        original_domain,
        &ground,
        original_n,
        &keys,
        &hashes,
        element_class,
    )?;
    Ok(Value::Bool(true))
}

#[path = "polys_integer_prefix.rs"]
mod integer_prefix;

fn integer_core<'py>(
    host: &PyHost<'py>,
    parent: &Bound<'py, PyAny>,
    storage: &Bound<'py, pyo3::types::PyDict>,
    original_domain: &Bound<'py, PyAny>,
    ground: &Bound<'py, PyAny>,
    original_n: usize,
    keys: &[Option<Vec<i64>>],
    hashes: &[i64],
    element_class: &Bound<'py, pyo3::types::PyType>,
) -> PyResult<()> {
    let py = host.python();
    let (prototype, _) = integer_record(element_class, parent)?;
    let dtype = prototype.getattr(pyo3::intern!(py, "new"))?;
    storage.set_item(pyo3::intern!(py, "dtype"), dtype)?;
    let zero = PyTuple::new(py, std::iter::repeat_n(0i64, original_n))?;
    storage.set_item(pyo3::intern!(py, "zero_monom"), &zero)?;
    // Invoke both actual native getters, including their error handoffs.
    // Preflight proves their descriptors, ordinary transport, unadopted ZZ
    // payloads and no pending error; no callback can change these in here.
    let one = ground
        .cast::<crate::polys::domains::Domain>()?
        .get()
        .one(py)?
        .into_bound(py);
    let mut records = Vec::with_capacity(keys.len());
    for (key, hash) in keys.iter().zip(hashes) {
        let (record, attributes) = integer_record(element_class, parent)?;
        let key = PyTuple::new(
            py,
            key.as_ref().expect("integer generator key").iter().copied(),
        )?;
        record.cast::<pyo3::types::PyDict>()?.set_item(key, &one)?;
        attributes.set_item(pyo3::intern!(py, "_hash"), *hash)?;
        records.push(record);
    }
    let gens = PyTuple::new(py, records)?;
    storage.set_item(pyo3::intern!(py, "gens"), &gens)?;
    storage.set_item(
        pyo3::intern!(py, "_gens_set"),
        known_hash_set(py, gens.cast::<PyTuple>()?, &hashes)?,
    )?;
    let one = original_domain
        .cast::<crate::polys::domains::Domain>()?
        .get()
        .one(py)?
        .into_bound(py);
    let pair = PyTuple::new(py, [zero.into_any(), one])?;
    let one = pyo3::types::PyList::new(py, [pair])?;
    storage.set_item(pyo3::intern!(py, "_one"), one)?;
    Ok(())
}

// Only used after a protocol proves ordinary fields and genuine generic
// attribute transport; this is the physical attribute dictionary, not a
// replaceable __dict__ descriptor or a second source of instance state.
fn attribute_dictionary<'py>(
    object: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
    unsafe {
        Bound::from_owned_ptr_or_err(
            object.py(),
            pyo3::ffi::PyObject_GenericGetDict(object.as_ptr(), std::ptr::null_mut()),
        )?
    }
    .cast_into::<pyo3::types::PyDict>()
    .map_err(Into::into)
}

/// Borrow an ordinary immutable symbol tuple instead of cloning its complete
/// Value graph into the generic result codec. Allocation still precedes each
/// wrapper lookup/error handoff, preserving GC and cache-clear boundaries.
pub(super) fn symbol_tuple_literal(host: &PyHost<'_>, value: &Value) -> PyResult<Option<Value>> {
    let Value::Tuple(items) = value else {
        return Ok(None);
    };
    if !items.iter().all(|item| {
        matches!(item, Value::Expr(expr)
        if matches!(expr.node(), bela_core::Node::Symbol(symbol) if symbol.subclass().is_none())
            && !expr.has_opaque())
    }) {
        return Ok(None);
    }
    let py = host.python();
    // SAFETY: fresh NULL-filled tuple; set each slot exactly once, transferring
    // its owned reference. Dropping a partial tuple skips remaining NULLs.
    let tuple =
        unsafe { Bound::from_owned_ptr_or_err(py, pyo3::ffi::PyTuple_New(items.len() as isize))? };
    for (index, item) in items.iter().enumerate() {
        let Value::Expr(expr) = item else {
            unreachable!("checked symbol tuple")
        };
        crate::take_callback_error()?;
        let object = match crate::wrappers::cached(py, expr) {
            Some(object) => object,
            None => crate::Out(expr.clone()).into_pyobject(py)?,
        };
        unsafe {
            pyo3::ffi::PyTuple_SetItem(tuple.as_ptr(), index as isize, object.into_ptr());
        }
    }
    Ok(Some(raw(tuple)))
}
