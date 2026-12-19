//! Host restrictions and callbacks for the pattern engine, and the
//! decoding of queries, replacements, conditions and rule sets into engine
//! rules.

use std::collections::HashMap;

use bela_core::{Error, Expr, Node, Special, WildProperty};
use bela_patterns::{
    Assumptions, Bindings, Condition, Pattern, Replacement, Restrictions, Rule, Verdict,
    variable_name,
};

use super::rule::{RULE_VALUE, is_function};
use super::variable::{Matches, variable};
use crate::context::Items;
use crate::{Ctx, NativeError, Result, Value};

/// The default allowance of matching work when none is given.
pub const DEFAULT_WORK: u64 = 1_000_000;

/// How a replacement function receives a match.
pub enum Callback {
    /// The bindings as keyword arguments (pattern queries).
    Bindings(Value),
    /// The matched node (type, head and predicate queries).
    Node(Value),
}

/// Restrictions and callbacks that call into the host.
pub struct HostHooks<'a, 'h> {
    c: &'a Ctx<'h>,
    callbacks: Vec<Callback>,
    conditions: Vec<Value>,
    memo: HashMap<(Expr, Expr, u64), bool>,
    error: Option<NativeError>,
}

impl<'a, 'h> HostHooks<'a, 'h> {
    pub fn new(c: &'a Ctx<'h>) -> Self {
        HostHooks {
            c,
            callbacks: Vec::new(),
            conditions: Vec::new(),
            memo: HashMap::new(),
            error: None,
        }
    }

    /// Run an engine call, reporting a host error that interrupted it as
    /// itself.
    pub fn run<T>(&mut self, f: impl FnOnce(&mut Self) -> bela_core::Result<T>) -> Result<T> {
        let r = f(self);
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        Ok(r?)
    }

    fn host<T>(&mut self, r: Result<T>) -> bela_core::Result<T> {
        r.map_err(|error| {
            self.error = Some(error);
            Error::Runtime("a pattern callback failed".into())
        })
    }

    /// Register a replacement function, returning its engine replacement.
    pub fn callback(&mut self, callback: Callback) -> Replacement {
        self.callbacks.push(callback);
        Replacement::Callback(self.callbacks.len() - 1)
    }

    /// The engine condition of a `where=` value: None, a symbolic
    /// condition, or a function of the bindings (registered here).
    pub fn condition_of(&mut self, v: &Value) -> Result<Option<Condition>> {
        check_condition(self.c, v)?;
        Ok(match v {
            Value::None => None,
            Value::Expr(e) => Some(Condition::Symbolic(e.clone())),
            f => {
                self.conditions.push(f.clone());
                Some(Condition::Callback(self.conditions.len() - 1))
            }
        })
    }

    fn bindings_kwargs(bindings: &Bindings) -> Vec<(String, Value)> {
        bindings
            .iter()
            .map(|b| {
                (
                    variable_name(&b.variable).unwrap_or_default().to_owned(),
                    super::match_value::bound(&b.value, b.run),
                )
            })
            .collect()
    }

    /// The truth of a condition function's answer: a bool, or a symbolic
    /// condition (only definitely true counts).
    fn truth(&mut self, f: &Value, answer: Value) -> Result<bool> {
        match answer {
            Value::Bool(b) => Ok(b),
            Value::Expr(e) => Ok(bela_assumptions_checked::native_conditions::ask_all(
                self.c.core,
                std::slice::from_ref(&e),
            )
            .map_err(|_| condition_type(self.c, f, &Value::Expr(e.clone())))?
                == Some(true)),
            other => Err(condition_type(self.c, f, &other)),
        }
    }
}

fn condition_type(c: &Ctx<'_>, f: &Value, answer: &Value) -> NativeError {
    let name = c.host.repr(f).unwrap_or_else(|_| "the condition".into());
    Error::Type(format!(
        "a where= function returns True or False (or a symbolic condition); {name} returned a {}",
        c.host.type_name(answer)
    ))
    .into()
}

/// The expression a replacement function returned.
pub fn answer(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    let what = match v {
        Value::None => "None",
        // Never evaluate text as code.
        v if c.string_value(v).is_some() => "a string",
        v => return c.sympify_expr(v),
    };
    Err(Error::Type(format!(
        "a replacement function must return an expression, not {what}"
    ))
    .into())
}

