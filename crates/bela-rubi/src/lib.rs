//! Rubi (Albert D. Rich's rule-based integrator) on the shared language engine.
//!
//! The first method of `integrate` (see [`install`]). The rules are read at
//! the first integral that needs them.
//!
//! Pipeline: `just/rubi/rubi_parse.py` translates Rubi's Mathematica rule files
//! into FullForm (`rules/*.m`); [`Rubi::load`] compiles each rule's
//! left-hand side into a [`Pat`] and indexes it by the classes of
//! subject it can match; [`Rubi::integrate`] selects candidate rules for
//! the integrand, matches them in Rubi's order, checks conditions and
//! evaluates the first applicable right-hand side, recursing on `Int`.

mod assumed;
mod binomial_fractions;
mod coefficients;
mod conditional;
#[cfg(test)]
mod corrected;
pub mod eval;
mod expansion;
mod exponential;
#[cfg(test)]
mod extended;
mod function_patterns;
mod gathered;
mod half_angle;
mod identity;
mod inert;
mod integrator;
mod inverse;
mod leftover;
mod normalize;
mod polynomial;
mod radicals;
mod rare_utilities;
mod rearrangement;
mod reciprocals;
pub mod shared;
mod signs;
mod special;
mod substitutions;
mod trig;
mod trig_field;
mod utilities;

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use bela_core::build::memo::Setting;
use bela_core::{Context, Expr};

use bela_language::pattern::{Binds, Matcher, Pat, Vars, compile, normalize};
use bela_language::source::{Body, LazyBody, NativeDefinition};
use bela_language::term::Term;
use eval::{Ev, Val};

pub use bela_language::NativeFail as Fail;
pub use integrator::install;

pub struct Helper {
    pub vars: Vars,
    pub pats: Vec<Pat>,
    pub cond: Option<Term>,
    pub body: Term,
}

#[derive(Default, Debug, Clone)]
pub struct Stats {
    pub rule_hits: HashMap<usize, usize>,
    pub match_attempts: usize,
    pub steps: usize,
    pub unsupported_conditions: HashMap<String, usize>,
}

/// Immutable compiled rules and their source metadata.
#[derive(Default)]
pub struct CompiledDeck {
    pub definition_source: Arc<bela_language::source::DefinitionSource>,
    /// How many rules for `Int` there are.
    pub rules: usize,
    pub helpers: HashMap<String, Vec<Helper>>,
    /// Rules the compiler could not translate, with the reason.
    pub skipped: Vec<(String, String)>,
}

pub struct Rubi {
    deck: Arc<CompiledDeck>,
    pub stats: RefCell<Stats>,
    /// Step budget per top-level call.
    pub max_steps: usize,
}

impl std::ops::Deref for Rubi {
    type Target = CompiledDeck;

    fn deref(&self) -> &CompiledDeck {
        &self.deck
    }
}

/// The rules of Rubi 4.17.3.
pub const RULES: &str = include_str!("../rules/rubi.m");

/// Rules that extend Rubi. They are consulted where Rubi's leave an integral.
pub const EXTENSION: &str = include_str!("../rules/extension.m");

/// The head under which the rules of [`EXTENSION`] are kept, so that Rubi's own
/// are tried first.
pub(crate) const EXTENDED: &str = "Rubi`ExtendedInt";

