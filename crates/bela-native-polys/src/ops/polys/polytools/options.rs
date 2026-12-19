//! `sympy.polys.polyoptions` over values: the one options processor of the
//! polynomial functions, shared by both adapters.
//!
//! [`allowed_flags`] and [`Options::build`] are SymPy's `allowed_flags` and
//! `build_options(gens, args)`: each option's `preprocess` in call order,
//! the `requires`/`excludes` checks, then each `postprocess` in SymPy's
//! topological order, with SymPy's `OptionError`, `FlagError` and
//! `GeneratorsError` messages. The result reads as the engine's
//! [`PolyOpts`] plus the flags (`polys`, `auto`, `frac`, ...). A domain is
//! a string (parsed by the engine, `bela_polytools::options::
//! domain_from_name`) or a host domain object ([`Host::poly_domain`]).
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use bela_core::{Error, Expr, Integer, Node, Number};
use bela_polys::domain::Dom;
use bela_polys::orderings::MonomialOrder;
use bela_polytools::options::PolyOpts;

use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::value::Value;

// One engine-owned schema for the runtime and value-only processors.
pub use bela_polytools::options_schema::Spec;
use bela_polytools::options_schema::{Kind, find, order};

/// A monomial order: one of SymPy's named orders, or a host key function.
#[derive(Clone)]
pub enum Order {
    Builtin(MonomialOrder),
    Host(Value),
}

/// A processed option value.
#[derive(Clone)]
enum Opt {
    /// The value `None` (an empty `extension`).
    None,
    Bool(bool),
    Gens(Vec<Expr>),
    Strs(Vec<String>),
    Order(Order),
    Domain(Dom),
    /// `extension=True`.
    ExtensionTrue,
    Extension(Vec<Value>),
    Modulus(Integer),
    /// `gen`, `symbols`: kept as given.
    Value(Value),
    Method(String),
}

pub fn option_error(msg: impl Into<String>) -> NativeError {
    NativeError::Core(Error::Polynomial(format!("OptionError: {}", msg.into())))
}

fn generators_error(msg: impl Into<String>) -> NativeError {
    NativeError::Core(Error::Polynomial(format!(
        "GeneratorsError: {}",
        msg.into()
    )))
}

/// `allowed_flags(args, flags)`: `FlagError` for a flag not in `flags`,
/// `OptionError` for an unknown option.
pub fn allowed_flags(args: &[(String, Value)], flags: &[&str]) -> Result<()> {
    for (k, _) in args {
        let Some(spec) = find(k) else {
            return Err(option_error(format!("'{k}' is not a valid option")));
        };
        if spec.flag && !flags.contains(&k.as_str()) {
            return Err(NativeError::Core(Error::Polynomial(format!(
                "FlagError: '{k}' flag is not allowed in this context"
            ))));
        }
    }
    Ok(())
}

/// Processed options (SymPy's `Options` dict, in insertion order).
#[derive(Clone)]
pub struct Options {
    items: Vec<(&'static str, Opt)>,
}

/// The text of a string value (a native one or a host `str`).
fn text(ctx: &Ctx<'_>, v: &Value) -> Option<String> {
    match v {
        Value::Str(s) => Some(s.to_string()),
        v => ctx.host.str_arg(v),
    }
}

/// `str(v)` of a value as SymPy formats it in a message.
fn show(ctx: &Ctx<'_>, v: &Value) -> Result<String> {
    if let Some(s) = text(ctx, v) {
        return Ok(s);
    }
    match v {
        Value::Expr(_) => ctx.host.to_str(v),
        Value::Foreign(_) => ctx.host.to_str(v),
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            ctx.host.to_str(v)
        }
        v => v.py_str(),
    }
}

/// Python's `v == n` for a small integer.
fn eq_int(ctx: &Ctx<'_>, v: &Value, n: i64) -> Result<bool> {
    Ok(match v {
        Value::Bool(b) => i64::from(*b) == n,
        Value::Int(i) => i.to_i64() == Some(n),
        Value::Float(x) => *x == n as f64,
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => i.to_i64() == Some(n),
            _ => false,
        },
        Value::Foreign(_) if n == 0 || n == 1 => ctx.host.eq_bool(v, n == 1)?,
        _ => false,
    })
}

