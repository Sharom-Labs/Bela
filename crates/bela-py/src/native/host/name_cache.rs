//! Bounded immutable identifier metadata, never lookup results or caller data.
use pyo3::{prelude::*, types::PyString};
use std::cell::RefCell;

type Names = hashbrown::HashMap<Box<str>, Py<PyString>>;
thread_local! { static NAMES:RefCell<Names>=Default::default(); }

pub(in crate::native) fn attribute_name<'py>(py: Python<'py>, name: &str) -> Bound<'py, PyString> {
    // Compiled attribute identifiers need neither a TLS lookup nor hashing.
    // Intern only the immutable spelling, never a binding or caller value.
    macro_rules! compiled {
        ($($key:literal),* $(,)?) => {
            match name {
                $($key => Some(pyo3::intern!(py, $key).clone()),)*
                _ => None,
            }
        };
    }
    if let Some(value) = compiled!(
        "__class__",
        "__dict__",
        "__name__",
        "__new__",
        "__init__",
        "__getattribute__",
        "__getattr__",
        "__setattr__",
        "__slots__",
        "ring",
        "name",
        "PolyRing",
        "PolyElement",
        "Symbol",
        "domain",
        "symbols",
        "gens",
        "ngens",
        "order",
        "dtype",
        "one",
        "zero",
        "_hash",
        "_hash_tuple",
        "_gens_set",
        "_one",
        "monomial_mul",
        "monomial_pow",
        "monomial_mulpow",
        "monomial_ldiv",
        "monomial_div",
        "monomial_lcm",
        "monomial_gcd",
    ) {
        return value;
    }
    // Exact immutable strings cannot invoke a hook during clone_ref. Release
    // the borrow before allocation and before retiring any metadata entries.
    if let Some(value) =
        NAMES.with(|cache| cache.borrow().get(name).map(|value| value.clone_ref(py)))
    {
        return value.into_bound(py);
    }
    // Attribute setters otherwise re-intern the same cached non-interned
    // string on every write. Intern once, just as compiled LOAD_ATTR and
    // STORE_ATTR identifiers are interned; no binding/value is cached here.
    let value = PyString::intern(py, name);
    let retired = NAMES.with(|cache| {
        let mut names = cache.borrow_mut();
        let retired = if names.len() >= 512 {
            Some(std::mem::take(&mut *names))
        } else {
            None
        };
        names.insert(name.into(), value.clone().unbind());
        retired
    });
    drop(retired);
    value
}