/// An independently matched exponent cannot disappear from both RHS and
/// guard unless a referenced enclosing capture preserves it. In particular,
/// accepting unrelated powers and then replacing one by twice the other is
/// not a valid substitution. Decline this unsupported source contract rather
/// than silently inventing an exponent relation that the guard never states.
fn validate_power_bindings(lhs: &Term, rhs: &Term, guard: Option<&Term>) -> Result<(), Fail> {
    fn references(t: &Term, name: &str) -> bool {
        match t {
            Term::Sym(symbol) => symbol == name,
            Term::App(head, args) => {
                references(head, name) || args.iter().any(|arg| references(arg, name))
            }
            _ => false,
        }
    }
    fn bindings(t: &Term, names: &mut Vec<String>) {
        if t.is("Pattern")
            && let Some(name) = t.args().first().and_then(Term::sym)
        {
            names.push(name.to_string());
        }
        for arg in t.args() {
            bindings(arg, names);
        }
    }
    fn visit(t: &Term, rhs: &Term, guard: Option<&Term>, enclosing: &[String]) -> Result<(), Fail> {
        let used = |name: &str| references(rhs, name) || guard.is_some_and(|g| references(g, name));
        if t.is("Pattern") && t.args().len() == 2 {
            let mut enclosing = enclosing.to_vec();
            if let Some(name) = t.args()[0].sym() {
                enclosing.push(name.to_string());
            }
            return visit(&t.args()[1], rhs, guard, &enclosing);
        }
        if t.is("Power") && t.args().len() == 2 {
            let mut names = vec![];
            bindings(&t.args()[1], &mut names);
            for name in names {
                if !used(&name) && !enclosing.iter().any(|parent| used(parent)) {
                    return Err(Fail::Unsupported(format!(
                        "power binding {name} omitted from RHS and guard"
                    )));
                }
            }
        }
        for arg in t.args() {
            visit(arg, rhs, guard, enclosing)?;
        }
        Ok(())
    }
    visit(lhs, rhs, guard, &[])
}

/// The guard with `FreeQ[p, x]` for each exponent `p` it does not test. Some
/// rules of Rubi leave the test out (1.2.1.3 #8, 3.4 #33, and 5.3.2 #23, among
/// others) and are wrong for an exponent that depends on `x`. The names `u`,
/// `v`, and `w` stand for expressions in `x` throughout Rubi, as in
/// `F_^u_` with `LinearQ[u, x]`, and are never meant as constants; nor is any
/// other exponent with that test.
fn with_constant_exponents(lhs: &Term, x: &str, guard: Option<Term>) -> Option<Term> {
    fn exponents(t: &Term, names: &mut Vec<String>) {
        if t.is("Power") && t.args().len() == 2 {
            let mut e = &t.args()[1];
            while e.is("Optional") && !e.args().is_empty() {
                e = &e.args()[0];
            }
            if e.is("Pattern")
                && let Some(name) = e.args().first().and_then(Term::sym)
                && !names.iter().any(|n| n == name)
            {
                names.push(name.into());
            }
        }
        for a in t.args() {
            exponents(a, names);
        }
    }
    fn tested(t: &Term, names: &mut Vec<String>) {
        if t.is("And") {
            for a in t.args() {
                tested(a, names);
            }
        } else if t.is("FreeQ") || t.is("LinearQ") {
            match t.args().first() {
                Some(Term::Sym(s)) => names.push(s.clone()),
                Some(list) => {
                    names.extend(list.args().iter().filter_map(Term::sym).map(str::to_owned));
                }
                None => (),
            }
        }
    }
    let (mut names, mut known) = (vec![], vec![]);
    exponents(lhs, &mut names);
    if let Some(g) = &guard {
        tested(g, &mut known);
    }
    names.retain(|n| n != x && !["u", "v", "w"].contains(&n.as_str()) && !known.contains(n));
    if names.is_empty() {
        return guard;
    }
    let mut parts: Vec<Term> = names
        .into_iter()
        .map(|n| Term::app("FreeQ", vec![Term::Sym(n), Term::Sym(x.into())]))
        .collect();
    parts.extend(guard);
    Some(if parts.len() == 1 {
        parts.pop().unwrap()
    } else {
        Term::app("And", parts)
    })
}

