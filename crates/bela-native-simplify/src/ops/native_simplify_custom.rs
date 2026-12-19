//! `simplify(method_custom={name: rules | function})`: the caller's
//! methods, named `custom.<name>`, run after the built-in ones. A rule set
//! (an ordered iterable of `Rule`s) makes one `replace_matching` pass; a
//! function returns a candidate or None. Candidates are kept only when they
//! do not increase the cost. With `checked=True` every candidate must be
//! proved equal to its input, or simplify refuses the method with an error.

use bela_core::{Error, Expr};
use bela_fullsimplify::packs::{CustomMethods, method_name};
use bela_patterns::{Assumptions, Budget, Order, Restrictions, Rule, Verdict, replace_matching};

use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::ops::patterns::hooks::{DEFAULT_WORK, HostHooks, rule_set};
use crate::value::Value;

enum Method {
    Rules(Vec<Rule>),
    Function(Value),
}

/// The selected custom methods of one call.
pub(super) struct Customs<'a, 'h> {
    c: &'a Ctx<'h>,
    hooks: HostHooks<'a, 'h>,
    methods: Vec<(&'static str, Method)>,
    /// With `checked=True`, the (empty) facts candidates are proved under.
    checked: Option<Assumptions>,
    error: Option<crate::NativeError>,
}

/// The names of a `method=` or `method_exclude=` value.
pub(super) fn names(c: &Ctx<'_>, argument: &str, value: &Value) -> Result<Vec<String>> {
    if let Some(name) = c.string_value(value) {
        return Ok(vec![name]);
    }
    let Some(Items::Sequence(items) | Items::Set(items)) = c.items(value)? else {
        return Err(Error::Type(format!(
            "simplify {argument} must be a string or a non-mapping collection of strings"
        ))
        .into());
    };
    items
        .iter()
        .map(|item| {
            c.string_value(item).ok_or_else(|| {
                Error::Type(format!(
                    "simplify {argument} collections must contain only strings"
                ))
                .into()
            })
        })
        .collect()
}

/// Whether a selector names custom methods (`custom`, `custom.trig`).
pub(super) fn is_custom(name: &str) -> bool {
    name == "custom" || name.starts_with("custom.")
}

/// Whether `selector` covers the custom method `name`: itself, or an
/// umbrella above it (`custom`, `custom.trig` for `custom.trig.double`).
fn covers(selector: &str, name: &str) -> bool {
    name == selector || (name.starts_with(selector) && name[selector.len()..].starts_with('.'))
}

impl<'a, 'h> Customs<'a, 'h> {
    /// Decode `method_custom` and select among its methods: those named in
    /// `method` (all of them when `method` names none), less those named in
    /// `method_exclude`.
    pub(super) fn new(
        c: &'a Ctx<'h>,
        value: &Value,
        method: &[String],
        exclude: &[String],
        checked: bool,
    ) -> Result<Self> {
        let mut hooks = HostHooks::new(c);
        let mut methods = Vec::new();
        if !matches!(value, Value::None) {
            let Some(Items::Mapping(items)) = c.items(value)? else {
                return Err(Error::Type(
                    "method_custom must be a dict from names to rule sets (lists of Rules) or functions".into(),
                )
                .into());
            };
            for (name, method) in items {
                let name = c.string_value(&name).ok_or_else(|| {
                    Error::Type("method_custom names must be strings".into())
                })?;
                if name.is_empty() || name.split('.').any(str::is_empty) {
                    return Err(Error::InvalidArgument(format!(
                        "invalid custom method name {name:?}"
                    ))
                    .into());
                }
                let callable = !matches!(method, Value::Expr(_)) && c.host.is_callable(&method);
                let method = if callable {
                    Method::Function(method)
                } else {
                    match rule_set(c, &mut hooks, &method)? {
                        Some(rules) => Method::Rules(rules),
                        None => {
                            return Err(Error::Type(format!(
                                "custom method {name:?} must be a rule set (a list of Rules) or a function"
                            ))
                            .into());
                        }
                    }
                };
                methods.push((method_name(&format!("custom.{name}")), method));
            }
        }
        for selector in method.iter().chain(exclude) {
            if is_custom(selector) && !methods.iter().any(|(name, _)| covers(selector, name)) {
                let mut valid = vec!["custom"];
                valid.extend(methods.iter().map(|(name, _)| *name));
                return Err(Error::InvalidArgument(format!(
                    "unknown simplify method {selector:?}; valid custom choices: {}",
                    valid.join(", ")
                ))
                .into());
            }
        }
        let chosen: Vec<&String> = method.iter().filter(|m| is_custom(m)).collect();
        methods.retain(|(name, _)| {
            (chosen.is_empty() || chosen.iter().any(|s| covers(s, name)))
                && !exclude.iter().any(|s| is_custom(s) && covers(s, name))
        });
        Ok(Customs {
            c,
            hooks,
            methods,
            checked: checked.then(Assumptions::default),
            error: None,
        })
    }

    /// The host error that interrupted a run, if any.
    pub(super) fn take_error(&mut self) -> Option<crate::NativeError> {
        self.error.take()
    }

    fn stash<T>(&mut self, r: Result<T>) -> bela_core::Result<T> {
        r.map_err(|error| {
            self.error = Some(error);
            Error::Runtime("a custom simplify method failed".into())
        })
    }
}

impl CustomMethods for Customs<'_, '_> {
    fn count(&self) -> usize {
        self.methods.len()
    }

    fn name(&self, i: usize) -> &'static str {
        self.methods[i].0
    }

    fn propose(&mut self, i: usize, e: &Expr) -> bela_core::Result<Option<Expr>> {
        let c = self.c;
        let checked = self.checked.as_ref();
        let name = self.methods[i].0;
        let proposal = match &self.methods[i].1 {
            Method::Rules(rules) => {
                let budget = Budget::new(DEFAULT_WORK);
                match self.hooks.run(|h| {
                    replace_matching(e, rules, Order::Postorder, false, &budget, h, checked)
                }) {
                    Ok(out) => Ok(Some(out)),
                    // A pass that runs out of work proposes nothing.
                    Err(_) if budget.exhausted() => Ok(None),
                    Err(crate::NativeError::Core(Error::InvalidArgument(why))) if checked.is_some() => {
                        Err(Error::InvalidArgument(format!(
                            "simplify(checked=True) refuses {name}: {why}"
                        ))
                        .into())
                    }
                    Err(error) => Err(error),
                }
            }
            Method::Function(f) => c
                .host
                .call_native_callback(f, vec![Value::Expr(e.clone())], Vec::new())
                .and_then(|r| match r {
                    Value::None => Ok(None),
                    r => c.sympify_expr(&r).map(Some),
                })
                .and_then(|p| match (p, checked) {
                    (Some(p), Some(given)) if p != *e => {
                        match self.hooks.prove(e, &p, given)? {
                            Verdict::Proved => Ok(Some(p)),
                            _ => Err(Error::InvalidArgument(format!(
                                "simplify(checked=True) refuses {name}: its candidate {} is not proved equal to {}",
                                bela_core::display::to_str(&p),
                                bela_core::display::to_str(e)
                            ))
                            .into()),
                        }
                    }
                    (p, _) => Ok(p),
                }),
        };
        let proposal = self.stash(proposal)?;
        Ok(proposal.filter(|p| p != e))
    }
}
