//! Retained method lookup with the same operation binding in every adapter.
//! Native defaults run table kernels; foreign callables are actual replacements.
use crate::{Ctx, Op, Result, Value};
use bela_core::Error;

pub fn operation(name: &str) -> Option<&'static Op> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<&'static str, &'static Op>> =
        std::sync::OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut result = std::collections::HashMap::new();
            for op in crate::OPS {
                result.entry(op.name).or_insert(*op);
                result.entry(op.sympy).or_insert(*op);
            }
            result
        })
        .get(name)
        .copied()
}

thread_local! { static DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
struct Invocation;
impl Drop for Invocation {
    fn drop(&mut self) {
        DEPTH.with(|depth| depth.set(depth.get() - 1));
    }
}

pub fn invoke(
    c: &Ctx<'_>,
    operation: &'static Op,
    receiver: Value,
    args: Vec<Value>,
) -> Result<Value> {
    DEPTH.with(|depth| {
        if depth.get() >= 128 {
            return Err(Error::Recursion("maximum recursion depth exceeded".into()));
        }
        depth.set(depth.get() + 1);
        Ok(())
    })?;
    let _invocation = Invocation;
    let args = crate::bind(
        operation,
        std::iter::once(receiver).chain(args).collect(),
        std::iter::empty::<(&str, Value)>(),
    )?;
    operation.run(c, &args)
}

pub fn call(c: &Ctx<'_>, receiver: &Value, method: &str, args: Vec<Value>) -> Result<Value> {
    // Adopted general instances use their descriptor/MRO lookup, not the
    // legacy payload kind's flat operation-name convention.
    if crate::object::instance::of(receiver).is_some() {
        return crate::object::attr::call(c, receiver, method, args);
    }
    if let Value::Shared(object) = receiver {
        // The payload's own dispatch first (a record's stored members and
        // kind owners), then the native default `Kind.method`.
        if let Some(call) = object.protocols().and_then(|p| p.call_method)
            && let Some(result) = call(object, c, method, args.clone())?
        {
            return Ok(result);
        }
        // Stored fields shadow non-data method descriptors, just as an
        // instance dictionary does. Do not replace a caller's actual callee
        // with the default Kind.method merely because that row exists.
        if let Some(protocols) = object.protocols()
            // A payload with its own call protocol already resolved stored
            // members above (records deliberately use a different miss rule).
            && protocols.call_method.is_none()
            && let Some(get) = protocols.get_attr
            && let Some(function) = get(object, c, method)?
        {
            return crate::object::base::construct(c, &function, args, vec![]);
        }
        let name = format!("{}.{method}", object.kind());
        if let Some(operation) = operation(&name) {
            return invoke(c, operation, receiver.clone(), args);
        }
        if object.protocols().is_some_and(|p| p.call_method.is_some()) {
            // Its authoritative call protocol already reported no member.
            // Preserve the existing declared-kind missing-default contract.
            return Err(Error::Unsupported(format!("unported native default {name}")).into());
        }
        // Shared mathematical storage may expose an actual callable field
        // through its ordinary attribute protocol, not a Kind.method row.
        // Continue through the same retained-callable binding as other values.
    }
    let function = crate::object::attr::get(c, receiver, method)?;
    if let Some((actual_receiver, operation)) = crate::object::callable::of(&function) {
        return invoke(c, operation, actual_receiver, args);
    }
    if let Some(result) = crate::object::callable::call(c, &function, &args, &[]) {
        return result;
    }
    if let Some((name, actual_receiver)) = c.host.native_bound_operation(&function)? {
        let operation = operation(name)
            .ok_or_else(|| Error::Unsupported(format!("unknown native method {name}")))?;
        return invoke(c, operation, actual_receiver, args);
    }
    c.host.call_object(&function, args)
}

pub fn child(
    c: &Ctx<'_>,
    receiver: &Value,
    field: &str,
    method: &str,
    args: Vec<Value>,
) -> Result<Value> {
    let child = crate::object::attr::get(c, receiver, field)?;
    call(c, &child, method, args)
}