/// A trig trinomial substitution must preserve each matched parameter, or
/// explicitly constrain it in a value guard. FreeQ only declares independence
/// from the integration variable; it cannot justify dropping a coefficient.
/// A secant/cosecant mixture in the same trinomial requires a separate
/// substitution contract, not the uniform reciprocal-field templates.
fn validate_trig_trinomial_bindings(
    lhs: &Term,
    rhs: &Term,
    guard: Option<&Term>,
) -> Result<(), Fail> {
    fn references(t: &Term, name: &str, value_guard: bool) -> bool {
        if value_guard && t.is("FreeQ") {
            return false;
        }
        match t {
            Term::Sym(s) => s == name,
            Term::App(head, args) => {
                references(head, name, value_guard)
                    || args.iter().any(|a| references(a, name, value_guard))
            }
            _ => false,
        }
    }
    fn bindings(t: &Term, names: &mut Vec<String>) {
        if t.is("Pattern")
            && let Some(name) = t.args().first().and_then(Term::sym)
        {
            names.push(name.into());
        }
        for a in t.args() {
            bindings(a, names);
        }
    }
    fn has_subst(t: &Term) -> bool {
        t.is("Subst") || t.args().iter().any(has_subst)
    }
    fn heads(t: &Term, found: &mut std::collections::BTreeSet<String>) {
        for name in [
            "Rubi`sin", "Rubi`cos", "Rubi`tan", "Rubi`cot", "Rubi`sec", "Rubi`csc",
        ] {
            if t.is(name) {
                found.insert(name.into());
                return;
            }
        }
        for a in t.args() {
            heads(a, found);
        }
    }
    fn visit(t: &Term, rhs: &Term, guard: Option<&Term>, enclosing: &[String]) -> Result<(), Fail> {
        let used = |name: &str| {
            references(rhs, name, false) || guard.is_some_and(|g| references(g, name, true))
        };
        if t.is("Pattern") && t.args().len() == 2 {
            let mut enclosing = enclosing.to_vec();
            if let Some(name) = t.args()[0].sym() {
                enclosing.push(name.into());
            }
            return visit(&t.args()[1], rhs, guard, &enclosing);
        }
        if t.is("Power") && t.args().len() == 2 {
            let base = &t.args()[0];
            if base.is("Plus") && base.args().len() >= 3 {
                let mut found = std::collections::BTreeSet::new();
                heads(base, &mut found);
                if !found.is_empty() {
                    if found.contains("Rubi`sec") && found.contains("Rubi`csc") {
                        return Err(Fail::Unsupported(
                            "mixed reciprocal trig trinomial substitution not audited".into(),
                        ));
                    }
                    let mut names = vec![];
                    bindings(base, &mut names);
                    for name in names {
                        if !used(&name) && !enclosing.iter().any(|parent| used(parent)) {
                            return Err(Fail::Unsupported(format!(
                                "trig trinomial binding {name} omitted from RHS and value guard"
                            )));
                        }
                    }
                }
            }
        }
        for a in t.args() {
            visit(a, rhs, guard, enclosing)?;
        }
        Ok(())
    }
    if has_subst(rhs) {
        visit(lhs, rhs, guard, &[])
    } else {
        Ok(())
    }
}

