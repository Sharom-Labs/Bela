//! Bound methods of native instances as values (recipe gate "bound methods
//! as values"): `obj.m` without a call, as SymPy passes `self.replace_in_Add`
//! as a callback. Natively the value calls its table method on its
//! receiver; a runtime gets the real bound method of the exported receiver.
use crate::shared::Shared;
use crate::{Ctx, Op, Result, Value};

/// `receiver.op` bound (`receiver` is the class identity for a classmethod).
pub struct BoundMethod {
    pub receiver: Value,
    pub op: &'static Op,
}

static PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "object",
    repr: Some(|object, c| {
        let (receiver, op) = of(&Value::Shared(object.clone())).expect("bound method");
        Ok(format!(
            "<bound method {} of {}>",
            op.name,
            super::repr::of(c, &receiver)?
        ))
    }),
    ..crate::protocols::Protocols::EMPTY
};

pub fn bound(receiver: Value, op: &'static Op) -> Value {
    Value::Shared(
        Shared::with_protocols("method", &PROTOCOLS, BoundMethod { receiver, op }).object(),
    )
}

/// An inherited builtin method read from a native class, without binding
/// the class as an argument (`object.__new__` is static).
struct BaseMethod {
    base: super::base::Base,
    name: &'static str,
}

pub fn base_method(base: super::base::Base, name: &'static str) -> Value {
    Value::Shared(Shared::new("builtin_function_or_method", BaseMethod { base, name }).object())
}

/// The receiver and method of a bound-method value.
pub fn of(value: &Value) -> Option<(Value, &'static Op)> {
    let Value::Shared(object) = value else {
        return None;
    };
    let state = object.typed::<BoundMethod>()?;
    let guard = state.lock().ok()?;
    Some((guard.receiver.clone(), guard.op))
}

/// `f(*args, **kwargs)` for a bound-method value (None for anything else).
pub fn call(
    c: &Ctx<'_>,
    f: &Value,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Option<Result<Value>> {
    if let Value::Builtin(name @ ("max" | "min")) = f {
        return Some(super::extrema::call(c, name, args, kwargs));
    }
    if let Some(result) = super::property::call(c, f, args, kwargs) {
        return Some(result);
    }
    if let Value::Shared(object) = f
        && let Some(method) = object.typed::<BaseMethod>()
    {
        let (base, name) = match method.lock() {
            Ok(method) => (method.base, method.name),
            Err(_) => return Some(Err(super::poisoned("builtin method"))),
        };
        return Some(super::base::call_on_class(
            c,
            base,
            name,
            args.to_vec(),
            kwargs.to_vec(),
        ));
    }
    if let Some(names) = super::attrgetter::attrgetter_of(f) {
        return Some(super::attrgetter::call(c, &names, args, kwargs));
    }

    if let Some(function) = function_of(f) {
        return Some(call_function(c, f, &function, args, kwargs));
    }
    // Unbound class methods and static methods are table-function values.
    // They must remain callable without a Python interpreter.
    if let Value::Builtin(name) = f
        && let Some(op) = crate::method_dispatch::operation(name)
    {
        return Some(
            crate::bind(
                op,
                args.to_vec(),
                kwargs.iter().map(|(k, v)| (k.as_str(), v.clone())),
            )
            .and_then(|bound| op.run(c, &bound)),
        );
    }
    if let Some(result) = instance_call(c, f, args, kwargs) {
        return Some(result);
    }
    let (receiver, op) = of(f)?;
    // A staticmethod binds nothing.
    let positional = if op.staticmethod {
        args.to_vec()
    } else {
        std::iter::once(receiver)
            .chain(args.iter().cloned())
            .collect()
    };
    Some(
        crate::bind(
            op,
            positional,
            kwargs.iter().map(|(k, v)| (k.as_str(), v.clone())),
        )
        .and_then(|bound| op.run(c, &bound)),
    )
}

/// A source local function: a shared kernel plus its lexical environment.
/// Captures and defaults are ordinary object-model values, not a class profile.
#[derive(Clone)]
pub struct Function {
    pub op: &'static Op,
    pub captures: Value,
    pub capture_names: &'static [&'static str],
    pub defaults: Vec<Value>,
    pub name: &'static str,
    pub qualname: &'static str,
    pub module: &'static str,
}

static FUNCTION_PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "object",
    repr: Some(|object, _| {
        let f = function_of(&Value::Shared(object.clone())).expect("native local function");
        Ok(format!(
            "<function {} at 0x{:x}>",
            f.qualname,
            object.identity()
        ))
    }),
    ..crate::protocols::Protocols::EMPTY
};

/// Load a live lexical cell at its source evaluation point, not at call binding.
pub fn closure_value(c: &Ctx<'_>, cells: &Value, index: i64, name: &'static str) -> Result<Value> {
    let cell = super::slot::get_item(c, cells, &Value::int(index))?;
    // Native callers retain immutable values directly. Runtime adapters pass an
    // opaque environment of real, mutable cells instead of normalizing it.
    if matches!(cells, Value::Tuple(_)) {
        return Ok(cell);
    }
    c.host.closure_cell_value(&cell)?.ok_or_else(|| {
        crate::error::with_attributes(
            bela_core::Error::Name(format!(
                "cannot access free variable '{name}' where it is not associated with a value in enclosing scope"
            ))
            .into(),
            vec![("name", Value::Str(name.into()))],
        )
    })
}

