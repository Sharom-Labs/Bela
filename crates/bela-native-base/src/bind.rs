//! Python's call binding over a descriptor, shared by both adapters.
//!
//! An adapter hands over the positional values and the keyword names and
//! values of a call; [`bind`] assigns them to the parameters exactly as
//! CPython binds a call of a `def` with the same signature, and fails
//! with the `TypeError` messages PyO3 and CPython give (`limit() missing 1
//! required positional argument: 'z0'`). Defaults are not materialized
//! here: [`Args::value`] reads a slot or its default lazily.

use bela_core::{Error, Expr, Integer};

use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Kind, Op, Ty};
use crate::value::Value;

/// A borrowed codec may read a single supplied argument without building
/// owned slots. Trailing parameters must have literal defaults, which the
/// codec reads from the descriptor. All other shapes use the normal binder.
pub fn single_argument_slot(op: &Op, positional: usize, keywords: &[&str]) -> Option<usize> {
    let (parameter, defaults) = op.params.split_first()?;
    if defaults
        .iter()
        .any(|p| p.default.is_none() || !matches!(p.kind, Kind::Positional | Kind::KeywordOnly))
    {
        return None;
    }
    if !matches!(parameter.kind, Kind::Positional | Kind::PositionalOnly) {
        return None;
    }
    match (positional, keywords) {
        (1, []) => Some(0),
        (0, [name]) if parameter.kind == Kind::Positional && *name == parameter.name => Some(0),
        _ => None,
    }
}

/// Whether these positional arguments fully supply a required positional-only
/// shape (possibly followed by `**kwargs`). Borrowed codecs use the same
/// descriptor policy as the binder; every other call falls back to binding.
pub fn required_positional_arity(op: &Op, positional: usize) -> bool {
    positional == op.shape.npos
        && op.params.iter().all(|p| {
            p.kind == Kind::VarKwargs
                || (matches!(p.kind, Kind::Positional | Kind::PositionalOnly)
                    && p.default.is_none())
        })
}

/// Omitted literal parameters of a valid positional call. A borrowed record
/// codec reads these defaults from the descriptor; other shapes use binding.
pub fn positional_defaults(op: &Op, positional: usize) -> Option<&[crate::op::Param]> {
    if positional > op.shape.npos
        || op.params[..positional]
            .iter()
            .any(|p| !matches!(p.kind, Kind::Positional | Kind::PositionalOnly))
    {
        return None;
    }
    let omitted = op.params.get(positional..)?;
    omitted
        .iter()
        .all(|p| p.default.is_some() && matches!(p.kind, Kind::Positional | Kind::KeywordOnly))
        .then_some(omitted)
}

/// The most named parameters an operation has. PH6 constructors include
/// Linearizer's 18 parameters; large signatures already use heap slots.
pub const MAX_PARAMS: usize = 32;

/// Named parameters bound without allocating (most operations have at most
/// this many; [`Args`] stays small, so moving it is cheap).
const INLINE: usize = 4;

/// One slot per named parameter: inline for small signatures.
enum Slots {
    Inline([Option<Value>; INLINE]),
    Heap(Box<[Option<Value>]>),
}

impl Slots {
    fn new(n: usize) -> Slots {
        if n <= INLINE {
            Slots::Inline(Default::default())
        } else {
            Slots::Heap((0..n).map(|_| None).collect())
        }
    }
}

impl std::ops::Deref for Slots {
    type Target = [Option<Value>];
    #[inline(always)]
    fn deref(&self) -> &[Option<Value>] {
        match self {
            Slots::Inline(s) => s,
            Slots::Heap(s) => s,
        }
    }
}

impl std::ops::DerefMut for Slots {
    fn deref_mut(&mut self) -> &mut [Option<Value>] {
        match self {
            Slots::Inline(s) => s,
            Slots::Heap(s) => s,
        }
    }
}

/// Bound arguments: one slot per named parameter, plus `*args` and
/// `**kwargs` in call order.
pub struct Args {
    pub op: &'static Op,
    slots: Slots,
    pub varargs: Vec<Value>,
    pub varkw: Vec<(String, Value)>,
}

