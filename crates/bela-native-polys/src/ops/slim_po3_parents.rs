//! Parent construction policy, shared by the binding views and C callers.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, iter};
use crate::op::{Lit, Ty, opt, pos, varargs, varkw};
use crate::ops::polys::{distributed::seq, domains, options, parents, rings};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::{Error, Expr};
use bela_polys::{domain::Dom, orderings::MonomialOrder, rings::PolyRing};

fn generators(message: &str) -> crate::NativeError {
    Error::Polynomial(format!("GeneratorsError: {message}")).into()
}
fn kind(c: &Ctx<'_>, v: &Value, name: &str) -> Result<bool> {
    c.host.builtin_type_is(v, name, false)
}
fn expression(c: &Ctx<'_>, v: &Value) -> Option<Expr> {
    c.host.native_expression(v).ok().flatten()
}
pub struct ParsedSymbols {
    pub items: Vec<Value>,
    /// tuple(exact_tuple) retains the existing language object.
    pub tuple: Option<Value>,
}
fn parsed(c: &Ctx<'_>, source: Value, items: Vec<Value>) -> Result<ParsedSymbols> {
    let tuple = c
        .host
        .builtin_type_is(&source, "tuple", true)?
        .then_some(source);
    Ok(ParsedSymbols { items, tuple })
}
// Only immutable, ordinary mathematical symbol leaves enter this bounded
// memo. Every call still resolves the source helper and materializes its
// current wrappers; no runtime tuple, class, name object or caller is retained.
type SymbolSequences = hashbrown::HashMap<String, Arc<[Expr]>>;
static SYMBOL_SEQUENCES: std::sync::OnceLock<std::sync::Mutex<SymbolSequences>> =
    std::sync::OnceLock::new();
