//! The native `Function` as an engine object (native API design,
//! "Functions"): one value for declared functions, built-ins, formula
//! functions and built-ins with options fixed by `with_options`. Declared,
//! engine-defined and formula functions are function heads
//! ([`Value::Function`]); a built-in operation, with or without fixed
//! options, is an [`OperationFunction`] payload, which becomes a head by
//! applying it to bound symbols. Both adapters reach every `Function`
//! method (calling, `with_options`, `derivative`, `domain`) through these,
//! so Python and C agree; the Python class is a view of the value.

use std::sync::{Arc, OnceLock};

use bela_core::function::FunctionHead;
use bela_core::raw::FunctionRef;
use bela_core::{Error, Expr, Node};

use crate::bind::bind_named;
use crate::context::Ctx;
use crate::convention::{call_keywords, merge_options, short_name};
use crate::error::Result;
use crate::op::{Kind, Op};
use crate::payload::{
    Attempt, CompareOp, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags,
    ValueProtocols,
};
use crate::value::Value;

/// The C value kind of a `Function` (`BELA_VAL_FUNCTION`), shared with
/// function heads.
pub const C_KIND: u32 = 184;

/// A built-in operation as a `Function`, with the keyword options fixed by
/// `with_options` (in order; conventions in their canonical spelling).
pub struct OperationFunction {
    pub op: &'static Op,
    pub options: Vec<(String, Value)>,
    /// The function head it computes, made on first use.
    head: OnceLock<std::result::Result<FunctionRef, String>>,
}

impl std::fmt::Debug for OperationFunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OperationFunction")
            .field("op", &self.op.name)
            .field("options", &self.options.len())
            .finish()
    }
}

fn operation_of(p: &Payload) -> &OperationFunction {
    OPERATION.borrow(p).expect("Function descriptor")
}

