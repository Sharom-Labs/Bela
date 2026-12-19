#![allow(clippy::unnecessary_wraps)]
//! Shared-table operations of `sympy.physics.quantum.matrixcache` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::ClassSpec;
use crate::object::{attr, dict, instance, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use bela_core::Error;

/// `__init__(self, dtype='complex')`
pub static MATRIXCACHE_DUNDER_INIT: Op = Op::method(
    "MatrixCache.__init__",
    "sympy.physics.quantum.matrixcache.MatrixCache.__init__",
    "MatrixCache",
    &[
        pos("self", Ty::Any),
        opt("dtype", Ty::Any, Lit::Str("complex")),
    ],
    Ty::Any,
    matrixcache_dunder_init,
)
.borrow_objects();

pub fn matrixcache_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(
        c,
        &this,
        "_cache",
        Value::Shared(dict::new(dict::Flavor::Dict).object()),
    )?;
    attr::set(c, &this, "dtype", a.value(1))?;
    Ok(Value::None)
}

/// `_store_matrix(self, name, format, m)`
pub static MATRIXCACHE_STORE_MATRIX: Op = Op::method(
    "MatrixCache._store_matrix",
    "sympy.physics.quantum.matrixcache.MatrixCache._store_matrix",
    "MatrixCache",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("format", Ty::Any),
        pos("m", Ty::Any),
    ],
    Ty::Any,
    matrixcache_store_matrix,
)
.borrow_objects();

pub fn matrixcache_store_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cache = attr::get(c, &a.value(0), "_cache")?;
    slot::set_item(
        c,
        &cache,
        Value::Tuple(vec![a.value(1), a.value(2)]),
        a.value(3),
    )?;
    Ok(Value::None)
}

/// `_sympy_matrix(self, name, m)`
pub static MATRIXCACHE_SYMPY_MATRIX: Op = Op::method(
    "MatrixCache._sympy_matrix",
    "sympy.physics.quantum.matrixcache.MatrixCache._sympy_matrix",
    "MatrixCache",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("m", Ty::Any),
    ],
    Ty::Any,
    matrixcache_sympy_matrix,
)
.borrow_objects();

pub fn matrixcache_sympy_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    // LOAD_METHOD precedes evaluating the conversion argument in the source.
    let store = match instance::of(&this) {
        Some(state) if matches!(instance::split(&state)?, instance::Split::Native(_, _, _)) => None,
        _ => Some(attr::get(c, &this, "_store_matrix")?),
    };
    let function = c
        .host
        .module_operation("sympy.physics.quantum.matrixcache", "to_sympy")?;
    let matrix = convert(c, function, "to_sympy", a.value(2), None)?;
    let args = vec![a.value(1), Value::str("sympy"), matrix];
    if let Some(store) = store {
        c.host.call_kw(&store, args, vec![])?;
    } else {
        attr::call(c, &this, "_store_matrix", args)?;
    }
    Ok(Value::None)
}

/// `_numpy_matrix(self, name, m)`
pub static MATRIXCACHE_NUMPY_MATRIX: Op = Op::method(
    "MatrixCache._numpy_matrix",
    "sympy.physics.quantum.matrixcache.MatrixCache._numpy_matrix",
    "MatrixCache",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("m", Ty::Any),
    ],
    Ty::Any,
    matrixcache_numpy_matrix,
)
.borrow_objects();

pub fn matrixcache_numpy_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let function = c
        .host
        .module_operation("sympy.physics.quantum.matrixcache", "to_numpy")?;
    let dtype = attr::get(c, &this, "dtype")?;
    let matrix = convert(c, function, "to_numpy", a.value(2), Some(dtype))?;
    attr::call(
        c,
        &this,
        "_store_matrix",
        vec![a.value(1), Value::str("numpy"), matrix],
    )?;
    Ok(Value::None)
}

/// `_scipy_sparse_matrix(self, name, m)`
pub static MATRIXCACHE_SCIPY_SPARSE_MATRIX: Op = Op::method(
    "MatrixCache._scipy_sparse_matrix",
    "sympy.physics.quantum.matrixcache.MatrixCache._scipy_sparse_matrix",
    "MatrixCache",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("m", Ty::Any),
    ],
    Ty::Any,
    matrixcache_scipy_sparse_matrix,
)
.borrow_objects();

pub fn matrixcache_scipy_sparse_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let function = c
        .host
        .module_operation("sympy.physics.quantum.matrixcache", "to_scipy_sparse")?;
    let dtype = attr::get(c, &this, "dtype")?;
    let matrix = convert(c, function, "to_scipy_sparse", a.value(2), Some(dtype))?;
    attr::call(
        c,
        &this,
        "_store_matrix",
        vec![a.value(1), Value::str("scipy.sparse"), matrix],
    )?;
    Ok(Value::None)
}

/// `cache_matrix(self, name, m)`
pub static MATRIXCACHE_CACHE_MATRIX: Op = Op::method(
    "MatrixCache.cache_matrix",
    "sympy.physics.quantum.matrixcache.MatrixCache.cache_matrix",
    "MatrixCache",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("m", Ty::Any),
    ],
    Ty::Any,
    matrixcache_cache_matrix,
)
.borrow_objects();