/// The items of an iterable value (`list(v)`); None if not iterable.
fn items(ctx: &Ctx<'_>, v: &Value, sequence: bool) -> Result<Option<Vec<Value>>> {
    Ok(match v {
        Value::List(xs) | Value::Tuple(xs) => Some(xs.clone()),
        Value::Expr(e) if matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _)) => {
            Some(e.args().iter().cloned().map(Value::Expr).collect())
        }
        v if !sequence && text(ctx, v).is_some() => {
            let s = text(ctx, v).expect("a string");
            Some(s.chars().map(|c| Value::str(&c.to_string())).collect())
        }
        Value::Dict(kv) if !sequence => Some(kv.iter().map(|(k, _)| k.clone()).collect()),
        Value::Foreign(_) => ctx.host.iter_items(v, sequence)?,
        _ => None,
    })
}

impl Options {
    /// `build_options(gens, args)` (`Options(gens, args)`).
    pub fn build(ctx: &Ctx<'_>, gens: &[Value], args: &[(String, Value)]) -> Result<Options> {
        let mut args: Vec<(String, Value)> = args.to_vec();
        if !gens.is_empty() {
            if let Some((_, g)) = args.iter().find(|(k, _)| k == "gens")
                && ctx.truthy(g)?
            {
                return Err(option_error(
                    "both '*gens' and keyword argument 'gens' supplied",
                ));
            }
            let g = Value::Tuple(gens.to_vec());
            match args.iter_mut().find(|(k, _)| k == "gens") {
                Some(slot) => slot.1 = g,
                None => args.push(("gens".into(), g)),
            }
        }
        let mut o = Options { items: vec![] };
        for (k, v) in &args {
            let Some(spec) = find(k) else {
                return Err(option_error(format!("'{k}' is not a valid option")));
            };
            if !v.is_none() {
                let p = preprocess(ctx, spec, v)?;
                o.set(spec.name, p);
            }
        }
        for (name, _) in &o.items {
            let spec = find(name).expect("an option");
            for r in spec.requires {
                if o.is_none(r) {
                    return Err(option_error(format!(
                        "'{name}' option is only allowed together with '{r}'"
                    )));
                }
            }
            for e in spec.excludes {
                if !o.is_none(e) {
                    return Err(option_error(format!(
                        "'{name}' option is not allowed together with '{e}'"
                    )));
                }
            }
        }
        for name in order() {
            o.postprocess(ctx, name)?;
        }
        Ok(o)
    }

    fn get(&self, name: &str) -> Option<&Opt> {
        self.items.iter().find(|(k, _)| *k == name).map(|(_, v)| v)
    }

    fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// `self.get(name) is None`.
    fn is_none(&self, name: &str) -> bool {
        matches!(self.get(name), None | Some(Opt::None))
    }

    fn set(&mut self, name: &'static str, v: Opt) {
        match self.items.iter_mut().find(|(k, _)| *k == name) {
            Some(slot) => slot.1 = v,
            None => self.items.push((name, v)),
        }
    }

    fn postprocess(&mut self, ctx: &Ctx<'_>, name: &str) -> Result<()> {
        match name {
            "domain" => {
                if let (Some(Opt::Gens(gens)), Some(Opt::Domain(Dom::Poly(r) | Dom::Frac(r)))) =
                    (self.get("gens"), self.get("domain"))
                {
                    let syms: Vec<Expr> = r
                        .symbols
                        .iter()
                        .map(bela_polytools::bridge::gen_expr)
                        .collect();
                    if gens.iter().any(|g| syms.contains(g)) {
                        return Err(generators_error(
                            "ground domain and generators interfere together",
                        ));
                    }
                }
                let no_gens = match self.get("gens") {
                    Some(Opt::Gens(g)) => g.is_empty(),
                    _ => true,
                };
                if no_gens && matches!(self.get("domain"), Some(Opt::Domain(Dom::EX(_)))) {
                    return Err(generators_error(
                        "you have to provide generators because EX domain was requested",
                    ));
                }
            }
            "split" if self.has("split") => {
                return Err(NativeError::Core(Error::NotImplemented(
                    "'split' option is not implemented yet".into(),
                )));
            }
            "gaussian" if matches!(self.get("gaussian"), Some(Opt::Bool(true))) => {
                self.set("domain", Opt::Domain(Dom::QQ_I));
                self.postprocess(ctx, "extension")?;
            }
            "extension" => match self.get("extension").cloned() {
                Some(Opt::Extension(exts)) => {
                    if let Some(d) = ctx.host.algebraic_field(&exts)? {
                        self.set("domain", Opt::Domain(d));
                        return Ok(());
                    }
                    let exts = exts
                        .iter()
                        .map(|e| ctx.sympify_expr(e))
                        .collect::<Result<Vec<_>>>()?;
                    let k = ctx.core.nf_algebraic_field(&exts, None)?;
                    self.set("domain", Opt::Domain(Dom::Alg(k)));
                }
                Some(Opt::None) => {
                    return Err(NativeError::Core(Error::Type(
                        "sympy.polys.domains.rationalfield.RationalField.algebraic_field() \
                         argument after * must be an iterable, not NoneType"
                            .into(),
                    )));
                }
                _ => {}
            },
            "modulus" => {
                if let Some(Opt::Modulus(m)) = self.get("modulus") {
                    let symmetric = !matches!(self.get("symmetric"), Some(Opt::Bool(false)));
                    let ff = bela_polys::ff::FFDom::new(m.to_big(), symmetric);
                    self.set("domain", Opt::Domain(Dom::FF(Arc::new(ff))));
                }
            }
            "auto" if (self.has("domain") || self.has("field")) && !self.has("auto") => {
                self.set("auto", Opt::Bool(false));
            }
            _ => {}
        }
        Ok(())
    }