/// `name` or `name.with_options(key=value, ...)`.
fn render(p: &Payload) -> Result<String> {
    let f = operation_of(p);
    let name = short_name(f.op);
    if f.options.is_empty() {
        return Ok(name.to_owned());
    }
    let options = f
        .options
        .iter()
        .map(|(key, value)| Ok(format!("{key}={}", value.py_repr()?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(format!("{name}.with_options({})", options.join(", ")))
}

fn compare(p: &Payload, c: &Ctx<'_>, other: &Value, op: CompareOp) -> Result<Attempt<Value>> {
    let same = match op {
        CompareOp::Eq | CompareOp::Ne => equal(c, &Value::Payload(p.clone()), other)?,
        _ => return Ok(Attempt::Declined),
    };
    Ok(Attempt::Handled(Value::Bool(same == (op == CompareOp::Eq))))
}

fn hash(p: &Payload, c: &Ctx<'_>) -> Result<i64> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    match reference(c, &Value::Payload(p.clone())) {
        Ok(Some(f)) => f.hash(&mut h),
        _ => render(p)?.hash(&mut h),
    }
    Ok(h.finish() as i64)
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "Function",
    class: |_| None,
    identity: |p| Some(operation_of(p) as *const OperationFunction as usize),
    c_kind: |_| C_KIND,
    render: |p, _, _| render(p),
    to_expr: |p, c| {
        Ok(reference(c, &Value::Payload(p.clone()))?
            .map(|f| bela_core::raw::function_class(c.core, &f)))
    },
    truth: Some(|_, _| Ok(true)),
    hash: Some(hash),
    compare: Some(compare),
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static OPERATION: PayloadType<OperationFunction> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.Function",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: |p, _: Render| render(p),
    debug: |p, f| std::fmt::Debug::fmt(operation_of(p), f),
    legacy_expr: |_| None,
    legacy_truth: Some(|_| Ok(true)),
    context: |_, _| Ok(()),
    runtime_free: |p| {
        operation_of(p)
            .options
            .iter()
            .all(|(_, v)| !matches!(v, Value::Foreign(_)))
    },
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("Function"),
});

fn operation_value(op: &'static Op, options: Vec<(String, Value)>) -> Value {
    OPERATION.value(Arc::new(OperationFunction {
        op,
        options,
        head: OnceLock::new(),
    }))
}

/// The `Function` of a built-in operation (`native.sin`), no options fixed.
pub fn operation(op: &'static Op) -> Value {
    operation_value(op, Vec::new())
}

/// The operation and fixed options of a built-in `Function` value.
pub fn as_operation(v: &Value) -> Option<(&'static Op, &[(String, Value)])> {
    OPERATION.get(v).map(|f| (f.op, &f.options[..]))
}

/// Whether `v` is a native `Function` value.
pub fn is_function(v: &Value) -> bool {
    matches!(v, Value::Function(_)) || OPERATION.get(v).is_some()
}

/// The function head a `Function` value computes: itself for a head, the
/// operation applied to bound symbols for a built-in. `None` for a value
/// that is not a function.
pub fn reference(c: &Ctx<'_>, v: &Value) -> Result<Option<FunctionRef>> {
    if let Value::Function(f) = v {
        return Ok(Some(f.clone()));
    }
    if let Some(f) = OPERATION.get(v) {
        let made = f
            .head
            .get_or_init(|| of_operation(c, f.op, &f.options).map_err(|e| e.to_string()));
        return match made {
            Ok(head) => Ok(Some(head.clone())),
            Err(message) => Err(Error::Type(message.clone()).into()),
        };
    }
    c.host.function_reference(v)
}

/// [`reference`], raising `TypeError` for a value that is not a function.
pub fn require(c: &Ctx<'_>, v: &Value) -> Result<FunctionRef> {
    reference(c, v)?.ok_or_else(|| Error::Type("expected a native Function".into()).into())
}

/// The name a `Function` value shows (`sin`, `f`, `t ↦ t**2`).
pub fn name(c: &Ctx<'_>, v: &Value) -> Result<String> {
    if let Some(f) = OPERATION.get(v) {
        return Ok(short_name(f.op).to_owned());
    }
    Ok(reference_name(&require(c, v)?).to_owned())
}

/// Native spelling of an engine function value, independent of its adapter.
pub fn reference_name(f: &FunctionRef) -> &str {
    match f {
        FunctionRef::Builtin(bela_core::Func::Log) => "ln",
        FunctionRef::Builtin(builtin) => {
            bela_core::native_names::function(*builtin).map_or(f.name(), |(name, _)| name)
        }
        FunctionRef::Head(_) => f.name(),
    }
}

/// Whether two `Function` values are the same function: the same operation
/// with the same fixed options, or the same function head.
pub fn equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    if let (Some(x), Some(y)) = (OPERATION.get(a), OPERATION.get(b))
        && std::ptr::eq(x.op, y.op)
        && x.options.len() == y.options.len()
        && x.options
            .iter()
            .zip(&y.options)
            .all(|((k, v), (l, w))| k == l && same_option_value(v, w))
    {
        return Ok(true);
    }
    if !is_function(a) || !is_function(b) {
        return Ok(false);
    }
    match (reference(c, a), reference(c, b)) {
        (Ok(Some(x)), Ok(Some(y))) => Ok(x == y),
        _ => Ok(false),
    }
}

/// Whether two fixed option values are the same engine value (conventions
/// are stored canonically by `merge_options`).
fn same_option_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Expr(x), Value::Expr(y)) => x == y,
        (Value::None, Value::None) => true,
        _ => false,
    }
}

/// `f.with_options(**given)`: a built-in with these options fixed (calling
/// it again replaces an option). A function head has no options: with none
/// given it is returned unchanged, otherwise this raises.
///
/// The receiver may also be a built-in's native name (`"heaviside"`), so a
/// host without the built-in `Function` objects (C) can make one.
pub fn with_options(c: &Ctx<'_>, f: &Value, given: Vec<(String, Value)>) -> Result<Value> {
    if let Value::Str(name) = f {
        let qualified = format!("native.{}", name.strip_prefix("native.").unwrap_or(name));
        let op = crate::ops::find(&qualified)
            .filter(|op| of_operation_arity(op) > 0)
            .ok_or_else(|| Error::InvalidArgument(format!("no native function named '{name}'")))?;
        return with_options(c, &operation(op), given);
    }
    if let Some(operation) = OPERATION.get(f) {
        let names: Vec<String> = given.iter().map(|(k, _)| k.clone()).collect();
        let merged = merge_options(c, operation.op, &operation.options, given)?;
        let value = operation_value(operation.op, merged);
        check_options(c, &value, &names)?;
        return Ok(value);
    }
    let head = require(c, f)?;
    if given.is_empty() {
        return Ok(Value::Function(head));
    }
    let name = head.name();
    Err(Error::Type(format!(
        "{name}.with_options(): {name} has no keyword options"
    ))
    .into())
}

