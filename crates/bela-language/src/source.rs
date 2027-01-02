//! Indexed native DownValues. Optional definition sources use the same held IR,
//! AC matcher, substitution, guard continuations and evaluator as user definitions.
use super::*;
use crate::pattern::{Binds, Class, Pat, Vars, class_of};
use std::sync::{Arc, OnceLock};

#[derive(Clone)]
pub struct NativeDefinition {
    pub lhs: T,
    pub body: LazyBody,
    pub patterns: Vec<Pat>,
    /// The classes of subject that the first pattern can match; `None` for any.
    pub accepts: Option<Vec<Class>>,
    pub vars: Vars,
    /// Bind typed variables first (e.g. the integration variable), before AC search.
    pub prebind: Vec<usize>,
    pub needs: Vec<Vec<Class>>,
    pub section: String,
    pub ordinal: usize,
}

/// What a definition says once its patterns match.
#[derive(Clone)]
pub struct Body {
    pub rhs: T,
    pub guard: Option<T>,
    /// For each name of the variables whether the guard is false unless its
    /// value is free of the first typed variable.
    pub constant: Vec<bool>,
}

/// A [`Body`], or its text until it is first asked for: of thousands of rules
/// few ever match, and most of their text is in the bodies.
#[derive(Clone)]
pub struct LazyBody {
    known: OnceLock<Body>,
    text: Option<(Box<str>, ReadBody)>,
}

/// Reads the body of a definition from its text.
pub type ReadBody = fn(&NativeDefinition, &str) -> Body;

impl From<Body> for LazyBody {
    fn from(body: Body) -> Self {
        Self {
            known: OnceLock::from(body),
            text: None,
        }
    }
}

impl LazyBody {
    pub fn later(text: &str, read: ReadBody) -> Self {
        Self {
            known: OnceLock::new(),
            text: Some((text.into(), read)),
        }
    }
}

impl NativeDefinition {
    pub fn body(&self) -> &Body {
        self.body.known.get_or_init(|| {
            let (text, read) = self.body.text.as_ref().expect("a body or its text");
            read(self, text)
        })
    }
}
#[derive(Default)]
pub struct DefinitionSource {
    pub down_values: HashMap<String, Vec<NativeDefinition>>,
}
#[derive(Default, Clone, Debug)]
pub struct SourceStats {
    pub attempts: usize,
    pub hits: HashMap<usize, usize>,
    pub declined: HashMap<String, usize>,
}
pub type NativeHook = fn(&mut Session, &str, &[Value]) -> Result<Option<Value>>;
const NO_MATCH: &str = "native source: condition failed";