fn symbol_sequences() -> &'static std::sync::Mutex<SymbolSequences> {
    SYMBOL_SEQUENCES.get_or_init(|| {
        crate::object::memo::register_clearer(clear_symbol_sequences);
        Default::default()
    })
}
fn clear_symbol_sequences() {
    if let Some(cache) = SYMBOL_SEQUENCES.get() {
        let retired = std::mem::take(&mut *cache.lock().unwrap_or_else(|e| e.into_inner()));
        drop(retired);
    }
}
fn symbol_sequence(
    c: &Ctx<'_>,
    names: Value,
    sequence: bool,
    text: Option<String>,
) -> Result<Value> {
    static LIMIT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let limit = *LIMIT.get_or_init(|| {
        crate::object::memo::Settings::environment()
            .ok()
            .filter(|settings| settings.enabled)
            .map_or(0, |settings| settings.maxsize.unwrap_or(64).min(64))
    });
    let key = if limit != 0
        && sequence
        && c.host.exports_containers()
        && c.host.builtin_type_is(&names, "str", true)?
        && !bela_core::bela_mp::mpf::error_maybe_pending()
    {
        text.filter(|name| name.len() <= 1024)
    } else {
        None
    };
    if let Some(key) = &key {
        let cached = symbol_sequences()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(key)
            .cloned();
        if let Some(symbols) = cached {
            return Ok(Value::Tuple(
                symbols.iter().cloned().map(Value::Expr).collect(),
            ));
        }
    }
    let op = &crate::ops::symbols::SYMBOLS;
    let args = crate::bind(op, vec![names], symbol_keywords(sequence))?;
    let value = op.run(c, &args)?;
    if let Some(key) = key
        && let Value::Tuple(items) = &value
        && items.len() <= 16
    {
        let symbols = items
            .iter()
            .map(|item| match item {
                Value::Expr(expr) if !expr.has_opaque() => match expr.node() {
                    bela_core::Node::Symbol(symbol)
                        if symbol.subclass().is_none()
                            && symbol.dummy_index().is_none()
                            && !symbol.is_wild()
                            && !symbol.is_wild_function()
                            && symbol.given().is_empty()
                            && symbol.custom_assumptions().is_empty() =>
                    {
                        Some(expr.clone())
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect::<Option<Vec<_>>>();
        if let Some(symbols) = symbols {
            let mut cache = symbol_sequences().lock().unwrap_or_else(|e| e.into_inner());
            if cache.len() >= limit {
                cache.clear();
            }
            cache.insert(key, symbols.into());
        }
    }
    Ok(value)
}

fn symbol_keywords(sequence: bool) -> Vec<(String, Value)> {
    if sequence {
        vec![("seq".to_owned(), Value::Bool(true))]
    } else {
        vec![]
    }
}
fn named(c: &Ctx<'_>, names: Value, sequence: bool, text: Option<String>) -> Result<ParsedSymbols> {
    // Resolve the source helper live, but inline its immutable table entry.
    // Replacements still receive the original source arguments and kwargs.
    let helper = c.host.module_operation("sympy.core.symbol", "symbols")?;
    let result = if matches!(helper, Value::Builtin("symbols")) {
        // Retain real source wrapper identities before domain/order callbacks.
        c.host
            .runtime_literal(symbol_sequence(c, names, sequence, text)?)?
    } else {
        c.host
            .call_kw_preserving(&helper, vec![names], symbol_keywords(sequence))?
    };
    let items = seq(c, &result)?;
    parsed(c, result, items)
}
/// Unlike sympification, this only decodes existing expression layouts. Keep
/// the caller's original expression objects, including subclass identities.
pub fn parse_symbols(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    Ok(parse_symbol_objects(c, value)?.items)
}

pub fn parse_symbol_objects(c: &Ctx<'_>, value: &Value) -> Result<ParsedSymbols> {
    if kind(c, value, "str")? {
        let text = c.string_value(value);
        if text.as_ref().is_some_and(|s| s.is_empty()) {
            return Ok(ParsedSymbols {
                items: vec![],
                tuple: None,
            });
        }
        return named(c, value.clone(), true, text);
    }
    if expression(c, value).is_some() {
        return Ok(ParsedSymbols {
            items: vec![value.clone()],
            tuple: None,
        });
    }
    if kind(c, value, "list")? || kind(c, value, "tuple")? {
        let iterator = iter::of(c, value)?;
        let mut items = vec![];
        while let Some(item) = c.host.next_object(&iterator)? {
            items.push(item);
        }
        let mut strings = true;
        for item in &items {
            if !kind(c, item, "str")? {
                strings = false;
                break;
            }
        }
        if strings {
            if items.is_empty() {
                return parsed(c, value.clone(), items);
            }
            return named(c, Value::List(items), false, None);
        }
        if items.iter().all(|v| expression(c, v).is_some()) {
            return parsed(c, value.clone(), items);
        }
    }
    Err(generators(
        "expected a string, Symbol or expression or a non-empty sequence of strings, Symbols or expressions",
    ))
}
/// Typed constructor seam: Python transports the domain and expression views;
/// the existing shared ring constructor owns validation and the engine model.
pub fn build(
    c: &Ctx<'_>,
    symbols: Vec<Expr>,
    domain: Dom,
    order: MonomialOrder,
) -> Result<Arc<PolyRing>> {
    rings::from_parts(c, symbols, domain, order)
}
/// Source construction needs overlap validation, not an unused mathematical
/// projection. Only compound ground domains can share polynomial generators.
/// Keep the full existing validator for that case, including its error policy.
pub fn validate_definition(
    c: &Ctx<'_>,
    symbols: Vec<Expr>,
    domain: Dom,
    order: MonomialOrder,
) -> Result<()> {
    if matches!(domain, Dom::Poly(_) | Dom::Frac(_)) {
        build(c, symbols, domain, order)?;
    }
    Ok(())
}
pub fn domain(c: &Ctx<'_>, value: Value) -> Result<(Value, Dom)> {
    domain_profile(c, value, false)
}

pub fn factory_domain(c: &Ctx<'_>, value: Value) -> Result<(Value, Dom)> {
    domain_profile(c, value, true)
}

fn domain_profile(c: &Ctx<'_>, value: Value, factory: bool) -> Result<(Value, Dom)> {
    if let Some(domain) = crate::ops::polys::compound_domain_owned::definition(&value) {
        let domain = domain.clone();
        return Ok((value, domain));
    }
    if let Some(domain) = crate::models::transport::domain(&(&value)) {
        let domain = domain.clone();
        return Ok((value, domain));
    }
    // Closed immutable domain transport has no source-parent protocols to
    // probe. Subclasses/other objects decline and retain the live ordering.
    if let Some(domain) = c.host.intrinsic_domain(&value)? {
        return Ok((value, domain));
    }
    if let Some((r, field)) = c.poly_ring(&value)? {
        let d = if field { Dom::Frac(r) } else { Dom::Poly(r) };
        // The compound domain's logical parent is the supplied source
        // object, not a newly reconstructed parent with the same definition.
        let parent = match c.host.general_instance(&value)? {
            Some(parent) => Value::Shared(parent),
            None => value,
        };
        let domain = crate::ops::polys::compound_domain_owned::value(d.clone(), parent)?;
        return Ok((domain, d));
    }
    if kind(c, &value, "str")? {
        let d = options::domain_opt(c, &value)?;
        let text = c.string_value(&value).unwrap();
        let name = match text.as_str() {
            "Z" | "ZZ" => Some("ZZ"),
            "Q" | "QQ" => Some("QQ"),
            "R" | "RR" => Some("RR"),
            "C" | "CC" => Some("CC"),
            "ZZ_I" => Some("ZZ_I"),
            "QQ_I" => Some("QQ_I"),
            "EX" => Some("EX"),
            _ => None,
        };
        let value = if let Some(name) = name {
            base::global_value(c, "sympy.polys", name, Value::Domain(d.clone()))?
        } else {
            Value::Domain(d.clone())
        };
        return Ok((value, d));
    }
    let d = match c.host.domain_object(&value)? {
        Some(domain) => domain,
        None if factory => {
            // The installed factory accepts DomainOpt's specification forms
            // and raises its OptionError; direct class construction has a
            // distinct unsupported-domain profile. Keep this at the original
            // domain step, after generator parsing, not in adapter codecs.
            let domain = options::domain_opt(c, &value)?;
            return Ok((Value::Domain(domain.clone()), domain));
        }
        None => {
            let name = c.host.to_str(&value)?;
            let name: String = name.chars().filter(|c| !c.is_whitespace()).collect();
            return Err(Error::NotImplemented(format!("domain {name} is not supported")).into());
        }
    };
    Ok((value, d))
}
pub static PARSE_SYMBOLS: Op = Op::function(
    "_slim_po3_parse_symbols",
    "sympy_bela._runtime.po3.slim_po3_parse_symbols",
    &[pos("symbols", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::Tuple(parse_symbols(c, &a.value(0))?)),
)
.borrow_objects();
pub static CLONE: Op = Op::method(
    "PolyRing.clone",
    "sympy.polys.rings.PolyRing.clone",
    "PolyRing",
    &[
        pos("self", Ty::Any),
        opt("symbols", Ty::Any, Lit::None),
        opt("domain", Ty::Any, Lit::None),
        opt("order", Ty::Any, Lit::None),
    ],
    Ty::Any,
    source_clone,
)
.borrow_objects();

fn source_clone(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    let this = a.value(0);
    if match &(&this) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, (_, false))) =>
        {
            let (_, false) = crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor")
            else {
                unreachable!("checked owner pattern")
            };
            true
        }
        _ => false,
    } {
        return legacy_clone(c, a);
    }
    let mut symbols = a.value(1);
    if !c.host.same_object(&symbols, &Value::None) {
        let module = "sympy.polys.rings";
        let isinstance = base::global_value(c, module, "isinstance", Value::Builtin("isinstance"))?;
        let list = base::global_value(c, module, "list", Value::Builtin("list"))?;
        let is_list = if matches!(isinstance, Value::Builtin("isinstance")) {
            let class = if matches!(list, Value::Builtin("list")) {
                Value::Class("list".into())
            } else {
                list.clone()
            };
            c.host.instance_of(&symbols, &class)?
        } else {
            let result = base::construct(c, &isinstance, vec![symbols.clone(), list], vec![])?;
            c.host.truthy(&result)?
        };
        if is_list {
            let tuple = base::global_value(c, module, "tuple", Value::Builtin("tuple"))?;
            symbols = if matches!(tuple, Value::Builtin("tuple")) {
                Value::Tuple(iter::items(c, &symbols)?)
            } else {
                base::construct(c, &tuple, vec![symbols], vec![])?
            };
        }
    }
    let function = attr::get(c, &this, "_clone")?;
    base::construct(c, &function, vec![symbols, a.value(2), a.value(3)], vec![])
}

fn legacy_clone(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    let this = a.value(0);
    let (original, _) = c
        .poly_ring(&this)?
        .ok_or_else(|| Error::Type("expected a PolyRing".into()))?;
    let symbols = if c.host.same_object(&a.value(1), &Value::None) {
        seq(c, &attr::get(c, &this, "symbols")?)?
    } else {
        parse_symbols(c, &a.value(1))?
    };
    let symbols = symbols
        .iter()
        .map(|s| c.basic(s))
        .collect::<Result<Vec<_>>>()?;
    let (origin, domain) = domain(
        c,
        if c.host.same_object(&a.value(2), &Value::None) {
            attr::get(c, &this, "domain")?
        } else {
            a.value(2)
        },
    )?;
    let order = if c.host.same_object(&a.value(3), &Value::None) {
        original.order
    } else {
        domains::order_of(c, &a.value(3))?
    };
    let result = build(c, symbols, domain, order)?;
    parents::value_with_domain(c, result, false, origin)
}

static CLONE_BODY: Op = Op::function(
    "PolyRing._clone",
    "sympy.polys.rings.PolyRing._clone",
    &[
        pos("self", Ty::Any),
        pos("symbols", Ty::Any),
        pos("domain", Ty::Any),
        pos("order", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        // Resolve the constructor before the short-circuiting arguments.
        let class = attr::get(c, &this, "__class__")?;
        let mut values = Vec::new();
        for (index, field) in [(1, "symbols"), (2, "domain"), (3, "order")] {
            let value = a.value(index);
            values.push(if c.host.truthy(&value)? {
                value
            } else {
                attr::get(c, &this, field)?
            });
        }
        base::construct(c, &class, values, vec![])
    },
)
.borrow_objects();

struct CloneCache {
    enabled: bool,
    cache: Arc<crate::object::memo::Cache>,
}
fn clone_cache() -> Result<&'static CloneCache> {
    static CACHE: std::sync::OnceLock<std::result::Result<CloneCache, String>> =
        std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            let settings = crate::object::memo::Settings::environment()?;
            Ok(CloneCache {
                enabled: settings.enabled,
                cache: crate::object::memo::registered_with_size(settings.maxsize),
            })
        })
        .as_ref()
        .map_err(|message| Error::Runtime(message.clone()).into())
}