/// Reject an option value the operation refuses now, not at the first
/// call: making the function's formula runs the operation with the options
/// on symbols, and an error that names one of the options just `given` is
/// about its value (`sinc.with_options(normalized="yes")`). Other failures
/// (a formula that needs a number, or a required option still open) wait
/// for a call, which reports them in context.
fn check_options(c: &Ctx<'_>, value: &Value, given: &[String]) -> Result<()> {
    match reference(c, value) {
        Err(error)
            if given
                .iter()
                .any(|name| error.to_string().contains(name.as_str())) =>
        {
            Err(error)
        }
        _ => Ok(()),
    }
}

/// `f(*args, **keywords)`. A built-in runs its operation with the fixed
/// options (a call-site keyword that changes one raises); a function head
/// takes no keywords and applies to the arguments.
pub fn call(
    c: &Ctx<'_>,
    f: &Value,
    args: Vec<Value>,
    keywords: Vec<(String, Value)>,
) -> Result<Value> {
    if let Some(operation) = OPERATION.get(f) {
        let op = operation.op;
        let keywords = call_keywords(c, op, &operation.options, keywords)?;
        let bound = bind_named(op, short_name(op), args, keywords)?;
        return op.run(c, &bound);
    }
    let head = require(c, f)?;
    if !keywords.is_empty() {
        return Err(Error::Type(format!("{}() takes no keyword arguments", head.name())).into());
    }
    let exprs = args
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(head.apply(c.core, &exprs)?))
}

/// The function `bound ↦ body`, as simple as it can be named: a body that
/// only applies one function to the bound symbols in order is that
/// function (`x ↦ cos(x)` is `cos`).
pub fn from_formula(c: &Ctx<'_>, bound: &[Expr], body: &Expr) -> Result<FunctionRef> {
    match body.node() {
        Node::Func(f, args) if args[..] == *bound => return Ok(FunctionRef::Builtin(*f)),
        Node::Apply(h, args) if args[..] == *bound => return Ok(FunctionRef::Head(h.clone())),
        _ => {}
    }
    Ok(FunctionRef::Head(FunctionHead::from_formula(
        c.core, bound, body,
    )?))
}

/// Fresh bound symbols (dummies) for building a function from a formula,
/// so that a symbol the formula mentions freely is never captured.
pub fn fresh_bound(c: &Ctx<'_>, count: usize) -> Vec<Expr> {
    (0..count)
        .map(|k| c.core.new_dummy(Some(&format!("_b{k}")), &[]))
        .collect()
}

/// The function `fresh ↦ body` for fresh bound symbols from
/// [`fresh_bound`], shown with readable names: bound symbol `k` takes the
/// first of `preferred[k]`, `t`, `u`, `v`, `w`, `t1`, `t2`, ... that no free
/// symbol of the body is named and no earlier bound symbol took.
pub fn from_fresh_formula(
    c: &Ctx<'_>,
    fresh: &[Expr],
    body: &Expr,
    preferred: &[&str],
) -> Result<FunctionRef> {
    let mut taken: Vec<String> = c
        .core
        .free_symbols(body)
        .iter()
        .filter(|s| !fresh.contains(s))
        .filter_map(|s| match s.node() {
            Node::Symbol(symbol) => Some(symbol.name().to_owned()),
            _ => None,
        })
        .collect();
    let mut readable = Vec::with_capacity(fresh.len());
    for k in 0..fresh.len() {
        let fallback = ["t", "u", "v", "w"].into_iter().map(str::to_owned);
        let numbered = (1..).map(|i| format!("t{i}"));
        let name = preferred
            .get(k)
            .map(|p| (*p).to_owned())
            .into_iter()
            .chain(fallback)
            .chain(numbered)
            .find(|name| !taken.contains(name))
            .expect("an unbounded supply of names");
        readable.push(c.core.symbol(&name));
        taken.push(name);
    }
    let pairs = fresh
        .iter()
        .cloned()
        .zip(readable.iter().cloned())
        .collect();
    let body = bela_core::subs::xreplace_raw(std::slice::from_ref(body), &pairs)?.remove(0);
    from_formula(c, &readable, &body)
}

