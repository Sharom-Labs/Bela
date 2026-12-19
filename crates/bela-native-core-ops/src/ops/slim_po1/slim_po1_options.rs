//! Polynomial option object protocols, shared by the Python and C adapters.
use crate::object::{attr, base, iter, slot};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
use bela_polytools::options_schema::{self as schema, Init, Kind, OPTIONS, Spec};
use bela_polytools::prelude::*;

/// Decode Unicode storage, preserving encoding errors and bypassing subclass __str__.
pub fn text(c: &Ctx<'_>, v: &Value) -> Result<Option<String>> {
    c.host.unicode_storage(v)
}
pub fn string(c: &Ctx<'_>, v: &Value, name: &str) -> Result<String> {
    match text(c, v)? {
        Some(s) => Ok(s),
        None => c.string(v, name),
    }
}
pub fn none(c: &Ctx<'_>, v: &Value) -> bool {
    c.host.same_object(v, &Value::None)
}
pub fn instance(c: &Ctx<'_>, v: &Value, class: &str) -> Result<bool> {
    if let Some(kind) = class.strip_prefix("builtins.") {
        return c.host.builtin_type_is(v, kind, false);
    }
    c.host.instance_of(v, &Value::Class(class.into()))
}
pub fn items(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    let it = iter::of(c, v)?;
    let mut out = vec![];
    while let Some(v) = c.host.next_object(&it)? {
        out.push(v);
    }
    Ok(out)
}
fn polys(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let native = match name {
        "ZZ" => Value::Domain(Dom::ZZ),
        "QQ" => Value::Domain(Dom::QQ),
        "ZZ_I" => Value::Domain(Dom::ZZ_I),
        "QQ_I" => Value::Domain(Dom::QQ_I),
        "RR" => Value::Domain(Dom::RR(53)),
        "CC" => Value::Domain(Dom::CC(53)),
        "EX" => Value::Domain(c.core.domain_ex()),
        _ => Value::Class(name.into()),
    };
    base::global_value(c, "sympy.polys", name, native)
}
fn error(class: &str, message: impl Into<String>) -> crate::NativeError {
    Error::Polynomial(format!("{class}: {}", message.into())).into()
}
fn option_error(message: impl Into<String>) -> crate::NativeError {
    error("OptionError", message)
}
fn spec(name: &str) -> Result<&'static Spec> {
    schema::find(name).ok_or_else(|| option_error(format!("'{name}' is not a valid option")))
}
fn basic(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(c.host.basic_expr(v)?.is_some() || matches!(v, Value::Expr(_)))
}
fn sequence(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    if instance(c, v, "builtins.str")? || instance(c, v, "builtins.dict")? {
        return Ok(false);
    }
    if !c.host.exports_containers() {
        return c.host.is_sequence(v);
    }
    let has = |n| -> Result<bool> {
        Ok(c.host.has_class_member(v, n).unwrap_or(false)
            || (!basic(c, v)? && attr::has(c, v, n).unwrap_or(false)))
    };
    Ok(has("__getitem__")? && has("__iter__")?)
}
fn strings(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    Ok(Value::List(
        items(c, v)?
            .iter()
            .map(|v| c.host.to_str(v).map(|s| Value::str(&s)))
            .collect::<Result<_>>()?,
    ))
}
fn call(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    let f = polys(c, name)?;
    base::construct(c, &f, args, vec![])
}
fn set(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers() {
        return Ok(Value::Shared(
            crate::object::set::from_items(c, crate::object::set::Flavor::Set, values)?.object(),
        ));
    }
    let f = base::type_of(c, &Value::Set(vec![]))?;
    base::construct(c, &f, vec![Value::List(values)], vec![])
}
pub fn is_domain(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    if match &(v) {
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_polys::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    } {
        return Ok(true);
    }
    if c.host.instance_of(v, &polys(c, "Domain")?)? {
        return Ok(true);
    }
    c.host.instance_of(v, &polys(c, "FiniteField")?)
}
pub fn domain(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        if let Some(_) = bela_native_polys::models::transport::domain(&(v)) {
            return Ok(v.clone());
        }
        if let Some(d) = c.host.poly_domain(v)? {
            return Ok(Value::Domain(d));
        }
        if let Some(s) = text(c, v)? {
            if let Ok(d) = bela_polytools::options::domain_from_name(c.core, &s) {
                return Ok(Value::Domain(d));
            }
        }
        return Err(option_error(format!(
            "expected a valid domain specification, got {}",
            c.host.to_str(v)?
        )));
    }
    if is_domain(c, v)? {
        return Ok(v.clone());
    }
    if attr::has(c, v, "to_domain")? {
        return attr::call(c, v, "to_domain", vec![]);
    }
    if let Some(d) = text(c, v)? {
        let ground = |g: &str| {
            polys(
                c,
                match g {
                    "Z" => "ZZ",
                    "Q" => "QQ",
                    "R" => "RR",
                    "C" => "CC",
                    x => x,
                },
            )
        };
        match d.as_str() {
            "Z" | "ZZ" | "Q" | "QQ" => return ground(&d),
            "ZZ_I" | "QQ_I" | "EX" => return polys(c, &d),
            _ => {}
        }
        for (names, g, class) in [
            (["R", "RR"], "RR", "RealField"),
            (["C", "CC"], "CC", "ComplexField"),
        ] {
            if let Some(p) = schema::float_name(&d, names) {
                return match p {
                    None => polys(c, g),
                    Some(p) => {
                        let n = p
                            .parse::<u64>()
                            .map_err(|e| Error::InvalidArgument(e.to_string()))?;
                        base::construct(
                            c,
                            &polys(c, class)?,
                            vec![],
                            vec![("prec".into(), Value::int_u64(n))],
                        )
                    }
                };
            }
        }
        for prefix in ["FF(", "GF("] {
            if let Some(p) = d.strip_prefix(prefix).and_then(|r| r.strip_suffix(')')) {
                if let Ok(p) = p.parse::<u64>() {
                    return call(c, "FF", vec![Value::int_u64(p)]);
                }
            }
        }
        let rings = ["Z", "ZZ", "Q", "QQ", "ZZ_I", "QQ_I", "R", "RR", "C", "CC"];
        let target = schema::composite_name(&d, &rings, '[', ']')
            .map(|(g, s)| (g, s, "poly_ring"))
            .or_else(|| {
                schema::composite_name(&d, &["Z", "ZZ", "Q", "QQ"], '(', ')')
                    .map(|(g, s)| (g, s, "frac_field"))
            })
            .or_else(|| {
                schema::composite_name(&d, &["Q", "QQ"], '<', '>')
                    .map(|(_, s)| ("QQ", s, "algebraic_field"))
            });
        if let Some((g, gens, method)) = target {
            let f = base::global_value(c, "sympy", "sympify", Value::Builtin("sympify"))?;
            let values = gens
                .split(',')
                .map(|s| base::construct(c, &f, vec![Value::str(s)], vec![]))
                .collect::<Result<_>>()?;
            return attr::call(c, &ground(g)?, method, values);
        }
    }
    Err(option_error(format!(
        "expected a valid domain specification, got {}",
        c.host.to_str(v)?
    )))
}
pub fn preprocess(c: &Ctx<'_>, s: &Spec, v: &Value) -> Result<Value> {
    match s.kind {
        Kind::Boolean => {
            for b in [true, false] {
                if c.host.eq(v, &Value::Bool(b))? {
                    return Ok(Value::Bool(b));
                }
            }
            Err(option_error(format!(
                "'{}' must have a boolean value assigned, got {}",
                s.name,
                c.host.to_str(v)?
            )))
        }
        Kind::Gens => {
            let mut values = if basic(c, v)? {
                vec![v.clone()]
            } else {
                items(c, v)?
            };
            if values.len() == 1 && sequence(c, &values[0])? {
                values = items(c, &values[0])?;
            }
            if values.len() == 1 && none(c, &values[0]) {
                return Ok(Value::Tuple(vec![]));
            }
            let tuple = Value::Tuple(values.clone());
            for (i, g) in values.iter().enumerate() {
                for previous in &values[..i] {
                    if c.host.eq(previous, g)? {
                        return Err(error(
                            "GeneratorsError",
                            format!("duplicated generators: {}", c.host.to_str(&tuple)?),
                        ));
                    }
                }
            }
            for g in &values {
                if let Ok(comm) = attr::get(c, g, "is_commutative") {
                    if instance(c, &comm, "builtins.bool")? && !c.host.truthy(&comm)? {
                        return Err(error(
                            "GeneratorsError",
                            format!("non-commutative generators: {}", c.host.to_str(&tuple)?),
                        ));
                    }
                }
            }
            Ok(tuple)
        }
        Kind::Wrt => {
            if basic(c, v)? {
                return Ok(Value::List(vec![Value::str(&c.host.to_str(v)?)]));
            }
            if let Some(text) = text(c, v)? {
                let s = text.trim();
                if s.ends_with(',') {
                    return Err(option_error("Bad input: missing parameter."));
                }
                return Ok(Value::List(if s.is_empty() {
                    vec![]
                } else {
                    schema::wrt_split(s).iter().map(|s| Value::str(s)).collect()
                }));
            }
            if attr::has(c, v, "__getitem__")? {
                return strings(c, v);
            }
            Err(option_error("invalid argument for 'wrt' option"))
        }
        Kind::Sort => {
            if let Some(s) = text(c, v)? {
                return Ok(Value::List(
                    s.split('>').map(|s| Value::str(s.trim())).collect(),
                ));
            }
            if attr::has(c, v, "__getitem__")? {
                return strings(c, v);
            }
            Err(option_error("invalid argument for 'sort' option"))
        }
        Kind::Order => crate::ops::polys::order_object15::key_function(c, v.clone(), Value::None),
        Kind::Domain => domain(c, v),
        Kind::Extension => {
            if c.host.eq(v, &Value::int(1))? {
                return Ok(Value::Bool(true));
            }
            if c.host.eq(v, &Value::int(0))? {
                return Err(option_error(
                    "'False' is an invalid argument for 'extension'",
                ));
            }
            if !attr::has(c, v, "__iter__")? {
                return set(c, vec![v.clone()]);
            }
            let values = items(c, v)?;
            if values.is_empty() {
                Ok(Value::None)
            } else {
                set(c, values)
            }
        }
        Kind::Modulus => {
            if !c.host.exports_containers() {
                let e = c.sympify_expr(v)?;
                if let Some(bela_core::Number::Integer(i)) = e.as_number() {
                    if i.to_big() > 0.into() {
                        return Ok(Value::Int(i.clone()));
                    }
                }
                return Err(option_error(format!(
                    "'modulus' must a positive integer, got {}",
                    bela_core::display::to_str_checked(&e)?
                )));
            }
            let m = base::call_global(c, "sympy", "sympify", vec![v.clone()], vec![], |c, a| {
                c.host.sympify(c.core, &a[0])
            })?;
            if c.host.truthy(&attr::get(c, &m, "is_Integer")?)?
                && c.host.compare(">", &m, &Value::int(0))?
            {
                return attr::call(c, &m, "__int__", vec![]);
            }
            Err(option_error(format!(
                "'modulus' must a positive integer, got {}",
                c.host.to_str(&m)?
            )))
        }
        Kind::Gen => {
            if basic(c, v)? || instance(c, v, "builtins.int")? || instance(c, v, "builtins.bool")? {
                Ok(v.clone())
            } else {
                Err(option_error("invalid argument for 'gen' option"))
            }
        }
        Kind::Symbols => {
            if attr::has(c, v, "__iter__")? {
                iter::of(c, v)
            } else {
                Err(option_error(format!(
                    "expected an iterator or iterable container, got {}",
                    c.host.to_str(v)?
                )))
            }
        }
        Kind::Method => match text(c, v)? {
            Some(s) => Ok(Value::str(&s.to_lowercase())),
            None => Err(option_error(format!(
                "expected a string, got {}",
                c.host.to_str(v)?
            ))),
        },
    }
}
pub fn default(c: &Ctx<'_>, s: &Spec) -> Result<Value> {
    Ok(match s.default {
        Init::None => Value::None,
        Init::True => Value::Bool(true),
        Init::False => Value::Bool(false),
        Init::EmptyTuple => Value::Tuple(vec![]),
        Init::EmptyList => Value::List(vec![]),
        Init::Zero => Value::int(0),
        Init::Lex => base::global_value(
            c,
            "sympy.polys.orderings",
            "lex",
            crate::ops::polys::order_object15::default_order(0),
        )?,
        Init::NumberedSymbols => base::call_global(
            c,
            "sympy",
            "numbered_symbols",
            vec![Value::str("s")],
            vec![("start".into(), Value::int(1))],
            |c, _| {
                let anchor = c.core.zero();
                let mut n = num_bigint::BigInt::from(1);
                Ok(Value::iter(move || {
                    let e = anchor.context().symbol(&format!("s{n}"));
                    n += 1;
                    Ok(Some(Value::Expr(e)))
                }))
            },
        )?,
    })
}
fn get(c: &Ctx<'_>, o: &Value, name: &str) -> Result<Option<Value>> {
    if slot::contains(c, o, &Value::str(name))? {
        slot::get_item(c, o, &Value::str(name)).map(Some)
    } else {
        Ok(None)
    }
}
pub fn postprocess(c: &Ctx<'_>, s: &Spec, o: &Value) -> Result<()> {
    match s.name {
        "domain" => {
            let (gens, dom) = (get(c, o, "gens")?, get(c, o, "domain")?);
            if let (Some(gens), Some(d)) = (&gens, &dom) {
                let domain = crate::ops::slim_po1::slim_po1_conversion::domain(c, d).ok();
                if let Some(Dom::Poly(r) | Dom::Frac(r)) = domain {
                    let syms: Vec<_> = r
                        .symbols
                        .iter()
                        .map(bela_polytools::bridge::gen_expr)
                        .collect();
                    for g in items(c, gens)? {
                        if let Ok(e) = c.basic(&g) {
                            if syms.contains(&e) {
                                return Err(error(
                                    "GeneratorsError",
                                    "ground domain and generators interfere together",
                                ));
                            }
                        }
                    }
                }
            }
            let empty = match &gens {
                None => true,
                Some(g) => !c.host.truthy(g)?,
            };
            if empty {
                if let Some(d) = dom {
                    if c.host.eq(&d, &polys(c, "EX")?)? {
                        return Err(error(
                            "GeneratorsError",
                            "you have to provide generators because EX domain was requested",
                        ));
                    }
                }
            }
        }
        "split" => {
            if slot::contains(c, o, &Value::str("split"))? {
                return Err(
                    Error::NotImplemented("'split' option is not implemented yet".into()).into(),
                );
            }
        }
        "gaussian" => {
            if let Some(g) = get(c, o, "gaussian")? {
                if c.host.same_object(&g, &Value::Bool(true)) {
                    slot::set_item(c, o, Value::str("domain"), polys(c, "QQ_I")?)?;
                    postprocess(c, spec("extension")?, o)?;
                }
            }
        }
        "extension" => {
            if let Some(e) = get(c, o, "extension")? {
                if !c.host.same_object(&e, &Value::Bool(true)) {
                    let exts = items(c, &e)?;
                    let d = if c.host.exports_containers() {
                        attr::call(c, &polys(c, "QQ")?, "algebraic_field", exts)?
                    } else {
                        let es = exts
                            .iter()
                            .map(|v| c.sympify_expr(v))
                            .collect::<Result<Vec<_>>>()?;
                        Value::Domain(Dom::Alg(c.core.nf_algebraic_field(&es, None)?))
                    };
                    slot::set_item(c, o, Value::str("domain"), d)?;
                }
            }
        }
        "modulus" => {
            if let Some(m) = get(c, o, "modulus")? {
                let symmetric = get(c, o, "symmetric")?.unwrap_or(Value::Bool(true));
                let d = if c.host.exports_containers() {
                    call(c, "FF", vec![m, symmetric])?
                } else {
                    Value::Domain(Dom::FF(std::sync::Arc::new(bela_polys::ff::FFDom::new(
                        c.host.index_integer(&m)?.to_big(),
                        c.host.truthy(&symmetric)?,
                    ))))
                };
                slot::set_item(c, o, Value::str("domain"), d)?;
            }
        }
        "auto" => {
            if (slot::contains(c, o, &Value::str("domain"))?
                || slot::contains(c, o, &Value::str("field"))?)
                && !slot::contains(c, o, &Value::str("auto"))?
            {
                slot::set_item(c, o, Value::str("auto"), Value::Bool(false))?;
            }
        }
        _ => {}
    }
    Ok(())
}

