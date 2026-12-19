//! The head of an expression node: what `e.head` returns and what
//! `e.head(*e.arguments)` applies. A head is kept as a template node (any
//! node with that head); its arguments are ignored. Leaves (symbols,
//! numbers, constants) have their class as head and cannot be rebuilt.

use std::sync::Arc;

use bela_core::raw::FunctionRef;
use bela_core::{Compound, Context, Error, Expr, Func, Node};

use crate::payload::{
    Attempt, CompareOp, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags,
    ValueProtocols,
};
use crate::{Ctx, Result, Value};

/// An engine head, carried as an immutable payload value.
#[derive(Debug)]
pub struct Head {
    template: Expr,
}

impl Head {
    pub fn of(e: &Expr) -> Self {
        Head {
            template: e.clone(),
        }
    }

    pub fn template(&self) -> &Expr {
        &self.template
    }

    pub fn value(e: &Expr) -> Value {
        HEAD.value(Arc::new(Head::of(e)))
    }
}

/// How a head treats the order of its arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgumentOrder {
    Positional,
    Commutative,
    PartiallyCommutative,
}

impl ArgumentOrder {
    pub fn name(self) -> &'static str {
        match self {
            ArgumentOrder::Positional => "positional",
            ArgumentOrder::Commutative => "commutative",
            ArgumentOrder::PartiallyCommutative => "partially_commutative",
        }
    }
}

/// Whether two nodes have the same head.
pub fn same(a: &Expr, b: &Expr) -> bool {
    match (a.node(), b.node()) {
        (Node::Number(x), Node::Number(y)) => {
            std::mem::discriminant(x) == std::mem::discriminant(y)
        }
        (Node::Symbol(_), Node::Symbol(_))
        | (Node::Str(_), Node::Str(_))
        | (Node::Add(_), Node::Add(_))
        | (Node::Mul(_), Node::Mul(_))
        | (Node::Pow(_), Node::Pow(_)) => true,
        (Node::Special(x), Node::Special(y)) => x == y,
        (Node::Func(f, _), Node::Func(g, _)) => f == g,
        (Node::Apply(h, _), Node::Apply(k, _)) => h == k,
        (Node::Compound(k, _), Node::Compound(l, _)) => k == l,
        (Node::Opaque(c, _), Node::Opaque(d, _)) => c == d,
        _ => false,
    }
}

/// A hash consistent with [`same`].
pub fn hash(e: &Expr) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    match e.node() {
        Node::Number(n) => (0u8, std::mem::discriminant(n)).hash(&mut h),
        Node::Symbol(_) => 1u8.hash(&mut h),
        Node::Special(s) => (2u8, *s as u64).hash(&mut h),
        Node::Str(_) => 3u8.hash(&mut h),
        Node::Add(_) => 4u8.hash(&mut h),
        Node::Mul(_) => 5u8.hash(&mut h),
        Node::Pow(_) => 6u8.hash(&mut h),
        Node::Func(f, _) => (7u8, *f as u64).hash(&mut h),
        Node::Apply(head, _) => (8u8, head.id()).hash(&mut h),
        Node::Compound(k, _) => (9u8, k.code()).hash(&mut h),
        Node::Opaque(c, _) => (10u8, c.name()).hash(&mut h),
        _ => 11u8.hash(&mut h),
    }
    h.finish()
}

/// Whether `e` is a leaf: a symbol, number or constant, without arguments.
pub fn is_leaf(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Number(_) | Node::Symbol(_) | Node::Special(_) | Node::Str(_)
    )
}

/// The head's name, for display.
pub fn name(e: &Expr) -> String {
    match e.node() {
        Node::Number(bela_core::Number::Integer(_)) => "Integer".into(),
        Node::Number(bela_core::Number::Rational(_)) => "Rational".into(),
        Node::Number(_) => "Float".into(),
        Node::Symbol(_) => "Symbol".into(),
        Node::Func(f, _) => native_function_name(*f).unwrap_or(f.name()).into(),
        _ => bela_core::order::class_name(e).into(),
    }
}

