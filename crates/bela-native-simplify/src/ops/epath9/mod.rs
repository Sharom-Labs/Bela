//! EPath's parser and traversal on the generic slot/object protocols.
use crate::object::base::Base;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, base, class, instance, iter, list, slot};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, NativeError, Op, Result, Value};
use num_traits::ToPrimitive;
use std::sync::Arc;
use bela_core::{Error, Integer};
#[path = "epath9_reconstruct.rs"]
pub mod reconstruct;
#[path = "epath9_unicode.rs"]
pub mod unicode;

crate::register_ops! { NEW, REPR, ORDERED, HASATTRS, HASTYPES, HAS, APPLY, SELECT, EPATH, }
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.simplify.epathtools.EPath",
    name: "EPath",
    module: "sympy.simplify.epathtools",
    properties: &[],
    methods: &[
        &NEW, &REPR, &ORDERED, &HASATTRS, &HASTYPES, &HAS, &APPLY, &SELECT,
    ],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::Slots {
        names: &["_path", "_epath"],
        dict: false,
    },
};
pub fn error(s: &str) -> NativeError {
    Error::InvalidArgument(s.into()).into()
}
pub fn none(c: &Ctx<'_>, v: &Value) -> bool {
    c.host.same_object(v, &Value::None)
}
pub fn next(c: &Ctx<'_>, it: &Value) -> Result<Option<Value>> {
    match it {
        Value::Iter(f) => {
            (f.lock()
                .map_err(|_| Error::Runtime("iterator lock poisoned".into()))?)()
        }
        _ => c.host.next_object(it),
    }
}
pub fn fresh(_c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    Ok(Value::Shared(list::new(values).object()))
}
pub fn slice(c: &Ctx<'_>, start: Value, stop: Value, step: Value) -> Result<Value> {
    if c.host.exports_containers() {
        c.host
            .call_function("builtins", "slice", vec![start, stop, step], vec![])
    } else {
        Ok(Value::Slice(Arc::new(crate::slice::Slice {
            start,
            stop,
            step,
            original: None,
        })))
    }
}
pub fn get(c: &Ctx<'_>, value: &Value, index: &Value) -> Result<Value> {
    if matches!(index, Value::Slice(_))
        && let Some(state) = list::of(value)
    {
        return crate::indexed::item(c, &Value::List(list::items(&state)?), index);
    }
    slot::get_item(c, value, index)
}
pub fn cut(c: &Ctx<'_>, value: &Value, start: Value, stop: Value) -> Result<Value> {
    get(c, value, &slice(c, start, stop, Value::None)?)
}
pub fn truth(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if !c.host.exports_containers()
        && (list::of(value).is_some()
            || crate::object::dict::of(value).is_some()
            || crate::object::set::of(value).is_some())
    {
        return Ok(slot::len(c, value)? != 0);
    }
    c.truthy(value)
}
pub fn text(v: &Value) -> Result<&str> {
    match v {
        Value::Str(s) => Ok(s),
        _ => Err(Error::Type("expected str".into()).into()),
    }
}
pub fn whitespace(ch: char) -> bool {
    ch.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&ch)
}
// These are exact native scalar string methods, not projections of runtime
// subclasses. A runtime always executes the original receiver's method.
pub fn string(c: &Ctx<'_>, value: &Value, method: &str, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::call(c, value, method, args);
    }
    if !matches!(value, Value::Str(_)) {
        return c.host.call_object(&attr::get(c, value, method)?, args);
    }
    let s = text(value)?;
    Ok(match method {
        "strip" => Value::str(s.trim_matches(whitespace)),
        "split" => {
            let sep = text(&args[0])?;
            let values: Vec<Value> = if args.len() == 1 {
                s.split(sep).map(Value::str).collect()
            } else {
                s.splitn(
                    c.host
                        .index_integer(&args[1])?
                        .to_big()
                        .to_usize()
                        .unwrap_or(usize::MAX)
                        .saturating_add(1),
                    sep,
                )
                .map(Value::str)
                .collect()
            };
            Value::List(values)
        }
        "startswith" => Value::Bool(s.starts_with(text(&args[0])?)),
        "endswith" => Value::Bool(s.ends_with(text(&args[0])?)),
        "index" => {
            let index = s
                .find(text(&args[0])?)
                .ok_or_else(|| error("substring not found"))?;
            Value::int(s[..index].chars().count() as i64)
        }
        "isalnum" => Value::Bool(
            !s.is_empty()
                && s.chars().all(|ch| {
                    let code = ch as u32;
                    let i = unicode::ALNUM.partition_point(|&(a, _)| a <= code);
                    i > 0
                        && code <= unicode::ALNUM[i - 1].1
                        && bela_core::display::is_printable_character(
                            ch,
                            bela_core::cpython::minor(),
                        )
                }),
        ),
        _ => unreachable!("parser string method"),
    })
}
pub fn integer(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        return c
            .host
            .call_function("builtins", "int", vec![value.clone()], vec![]);
    }
    let original = text(value)?;
    // int() rejects ASCII U+001C..U+001F even though str.strip accepts them.
    let s = original.trim_matches(char::is_whitespace);
    let mut ascii = String::new();
    let mut previous_digit = false;
    let mut valid = true;
    for (i, ch) in s.chars().enumerate() {
        if i == 0 && matches!(ch, '+' | '-') {
            ascii.push(ch);
            continue;
        }
        if ch == '_' {
            if !previous_digit {
                valid = false;
            }
            previous_digit = false;
            continue;
        }
        let code = ch as u32;
        let digit = unicode::DECIMAL_ZERO
            .iter()
            .find_map(|&zero| (code >= zero && code < zero + 10).then(|| code - zero));
        if let Some(digit) = digit {
            ascii.push(char::from(b'0' + digit as u8));
            previous_digit = true;
        } else {
            valid = false;
        }
    }
    if !valid || !previous_digit {
        return Err(error(&format!(
            "invalid literal for int() with base 10: {}",
            value.py_repr()?.chars().take(200).collect::<String>()
        )));
    }
    // Native callers use the reference interpreter's default decimal limit;
    // runtime callers above execute int() with their actual configured limit.
    let digits = ascii.bytes().filter(u8::is_ascii_digit).count();
    if digits > 4300 {
        return Err(error(&format!(
            "Exceeds the limit (4300 digits) for integer string conversion: value has {digits} digits; use sys.set_int_max_str_digits() to increase the limit"
        )));
    }
    Ok(Value::Int(
        ascii
            .parse::<Integer>()
            .map_err(|_| error("invalid integer"))?,
    ))
}
pub fn native_instance(value: &Value) -> bool {
    instance::of(value)
        .and_then(|s| instance::spec(&s).ok())
        .is_some_and(|spec| class::mro(spec).any(|s| std::ptr::eq(s, &CLASS)))
}
pub fn new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (cls, original) = (a.value(0), a.value(1));
    let is_path = if c.host.exports_containers() {
        let typ = c.host.module_value(CLASS.module, "EPath", Value::None)?;
        c.host.instance_of(&original, &typ)?
    } else {
        native_instance(&original)
    };
    if is_path {
        return Ok(original);
    }
    if !truth(c, &original)? {
        return Err(error("empty EPath"));
    }
    let first = slot::get_item(c, &original, &Value::int(0))?;
    if !c.host.eq(&first, &Value::str("/"))? {
        return Err(Error::NotImplemented("non-root EPath".into()).into());
    }
    let path = cut(c, &original, Value::int(1), Value::None)?;
    let selectors = string(c, &path, "split", vec![Value::str("/")])?;
    let result = fresh(c, vec![])?;
    let it = iter::of(c, &selectors)?;
    while let Some(selector) = next(c, &it)? {
        let mut selector = string(c, &selector, "strip", vec![])?;
        if !truth(c, &selector)? {
            return Err(error("empty selector"));
        }
        let mut index = 0i64;
        let chars = iter::of(c, &selector)?;
        while let Some(ch) = next(c, &chars)? {
            if truth(c, &string(c, &ch, "isalnum", vec![])?)?
                || slot::contains(
                    c,
                    &Value::Tuple(vec![Value::str("_"), Value::str("|"), Value::str("?")]),
                    &ch,
                )?
            {
                index += 1;
            } else {
                break;
            }
        }
        let attrs = fresh(c, vec![])?;
        let types = fresh(c, vec![])?;
        if index != 0 {
            let elements = cut(c, &selector, Value::None, Value::int(index))?;
            selector = cut(c, &selector, Value::int(index), Value::None)?;
            let elements = string(c, &elements, "split", vec![Value::str("|")])?;
            let elements = iter::of(c, &elements)?;
            while let Some(element) = next(c, &elements)? {
                let element = string(c, &element, "strip", vec![])?;
                if !truth(c, &element)? {
                    return Err(error("empty element"));
                }
                if truth(c, &string(c, &element, "endswith", vec![Value::str("?")])?)? {
                    let name = cut(c, &element, Value::None, Value::int(-1))?;
                    attr::call(c, &attrs, "append", vec![name])?;
                } else {
                    attr::call(c, &types, "append", vec![element])?;
                }
            }
        }
        let mut span = Value::None;
        if !c.host.eq(&selector, &Value::str("*"))? {
            if truth(
                c,
                &string(c, &selector, "startswith", vec![Value::str("[")])?,
            )? {
                let i = match string(c, &selector, "index", vec![Value::str("]")]) {
                    Ok(i) => i,
                    Err(e) if c.host.is_value_error(&e) => {
                        return Err(error("expected ']', got EOL"));
                    }
                    Err(e) => return Err(e),
                };
                let value = cut(c, &selector, Value::int(1), i.clone())?;
                if !slot::contains(c, &value, &Value::str(":"))? {
                    span = integer(c, &value)?;
                } else {
                    let entries = string(c, &value, "split", vec![Value::str(":"), Value::int(3)])?;
                    let mut fields = Vec::new();
                    for entry in iter::items(c, &entries)? {
                        fields.push(if truth(c, &entry)? {
                            integer(c, &entry)?
                        } else {
                            Value::None
                        });
                    }
                    if c.host.exports_containers() {
                        span = c.host.call_function("builtins", "slice", fields, vec![])?;
                    } else {
                        if fields.len() > 3 {
                            return Err(Error::Type(format!(
                                "slice expected at most 3 arguments, got {}",
                                fields.len()
                            ))
                            .into());
                        }
                        while fields.len() < 3 {
                            fields.push(Value::None);
                        }
                        span = slice(c, fields.remove(0), fields.remove(0), fields.remove(0))?;
                    }
                }
                let i = c.host.index_integer(&i)?.to_big() + 1;
                selector = cut(c, &selector, Value::Int(Integer::from_big(i)), Value::None)?;
            }
            if truth(c, &selector)? {
                return Err(error("trailing characters in selector"));
            }
        }
        attr::call(
            c,
            &result,
            "append",
            vec![Value::Tuple(vec![attrs, types, span])],
        )?;
    }
    let obj = base::call_on_class(
        c,
        Base::Named("builtins", "object"),
        "__new__",
        vec![cls],
        vec![],
    )?;
    attr::set(c, &obj, "_path", original)?;
    attr::set(c, &obj, "_epath", result)?;
    Ok(obj)
}
pub fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = attr::get(c, &a.value(0), "__class__")?;
    let name = attr::get(c, &cls, "__name__")?;
    let path = attr::get(c, &a.value(0), "_path")?;
    Ok(Value::str(&format!(
        "{}({})",
        c.host.to_str(&name)?,
        c.host.repr(&path)?
    )))
}
pub fn ordered(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(1);
    if truth(c, &attr::get(c, &expr, "is_Add")?)? {
        attr::call(c, &expr, "as_ordered_terms", vec![])
    } else if truth(c, &attr::get(c, &expr, "is_Mul")?)? {
        attr::call(c, &expr, "as_ordered_factors", vec![])
    } else {
        attr::get(c, &expr, "args")
    }
}
pub fn hasattrs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let it = iter::of(c, &a.value(2))?;
    while let Some(name) = next(c, &it)? {
        let name = match &name {
            Value::Str(s) => s.to_string(),
            _ => c.host.str_arg(&name).ok_or_else(|| {
                Error::Type(format!(
                    "attribute name must be string, not '{}'",
                    c.host.type_name(&name)
                ))
            })?,
        };
        if !attr::has(c, &a.value(1), &name)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}