/// Binding-time decorator configuration. C callers initialize on first use.
pub static CLONE_CACHE_ENABLED: Op = Op::function(
    "_slim_po3_clone_cache_enabled",
    "sympy_bela._runtime.clone_cache_enabled",
    &[],
    Ty::Any,
    |_, _| Ok(Value::Bool(clone_cache()?.enabled)),
);

pub static CLONE_CACHE_CLEAR: Op = Op::function(
    "_slim_po3_clone_cache_clear",
    "sympy_bela._runtime.clone_cache_clear",
    &[],
    Ty::Any,
    |_, _| {
        clone_cache()?.cache.clear();
        Ok(Value::None)
    },
);

pub static CLONE_CACHE_INFO: Op = Op::function(
    "_slim_po3_clone_cache_info",
    "sympy_bela._runtime.clone_cache_info",
    &[],
    Ty::Any,
    |_, _| clone_cache()?.cache.info().value(),
);
pub use crate::object::memo::{INFO_CLASS, INFO_SHAPE};
crate::register_classes! { INFO_CLASS }
crate::register_shapes! { INFO_SHAPE }

pub static CLONE_UNWRAPPED_FUNCTION: Op = Op::function(
    "_slim_po3_clone_unwrapped_function",
    "sympy_bela._runtime.clone_unwrapped_function",
    &[],
    Ty::Any,
    |_, _| {
        Ok(crate::object::callable::function(
            crate::object::callable::Function {
                op: &CLONE_UNWRAPPED_BODY,
                captures: Value::Tuple(vec![]),
                capture_names: &[],
                defaults: vec![],
                name: "_clone",
                qualname: "PolyRing._clone",
                module: "sympy.polys.rings",
            },
        ))
    },
);