impl Args {
    /// Mechanical value projection of an already-bound call. Keep omitted
    /// slots, the operation and keyword order; do not bind or evaluate defaults
    /// a second time when a codec prepares an immutable computation snapshot.
    pub fn try_map_values(&self, mut project: impl FnMut(&Value) -> Result<Value>) -> Result<Self> {
        let mut slots = Slots::new(self.op.params.len());
        for (index, value) in self.slots.iter().enumerate() {
            slots[index] = value.as_ref().map(&mut project).transpose()?;
        }
        let varargs = self
            .varargs
            .iter()
            .map(&mut project)
            .collect::<Result<Vec<_>>>()?;
        let varkw = self
            .varkw
            .iter()
            .map(|(name, value)| Ok((name.clone(), project(value)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            op: self.op,
            slots,
            varargs,
            varkw,
        })
    }

    pub fn with_receiver(&self, receiver: Value) -> Self {
        let mut slots = Slots::new(self.op.params.len());
        for (index, value) in self.slots.iter().enumerate() {
            slots[index] = value.clone();
        }
        slots[0] = Some(receiver);
        Self {
            op: self.op,
            slots,
            varargs: self.varargs.clone(),
            varkw: self.varkw.clone(),
        }
    }
}

fn with_hint(op: &Op, mut message: String) -> String {
    if let Some(hint) = op.missing_argument_hint {
        message.push_str("; ");
        message.push_str(hint);
    }
    message
}

fn type_error(msg: String) -> NativeError {
    NativeError::Core(Error::Type(msg))
}

/// `'a'`, `'a' and 'b'`, `'a', 'b', and 'c'` (CPython's list of names).
fn names(ns: &[&str]) -> String {
    let quoted: Vec<String> = ns.iter().map(|n| format!("'{n}'")).collect();
    match quoted.len() {
        0 => String::new(),
        1 => quoted[0].clone(),
        2 => format!("{} and {}", quoted[0], quoted[1]),
        n => format!("{}, and {}", quoted[..n - 1].join(", "), quoted[n - 1]),
    }
}

/// Bind a call of `op`: `positional` (the receiver first, for a method)
/// and `keywords` in call order. Keyword names are borrowed (an adapter
/// passes its host's strings); only `**kwargs` entries are copied.
pub fn bind<K: AsRef<str> + Into<String>>(
    op: &'static Op,
    positional: Vec<Value>,
    keywords: impl IntoIterator<Item = (K, Value)>,
) -> Result<Args> {
    bind_as(op, None, positional, keywords)
}

/// [`bind`] reporting argument errors under `display_name`, the name the
/// caller used: a native `Function` value's `__name__` (`ln`, where the
/// operation is `native.ln`), so the names of legacy diagnostics stay put.
pub fn bind_named<K: AsRef<str> + Into<String>>(
    op: &'static Op,
    display_name: &str,
    positional: Vec<Value>,
    keywords: impl IntoIterator<Item = (K, Value)>,
) -> Result<Args> {
    bind_as(op, Some(display_name), positional, keywords)
}

/// Use a public boundary's diagnostic spelling without changing the operation
/// identity, argument handling, or the binding policy of the descriptor.
pub fn bind_as<K: AsRef<str> + Into<String>>(
    op: &'static Op,
    display_name: Option<&str>,
    positional: Vec<Value>,
    keywords: impl IntoIterator<Item = (K, Value)>,
) -> Result<Args> {
    let n = positional.len();
    let mut it = positional.into_iter();
    bind_with_name(
        op,
        display_name,
        n,
        |_| Ok(it.next().expect("n values")),
        keywords,
    )
}

/// [`bind`] with the `n` positional values produced in order by `get`
/// (an adapter converts its host's arguments straight into the slots, so
/// a call allocates no argument vector).
pub fn bind_with<K: AsRef<str> + Into<String>>(
    op: &'static Op,
    n: usize,
    get: impl FnMut(usize) -> Result<Value>,
    keywords: impl IntoIterator<Item = (K, Value)>,
) -> Result<Args> {
    bind_with_name(op, None, n, get, keywords)
}

fn bind_with_name<K: AsRef<str> + Into<String>>(
    op: &'static Op,
    display_name: Option<&str>,
    n: usize,
    mut get: impl FnMut(usize) -> Result<Value>,
    keywords: impl IntoIterator<Item = (K, Value)>,
) -> Result<Args> {
    let params = op.params;
    assert!(
        params.len() <= MAX_PARAMS,
        "raise MAX_PARAMS for {}",
        op.name
    );
    let fname = display_name
        .or(op.bind_policy.diagnostic_name)
        .unwrap_or(op.name);
    let crate::op::Shape {
        npos: npos_params,
        var_pos,
        var_kw,
    } = op.shape;
    let mut keywords = keywords.into_iter().peekable();
    // All supplied arguments go straight to named slots. A suffix consisting
    // only of defaults or variadics needs no missing-argument diagnostics.
    // Keep rejected shapes on the ordinary path (including conversion order).
    if !op.object_slot
        && n <= npos_params
        && keywords.size_hint().1 == Some(0)
        && params[n..]
            .iter()
            .all(|p| p.default.is_some() || matches!(p.kind, Kind::VarArgs | Kind::VarKwargs))
    {
        let mut slots = Slots::new(params.len());
        for (i, slot) in slots[..n].iter_mut().enumerate() {
            *slot = Some(get(i)?);
        }
        return Ok(Args {
            op,
            slots,
            varargs: Vec::new(),
            varkw: Vec::new(),
        });
    }
    if op.object_slot {
        let name = op.name.rsplit('.').next().unwrap();
        if n == 0 {
            return Err(type_error(format!(
                "descriptor '{name}' of 'object' object needs an argument"
            )));
        }
        if keywords.peek().is_some() {
            return Err(type_error(format!(
                "wrapper {name}() takes no keyword arguments"
            )));
        }
        if n != npos_params {
            return Err(type_error(format!(
                "expected {} argument, got {}",
                npos_params - 1,
                n - 1
            )));
        }
    }
    // CPython diagnoses all positional-only keyword conflicts together, even
    // when an unrelated unexpected keyword occurs first. With **kwargs those
    // spellings belong to the option bag instead.
    let (checked, rest) = if var_kw.is_none()
        && params.iter().any(|p| p.kind == Kind::PositionalOnly)
    {
        let keywords: Vec<_> = keywords.collect();
        let conflicts: Vec<_> = params
            .iter()
            .filter(|p| {
                p.kind == Kind::PositionalOnly && keywords.iter().any(|(k, _)| k.as_ref() == p.name)
            })
            .map(|p| p.name)
            .collect();
        if !conflicts.is_empty() {
            return Err(type_error(format!(
                "{fname}() got some positional-only arguments passed as keyword arguments: '{}'",
                conflicts.join(", ")
            )));
        }
        (keywords.into_iter(), None)
    } else {
        (Vec::new().into_iter(), Some(keywords))
    };
    let keywords = checked.chain(rest.into_iter().flatten());
    let mut slots = Slots::new(params.len());
    let mut varargs = Vec::new();
    let given = n;
    if given > npos_params && var_pos.is_none() {
        let required = params[..npos_params]
            .iter()
            .filter(|p| p.default.is_none())
            .count();
        let takes = if required == npos_params {
            let s = if npos_params == 1 { "" } else { "s" };
            format!("{npos_params} positional argument{s}")
        } else {
            format!("from {required} to {npos_params} positional arguments")
        };
        let was = if given == 1 { "was" } else { "were" };
        let mut message = format!("{fname}() takes {takes} but {given} {was} given");
        if let Some(hint) = op.positional_overflow_hint {
            // A `{}` hint names the first surplus argument when it is an
            // integer ("did you mean digits=30?"); otherwise "use <hint>".
            if hint.contains("{names}") {
                // Repeat the caller's own names as the one collection the
                // parameter takes: `x.simplify("trig", "logs")` suggests
                // `e.simplify(["trig", "logs"])`.
                let values = (0..given).map(&mut get).collect::<Vec<_>>();
                let names = values
                    .iter()
                    .skip(1)
                    .map(|v| match v {
                        Ok(Value::Str(s)) => Some(format!("{s:?}")),
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>()
                    .map_or_else(|| r#""trig", "powers""#.to_owned(), |n| n.join(", "));
                message.push_str("; use ");
                message.push_str(&hint.replace("{names}", &names));
            } else if hint.contains("{}") {
                // Adapters may produce values in order only; nothing has been
                // consumed yet, and this call fails anyway.
                let surplus = (0..=npos_params).map(&mut get).last();
                let shown = match surplus {
                    Some(Ok(Value::Int(n))) => n.to_string(),
                    _ => "n".to_owned(),
                };
                message.push_str("; ");
                message.push_str(&hint.replace("{}", &shown));
            } else {
                message.push_str("; use ");
                message.push_str(hint);
            }
        }
        return Err(type_error(message));
    }
    for (i, slot) in slots.iter_mut().enumerate().take(given.min(npos_params)) {
        *slot = Some(get(i)?);
    }
    for i in npos_params..given {
        varargs.push(get(i)?);
    }
    let mut varkw = Vec::new();
    for (key, v) in keywords {
        let k = key.as_ref();
        let at = params
            .iter()
            .position(|p| p.name == k && matches!(p.kind, Kind::Positional | Kind::KeywordOnly));
        match at {
            Some(i) if slots[i].is_some() => {
                return Err(type_error(format!(
                    "{fname}() got multiple values for argument '{k}'"
                )));
            }
            Some(i) => slots[i] = Some(v),
            None if var_kw.is_some() => {
                if varkw.iter().any(|(n, _): &(String, Value)| *n == k) {
                    return Err(type_error(format!(
                        "{fname}() got multiple values for keyword argument '{k}'"
                    )));
                }
                varkw.push((key.into(), v));
            }
            None => {
                return Err(type_error(format!(
                    "{fname}() got an unexpected keyword argument '{k}'"
                )));
            }
        }
    }
    // The common case (nothing missing) allocates and formats nothing.
    let complete = params.iter().zip(slots.iter()).all(|(p, s)| {
        s.is_some()
            || p.default.is_some()
            || !matches!(
                p.kind,
                Kind::Positional | Kind::PositionalOnly | Kind::KeywordOnly
            )
    });
    if complete {
        return Ok(Args {
            op,
            slots,
            varargs,
            varkw,
        });
    }
    let missing: Vec<&str> = params[..npos_params]
        .iter()
        .zip(slots.iter())
        .filter(|(p, s)| p.default.is_none() && s.is_none())
        .map(|(p, _)| p.name)
        .collect();
    if !missing.is_empty() {
        let s = if missing.len() == 1 { "" } else { "s" };
        return Err(type_error(with_hint(
            op,
            format!(
                "{fname}() missing {} required positional argument{s}: {}",
                missing.len(),
                names(&missing)
            ),
        )));
    }
    let missing_kw: Vec<&str> = params
        .iter()
        .zip(slots.iter())
        .filter(|(p, s)| p.kind == Kind::KeywordOnly && p.default.is_none() && s.is_none())
        .map(|(p, _)| p.name)
        .collect();
    if !missing_kw.is_empty() {
        let s = if missing_kw.len() == 1 { "" } else { "s" };
        return Err(type_error(with_hint(
            op,
            format!(
                "{fname}() missing {} required keyword argument{s}: {}",
                missing_kw.len(),
                names(&missing_kw)
            ),
        )));
    }
    Ok(Args {
        op,
        slots,
        varargs,
        varkw,
    })
}

impl Args {
    /// No opaque host argument, including inside native containers.
    pub fn native_only(&self) -> bool {
        fn native(value: &Value) -> bool {
            match value {
                Value::Foreign(_) => false,
                Value::Payload(payload) => (payload.descriptor().spec().runtime_free)(payload),
                Value::Shared(object) => object
                    .owner_facts()
                    .is_none_or(|facts| (facts.runtime_free)(object)),
                Value::List(v) | Value::Tuple(v) | Value::Set(v) | Value::FrozenSet(v) => {
                    v.iter().all(native)
                }
                Value::Dict(v) => v.iter().all(|(k, v)| native(k) && native(v)),
                _ => true,
            }
        }
        self.slots.iter().flatten().all(native)
            && self.varargs.iter().all(native)
            && self.varkw.iter().all(|(_, v)| native(v))
    }

    /// Whether parameter `i` was given (not defaulted).
    #[inline(always)]
    pub fn given(&self, i: usize) -> Option<&Value> {
        self.slots[i].as_ref()
    }

    /// Parameter `i`: as given, or its default.
    #[inline]
    pub fn value(&self, i: usize) -> Value {
        match &self.slots[i] {
            Some(v) => v.clone(),
            None => self.op.params[i].default.map_or(Value::None, |d| d.value()),
        }
    }

    /// Parameter `i` as an expression, converted per its type: SymPy's
    /// `sympify` for [`Ty::Expr`], the strict conversion for the others.
    pub fn expr(&self, ctx: &Ctx<'_>, i: usize) -> Result<Expr> {
        if let Some(Value::Expr(e)) = &self.slots[i] {
            return Ok(e.clone());
        }
        let v = self.value(i);
        match self.op.params[i].ty {
            Ty::Expr => ctx.sympify_expr(&v),
            _ => ctx.convert(&v),
        }
    }

    /// Parameter `i` by the strict conversion (SymPy's `_sympify`), an
    /// expression value read without copying the value.
    pub fn basic(&self, ctx: &Ctx<'_>, i: usize) -> Result<Expr> {
        if let Some(Value::Expr(e)) = &self.slots[i] {
            return Ok(e.clone());
        }
        ctx.convert(&self.value(i))
    }

    /// Parameter `i` as an expression, or None for Python's `None`.
    pub fn opt_expr(&self, ctx: &Ctx<'_>, i: usize) -> Result<Option<Expr>> {
        if self.value(i).is_none() {
            return Ok(None);
        }
        self.expr(ctx, i).map(Some)
    }

    /// Parameter `i` by its truth.
    pub fn truthy(&self, ctx: &Ctx<'_>, i: usize) -> Result<bool> {
        ctx.truthy(&self.value(i))
    }

    /// Parameter `i` as a machine integer (Python's `__index__`).
    pub fn int(&self, ctx: &Ctx<'_>, i: usize) -> Result<i64> {
        let v = self.value(i);
        ctx.index(&v, self.op.params[i].name)
    }

    /// Parameter `i` as a Python integer of any size.
    pub fn integer(&self, ctx: &Ctx<'_>, i: usize) -> Result<Integer> {
        match self.value(i) {
            Value::Int(n) => Ok(n),
            v => ctx.index(&v, self.op.params[i].name).map(Integer::from),
        }
    }

    /// `*args` converted per their declared type.
    pub fn varargs_exprs(&self, ctx: &Ctx<'_>) -> Result<Vec<Expr>> {
        let ty = self
            .op
            .params
            .iter()
            .find(|p| p.kind == Kind::VarArgs)
            .map_or(Ty::Any, |p| p.ty);
        self.varargs
            .iter()
            .map(|v| match v {
                Value::Expr(e) => Ok(e.clone()),
                v if ty == Ty::Expr => ctx.sympify_expr(v),
                v => ctx.convert(v),
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "bind/borrowed_arity_tests.rs"]
mod borrowed_arity_tests;

pub mod floats;

pub fn run_op(
    ctx: &Ctx<'_>,
    op: &'static Op,
    positional: Vec<Value>,
    keywords: Vec<(&str, Value)>,
) -> Result<Value> {
    let a = crate::bind::bind(op, positional, keywords)?;
    op.run(ctx, &a)
}

pub fn call_method(
    ctx: &Ctx<'_>,
    op: &'static Op,
    recv: Value,
    args: Vec<Value>,
    keywords: Vec<(&str, Value)>,
) -> Result<Value> {
    let name = op.short_name();
    if !crate::owner::native_result(&recv) && ctx.host.overrides(&recv, name) {
        let kw = keywords
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        return ctx.host.call_method(&recv, name, args, kw);
    }
    let mut pos = vec![recv];
    pos.extend(args);
    run_op(ctx, op, pos, keywords)
}