/// Reciprocal trig substitution cannot distribute an unrestricted principal
/// power across a variable denominator. For example, sqrt(q/t^4) need not be
/// sqrt(q)/t^2 at complex t. Decline these unsupported trinomial templates;
/// neither the polynomial exponent relation nor an integer inner power
/// establishes the missing outer-power branch contract.
fn validate_reciprocal_trig_branches(
    lhs: &Term,
    rhs: &Term,
    guard: Option<&Term>,
) -> Result<(), Fail> {
    fn has_head(t: &Term, head: &str) -> bool {
        t.is(head) || t.args().iter().any(|a| has_head(a, head))
    }
    fn references(t: &Term, name: &str) -> bool {
        t.sym() == Some(name) || t.args().iter().any(|a| references(a, name))
    }
    fn integer_guard(t: &Term, name: &str) -> bool {
        (t.is("IntegerQ") && t.args().len() == 1 && t.args()[0].sym() == Some(name))
            || (t.is("And") && t.args().iter().any(|a| integer_guard(a, name)))
    }
    fn moved_power(t: &Term, name: &str) -> bool {
        (t.is("Power")
            && t.args().len() == 2
            && t.args()[1].sym() != Some(name)
            && references(&t.args()[1], name))
            || t.args().iter().any(|a| moved_power(a, name))
    }
    fn substituted(t: &Term, head: &str, name: &str) -> bool {
        (t.is("Subst")
            && t.args().len() == 3
            && has_head(&t.args()[2], head)
            && moved_power(&t.args()[0], name))
            || t.args().iter().any(|a| substituted(a, head, name))
    }
    fn bindings(t: &Term, names: &mut Vec<String>) {
        if t.is("Pattern")
            && let Some(name) = t.args().first().and_then(Term::sym)
        {
            names.push(name.into());
        }
        for arg in t.args() {
            bindings(arg, names);
        }
    }
    fn visit(t: &Term, lhs: &Term, rhs: &Term, guard: Option<&Term>) -> Result<(), Fail> {
        if t.is("Power") && t.args().len() == 2 {
            let base = &t.args()[0];
            if base.is("Plus") && base.args().len() >= 3 {
                let mut names = vec![];
                bindings(&t.args()[1], &mut names);
                for name in names {
                    if guard.is_some_and(|g| integer_guard(g, &name)) {
                        continue;
                    }
                    for (original, reciprocal, active) in [
                        ("Rubi`tan", "Rubi`cot", "Cot"),
                        ("Rubi`cot", "Rubi`tan", "Tan"),
                    ] {
                        if has_head(base, original)
                            && has_head(lhs, reciprocal)
                            && (substituted(rhs, active, &name)
                                || substituted(rhs, reciprocal, &name))
                        {
                            return Err(Fail::Unsupported(format!(
                                "branch-sensitive reciprocal trig power {name} without integer guard"
                            )));
                        }
                    }
                }
            }
        }
        for arg in t.args() {
            visit(arg, lhs, rhs, guard)?;
        }
        Ok(())
    }
    visit(lhs, lhs, rhs, guard)
}

/// Subintegrals may use pattern parameters, declared locals and their own
/// integration variables, but never undeclared scalar globals. Checking the
/// template avoids accidental capture when an input coefficient happens to
/// have the same spelling as a broken source RHS name.
fn validate_subintegral_names(rhs: &Term, parameters: &[String]) -> Result<(), Fail> {
    let mut bound = parameters.to_vec();
    fn declare(t: &Term, names: &mut Vec<String>) {
        let args = t.args();
        if ["Module", "With", "Block", "Function"]
            .iter()
            .any(|head| t.is(head))
            && (!t.is("Function") || args.len() >= 2)
            && let Some(locals) = args.first()
        {
            let locals = if locals.is("List") {
                locals.args()
            } else {
                std::slice::from_ref(locals)
            };
            for local in locals {
                if let Some(name) = local
                    .sym()
                    .or_else(|| local.args().first().and_then(Term::sym))
                {
                    names.push(name.to_string());
                }
            }
        }
        if ["Int", "IntHide", "Subst", "Pattern"]
            .iter()
            .any(|head| t.is(head))
        {
            let index = if t.is("Pattern") { 0 } else { 1 };
            if let Some(name) = args.get(index).and_then(Term::sym) {
                names.push(name.to_string());
            }
        }
        if ["Sum", "Product", "Table"].iter().any(|head| t.is(head)) {
            for iterator in args.iter().skip(1) {
                if let Some(name) = iterator.args().first().and_then(Term::sym) {
                    names.push(name.to_string());
                }
            }
        }
        for arg in args {
            declare(arg, names);
        }
    }
    fn scalar_names(t: &Term, names: &[String]) -> Result<(), Fail> {
        if let Some(name) = t.sym()
            && !names.iter().any(|bound| bound == name)
            && !["E", "I", "Pi", "True", "False"].contains(&name)
            && bela_language::functions::func_of(name).is_none()
        {
            return Err(Fail::Unsupported(format!(
                "undeclared subintegral parameter {name}"
            )));
        }
        for arg in t.args() {
            scalar_names(arg, names)?;
        }
        Ok(())
    }
    fn visit(t: &Term, names: &[String]) -> Result<(), Fail> {
        if (t.is("Int") || t.is("IntHide"))
            && let Some(integrand) = t.args().first()
        {
            scalar_names(integrand, names)?;
        }
        for arg in t.args() {
            visit(arg, names)?;
        }
        Ok(())
    }
    declare(rhs, &mut bound);
    visit(rhs, &bound)
}

