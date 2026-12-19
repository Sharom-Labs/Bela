//! `Rule(pattern, replacement, *, where=None)`: a pattern, what replaces
//! its matches (a template or a function of the bindings), and an optional
//! condition on the bindings. A rule set is an ordered iterable of rules,
//! tried in order, the first that matches winning at each place. Design:
//! docs/design/native-api-and-dialects.md, "Rules".

use std::sync::Arc;

use bela_core::Error;

use crate::op::{Lit, Op, Ty, kwonly, pos};
use crate::payload::{
    Attempt, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags, ValueProtocols,
};
use crate::{Ctx, Result, Value};

/// A rule as given: the pattern (an expression), the replacement (a
/// template or a host function) and the condition (None, a symbolic
/// condition or a host function).
#[derive(Debug)]
pub struct RuleValue {
    pub pattern: Value,
    pub replacement: Value,
    pub condition: Value,
}

impl RuleValue {
    fn callbacks(&self) -> impl Iterator<Item = &Value> {
        [&self.replacement, &self.condition]
            .into_iter()
            .filter(|v| !matches!(v, Value::Expr(_) | Value::None))
    }
}

fn this(p: &Payload) -> &RuleValue {
    RULE_VALUE.borrow(p).expect("rule descriptor")
}

fn shown(c: Option<&Ctx<'_>>, v: &Value) -> String {
    match v {
        Value::Expr(e) => bela_core::display::to_str(e),
        other => c
            .and_then(|c| c.host.repr(other).ok())
            .unwrap_or_else(|| "<function>".into()),
    }
}

fn render(p: &Payload, c: Option<&Ctx<'_>>) -> String {
    let r = this(p);
    let mut text = format!(
        "Rule({}, {}",
        shown(c, &r.pattern),
        shown(c, &r.replacement)
    );
    if !matches!(r.condition, Value::None) {
        text.push_str(&format!(", where={}", shown(c, &r.condition)));
    }
    text.push(')');
    text
}

fn get_attr(p: &Payload, _: &Ctx<'_>, name: &str) -> Result<Attempt<Value>> {
    let r = this(p);
    Ok(match name {
        "pattern" => Attempt::Handled(r.pattern.clone()),
        "replacement" => Attempt::Handled(r.replacement.clone()),
        "where" => Attempt::Handled(r.condition.clone()),
        _ => Attempt::Declined,
    })
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "Rule",
    class: |_| None,
    identity: |p| Some(this(p) as *const RuleValue as usize),
    c_kind: |_| 327,
    render: |p, c, _| Ok(render(p, Some(c))),
    to_expr: |_, _| Ok(None),
    truth: Some(|_, _| Ok(true)),
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: Some(get_attr),
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static RULE_VALUE: PayloadType<RuleValue> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.Rule",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: |p, _: Render| Ok(render(p, None)),
    debug: |p, f| std::fmt::Debug::fmt(this(p), f),
    legacy_expr: |_| None,
    legacy_truth: Some(|_| Ok(true)),
    context: |p, c| {
        let r = this(p);
        for v in [&r.pattern, &r.replacement, &r.condition] {
            if let Value::Expr(e) = v {
                c.check(e)?;
            }
        }
        Ok(())
    },
    runtime_free: |p| this(p).callbacks().next().is_none(),
    trace_unique: |p, visit| this(p).callbacks().all(|edge| visit(edge)),
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("Rule"),
});

/// Whether `v` is a host function rather than an expression.
pub fn is_function(c: &Ctx<'_>, v: &Value) -> bool {
    !matches!(
        v,
        Value::Expr(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::None
    ) && c.host.is_callable(v)
}

/// A replacement value: an expression or template. Text becomes an
/// expression only through `Expression.parse`.
pub fn template(c: &Ctx<'_>, v: &Value) -> Result<bela_core::Expr> {
    if c.string_value(v).is_some() {
        return Err(Error::Type(
            "a replacement is an expression, not a string; use Expression.parse(text) to read one"
                .into(),
        )
        .into());
    }
    super::variable::argument(c, v)
}

pub static RULE: Op = Op::function(
    "native.Rule",
    "sympy_bela.ext.native.Rule",
    &[
        pos("pattern", Ty::Any),
        pos("replacement", Ty::Any),
        kwonly("where", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let pattern = Value::Expr(super::variable::argument(c, &a.value(0))?);
        let replacement = a.value(1);
        let replacement = if is_function(c, &replacement) {
            replacement
        } else {
            Value::Expr(template(c, &replacement)?)
        };
        let condition = a.value(2);
        // Decoded now so a bad condition fails where the rule is written.
        super::hooks::check_condition(c, &condition)?;
        if matches!(replacement, Value::Expr(ref e) if bela_patterns::is_ellipsis(e)) {
            return Err(Error::InvalidArgument(
                "... matches an unnamed run and binds nothing, so it cannot be a replacement"
                    .into(),
            )
            .into());
        }
        Ok(RULE_VALUE.value(Arc::new(RuleValue {
            pattern,
            replacement,
            condition,
        })))
    },
);

crate::register_ops! { RULE }