pub fn matrixcache_cache_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    for method in ["_sympy_matrix", "_numpy_matrix", "_scipy_sparse_matrix"] {
        if let Err(error) = attr::call(c, &this, method, vec![a.value(1), a.value(2)]) {
            if !import_error(c, &error)? {
                return Err(error);
            }
        }
    }
    Ok(Value::None)
}

/// `get_matrix(self, name, format)`
pub static MATRIXCACHE_GET_MATRIX: Op = Op::method(
    "MatrixCache.get_matrix",
    "sympy.physics.quantum.matrixcache.MatrixCache.get_matrix",
    "MatrixCache",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("format", Ty::Any),
    ],
    Ty::Any,
    matrixcache_get_matrix,
)
.borrow_objects();

pub fn matrixcache_get_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cache = attr::get(c, &a.value(0), "_cache")?;
    let key = Value::Tuple(vec![a.value(1), a.value(2)]);
    let matrix = attr::call(c, &cache, "get", vec![key.clone()]).map_err(|error| {
        // Only the native builtin dictionary boundary adds CPython's outer-key
        // diagnostic. Runtime/custom mappings retain their original exceptions.
        if !c.host.exports_containers() && dict::of(&cache).is_some() {
            c.host.dictionary_key_error(&key, error)
        } else {
            error
        }
    })?;
    if !c.host.same_object(&matrix, &Value::None) {
        return Ok(matrix);
    }
    let format = Value::str("Matrix with name %s and format %s is not available.");
    let message = if c.host.exports_containers() {
        let result = c.host.call_method_preserving(
            &format,
            "__mod__",
            vec![Value::Tuple(vec![a.value(1), a.value(2)])],
            vec![],
        )?;
        c.host.str_arg(&result).expect("str formatting returns str")
    } else {
        format!(
            "Matrix with name {} and format {} is not available.",
            c.host.format_object(&a.value(1))?,
            c.host.format_object(&a.value(2))?
        )
    };
    Err(Error::NotImplemented(message).into())
}

crate::register_ops! {
    MATRIXCACHE_DUNDER_INIT,
    MATRIXCACHE_STORE_MATRIX,
    MATRIXCACHE_SYMPY_MATRIX,
    MATRIXCACHE_NUMPY_MATRIX,
    MATRIXCACHE_SCIPY_SPARSE_MATRIX,
    MATRIXCACHE_CACHE_MATRIX,
    MATRIXCACHE_GET_MATRIX,
}

/// Conversion/optional-backend bindings, not instance-state profiles. The
/// standalone C runtime has no NumPy/SciPy runtime to import; as in SymPy
/// without these optional dependencies those attempts raise bare ImportError.
/// Runtime bindings use the existing numerical-library interop at the source
/// call site, including genuine replacements and original-object returns.
pub fn convert(
    c: &Ctx<'_>,
    function: Value,
    name: &str,
    matrix: Value,
    dtype: Option<Value>,
) -> Result<Value> {
    if !matches!(function, Value::Builtin(_)) {
        return c.host.call_kw(
            &function,
            vec![matrix],
            dtype.into_iter().map(|v| ("dtype".into(), v)).collect(),
        );
    }
    if c.host.matrix(&matrix).is_ok()
        || c.host.instance_of(&matrix, &Value::Class("Expr".into()))?
    {
        if name == "to_sympy" {
            return Ok(matrix);
        }
        return Err(Error::Import(String::new()).into());
    }
    Err(Error::Type(format!(
        "Expected sympy/numpy/scipy.sparse matrix, got: {}",
        c.host.repr(&matrix)?
    ))
    .into())
}
pub fn import_error(c: &Ctx<'_>, error: &crate::NativeError) -> Result<bool> {
    if crate::exception_class(error) == Some("ImportError") {
        return Ok(true);
    }
    if c.host.exports_containers() {
        if let crate::NativeError::Core(core) = error {
            let object = c.host.error_value(crate::NativeError::Core(core.clone()))?;
            let class = c.host.module_value(
                "builtins",
                "ImportError",
                Value::Class("ImportError".into()),
            )?;
            return c.host.instance_of(&object, &class);
        }
    }
    Ok(false)
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.quantum.matrixcache.MatrixCache",
    name: "MatrixCache",
    module: "sympy.physics.quantum.matrixcache",
    properties: &[],
    methods: &[
        &MATRIXCACHE_DUNDER_INIT,
        &MATRIXCACHE_STORE_MATRIX,
        &MATRIXCACHE_SYMPY_MATRIX,
        &MATRIXCACHE_NUMPY_MATRIX,
        &MATRIXCACHE_SCIPY_SPARSE_MATRIX,
        &MATRIXCACHE_CACHE_MATRIX,
        &MATRIXCACHE_GET_MATRIX,
    ],
};
crate::register_classes! { CLASS, }