/// The native API's name for an engine function, when it differs from the
/// engine's own (`arcsin`, not `asin`).
fn native_function_name(f: Func) -> Option<&'static str> {
    use Func::*;
    match f {
        Log => Some("ln"),
        Asin | Acos | Atan | Acot | Asec | Acsc | Asinh | Acosh | Atanh | Acoth | Asech | Acsch
        | Atan2 | Min | Max => bela_core::native_names::function(f).map(|(name, _)| name),
        _ => None,
    }
}

pub fn argument_order(e: &Expr) -> ArgumentOrder {
    match e.node() {
        Node::Add(_) => ArgumentOrder::Commutative,
        Node::Mul(_) => ArgumentOrder::PartiallyCommutative,
        Node::Func(Func::Min | Func::Max, _) => ArgumentOrder::Commutative,
        Node::Compound(
            Compound::And
            | Compound::Or
            | Compound::Xor
            | Compound::Equivalent
            | Compound::Union
            | Compound::Intersection
            | Compound::FiniteSet,
            _,
        ) => ArgumentOrder::Commutative,
        _ => ArgumentOrder::Positional,
    }
}

/// Whether reordering this node's arguments leaves it unchanged: true for a
/// commutative head, and for a product whose factors all commute.
pub fn has_commuting_arguments(e: &Expr) -> bool {
    match argument_order(e) {
        ArgumentOrder::Commutative => true,
        ArgumentOrder::Positional => false,
        ArgumentOrder::PartiallyCommutative => e.args().iter().all(|a| {
            bela_core::assume::ask(a, bela_core::assume::Fact::Commutative) == Some(true)
        }),
    }
}

fn arity_error(e: &Expr, expected: &str, given: usize) -> Error {
    Error::Type(format!(
        "{} takes {expected} arguments ({given} given)",
        name(e)
    ))
}

fn is_tuple(e: &Expr, lengths: std::ops::RangeInclusive<usize>) -> bool {
    matches!(e.node(), Node::Compound(Compound::Tuple, a) if lengths.contains(&a.len()))
}

/// `head(*args)`: build a node with the head of `template` and these
/// arguments, re-running construction rules.
pub fn apply(c: &Context, template: &Expr, args: Vec<Expr>) -> Result<Expr> {
    if is_leaf(template) {
        return Err(Error::Type(format!(
            "{} is the head of a leaf, which has no arguments to rebuild from",
            name(template)
        ))
        .into());
    }
    let same_shape = args.len() == template.args().len();
    let node = template.node();
    Ok(match node {
        Node::Add(_) => c.add(args)?,
        Node::Mul(_) => c.mul(args)?,
        Node::Pow(_) => {
            let [base, exponent] = <[Expr; 2]>::try_from(args)
                .map_err(|args| arity_error(template, "2", args.len()))?;
            c.pow(&base, &exponent)?
        }
        Node::Func(f, _) => {
            if !(f.arity()..=f.max_arity()).contains(&args.len()) {
                let expected = if f.arity() == f.max_arity() {
                    f.arity().to_string()
                } else {
                    format!("{} to {}", f.arity(), f.max_arity())
                };
                return Err(arity_error(template, &expected, args.len()).into());
            }
            if same_shape {
                c.rebuild(node, args)?
            } else {
                c.func(*f, &args)?
            }
        }
        Node::Apply(..) => c.rebuild(node, args)?,
        Node::Compound(Compound::Derivative, _) => {
            if args.is_empty() || !args[1..].iter().all(|a| is_tuple(a, 2..=2)) {
                return Err(Error::Type(
                    "Derivative takes an expression and (variable, order) pairs".into(),
                )
                .into());
            }
            c.rebuild(node, args)?
        }
        Node::Compound(k, _) if k.has_limits() => {
            if args.len() < 2 || !args[1..].iter().all(|a| is_tuple(a, 1..=3)) {
                return Err(Error::Type(format!(
                    "{} takes a term and limit tuples (variable[, lower, upper])",
                    name(template)
                ))
                .into());
            }
            c.rebuild(node, args)?
        }
        Node::Compound(
            Compound::Tuple
            | Compound::And
            | Compound::Or
            | Compound::Xor
            | Compound::FiniteSet
            | Compound::Union
            | Compound::Intersection,
            _,
        ) => c.rebuild(node, args)?,
        _ if same_shape => c.rebuild(node, args)?,
        _ => {
            let expected = template.args().len().to_string();
            return Err(arity_error(template, &expected, args.len()).into());
        }
    })
}