/// The function a built-in operation computes with options `fixed`:
/// the operation applied to one fresh bound symbol per required positional
/// parameter, shown under the parameters' names where free.
pub fn of_operation(
    c: &Ctx<'_>,
    op: &'static Op,
    fixed: &[(String, Value)],
) -> Result<FunctionRef> {
    let name = short_name(op);
    let unfixed: Vec<&str> = required_keywords(op)
        .map(|p| p.name)
        .filter(|p| !fixed.iter().any(|(k, _)| k == p))
        .collect();
    let positional: Vec<&str> = required_positional(op).map(|p| p.name).collect();
    // The arguments are the required positional parameters; an operation
    // taking only required keywords (`arctan2(x=, y=)`) has those instead.
    let by_keyword = positional.is_empty();
    let names = if by_keyword {
        unfixed.clone()
    } else {
        positional
    };
    if names.is_empty() {
        return Err(Error::Type(format!(
            "{name} takes no fixed arguments, so it has no formula"
        ))
        .into());
    }
    if !by_keyword && let Some(option) = unfixed.first() {
        return Err(Error::Type(format!(
            "{name} has no formula until its required option {option}= is fixed, as in \
             {name}.with_options({option}=...)"
        ))
        .into());
    }
    let bound = fresh_bound(c, names.len());
    let mut keywords = call_keywords(c, op, fixed, Vec::new())?;
    let positional_args = if by_keyword {
        keywords.extend(
            names
                .iter()
                .zip(&bound)
                .map(|(n, b)| ((*n).to_owned(), Value::Expr(b.clone()))),
        );
        Vec::new()
    } else {
        bound.iter().cloned().map(Value::Expr).collect()
    };
    let args = bind_named(op, name, positional_args, keywords)?;
    let body = c.sympify_expr(&op.run(c, &args)?)?;
    from_fresh_formula(c, &bound, &body, &names)
}

fn required_positional(op: &'static Op) -> impl Iterator<Item = &'static crate::op::Param> {
    op.params.iter().filter(|p| {
        matches!(p.kind, Kind::Positional | Kind::PositionalOnly) && p.default.is_none()
    })
}

fn required_keywords(op: &'static Op) -> impl Iterator<Item = &'static crate::op::Param> {
    op.params
        .iter()
        .filter(|p| p.kind == Kind::KeywordOnly && p.default.is_none())
}

/// The number of arguments of the function a built-in operation computes.
fn of_operation_arity(op: &'static Op) -> usize {
    match required_positional(op).count() {
        0 => required_keywords(op).count(),
        n => n,
    }
}

/// `e` with every application of the function `old` replaced by one of
/// `new` (`(f(x) + f'(x)).substitute({f: sin})` is `sin(x) + cos(x)`):
/// derivatives whose expression changed are evaluated. `None` when `old` or
/// `new` is not a function, or `old` is not a function head.
pub fn substitute_function(
    c: &Ctx<'_>,
    e: &Expr,
    old: &Value,
    new: &Value,
) -> Result<Option<Expr>> {
    let function = |v: &Value| reference(c, v).ok().flatten();
    let (Some(old), Some(new)) = (function(old), function(new)) else {
        return Ok(None);
    };
    let apart = bela_core::build::binder::NewFunction::Function(&new);
    let e = &c.core.function_scopes_apart(e, &old, apart)?;
    let FunctionRef::Head(old) = old else {
        return Ok(None);
    };
    let mut memo = std::collections::HashMap::<Expr, Expr>::new();
    for node in bela_core::traverse::post_order(std::slice::from_ref(e)) {
        let original = bela_core::order::sympy_args(&node);
        let args: Vec<Expr> = original
            .iter()
            .map(|a| memo.get(a).cloned().unwrap_or_else(|| a.clone()))
            .collect();
        let result = match node.node() {
            Node::Apply(head, _) if *head == old => new.apply(c.core, &args)?,
            _ if original == args => node.clone(),
            Node::Compound(bela_core::Compound::Derivative, _) => {
                let rebuilt = c.core.rebuild(node.node(), args)?;
                c.core.derivative_doit_shallow(&rebuilt)?
            }
            _ => c.core.rebuild(node.node(), args)?,
        };
        memo.insert(node, result);
    }
    Ok(memo.remove(e))
}

/// The number of arguments a function takes, if fixed.
fn arity(f: &FunctionRef) -> Option<usize> {
    let nargs: &[usize] = match f {
        FunctionRef::Builtin(b) => b.nargs()?,
        FunctionRef::Head(h) => h.nargs()?,
    };
    match *nargs {
        [n] => Some(n),
        _ => None,
    }
}

/// The items of a tuple or list value, or `None` for any other value.
fn sequence(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::Tuple(items) | Value::List(items) => Some(items.clone()),
        Value::Expr(e) if matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _)) => {
            Some(e.args().iter().cloned().map(Value::Expr).collect())
        }
        _ => None,
    }
}