    /// A boolean option or flag, with its default (`opt.<name>`; None for
    /// SymPy's `None`).
    pub fn flag(&self, name: &str) -> Option<bool> {
        match self.get(name) {
            Some(Opt::Bool(b)) => Some(*b),
            _ => match name {
                "expand" | "strict" | "auto" => Some(true),
                "frac" | "formal" | "include" | "all" | "series" => Some(false),
                _ => None,
            },
        }
    }

    /// Whether option `name` was given (or set by processing).
    pub fn contains(&self, name: &str) -> bool {
        self.has(name)
    }

    /// `opt.polys` (None: not decided).
    pub fn polys(&self) -> Option<bool> {
        self.flag("polys")
    }

    /// `opt.auto`.
    pub fn auto(&self) -> bool {
        self.flag("auto").unwrap_or(true)
    }

    /// `opt.gens`.
    pub fn gens(&self) -> Vec<Expr> {
        match self.get("gens") {
            Some(Opt::Gens(g)) => g.clone(),
            _ => vec![],
        }
    }

    /// `opt.domain`.
    pub fn domain(&self) -> Option<Dom> {
        match self.get("domain") {
            Some(Opt::Domain(d)) => Some(d.clone()),
            _ => None,
        }
    }

    /// `opt.order` (`lex` by default).
    pub fn order(&self) -> Order {
        match self.get("order") {
            Some(Opt::Order(o)) => o.clone(),
            _ => Order::Builtin(MonomialOrder::Lex),
        }
    }

    /// `opt.method` (lower case).
    pub fn method(&self) -> Option<String> {
        match self.get("method") {
            Some(Opt::Method(m)) => Some(m.clone()),
            _ => None,
        }
    }

    /// `opt.gen` (`0` by default).
    pub fn gen_value(&self) -> Value {
        match self.get("gen") {
            Some(Opt::Value(v)) => v.clone(),
            _ => Value::int(0),
        }
    }

    /// After a poly was built: `opt.gens`, `opt.domain`, and `opt.polys`
    /// when it was unset.
    pub fn record(&mut self, gens: &[Expr], dom: &Dom, polys: bool) {
        self.set("gens", Opt::Gens(gens.to_vec()));
        self.set("domain", Opt::Domain(dom.clone()));
        if self.polys().is_none() {
            self.set("polys", Opt::Bool(polys));
        }
    }

    /// `opt.clone({name: value})` for a boolean option.
    pub fn with_flag(&self, name: &'static str, value: bool) -> Options {
        let mut o = self.clone();
        o.set(name, Opt::Bool(value));
        o
    }

    /// The engine's options of the constructors.
    pub fn poly_opts(&self) -> PolyOpts {
        let strs = |name| match self.get(name) {
            Some(Opt::Strs(s)) => s.clone(),
            _ => vec![],
        };
        PolyOpts {
            gens: self.gens(),
            domain: self.domain(),
            field: self.flag("field") == Some(true),
            composite: self.flag("composite"),
            extension: matches!(self.get("extension"), Some(Opt::ExtensionTrue)),
            greedy: self.flag("greedy"),
            expand: self.flag("expand") != Some(false),
            sort: strs("sort"),
            wrt: strs("wrt"),
            fraction: true,
        }
    }
}