pub fn function(function: Function) -> Value {
    Value::Shared(Shared::with_protocols("function", &FUNCTION_PROTOCOLS, function).object())
}

/// A callable explicitly owned by a source-level cache. Unlike an ordinary
/// lexical function, its runtime identity and mutable metadata survive until
/// the cache releases it. This is owner state, not a projection-registry root.
struct CachedFunction {
    function: Function,
    projection: Option<Value>,
}

pub fn cached_function(function: Function) -> Value {
    Value::Shared(
        Shared::with_protocols(
            "function",
            &FUNCTION_PROTOCOLS,
            CachedFunction {
                function,
                projection: None,
            },
        )
        .object(),
    )
}

pub fn owns_projection(value: &Value) -> bool {
    matches!(value, Value::Shared(object) if object.typed::<CachedFunction>().is_some())
}

pub fn retained_projection(value: &Value) -> Option<Value> {
    let Value::Shared(object) = value else {
        return None;
    };
    let state = object.typed::<CachedFunction>()?;
    state.lock().ok()?.projection.clone()
}

/// Called only after successful publication. Never release a runtime value
/// while holding a native lock: its destruction may reenter the engine.
pub fn retain_projection(value: &Value, projection: Value) {
    let Value::Shared(object) = value else { return };
    let Some(state) = object.typed::<CachedFunction>() else {
        return;
    };
    let retired = state
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .projection
        .replace(projection);
    drop(retired);
}

/// Runtime projection classification without locking or cloning captures.
pub fn is_function(value: &Value) -> bool {
    matches!(value,Value::Shared(object)
        if object.typed::<Function>().is_some() || object.typed::<CachedFunction>().is_some())
}

pub fn function_of(value: &Value) -> Option<Function> {
    let Value::Shared(object) = value else {
        return None;
    };
    if let Some(state) = object.typed::<Function>() {
        return Some(state.lock().ok()?.clone());
    }
    let state = object.typed::<CachedFunction>()?;
    Some(state.lock().ok()?.function.clone())
}

/// A recursive source function's own lexical cell. It is resolved only while
/// calling or publishing the function, avoiding an uncollectable native cycle.
pub const SELF_CAPTURE: Value = Value::Builtin("object::callable::self_capture");

fn call_function(
    c: &Ctx<'_>,
    callable: &Value,
    f: &Function,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Value> {
    let mut keywords = kwargs.to_vec();
    let public = &f.op.params[1..];
    let first_default = public.len() - f.defaults.len();
    for (index, value) in f.defaults.iter().enumerate() {
        let index = index + first_default;
        let name = public[index].name;
        if args.len() <= index && !keywords.iter().any(|(k, _)| k == name) {
            keywords.push((name.into(), value.clone()));
        }
    }
    // Bind the public signature first, so lexical captures are never visible
    // in argument counts or error messages. Cache metadata once per source
    // function, not per invocation or closure environment.
    type Signatures = std::collections::HashMap<(usize, &'static str), &'static Op>;
    static SIGNATURES: std::sync::OnceLock<std::sync::Mutex<Signatures>> =
        std::sync::OnceLock::new();
    let signature = {
        let mut signatures = SIGNATURES
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *signatures
            .entry((f.op as *const Op as usize, f.qualname))
            .or_insert_with(|| {
                Box::leak(Box::new(Op::function(
                    f.qualname,
                    f.op.sympy,
                    &f.op.params[1..],
                    f.op.result,
                    f.op.kernel,
                )))
            })
    };
    crate::bind(
        signature,
        args.to_vec(),
        keywords.iter().map(|(k, v)| (k.as_str(), v.clone())),
    )?;
    let captures = match &f.captures {
        Value::Tuple(values) => Value::Tuple(
            values
                .iter()
                .map(|value| {
                    if matches!(value, Value::Builtin("object::callable::self_capture")) {
                        callable.clone()
                    } else {
                        value.clone()
                    }
                })
                .collect(),
        ),
        value => value.clone(),
    };
    let positional = std::iter::once(captures)
        .chain(args.iter().cloned())
        .collect();
    let bound = crate::bind(f.op, positional, keywords)?;
    f.op.run(c, &bound)
}

/// `obj(*args, **kwargs)` for a Native instance whose class defines
/// `__call__` (type-slot lookup: an instance attribute is not consulted);
/// the method's own result, unconverted (contract A6.5).
fn instance_call(
    c: &Ctx<'_>,
    f: &Value,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Option<Result<Value>> {
    let state = super::instance::of(f)?;
    let spec = match super::instance::split(&state) {
        Ok(super::instance::Split::Native(_, spec, _)) => spec,
        Ok(super::instance::Split::Hosted(view)) => {
            return Some(view.invoke(args.to_vec(), kwargs.to_vec()));
        }
        Err(e) => return Some(Err(e)),
    };
    let op = super::class::find_method(spec, "__call__")?;
    let positional = std::iter::once(f.clone())
        .chain(args.iter().cloned())
        .collect();
    Some(
        crate::bind(
            op,
            positional,
            kwargs.iter().map(|(k, v)| (k.as_str(), v.clone())),
        )
        .and_then(|bound| op.run(c, &bound)),
    )
}

#[cfg(test)]
#[path = "callable/metadata_tests.rs"]
mod metadata_tests;

#[cfg(test)]
#[path = "callable/closure_cell_tests.rs"]
mod closure_cell_tests;