/// A derivative order: a non-negative integer.
fn order_value(name: &str, v: &Value) -> Result<usize> {
    let n = match v {
        Value::Int(n) => Some(n.clone()),
        Value::Expr(e) => match e.as_number() {
            Some(bela_core::Number::Integer(n)) => Some(n.clone()),
            _ => None,
        },
        _ => None,
    };
    n.and_then(|n| n.to_string().parse::<usize>().ok())
        .ok_or_else(|| {
            let shown = v.py_repr().unwrap_or_else(|_| "another value".into());
            Error::Type(format!(
                "{name}.derivative(): an order must be a non-negative integer, got {shown}"
            ))
            .into()
        })
}

/// The bound symbols to differentiate a function of `n` arguments by: a
/// formula function's own, otherwise `x` (one argument) or `x, y, z`.
fn derivative_symbols(c: &Ctx<'_>, f: &FunctionRef, n: usize) -> Result<Vec<Expr>> {
    if let FunctionRef::Head(h) = f
        && let Some((bound, _)) = h.defined_function().and_then(|d| d.formula())
        && bound.len() == n
    {
        return bound.iter().map(|b| Ok(c.core.import(b)?)).collect();
    }
    let names: &[&str] = match n {
        1 => &["x"],
        2 => &["x", "y"],
        3 => &["x", "y", "z"],
        _ => &[],
    };
    Ok(if names.len() == n {
        names.iter().map(|s| c.core.symbol(s)).collect()
    } else {
        (1..=n).map(|k| c.core.symbol(&format!("x{k}"))).collect()
    })
}