/// Rules compiled once per process.
struct Embedded {
    context: Context,
    settings: Setting,
    deck: Arc<CompiledDeck>,
}

impl Embedded {
    fn compile(load: fn(&Context) -> Result<Rubi, String>) -> Result<Self, String> {
        // The first integration could be inside an evaluation override or
        // near its recursion limit. Compile on a fresh thread with neither.
        std::thread::Builder::new()
            .name("rubi-compile".into())
            .spawn(move || {
                let context = Context::new();
                let settings = Setting::of(&context);
                let stamp = bela_core::build::func::eval_stamp();
                let deck = load(&context)?.deck;
                if stamp.is_none() || stamp != bela_core::build::func::eval_stamp() {
                    return Err("embedded Rubi compilation hit an evaluation limit".into());
                }
                Ok(Self {
                    context,
                    settings,
                    deck,
                })
            })
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|_| "embedded Rubi compilation panicked".to_owned())?
    }
}

/// The compiled rules for a use in `c`; `None` when its settings differ from the
/// ones they were compiled under.
fn for_context(compiled: &Result<Embedded, String>, c: &Context) -> Option<Result<Rubi, String>> {
    match compiled {
        Ok(shared) => (c.options() == shared.context.options()
            && Setting::of(&shared.context) == shared.settings)
            .then(|| Ok(Rubi::from_deck(shared.deck.clone()))),
        Err(e) => Some(Err(e.clone())),
    }
}

impl Rubi {
    fn from_deck(deck: Arc<CompiledDeck>) -> Self {
        Self {
            deck,
            stats: RefCell::new(Stats::default()),
            max_steps: 2000,
        }
    }

    /// The rules compiled once per process, with fresh integration state.
    /// They hold expressions evaluated under the default settings, so under
    /// others the caller compiles its own.
    pub fn embedded(c: &Context) -> Result<Self, String> {
        Self::shared(c).unwrap_or_else(|| Self::load_as(c, RULES, "Int", 0, Bodies::Later))
    }

    /// The rules compiled once per process; `None` when `c` or the current
    /// settings differ from the ones they were compiled under.
    pub(crate) fn shared(c: &Context) -> Option<Result<Self, String>> {
        static EMBEDDED: OnceLock<Result<Embedded, String>> = OnceLock::new();
        let compiled = EMBEDDED.get_or_init(|| {
            Embedded::compile(|c| Self::load_as(c, RULES, "Int", 0, Bodies::Later))
        });
        for_context(compiled, c)
    }

    /// The same for the rules of [`EXTENSION`].
    pub(crate) fn extension(c: &Context) -> Option<Result<Self, String>> {
        /// Above the numbers of Rubi's rules.
        const FIRST: usize = 100_000;
        static EXTENDING: OnceLock<Result<Embedded, String>> = OnceLock::new();
        let compiled = EXTENDING.get_or_init(|| {
            Embedded::compile(|c| Self::load_as(c, EXTENSION, EXTENDED, FIRST, Bodies::Later))
        });
        for_context(compiled, c)
    }

    /// Compile the FullForm rule text produced by `just/rubi/rubi_parse.py`.
    pub fn load(c: &Context, src: &str) -> Result<Rubi, String> {
        Self::load_as(c, src, "Int", 0, Bodies::Now)
    }

