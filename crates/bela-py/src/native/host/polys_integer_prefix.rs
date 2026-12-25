//! Optional callback-free integer constructor prefix; aliases remain sequential.
use super::*;
use pyo3::types::{PyString, PyType};
#[path = "polys_integer_prefix/proof.rs"]
mod proof;
pub(super) use proof::order_namespace;

// Immutable generated hash-slot metadata; never mutable class attributes.
struct HashSlots {
    expression: Option<usize>,
    domain: Option<usize>,
}
fn hash_slots() -> &'static HashSlots {
    use pyo3::impl_::pyclass::PyClassImpl;
    fn compiled<T: pyo3::PyClass>() -> Option<usize> {
        <T as PyClassImpl>::items_iter()
            .flat_map(|items| items.slots)
            .find(|slot| slot.slot == pyo3::ffi::Py_tp_hash)
            .map(|slot| slot.pfunc as usize)
    }
    static SLOTS: std::sync::OnceLock<HashSlots> = std::sync::OnceLock::new();
    SLOTS.get_or_init(|| HashSlots {
        expression: compiled::<crate::PyExpr>(),
        domain: compiled::<crate::polys::domains::Domain>(),
    })
}
fn declared_hash(object: &Bound<'_, PyAny>, expected: Option<usize>) -> bool {
    expected.is_some_and(|expected| unsafe {
        pyo3::ffi::PyType_GetSlot(object.get_type().as_type_ptr(), pyo3::ffi::Py_tp_hash) as usize
            == expected
    })
}

/// Borrowed physical operands already materialized by the typed owner service.
pub(super) struct Header<'a, 'py> {
    pub class: &'a Bound<'py, PyAny>,
    pub symbols: &'a Bound<'py, PyAny>,
    pub count: &'a Bound<'py, PyAny>,
    pub domain: &'a Bound<'py, PyAny>,
    pub order: &'a Bound<'py, PyAny>,
}