/// Whether [`derivative_symbols`] takes a formula function's own (dummy)
/// bound symbols.
fn formula_bound(f: &FunctionRef) -> bool {
    matches!(f, FunctionRef::Head(h) if h.defined_function().and_then(|d| d.formula()).is_some())
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// `f.derivative(order=, at=)` (native API design, "Derivatives" and
/// "Partial differential equations"). For a function of one argument
/// `order=` is one integer (default 1); for several it takes one order per
/// argument (`u.derivative(order=(1, 0))` is u_x), and a bare integer
/// raises. Without `at=` the result is the derivative as a function; with
/// it, the value there (one value per argument for several).
pub fn derivative(
    c: &Ctx<'_>,
    f: &FunctionRef,
    order: Option<&Value>,
    at: Option<&Value>,
) -> Result<Value> {
    let name = f.name();
    let orders = order.map(sequence);
    let n = match (arity(f), &orders) {
        (Some(n), _) => n,
        (None, Some(Some(items))) => items.len(),
        (None, _) => 1,
    };
    let both_forms = |problem: &str| -> crate::NativeError {
        let zeros = vec!["0"; n.saturating_sub(1)].join(", ");
        Error::Type(format!(
            "{name}.derivative(): {name} takes {n} arguments, so {problem}; give one order \
             per argument, as in {name}.derivative(order=(1, {zeros})) for the first \
             argument, or differentiate an application, as in {name}(...).derivative(variable)"
        ))
        .into()
    };
    let orders: Vec<usize> = match (orders, n) {
        (None, 1) => vec![1],
        (None, _) => return Err(both_forms("it needs order=")),
        (Some(None), 1) => vec![order_value(name, order.expect("given"))?],
        (Some(None), _) => return Err(both_forms("a single integer order is ambiguous")),
        (Some(Some(items)), _) if items.len() != n => {
            return Err(Error::Type(format!(
                "{name}.derivative(): order= has {} entr{} but {name} takes {n} argument{}",
                items.len(),
                if items.len() == 1 { "y" } else { "ies" },
                plural(n)
            ))
            .into());
        }
        (Some(Some(items)), _) => items
            .iter()
            .map(|v| order_value(name, v))
            .collect::<Result<_>>()?,
    };
    let points: Option<Vec<Expr>> = match at {
        None => None,
        Some(point) => {
            let values = match sequence(point) {
                Some(items) if n > 1 || items.len() == 1 => items,
                _ if n == 1 => vec![point.clone()],
                _ => {
                    return Err(Error::Type(format!(
                        "{name}.derivative(): {name} takes {n} arguments, so at= takes one \
                         value per argument, as in at=({})",
                        vec!["..."; n].join(", ")
                    ))
                    .into());
                }
            };
            if values.len() != n {
                return Err(Error::Type(format!(
                    "{name}.derivative(): at= has {} value{} but {name} takes {n} argument{}",
                    values.len(),
                    plural(values.len()),
                    plural(n)
                ))
                .into());
            }
            Some(
                values
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<_>>()?,
            )
        }
    };
    let bound = derivative_symbols(c, f, n)?;
    let mut body = f.apply(c.core, &bound)?;
    for (symbol, &k) in bound.iter().zip(&orders) {
        for _ in 0..k {
            body = c.core.diff1(&body, symbol)?;
        }
    }
    let Some(points) = points else {
        // Shown over readable names: a formula's bound symbols are dummies.
        let shown: Vec<String> = bound
            .iter()
            .map(|b| match b.node() {
                Node::Symbol(s) => s.name().trim_start_matches('_').to_owned(),
                _ => String::new(),
            })
            .collect();
        let preferred: Vec<&str> = if formula_bound(f) {
            Vec::new()
        } else {
            shown.iter().map(String::as_str).collect()
        };
        return Ok(Value::Function(from_fresh_formula(
            c, &bound, &body, &preferred,
        )?));
    };
    // Substitute all arguments at once. When a point mentions a bound
    // symbol, rename the bound symbols to fresh dummies first, so it is not
    // substituted again.
    let clash = n > 1
        && points
            .iter()
            .any(|p| bound.iter().any(|b| c.core.has_free(p, b)));
    let symbols = if clash {
        let dummies: Vec<Expr> = (0..n)
            .map(|k| c.core.new_dummy(Some(&format!("_p{k}")), &[]))
            .collect();
        let renamed: Vec<(Expr, Expr)> =
            bound.iter().cloned().zip(dummies.iter().cloned()).collect();
        body = c.core.xreplace_pairs_pub(&body, &renamed);
        dummies
    } else {
        bound
    };
    for (symbol, point) in symbols.iter().zip(&points) {
        body = c.core.subs(&body, symbol, point)?;
    }
    Ok(Value::Expr(body))
}

/// `f.domain`: where the function is defined over the complex numbers
/// (see [`crate::function_domain`]); the engine's `Unknown` where it cannot
/// be analysed. `declared` gives a declared function's domain.
pub fn domain(
    c: &Ctx<'_>,
    f: &FunctionRef,
    declared: &dyn Fn(&FunctionHead) -> Option<Expr>,
) -> Result<Value> {
    Ok(
        match crate::function_domain::of_function(c.core, f, declared)? {
            Some(set) => Value::Expr(set),
            None => crate::unknown::value(format!("the domain of {}", f.name()), None),
        },
    )
}