    /// Compile rules for `Int` and keep them under the name `kept`. A line
    /// `(* rule ... *)` names the rule after it, which is its section then. The
    /// rules are numbered from `first`.
    fn load_as(
        c: &Context,
        src: &str,
        kept: &str,
        first: usize,
        bodies: Bodies,
    ) -> Result<Rubi, String> {
        let mut rubi = Self::from_deck(Arc::default());
        let mut source = bela_language::source::DefinitionSource::default();
        let mut section = String::new();
        for line in src.lines() {
            let line = line.trim();
            if let Some(s) = line
                .strip_prefix("(* section ")
                .or_else(|| line.strip_prefix("(* rule "))
            {
                section = s.trim_end_matches(" *)").to_string();
                continue;
            }
            if line.is_empty() || line.starts_with("(*") {
                continue;
            }
            let (lhs, text) = bela_language::term::parse_definition(line)?;
            let lhs = trig::qualify(lhs);
            let read = || Ok::<_, String>(trig::qualify(bela_language::term::parse(text)?));
            let ordinal = first + rubi.rules + rubi.skipped.len();
            if lhs.is("Int") {
                let several = function_patterns::has_any(&lhs);
                if bodies == Bodies::Later && !several {
                    let later = LazyBody::later(text, later_body);
                    let compiled = rubi.compile_rule(c, lhs, later, &section, ordinal);
                    rubi.keep(&mut source, kept, &section, ordinal, compiled);
                    continue;
                }
                let t = Term::app("SetDelayed", vec![lhs, read()?]);
                for (i, t) in function_patterns::instances(t).into_iter().enumerate() {
                    let Term::App(_, parts) = t else { continue };
                    let [lhs, rhs] = <[Term; 2]>::try_from(parts).expect("two sides");
                    let ordinal = ordinal + i;
                    let compiled = rubi.compile_checked(c, lhs, &rhs, &section, ordinal);
                    rubi.keep(&mut source, kept, &section, ordinal, compiled);
                }
            } else if let Some(name) = lhs.head().map(str::to_owned) {
                let t = Term::app("SetDelayed", vec![lhs, read()?]);
                let compiled = rubi.compile_helper(c, &t);
                let deck = Arc::get_mut(&mut rubi.deck).unwrap();
                match compiled {
                    Ok(h) => {
                        let body = Body {
                            rhs: h.body.clone(),
                            guard: h.cond.clone(),
                            constant: vec![],
                        };
                        let def = NativeDefinition {
                            lhs: t.args()[0].clone(),
                            body: body.into(),
                            accepts: h.pats.first().and_then(Pat::classes),
                            patterns: h.pats.clone(),
                            vars: h.vars.clone(),
                            prebind: vec![],
                            needs: vec![],
                            section: section.clone(),
                            ordinal: usize::MAX,
                        };
                        source
                            .down_values
                            .entry(name.clone())
                            .or_default()
                            .push(def);
                        deck.helpers.entry(name).or_default().push(h);
                    }
                    Err(e) => deck.skipped.push((name, format!("{e:?}"))),
                }
            }
        }
        Arc::get_mut(&mut rubi.deck).unwrap().definition_source = Arc::new(source);
        Ok(rubi)
    }

    /// Keep a compiled rule under the name `kept`, or the reason why there is
    /// none.
    fn keep(
        &mut self,
        source: &mut bela_language::source::DefinitionSource,
        kept: &str,
        section: &str,
        ordinal: usize,
        compiled: Result<NativeDefinition, Fail>,
    ) {
        let deck = Arc::get_mut(&mut self.deck).expect("the deck is not shared yet");
        match compiled {
            Ok(def) => {
                deck.rules += 1;
                let rules = source.down_values.entry(kept.into()).or_default();
                rules.push(def);
            }
            Err(e) => deck
                .skipped
                .push((format!("{section} #{ordinal}"), format!("{e:?}"))),
        }
    }

    fn literal(&self, c: &Context, t: &Term) -> Result<Expr, Fail> {
        let names: Vec<String> = Vec::new();
        let binds: Binds = Vec::new();
        let mut ev = Ev {
            rubi: self,
            c,
            names: &names,
            binds: &binds,
            locals: Vec::new(),
            depth: 0,
        };
        ev.expr(t)
    }