pub static CLONE_UNWRAPPED_BODY: Op = Op::function(
    "_slim_po3_clone_unwrapped_body",
    "sympy_bela._runtime.clone_unwrapped_body",
    &[
        pos("environment", Ty::Any),
        pos("self", Ty::Any),
        pos("symbols", Ty::Any),
        pos("domain", Ty::Any),
        pos("order", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let args = crate::bind(
            &CLONE_BODY,
            (1..5).map(|i| a.value(i)).collect(),
            Vec::<(String, Value)>::new(),
        )?;
        CLONE_BODY.run(c, &args)
    },
)
.borrow_objects();

pub static CLONE_UNWRAPPED: Op = Op::function(
    "_slim_po3_clone_unwrapped",
    "sympy_bela._runtime.clone_unwrapped",
    &[varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    |c, a| {
        let args = crate::bind(&CLONE_BODY, a.varargs.clone(), a.varkw.clone())?;
        CLONE_BODY.run(c, &args)
    },
)
.borrow_objects()
.published_signature("(self, symbols, domain, order)");

/// Forward raw calls to the cache before binding, as the source decorator does.
/// This also retains the distinction between positional and keyword calls.
pub static CACHED_CLONE: Op = Op::method(
    "PolyRing._clone",
    "sympy.polys.rings.PolyRing._clone",
    "PolyRing",
    &[varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    |c, a| {
        let state = clone_cache()?;
        if !state.enabled {
            let args = crate::bind(&CLONE_BODY, a.varargs.clone(), a.varkw.clone())?;
            return CLONE_BODY.run(c, &args);
        }
        let key = crate::object::memo::typed_key(c, &a.varargs, &a.varkw)?;
        state.cache.call_unhashable_fallback(c, key, || {
            let args = crate::bind(&CLONE_BODY, a.varargs.clone(), a.varkw.clone())?;
            CLONE_BODY.run(c, &args)
        })
    },
)
.borrow_objects()
.published_signature("(self, symbols, domain, order)");

/// The typed view's internal generator-index protocol (which predates the
/// public source-level index operation and intentionally rejects strings).
pub fn index(c: &Ctx<'_>, ring: &Arc<PolyRing>, value: Option<&Value>) -> Result<i64> {
    let n = ring.ngens() as i64;
    let Some(value) = value.filter(|v| !c.host.same_object(v, &Value::None)) else {
        return Ok(if n > 0 { 0 } else { -1 });
    };
    if kind(c, value, "int")? {
        let i =
            c.host.index_integer(value)?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C long".into())
            })?;
        return if (0..n).contains(&i) {
            Ok(i)
        } else if (-n..=-1).contains(&i) {
            Ok(-i - 1)
        } else {
            Err(Error::InvalidArgument(format!("invalid generator index: {i}")).into())
        };
    }
    if let Some((Dom::Poly(_), _)) = super::slim_po3_sparse::carrier(c, value)? {
        let p = super::slim_po3_sparse::small(c, value)?;
        if p.ring == *ring {
            if let Some(i) =
                (0..ring.ngens()).find(|&i| *p == bela_polys::rings::SPoly::generator(ring, i))
            {
                return Ok(i as i64);
            }
            return Err(Error::InvalidArgument(format!(
                "invalid generator: {}",
                c.host.to_str(value)?
            ))
            .into());
        }
    }
    if kind(c, value, "str")? {
        return Err(Error::InvalidArgument(format!(
            "invalid generator: {}",
            c.host.to_str(value)?
        ))
        .into());
    }
    Err(Error::InvalidArgument(format!(
        "expected a polynomial generator, an integer, a string or None, got {}",
        c.host.to_str(value)?
    ))
    .into())
}
pub static INDEX: Op = Op::function(
    "_slim_po3_ring_index",
    "sympy_bela._runtime.typed_ring_index",
    &[pos("ring", Ty::Any), opt("gen", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| {
        let (ring, _) = c
            .poly_ring(&a.value(0))?
            .ok_or_else(|| Error::Type("expected a polynomial parent".into()))?;
        Ok(Value::int(index(c, &ring, Some(&a.value(1)))?))
    },
)
.borrow_objects();
crate::register_ops! { PARSE_SYMBOLS, CLONE, CACHED_CLONE, CLONE_CACHE_ENABLED, CLONE_CACHE_CLEAR, CLONE_CACHE_INFO, CLONE_UNWRAPPED, CLONE_UNWRAPPED_FUNCTION, CLONE_UNWRAPPED_BODY, INDEX }
