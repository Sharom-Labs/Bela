//! The evaluator of the language integration rules are written in (a subset
//! of the Wolfram Language). Mathematical atoms are native `Expr`s; held
//! syntax, arbitrary heads, and lists keep their language structure.
mod arity;
mod levels;
mod math;
mod math_print;
pub mod parser;
mod patterns;
mod scope;
mod tier1;
mod tier2;
use bela_core::{Context, Expr, Node};
use std::collections::{HashMap, HashSet};
pub mod functions;
pub mod pattern;
pub mod source;
pub mod table_data;
pub mod term;
use crate::{
    pattern::{Matcher, Vars},
    term::Term as T,
};
/// One level of a walk that goes as deep as an expression (matching, printing),
/// with enough stack for it.
#[inline]
fn with_stack<T>(level: impl FnOnce() -> T) -> T {
    stacker::maybe_grow(64 * 1024, 1024 * 1024, level)
}
/// How many evaluation steps pass between two looks at whether the user wants
/// to stop (which asks the host).
const POLL: usize = 256;
/// Failure reported by the shared compiled native-pattern engine.
#[derive(Debug, Clone, PartialEq)]
pub enum NativeFail {
    NoMatch,
    NoRule(String),
    Unsupported(String),
    Depth,
    Engine(bela_core::Error),
}
impl std::fmt::Display for NativeFail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported(s) | Self::NoRule(s) => f.write_str(s),
            _ => write!(f, "{self:?}"),
        }
    }
}
type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Expr(Expr),
    Str(String),
    Call(Box<Value>, Vec<Value>),
}
fn is_language_symbol(s: &bela_core::Symbol) -> bool {
    s.given().is_empty()
        && s.custom_assumptions().is_empty()
        && s.dummy_index().is_none()
        && !s.is_wild()
        && !s.is_wild_function()
        && s.subclass().is_none()
        && s.name_repr().is_none()
}