/// Validate a `where=` value: None, a symbolic condition, or a function.
pub fn check_condition(c: &Ctx<'_>, v: &Value) -> Result<()> {
    match v {
        Value::None => Ok(()),
        Value::Bool(_) => Err(Error::Type(
            "where= takes a symbolic condition or a function of the bindings, not a Python bool (it has lost its comparison)"
                .into(),
        )
        .into()),
        Value::Expr(e) => {
            if matches!(e.node(), Node::Special(Special::True | Special::False)) {
                return Ok(());
            }
            bela_assumptions_checked::native_conditions::require_condition(c.core, e)
                .map_err(|_| Error::Type("where= takes a symbolic condition (such as 0 < u) or a function of the bindings".into()).into())
                .map(|_| ())
        }
        f if is_function(c, f) => Ok(()),
        _ => Err(Error::Type(
            "where= takes a symbolic condition or a function of the bindings".into(),
        )
        .into()),
    }
}

impl Restrictions for HostHooks<'_, '_> {
    fn admits(
        &mut self,
        variable: &Expr,
        property: &dyn WildProperty,
        value: &Expr,
    ) -> bela_core::Result<bool> {
        let Some(matches) = property.as_any().downcast_ref::<Matches>() else {
            return Ok(property.test(value));
        };
        if let Some(answer) = matches.applies_to(value) {
            return Ok(answer);
        }
        let key = (variable.clone(), value.clone(), property.id());
        if let Some(&hit) = self.memo.get(&key) {
            return Ok(hit);
        }
        let c = self.c;
        let answer = match matches {
            Matches::Type(t, _) => c
                .host
                .instances(std::slice::from_ref(value), std::slice::from_ref(t))
                .map(|hits| hits.first().copied().unwrap_or(false)),
            Matches::Predicate(f, _) => c
                .host
                .call_native_callback(f, vec![Value::Expr(value.clone())], Vec::new())
                .and_then(|r| crate::ops::structure::query::predicate_answer(c, f, &r)),
            Matches::Function(_) | Matches::Head(_) => unreachable!("decided by the engine"),
        };
        let hit = self.host(answer)?;
        self.memo.insert(key, hit);
        Ok(hit)
    }

    fn call(
        &mut self,
        callback: usize,
        matched: &Expr,
        bindings: &Bindings,
    ) -> bela_core::Result<Expr> {
        let c = self.c;
        let result = match &self.callbacks[callback] {
            Callback::Bindings(f) => {
                c.host
                    .call_native_callback(f, Vec::new(), Self::bindings_kwargs(bindings))
            }
            Callback::Node(f) => {
                c.host
                    .call_native_callback(f, vec![Value::Expr(matched.clone())], Vec::new())
            }
        }
        .and_then(|r| answer(c, &r));
        self.host(result)
    }

    fn condition(
        &mut self,
        callback: usize,
        _matched: &Expr,
        bindings: &Bindings,
    ) -> bela_core::Result<bool> {
        let f = self.conditions[callback].clone();
        let answer =
            self.c
                .host
                .call_native_callback(&f, Vec::new(), Self::bindings_kwargs(bindings));
        let result = answer.and_then(|a| self.truth(&f, a));
        self.host(result)
    }

    fn decide(&mut self, condition: &Expr) -> bela_core::Result<Option<bool>> {
        if let Some(known) = bela_patterns::literal_truth(condition) {
            return Ok(Some(known));
        }
        // A condition that does not decide (or is not a condition once
        // filled in) does not hold.
        Ok(bela_assumptions_checked::native_conditions::ask_all(
            self.c.core,
            std::slice::from_ref(condition),
        )
        .unwrap_or(None))
    }

    fn prove(
        &mut self,
        subject: &Expr,
        rewritten: &Expr,
        given: &Assumptions,
    ) -> bela_core::Result<Verdict> {
        prove(subject, rewritten, given)
    }
}

/// Whether `subject == rewritten` under `given`: the engine's checked
/// judgment, then the same after expanding logarithms, powers and products
/// with the given facts on the symbols (the expansions are domain-checked:
/// ln(p*w) splits only where p and w are known positive).
pub fn prove(subject: &Expr, rewritten: &Expr, given: &Assumptions) -> bela_core::Result<Verdict> {
    let verdict = bela_patterns::checked::judge(subject, rewritten, given);
    if verdict != Verdict::Unknown {
        return Ok(verdict);
    }
    use bela_simplify::native_expand::{Kind, expand};
    let kinds = [
        (Kind::Log, None),
        (Kind::Powers, None),
        (Kind::Products, None),
    ];
    let (Ok(a), Ok(b)) = (given.apply(subject), given.apply(rewritten)) else {
        return Ok(Verdict::Unknown);
    };
    let (Ok(a), Ok(b)) = (expand(&a, &kinds), expand(&b, &kinds)) else {
        return Ok(Verdict::Unknown);
    };
    if a == b {
        return Ok(Verdict::Proved);
    }
    Ok(
        match bela_patterns::checked::judge(&a, &b, &Assumptions::default()) {
            Verdict::Proved => Verdict::Proved,
            _ => Verdict::Unknown,
        },
    )
}