/// The function value of `v`: a native `Function` (built-in, declared,
/// formula, or with options fixed) or a function class (`sp.sin`).
pub fn function_of(c: &Ctx<'_>, v: &Value) -> Option<FunctionRef> {
    if crate::function_value::is_function(v) {
        return crate::function_value::reference(c, v).ok().flatten();
    }
    match v {
        Value::Function(f) => Some(f.clone()),
        Value::Expr(e) => bela_core::raw::as_function_class(e).cloned(),
        // A host class object: only a function class has a head.
        Value::Foreign(_) | Value::Class(_) => c.host.function_reference(v).ok().flatten(),
        _ => None,
    }
}

/// The head a function value builds (`sin` is the head of `sin(x)`),
/// found by applying it to fresh symbols. A function whose result is not
/// an application of one function (`sqrt` builds a power, a formula
/// `t ↦ t**2` a power) is not a head; a function with options fixed
/// (`heaviside.with_options(...)`) has the head of what it builds.
pub fn of_function(c: &Ctx<'_>, f: &FunctionRef) -> Result<Expr> {
    let n = (1..=8).find(|&n| f.accepts(n)).unwrap_or(1);
    let probes: Vec<Expr> = (0..n).map(|_| c.core.new_dummy(None, &[])).collect();
    if let Ok(e) = f.apply(c.core, &probes)
        && matches!(e.node(), Node::Func(..) | Node::Apply(..))
        && probes.iter().any(|p| e.args().contains(p))
    {
        return Ok(e);
    }
    Err(Error::Type(format!(
        "{} is not a head: its results are not applications of one function; query by their head instead",
        f.name()
    ))
    .into())
}

fn head(p: &Payload) -> &Head {
    HEAD.borrow(p).expect("expression head descriptor")
}

fn render(p: &Payload, _: Render) -> Result<String> {
    Ok(name(&head(p).template))
}

fn compare(p: &Payload, c: &Ctx<'_>, other: &Value, op: CompareOp) -> Result<Attempt<Value>> {
    let Some(other) = template_of(c, other) else {
        return Ok(Attempt::Declined);
    };
    let equal = same(&head(p).template, &other);
    Ok(match op {
        CompareOp::Eq => Attempt::Handled(Value::Bool(equal)),
        CompareOp::Ne => Attempt::Handled(Value::Bool(!equal)),
        _ => Attempt::Declined,
    })
}

/// The template of a head value or of a native function value.
pub fn template_of(c: &Ctx<'_>, v: &Value) -> Option<Expr> {
    if let Some(h) = HEAD.get(v) {
        return Some(h.template.clone());
    }
    of_function(c, &function_of(c, v)?).ok()
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "Head",
    class: |_| None,
    identity: |p| Some(head(p) as *const Head as usize),
    c_kind: |_| 328,
    render: |p, _, mode| render(p, mode),
    to_expr: |_, _| Ok(None),
    truth: None,
    hash: Some(|p, _| Ok(hash(&head(p).template) as i64)),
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

pub static HEAD: PayloadType<Head> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.Head",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |p, f| std::fmt::Debug::fmt(head(p), f),
    legacy_expr: |_| None,
    legacy_truth: None,
    context: |p, c| Ok(c.check(&head(p).template)?),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("Head"),
});
