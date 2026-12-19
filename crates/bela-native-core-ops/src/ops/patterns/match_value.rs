//! `Match`: the result of `e.match(p)`, `e.match(p, all=True)` and
//! `e.find_matches(p)`. Always true (a pattern of only `...` binds
//! nothing, and an empty mapping would be false), it reads like a
//! read-only mapping from pattern variable to value (a run `*u` binds `u`
//! to a tuple), and `m.node` is the matched subexpression. Design:
//! docs/design/native-api-and-dialects.md, "Match objects".

use std::sync::Arc;

use bela_core::{Error, Expr};
use bela_patterns::Bindings;

use crate::payload::{
    Attempt, CompareOp, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags,
    ValueProtocols,
};
use crate::{Ctx, Result, Value};

/// One match: the matched subexpression and the bindings.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct PatternMatch {
    pub node: Expr,
    pub bindings: Bindings,
}

impl PatternMatch {
    pub fn value(node: Expr, bindings: Bindings) -> Value {
        MATCH.value(Arc::new(PatternMatch { node, bindings }))
    }

    /// The value bound to `variable`, or None.
    pub fn get(&self, variable: &Value) -> Option<Value> {
        let Value::Expr(v) = variable else {
            return None;
        };
        self.bindings
            .iter()
            .find(|b| b.variable == *v)
            .map(|b| bound(&b.value, b.run))
    }

    pub fn keys(&self) -> Vec<Value> {
        self.bindings
            .iter()
            .map(|b| Value::Expr(b.variable.clone()))
            .collect()
    }

    pub fn values(&self) -> Vec<Value> {
        self.bindings
            .iter()
            .map(|b| bound(&b.value, b.run))
            .collect()
    }
}

/// A bound value: an expression, or for a run the tuple of its arguments.
pub fn bound(value: &Expr, run: bool) -> Value {
    if run {
        Value::Tuple(value.args().iter().cloned().map(Value::Expr).collect())
    } else {
        Value::Expr(value.clone())
    }
}

fn this(p: &Payload) -> &PatternMatch {
    MATCH.borrow(p).expect("pattern match descriptor")
}

fn shown(v: &Value) -> String {
    match v {
        Value::Expr(e) => bela_core::display::to_str(e),
        Value::Tuple(items) => {
            let items: Vec<String> = items.iter().map(shown).collect();
            if items.len() == 1 {
                format!("({},)", items[0])
            } else {
                format!("({})", items.join(", "))
            }
        }
        other => format!("{other:?}"),
    }
}

fn render(p: &Payload, _: Render) -> Result<String> {
    let m = this(p);
    let pairs: Vec<String> = m
        .keys()
        .iter()
        .zip(m.values())
        .map(|(k, v)| format!("{}: {}", shown(k), shown(&v)))
        .collect();
    Ok(format!(
        "Match({}, {{{}}})",
        bela_core::display::to_str(&m.node),
        pairs.join(", ")
    ))
}

fn item(p: &Payload, _: &Ctx<'_>, key: &Value) -> Result<Value> {
    this(p).get(key).ok_or_else(|| {
        let shown = match key {
            Value::Expr(e) => bela_core::display::to_str(e),
            other => format!("{other:?}"),
        };
        Error::Key(format!("{shown} is not a pattern variable of this match")).into()
    })
}

fn get_attr(p: &Payload, _: &Ctx<'_>, name: &str) -> Result<Attempt<Value>> {
    Ok(match name {
        "node" => Attempt::Handled(Value::Expr(this(p).node.clone())),
        _ => Attempt::Declined,
    })
}

fn call_method(
    p: &Payload,
    _: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Attempt<Value>> {
    let m = this(p);
    if !kwargs.is_empty() {
        return Err(Error::Type(format!("Match.{name}() takes no keyword arguments")).into());
    }
    Ok(Attempt::Handled(match (name, args.as_slice()) {
        ("keys", []) => Value::List(m.keys()),
        ("values", []) => Value::List(m.values()),
        ("items", []) => Value::List(
            m.keys()
                .into_iter()
                .zip(m.values())
                .map(|(k, v)| Value::Tuple(vec![k, v]))
                .collect(),
        ),
        ("get", [key]) => m.get(key).unwrap_or(Value::None),
        ("get", [key, default]) => m.get(key).unwrap_or_else(|| default.clone()),
        ("keys" | "values" | "items" | "get", _) => {
            return Err(Error::Type(format!("Match.{name}(): wrong number of arguments")).into());
        }
        _ => return Ok(Attempt::Declined),
    }))
}

fn compare(p: &Payload, _: &Ctx<'_>, other: &Value, op: CompareOp) -> Result<Attempt<Value>> {
    let Some(other) = MATCH.get(other) else {
        return Ok(Attempt::Declined);
    };
    let equal = *this(p) == *other;
    Ok(match op {
        CompareOp::Eq => Attempt::Handled(Value::Bool(equal)),
        CompareOp::Ne => Attempt::Handled(Value::Bool(!equal)),
        _ => Attempt::Declined,
    })
}

fn hash(p: &Payload) -> i64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    this(p).hash(&mut h);
    h.finish() as i64
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "Match",
    class: |_| None,
    identity: |p| Some(this(p) as *const PatternMatch as usize),
    c_kind: |_| 325,
    render: |p, _, mode| render(p, mode),
    to_expr: |_, _| Ok(None),
    truth: Some(|_, _| Ok(true)),
    hash: Some(|p, _| Ok(hash(p))),
    compare: Some(compare),
    binary: None,
    unary: None,
    len: Some(|p, _| Ok(this(p).bindings.len())),
    item: Some(item),
    iter: Some(|p, _| {
        let mut keys = this(p).keys().into_iter();
        Ok(Value::iter(move || Ok(keys.next())))
    }),
    get_attr: Some(get_attr),
    call_method: Some(call_method),
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static MATCH: PayloadType<PatternMatch> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.Match",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |p, f| std::fmt::Debug::fmt(this(p), f),
    legacy_expr: |_| None,
    legacy_truth: Some(|_| Ok(true)),
    context: |p, c| {
        let m = this(p);
        c.check(&m.node)?;
        for b in &m.bindings {
            c.check(&b.value)?;
        }
        Ok(())
    },
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("Match"),
});