pub(super) fn run(
    host: &PyHost<'_>,
    parent_value: &Value,
    parent: &Bound<'_, PyAny>,
    header: Header<'_, '_>,
    n: usize,
    alias_class: &mut Option<Py<PyAny>>,
) -> PyResult<Value> {
    let py = host.python();
    let decline = || Ok(Value::Bool(false));
    let Header {
        class,
        symbols,
        count,
        domain,
        order,
    } = header;
    if std::mem::size_of::<isize>() != 8
        || n == 0
        || bela_core::bela_mp::mpf::error_maybe_pending()
        || !adapter::method::binding_is_inert(py)
        || !adapter::method::default_slots(py)
    {
        return decline();
    }
    let namespaces = proof::matches(py, parent, domain, order);
    let warm = namespaces.is_some();
    if !warm
        && (!record_protocol::probe(host, Some(parent_value), &owner::INTEGER_PREFIX_PROTOCOL)?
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
            || !record_protocol::globals(py, "builtins", &["super"]))
    {
        return decline();
    }
    let storage = attribute_dictionary(parent)?;
    if !storage.is_empty() {
        return decline();
    }
    if !class.get_type().is(py.get_type::<PyType>()) {
        return decline();
    }
    let name = class.getattr(pyo3::intern!(py, "__name__"))?;
    if !name.is_exact_instance_of::<PyString>() {
        return decline();
    }
    let Ok(symbol_tuple) = symbols.cast_exact::<PyTuple>() else {
        return decline();
    };
    for symbol in symbol_tuple.iter() {
        if !declared_hash(&symbol, hash_slots().expression) {
            return decline();
        }
        let Ok(value) = symbol.cast::<crate::PyExpr>() else {
            return decline();
        };
        let Some(expr) = value.get().inner.get() else {
            return decline();
        };
        if !matches!(expr.node(), bela_core::Node::Symbol(_)) || expr.has_opaque() {
            return decline();
        }
    }
    if !declared_hash(domain, hash_slots().domain)
        || (!crate::polys::domains::definition_only_integer(domain)
            || (!warm && !canonical_integer_one(domain)?))
    {
        return decline();
    }
    if !warm
        && !record_protocol::probe(host, Some(&raw(order.clone())), &owner::LEX_ORDER_PROTOCOL)?
    {
        return decline();
    }
    // Arm immediately after the positive proof, before later declines.
    let order_class = order.getattr(pyo3::intern!(py, "__class__"))?;
    if !order_class.get_type().is(py.get_type::<PyType>())
        || (!warm && !record_protocol::globals(py, "sympy.polys.orderings", &["hash"]))
    {
        return decline();
    }
    // These namespaces were passively proved ready above. Only data is read;
    // missing names take the normal source lookup, including module hooks.
    let module = match &namespaces {
        Some(proof) => proof.rings.clone(),
        None => {
            let Some(module) = super::super::protocol_modules::module(py, "sympy_bela.polys.rings")
            else {
                return decline();
            };
            module
        }
    };
    let dict = module.dict();
    if !warm && !super::super::protocol_modules::string_keys(&dict) {
        return decline();
    }
    let Some(lex) = dict.get_item(pyo3::intern!(py, "lex"))? else {
        return decline();
    };
    if !order.is(&lex) {
        return decline();
    }
    let leading = match dict.get_item(pyo3::intern!(py, "max"))? {
        Some(value) => value,
        None => {
            let module = match &namespaces {
                Some(proof) => proof.builtins.clone(),
                None => {
                    let Some(module) = super::super::protocol_modules::module(py, "builtins")
                    else {
                        return decline();
                    };
                    module
                }
            };
            if !warm && !super::super::protocol_modules::string_keys(&module.dict()) {
                return decline();
            }
            let Some(value) = module.dict().get_item(pyo3::intern!(py, "max"))? else {
                return decline();
            };
            value
        }
    };
    if !warm {
        proof::remember(py, parent, domain, order)?;
    }
    let tuple = PyTuple::new(py, [&name, symbols, count, domain, order])?;
    let hash = owner::header_hash([
        name.hash()? as i64,
        symbols.hash()? as i64,
        count.hash()? as i64,
        owner::integer_domain_hash(),
        order_class.hash()? as i64,
    ]);
    let Some((keys, hashes)) = owner::integer_generator_plan(n, hash) else {
        return decline();
    };
    let element = match &namespaces {
        Some(proof) => proof.element.clone(),
        None => {
            let Some(element) =
                adapter::classes::get(py, family::GENERATOR_ELEMENT_PROTOCOL.class.key)?
            else {
                return decline();
            };
            element.cast_into::<PyType>()?
        }
    };
    // Only existing projections: no publication, eviction, finalizer or code
    // execution. Clocks match the later seven source-ordered cache hits.
    let fields = bela_native_polys::ops::slim_po3_monomials::warm_constructor_fields(n, |value| {
        bela_native::object::callable::retained_projection(value)
            .and_then(|value| adapter::convert::foreign(py, &value))
    })
    .map_err(|e| adapter::error(py, e))?;
    let Some(fields) = fields else {
        return decline();
    };
    storage.set_item(pyo3::intern!(py, "_hash_tuple"), tuple)?;
    storage.set_item(pyo3::intern!(py, "_hash"), hash)?;
    storage.set_item(pyo3::intern!(py, "symbols"), symbols)?;
    storage.set_item(pyo3::intern!(py, "ngens"), count)?;
    storage.set_item(pyo3::intern!(py, "domain"), &domain)?;
    storage.set_item(pyo3::intern!(py, "order"), order)?;
    integer_core(
        parent,
        &storage,
        (domain, domain),
        n,
        &keys,
        &hashes,
        &element,
    )?;
    for (name, function) in fields {
        storage.set_item(host.name(name), function)?;
    }
    storage.set_item(pyo3::intern!(py, "leading_expv"), leading)?;
    // The following symbols/gens reads are proven ordinary fields. Select the
    // live alias class in this callback-free region, carrying only this call's
    // physical reference (not a cached binding). Missing names keep the open
    // lookup and its module hook. Actual alias getters/setters run after GC
    // has been restored, just as before.
    *alias_class = dict
        .get_item(pyo3::intern!(py, "Symbol"))?
        .map(Bound::unbind);
    Ok(Value::Bool(true))
}