    fn compile_rule(
        &self,
        c: &Context,
        lhs: Term,
        body: LazyBody,
        section: &str,
        ordinal: usize,
    ) -> Result<NativeDefinition, Fail> {
        let mut vars = Vars::default();
        let x = vars.id(variable(&lhs)?);
        let integrand = normalize(lhs.args()[0].clone());
        let pat = compile(&integrand, &mut vars, None, c, &|t| self.literal(c, t))?;
        let typed = Pat::Var {
            id: x,
            default: None,
            head: Some(bela_language::pattern::HeadTest::Symbol),
        };
        Ok(NativeDefinition {
            lhs,
            body,
            accepts: pat.classes(),
            needs: pat.required_factor_classes(),
            patterns: vec![pat, typed],
            vars,
            prebind: vec![1],
            section: section.to_string(),
            ordinal,
        })
    }

    /// The same with the right-hand side `rhs`, which has to be valid.
    fn compile_checked(
        &self,
        c: &Context,
        lhs: Term,
        rhs: &Term,
        section: &str,
        ordinal: usize,
    ) -> Result<NativeDefinition, Fail> {
        let none = LazyBody::later("", later_body);
        let mut def = self.compile_rule(c, lhs, none, section, ordinal)?;
        def.body = rule_body(&def, rhs)?.into();
        Ok(def)
    }

    fn compile_helper(&self, c: &Context, t: &Term) -> Result<Helper, Fail> {
        let lhs = &t.args()[0];
        let mut vars = Vars::default();
        let lit = |t: &Term| self.literal(c, t);
        let pats = lhs
            .args()
            .iter()
            .map(|a| compile(&normalize(a.clone()), &mut vars, None, c, &lit))
            .collect::<Result<_, _>>()?;
        let (body, cond) = split_condition(&t.args()[1]);
        Ok(Helper {
            vars,
            pats,
            cond,
            body,
        })
    }

    pub fn apply_helper(
        &self,
        c: &Context,
        h: &Helper,
        xs: &[Expr],
        depth: usize,
    ) -> Result<Option<Val>, Fail> {
        let m = Matcher::new(c);
        let mut b: Binds = vec![None; h.vars.names.len()];
        let mut out = None;
        eval::match_args(&m, &h.pats, xs, &mut b, &mut |b: &mut Binds| {
            let mut ev = Ev {
                rubi: self,
                c,
                names: &h.vars.names,
                binds: b,
                locals: Vec::new(),
                depth,
            };
            if let Some(cond) = &h.cond
                && !ev.truth(cond)?
            {
                return Ok(false);
            }
            match ev.eval(&h.body) {
                Ok(v) => {
                    out = Some(v);
                    Ok(true)
                }
                Err(Fail::NoMatch) => Ok(false),
                Err(e) => Err(e),
            }
        })?;
        Ok(out)
    }

    /// Integrate `u` with respect to `x`.
    pub fn integrate(&self, c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
        shared::integrate(self, None, c, u, x)
    }
}

/// When the right-hand sides of rules are read and checked.
#[derive(Clone, Copy, PartialEq)]
enum Bodies {
    Now,
    /// When a rule first matches: for the embedded rules, which are all valid.
    Later,
}

/// The name of the variable in `Int[f, x_Symbol]`.
fn variable(lhs: &Term) -> Result<&str, Fail> {
    lhs.args()
        .get(1)
        .and_then(|x| x.args().first()?.sym())
        .ok_or_else(|| Fail::Unsupported("x pattern".into()))
}

/// The body of the rule `def` with the right-hand side `rhs`, if it is valid.
fn rule_body(def: &NativeDefinition, rhs: &Term) -> Result<Body, Fail> {
    let xname = variable(&def.lhs)?;
    let integrand = normalize(def.lhs.args()[0].clone());
    let (rhs, cond) = split_condition(rhs);
    let rhs = conditional::generic(rhs, xname, cond.as_ref());
    validate_power_bindings(&integrand, &rhs, cond.as_ref())?;
    validate_trig_trinomial_bindings(&integrand, &rhs, cond.as_ref())?;
    validate_reciprocal_trig_branches(&integrand, &rhs, cond.as_ref())?;
    validate_subintegral_names(&rhs, &def.vars.names)?;
    // After validation: a guard added here is no use of the exponent.
    let guard = with_constant_exponents(&integrand, xname, cond);
    Ok(Body {
        constant: constant_names(&def.vars, 0, guard.as_ref()),
        rhs,
        guard,
    })
}

