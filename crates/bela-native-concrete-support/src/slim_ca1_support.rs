//! Runtime protocols and expression/container codecs for CA1.
use crate::object::{attr, iter};
use crate::{Ctx, Result, Value};
use num_traits::ToPrimitive;
use bela_core::Error;

pub fn items(c: &Ctx<'_>, o: &Value) -> Result<Vec<Value>> {
    iter::items(c, o)
}
pub fn call(c: &Ctx<'_>, f: &Value, args: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers() {
        if let Value::Builtin(name) = f {
            if let Some(function) = crate::function_classes::known(name) {
                return crate::object::base::construct(c, &Value::Function(function), args, vec![]);
            }
            if crate::find(name).is_some() {
                return invoke(c, name, args);
            }
        }
        if matches!(f, Value::Class(name) if name.as_ref() == "ExprCondPair") {
            let args = std::iter::once(f.clone()).chain(args).collect();
            return invoke(c, "slim_ca1_expr_cond_pair_new", args);
        }
        if let Value::Class(name) = f
            && matches!(name.as_ref(), "Sum" | "Product")
        {
            let (function, limits) = args
                .split_first()
                .ok_or_else(|| Error::Type("missing function".into()))?;
            let kind = if name.as_ref() == "Sum" {
                bela_core::Compound::Sum
            } else {
                bela_core::Compound::Product
            };
            return crate::limits_new(c, kind, function.clone(), limits);
        }
        if let Some(function) = c.host.function_reference(f)? {
            return crate::object::base::construct(c, &Value::Function(function), args, vec![]);
        }
        return crate::object::base::construct(c, f, args, vec![]);
    }
    c.host.call_object(f, args)
}
pub fn method(c: &Ctx<'_>, o: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    attr::call(c, o, name, args)
}

pub fn list(c: &Ctx<'_>, xs: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers() {
        return Ok(Value::Shared(crate::object::list::new(xs).object()));
    }
    c.host.list_value(&Value::List(xs))
}
pub fn tuple(c: &Ctx<'_>, xs: Vec<Value>) -> Result<Value> {
    c.host.tuple_value(&Value::Tuple(xs))
}

/// The old `require` codec: no string parsing or arbitrary `_sympy_` calls.

pub fn unsigned(c: &Ctx<'_>, v: &Value, name: &str) -> Result<usize> {
    let i = c.index_big(v, name)?;
    let message = if i.sign() == num_bigint::Sign::Minus {
        "can't convert negative int to unsigned"
    } else {
        "int too big to convert"
    };
    i.to_usize()
        .ok_or_else(|| Error::Overflow(message.into()).into())
}

pub fn invoke(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    invoke_kw(c, name, args, Vec::new())
}
pub fn invoke_kw(
    c: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let op = crate::find(name)
        .ok_or_else(|| Error::Runtime(format!("missing shared operation {name}")))?;
    let a = crate::bind(op, args, kwargs)?;
    (op.kernel)(c, &a)
}

// prep-N13: shared mechanical codecs, without an area operation dependency.
pub use bela_native_integrals_support::codecs::{
    exprs, get, instance, item, module, require, values,
};