pub fn hastypes(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(1);
    let names = if c.host.exports_containers() {
        let typ = attr::get(c, &expr, "__class__")?;
        let classes = attr::call(c, &typ, "mro", vec![])?;
        let mut names = Vec::new();
        for class in iter::items(c, &classes)? {
            names.push(attr::get(c, &class, "__name__")?);
        }
        names
    } else if let Some(state) = instance::of(&expr) {
        let spec = instance::spec(&state)?;
        let mut names: Vec<Value> = class::mro(spec).map(|s| Value::str(s.name)).collect();
        match class::layout(spec) {
            Layout::DictSubclass => names.push(Value::str("dict")),
            Layout::ListSubclass => names.push(Value::str("list")),
            _ => {}
        }
        names.push(Value::str("object"));
        names
    } else {
        let mut names: Vec<Value> = crate::object::value::mro(&expr)
            .into_iter()
            .map(Value::str)
            .collect();
        if names.is_empty() {
            names.push(Value::str(&c.host.type_name(&expr)));
        }
        if !names
            .iter()
            .any(|v| matches!(v, Value::Str(s) if s.as_ref() == "object"))
        {
            names.push(Value::str("object"));
        }
        names
    };
    let set = Value::Shared(
        crate::object::set::from_items(c, crate::object::set::Flavor::Set, names)?.object(),
    );
    let intersection = attr::call(c, &set, "intersection", vec![a.value(2)])?;
    Ok(Value::Bool(slot::len(c, &intersection)? != 0))
}
pub fn has(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, expr, attrs, types) = (a.value(0), a.value(1), a.value(2), a.value(3));
    if !truth(c, &attrs)? && !truth(c, &types)? {
        return Ok(Value::Bool(true));
    }
    if truth(c, &attrs)?
        && truth(
            c,
            &attr::call(c, &this, "_hasattrs", vec![expr.clone(), attrs])?,
        )?
    {
        return Ok(Value::Bool(true));
    }
    if truth(c, &types)? && truth(c, &attr::call(c, &this, "_hastypes", vec![expr, types])?)? {
        return Ok(Value::Bool(true));
    }
    Ok(Value::Bool(false))
}
pub fn unpack(c: &Ctx<'_>, value: &Value, n: usize) -> Result<Vec<Value>> {
    crate::context::readers::unpack(c, value, n)
}
pub fn basic(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let base = c
        .host
        .module_value(CLASS.module, "Basic", Value::Class("Basic".into()))?;
    c.host.instance_of(value, &base)
}
pub fn is_slice(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if c.host.exports_containers() {
        c.host
            .instance_of(value, &Value::Class("builtins.slice".into()))
    } else {
        Ok(matches!(value, Value::Slice(_)))
    }
}
pub fn children(
    c: &Ctx<'_>,
    this: &Value,
    expr: &Value,
    apply: bool,
) -> Result<Option<(Value, bool)>> {
    if basic(c, expr)? {
        if apply && truth(c, &attr::get(c, expr, "is_Atom")?)? {
            return Ok(None);
        }
        return Ok(Some((
            attr::call(c, this, "_get_ordered_args", vec![expr.clone()])?,
            true,
        )));
    }
    let builtin_subclass = instance::of(expr)
        .and_then(|s| instance::spec(&s).ok())
        .is_some_and(|s| {
            matches!(
                class::layout(s),
                Layout::ListSubclass | Layout::DictSubclass
            )
        });
    let iterable = if c.host.exports_containers() {
        attr::has(c, expr, "__iter__")?
    } else {
        matches!(
            expr,
            Value::List(_)
                | Value::Tuple(_)
                | Value::Dict(_)
                | Value::Set(_)
                | Value::FrozenSet(_)
                | Value::Str(_)
                | Value::Bytes(_)
                | Value::Iter(_)
        ) || list::of(expr).is_some()
            || crate::object::dict::of(expr).is_some()
            || crate::object::set::of(expr).is_some()
            || builtin_subclass
            || attr::has(c, expr, "__iter__")?
    };
    Ok(iterable.then(|| (expr.clone(), false)))
}
pub fn select_walk(
    c: &Ctx<'_>,
    this: &Value,
    path: Value,
    expr: Value,
    result: &Value,
) -> Result<()> {
    if !truth(c, &path)? {
        attr::call(c, result, "append", vec![expr])?;
        return Ok(());
    }
    let selector = slot::get_item(c, &path, &Value::int(0))?;
    let path = cut(c, &path, Value::int(1), Value::None)?;
    let mut fields = unpack(c, &selector, 3)?;
    let (attrs, types, span) = (fields.remove(0), fields.remove(0), fields.remove(0));
    let Some((mut args, _)) = children(c, this, &expr, false)? else {
        return Ok(());
    };
    if !none(c, &span) {
        if is_slice(c, &span)? {
            args = get(c, &args, &span)?;
        } else {
            let arg = match slot::get_item(c, &args, &span) {
                Ok(v) => v,
                Err(e) if c.host.is_index_error(&e) => return Ok(()),
                Err(e) => return Err(e),
            };
            args = fresh(c, vec![arg])?;
        }
    }
    let it = iter::of(c, &args)?;
    while let Some(arg) = next(c, &it)? {
        if truth(
            c,
            &attr::call(
                c,
                this,
                "_has",
                vec![arg.clone(), attrs.clone(), types.clone()],
            )?,
        )? {
            select_walk(c, this, path.clone(), arg, result)?;
        }
    }
    Ok(())
}
pub fn select(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let result = fresh(c, vec![])?;
    select_walk(
        c,
        &a.value(0),
        attr::get(c, &a.value(0), "_epath")?,
        a.value(1),
        &result,
    )?;
    Ok(result)
}
pub fn function_name(c: &Ctx<'_>, function: &Value) -> Result<String> {
    if let Some(name) = c.host.optional_attribute(function, "__qualname__")? {
        let name = c.host.to_str(&name)?;
        if let Some(module) = c.host.optional_attribute(function, "__module__")?
            && !none(c, &module)
        {
            let module = c.host.to_str(&module)?;
            if module != "builtins" {
                return Ok(format!("{module}.{name}()"));
            }
        }
        return Ok(format!("{name}()"));
    }
    c.host.repr(function)
}
pub fn apply_walk(
    c: &Ctx<'_>,
    this: &Value,
    path: Value,
    expr: Value,
    func: &Value,
    extra: &Value,
    kwargs: &Value,
) -> Result<Value> {
    if !truth(c, &path)? {
        if let Some(result) = c
            .host
            .call_expanded(func, vec![expr.clone()], extra, kwargs)?
        {
            return Ok(result);
        }
        let mut args = vec![expr];
        if !c.host.supports_iteration(extra)? {
            return Err(Error::Type(format!(
                "Value after * must be an iterable, not {}",
                c.host.type_name(extra)
            ))
            .into());
        }
        args.extend(iter::items(c, extra)?);
        let mut keys = Vec::new();
        if let Value::Dict(entries) = kwargs {
            for (k, v) in entries {
                keys.push((text(k)?.to_owned(), v.clone()));
            }
        } else {
            let method = c.host.optional_attribute(kwargs, "keys")?.ok_or_else(|| {
                Error::Type(format!(
                    "{} argument after ** must be a mapping, not {}",
                    function_name(c, func).unwrap_or_else(|_| "function()".into()),
                    c.host.type_name(kwargs)
                ))
            })?;
            let names = c.host.call_object(&method, vec![])?;
            for key in iter::items(c, &names)? {
                let value = slot::get_item(c, kwargs, &key)?;
                let name = match &key {
                    Value::Str(s) => s.to_string(),
                    _ => c
                        .host
                        .str_arg(&key)
                        .ok_or_else(|| Error::Type("keywords must be strings".into()))?,
                };
                keys.push((name, value));
            }
        }
        if !c.host.exports_containers() && keys.is_empty() {
            return c.call_value(func, args);
        }
        return c.host.call_object_kw(func, args, keys);
    }
    let selector = slot::get_item(c, &path, &Value::int(0))?;
    let path = cut(c, &path, Value::int(1), Value::None)?;
    let mut fields = unpack(c, &selector, 3)?;
    let (attrs, types, span) = (fields.remove(0), fields.remove(0), fields.remove(0));
    let Some((args, is_basic)) = children(c, this, &expr, true)? else {
        return Ok(expr);
    };
    let args = fresh(c, iter::items(c, &args)?)?;
    let len = slot::len(c, &args)?;
    let indices = if none(c, &span) {
        (0..len).map(|i| Value::int(i as i64)).collect()
    } else if is_slice(c, &span)? {
        if c.host.exports_containers() {
            let limits = attr::call(c, &span, "indices", vec![Value::int(len as i64)])?;
            c.host
                .call_function("builtins", "range", iter::items(c, &limits)?, vec![])
                .and_then(|v| iter::items(c, &v))?
        } else {
            let Value::Slice(s) = &span else {
                unreachable!()
            };
            let (mut i, stop, step) = s.indices(c, &len.into())?;
            let mut indices = Vec::new();
            while if step > 0.into() { i < stop } else { i > stop } {
                indices.push(Value::Int(Integer::from_big(i.clone())));
                i += &step;
            }
            indices
        }
    } else {
        vec![span]
    };
    for i in indices {
        let arg = match slot::get_item(c, &args, &i) {
            Ok(v) => v,
            Err(e) if c.host.is_index_error(&e) => continue,
            Err(e) => return Err(e),
        };
        if truth(
            c,
            &attr::call(
                c,
                this,
                "_has",
                vec![arg.clone(), attrs.clone(), types.clone()],
            )?,
        )? {
            let value = apply_walk(c, this, path.clone(), arg, func, extra, kwargs)?;
            slot::set_item(c, &args, i, value)?;
        }
    }
    if is_basic {
        let values = iter::items(c, &args)?;
        if c.host.exports_containers() {
            let constructor = attr::get(c, &expr, "func")?;
            c.host.call_object(&constructor, values)
        } else {
            c.host.rebuild(c.core, &expr, values)
        }
    } else if c.host.exports_containers() {
        let typ = attr::get(c, &expr, "__class__")?;
        c.host.call_object_kw(&typ, vec![args], vec![])
    } else {
        reconstruct::iterable(c, &expr, args)
    }
}
pub fn apply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let extra = if truth(c, &a.value(3))? {
        a.value(3)
    } else {
        Value::Tuple(vec![])
    };
    let kwargs = if truth(c, &a.value(4))? {
        a.value(4)
    } else {
        Value::Dict(vec![])
    };
    apply_walk(
        c,
        &a.value(0),
        attr::get(c, &a.value(0), "_epath")?,
        a.value(1),
        &a.value(2),
        &extra,
        &kwargs,
    )
}
pub fn epath(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let path = if c.host.exports_containers() {
        let constructor = c.host.module_value(CLASS.module, "EPath", Value::None)?;
        c.host
            .call_object_kw(&constructor, vec![a.value(0)], vec![])?
    } else {
        crate::class_identity::Identity::construct(&CLASS.identity(), c, &[a.value(0)], &[])?
    };
    if none(c, &a.value(1)) {
        return Ok(path);
    }
    if none(c, &a.value(2)) {
        attr::call(c, &path, "select", vec![a.value(1)])
    } else {
        attr::call(
            c,
            &path,
            "apply",
            vec![a.value(1), a.value(2), a.value(3), a.value(4)],
        )
    }
}
macro_rules! method {
    ($id:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("EPath.", $name),
            concat!("sympy.simplify.epathtools.EPath.", $name),
            "EPath",
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
pub static NEW: Op = Op::method(
    "EPath.__new__",
    "sympy.simplify.epathtools.EPath.__new__",
    "EPath",
    &[pos("cls", Ty::Any), pos("path", Ty::Any)],
    Ty::Any,
    new,
)
.borrow_objects()
.staticmethod();
method!(REPR, "__repr__", &[pos("self", Ty::Any)], repr);
method!(
    ORDERED,
    "_get_ordered_args",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    ordered
);
pub static HASATTRS: Op = Op::method(
    "EPath._hasattrs",
    "sympy.simplify.epathtools.EPath._hasattrs",
    "EPath",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        pos("attrs", Ty::Any),
    ],
    Ty::Any,
    hasattrs,
)
.borrow_objects()
.annotations(&[("return", "bool")])
.builtin_annotations();
method!(
    HASTYPES,
    "_hastypes",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        pos("types", Ty::Any)
    ],
    hastypes
);
method!(
    HAS,
    "_has",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        pos("attrs", Ty::Any),
        pos("types", Ty::Any)
    ],
    has
);
method!(
    APPLY,
    "apply",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        pos("func", Ty::Any),
        opt("args", Ty::Any, Lit::None),
        opt("kwargs", Ty::Any, Lit::None)
    ],
    apply
);
method!(
    SELECT,
    "select",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    select
);
pub static EPATH: Op = Op::function(
    "epath",
    "sympy.simplify.epathtools.epath",
    &[
        pos("path", Ty::Any),
        opt("expr", Ty::Any, Lit::None),
        opt("func", Ty::Any, Lit::None),
        opt("args", Ty::Any, Lit::None),
        opt("kwargs", Ty::Any, Lit::None),
    ],
    Ty::Any,
    epath,
)
.borrow_objects();