/// [`rule_body`] from the text of the right-hand side. One that isn't valid
/// never applies.
fn later_body(def: &NativeDefinition, text: &str) -> Body {
    let rhs = bela_language::term::parse(text).map(trig::qualify);
    let body = rhs.map_err(Fail::Unsupported);
    body.and_then(|rhs| rule_body(def, &rhs))
        .unwrap_or_else(|_| Body {
            rhs: Term::Sym("False".into()),
            guard: Some(Term::Sym("False".into())),
            constant: vec![false; def.vars.names.len()],
        })
}

pub(crate) fn split_condition(t: &Term) -> (Term, Option<Term>) {
    if t.is("Condition") {
        (t.args()[0].clone(), Some(t.args()[1].clone()))
    } else {
        (t.clone(), None)
    }
}

/// For each name whether the condition is false unless its value is free of the
/// variable with the number `x`: whether `FreeQ` with it is a part of an `And`.
fn constant_names(vars: &Vars, x: usize, cond: Option<&Term>) -> Vec<bool> {
    let mut constant = vec![false; vars.names.len()];
    let mut parts: Vec<&Term> = cond.into_iter().collect();
    while let Some(part) = parts.pop() {
        if part.is("And") {
            parts.extend(part.args());
        } else if part.is("FreeQ")
            && let [free, of] = part.args()
            && of.sym() == Some(vars.names[x].as_str())
        {
            let free = if free.is("List") {
                free.args()
            } else {
                std::slice::from_ref(free)
            };
            for name in free.iter().filter_map(Term::sym) {
                if let Some(i) = vars.names.iter().position(|n| n == name) {
                    constant[i] = true;
                }
            }
        }
    }
    constant
}

fn leaf_count(e: &Expr) -> usize {
    1 + e.args().iter().map(leaf_count).sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rules whose right-hand sides are read later are the same, and those
    /// that are found not to be supported only then never apply.
    #[test]
    fn rules_read_later_are_the_rules() {
        bela_engine::install_all();
        let c = Context::new();
        for (text, kept) in [(RULES, "Int"), (EXTENSION, EXTENDED)] {
            let [now, later] = [Bodies::Now, Bodies::Later]
                .map(|bodies| Rubi::load_as(&c, text, kept, 7, bodies).unwrap());
            let rules = |r: &Rubi| r.definition_source.down_values[kept].clone();
            let now_rules = rules(&now);
            let mut expected = now_rules.iter().peekable();
            let mut unsupported = 0;
            for late in rules(&later) {
                let body = late.body();
                let Some(rule) = expected.next_if(|r| r.ordinal == late.ordinal) else {
                    assert_eq!(body.guard, Some(Term::Sym("False".into())));
                    unsupported += 1;
                    continue;
                };
                assert_eq!((&rule.section, &rule.lhs), (&late.section, &late.lhs));
                let b = rule.body();
                assert!(b.rhs == body.rhs && b.guard == body.guard && b.constant == body.constant);
            }
            assert!(expected.next().is_none() && now_rules.len() > 300);
            assert_eq!(now.skipped.len(), later.skipped.len() + unsupported);
        }
    }

    #[test]
    fn only_a_required_freedom_marks_a_constant() {
        let marked = |cond: &str| {
            let mut vars = Vars::default();
            let x = vars.id("x");
            for name in ["a", "b", "u"] {
                vars.id(name);
            }
            let cond = bela_language::term::parse(cond).unwrap();
            let constant = constant_names(&vars, x, Some(&cond));
            let names = vars.names.iter().zip(constant).filter(|(_, k)| *k);
            names.map(|(n, _)| n.clone()).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(marked("FreeQ[List[a,b],x]"), "a b");
        assert_eq!(marked("And[IGtQ[a,0],And[FreeQ[b,x],FreeQ[u,a]]]"), "b");
        assert_eq!(marked("Or[FreeQ[a,x],FreeQ[b,x]]"), "");
        assert_eq!(marked("Not[FreeQ[a,x]]"), "");
    }
}