/// A pattern argument: an expression, possibly with pattern variables,
/// run markers, and `...` in tuples and lists.
pub fn pattern(c: &Ctx<'_>, v: &Value) -> Result<Pattern> {
    Ok(Pattern::new(super::variable::argument(c, v)?)?)
}

/// Whether `v` is a type, head or predicate query rather than a pattern.
fn node_query(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(crate::ops::structure::head::HEAD.get(v).is_some()
        || c.host.function_reference(v)?.is_some()
        || (!matches!(
            v,
            Value::Expr(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_)
        ) && (c.host.is_type(v) || c.host.is_callable(v))))
}

/// One rule: `query` (a pattern, or a type, head or predicate) replaced by
/// `replacement` (a value, a template or a function) where `condition`
/// holds.
pub fn rule(
    c: &Ctx<'_>,
    hooks: &mut HostHooks,
    query: &Value,
    replacement: &Value,
    condition: &Value,
) -> Result<Rule> {
    let by_node = node_query(c, query)?;
    let pattern = if by_node {
        Pattern::new(variable(c, "_", query)?)?
    } else {
        pattern(c, query)?
    };
    let replacement = if is_function(c, replacement) {
        hooks.callback(if by_node {
            Callback::Node(replacement.clone())
        } else {
            Callback::Bindings(replacement.clone())
        })
    } else {
        Replacement::Template(super::rule::template(c, replacement)?)
    };
    if by_node && !matches!(condition, Value::None) {
        return Err(Error::Type(
            "where= is a condition on the bindings of a pattern; a type, head or predicate query binds nothing"
                .into(),
        )
        .into());
    }
    let condition = hooks.condition_of(condition)?;
    Ok(Rule {
        pattern,
        replacement,
        condition,
    })
}

/// The rules of a rule set value, or None when `v` is not one (a query).
/// A rule set is an ordered iterable of `Rule`s; a lone rule, a dict and an
/// unordered iterable such as a set raise.
pub fn rule_set(c: &Ctx<'_>, hooks: &mut HostHooks, v: &Value) -> Result<Option<Vec<Rule>>> {
    if RULE_VALUE.get(v).is_some() {
        return Err(Error::Type(
            "a rule set is an ordered iterable of Rules; pass a list: [rule]".into(),
        )
        .into());
    }
    let items = match v {
        Value::Expr(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::None => {
            return Ok(None);
        }
        Value::Str(_) | Value::Builtin(_) | Value::Function(_) | Value::Class(_) => {
            return Ok(None);
        }
        Value::List(items) | Value::Tuple(items) => Items::Sequence(items.clone()),
        Value::Dict(_) => Items::Mapping(Vec::new()),
        Value::Set(items) | Value::FrozenSet(items) => Items::Set(items.clone()),
        other => {
            if c.host.is_type(other) || c.host.is_callable(other) {
                return Ok(None);
            }
            match c.items(other)? {
                Some(items) => items,
                None => return Ok(None),
            }
        }
    };
    match items {
        Items::Mapping(_) => Err(Error::Type(
            "a dict is not a rule set (it iterates its keys); write a list of Rules: [Rule(pattern, replacement), ...]"
                .into(),
        )
        .into()),
        Items::Set(items) => {
            if items.iter().any(|x| RULE_VALUE.get(x).is_some()) {
                return Err(Error::Type(
                    "a rule set must be ordered, since the first matching rule wins; use a list, not a set"
                        .into(),
                )
                .into());
            }
            Ok(None)
        }
        Items::Sequence(items) => {
            if !items.is_empty() && !items.iter().any(|x| RULE_VALUE.get(x).is_some()) {
                return Ok(None);
            }
            items
                .iter()
                .map(|x| {
                    let Some(r) = RULE_VALUE.get(x) else {
                        return Err(Error::Type(
                            "a rule set holds only Rules".into(),
                        )
                        .into());
                    };
                    rule(c, hooks, &r.pattern, &r.replacement, &r.condition)
                })
                .collect::<Result<Vec<_>>>()
                .map(Some)
        }
    }
}
