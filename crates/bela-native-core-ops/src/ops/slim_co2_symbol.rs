//! Symbol selection and collision handling; Python class views stay adapters.
use super::slim_co2_assumptions::items;
use super::slim_co2_assumptions::nil;
use crate::object::{attr, base, dict};
use crate::op::{Lit, Ty, opt, pos, varkw};
use crate::{Args, Ctx, NativeError, Op, Result, Value};
use bela_core::{Error, assume::Fact, symbol_names};

crate::register_ops! { SYMBOL, UNIQUE, SANITIZE, }
pub static SYMBOL: Op = Op::function(
    "_symbol",
    "sympy_bela._runtime.co2.core.symbol._symbol",
    &[
        pos("s", Ty::Any),
        opt("matching_symbol", Ty::Any, Lit::None),
        varkw("assumptions"),
    ],
    Ty::Any,
    |c, a| symbol(c, &a.value(0), &a.value(1), &a.varkw),
)
.borrow_objects();
pub static UNIQUE: Op = Op::function(
    "uniquely_named_symbol",
    "sympy_bela._runtime.co2.core.symbol.uniquely_named_symbol",
    &[
        pos("xname", Ty::Any),
        opt("exprs", Ty::Any, Lit::Tuple(&[])),
        opt("compare", Ty::Any, Lit::Name("str")),
        opt("modify", Ty::Any, Lit::None),
        varkw("assumptions"),
    ],
    Ty::Any,
    unique,
)
.borrow_objects();
pub static SANITIZE: Op = Op::function(
    "Symbol._sanitize",
    "sympy_bela._runtime.co2.core.symbol.Symbol._sanitize",
    &[pos("assumptions", Ty::Any), opt("obj", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| sanitize(c, &a.value(0), &a.value(1)),
)
.staticmethod()
.borrow_objects();
fn symbol_class(c: &Ctx<'_>) -> Result<Value> {
    c.host
        .module_value("sympy.core.symbol", "Symbol", Value::Class("Symbol".into()))
}
fn sequence(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    for (module, name) in [
        ("builtins", "tuple"),
        ("builtins", "list"),
        ("sympy.core.containers", "Tuple"),
    ] {
        let class = c
            .host
            .module_value(module, name, Value::Class(name.into()))?;
        if c.host.instance_of(value, &class)? {
            return Ok(true);
        }
    }
    Ok(false)
}
fn make(c: &Ctx<'_>, name: &Value, kwargs: &[(String, Value)]) -> Result<Value> {
    if c.host.exports_containers() {
        return c
            .host
            .call_kw_preserving(&symbol_class(c)?, vec![name.clone()], kwargs.to_vec());
    }
    let text = c
        .string_value(name)
        .ok_or_else(|| Error::Type("name should be a string".into()))?;
    let (mut given, mut custom) = (vec![], vec![]);
    for (key, value) in kwargs {
        if let Some(fact) = Fact::from_name(key) {
            if fact == Fact::Commutative
                && (nil(c, &value)
                    || !(c.host.eq(value, &Value::Bool(true))?
                        || c.host.eq(value, &Value::Bool(false))?))
            {
                return Err(Error::InvalidArgument(
                    "Symbol commutativity must be True or False.".into(),
                )
                .into());
            }
            if !nil(c, &value) {
                given.push((fact, c.truthy(value)?));
            }
        } else if !nil(c, &value) {
            custom.push((key.clone(), c.truthy(value)?));
        }
    }
    match c.core.symbol_custom(Some(&text), &given, &custom, None) {
        Ok(expression) => Ok(Value::Expr(expression)),
        Err(error @ Error::InvalidArgument(_))
            if error.to_string().to_lowercase().contains("inconsistent") =>
        {
            Err(NativeError::raised(
                c,
                "sympy.core.facts",
                "InconsistentAssumptions",
                vec![Value::str(&error.to_string())],
            ))
        }
        Err(error) => Err(error.into()),
    }
}
fn symbol(
    c: &Ctx<'_>,
    name: &Value,
    matching: &Value,
    kwargs: &[(String, Value)],
) -> Result<Value> {
    if c.string_value(name).is_some() {
        if c.truthy(matching).unwrap_or(false)
            && c.host.eq(&attr::get(c, matching, "name")?, name)?
        {
            return Ok(matching.clone());
        }
        return make(c, name, kwargs);
    }
    if c.host.instance_of(name, &symbol_class(c)?)? {
        return Ok(name.clone());
    }
    Err(Error::InvalidArgument("symbol must be string for symbol name or Symbol".into()).into())
}
fn compare(c: &Ctx<'_>, function: &Value, value: &Value) -> Result<Value> {
    if matches!(function, Value::Builtin("str")) {
        return Ok(Value::str(&c.host.to_str(value)?));
    }
    c.host
        .call_kw_preserving(function, vec![value.clone()], vec![])
}
fn unique(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = a.value(0);
    let (name, default) = if sequence(c, &name)? {
        let mut values = items(c, &name)?;
        if values.len() != 2 {
            return Err(Error::InvalidArgument(if values.len() < 2 {
                format!(
                    "not enough values to unpack (expected 2, got {})",
                    values.len()
                )
            } else {
                "too many values to unpack (expected 2)".into()
            })
            .into());
        }
        let default = values.pop().unwrap();
        (values.pop().unwrap(), default)
    } else {
        (name, Value::None)
    };
    let cmp = a.value(2);
    let x = compare(c, &cmp, &name)?;
    let expressions = a.value(1);
    if !c.truthy(&expressions)? {
        return symbol(c, &x, &default, &a.varkw);
    }
    let expressions = if sequence(c, &expressions)? {
        let iterator = crate::object::iter::of(c, &expressions)?;
        let mut result = Vec::new();
        while let Some(value) = c.host.next_object(&iterator)? {
            result.push(c.sympify_expr(&value)?);
        }
        result
    } else {
        vec![c.sympify_expr(&expressions)?]
    };
    let names = symbol_names::symbol_names(&expressions)
        .into_iter()
        .map(|name| compare(c, &cmp, &Value::str(&name)))
        .collect::<Result<Vec<_>>>()?;
    let x = unique_name(
        x,
        &names,
        |x, name| c.host.eq(x, name),
        |x| {
            if nil(c, &a.value(3)) {
                let text = c
                    .string_value(&x)
                    .ok_or_else(|| Error::Type("expected a string".into()))?;
                Ok(Value::str(&symbol_names::numbered_string_incr(&text)))
            } else {
                c.host.call_kw_preserving(&a.value(3), vec![x], vec![])
            }
        },
    )?;
    symbol(c, &x, &default, &a.varkw)
}
pub fn sanitize(c: &Ctx<'_>, mapping: &Value, obj: &Value) -> Result<Value> {
    let native_mapping;
    let mapping = if !c.host.exports_containers() {
        native_mapping = crate::object::copy::adopt_snapshot(c, mapping.clone())?;
        &native_mapping
    } else {
        mapping
    };
    let state = dict::of(mapping);
    // Container codecs may materialize a fresh list on each crossing. A
    // runtime-owned object sentinel retains identity through dict.get().
    let missing = if c.host.exports_containers() {
        c.host.call_object(&Value::Builtin("object"), vec![])?
    } else {
        Value::Shared(crate::object::list::new(vec![]).object())
    };
    let get = |key: &Value| -> Result<Option<Value>> {
        let result = if let Some(state) = &state {
            dict::get(c, state, key, missing.clone())?
        } else {
            base::call_on_class(
                c,
                base::Base::Named("builtins", "dict"),
                "get",
                vec![mapping.clone(), key.clone(), missing.clone()],
                vec![],
            )?
        };
        Ok((!c.host.same_object(&result, &missing)).then_some(result))
    };
    let commutative = match get(&Value::str("commutative"))? {
        Some(v) if nil(c, &v) => None,
        Some(v) if c.host.eq(&v, &Value::Bool(true))? || c.host.eq(&v, &Value::Bool(false))? => {
            Some(c.truthy(&v)?)
        }
        Some(_) => None,
        None => Some(true),
    };
    if commutative.is_none() {
        let whose = if nil(c, &obj) {
            String::new()
        } else {
            format!("{} ", c.host.to_str(&attr::get(c, obj, "__name__")?)?)
        };
        return Err(
            Error::InvalidArgument(format!("{whose}commutativity must be True or False.")).into(),
        );
    }
    let keys = base::call_on_class(
        c,
        base::Base::Named("builtins", "dict"),
        "keys",
        vec![mapping.clone()],
        vec![],
    )?;
    // dict.keys() was snapshotted by the old binding before mutation.
    for key in items(c, &keys)? {
        let value = get(&key)?.expect("a key");
        if let Some(state) = &state {
            if nil(c, &value) {
                dict::del_item(c, state, &key)?;
            } else {
                dict::set_item(c, state, key, Value::Bool(c.truthy(&value)?))?;
            }
        } else if nil(c, &value) {
            base::call_on_class(
                c,
                base::Base::Named("builtins", "dict"),
                "__delitem__",
                vec![mapping.clone(), key],
                vec![],
            )?;
        } else {
            base::call_on_class(
                c,
                base::Base::Named("builtins", "dict"),
                "__setitem__",
                vec![mapping.clone(), key, Value::Bool(c.truthy(&value)?)],
                vec![],
            )?;
        }
    }
    Ok(Value::None)
}

/// Collision policy, monomorphized over the caller's existing object codec.
pub fn unique_name<T, E>(
    mut x: T,
    names: &[T],
    mut equal: impl FnMut(&T, &T) -> std::result::Result<bool, E>,
    mut modify: impl FnMut(T) -> std::result::Result<T, E>,
) -> std::result::Result<T, E> {
    loop {
        let mut clash = false;
        for n in names {
            if equal(&x, n)? {
                clash = true;
                break;
            }
        }
        if !clash {
            break;
        }
        x = modify(x)?;
    }
    Ok(x)
}