impl Session {
    pub fn declare_native_symbol(&mut self, name: &str) {
        self.system_symbols.insert(name.into());
        self.attrs
            .entry(name.into())
            .or_default()
            .insert("Protected".into());
    }
    pub fn install_definition_source(&mut self, source: Arc<DefinitionSource>) {
        self.definition_sources.push(source);
    }
    pub fn definition_source_count(&self) -> usize {
        self.definition_sources.len()
    }
    pub fn set_native_hook(&mut self, hook: NativeHook) {
        self.native_hook = Some(hook);
    }
    pub fn set_extension_state(&mut self, state: Box<dyn std::any::Any + Send>) {
        self.extension_state = Some(state);
    }
    pub fn extension_state<T: 'static>(&mut self) -> Option<&mut T> {
        self.extension_state.as_mut()?.downcast_mut()
    }
    pub fn evaluate_value(&mut self, v: Value) -> Result<Value> {
        self.eval(v).map_err(flow_error)
    }
    pub fn held_term(&self, v: &Value) -> T {
        self.term(v)
    }
    pub fn from_held_term(&self, t: &T) -> Result<Value> {
        self.lower_runtime(t)
    }
    pub fn native_expression(&self, v: &Value) -> Result<Expr> {
        self.native(v)
    }
    pub fn is_system_symbol(&self, name: &str) -> bool {
        self.system_symbols.contains(name)
    }
    pub fn symbol_value(&self, name: &str) -> Value {
        self.sym(name)
    }
    pub fn call_value(&self, name: &str, args: Vec<Value>) -> Value {
        self.call(name, args)
    }
    fn source_definitions<'a>(
        &'a self,
        head: &'a str,
    ) -> impl Iterator<Item = &'a NativeDefinition> {
        self.definition_sources
            .iter()
            .flat_map(move |s| s.down_values.get(head).into_iter().flatten())
    }
    pub fn source_down_values(&self, head: &str) -> Vec<T> {
        self.source_definitions(head)
            .map(|d| {
                let body = d.body();
                let rhs = if let Some(g) = &body.guard {
                    T::app("Condition", vec![body.rhs.clone(), g.clone()])
                } else {
                    body.rhs.clone()
                };
                T::app(
                    "RuleDelayed",
                    vec![T::app("HoldPattern", vec![d.lhs.clone()]), rhs],
                )
            })
            .collect()
    }

    /// Materialize held rules directly from the source, without copying each
    /// term tree into an intermediate `RuleDelayed` before lowering it.
    pub(super) fn lower_source_down_values<'a>(
        &'a self,
        head: &'a str,
    ) -> impl Iterator<Item = Result<Value>> + 'a {
        let delayed = self.sym("RuleDelayed");
        let hold = self.sym("HoldPattern");
        let condition = self.sym("Condition");
        let mut symbols = HashMap::new();
        let mut numbers = HashMap::new();
        self.source_definitions(head).map(move |d| {
            // Source identifiers and literals repeat across rules. Reuse
            // their expressions in this materialization, not across sessions.
            let mut atom = |term: &'a T| {
                let (s, cache) = match term {
                    T::Sym(s) => (s.as_str(), &mut symbols),
                    T::Num(s) => (s.as_str(), &mut numbers),
                    _ => return self.lower_atom(term, false),
                };
                if let Some(value) = cache.get(s) {
                    return Ok(Value::clone(value));
                }
                let value = self.lower_atom(term, false)?;
                cache.insert(s, value.clone());
                Ok(value)
            };
            let lhs = Self::lower_tree(&d.lhs, &mut atom)?;
            let body = d.body();
            let mut rhs = Self::lower_tree(&body.rhs, &mut atom)?;
            if let Some(guard) = &body.guard {
                rhs = Value::Call(
                    Box::new(condition.clone()),
                    vec![rhs, Self::lower_tree(guard, &mut atom)?],
                );
            }
            Ok(Value::Call(
                Box::new(delayed.clone()),
                vec![Value::Call(Box::new(hold.clone()), vec![lhs]), rhs],
            ))
        })
    }
    /// The value of the held term `t`, kept in `value`.
    fn lowered<'a>(
        &self,
        value: &'a mut Option<Value>,
        t: &T,
    ) -> std::result::Result<&'a Value, NativeFail> {
        if value.is_none() {
            *value = Some(self.lower_runtime(t).map_err(NativeFail::Unsupported)?);
        }
        Ok(value.as_ref().expect("the value was just set"))
    }
    /// Apply the registered source, evaluating guards inside the native match
    /// continuation: a declined guard/RHS backtracks instead of losing alternatives.
    pub fn apply_definition_sources(
        &mut self,
        head: &str,
        args: &[Value],
    ) -> Result<Option<Value>> {
        if !self
            .definition_sources
            .iter()
            .any(|s| s.down_values.contains_key(head))
        {
            return Ok(None);
        }
        let c = self.context.clone();
        let Ok(xs) = args
            .iter()
            .map(|v| self.native(v))
            .collect::<Result<Vec<_>>>()
        else {
            return Ok(None);
        };
        let factors = xs
            .first()
            .map(|x| match x.node() {
                Node::Mul(a) => a.iter().map(class_of).collect::<Vec<_>>(),
                _ => vec![class_of(x)],
            })
            .unwrap_or_default();
        let class = xs.first().map(class_of);
        for source in self.definition_sources.clone() {
            let Some(defs) = source.down_values.get(head) else {
                continue;
            };
            for def in defs {
                if def.patterns.len() != xs.len() {
                    continue;
                }
                if let (Some(accepts), Some(class)) = (&def.accepts, class)
                    && !accepts.contains(&class)
                {
                    continue;
                }
                if !def
                    .needs
                    .iter()
                    .all(|cs| factors.iter().any(|f| cs.contains(f)))
                {
                    continue;
                }
                // A rule whose guard ran out of work is only declined; stop here.
                bela_core::interrupt::check_work().map_err(|e| e.to_string())?;
                self.source_stats.attempts += 1;
                let body = def.body();
                let mut bs = vec![None; def.vars.names.len()];
                let mut order = def.prebind.clone();
                order.extend((0..xs.len()).filter(|i| !def.prebind.contains(i)));
                let mut result = None;
                // One pattern can match in thousands of ways: read its guard
                // and its right-hand side once.
                let (mut lowered_guard, mut lowered_rhs) = (None, None);
                let mut matcher = Matcher::new(&c);
                if let Some(&i) = def.prebind.first() {
                    matcher = matcher.with_constant(&body.constant, &xs[i]);
                }
                match_arguments(&matcher, def, &xs, &order, 0, &mut bs, &mut |bs| {
                    let b = def
                        .vars
                        .names
                        .iter()
                        .zip(bs.iter())
                        .filter_map(|(n, v)| {
                            v.as_ref().map(|v| (n.clone(), Value::Expr(v.clone())))
                        })
                        .collect();
                    if let Some(g) = &body.guard {
                        let guard = self.lowered(&mut lowered_guard, g)?;
                        let guard = self.substitute(guard, &b);
                        self.native_source_depth += 1;
                        let checked = self.eval(guard);
                        self.native_source_depth -= 1;
                        match checked {
                            Ok(v) if v.name() == Some("True") => {}
                            Ok(_) => return Ok(false),
                            Err(e) => {
                                *self.source_stats.declined.entry(flow_error(e)).or_default() += 1;
                                return Ok(false);
                            }
                        }
                    }
                    let rhs = self.lowered(&mut lowered_rhs, &body.rhs)?;
                    let rhs = self.substitute(rhs, &b);
                    self.native_source_depth += 1;
                    let out = self.eval(rhs);
                    self.native_source_depth -= 1;
                    match out {
                        Ok(v) => {
                            result = Some(v);
                            Ok(true)
                        }
                        Err(Flow::Error(e)) if e == NO_MATCH => Ok(false),
                        Err(e) => Err(NativeFail::Unsupported(flow_error(e))),
                    }
                })
                .map_err(|e| e.to_string())?;
                if let Some(result) = result {
                    *self.source_stats.hits.entry(def.ordinal).or_default() += 1;
                    return Ok(Some(result));
                }
            }
        }
        Ok(None)
    }
    pub(super) fn source_condition(&mut self, a: &[Value]) -> Eval {
        if a.len() != 2 {
            return Err("Condition requires two arguments".into());
        }
        if self.eval(a[1].clone())?.name() == Some("True") {
            self.eval(a[0].clone())
        } else {
            Err(NO_MATCH.into())
        }
    }
}
fn match_arguments(
    m: &Matcher<'_>,
    d: &NativeDefinition,
    xs: &[Expr],
    order: &[usize],
    n: usize,
    b: &mut Binds,
    k: &mut dyn FnMut(&mut Binds) -> std::result::Result<bool, NativeFail>,
) -> std::result::Result<bool, NativeFail> {
    if n == order.len() {
        return k(b);
    }
    let i = order[n];
    m.mat(&d.patterns[i], &xs[i], b, &mut |b| {
        match_arguments(m, d, xs, order, n + 1, b, k)
    })
}