impl Value {
    fn name(&self) -> Option<&str> {
        if let Self::Expr(e) = self {
            if let Node::Symbol(s) = e.node()
                && is_language_symbol(s)
            {
                return Some(s.name());
            }
        }
        None
    }
    fn head(&self) -> Option<&str> {
        if let Self::Call(h, _) = self {
            h.name()
        } else {
            None
        }
    }
    fn args(&self) -> &[Value] {
        if let Self::Call(_, a) = self { a } else { &[] }
    }
    fn is(&self, h: &str) -> bool {
        self.head() == Some(h)
    }
    fn expr(&self) -> Result<Expr> {
        if let Self::Expr(e) = self {
            Ok(e.clone())
        } else {
            Err("expected mathematical expression".into())
        }
    }
    fn integer(&self) -> Result<i64> {
        self.expr()?
            .to_string()
            .parse()
            .map_err(|_| "expected integer".into())
    }
}
#[derive(Clone)]
struct Definition {
    lhs: Value,
    rhs: Value,
}
#[derive(Debug)]
enum Flow {
    Return(Value),
    Rewrite(Value, bool),
    Break,
    Continue,
    Error(String),
}
type Eval = std::result::Result<Value, Flow>;
impl From<&str> for Flow {
    fn from(s: &str) -> Self {
        Self::Error(s.into())
    }
}
impl From<String> for Flow {
    fn from(s: String) -> Self {
        Self::Error(s)
    }
}
impl From<bela_core::Error> for Flow {
    fn from(e: bela_core::Error) -> Self {
        Self::Error(e.to_string())
    }
}
/// Independent evaluation session; definitions never leak to another caller.
pub struct Session {
    definition_sources: Vec<std::sync::Arc<source::DefinitionSource>>,
    native_hook: Option<source::NativeHook>,
    extension_state: Option<Box<dyn std::any::Any + Send>>,
    native_source_depth: usize,
    pub source_stats: source::SourceStats,
    reborn: HashMap<String, String>,
    aliases: HashMap<String, String>,
    removed_names: HashMap<String, String>,
    system_symbols: HashSet<String>,
    temporary_symbols: HashMap<String, Expr>,
    default_rules: HashMap<String, Vec<Definition>>,
    defaults: HashMap<(String, usize, usize), Value>,
    pub messages: Vec<String>,
    message_text: HashMap<(String, String), String>,
    recursion_limit: usize,
    iteration_limit: usize,
    current_context: String,
    context_stack: Vec<String>,
    symbols: std::cell::RefCell<HashSet<String>>,
    pub context: Context,
    own: HashMap<String, Value>,
    down: HashMap<String, Vec<Definition>>,
    up: HashMap<String, Vec<Definition>>,
    attrs: HashMap<String, HashSet<String>>,
    pub printed: Vec<String>,
    steps: usize,
    depth: usize,
    serial: std::cell::Cell<usize>,
    pub step_limit: usize,
}
impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}
impl Session {
    pub fn new() -> Self {
        Self::with_context(Context::new())
    }
    /// Use an embedding host's context while keeping definitions session-local.
    pub fn with_context(context: Context) -> Self {
        // The kernel reaches summation, the solvers, integration, ... only
        // through hooks the subsystem crates register.
        let mut s = Self {
            definition_sources: vec![],
            native_hook: None,
            extension_state: None,
            native_source_depth: 0,
            source_stats: Default::default(),
            reborn: HashMap::new(),
            aliases: HashMap::new(),
            removed_names: HashMap::new(),
            system_symbols: HashSet::new(),
            temporary_symbols: HashMap::new(),
            default_rules: HashMap::new(),
            defaults: HashMap::new(),
            messages: vec![],
            message_text: HashMap::new(),
            recursion_limit: 1024,
            iteration_limit: 4096,
            current_context: "Global`".into(),
            context_stack: vec![],
            symbols: std::cell::RefCell::new(HashSet::new()),
            context,
            own: HashMap::new(),
            down: HashMap::new(),
            up: HashMap::new(),
            attrs: HashMap::new(),
            printed: vec![],
            steps: 0,
            depth: 0,
            serial: std::cell::Cell::new(0),
            step_limit: 1_000_000,
        };
        for (h, attrs) in [
            (
                "Plus",
                &[
                    "Flat",
                    "Orderless",
                    "OneIdentity",
                    "Listable",
                    "NumericFunction",
                ][..],
            ),
            (
                "Times",
                &[
                    "Flat",
                    "Orderless",
                    "OneIdentity",
                    "Listable",
                    "NumericFunction",
                ],
            ),
            ("Power", &["Listable", "NumericFunction"]),
        ] {
            s.attrs
                .insert(h.into(), attrs.iter().map(|s| s.to_string()).collect());
        }
        for h in [
            "Sin", "Cos", "Tan", "Exp", "Log", "Sqrt", "Abs", "Sinh", "Cosh", "ArcSin", "ArcCos",
            "ArcTan", "Cot", "Sec", "Csc", "Coth", "Tanh", "Sech", "Csch", "ArcSinh", "ArcCosh",
            "ArcTanh", "ArcCoth", "ArcCot", "ArcSec", "ArcCsc", "ArcSech", "ArcCsch", "Sinc",
            "LogGamma",
        ] {
            s.attrs.insert(
                h.into(),
                ["Listable", "NumericFunction", "Protected"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            );
        }
        for h in [
            "SetDelayed",
            "UpSetDelayed",
            "TagSet",
            "TagSetDelayed",
            "HoldPattern",
            "OwnValues",
            "DownValues",
            "UpValues",
            "Function",
            "Module",
            "Block",
            "With",
            "Table",
            "Do",
            "If",
            "Which",
            "Switch",
            "CompoundExpression",
            "Hold",
            "HoldForm",
            "Condition",
            "And",
            "Or",
            "Clear",
            "SetAttributes",
            "ClearAttributes",
            "Attributes",
        ] {
            s.attrs
                .entry(h.into())
                .or_default()
                .insert("HoldAll".into());
        }
        s.attrs
            .entry("RuleDelayed".into())
            .or_default()
            .insert("HoldRest".into());
        for h in ["Set", "UpSet", "Pattern"] {
            s.attrs
                .entry(h.into())
                .or_default()
                .insert("HoldFirst".into());
        }
        for h in [
            "Plus",
            "Times",
            "Power",
            "Set",
            "SetDelayed",
            "Clear",
            "D",
            "Integrate",
            "Simplify",
            "Expand",
            "Factor",
            "Together",
            "Apart",
            "Solve",
            "Series",
            "Limit",
            "Sum",
            "N",
            "Det",
            "Inverse",
            "Dot",
            "List",
            "Map",
            "Apply",
            "Range",
            "Table",
            "Do",
            "If",
            "Which",
            "Switch",
            "Part",
            "Length",
            "First",
            "Rest",
            "Append",
            "Select",
            "Fold",
            "Nest",
            "Print",
        ] {
            s.attrs
                .entry(h.into())
                .or_default()
                .insert("Protected".into());
        }
        s.attrs
            .entry("Sum".into())
            .or_default()
            .insert("HoldAll".into());
        s.install_tier1();
        s.install_levels();
        s.install_tier2();
        s
    }
    fn sym(&self, s: &str) -> Value {
        Value::Expr(self.context.symbol(s))
    }
    fn call(&self, h: &str, a: Vec<Value>) -> Value {
        Value::Call(Box::new(self.sym(h)), a)
    }
    fn num(&self, n: i64) -> Value {
        Value::Expr(self.context.integer(n))
    }
    fn null(&self) -> Value {
        self.sym("Null")
    }
    fn attr(&self, h: &str, a: &str) -> bool {
        self.attrs.get(h).is_some_and(|s| s.contains(a))
    }
    fn lower_term(&self, t: &T) -> Result<Value> {
        self.lower_with(t, true)
    }
    fn lower_runtime(&self, t: &T) -> Result<Value> {
        self.lower_with(t, false)
    }
    fn lower_with(&self, t: &T, resolve: bool) -> Result<Value> {
        Self::lower_tree(t, &mut |term| self.lower_atom(term, resolve))
    }
    fn lower_tree<'a>(t: &'a T, atom: &mut impl FnMut(&'a T) -> Result<Value>) -> Result<Value> {
        match t {
            T::App(h, a) => Ok(Value::Call(
                Box::new(Self::lower_tree(h, atom)?),
                a.iter()
                    .map(|v| Self::lower_tree(v, atom))
                    .collect::<Result<_>>()?,
            )),
            _ => atom(t),
        }
    }
    fn lower_atom(&self, t: &T, resolve: bool) -> Result<Value> {
        Ok(match t {
            T::Num(s) => Value::Expr(self.wolfram_number(s)?),
            T::Sym(s) if resolve => self.sym(&self.resolve_name(s)),
            T::Sym(s) => self.sym(s),
            T::NativeSymbol(e) => Value::Expr(self.context.import(e).map_err(|e| e.to_string())?),
            T::Str(s) => Value::Str(s.clone()),
            T::App(..) => unreachable!("application passed to atom lowering"),
        })
    }
    pub fn evaluate(&mut self, source: &str) -> Result<Value> {
        self.collect_temporary();
        self.steps = 0;
        self.printed.clear();
        self.messages.clear();
        let t = parser::parse(source).map_err(|text| {
            let message = if text.ends_with("token ") || text.ends_with("got ") {
                "Syntax::sntxi: Incomplete expression; more input is needed.".to_string()
            } else {
                format!("Syntax::sntxf: {text}.")
            };
            self.messages.push(message.clone());
            message
        })?;
        let v = self.lower_term(&t)?;
        match self.eval(v) {
            Ok(v) | Err(Flow::Return(v)) => Ok(v),
            Err(Flow::Error(s)) => {
                if !self.messages.contains(&s) {
                    self.messages.push(s.clone());
                }
                Err(s)
            }
            Err(f) => Err(format!("uncaught {f:?}")),
        }
    }
    pub fn full_form(&self, v: &Value) -> String {
        self.display_term(&self.math_print(v, true)).to_string()
    }
    pub fn input_form(&self, v: &Value) -> String {
        if v.is("FullForm") && v.args().len() == 1 {
            return self.full_form(&v.args()[0]);
        }
        if v.is("InputForm") && v.args().len() == 1 {
            return self.input_form(&v.args()[0]);
        }
        let t = self.display_term(&self.math_print(v, false));
        format_term(&t)
    }
    fn display_term(&self, t: &T) -> T {
        match t {
            T::Sym(n) => {
                if let Some(old) = self.removed_names.get(n) {
                    T::app(
                        "Removed",
                        vec![T::Str(old.rsplit('`').next().unwrap_or(old).into())],
                    )
                } else {
                    T::Sym(self.aliases.get(n).cloned().unwrap_or_else(|| n.clone()))
                }
            }
            T::App(h, a) => with_stack(|| {
                T::App(
                    Box::new(self.display_term(h)),
                    a.iter().map(|x| self.display_term(x)).collect(),
                )
            }),
            _ => t.clone(),
        }
    }
    fn term(&self, v: &Value) -> T {
        match v {
            Value::Str(s) => T::Str(s.clone()),
            Value::Call(h, a) => with_stack(|| {
                T::App(
                    Box::new(self.term(h)),
                    a.iter().map(|v| self.term(v)).collect(),
                )
            }),
            Value::Expr(e) => self.expr_term(e),
        }
    }
    fn expr_term(&self, e: &Expr) -> T {
        with_stack(|| self.expr_term_level(e))
    }
    fn expr_term_level(&self, e: &Expr) -> T {
        match e.node() {
            Node::Symbol(s) if is_language_symbol(s) => T::Sym(s.name().into()),
            Node::Symbol(_) => T::NativeSymbol(e.clone()),
            Node::Add(a) => T::app("Plus", a.iter().map(|e| self.expr_term(e)).collect()),
            Node::Mul(a) => T::app("Times", a.iter().map(|e| self.expr_term(e)).collect()),
            Node::Pow([a, b]) => T::app("Power", vec![self.expr_term(a), self.expr_term(b)]),
            Node::Func(bela_core::Func::Exp, a) if a.len() == 1 => {
                T::app("Power", vec![T::Sym("E".into()), self.expr_term(&a[0])])
            }
            Node::Func(bela_core::Func::LambertW, a) if a.len() == 2 => T::app(
                "ProductLog",
                vec![self.expr_term(&a[1]), self.expr_term(&a[0])],
            ),
            Node::Func(bela_core::Func::Atan2, a) if a.len() == 2 => {
                T::app("ArcTan", vec![self.expr_term(&a[1]), self.expr_term(&a[0])])
            }
            Node::Special(s) => T::Sym(
                match s {
                    bela_core::Special::Pi => "Pi",
                    bela_core::Special::E => "E",
                    bela_core::Special::ImaginaryUnit => "I",
                    bela_core::Special::Infinity => "Infinity",
                    bela_core::Special::ComplexInfinity => "ComplexInfinity",
                    bela_core::Special::NaN => "Indeterminate",
                    _ => s.name(),
                }
                .into(),
            ),
            Node::Func(bela_core::Func::Hyper, a) => {
                let (h, args) = math::hyper_parts(a);
                T::app(h, args.iter().map(|x| self.expr_term(x)).collect())
            }
            Node::Func(f, a) => T::app(
                math::func_name(*f),
                a.iter().map(|e| self.expr_term(e)).collect(),
            ),
            Node::Apply(h, a) => T::app(h.name(), a.iter().map(|e| self.expr_term(e)).collect()),
            Node::Compound(bela_core::Compound::Tuple, a) => {
                T::app("List", a.iter().map(|e| self.expr_term(e)).collect())
            }
            Node::Compound(k, a) if k.is_relational() => T::app(
                match k {
                    bela_core::Compound::Equality => "Equal",
                    bela_core::Compound::Unequality => "Unequal",
                    bela_core::Compound::StrictLessThan => "Less",
                    bela_core::Compound::LessThan => "LessEqual",
                    bela_core::Compound::StrictGreaterThan => "Greater",
                    _ => "GreaterEqual",
                },
                a.iter().map(|e| self.expr_term(e)).collect(),
            ),
            Node::Number(_) => {
                let s = e.to_string();
                if let Some((a, b)) = s.split_once('/') {
                    T::app("Rational", vec![T::Num(a.into()), T::Num(b.into())])
                } else {
                    T::Num(s)
                }
            }
            _ => T::Sym(e.to_string()),
        }
    }
    fn eval(&mut self, mut v: Value) -> Eval {
        if self.depth >= 4096 {
            return Err("General::fuel: Host recursion safety budget exceeded.".into());
        }
        if self.depth >= self.recursion_limit {
            return Err(format!(
                "$RecursionLimit::reclim: Recursion depth of {} exceeded.",
                self.recursion_limit
            )
            .into());
        }
        self.depth += 1;
        let mut iterations = 0;
        let mut rewritten = false;
        let result = loop {
            self.steps += 1;
            // An embedding caller may bound its work (a deterministic count),
            // and the user may stop it.
            let going = if self.steps % POLL == 0 {
                bela_core::interrupt::check()
            } else {
                bela_core::interrupt::check_work()
            };
            if let Err(e) = going {
                break Err(e.into());
            }
            if self.steps > self.step_limit {
                break Err("General::fuel: Evaluation safety budget exceeded."
                    .to_string()
                    .into());
            }
            let result = stacker::maybe_grow(64 * 1024, 4 * 1024 * 1024, || self.step(v));
            match result {
                Err(Flow::Rewrite(next, catch_return)) => {
                    iterations += 1;
                    rewritten |= catch_return;
                    if iterations > self.iteration_limit {
                        break Err(format!(
                            "$IterationLimit::itlim: Iteration limit of {} exceeded.",
                            self.iteration_limit
                        )
                        .into());
                    }
                    v = next;
                }
                Err(Flow::Return(value)) if rewritten => break Ok(value),
                other => break other,
            }
        };
        self.depth -= 1;
        result
    }
    fn step(&mut self, v: Value) -> Eval {
        if let Some(n) = v.name() {
            if n == "$Context" {
                return Ok(Value::Str(self.current_context.clone()));
            }
            if n == "$ContextPath" {
                return Ok(self.call(
                    "List",
                    vec![Value::Str("System`".into()), Value::Str("Global`".into())],
                ));
            }
            if n == "$IterationLimit" {
                return Ok(if self.iteration_limit == usize::MAX {
                    self.sym("Infinity")
                } else {
                    self.num(self.iteration_limit as i64)
                });
            }
            if n == "$RecursionLimit" {
                return Ok(if self.recursion_limit == usize::MAX {
                    self.sym("Infinity")
                } else {
                    self.num(self.recursion_limit as i64)
                });
            }
            if let Some(x) = self.own.get(n).cloned() {
                if x != v {
                    return Err(Flow::Rewrite(x, false));
                }
            }
            return Ok(v);
        }
        let v = if let Value::Expr(e) = &v {
            // Native atoms supplied by a definition source are already canonical.
            // Re-enter syntax only when session definitions can actually change
            // them (not for every node of a large native polynomial).
            // The display FullForm of a native derivative is not a lossless
            // evaluation form. In a native-source session preserve it inside
            // canonical arithmetic rather than round-tripping through names.
            fn has_derivative(e: &Expr) -> bool {
                matches!(e.node(), Node::Compound(bela_core::Compound::Derivative, _))
                    || e.args().iter().any(has_derivative)
            }
            if (self.native_source_depth > 0 || (self.native_hook.is_some() && has_derivative(e)))
                && self.down.is_empty()
                && self.up.is_empty()
                && !self
                    .definition_sources
                    .iter()
                    .flat_map(|s| s.down_values.keys())
                    .any(|h| {
                        ["Plus", "Times", "Power", "Sqrt", "Rational"].contains(&h.as_str())
                            || functions::func_of(h).is_some()
                    })
                && !self
                    .context
                    .free_symbols(e)
                    .iter()
                    .any(|x| matches!(x.node(),Node::Symbol(s) if self.own.contains_key(s.name())))
            {
                return Ok(v);
            }
            if matches!(e.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_))
                || matches!(e.node(), Node::Func(f, _) if functions::func_of(math::func_name(*f)).is_some()||matches!(f,bela_core::Func::Floor|bela_core::Func::Ceiling))
            {
                self.lower_runtime(&self.term(&v))?
            } else {
                v
            }
        } else {
            v
        };
        let Value::Call(h, raw) = v else { return Ok(v) };
        let h = self.eval(*h)?;
        if h.is("Function") {
            return self.apply_function(h, raw);
        }
        if h.is("Composition") {
            let Some((last, rest)) = h.args().split_last() else {
                return match raw.as_slice() {
                    [value] => self.eval(value.clone()),
                    _ => Err(
                        "Composition: unsupported empty composition with non-unary input".into(),
                    ),
                };
            };
            let mut result = self.invoke(last, raw)?;
            for f in rest.iter().rev() {
                result = self.invoke(f, vec![result])?;
            }
            return Ok(result);
        }
        let name = h
            .name()
            .filter(|n| !self.removed_names.contains_key(*n))
            .unwrap_or("")
            .to_owned();
        if name == "Condition" && self.native_source_depth > 0 {
            return self.source_condition(&raw);
        }
        if [
            "Rule",
            "RuleDelayed",
            "Set",
            "SetDelayed",
            "UpSet",
            "UpSetDelayed",
        ]
        .contains(&name.as_str())
        {
            return self.definition_form(&name, raw);
        }
        let mut a = Vec::new();
        for (i, x) in raw.into_iter().enumerate() {
            let complete = self.attr(&name, "HoldAllComplete");
            let hold = complete
                || self.attr(&name, "HoldAll")
                || (i == 0 && self.attr(&name, "HoldFirst"))
                || (i > 0 && self.attr(&name, "HoldRest"))
                // A source's RHS Condition is executable, but a MatchQ pattern
                // must retain it until its pattern variables have been bound.
                || (self.native_source_depth>0&&name=="MatchQ"&&i==1);
            let value = if x.is("Unevaluated") && x.args().len() == 1 && !complete {
                x.args()[0].clone()
            } else if x.is("Evaluate") && !complete {
                self.eval(x)?
            } else if hold {
                x
            } else {
                self.eval(x)?
            };
            if value.is("Sequence") && !self.attr(&name, "SequenceHold") && !complete {
                a.extend_from_slice(value.args());
            } else {
                a.push(value);
            }
        }
        if self.attr(&name, "Flat") {
            let mut flat = vec![];
            for x in a {
                if x.head() == Some(&name) {
                    flat.extend_from_slice(x.args());
                } else {
                    flat.push(x)
                }
            }
            a = flat;
        }
        if self.attr(&name, "Orderless") {
            a.sort_by_cached_key(|v| self.full_form(v));
        }
        if self.attr(&name, "Listable") && a.iter().any(|v| v.is("List")) {
            let n = a.iter().find(|v| v.is("List")).unwrap().args().len();
            if a.iter().any(|v| v.is("List") && v.args().len() != n) {
                return Err("unequal list lengths".to_string().into());
            }
            let mut out = vec![];
            for i in 0..n {
                let row = a
                    .iter()
                    .map(|x| {
                        if x.is("List") {
                            x.args()[i].clone()
                        } else {
                            x.clone()
                        }
                    })
                    .collect();
                out.push(self.eval(self.call(&name, row))?);
            }
            return Ok(self.call("List", out));
        }
        // Most builtins need only the evaluated arguments. Do not copy their
        // entire trees into a call unless a rule needs the call as its subject.
        let call = std::cell::OnceCell::new();
        let make_call = || Value::Call(Box::new(h.clone()), a.clone());
        // A source can bind an actual function class as a pattern head.
        // Its application is not a call to a named Rubi utility.
        if self.native_source_depth > 0
            && name.is_empty()
            && let Ok(expr) = self.native(call.get_or_init(make_call))
        {
            return Ok(Value::Expr(expr));
        }
        for x in if self.attr(&name, "HoldAllComplete") {
            &[][..]
        } else {
            &a[..]
        } {
            let tag = x.name().or(x.head()).unwrap_or("");
            for d in self.up.get(tag).cloned().unwrap_or_default() {
                let subject = call.get_or_init(make_call);
                if let Some(r) = self.replace(&d, subject)? {
                    if &r != subject {
                        return Err(Flow::Rewrite(r, true));
                    }
                }
            }
        }
        for d in self.down.get(&name).cloned().unwrap_or_default() {
            let subject = call.get_or_init(make_call);
            if let Some(r) = self.replace(&d, subject)? {
                if &r != subject {
                    return Err(Flow::Rewrite(r, true));
                }
            }
        }
        if name == "Int"
            && let Some(hook) = self.native_hook
            && let Some(v) = hook(self, &name, &a)?
        {
            return Ok(v);
        }
        if let Some(v) = self.apply_definition_sources(&name, &a)? {
            return Ok(v);
        }
        if name != "Int"
            && let Some(hook) = self.native_hook
            && let Some(v) = hook(self, &name, &a)?
        {
            return Ok(v);
        }
        arity::check(&name, &a)?;
        if let Some(v) = self.level_builtin(&name, &a)? {
            return Ok(v);
        }
        if let Some(v) = self.tier1(&name, &a)? {
            return Ok(v);
        }
        if let Some(v) = self.builtin(&name, &a)? {
            return Ok(v);
        }
        if let Some(v) = self.math(&name, &a)? {
            return Ok(v);
        }
        Ok(call
            .into_inner()
            .unwrap_or_else(|| Value::Call(Box::new(h), a)))
    }
    fn definition_form(&mut self, name: &str, raw: Vec<Value>) -> Eval {
        if raw.len() != 2 {
            return Err(format!("{name} expects two arguments").into());
        }
        let names = scope::pattern_names(&raw[0]);
        let mut saved = vec![];
        for n in names {
            saved.push((
                n.clone(),
                self.own.remove(&n),
                self.down.remove(&n),
                self.up.remove(&n),
            ));
        }
        let delayed = name.ends_with("Delayed");
        let result = (|| -> std::result::Result<(Value, Value), Flow> {
            let lhs = if name == "Rule" || name == "RuleDelayed" {
                self.eval(raw[0].clone())?
            } else {
                self.definition_lhs(raw[0].clone())?
            };
            let rhs = if delayed {
                raw[1].clone()
            } else {
                self.eval(raw[1].clone())?
            };
            Ok((lhs, rhs))
        })();
        for (n, o, d, u) in saved {
            self.own.remove(&n);
            self.down.remove(&n);
            self.up.remove(&n);
            if let Some(v) = o {
                self.own.insert(n.clone(), v);
            }
            if let Some(v) = d {
                self.down.insert(n.clone(), v);
            }
            if let Some(v) = u {
                self.up.insert(n, v);
            }
        }
        let (lhs, rhs) = result?;
        if name == "Rule" || name == "RuleDelayed" {
            return Ok(self.call(name, vec![lhs, rhs]));
        }
        self.assign(lhs, rhs.clone(), name.starts_with("UpSet"))
            .map_err(|flow| match flow {
                Flow::Error(text) if text.starts_with("Set::") => {
                    Flow::Error(text.replacen("Set::", &format!("{name}::"), 1))
                }
                other => other,
            })?;
        Ok(if delayed { self.null() } else { rhs })
    }
    fn eval_body(&mut self, v: Value) -> Eval {
        match self.eval(v) {
            Ok(v) | Err(Flow::Return(v)) => Ok(v),
            Err(e) => Err(e),
        }
    }
    fn definition_lhs(&mut self, v: Value) -> Eval {
        if let Value::Call(h, a) = v {
            let name = h.name().unwrap_or("");
            if name == "Condition" && a.len() == 2 {
                let lhs = self.definition_lhs(a[0].clone())?;
                return Ok(self.call("Condition", vec![lhs, a[1].clone()]));
            }
            let mut args = vec![];
            for (i, x) in a.into_iter().enumerate() {
                let hold = self.attr(name, "HoldAll")
                    || (i == 0 && self.attr(name, "HoldFirst"))
                    || (i > 0 && self.attr(name, "HoldRest"));
                args.push(if hold {
                    x
                } else if self.term(&x).contains_pattern() {
                    self.definition_lhs(x)?
                } else {
                    self.eval(x)?
                });
            }
            Ok(Value::Call(h, args))
        } else {
            Ok(v)
        }
    }
    fn assign(&mut self, lhs: Value, rhs: Value, up: bool) -> Eval {
        if lhs.name() == Some("$IterationLimit") {
            if rhs.name() == Some("Infinity") {
                self.iteration_limit = usize::MAX;
                return Ok(rhs);
            }
            let n = rhs.integer()?;
            if n < 20 {
                return Err("$IterationLimit::limset: limit must be at least 20"
                    .to_string()
                    .into());
            }
            self.iteration_limit = n as usize;
            return Ok(rhs);
        }
        if lhs.name() == Some("$RecursionLimit") {
            if rhs.name() == Some("Infinity") {
                self.recursion_limit = usize::MAX;
                return Ok(rhs);
            }
            let n = rhs.integer()?;
            if n < 20 {
                return Err("$RecursionLimit::limset: limit must be at least 20"
                    .to_string()
                    .into());
            }
            self.recursion_limit = n as usize;
            return Ok(rhs);
        }
        if lhs.is("MessageName") && lhs.args().len() == 2 {
            let key = self.message_key(&lhs)?;
            let Value::Str(text) = &rhs else {
                return Err("MessageName requires text".to_string().into());
            };
            self.message_text.insert(key, text.clone());
            return Ok(rhs);
        }
        if lhs.is("Default") && !lhs.args().is_empty() {
            let a = lhs.args();
            let name = a[0].name().ok_or("Default head")?.to_owned();
            if a[1..].iter().any(|p| p.integer().is_err()) {
                let d = Definition {
                    lhs: lhs.clone(),
                    rhs: rhs.clone(),
                };
                let key = patterns::alpha_pattern(&self.term(&lhs));
                let keys: Vec<_> = self
                    .default_rules
                    .get(&name)
                    .into_iter()
                    .flatten()
                    .map(|old| patterns::alpha_pattern(&self.term(&old.lhs)))
                    .collect();
                let rules = self.default_rules.entry(name).or_default();
                let mut i = 0;
                rules.retain(|_| {
                    let keep = keys[i] != key;
                    i += 1;
                    keep
                });
                let index = rules
                    .iter()
                    .position(|old| patterns::more_specific(&d.lhs, &old.lhs))
                    .unwrap_or(rules.len());
                rules.insert(index, d);
                return Ok(rhs);
            }
            let pos = a.get(1).map(Value::integer).transpose()?.unwrap_or(0) as usize;
            let total = a.get(2).map(Value::integer).transpose()?.unwrap_or(0) as usize;
            self.defaults.insert((name, pos, total), rhs.clone());
            return Ok(rhs);
        }
        let lhs = self.normalize_pattern(&lhs);
        let target = if lhs.is("Condition") {
            &lhs.args()[0]
        } else {
            &lhs
        };
        let tag = if up {
            target
                .args()
                .iter()
                .find_map(|v| v.name().or(v.head()))
                .map(str::to_owned)
        } else {
            target.name().or(target.head()).map(str::to_owned)
        }
        .ok_or_else(|| {
            Flow::Error(format!(
                "Set::setraw: Cannot assign to raw object {}.",
                self.input_form(target)
            ))
        })?;
        if self.attr(&tag, "Protected") {
            return Err(Flow::Error(if target.name().is_some() {
                format!("Set::wrsym: Symbol {tag} is Protected.")
            } else {
                format!(
                    "Set::write: Tag {tag} in {} is Protected.",
                    self.input_form(target)
                )
            }));
        }
        if lhs.name().is_some() && !up {
            self.own.insert(tag, rhs.clone());
        } else {
            let has_pattern = self.term(&lhs).contains_pattern();
            let key = patterns::alpha_pattern(&self.term(&lhs));
            let old_keys: Vec<_> = if up {
                self.up.get(&tag)
            } else {
                self.down.get(&tag)
            }
            .into_iter()
            .flatten()
            .map(|d| patterns::alpha_pattern(&self.term(&d.lhs)))
            .collect();
            let ds = if up { &mut self.up } else { &mut self.down };
            let defs = ds.entry(tag).or_default();
            let mut i = 0;
            defs.retain(|_| {
                let keep = old_keys[i] != key;
                i += 1;
                keep
            });
            let d = Definition {
                lhs,
                rhs: rhs.clone(),
            };
            let _ = has_pattern;
            let index = defs
                .iter()
                .position(|old| patterns::more_specific(&d.lhs, &old.lhs))
                .unwrap_or(defs.len());
            defs.insert(index, d);
        }
        Ok(rhs)
    }
    fn raw_substitute(&self, v: &Value, b: &HashMap<String, Value>) -> Value {
        if b.is_empty() {
            return v.clone();
        }
        if let Some(n) = v.name() {
            // A bare language symbol has already been looked up by name;
            // rebuilding an expression-keyed map cannot find another match.
            return b.get(n).unwrap_or(v).clone();
        }
        if let Value::Call(h, a) = v {
            Value::Call(
                Box::new(self.raw_substitute(h, b)),
                a.iter().map(|v| self.raw_substitute(v, b)).collect(),
            )
        } else if let Value::Expr(e) = v {
            // A numeric leaf cannot contain any of the symbol keys below.
            // Held guards and rule bodies contain many such literals.
            if e.as_number().is_some() {
                return v.clone();
            }
            let mut mapping = bela_core::hash::ExprMap::default();
            for (name, value) in b {
                if let Ok(replacement) = value.expr() {
                    mapping.insert(self.context.symbol(name), replacement);
                }
            }
            let result = bela_core::subs::xreplace(std::slice::from_ref(e), &mapping)
                .ok()
                .and_then(|mut v| v.pop())
                .unwrap_or_else(|| e.clone());
            Value::Expr(result)
        } else {
            v.clone()
        }
    }
    fn matches(&mut self, p: &Value, v: &Value, b: &mut HashMap<String, Value>) -> Result<bool> {
        self.language_matches(p, v, b)
    }
    // Guard evaluation stays in the match continuation, so a failed guard
    // backtracks over AC alternatives rather than rejecting the entire rule.
    fn native_match(
        &mut self,
        p: &Value,
        v: &Value,
        guard: Option<&Value>,
        bindings: &mut HashMap<String, Value>,
    ) -> Result<Option<bool>> {
        if !self.defaults.is_empty() || !self.default_rules.is_empty() {
            return Ok(None);
        }
        let Value::Expr(subject) = v else {
            return Ok(None);
        };
        let c = self.context.clone();
        let mut vars = Vars::default();
        let t = pattern::normalize(&self.term(p));
        let pat = match pattern::compile(&t, &mut vars, None, &c, &|t| {
            self.native(&self.lower_runtime(t).map_err(NativeFail::Unsupported)?)
                .map_err(NativeFail::Unsupported)
        }) {
            Ok(p) => p,
            Err(_) => return Ok(None),
        };
        if t.args().len() > 32 || subject.args().len() > 32 {
            return Err("native pattern search arity limit (32)".into());
        }
        let mut bs = vec![None; vars.names.len()];
        let mut found = None;
        let result = Matcher::new(&c)
            .mat(&pat, subject, &mut bs, &mut |bs| {
                self.steps += 1;
                if self.steps > self.step_limit {
                    return Err(NativeFail::Unsupported("pattern search limit".into()));
                }
                let mut trial = bindings.clone();
                for (name, value) in vars.names.iter().zip(bs.iter()) {
                    if let Some(e) = value {
                        let value = Value::Expr(e.clone());
                        if trial.get(name).is_some_and(|v| *v != value) {
                            return Ok(false);
                        }
                        trial.insert(name.clone(), value);
                    }
                }
                if let Some(guard) = guard {
                    let g = self.substitute(guard, &trial);
                    let g = self
                        .eval(g)
                        .map_err(|f| NativeFail::Unsupported(flow_error(f)))?;
                    if g.name() != Some("True") {
                        return Ok(false);
                    }
                }
                found = Some(trial);
                Ok(true)
            })
            .map_err(|e| format!("{e:?}"))?;
        if let Some(b) = found {
            *bindings = b;
        }
        Ok(Some(result))
    }
    fn value_head<'a>(&self, v: &'a Value) -> &'a str {
        if let Some(h) = v.head() {
            return h;
        }
        match v {
            Value::Str(_) => "String",
            Value::Expr(e) => match e.node() {
                Node::Compound(bela_core::Compound::CRootOf, _) => "Root",
                Node::Func(bela_core::Func::Exp, _) => "Power",
                Node::Special(bela_core::Special::ImaginaryUnit) => "Complex",
                Node::Symbol(s) if s.name() == "I" && !self.removed_names.contains_key("I") => {
                    "Complex"
                }
                Node::Symbol(_) => "Symbol",
                Node::Number(_) => {
                    if e.to_string().contains('/') {
                        "Rational"
                    } else if e.to_string().contains('.') {
                        "Real"
                    } else {
                        "Integer"
                    }
                }
                Node::Add(_) => "Plus",
                Node::Mul(_) => "Times",
                Node::Pow(_) => "Power",
                Node::Func(bela_core::Func::Hyper, a) => math::hyper_parts(a).0,
                Node::Func(f, _) => math::func_name(*f),
                _ => "Expression",
            },
            _ => "Expression",
        }
    }
    fn replace(&mut self, d: &Definition, v: &Value) -> std::result::Result<Option<Value>, Flow> {
        let mut b = HashMap::new();
        if self.matches(&d.lhs, v, &mut b)? {
            Ok(Some(self.substitute(&d.rhs, &b)))
        } else {
            Ok(None)
        }
    }
    fn rewrite(&mut self, v: Value, rules: &[Definition]) -> Eval {
        for d in rules {
            if let Some(r) = self.replace(d, &v)? {
                return self.eval(r);
            }
        }
        if let Value::Call(h, a) = v {
            let mut out = vec![];
            for x in a {
                out.push(self.rewrite(x, rules)?);
            }
            let head = self.rewrite(*h, rules)?;
            return self.eval(Value::Call(Box::new(head), out));
        }
        if let Value::Expr(e) = &v {
            if !e.args().is_empty() {
                let expanded = self.lower_runtime(&self.term(&v))?;
                if matches!(expanded, Value::Call(..)) {
                    return self.rewrite(expanded, rules);
                }
            }
        }
        Ok(v)
    }
    fn apply_function(&mut self, f: Value, args: Vec<Value>) -> Eval {
        let a = f.args();
        if a.len() > 3 {
            return Err("Function: unsupported arguments".into());
        }
        let attrs = if let Some(v) = a.get(2) {
            let names = if v.is("List") {
                v.args()
            } else {
                std::slice::from_ref(v)
            };
            names
                .iter()
                .map(|v| match v.name() {
                    Some(
                        name @ ("HoldAll" | "HoldFirst" | "HoldRest" | "HoldAllComplete"
                        | "SequenceHold"),
                    ) => Ok(name),
                    _ => Err("Function: unsupported attribute"),
                })
                .collect::<std::result::Result<Vec<_>, _>>()?
        } else {
            vec![]
        };
        let mut prepared = vec![];
        for (i, x) in args.into_iter().enumerate() {
            let complete = attrs.contains(&"HoldAllComplete");
            let hold = complete
                || attrs.contains(&"HoldAll")
                || (i == 0 && attrs.contains(&"HoldFirst"))
                || (i > 0 && attrs.contains(&"HoldRest"));
            let x = if x.is("Evaluate") && !complete {
                self.eval(x)?
            } else if x.is("Unevaluated") && x.args().len() == 1 && !complete {
                x.args()[0].clone()
            } else if hold {
                x
            } else {
                self.eval(x)?
            };
            if x.is("Sequence") && !complete && !attrs.contains(&"SequenceHold") {
                prepared.extend_from_slice(x.args());
            } else {
                prepared.push(x);
            }
        }
        let args = prepared;
        if a.len() == 1 || (a.len() >= 2 && a[0].name() == Some("Null")) {
            let mut b = HashMap::new();
            for (i, v) in args.iter().enumerate() {
                b.insert(format!("$slot{}", i + 1), v.clone());
            }
            let body = self.slots(if a.len() == 1 { &a[0] } else { &a[1] }, &b);
            return self.eval_body(body);
        }
        if a.len() >= 2 {
            let names = if a[0].is("List") {
                a[0].args().to_vec()
            } else {
                vec![a[0].clone()]
            };
            if names.len() != args.len() {
                return Err("function arity".to_string().into());
            }
            let mut b = HashMap::new();
            for (n, v) in names.iter().zip(args) {
                b.insert(n.name().ok_or("function parameter".to_string())?.into(), v);
            }
            return self.eval_body(self.substitute(&a[1], &b));
        }
        Err("invalid Function".to_string().into())
    }
    fn slots(&self, v: &Value, b: &HashMap<String, Value>) -> Value {
        if v.is("Slot") {
            return b
                .get(&format!(
                    "$slot{}",
                    v.args().first().and_then(|v| v.integer().ok()).unwrap_or(1)
                ))
                .cloned()
                .unwrap_or_else(|| v.clone());
        }
        if v.is("Function") {
            return v.clone();
        }
        if let Value::Call(h, a) = v {
            Value::Call(h.clone(), a.iter().map(|v| self.slots(v, b)).collect())
        } else {
            v.clone()
        }
    }
}
fn flow_error(f: Flow) -> String {
    match f {
        Flow::Error(s) => s,
        _ => format!("{f:?}"),
    }
}
fn format_term(t: &T) -> String {
    with_stack(|| format_term_level(t))
}