/// `cls.preprocess(value)`.
fn preprocess(ctx: &Ctx<'_>, spec: &Spec, v: &Value) -> Result<Opt> {
    Ok(match spec.kind {
        Kind::Boolean => {
            for b in [true, false] {
                if matches!(v, Value::Bool(x) if *x == b) || eq_int(ctx, v, i64::from(b))? {
                    return Ok(Opt::Bool(b));
                }
            }
            return Err(option_error(format!(
                "'{}' must have a boolean value assigned, got {}",
                spec.name,
                show(ctx, v)?
            )));
        }
        Kind::Gens => Opt::Gens(gens(ctx, v)?),
        Kind::Wrt => {
            if match &(v) {
                Value::Expr(_) => true,
                Value::Payload(__n16_payload_0)
                    if crate::models::transport::POLY
                        .borrow(&__n16_payload_0)
                        .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
                {
                    let _ = crate::models::transport::POLY
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    true
                }
                _ => false,
            } {
                Opt::Strs(vec![show(ctx, v)?])
            } else if let Some(s) = text(ctx, v) {
                let s = s.trim();
                if s.ends_with(',') {
                    return Err(option_error("Bad input: missing parameter."));
                }
                if s.is_empty() {
                    Opt::Strs(vec![])
                } else {
                    Opt::Strs(wrt_split(s))
                }
            } else if let Some(xs) = items(ctx, v, true)? {
                Opt::Strs(xs.iter().map(|x| show(ctx, x)).collect::<Result<_>>()?)
            } else {
                return Err(option_error("invalid argument for 'wrt' option"));
            }
        }
        Kind::Sort => {
            if let Some(s) = text(ctx, v) {
                Opt::Strs(s.split('>').map(|p| p.trim().to_string()).collect())
            } else if let Some(xs) = items(ctx, v, true)? {
                Opt::Strs(xs.iter().map(|x| show(ctx, x)).collect::<Result<_>>()?)
            } else {
                return Err(option_error("invalid argument for 'sort' option"));
            }
        }
        Kind::Order => Opt::Order(monomial_key(ctx, v)?),
        Kind::Domain => {
            if let Some(d) = ctx.domain(v)? {
                Opt::Domain(d)
            } else if let Some(s) = text(ctx, v) {
                Opt::Domain(bela_polytools::options::domain_from_name(ctx.core, &s)?)
            } else {
                return Err(option_error(format!(
                    "expected a valid domain specification, got {}",
                    show(ctx, v)?
                )));
            }
        }
        Kind::Extension => {
            if eq_int(ctx, v, 1)? {
                Opt::ExtensionTrue
            } else if eq_int(ctx, v, 0)? {
                return Err(option_error(
                    "'False' is an invalid argument for 'extension'",
                ));
            } else {
                match items(ctx, v, false)? {
                    None => Opt::Extension(vec![v.clone()]),
                    Some(xs) if xs.is_empty() => Opt::None,
                    Some(xs) => {
                        let mut set: Vec<Value> = vec![];
                        for x in xs {
                            let dup = set.iter().any(|y| match (x.as_expr(), y.as_expr()) {
                                (Some(a), Some(b)) => a == b,
                                _ => ctx.host.same_object(&x, y),
                            });
                            if !dup {
                                set.push(x);
                            }
                        }
                        Opt::Extension(set)
                    }
                }
            }
        }
        Kind::Modulus => {
            let m = ctx.sympify_expr(v)?;
            match m.as_number() {
                Some(Number::Integer(i)) if i.to_big() > 0.into() => Opt::Modulus(i.clone()),
                _ => {
                    return Err(option_error(format!(
                        "'modulus' must a positive integer, got {}",
                        bela_core::display::to_str_checked(&m)?
                    )));
                }
            }
        }
        Kind::Gen => match v {
            Value::Expr(_) => Opt::Value(v.clone()),
            Value::Int(_) => Opt::Value(v.clone()),
            Value::Bool(_) => Opt::Value(v.clone()),
            Value::Payload(__n16_payload_0)
                if crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Opt::Value(v.clone())
            }
            _ => return Err(option_error("invalid argument for 'gen' option")),
        },
        Kind::Symbols => match items(ctx, v, false)? {
            Some(_) => Opt::Value(v.clone()),
            None if matches!(v, Value::Iter(_)) => Opt::Value(v.clone()),
            None => {
                return Err(option_error(format!(
                    "expected an iterator or iterable container, got {}",
                    show(ctx, v)?
                )));
            }
        },
        Kind::Method => match text(ctx, v) {
            Some(s) => Opt::Method(s.to_lowercase()),
            None => {
                return Err(option_error(format!(
                    "expected a string, got {}",
                    show(ctx, v)?
                )));
            }
        },
    })
}