// Typed dict operations deliberately bypass subclass overrides, as PyDict did.
fn dict_call(c: &Ctx<'_>, d: &Value, name: &str, rest: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers() {
        if let Value::Dict(entries) = d {
            match name {
                "__contains__" | "__getitem__" => {
                    for (k, v) in entries {
                        if c.host.eq(k, &rest[0])? {
                            return Ok(if name == "__contains__" {
                                Value::Bool(true)
                            } else {
                                v.clone()
                            });
                        }
                    }
                    return if name == "__contains__" {
                        Ok(Value::Bool(false))
                    } else {
                        Err(c.host.key_error(rest[0].clone())?)
                    };
                }
                "copy" => return dictionary(c, vec![d.clone()]),
                _ => {}
            }
        }
        if name == "__delitem__" {
            let mut args = vec![d.clone()];
            args.extend(rest);
            base::call_on_class(
                c,
                base::Base::Named("builtins", "dict"),
                "pop",
                args,
                vec![],
            )?;
            return Ok(Value::None);
        }
    }
    let mut args = vec![d.clone()];
    args.extend(rest);
    if c.host.exports_containers() {
        let class = base::type_of(c, &Value::Dict(vec![]))?;
        return base::construct(c, &attr::get(c, &class, name)?, args, vec![]);
    }
    base::call_on_class(c, base::Base::Named("builtins", "dict"), name, args, vec![])
}
fn ensure_dict(c: &Ctx<'_>, d: &Value) -> Result<()> {
    if !c.host.builtin_type_is(d, "dict", false)? {
        return Err(Error::Type(format!(
            "'{}' object is not an instance of 'dict'",
            c.host.type_name(d)
        ))
        .into());
    }
    Ok(())
}
fn pairs(c: &Ctx<'_>, d: &Value) -> Result<Vec<(Value, Value)>> {
    ensure_dict(c, d)?;
    let it = c.host.builtin_dict_iterator(d)?.expect("dictionary");
    let mut values = vec![];
    while let Some(p) = c.host.next_object(&it)? {
        let mut pair = c.host.tuple_items(&p)?;
        let v = pair.pop().unwrap();
        let k = pair.pop().unwrap();
        values.push((k, v));
    }
    Ok(values)
}
fn keys(c: &Ctx<'_>, d: &Value) -> Result<Vec<Value>> {
    Ok(pairs(c, d)?.into_iter().map(|(k, _)| k).collect())
}
fn dict_get(c: &Ctx<'_>, d: &Value, name: &str) -> Result<Option<Value>> {
    let key = Value::str(name);
    if c.host
        .truthy(&dict_call(c, d, "__contains__", vec![key.clone()])?)?
    {
        dict_call(c, d, "__getitem__", vec![key]).map(Some)
    } else {
        Ok(None)
    }
}
fn dict_set(c: &Ctx<'_>, d: &Value, name: &str, v: Value) -> Result<()> {
    dict_call(c, d, "__setitem__", vec![Value::str(name), v])?;
    Ok(())
}
fn dictionary(c: &Ctx<'_>, args: Vec<Value>) -> Result<Value> {
    dictionary_using(c, args, None)
}
fn dictionary_using(c: &Ctx<'_>, args: Vec<Value>, class: Option<&Value>) -> Result<Value> {
    if args.is_empty() && c.host.exports_containers() {
        return c.host.own_container(&Value::Dict(vec![]));
    }
    if !c.host.exports_containers() {
        let value =
            Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
        if let Some(input) = args.first() {
            base::call_on_class(
                c,
                base::Base::Named("builtins", "dict"),
                "__init__",
                vec![value.clone(), input.clone()],
                vec![],
            )?;
        }
        return Ok(value);
    }
    let cls = match class {
        Some(v) => v.clone(),
        None => base::global_value(c, "builtins", "dict", Value::Builtin("dict"))?,
    };
    let value = base::construct(c, &cls, args, vec![])?;
    ensure_dict(c, &value)?;
    Ok(value)
}
pub fn initialize(
    c: &Ctx<'_>,
    out: Value,
    gens: Value,
    args: Value,
    flags: Value,
    strict: bool,
) -> Result<Value> {
    ensure_dict(c, &out)?;
    let class = if c.host.exports_containers() {
        Some(base::global_value(
            c,
            "builtins",
            "dict",
            Value::Builtin("dict"),
        )?)
    } else {
        None
    };
    let args = dictionary_using(c, vec![args], class.as_ref())?;
    if c.host.truthy(&gens)? {
        if let Some(g) = dict_get(c, &args, "gens")? {
            if c.host.truthy(&g)? {
                return Err(option_error(
                    "both '*gens' and keyword argument 'gens' supplied",
                ));
            }
        }
        dict_set(c, &args, "gens", gens)?;
    }
    let defaults = match dict_get(c, &args, "defaults")? {
        Some(d) => {
            dict_call(c, &args, "__delitem__", vec![Value::str("defaults")])?;
            dictionary_using(c, vec![d], class.as_ref())?
        }
        None => dictionary(c, vec![])?,
    };
    let process = |input: &Value| -> Result<()> {
        let iterator = c.host.builtin_dict_iterator(input)?.expect("dictionary");
        while let Some(pair) = c.host.next_object(&iterator)? {
            let mut pair = c.host.tuple_items(&pair)?;
            let v = pair.pop().expect("dictionary value");
            let key = pair.pop().expect("dictionary key");
            let name = string(c, &key, "key")?;
            let s = spec(&name)?;
            // Preserve flag containment before checking strict (and before None).
            if s.flag
                && (none(c, &flags) || !slot::contains(c, &flags, &Value::str(&name))?)
                && strict
            {
                return Err(option_error(format!(
                    "'{name}' flag is not allowed in this context"
                )));
            }
            if !none(c, &v) {
                dict_set(c, &out, &name, preprocess(c, s, &v)?)?;
            }
        }
        Ok(())
    };
    process(&args)?;
    for key in keys(c, &defaults)? {
        let name = string(c, &key, "key")?;
        let remove = if dict_get(c, &out, &name)?.is_some() {
            true
        } else {
            let mut remove = false;
            for option in keys(c, &out)? {
                if spec(&c.string(&option, "key")?)?
                    .excludes
                    .contains(&name.as_str())
                {
                    remove = true;
                    break;
                }
            }
            remove
        };
        if remove {
            dict_call(c, &defaults, "__delitem__", vec![key])?;
        }
    }
    process(&defaults)?;
    for option in keys(c, &out)? {
        let name = c.string(&option, "key")?;
        let s = spec(&name)?;
        for r in s.requires {
            if dict_get(c, &out, r)?.is_none_or(|v| none(c, &v)) {
                return Err(option_error(format!(
                    "'{name}' option is only allowed together with '{r}'"
                )));
            }
        }
        for e in s.excludes {
            if dict_get(c, &out, e)?.is_some_and(|v| !none(c, &v)) {
                return Err(option_error(format!(
                    "'{name}' option is not allowed together with '{e}'"
                )));
            }
        }
    }
    for name in schema::order() {
        postprocess(c, spec(name)?, &out)?;
    }
    Ok(Value::None)
}
pub fn option_get(c: &Ctx<'_>, object: &Value, name: &str) -> Result<Value> {
    let s = schema::find(name)
        .ok_or_else(|| Error::Attribute(format!("'Options' object has no attribute '{name}'")))?;
    match dict_get(c, object, name)? {
        Some(v) => Ok(v),
        None => default(c, s),
    }
}
fn options_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    ensure_dict(c, &a.value(0))?;
    let strict = c.host.strict_bool(&a.value(4), "strict")?;
    initialize(c, a.value(0), a.value(1), a.value(2), a.value(3), strict)
}
fn options_get(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    ensure_dict(c, &a.value(0))?;
    let name = &c.string(&a.value(1), "name")?;
    let s = schema::find(name)
        .ok_or_else(|| Error::Attribute(format!("'Options' object has no attribute '{name}'")))?;
    match dict_get(c, &a.value(0), name)? {
        Some(v) => Ok(v),
        None => default(c, s),
    }
}
fn options_view(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = a.value(0);
    ensure_dict(c, &input)?;
    let which = a.int(c, 1)?;
    if !(0..=255).contains(&which) {
        return Err(
            Error::Overflow("out of range integral type conversion attempted".into()).into(),
        );
    }
    let out = dictionary(c, vec![])?;
    if which == 0 {
        for key in keys(c, &input)? {
            let name = string(c, &key, "key")?;
            let v = dict_get(c, &input, &name)?.unwrap();
            if !none(c, &v) && name != "gens" && !spec(&name)?.flag {
                dict_set(c, &out, &name, v)?;
            }
        }
    } else {
        for s in OPTIONS {
            if s.flag == (which == 2) {
                let v = match dict_get(c, &input, s.name)? {
                    Some(v) => v,
                    None => default(c, s)?,
                };
                dict_set(c, &out, s.name, v)?;
            }
        }
    }
    Ok(out)
}
fn allowed_flags(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    ensure_dict(c, &a.value(0))?;
    for key in keys(c, &a.value(0))? {
        let name = string(c, &key, "key")?;
        let s = spec(&name)?;
        if s.flag && !slot::contains(c, &a.value(1), &Value::str(&name))? {
            return Err(error(
                "FlagError",
                format!("'{name}' flag is not allowed in this context"),
            ));
        }
    }
    Ok(Value::None)
}
fn set_defaults(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = a.value(0);
    ensure_dict(c, &input)?;
    if dict_get(c, &input, "defaults")?.is_some() {
        return Ok(input);
    }
    let out = dict_call(c, &input, "copy", vec![])?;
    let defaults = dictionary(c, vec![])?;
    for (key, v) in &a.varkw {
        dict_set(c, &defaults, key, v.clone())?;
    }
    dict_set(c, &out, "defaults", defaults)?;
    Ok(out)
}
pub fn build_value(c: &Ctx<'_>, mut gens: Value, mut args: Value) -> Result<Value> {
    if none(c, &args) {
        args = gens;
        gens = Value::Tuple(vec![]);
    }
    if slot::len(c, &args)? != 1
        || !slot::contains(c, &args, &Value::str("opt"))?
        || c.host.truthy(&gens)?
    {
        if c.host.exports_containers() {
            return base::call_global(
                c,
                "sympy.polys.polyoptions",
                "Options",
                vec![gens, args],
                vec![],
                |_, _| unreachable!(),
            );
        }
        let result = dictionary(c, vec![])?;
        initialize(c, result.clone(), gens, args, Value::None, false)?;
        return Ok(result);
    }
    slot::get_item(c, &args, &Value::str("opt"))
}
pub static BUILD_OPTIONS: Op = Op::function(
    "build_options",
    "sympy_bela._runtime._po1_build_options",
    &[pos("gens", Ty::Any), opt("args", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| build_value(c, a.value(0), a.value(1)),
)
.borrow_objects();
pub static OPTIONS_INIT: Op = Op::function(
    "_options_init",
    "sympy_bela._runtime._po1_options_init",
    &[
        pos("opt", Ty::Any),
        pos("gens", Ty::Any),
        pos("args", Ty::Any),
        opt("flags", Ty::Any, Lit::None),
        opt("strict", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    options_init,
)
.borrow_objects();
pub static OPTIONS_GET: Op = Op::function(
    "_options_get",
    "sympy_bela._runtime._po1_options_get",
    &[pos("opt", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    options_get,
)
.borrow_objects();
pub static OPTIONS_VIEW: Op = Op::function(
    "_options_view",
    "sympy_bela._runtime._po1_options_view",
    &[pos("opt", Ty::Any), pos("which", Ty::Int)],
    Ty::Any,
    options_view,
)
.borrow_objects();
pub static IS_OPTION: Op = Op::function(
    "_is_option",
    "sympy_bela._runtime._po1_is_option",
    &[pos("name", Ty::Str)],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(
            schema::find(&c.string(&a.value(0), "name")?).is_some(),
        ))
    },
);
pub static ALLOWED_FLAGS: Op = Op::function(
    "allowed_flags",
    "sympy_bela._runtime._po1_allowed_flags",
    &[pos("args", Ty::Any), pos("flags", Ty::Any)],
    Ty::Any,
    allowed_flags,
)
.borrow_objects();
pub static SET_DEFAULTS: Op = Op::function(
    "set_defaults",
    "sympy_bela._runtime._po1_set_defaults",
    &[pos("options", Ty::Any), crate::op::varkw("defaults")],
    Ty::Any,
    set_defaults,
)
.borrow_objects();
pub static OPTION_PREPROCESS: Op = Op::function(
    "_po1_option_preprocess",
    "sympy_bela._runtime._po1_option_preprocess",
    &[pos("name", Ty::Str), pos("value", Ty::Any)],
    Ty::Any,
    |c, a| preprocess(c, spec(&c.string(&a.value(0), "name")?)?, &a.value(1)),
)
.borrow_objects();
pub static OPTION_DEFAULT: Op = Op::function(
    "_po1_option_default",
    "sympy_bela._runtime._po1_option_default",
    &[pos("name", Ty::Str)],
    Ty::Any,
    |c, a| default(c, spec(&c.string(&a.value(0), "name")?)?),
);
pub static OPTION_POSTPROCESS: Op = Op::function(
    "_po1_option_postprocess",
    "sympy_bela._runtime._po1_option_postprocess",
    &[pos("name", Ty::Str), pos("options", Ty::Any)],
    Ty::Any,
    |c, a| {
        postprocess(c, spec(&c.string(&a.value(0), "name")?)?, &a.value(1))?;
        Ok(Value::None)
    },
)
.borrow_objects();
crate::register_ops! {BUILD_OPTIONS,OPTIONS_INIT,OPTIONS_GET,OPTIONS_VIEW,IS_OPTION,ALLOWED_FLAGS,SET_DEFAULTS,OPTION_PREPROCESS,OPTION_DEFAULT,OPTION_POSTPROCESS}