fn format_term_level(t: &T) -> String {
    match t {
        T::App(_, a) if t.is("List") => format!(
            "{{{}}}",
            a.iter().map(format_term).collect::<Vec<_>>().join(", ")
        ),
        T::App(_, a) if t.is("Plus") => a.iter().map(format_term).collect::<Vec<_>>().join(" + "),
        T::App(_, a) if t.is("Times") => a
            .iter()
            .map(|t| {
                if t.is("Plus") {
                    format!("({})", format_term(t))
                } else {
                    format_term(t)
                }
            })
            .collect::<Vec<_>>()
            .join("*"),
        T::App(_, a) if (t.is("Rule") || t.is("RuleDelayed")) && a.len() == 2 => format!(
            "{} {} {}",
            format_term(&a[0]),
            if t.is("Rule") { "->" } else { ":>" },
            format_term(&a[1])
        ),
        T::App(_, a) if t.is("Slot") && a.len() == 1 => format!("#{}", format_term(&a[0])),
        T::App(_, a) if t.is("Function") && a.len() == 1 => format!("({})&", format_term(&a[0])),
        T::App(_, a) if t.is("Power") && a.len() == 2 && a[0].is("O") => {
            format!("{}^{}", format_term(&a[0]), format_term(&a[1]))
        }
        T::App(_, a) if t.is("Power") && a.len() == 2 => {
            format!("({})^({})", format_term(&a[0]), format_term(&a[1]))
        }
        T::App(_, a) if t.is("Rational") && a.len() == 2 => format!("{}/{}", a[0], a[1]),
        T::App(h, a) => format!(
            "{}[{}]",
            format_term(h),
            a.iter().map(format_term).collect::<Vec<_>>().join(", ")
        ),
        _ => t.to_string(),
    }
}
impl Session {
    fn builtin(&mut self, h: &str, a: &[Value]) -> std::result::Result<Option<Value>, Flow> {
        let need = |n: usize| -> std::result::Result<(), Flow> {
            if a.len() < n {
                Err(Flow::Error(format!("{h} expects at least {n} arguments")))
            } else {
                Ok(())
            }
        };
        let v = match h {
            "TagSet" | "TagSetDelayed" => {
                need(3)?;
                let tag = a[0]
                    .name()
                    .ok_or("TagSet requires a symbol".to_string())?
                    .to_owned();
                if self.attr(&tag, "Protected") {
                    return Err(format!("Set::write: Tag {tag} is Protected.").into());
                }
                let mut saved = vec![];
                for name in scope::pattern_names(&a[1]) {
                    saved.push((
                        name.clone(),
                        self.own.remove(&name),
                        self.down.remove(&name),
                        self.up.remove(&name),
                    ));
                }
                let prepared = (|| -> std::result::Result<(Value, Value), Flow> {
                    let lhs = self.definition_lhs(a[1].clone())?;
                    let rhs = if h == "TagSet" {
                        self.eval(a[2].clone())?
                    } else {
                        a[2].clone()
                    };
                    Ok((self.normalize_pattern(&lhs), rhs))
                })();
                for (n, o, d, u) in saved {
                    self.own.remove(&n);
                    self.down.remove(&n);
                    self.up.remove(&n);
                    if let Some(v) = o {
                        self.own.insert(n.clone(), v);
                    }
                    if let Some(v) = d {
                        self.down.insert(n.clone(), v);
                    }
                    if let Some(v) = u {
                        self.up.insert(n, v);
                    }
                }
                let (lhs, rhs) = prepared?;
                let key = patterns::alpha_pattern(&self.term(&lhs));
                let old_keys: Vec<_> = self
                    .up
                    .get(&tag)
                    .into_iter()
                    .flatten()
                    .map(|d| patterns::alpha_pattern(&self.term(&d.lhs)))
                    .collect();
                let defs = self.up.entry(tag).or_default();
                let mut i = 0;
                defs.retain(|_| {
                    let keep = old_keys[i] != key;
                    i += 1;
                    keep
                });
                let d = Definition {
                    lhs,
                    rhs: rhs.clone(),
                };
                let pos = defs
                    .iter()
                    .position(|old| patterns::more_specific(&d.lhs, &old.lhs))
                    .unwrap_or(defs.len());
                defs.insert(pos, d);
                if h == "TagSet" { rhs } else { self.null() }
            }
            "Set" | "SetDelayed" | "UpSet" | "UpSetDelayed" => {
                need(2)?;
                self.assign(
                    a[0].clone(),
                    a[1].clone(),
                    h == "UpSet" || h == "UpSetDelayed",
                )?;
                if h == "SetDelayed" || h == "UpSetDelayed" {
                    self.null()
                } else {
                    a[1].clone()
                }
            }
            "Clear" => {
                for x in a {
                    if let Some(n) = x.name() {
                        if self.attr(n, "Protected") {
                            return Err(format!("{n} is Protected").into());
                        }
                        self.own.remove(n);
                        self.down.remove(n);
                        self.up.remove(n);
                    }
                }
                self.null()
            }
            "OwnValues" | "DownValues" | "UpValues" => {
                need(1)?;
                let n = a[0].name().unwrap_or("");
                let defs = if h == "OwnValues" {
                    self.own
                        .get(n)
                        .map(|v| {
                            vec![Definition {
                                lhs: a[0].clone(),
                                rhs: v.clone(),
                            }]
                        })
                        .unwrap_or_default()
                } else {
                    if h == "DownValues" {
                        &self.down
                    } else {
                        &self.up
                    }
                    .get(n)
                    .cloned()
                    .unwrap_or_default()
                };
                let mut values: Vec<_> = defs
                    .into_iter()
                    .map(|d| {
                        self.call(
                            "RuleDelayed",
                            vec![self.call("HoldPattern", vec![d.lhs]), d.rhs],
                        )
                    })
                    .collect();
                if h == "DownValues" {
                    for value in self.lower_source_down_values(n) {
                        values.push(value?);
                    }
                }
                self.call("List", values)
            }
            "ClearAttributes" => {
                need(2)?;
                let name = a[0].name().ok_or("attribute target".to_string())?;
                let attrs = if a[1].is("List") {
                    a[1].args()
                } else {
                    &a[1..2]
                };
                if self.attr(name, "Locked") {
                    return Err(format!("ClearAttributes::locked: Symbol {name} is Locked.").into());
                }
                if let Some(set) = self.attrs.get_mut(name) {
                    for a in attrs {
                        if let Some(n) = a.name() {
                            set.remove(n);
                        }
                    }
                    if attrs.iter().any(|a| a.name() == Some("Temporary")) {
                        self.temporary_symbols.remove(name);
                    }
                }
                self.null()
            }
            "SetAttributes" => {
                need(2)?;
                let names = if a[0].is("List") {
                    a[0].args()
                } else {
                    &a[0..1]
                };
                let attrs = if a[1].is("List") {
                    a[1].args()
                } else {
                    &a[1..2]
                };
                for n in names {
                    let n = n.name().ok_or("attribute target".to_string())?;
                    if self.attr(n, "Locked") {
                        return Err(format!("SetAttributes::locked: Symbol {n} is Locked.").into());
                    }
                    for at in attrs {
                        if at.name() == Some("Temporary") {
                            self.temporary_symbols
                                .insert(n.into(), self.context.symbol(n));
                        }
                        self.attrs
                            .entry(n.into())
                            .or_default()
                            .insert(at.name().ok_or("attribute name".to_string())?.into());
                    }
                }
                self.null()
            }
            "Attributes" => {
                need(1)?;
                let n = a[0].name().unwrap_or("");
                let mut attrs = self
                    .attrs
                    .get(n)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .collect::<Vec<_>>();
                attrs.sort();
                self.call("List", attrs.iter().map(|s| self.sym(s)).collect())
            }
            "CompoundExpression" => {
                let mut r = self.null();
                for x in a {
                    r = self.eval(x.clone())?;
                }
                r
            }
            "Return" => {
                return Err(Flow::Return(
                    a.first().cloned().unwrap_or_else(|| self.null()),
                ));
            }
            "Break" => return Err(Flow::Break),
            "Continue" => return Err(Flow::Continue),
            "If" => {
                need(2)?;
                let t = self.eval(a[0].clone())?;
                if t.name() == Some("True") {
                    self.eval(a[1].clone())?
                } else if t.name() == Some("False") {
                    if a.len() > 2 {
                        self.eval(a[2].clone())?
                    } else {
                        self.null()
                    }
                } else if let Some(other) = a.get(3) {
                    self.eval(other.clone())?
                } else {
                    return Ok(None);
                }
            }
            "Which" => {
                if a.len() % 2 != 0 {
                    return Err("Which expects pairs".to_string().into());
                }
                let mut result = None;
                for pair in a.chunks(2) {
                    let test = self.eval(pair[0].clone())?;
                    if test.name() == Some("True") {
                        result = Some(self.eval(pair[1].clone())?);
                        break;
                    }
                    if test.name() != Some("False") {
                        return Ok(None);
                    }
                }
                result.unwrap_or_else(|| self.null())
            }
            "Switch" => {
                need(3)?;
                let subject = self.eval(a[0].clone())?;
                let mut result = self.null();
                for pair in a[1..].chunks_exact(2) {
                    if self.matches(&pair[0], &subject, &mut HashMap::new())? {
                        result = self.eval(pair[1].clone())?;
                        break;
                    }
                }
                result
            }
            "And" | "Or" => {
                let mut unknown = vec![];
                for x in a {
                    let x = self.eval(x.clone())?;
                    match x.name() {
                        Some("False") if h == "And" => return Ok(Some(self.sym("False"))),
                        Some("True") if h == "Or" => return Ok(Some(self.sym("True"))),
                        Some("True") | Some("False") => {}
                        _ => unknown.push(x),
                    }
                }
                if unknown.is_empty() {
                    self.sym(if h == "And" { "True" } else { "False" })
                } else if unknown.len() == 1 {
                    unknown.remove(0)
                } else {
                    self.call(h, unknown)
                }
            }
            "Not" => {
                need(1)?;
                if a[0].is("Not") && a[0].args().len() == 1 {
                    a[0].args()[0].clone()
                } else if a[0].name() == Some("True") {
                    self.sym("False")
                } else if a[0].name() == Some("False") {
                    self.sym("True")
                } else {
                    return Ok(None);
                }
            }
            "Equal" | "Unequal" | "Less" | "Greater" | "LessEqual" | "GreaterEqual" => {
                need(2)?;
                if a[0] == a[1] {
                    self.sym(if ["Equal", "LessEqual", "GreaterEqual"].contains(&h) {
                        "True"
                    } else {
                        "False"
                    })
                } else {
                    let (Ok(left), Ok(right)) = (self.native(&a[0]), self.native(&a[1])) else {
                        return Ok(None);
                    };
                    use bela_core::Compound;
                    let kind = match h {
                        "Equal" => Compound::Equality,
                        "Unequal" => Compound::Unequality,
                        "Less" => Compound::StrictLessThan,
                        "Greater" => Compound::StrictGreaterThan,
                        "LessEqual" => Compound::LessThan,
                        _ => Compound::GreaterThan,
                    };
                    let r = self.context.relational(kind, &left, &right)?;
                    match r.node() {
                        Node::Special(bela_core::Special::True) => self.sym("True"),
                        Node::Special(bela_core::Special::False) => self.sym("False"),
                        _ => return Ok(None),
                    }
                }
            }
            "Module" | "Block" | "With" => {
                need(2)?;
                if a[..a.len() - 1].iter().any(|v| !v.is("List")) {
                    return Err(
                        format!("{h}: unsupported binding specification; expected a list").into(),
                    );
                }
                if h == "With" && a.len() > 2 {
                    return Ok(Some(self.eval(self.call(
                        "With",
                        vec![a[0].clone(), self.call("With", a[1..].to_vec())],
                    ))?));
                }
                let mut subst = HashMap::new();
                let mut saved = vec![];
                let mut inits = vec![];
                for x in a[0].args() {
                    let delayed = h == "With" && x.is("SetDelayed");
                    let (n, init) = if x.is("Set") || delayed {
                        (x.args()[0].name(), Some(x.args()[1].clone()))
                    } else {
                        (x.name(), None)
                    };
                    let n = n.ok_or("local variable".to_string())?.to_owned();
                    let init = if delayed {
                        init
                    } else {
                        init.map(|v| self.eval(v)).transpose()?
                    };
                    inits.push((n, init));
                }
                let old_limits = (self.iteration_limit, self.recursion_limit);
                let local_iter = h == "Block" && inits.iter().any(|(n, _)| n == "$IterationLimit");
                let local_rec = h == "Block" && inits.iter().any(|(n, _)| n == "$RecursionLimit");
                for (n, init) in &inits {
                    if h == "Block"
                        && ["$IterationLimit", "$RecursionLimit"].contains(&n.as_str())
                        && let Some(value) = init
                        && value.name() != Some("Infinity")
                        && value.integer()? < 20
                    {
                        return Err(format!("{n}::limset: limit must be at least 20.").into());
                    }
                }
                for (n, init) in inits {
                    if h == "Block" {
                        saved.push((
                            n.clone(),
                            self.own.remove(&n),
                            self.down.remove(&n),
                            self.up.remove(&n),
                        ));
                        if let Some(v) = init {
                            if ["$IterationLimit", "$RecursionLimit"].contains(&n.as_str()) {
                                self.assign(self.sym(&n), v, false)?;
                            } else {
                                self.own.insert(n, v);
                            }
                        }
                    } else if h == "With" {
                        subst.insert(n, init.ok_or("With requires initializer".to_string())?);
                    } else {
                        let local = self.fresh_name(&n);
                        self.temporary_symbols
                            .insert(local.clone(), self.context.symbol(&local));
                        self.attrs
                            .entry(local.clone())
                            .or_default()
                            .insert("Temporary".into());
                        subst.insert(n, self.sym(&local));
                        if let Some(v) = init {
                            self.own.insert(local, v);
                        }
                    }
                }
                let body = self.substitute(&a[1], &subst);
                let r = self.eval(body);
                if local_iter {
                    self.iteration_limit = old_limits.0;
                }
                if local_rec {
                    self.recursion_limit = old_limits.1;
                }
                for (n, old, d, u) in saved {
                    self.own.remove(&n);
                    self.down.remove(&n);
                    self.up.remove(&n);
                    if let Some(v) = old {
                        self.own.insert(n.clone(), v);
                    }
                    if let Some(v) = d {
                        self.down.insert(n.clone(), v);
                    }
                    if let Some(v) = u {
                        self.up.insert(n, v);
                    }
                }
                match r {
                    Ok(v) | Err(Flow::Return(v)) => v,
                    Err(e) => return Err(e),
                }
            }
            "Range" => {
                need(1)?;
                let (lo, hi, step) = if a.len() == 1 {
                    (1, a[0].integer()?, 1)
                } else {
                    (
                        a[0].integer()?,
                        a[1].integer()?,
                        if a.len() > 2 { a[2].integer()? } else { 1 },
                    )
                };
                let ns = self.range(lo, hi, step)?;
                self.call("List", ns.into_iter().map(|i| self.num(i)).collect())
            }
            "Table" | "Do" => {
                need(2)?;
                let result = self.iterate(a[0].clone(), &a[1..], h == "Do")?;
                if h == "Do" { self.null() } else { result }
            }
            "Part" => {
                need(2)?;
                let mut v = a[0].clone();
                for i in &a[1..] {
                    let s = self.structure(&v)?;
                    let n = i.integer()?;
                    if n == 0 {
                        v = if let Value::Call(h, _) = s {
                            *h
                        } else {
                            self.sym(self.value_head(&v))
                        };
                        continue;
                    }
                    let len = s.args().len() as i64;
                    let index = if n < 0 { len + n } else { n - 1 };
                    v = s
                        .args()
                        .get(usize::try_from(index).unwrap_or(usize::MAX))
                        .cloned()
                        .ok_or_else(|| {
                            format!(
                                "Part::partw: Part {n} of {} does not exist.",
                                self.input_form(&v)
                            )
                        })?;
                }
                v
            }
            "Length" => {
                need(1)?;
                let len = match &a[0] {
                    Value::Expr(_) => self.structure(&a[0])?.args().len(),
                    v => v.args().len(),
                };
                self.num(len as i64)
            }
            "First" | "Rest" | "Append" => {
                need(if h == "Append" { 2 } else { 1 })?;
                let s = self.structure(&a[0])?;
                let Value::Call(head, mut xs) = s else {
                    return Err("expected nonatomic expression".to_string().into());
                };
                if h == "First" {
                    xs.first().cloned().ok_or(
                        "First::nofirst: {} has zero length and no first element.".to_string(),
                    )?
                } else {
                    if h == "Rest" {
                        if xs.is_empty() {
                            return Err(
                                "Rest::norest: Cannot take Rest of expression {} with length zero."
                                    .to_string()
                                    .into(),
                            );
                        }
                        xs.remove(0);
                    } else {
                        xs.push(a[1].clone());
                    }
                    self.eval(Value::Call(head, xs))?
                }
            }
            "Select" => {
                need(2)?;
                let s = self.structure(&a[0])?;
                let mut xs = vec![];
                for v in s.args() {
                    let r = self.eval(Value::Call(Box::new(a[1].clone()), vec![v.clone()]))?;
                    if r.name() == Some("True") {
                        xs.push(v.clone());
                    }
                }
                self.call("List", xs)
            }
            "Fold" => {
                need(3)?;
                let mut r = a[1].clone();
                for x in a[2].args() {
                    r = self.eval(Value::Call(Box::new(a[0].clone()), vec![r, x.clone()]))?;
                }
                r
            }
            "Nest" => {
                need(3)?;
                let n = a[2].integer()?;
                if !(0..=100000).contains(&n) {
                    return Err("Nest count out of range".to_string().into());
                }
                let mut r = a[1].clone();
                for _ in 0..n {
                    r = self.eval(Value::Call(Box::new(a[0].clone()), vec![r]))?;
                }
                r
            }
            "ReplaceAll" | "ReplaceRepeated" => {
                need(2)?;
                let rs = if a[1].is("List") {
                    a[1].args()
                } else {
                    &a[1..2]
                };
                let mut rules = vec![];
                for r in rs {
                    if !(r.is("Rule") || r.is("RuleDelayed")) || r.args().len() != 2 {
                        return Err("expected rule".to_string().into());
                    }
                    rules.push(Definition {
                        lhs: r.args()[0].clone(),
                        rhs: r.args()[1].clone(),
                    });
                }
                let mut v = a[0].clone();
                let mut iterations = 0;
                loop {
                    if iterations >= self.iteration_limit {
                        return Err(format!(
                            "$IterationLimit::itlim: Iteration limit of {} exceeded.",
                            self.iteration_limit
                        )
                        .into());
                    }
                    iterations += 1;
                    let next = self.rewrite(v.clone(), &rules)?;
                    if next == v || h == "ReplaceAll" {
                        break next;
                    }
                    v = next;
                }
            }
            "Print" => {
                self.printed.push(
                    a.iter()
                        .map(|v| {
                            if let Value::Str(s) = v {
                                s.clone()
                            } else {
                                self.input_form(v)
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(""),
                );
                self.null()
            }
            "FullForm" => {
                need(1)?;
                self.call("FullForm", a.to_vec())
            }
            "InputForm" => {
                need(1)?;
                self.call("InputForm", a.to_vec())
            }
            "MatchQ" => {
                need(2)?;
                let yes = self.matches(&a[1], &a[0], &mut HashMap::new())?;
                self.sym(if yes { "True" } else { "False" })
            }
            "NumericQ" => {
                need(1)?;
                self.sym(if self.numeric(&a[0]) { "True" } else { "False" })
            }
            "Identity" => {
                need(1)?;
                a[0].clone()
            }
            "Head" => {
                need(1)?;
                self.sym(self.value_head(&a[0]))
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }
    fn native_numeric(e: &Expr) -> bool {
        match e.node() {
            Node::Number(_) | Node::Compound(bela_core::Compound::CRootOf, _) => true,
            Node::Special(s) => {
                s.f64_value().is_some_and(f64::is_finite) || *s == bela_core::Special::ImaginaryUnit
            }
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(_, _) => {
                e.args().iter().all(Self::native_numeric)
            }
            _ => false,
        }
    }
    fn numeric(&self, v: &Value) -> bool {
        match v {
            Value::Expr(e) => {
                Self::native_numeric(e) || self.native(v).is_ok_and(|e| Self::native_numeric(&e))
            }
            Value::Call(h, a) => {
                self.attr(h.name().unwrap_or(""), "NumericFunction")
                    && a.iter().all(|v| self.numeric(v))
            }
            _ => false,
        }
    }
    fn structure(&self, v: &Value) -> Result<Value> {
        if let Value::Expr(_) = v {
            self.lower_runtime(&self.term(v))
        } else {
            Ok(v.clone())
        }
    }
    fn range(&self, lo: i64, hi: i64, step: i64) -> Result<Vec<i64>> {
        if step == 0 {
            return Err("zero step".into());
        }
        let mut ns = vec![];
        let mut i = lo;
        while if step > 0 { i <= hi } else { i >= hi } {
            if ns.len() >= 100000 {
                return Err("iteration size limit".into());
            }
            ns.push(i);
            let Some(next) = i.checked_add(step) else {
                break;
            };
            i = next;
        }
        Ok(ns)
    }
    fn iterate(&mut self, body: Value, specs: &[Value], discard: bool) -> Eval {
        if specs.is_empty() {
            return self.eval(body);
        }
        let spec = specs[0].args();
        if !specs[0].is("List") || !(1..=4).contains(&spec.len()) {
            return Err(
                "unsupported iterator specification: expected a list with one to four arguments"
                    .into(),
            );
        }
        let (name, values) = if spec.len() == 1 {
            let n = self.eval(spec[0].clone())?.integer()?;
            (
                None,
                self.range(1, n, 1)?
                    .into_iter()
                    .map(|i| self.num(i))
                    .collect::<Vec<_>>(),
            )
        } else {
            let n = spec[0]
                .name()
                .ok_or("iterator variable".to_string())?
                .to_owned();
            let bound = self.eval(spec[1].clone())?;
            if spec.len() == 2 && bound.is("List") {
                (Some(n), bound.args().to_vec())
            } else {
                let (lo, hi) = if spec.len() == 2 {
                    (1, bound.integer()?)
                } else {
                    (bound.integer()?, self.eval(spec[2].clone())?.integer()?)
                };
                let step = if spec.len() > 3 {
                    self.eval(spec[3].clone())?.integer()?
                } else {
                    1
                };
                (
                    Some(n),
                    self.range(lo, hi, step)?
                        .into_iter()
                        .map(|i| self.num(i))
                        .collect(),
                )
            }
        };
        let saved = name.as_ref().and_then(|n| self.own.remove(n));
        let mut out = vec![];
        let mut failure = None;
        for v in values {
            if let Some(n) = &name {
                self.own.insert(n.clone(), v);
            }
            match self.iterate(body.clone(), &specs[1..], discard) {
                Ok(v) => {
                    if !discard {
                        out.push(v)
                    }
                }
                Err(Flow::Continue) => continue,
                Err(Flow::Break) => break,
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            }
        }
        if let Some(n) = name {
            self.own.remove(&n);
            if let Some(v) = saved {
                self.own.insert(n, v);
            }
        }
        if let Some(e) = failure {
            return Err(e);
        }
        Ok(self.call("List", out))
    }
}