/// `Gens.preprocess(gens)`.
fn gens(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    let (mut raw, mut text_of) = match v {
        Value::Expr(_) => (vec![v.clone()], Container::Tuple),
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            (vec![v.clone()], Container::Tuple)
        }
        v => match items(ctx, v, false)? {
            Some(xs) => (xs, Container::of(v)),
            None => {
                return Err(NativeError::Core(Error::Type(format!(
                    "object of type '{}' has no len()",
                    ctx.host.type_name(v)
                ))));
            }
        },
    };
    if raw.len() == 1
        && let Some(inner) = items(ctx, &raw[0], true)?
    {
        text_of = Container::of(&raw[0]);
        raw = inner;
    }
    if raw.len() == 1 && raw[0].is_none() {
        return Ok(vec![]);
    }
    let exprs = raw
        .iter()
        .map(|g| ctx.sympify_expr(g))
        .collect::<Result<Vec<_>>>()?;
    let text = |exprs: &[Expr]| -> Result<String> {
        let names = exprs
            .iter()
            .map(bela_core::display::to_str_checked)
            .collect::<bela_core::Result<Vec<_>>>()?;
        Ok(text_of.format(&names))
    };
    for (i, g) in exprs.iter().enumerate() {
        if exprs[..i].contains(g) {
            return Err(generators_error(format!(
                "duplicated generators: {}",
                text(&exprs)?
            )));
        }
    }
    if exprs.iter().any(|g| !bela_core::assume::commutes(g)) {
        return Err(generators_error(format!(
            "non-commutative generators: {}",
            text(&exprs)?
        )));
    }
    Ok(exprs)
}

/// How a container prints (`str(gens)`).
#[derive(Clone, Copy)]
enum Container {
    Tuple,
    List,
}

impl Container {
    fn of(v: &Value) -> Container {
        match v {
            Value::List(_) => Container::List,
            _ => Container::Tuple,
        }
    }

    fn format(self, names: &[String]) -> String {
        match (self, names.len()) {
            (Container::List, _) => format!("[{}]", names.join(", ")),
            (Container::Tuple, 1) => format!("({},)", names[0]),
            (Container::Tuple, _) => format!("({})", names.join(", ")),
        }
    }
}

/// `re.split(r"\s*,\s*|\s+", s)`.
fn wrt_split(s: &str) -> Vec<String> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut cur = String::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() || c == ',' {
            let mut j = i;
            while j < cs.len() && cs[j].is_whitespace() {
                j += 1;
            }
            if j < cs.len() && cs[j] == ',' {
                j += 1;
                while j < cs.len() && cs[j].is_whitespace() {
                    j += 1;
                }
            }
            out.push(std::mem::take(&mut cur));
            i = j;
        } else {
            cur.push(c);
            i += 1;
        }
    }
    out.push(cur);
    out
}

/// `monomial_key(order)`.
pub fn monomial_key(ctx: &Ctx<'_>, v: &Value) -> Result<Order> {
    let name = match v {
        v if text(ctx, v).is_some() => text(ctx, v),
        Value::Expr(e) if matches!(e.node(), Node::Symbol(_)) => {
            Some(bela_core::display::to_str_checked(e)?)
        }
        _ => None,
    };
    if let Some(n) = name {
        return MonomialOrder::from_name(&n)
            .map(Order::Builtin)
            .ok_or_else(|| {
                NativeError::Core(Error::InvalidArgument(format!(
                    "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got '{n}'"
                )))
            });
    }
    match v {
        Value::Foreign(_) | Value::Builtin(_) => Ok(Order::Host(v.clone())),
        v => Err(NativeError::Core(Error::InvalidArgument(format!(
            "monomial ordering specification must be a string or a callable, got {}",
            show(ctx, v)?
        )))),
    }
}

/// `DomainOpt.preprocess(domain)`: a domain object (or one with
/// `to_domain()`), or a domain named by a string; else `OptionError`.
pub fn domain_opt(ctx: &Ctx<'_>, v: &Value) -> Result<Dom> {
    let spec = find("domain").expect("the domain option");
    match preprocess(ctx, spec, v)? {
        Opt::Domain(d) => Ok(d),
        _ => unreachable!("the domain option preprocesses to a domain"),
    }
}
