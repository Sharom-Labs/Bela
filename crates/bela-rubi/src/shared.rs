//! Rubi-specific driver and native utilities on the shared language engine.
//! Rule matching, guards, lexical forms and RHS evaluation belong to that engine.
use crate::{
    Fail, Rubi, Stats,
    eval::{Ev, Val},
};
use bela_core::{Context, Expr, Node};
use bela_language::{Session, Value, pattern::Binds, term::Term};
use std::collections::{HashMap, HashSet};

struct Runtime {
    stack: Vec<Expr>,
    // Direct child calls already attempted by each current Int frame. This
    // only suppresses duplicate speculative representation fallbacks; it is
    // not a cache of results or failures across changing language scopes.
    attempted: Vec<HashSet<(Expr, Expr)>>,
    steps: usize,
    max_steps: usize,
    /// Whether the rules that extend Rubi are there too.
    extended: bool,
    /// With them, what has come out for the integrals so far: a reduction meets
    /// the same ones again and again. How often a limit or a cycle has ended one:
    /// an integral is only kept as open without that.
    known: HashMap<(Expr, Expr), Value>,
    ended: usize,
}
fn runtime(s: &mut Session) -> &mut Runtime {
    s.extension_state::<Runtime>()
        .expect("Rubi runtime installed")
}
pub fn install(s: &mut Session) {
    s.declare_native_symbol("Int");
    s.set_native_hook(hook);
}
pub(crate) fn attach(s: &mut Session, r: &Rubi, extension: Option<&Rubi>) {
    s.install_definition_source(r.definition_source.clone());
    if let Some(e) = extension {
        s.install_definition_source(e.definition_source.clone());
    }
    s.set_extension_state(Box::new(Runtime {
        stack: vec![],
        attempted: vec![],
        steps: 0,
        max_steps: r.max_steps,
        extended: extension.is_some(),
        known: HashMap::new(),
        ended: 0,
    }));
    install(s);
}
/// As if `u` were being integrated, for a test of one rule.
#[cfg(test)]
pub(crate) fn enter(s: &mut Session, u: &Expr) {
    runtime(s).stack.push(u.clone());
}
pub fn integrate(
    r: &Rubi,
    extension: Option<&Rubi>,
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> Result<Expr, Fail> {
    let mut s = Session::with_context(c.clone());
    attach(&mut s, r, extension);
    let call = s.call_value("Int", vec![Value::Expr(u.clone()), Value::Expr(x.clone())]);
    let result = s
        .evaluate_value(call)
        .map_err(Fail::Unsupported)
        .and_then(|v| s.native_expression(&v).map_err(Fail::NoRule));
    *r.stats.borrow_mut() = Stats {
        steps: runtime(&mut s).steps,
        match_attempts: s.source_stats.attempts,
        rule_hits: s.source_stats.hits.clone(),
        unsupported_conditions: s.source_stats.declined.clone(),
    };
    result
}
/// The antiderivative of `u` by one rule of the `extension` for all of it.
pub(crate) fn whole(
    r: &Rubi,
    extension: &Rubi,
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> Result<Expr, Fail> {
    let mut s = Session::with_context(c.clone());
    attach(&mut s, r, Some(extension));
    runtime(&mut s).stack.push(u.clone());
    let a = [Value::Expr(u.clone()), Value::Expr(x.clone())];
    let found = by_extension(&mut s, &a, x).map_err(Fail::Unsupported)?;
    let found = found.ok_or_else(|| Fail::NoRule(u.to_string()))?;
    s.native_expression(&found).map_err(Fail::NoRule)
}
fn hook(s: &mut Session, h: &str, a: &[Value]) -> Result<Option<Value>, String> {
    if h == "Int" {
        if a.len() != 2 {
            return Err("Int expects an integrand and a symbol".into());
        }
        if s.extension_state::<Runtime>().is_none() {
            let r = Rubi::embedded(&s.context)?;
            attach(s, &r, None);
        }
        let u = s.native_expression(&a[0])?;
        let x = s.native_expression(&a[1])?;
        if !matches!(x.node(), Node::Symbol(_)) {
            return Err("Int variable must be a symbol".into());
        }
        let rt = runtime(s);
        if rt.stack.is_empty() {
            rt.steps = 0;
        }
        if let Some(parent) = rt.attempted.last_mut() {
            parent.insert((u.clone(), x.clone()));
        }
        rt.steps += 1;
        if rt.steps > rt.max_steps
            || rt.stack.len() > 80
            || super::leaf_count(&u) > 4000
            || rt.stack.contains(&u)
        {
            rt.ended += 1;
            return Ok(Some(s.call_value("Int", a.to_vec())));
        }
        let key = (u.clone(), x.clone());
        if let Some(known) = rt.known.get(&key) {
            return Ok(Some(known.clone()));
        }
        let (extended, ended) = (rt.extended, rt.ended);
        rt.stack.push(u.clone());
        rt.attempted.push(HashSet::new());
        let out = drive(s, a, &u, &x);
        runtime(s).stack.pop();
        runtime(s).attempted.pop();
        let out = out?;
        if extended && (runtime(s).ended == ended || !contains_int(s, &out)) {
            runtime(s).known.insert(key, out.clone());
        }
        // Check every subintegral, not only the outer call: a surrounding
        // coefficient may otherwise mask the same unbound RHS symbol.
        // Rubi returns a fixed primitive, without fresh arbitrary constants.
        if !contains_int(s, &out)
            && let Ok(primitive) = s.native_expression(&out)
        {
            let parameters = s.context.free_symbols(&u);
            if s.context
                .free_symbols(&primitive)
                .iter()
                .any(|symbol| symbol != &x && !parameters.contains(symbol))
            {
                *s.source_stats
                    .declined
                    .entry("primitive introduced independent parameters".into())
                    .or_default() += 1;
                return Ok(Some(s.call_value("Int", a.to_vec())));
            }
        }
        if runtime(s).stack.is_empty() {
            if contains_inert(s, &out) {
                // Private normal forms may not escape a public Int call.
                // A failed inert subintegral must preserve the caller's input,
                // not leak a partial expression containing private functions.
                if !contains_int(s, &out)
                    && let Ok(primitive) = s.native_expression(&out)
                {
                    let primitive =
                        crate::trig::activate(&s.context, &primitive).map_err(|e| e.to_string())?;
                    if nonfinite(&primitive) {
                        *s.source_stats
                            .declined
                            .entry("non-finite activated primitive".into())
                            .or_default() += 1;
                        return Ok(Some(s.call_value("Int", a.to_vec())));
                    }
                    return Ok(Some(Value::Expr(primitive)));
                }
                return Ok(Some(s.call_value("Int", a.to_vec())));
            }
            return Ok(Some(out));
        }
        return Ok(Some(out));
    }
    if s.extension_state::<Runtime>().is_none() || runtime(s).stack.is_empty() {
        return Ok(None);
    }
    // Private Rubi trig heads denote the same analytic functions, but core
    // intentionally treats arbitrary named functions as opaque. Activate
    // only Rubi's scoped heads at this utility boundary, during Int, before
    // delegating the actual differentiation to core. Ordinary frontend D
    // and user-defined lowercase functions keep their existing semantics.
    if h == "D"
        && a.len() == 2
        && let (Ok(u), Ok(x)) = (s.native_expression(&a[0]), s.native_expression(&a[1]))
        && matches!(x.node(), Node::Symbol(_))
        && crate::trig::contains_inert(&u)
    {
        let active = crate::trig::activate(&s.context, &u).map_err(|e| e.to_string())?;
        let derivative = bela_core::diff::diff(&active, &x).map_err(|e| e.to_string())?;
        return Ok(Some(Value::Expr(derivative)));
    }
    if [
        "", // An intermediate curried derivative head has no symbol name.
        "Derivative",
        "MatchQ",
        "Rational",
        "hyper",
        "Plus",
        "Times",
        "Power",
        "Sqrt",
        "List",
        "Module",
        "With",
        "Block",
        "Set",
        "SetDelayed",
        "Condition",
        "If",
        "And",
        "Or",
        "Not",
        "D",
        "Sum",
        "Function",
        "CompoundExpression",
        "ReplaceAll",
        "ReplaceRepeated",
    ]
    .contains(&h)
    {
        return Ok(None);
    }
    // Public math heads keep the frontend's documented argument adapters
    // (notably two-argument Log and incomplete Gamma).
    if s.is_system_symbol(h) && bela_language::functions::func_of(h).is_some() {
        return Ok(None);
    }
    if h == "CannotIntegrate" || h == "Unintegrable" {
        return Ok(Some(s.call_value("Int", a.to_vec())));
    }
    if h == "IntHide" {
        return s.evaluate_value(s.call_value("Int", a.to_vec())).map(Some);
    }
    // The argument is the result of an integral, which may be left as it is.
    if h == "IntegralFreeQ" && a.len() == 1 {
        let free = !contains_int(s, &a[0]);
        return Ok(Some(s.symbol_value(if free { "True" } else { "False" })));
    }
    // Unresolved integrals belong to the shared driver, not the utility Ev's
    // cross-check-only Int implementation. Keep them held, including under Star.
    if a.iter().any(|v| contains_int(s, v)) {
        return Ok(None);
    }
    // Bind native atoms directly, including those nested in held arithmetic.
    // Reprinting e.g. Uppergamma as Gamma loses its native function identity.
    // Do not descend into arbitrary structural calls: their lexical binders and
    // patterns must keep the common evaluator's held representation.
    let mut names = vec![];
    let mut binds: Binds = vec![];
    fn held(s: &Session, v: &Value, names: &mut Vec<String>, binds: &mut Binds) -> Term {
        match v {
            Value::Expr(e) => {
                // A name of the language, not a symbol of the integrand. `I` is
                // still one in a rule's product with an integral.
                if matches!(e.node(), Node::Symbol(_))
                    && let Term::Sym(name) = s.held_term(v)
                    && ["Min", "Max", "SumBaseQ", "True", "False", "I"].contains(&name.as_str())
                {
                    return Term::Sym(name);
                }
                let n = format!("$rubi_argument_{}", names.len());
                names.push(n.clone());
                binds.push(Some(e.clone()));
                Term::Sym(n)
            }
            Value::Str(t) => Term::Str(t.clone()),
            Value::Call(head, args)
                if s.held_term(head).sym().is_some_and(|h| {
                    h == "List"
                        || (["Plus", "Times", "Power", "Rational", "Sqrt", "Star"].contains(&h)
                            && !s.held_term(v).contains_pattern())
                }) =>
            {
                Term::App(
                    Box::new(s.held_term(head)),
                    args.iter().map(|v| held(s, v, names, binds)).collect(),
                )
            }
            _ => s.held_term(v),
        }
    }
    let args = a
        .iter()
        .map(|v| held(s, v, &mut names, &mut binds))
        .collect();
    let term = Term::app(h, args);
    let c = s.context.clone();
    let empty = Rubi::load(&c, "")?;
    let mut ev = Ev {
        rubi: &empty,
        c: &c,
        names: &names,
        binds: &binds,
        locals: vec![],
        depth: 0,
    };
    fn value(s: &Session, v: Val) -> Value {
        match v {
            Val::E(e) => Value::Expr(e),
            Val::B(b) => s.symbol_value(if b { "True" } else { "False" }),
            Val::L(a) => s.call_value("List", a.into_iter().map(|v| value(s, v)).collect()),
        }
    }
    match ev.eval(&term) {
        Ok(v) => Ok(Some(value(s, v))),
        Err(Fail::Unsupported(e)) => {
            if s.is_system_symbol(h) {
                Ok(None)
            } else {
                // An unavailable utility makes this source rule inapplicable;
                // it is not a false predicate and must not abort other rules
                // or the shared driver's exact fallback. Retain the real reason.
                *s.source_stats
                    .declined
                    .entry(format!("unsupported Rubi utility {h}: {e}"))
                    .or_default() += 1;
                Err("native source: condition failed".into())
            }
        }
        Err(Fail::NoMatch) => Err("native source: condition failed".into()),
        Err(e) => Err(e.to_string()),
    }
}
fn contains_inert(s: &Session, v: &Value) -> bool {
    match v {
        Value::Expr(e) => crate::trig::contains_inert(e),
        Value::Call(head, args) => {
            s.held_term(head)
                .sym()
                .is_some_and(crate::trig::is_inert_head)
                || contains_inert(s, head)
                || args.iter().any(|arg| contains_inert(s, arg))
        }
        _ => false,
    }
}

pub(crate) fn contains_int(s: &Session, v: &Value) -> bool {
    match v {
        Value::Call(head, args) => {
            s.held_term(head).sym() == Some("Int") || args.iter().any(|arg| contains_int(s, arg))
        }
        _ => false,
    }
}
fn representation_untried(s: &mut Session, u: &Expr, x: &Expr) -> bool {
    !runtime(s)
        .attempted
        .last()
        .is_some_and(|calls| calls.contains(&(u.clone(), x.clone())))
}

pub(crate) fn contains_derivative(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(bela_core::Compound::Derivative, _))
        || e.args().iter().any(contains_derivative)
}

/// The antiderivative of `u` by the rules that extend Rubi, if they are there.
/// Most of them are written to come last: they take whatever has their form,
/// also where a rule of Rubi has the better answer. So they are only asked
/// where Rubi's own rules leave an integral.
fn by_extension(s: &mut Session, a: &[Value], x: &Expr) -> Result<Option<Value>, String> {
    if !runtime(s).extended {
        return Ok(None);
    }
    let Some(v) = s.apply_definition_sources(crate::EXTENDED, a)? else {
        return Ok(None);
    };
    if contains_int(s, &v) {
        return Ok(None);
    }
    let Ok(e) = s.native_expression(&v) else {
        return Ok(Some(v));
    };
    if nonfinite(&e) {
        return Ok(None);
    }
    let gathered = crate::gathered::gathered(&s.context, &e, x);
    Ok(Some(gathered.map_or(v, Value::Expr)))
}

fn drive(s: &mut Session, a: &[Value], u: &Expr, x: &Expr) -> Result<Value, String> {
    let scalar_normalized =
        crate::eval::normalize_inert_scalar_content(&s.context, u, x).map_err(|e| e.to_string())?;
    if scalar_normalized != *u {
        return s.evaluate_value(s.call_value(
            "Int",
            vec![Value::Expr(scalar_normalized), Value::Expr(x.clone())],
        ));
    }
    let normalized =
        crate::eval::normalize_monomial_poles(&s.context, u, x).map_err(|e| e.to_string())?;
    if normalized != *u {
        return s.evaluate_value(
            s.call_value("Int", vec![Value::Expr(normalized), Value::Expr(x.clone())]),
        );
    }
    let named = crate::reciprocals::named(&s.context, u, x).map_err(|e| e.to_string())?;
    if named != *u {
        return s
            .evaluate_value(s.call_value("Int", vec![Value::Expr(named), Value::Expr(x.clone())]));
    }
    if let Ok(Some(form)) = crate::exponential::like_terms_collected(&s.context, u, x)
        && form != *u
    {
        return s
            .evaluate_value(s.call_value("Int", vec![Value::Expr(form), Value::Expr(x.clone())]));
    }
    if let Some(form) =
        crate::reciprocals::beside_others(&s.context, u, x).map_err(|e| e.to_string())?
    {
        return s
            .evaluate_value(s.call_value("Int", vec![Value::Expr(form), Value::Expr(x.clone())]));
    }
    if let Some((coefficient, rest)) =
        crate::eval::split_free_factor(&s.context, u, x).map_err(|e| e.to_string())?
    {
        let primitive =
            s.evaluate_value(s.call_value("Int", vec![Value::Expr(rest), Value::Expr(x.clone())]))?;
        if !contains_int(s, &primitive)
            && let Ok(primitive) = s.native_expression(&primitive)
        {
            let product = s
                .context
                .mul(vec![coefficient.clone(), primitive])
                .map_err(|e| e.to_string())?;
            if !nonfinite(&product) {
                return Ok(Value::Expr(product));
            }
        }
        if contains_int(s, &primitive) {
            // The rest may cancel in a sum.
            return Ok(s.call_value("Times", vec![Value::Expr(coefficient), primitive]));
        }
        return Ok(s.call_value("Int", a.to_vec()));
    }
    // Linearity must also run before matching sums supplied by a rule RHS,
    // not only sums produced by the driver's own expansion fallback.
    if let Node::Add(terms) = u.node()
        && !crate::eval::free_of(u, x)
    {
        // Derivative product and quotient rules match the whole sum. Ordinary
        // inputs retain the existing linearity-first path.
        if terms.iter().any(contains_derivative)
            && let Some(v) = s.apply_definition_sources("Int", a)?
            && !contains_int(s, &v)
            && let Ok(e) = s.native_expression(&v)
            && !nonfinite(&e)
        {
            return Ok(v);
        }
        let mut parts = Vec::new();
        for term in terms.iter() {
            parts.push(s.evaluate_value(s.call_value(
                "Int",
                vec![Value::Expr(term.clone()), Value::Expr(x.clone())],
            ))?);
        }
        let sum = crate::leftover::sum(s, parts)?;
        if contains_int(s, &sum)
            && let Some(v) = by_extension(s, a, x)?
        {
            return Ok(v);
        }
        return Ok(sum);
    }
    if let Some(expanded) =
        crate::eval::split_affine_pole_numerator(&s.context, u, x).map_err(|e| e.to_string())?
    {
        return s.evaluate_value(
            s.call_value("Int", vec![Value::Expr(expanded), Value::Expr(x.clone())]),
        );
    }
    if let Ok(Some(expanded)) = crate::expansion::in_powers_of_the_pole(&s.context, u, x)
        && expanded != *u
    {
        return s.evaluate_value(
            s.call_value("Int", vec![Value::Expr(expanded), Value::Expr(x.clone())]),
        );
    }
    for method in [
        crate::expansion::exponential_of_fraction,
        crate::half_angle::integrate,
    ] {
        if let Ok(Some(primitive)) = method(&s.context, u, x) {
            return Ok(Value::Expr(primitive));
        }
    }
    if let Ok(Some(form)) = crate::inert::root_of_secant_square(&s.context, u, x)
        && representation_untried(s, &form, x)
    {
        let candidate =
            s.evaluate_value(s.call_value("Int", vec![Value::Expr(form), Value::Expr(x.clone())]))?;
        if !contains_int(s, &candidate) {
            return Ok(candidate);
        }
    }
    let mut unresolved = None;
    if let Some(v) = s.apply_definition_sources("Int", a)? {
        // Degenerate rule specializations must never escape as an infinite or
        // indeterminate primitive. Preserve the unevaluated integral instead.
        if let Ok(e) = s.native_expression(&v)
            && nonfinite(&e)
        {
            *s.source_stats
                .declined
                .entry("non-finite primitive".into())
                .or_default() += 1;
            return Ok(s.call_value("Int", a.to_vec()));
        }
        if !contains_int(s, &v) {
            return Ok(v);
        }
        // A valid source normalization can expose an integral outside the
        // current coverage. Retain that unresolved value, but still try the
        // driver's exact expansion fallback on the original input.
        unresolved = Some(v);
    }
    if let Some(v) = by_extension(s, a, x)? {
        return Ok(v);
    }
    // Active-head rules get first refusal. If they cannot close the integral,
    // try the equivalent private-head representation so polynomial prefactors
    // can reach inert Rubi rules too. Do not widen FunctionOfTrigOfLinearQ:
    // its substitution predicate must still reject explicit x dependence.
    let inert = crate::inert::deactivate_all(&s.context, u, x)
        .and_then(|inert| crate::inert::canonical(&s.context, &inert, x));
    if let Ok(inert) = inert
        && inert != *u
        && !crate::eval::free_of(&inert, x)
        && representation_untried(s, &inert, x)
    {
        let candidate = s.evaluate_value(
            s.call_value("Int", vec![Value::Expr(inert), Value::Expr(x.clone())]),
        )?;
        if !contains_int(s, &candidate) {
            return Ok(candidate);
        }
    }
    if let Ok(Some(form)) = crate::inert::secant_form(&s.context, u, x)
        && form != *u
        && representation_untried(s, &form, x)
    {
        let candidate =
            s.evaluate_value(s.call_value("Int", vec![Value::Expr(form), Value::Expr(x.clone())]))?;
        if !contains_int(s, &candidate) {
            return Ok(candidate);
        }
    }
    if let Node::Add(ts) = u.node() {
        let mut parts = vec![];
        for t in ts {
            parts.push(s.evaluate_value(
                s.call_value("Int", vec![Value::Expr(t.clone()), Value::Expr(x.clone())]),
            )?)
        }
        return crate::leftover::sum(s, parts);
    }
    let v = crate::eval::expand_integrand(&s.context, u, x).map_err(|e| e.to_string())?;
    if v != *u {
        if let Node::Add(terms) = v.node() {
            let mut parts = Vec::new();
            for term in terms.iter() {
                parts.push(s.evaluate_value(s.call_value(
                    "Int",
                    vec![Value::Expr(term.clone()), Value::Expr(x.clone())],
                ))?);
            }
            return crate::leftover::sum(s, parts);
        }
        return s.evaluate_value(s.call_value("Int", vec![Value::Expr(v), Value::Expr(x.clone())]));
    }
    for form in [
        crate::expansion::with_constant_term,
        crate::expansion::rational_denominator,
    ] {
        if let Ok(Some(form)) = form(&s.context, u, x)
            && representation_untried(s, &form, x)
        {
            let candidate = s.evaluate_value(
                s.call_value("Int", vec![Value::Expr(form), Value::Expr(x.clone())]),
            )?;
            if !contains_int(s, &candidate) {
                return Ok(candidate);
            }
        }
    }
    Ok(unresolved.unwrap_or_else(|| s.call_value("Int", a.to_vec())))
}

// Unregularized pFq has a pole at a nonpositive integer denominator
// parameter unless its series terminates before reaching that pole. Keep
// this at the Rubi primitive boundary: a formal special-function node is
// allowed in core, but cannot certify a finite antiderivative here.
fn singular_hypergeometric(e: &Expr) -> bool {
    let Node::Func(bela_core::Func::Hyper, args) = e.node() else {
        return false;
    };
    let (upper, lower, _) = bela_core::build::hyper_node::hyper_parts(args);
    lower.iter().any(|parameter| {
        let Some(pole) = crate::eval::int_of(parameter) else {
            return false;
        };
        if pole > num_bigint::BigInt::from(0) {
            return false;
        }
        !upper.iter().any(|parameter| {
            crate::eval::int_of(parameter).is_some_and(|termination| {
                termination <= num_bigint::BigInt::from(0) && termination >= pole
            })
        })
    })
}

fn nonfinite(e: &Expr) -> bool {
    singular_hypergeometric(e)
        || matches!(
            e.node(),
            Node::Special(
                bela_core::Special::NaN
                    | bela_core::Special::ComplexInfinity
                    | bela_core::Special::Infinity
                    | bela_core::Special::NegativeInfinity
            )
        )
        || e.args().iter().any(nonfinite)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inert_integer_poles_strip_content_without_root_rewrites() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let a = c.symbol("a");
        let sin = crate::trig::inert(&c, "Rubi`sin", &x).unwrap();
        let coefficient = c
            .mul(vec![c.integer(2), c.pow(&a, &c.integer(2)).unwrap()])
            .unwrap();
        let base = c
            .add(vec![
                coefficient.clone(),
                c.mul(vec![coefficient.clone(), sin.clone()]).unwrap(),
            ])
            .unwrap();
        let input = c.pow(&base, &c.integer(-2)).unwrap();
        let expected = c
            .mul(vec![
                c.pow(&coefficient, &c.integer(-2)).unwrap(),
                c.pow(&c.add(vec![c.one(), sin.clone()]).unwrap(), &c.integer(-2))
                    .unwrap(),
            ])
            .unwrap();
        let normalize = |u: &Expr| crate::eval::normalize_inert_scalar_content(&c, u, &x).unwrap();
        assert_eq!(normalize(&input), expected);
        assert_eq!(normalize(&expected), expected);
        let root = c.pow(&base, &c.rational(1, 2).unwrap()).unwrap();
        assert_eq!(normalize(&root), root);
        let large_power = c.pow(&base, &c.integer(-65)).unwrap();
        assert_eq!(normalize(&large_power), large_power);
        let argument = c
            .add(vec![
                c.integer(2),
                c.mul(vec![c.integer(2), x.clone()]).unwrap(),
            ])
            .unwrap();
        let inert = crate::trig::inert(&c, "Rubi`sin", &argument).unwrap();
        assert_eq!(normalize(&inert), inert);
        let active = c
            .func(bela_core::Func::Sin, std::slice::from_ref(&x))
            .unwrap();
        let ordinary = c
            .add(vec![
                coefficient.clone(),
                c.mul(vec![coefficient, active]).unwrap(),
            ])
            .unwrap();
        assert_eq!(normalize(&ordinary), ordinary);
    }

    #[test]
    fn inert_scalar_rescaling_cycle_declines_before_step_budget() {
        bela_engine::install_all();
        let c = Context::new();
        let mut r = Rubi::load(&c, "SetDelayed[Int[Power[Plus[Pattern[a,Blank[]],Times[Pattern[b,Blank[]],sin[Pattern[z,Blank[]]]]],-2],Pattern[z,Blank[Symbol]]],Times[4,Int[Power[Plus[Times[2,a],Times[2,b,sin[z]]],-2],z]]]").unwrap();
        assert!(r.skipped.is_empty(), "{:?}", r.skipped);
        r.max_steps = 25;
        let x = c.symbol("x");
        let sin = crate::trig::inert(&c, "Rubi`sin", &x).unwrap();
        let base = c
            .add(vec![
                c.symbol("a"),
                c.mul(vec![c.symbol("b"), sin]).unwrap(),
            ])
            .unwrap();
        let input = c.pow(&base, &c.integer(-2)).unwrap();
        assert!(r.integrate(&c, &input, &x).is_err());
        assert!(
            (3..12).contains(&r.stats.borrow().steps),
            "{:?}",
            r.stats.borrow()
        );
    }

    #[test]
    fn primitive_rejects_new_parameters_but_allows_existing_ones_and_variable() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::load(
            &c,
            "SetDelayed[Int[Pattern[v,Blank[]],Pattern[x,Blank[Symbol]]],Times[q,x]]",
        )
        .unwrap();
        let x = c.symbol("x");
        assert!(r.integrate(&c, &c.one(), &x).is_err());
        let q = c.symbol("q");
        let primitive = r.integrate(&c, &q, &x).unwrap();
        assert_eq!(bela_core::diff::diff(&primitive, &x).unwrap(), q);
        let product = c.mul(vec![q, x.clone()]).unwrap();
        assert!(r.integrate(&c, &product, &x).is_err());
        let constant = Rubi::load(&c, "SetDelayed[Int[1,Pattern[x,Blank[Symbol]]],x]").unwrap();
        assert_eq!(constant.integrate(&c, &c.one(), &x).unwrap(), x);
    }

    #[test]
    fn independent_power_binding_requires_usage_or_preserving_capture() {
        bela_engine::install_all();
        let lhs = bela_language::term::parse(
            "Plus[Power[x,Pattern[n,Blank[]]],Power[x,Pattern[n2,Blank[]]]]",
        )
        .unwrap();
        let rhs = bela_language::term::parse("Power[x,Plus[n,1]]").unwrap();
        assert!(crate::validate_power_bindings(&lhs, &rhs, None).is_err());
        let guard = bela_language::term::parse("EqQ[n2,Times[2,n]]").unwrap();
        assert!(crate::validate_power_bindings(&lhs, &rhs, Some(&guard)).is_ok());
        let captured = Term::app("Pattern", vec![Term::Sym("u".into()), lhs]);
        assert!(crate::validate_power_bindings(&captured, &Term::Sym("u".into()), None).is_ok());
        let c = Context::new();
        let bad = Rubi::load(&c, "SetDelayed[Int[Power[Pattern[x,Blank[]],Pattern[n,Blank[]]],Pattern[x,Blank[Symbol]]],x]").unwrap();
        assert_eq!(bad.skipped.len(), 1);
        assert!(bad.skipped[0].1.contains("power binding n omitted"));
    }

    #[test]
    fn trig_trinomial_coefficients_cannot_disappear_through_freeq() {
        bela_engine::install_all();
        for name in ["c", "coefficient"] {
            let lhs = bela_language::term::parse(&format!("Power[Plus[Pattern[a,Blank[]],Times[Pattern[b,Blank[]],Power[Rubi`sec[x],n]],Times[Pattern[{name},Blank[]],Power[Rubi`sec[x],Times[2,n]]]],p]")).unwrap();
            let missing =
                bela_language::term::parse("Subst[Int[Power[Plus[a,Times[b,t]],p],t],t,Cos[x]]")
                    .unwrap();
            let free = bela_language::term::parse(&format!("FreeQ[List[a,b,{name}],x]")).unwrap();
            assert!(
                crate::validate_trig_trinomial_bindings(&lhs, &missing, Some(&free))
                    .unwrap_err()
                    .to_string()
                    .contains("omitted")
            );
            let constrained = bela_language::term::parse(&format!(
                "And[FreeQ[List[a,b,{name}],x],EqQ[{name},0]]"
            ))
            .unwrap();
            assert!(
                crate::validate_trig_trinomial_bindings(&lhs, &missing, Some(&constrained)).is_ok()
            );
            let complete = bela_language::term::parse(&format!(
                "Subst[Int[Power[Plus[{name},Times[b,t],Times[a,Power[t,2]]],p],t],t,Cos[x]]"
            ))
            .unwrap();
            assert!(crate::validate_trig_trinomial_bindings(&lhs, &complete, Some(&free)).is_ok());
            let captured = Term::app("Pattern", vec![Term::Sym("u".into()), lhs]);
            let retained = bela_language::term::parse("Subst[Int[u,t],t,Cos[x]]").unwrap();
            assert!(crate::validate_trig_trinomial_bindings(&captured, &retained, None).is_ok());
        }
    }

    #[test]
    fn mixed_trig_trinomial_substitution_requires_separate_contract() {
        bela_engine::install_all();
        let lhs = bela_language::term::parse(
            "Power[Plus[a,Times[b,Power[Rubi`csc[x],n]],Times[c,Power[Rubi`sec[x],Times[2,n]]]],p]",
        )
        .unwrap();
        let rhs = bela_language::term::parse(
            "Subst[Int[Power[Plus[a,Times[b,t],Times[c,Power[t,2]]],p],t],t,Cot[x]]",
        )
        .unwrap();
        assert!(
            crate::validate_trig_trinomial_bindings(&lhs, &rhs, None)
                .unwrap_err()
                .to_string()
                .contains("mixed reciprocal trig")
        );
        let ordinary_mixed = bela_language::term::parse(
            "Power[Plus[a,Times[b,Rubi`sin[x]],Times[c,Rubi`cos[x]]],p]",
        )
        .unwrap();
        assert!(crate::validate_trig_trinomial_bindings(&ordinary_mixed, &rhs, None).is_ok());
        // Plain source transformations are not classified as substitutions.
        assert!(crate::validate_trig_trinomial_bindings(&lhs, &lhs, None).is_ok());
    }

    #[test]
    fn reciprocal_trinomial_substitution_requires_outer_integer_guard() {
        bela_engine::install_all();
        let lhs = "Times[Power[Rubi`cot[x],Pattern[m,Blank[]]],Power[Plus[a,Times[b,Power[Rubi`tan[x],n]],Times[c,Power[Rubi`tan[x],n2]]],Pattern[p,Blank[]]]]";
        let rhs = "Subst[Int[Times[Power[t,Plus[m,Times[-2,n,p]]],Power[Plus[c,Times[b,Power[t,n]],Times[a,Power[t,Times[2,n]]]],p]],t],t,Cot[x]]";
        for reverse in [false, true] {
            let exchange = |text: &str| {
                if reverse {
                    text.replace("Rubi`tan", "TEMP")
                        .replace("Rubi`cot", "Rubi`tan")
                        .replace("TEMP", "Rubi`cot")
                        .replace("Cot[", "TEMP[")
                        .replace("Tan[", "Cot[")
                        .replace("TEMP[", "Tan[")
                } else {
                    text.to_owned()
                }
            };
            let lhs = bela_language::term::parse(&exchange(lhs)).unwrap();
            let rhs = bela_language::term::parse(&exchange(rhs)).unwrap();
            let check = |guard: Option<&str>| {
                let guard = guard.map(|text| bela_language::term::parse(text).unwrap());
                crate::validate_reciprocal_trig_branches(&lhs, &rhs, guard.as_ref())
            };
            assert!(check(None).is_err());
            assert!(check(Some("IntegerQ[Times[Rational[1,2],n]]")).is_err());
            assert!(check(Some("Not[IntegerQ[p]]")).is_err());
            assert!(check(Some("Or[IntegerQ[p],IntegerQ[n]]")).is_err());
            assert!(check(Some("And[IntegerQ[p],IntegerQ[n]]")).is_ok());
        }
    }

    #[test]
    fn source_subintegrals_reject_undeclared_scalar_names_before_capture() {
        bela_engine::install_all();
        let bad = bela_language::term::parse("Int[Times[u,x],x]").unwrap();
        assert!(crate::validate_subintegral_names(&bad, &["x".into()]).is_err());
        assert!(crate::validate_subintegral_names(&bad, &["x".into(), "u".into()]).is_ok());
        let local = bela_language::term::parse("Module[List[Set[u,2]],Int[Times[u,x],x]]").unwrap();
        assert!(crate::validate_subintegral_names(&local, &["x".into()]).is_ok());
        let subst = bela_language::term::parse("Subst[Int[Power[t,2],t],t,x]").unwrap();
        assert!(crate::validate_subintegral_names(&subst, &["x".into()]).is_ok());
        let c = Context::new();
        let broken = Rubi::load(
            &c,
            "SetDelayed[Int[Pattern[v,Blank[]],Pattern[x,Blank[Symbol]]],Int[Times[u,x],x]]",
        )
        .unwrap();
        assert_eq!(broken.skipped.len(), 1);
        assert!(
            broken.skipped[0]
                .1
                .contains("undeclared subintegral parameter u")
        );
    }

    #[test]
    fn held_arithmetic_keeps_native_special_function_nodes() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::load(&c, "").unwrap();
        let mut s = Session::with_context(c.clone());
        attach(&mut s, &r, None);
        let x = c.symbol("x");
        runtime(&mut s).stack.push(x.clone());
        for f in [bela_core::Func::Uppergamma, bela_core::Func::Besselj] {
            let atom = c.func(f, &[c.symbol("a"), x.clone()]).unwrap();
            let coefficient = c.symbol("Pi");
            let term = c.mul(vec![coefficient.clone(), x.clone()]).unwrap();
            let expected = c.add(vec![atom.clone(), term]).unwrap();
            let held = s.call_value(
                "Plus",
                vec![
                    Value::Expr(atom),
                    s.call_value(
                        "Times",
                        vec![Value::Expr(coefficient), Value::Expr(x.clone())],
                    ),
                ],
            );
            let output = hook(&mut s, "SimplifyIntegrand", &[held, Value::Expr(x.clone())])
                .unwrap()
                .unwrap();
            assert_eq!(s.native_expression(&output).unwrap(), expected, "{f:?}");
        }
    }

    #[test]
    fn unresolved_integrals_stay_on_the_common_engine() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::load(&c, "").unwrap();
        let mut s = Session::with_context(c.clone());
        attach(&mut s, &r, None);
        let x = c.symbol("x");
        runtime(&mut s).stack.push(x.clone());
        let gamma = c
            .func(bela_core::Func::Uppergamma, &[c.symbol("a"), x.clone()])
            .unwrap();
        let integral = s.call_value("Int", vec![Value::Expr(gamma), Value::Expr(x.clone())]);
        for head in ["Star", "InverseFunctionFreeQ"] {
            assert!(
                hook(&mut s, head, &[integral.clone(), Value::Expr(x.clone())])
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn trig_deactivation_cannot_leak_private_heads_from_public_int() {
        bela_engine::install_all();
        let c = Context::new();
        let generic = "SetDelayed[Int[Pattern[u,Blank[]],Pattern[x,Blank[Symbol]]],Condition[Int[DeactivateTrig[u,x],x],FunctionOfTrigOfLinearQ[u,x]]]";
        let x = c.symbol("x");
        let sin = c
            .func(bela_core::Func::Sin, std::slice::from_ref(&x))
            .unwrap();
        let incomplete = Rubi::load(&c, generic).unwrap();
        let mut session = Session::with_context(c.clone());
        attach(&mut session, &incomplete, None);
        let call = session.call_value(
            "Int",
            vec![Value::Expr(sin.clone()), Value::Expr(x.clone())],
        );
        let held = session.evaluate_value(call).unwrap();
        assert_eq!(session.held_term(&held).to_string(), "Int[Sin[x],x]");
        assert!(incomplete.integrate(&c, &sin, &x).is_err());
        let complete = Rubi::load(&c, &format!("{generic}\nSetDelayed[Int[sin[Pattern[x,Blank[]]],Pattern[x,Blank[Symbol]]],Times[-1,cos[x]]]" )).unwrap();
        let primitive = complete.integrate(&c, &sin, &x).unwrap();
        assert!(!crate::trig::contains_inert(&primitive));
        assert_eq!(bela_core::diff::diff(&primitive, &x).unwrap(), sin);
    }

    #[test]
    fn rubi_differentiation_activates_only_private_trig_heads_during_int() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for (active, inert, function) in [
            ("Sin", "sin", bela_core::Func::Sin),
            ("Cos", "cos", bela_core::Func::Cos),
        ] {
            for (phase, frequency) in [(0, 1), (1, 2)] {
                let source = format!(
                    "SetDelayed[Int[{active}[Pattern[t,Blank[]]],Pattern[x,Blank[Symbol]]],Times[-1,Power[{frequency},-2],D[{inert}[t],x]]]"
                );
                let r = Rubi::load(&c, &source).unwrap();
                let argument = c
                    .add(vec![
                        c.integer(phase),
                        c.mul(vec![c.integer(frequency), x.clone()]).unwrap(),
                    ])
                    .unwrap();
                let input = c.func(function, &[argument]).unwrap();
                let primitive = r.integrate(&c, &input, &x).unwrap();
                assert!(!crate::trig::contains_inert(&primitive));
                assert_eq!(bela_core::diff::diff(&primitive, &x).unwrap(), input);
            }
        }
        let mut s = Session::with_context(c.clone());
        attach(&mut s, &Rubi::load(&c, "").unwrap(), None);
        let private = crate::trig::inert(&c, "Rubi`sin", &x).unwrap();
        assert!(
            hook(&mut s, "D", &[Value::Expr(private), Value::Expr(x)])
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn exact_trig_membership_utilities_are_scoped_to_rubi_integration() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let source = "SetDelayed[Int[Pattern[u,Blank[]],Pattern[x,Blank[Symbol]]],Condition[Times[Power[2,-1],Power[x,2]],And[TrigQ[Sin],InertTrigQ[sin,csc,sin],InertReciprocalQ[cos,sec]]]]";
        let r = Rubi::load(&c, source).unwrap();
        assert!(r.skipped.is_empty());
        let primitive = r.integrate(&c, &x, &x).unwrap();
        assert_eq!(bela_core::diff::diff(&primitive, &x).unwrap(), x);
        let rejected = Rubi::load(&c, &source.replace("sin,csc,sin", "sin,cos,sin")).unwrap();
        assert!(rejected.integrate(&c, &x, &x).is_err());
        let mut session = Session::with_context(c.clone());
        attach(&mut session, &r, None);
        for name in ["TrigQ", "InertTrigQ", "InertReciprocalQ"] {
            assert!(
                hook(&mut session, name, &[Value::Expr(c.symbol("Sin"))])
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn the_root_of_a_secant_square_gives_a_function_of_the_tangent() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::embedded(&c).unwrap();
        let x = c.symbol("x");
        for (f, answer) in [
            (bela_core::Func::Sec, "asinh(tan(x))"),
            (bela_core::Func::Csc, "-asinh(cot(x))"),
        ] {
            let square = c
                .pow(&c.func(f, std::slice::from_ref(&x)).unwrap(), &c.integer(2))
                .unwrap();
            let u = c.pow(&square, &c.rational(1, 2).unwrap()).unwrap();
            assert_eq!(r.integrate(&c, &u, &x).unwrap().to_string(), answer);
        }
    }

    #[test]
    fn inert_trig_patterns_use_the_shared_native_named_function_matcher() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::load(
            &c,
            "SetDelayed[Int[Times[sin[Pattern[x,Blank[]]],cos[Pattern[x,Blank[]]]],Pattern[x,Blank[Symbol]]],Times[Power[2,-1],Power[Sin[x],2]]]",
        )
        .unwrap();
        assert!(r.skipped.is_empty(), "{:?}", r.skipped);
        let x = c.symbol("x");
        let u = c
            .mul(vec![
                crate::trig::inert(&c, "Rubi`sin", &x).unwrap(),
                crate::trig::inert(&c, "Rubi`cos", &x).unwrap(),
            ])
            .unwrap();
        let primitive = r.integrate(&c, &u, &x).unwrap();
        let active = crate::trig::activate(&c, &u).unwrap();
        assert_eq!(bela_core::diff::diff(&primitive, &x).unwrap(), active);
        assert_eq!(r.stats.borrow().rule_hits.values().sum::<usize>(), 1);
        assert_eq!(r.integrate(&c, &active, &x).unwrap(), primitive);
    }

    #[test]
    fn rubi_integral_constructor_spellings_keep_native_function_identity() {
        bela_engine::install_all();
        use bela_core::Func;
        let c = Context::new();
        let x = c.symbol("x");
        for (head, function, numerator) in [
            ("SinIntegral", Func::Si, Func::Sin),
            ("CosIntegral", Func::Ci, Func::Cos),
            ("SinhIntegral", Func::Shi, Func::Sinh),
            ("CoshIntegral", Func::Chi, Func::Cosh),
        ] {
            let r = Rubi::load(
                &c,
                &format!("SetDelayed[Int[Pattern[u,Blank[]],Pattern[x,Blank[Symbol]]],{head}[x]]"),
            )
            .unwrap();
            let integrand = c
                .div(&c.func(numerator, std::slice::from_ref(&x)).unwrap(), &x)
                .unwrap();
            let primitive = r.integrate(&c, &integrand, &x).unwrap();
            assert_eq!(
                primitive,
                c.func(function, std::slice::from_ref(&x)).unwrap()
            );
            assert_eq!(bela_core::diff::diff(&primitive, &x).unwrap(), integrand);
        }
    }

    #[test]
    fn polynomial_weighted_active_trig_reaches_private_head_rules() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::load(&c, "SetDelayed[Int[Times[Pattern[x,Blank[]],sin[Pattern[x,Blank[]]]],Pattern[x,Blank[Symbol]]],Plus[Sin[x],Times[-1,x,Cos[x]]]]").unwrap();
        let x = c.symbol("x");
        let u = c
            .mul(vec![
                x.clone(),
                c.func(bela_core::Func::Sin, std::slice::from_ref(&x))
                    .unwrap(),
            ])
            .unwrap();
        assert!(crate::trig::same_linear_argument(&c, &u, &x).unwrap());
        let primitive = r.integrate(&c, &u, &x).unwrap();
        assert!(!crate::trig::contains_inert(&primitive));
        let derivative = bela_core::diff::diff(&primitive, &x).unwrap();
        let residual = c.add(vec![derivative, c.neg(&u).unwrap()]).unwrap();
        assert_eq!(
            crate::eval::expand_integrand(&c, &residual, &x).unwrap(),
            c.zero()
        );
    }

    #[test]
    fn unsupported_native_rhs_declines_the_rule_not_the_integral() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::load(
            &c,
            "SetDelayed[Int[Pattern[u,Blank[]],Pattern[x,Blank[Symbol]]],UnavailableRubiUtility[u,x]]\nSetDelayed[Int[Pattern[u,Blank[]],Pattern[x,Blank[Symbol]]],Times[Power[x,2],Power[2,-1]]]",
        )
        .unwrap();
        let x = c.symbol("x");
        let primitive = r.integrate(&c, &x, &x).unwrap();
        assert_eq!(bela_core::diff::diff(&primitive, &x).unwrap(), x);
        assert!(
            r.stats
                .borrow()
                .unsupported_conditions
                .keys()
                .any(|key| key.contains("UnavailableRubiUtility"))
        );
    }

    #[test]
    fn shared_sum_keeps_native_coefficient_indices_held() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::load(
            &c,
            "SetDelayed[Int[Pattern[u,Blank[]],Pattern[x,Blank[Symbol]]],Sum[Times[Coeff[u,x,k],Power[x,Plus[k,1]],Power[Plus[k,1],-1]],List[k,0,Times[3,Power[2,-1]]]]]",
        )
        .unwrap();
        let x = c.symbol("x");
        let u = bela_parsing::sympy::parse_expr(&c, "a+b*x").unwrap();
        let primitive = r.integrate(&c, &u, &x).unwrap();
        let derivative = bela_core::diff::diff(&primitive, &x).unwrap();
        let residual = c
            .add(vec![derivative, c.mul(vec![c.integer(-1), u]).unwrap()])
            .unwrap();
        assert!(c.expand(&residual).unwrap().is_zero(), "{primitive}");
    }

    #[test]
    fn replacement_heads_stay_on_the_common_evaluator_inside_int() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for head in ["ReplaceAll", "ReplaceRepeated"] {
            let source = format!(
                "SetDelayed[Int[Pattern[u,Blank[]],Pattern[x,Blank[Symbol]]],{head}[Times[Power[y,2],Power[2,-1]],Rule[y,x]]]"
            );
            let r = Rubi::load(&c, &source).unwrap();
            let primitive = r.integrate(&c, &x, &x).unwrap();
            assert_eq!(bela_core::diff::diff(&primitive, &x).unwrap(), x, "{head}");
        }
    }

    #[test]
    fn hypergeometric_poles_preserve_finite_terminating_series() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for lower in -3..=2 {
            for degree in 0..=5 {
                let upper = c.tuple(&[c.integer(-degree), c.integer(2)]).unwrap();
                let denominator = c.tuple(&[c.integer(lower)]).unwrap();
                let value = c
                    .func(bela_core::Func::Hyper, &[upper, denominator, x.clone()])
                    .unwrap();
                assert_eq!(
                    nonfinite(&value),
                    lower <= 0 && degree > -lower,
                    "lower={lower}, degree={degree}, value={value}"
                );
            }
        }
        let upper = c.tuple(&[c.integer(1), c.integer(2)]).unwrap();
        let denominator = c.tuple(&[c.integer(0)]).unwrap();
        let pole = c
            .func(bela_core::Func::Hyper, &[upper, denominator, x])
            .unwrap();
        assert!(nonfinite(&pole));
    }

    #[test]
    fn declines_singular_hypergeometric_rule_specializations() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::load(&c, "SetDelayed[Int[Pattern[u,Blank[]],Pattern[x,Blank[Symbol]]],Hypergeometric2F1[1,-1,0,x]]").unwrap();
        let x = c.symbol("x");
        let u = c
            .func(bela_core::Func::Sin, std::slice::from_ref(&x))
            .unwrap();
        assert!(matches!(r.integrate(&c, &u, &x), Err(Fail::NoRule(_))));
        assert_eq!(
            r.stats
                .borrow()
                .unsupported_conditions
                .get("non-finite primitive"),
            Some(&1)
        );
    }

    #[test]
    fn finite_terminating_hypergeometric_primitive_remains_available() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::load(
            &c,
            "SetDelayed[Int[1,Pattern[x,Blank[Symbol]]],Times[2,Hypergeometric2F1[-1,1,-2,x]]]",
        )
        .unwrap();
        let x = c.symbol("x");
        let primitive = r.integrate(&c, &c.one(), &x).unwrap();
        assert!(!nonfinite(&primitive));
        let derivative = bela_core::diff::diff(&primitive, &x).unwrap();
        // Core keeps Hyper[0,2;-1;x] formal rather than simplifying it to
        // one. Verify the differentiated candidate at real/complex points.
        for point in [
            c.rational(-1, 3).unwrap(),
            c.rational(1, 3).unwrap(),
            c.add(vec![
                c.rational(1, 3).unwrap(),
                c.mul(vec![
                    c.special(bela_core::Special::ImaginaryUnit),
                    c.rational(1, 5).unwrap(),
                ])
                .unwrap(),
            ])
            .unwrap(),
        ] {
            let sample = c.subs(&derivative, &x, &point).unwrap();
            let (real, imaginary) = crate::eval::numeric(&c, &sample).unwrap();
            assert!((real - 1.0).hypot(imaginary) < 1e-12, "{sample}");
        }
    }

    #[test]
    fn declines_nonfinite_rule_specializations() {
        bela_engine::install_all();
        let c = Context::new();
        let r = Rubi::load(
            &c,
            "SetDelayed[Int[Pattern[u,Blank[]],Pattern[x,Blank[Symbol]]],Power[0,-1]]",
        )
        .unwrap();
        let x = c.symbol("x");
        let u = c
            .func(bela_core::Func::Sin, std::slice::from_ref(&x))
            .unwrap();
        assert!(matches!(r.integrate(&c, &u, &x), Err(Fail::NoRule(_))));
        assert_eq!(
            r.stats
                .borrow()
                .unsupported_conditions
                .get("non-finite primitive"),
            Some(&1)
        );
    }
}

#[cfg(test)]
mod utility_tests {
    use super::*;
    #[test]
    fn polynomial_division_and_list_linearity() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (source, expected) in [
            (
                "LinearQ[List[Plus[a,Times[b,x]],Plus[c,Times[d,x]]],x]",
                true,
            ),
            ("LinearQ[List[Plus[a,Times[b,x]],Power[x,2]],x]", false),
            ("LinearQ[List[],x]", true),
            ("LinearQ[List[a],x]", false),
            ("PolyQ[0,x]", true),
            ("PolyQ[0,x,0]", false),
            ("PolyQ[1,x,0]", true),
            ("EqQ[Power[2,Times[1000000,x]],0]", false),
            ("LinearMatchQ[List[Plus[a,Times[b,x]],x],x]", true),
            ("LinearMatchQ[Times[a,Plus[1,x]],x]", false),
            ("LinearMatchQ[Plus[a,Times[b,x],c],x]", true),
            ("LinearMatchQ[Power[x,2],x]", false),
            ("LinearMatchQ[a,x]", false),
            ("LinearMatchQ[List[List[x],List[]],x]", true),
        ] {
            assert_eq!(
                ev.truth(&bela_language::term::parse(source).unwrap())
                    .unwrap(),
                expected
            );
        }
        let x = c.symbol("x");
        for (p, d) in [
            ("(a+b*x)**5", "c+d*x"),
            ("(a+b*x**2)**3", "c+d*x**2"),
            ("x**6+x+1", "x**2+1"),
            ("a+b*x", "x**3+1"),
            // Parameter-only denominators must be cleared without changing
            // quotient/remainder scaling or rational-function semantics.
            ("(A+B*x+C*x**2)/(b+d)", "(a+c*x**2)/(e+f)"),
            ("(A+B*x+C*x**3)/(a/c+d**2/e**2)**3", "a+c*x**2"),
            ("1/x", "a+b*x**2"),
            ("(A+B*x+C*x**2)/x**2", "a+b*x**2"),
            ("(x**3+1)/(x+2)", "x**2+1"),
        ] {
            let p = bela_parsing::sympy::parse_expr(&c, p).unwrap();
            let d = bela_parsing::sympy::parse_expr(&c, d).unwrap();
            let names = vec!["p".into(), "d".into(), "x".into()];
            let bindings = vec![Some(p.clone()), Some(d.clone()), Some(x.clone())];
            let mut ev = Ev {
                rubi: &rubi,
                c: &c,
                names: &names,
                binds: &bindings,
                locals: vec![],
                depth: 0,
            };
            let q = ev
                .expr(&bela_language::term::parse("PolynomialQuotient[p,d,x]").unwrap())
                .unwrap();
            let r = ev
                .expr(&bela_language::term::parse("PolynomialRemainder[p,d,x]").unwrap())
                .unwrap();
            let residual = c
                .add(vec![
                    p,
                    c.mul(vec![c.integer(-1), q, d.clone()]).unwrap(),
                    c.mul(vec![c.integer(-1), r.clone()]).unwrap(),
                ])
                .unwrap();
            assert!(
                c.cancel(&c.expand(&residual).unwrap(), &[])
                    .unwrap()
                    .is_zero()
            );
            assert!(
                r.is_zero()
                    || crate::eval::poly_degree(&r, &x).unwrap()
                        < crate::eval::poly_degree(&d, &x).unwrap()
            );
        }
        assert!(
            ev.expr(&bela_language::term::parse("PolynomialRemainder[x,0,x]").unwrap())
                .is_err()
        );
    }
    #[test]
    fn rational_polynomial_division_preserves_poles() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (head, expected) in [
            ("PolynomialQuotient", "(A+B*x)/(a*x**2)"),
            ("PolynomialRemainder", "C-b*(A+B*x)/a"),
        ] {
            let term = bela_language::term::parse(&format!("{head}[Times[Plus[A,Times[B,x],Times[C,Power[x,2]]],Power[x,-2]],Plus[a,Times[b,Power[x,2]]],x]")).unwrap();
            let actual = ev.expr(&term).unwrap();
            let expected = bela_parsing::sympy::parse_expr(&c, expected).unwrap();
            let residual = c
                .add(vec![actual, c.mul(vec![c.integer(-1), expected]).unwrap()])
                .unwrap();
            assert!(
                c.cancel(&residual, &[]).unwrap().is_zero(),
                "{head}: {residual}"
            );
        }
        assert!(
            ev.expr(&bela_language::term::parse("PolynomialRemainder[Power[x,-1],x,x]").unwrap())
                .is_err()
        );
    }

    #[test]
    fn polynomial_power_generators_reject_fractional_degrees() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (source, expected) in [
            (
                "PolyQ[Plus[A,Times[B,x],Times[C,Power[x,2]]],Power[x,2]]",
                false,
            ),
            (
                "PolyQ[Times[Power[x,2],Plus[A,Times[B,x]]],Power[x,2]]",
                false,
            ),
            (
                "PolyQ[Plus[A,Times[C,Power[x,2]],Times[D,Power[x,4]]],Power[x,2],2]",
                true,
            ),
            (
                "PolyQ[Plus[Power[Plus[1,x],2],Times[-2,x]],Power[x,2]]",
                true,
            ),
            (
                "PolyQ[Plus[1,Power[x,Times[3,Power[2,-1]]]],Power[x,Power[2,-1]]]",
                true,
            ),
            (
                "PolyQ[Plus[1,Power[x,Times[3,Power[5,-1]]]],Power[x,Power[2,-1]]]",
                false,
            ),
            ("PolyQ[Plus[1,Power[x,-2]],Power[x,-1]]", true),
            ("PolyQ[Plus[1,x],Power[x,-1]]", false),
            ("PolyQ[0,Power[x,2],0]", false),
            (
                "PolyQ[Plus[Power[Plus[1,x],2],Times[-1,Power[x,2]],Times[-2,x],-1],Power[x,2],0]",
                false,
            ),
        ] {
            assert_eq!(
                ev.truth(&bela_language::term::parse(source).unwrap())
                    .unwrap(),
                expected,
                "{source}"
            );
        }
        for source in [
            "PolyQ[x,Power[x,n]]",
            "PolyQ[Power[Plus[1,x],100000],Power[x,2]]",
            "Coeff[Plus[A,Times[B,x]],Power[x,2],0]",
        ] {
            assert!(
                matches!(
                    ev.eval(&bela_language::term::parse(source).unwrap()),
                    Err(Fail::Unsupported(_))
                ),
                "{source}"
            );
        }
        for (source, expected) in [
            (
                "Coeff[Plus[A,Times[C,Power[x,2]],Times[D,Power[x,4]]],Power[x,2],2]",
                "D",
            ),
            (
                "Coeff[Plus[A,Times[C,Power[x,2]],Times[D,Power[x,4]]],Power[x,2],0]",
                "A",
            ),
            (
                "Expon[Plus[Times[C,Power[x,2]],Times[D,Power[x,4]]],Power[x,2]]",
                "2",
            ),
            (
                "Expon[Plus[Times[C,Power[x,2]],Times[D,Power[x,4]]],Power[x,2],Min]",
                "1",
            ),
        ] {
            let actual = ev
                .expr(&bela_language::term::parse(source).unwrap())
                .unwrap();
            let expected = bela_parsing::sympy::parse_expr(&c, expected).unwrap();
            assert_eq!(actual, expected, "{source}");
        }
    }

    #[test]
    fn simp_cancels_rational_factors_without_root_branch_rewrites() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        for (input, expected) in [
            ("-B*b/(-b-c*x)-B*c*x/(-b-c*x)", "B"),
            (
                "(-B*b/(-b-c*x)-B*c*x/(-b-c*x))/sqrt(b*x+c*x**2)",
                "B/sqrt(b*x+c*x**2)",
            ),
            ("(x**2-1)/(x-1)", "x+1"),
            ("sqrt(x**2)", "sqrt(x**2)"),
            ("sqrt(x)*sqrt(-x)", "sqrt(x)*sqrt(-x)"),
        ] {
            let input = bela_parsing::sympy::parse_expr(&c, input).unwrap();
            let x = c.symbol("x");
            let names = ["u".to_owned(), "x".to_owned()];
            let binds = vec![Some(input), Some(x)];
            let mut ev = Ev {
                rubi: &rubi,
                c: &c,
                names: &names,
                binds: &binds,
                locals: vec![],
                depth: 0,
            };
            let expected = bela_parsing::sympy::parse_expr(&c, expected).unwrap();
            for head in ["Simp", "ExpandIntegrand"] {
                let term = bela_language::term::parse(&format!("{head}[u,x]")).unwrap();
                let actual = ev.expr(&term).unwrap();
                assert_eq!(actual, expected, "{head}");
            }
        }
    }

    #[test]
    fn polynomial_divide_preserves_quotient_remainder_and_power_lattice() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (source, expected, original) in [
            (
                "PolynomialDivide[Plus[Power[x,3],1],Plus[x,1],x]",
                "x**2-x+1",
                "(x**3+1)/(x+1)",
            ),
            (
                "PolynomialDivide[Plus[Power[x,3],2],Plus[x,1],x]",
                "x**2-x+1+1/(x+1)",
                "(x**3+2)/(x+1)",
            ),
            (
                "PolynomialDivide[Plus[Times[A,Power[x,3]],B],Plus[x,1],x]",
                "A*x**2-A*x+A+(B-A)/(x+1)",
                "(A*x**3+B)/(x+1)",
            ),
            (
                "PolynomialDivide[Plus[Power[x,6],2],Plus[Power[x,2],1],Power[x,2],x]",
                "x**4-x**2+1+1/(x**2+1)",
                "(x**6+2)/(x**2+1)",
            ),
            (
                "PolynomialDivide[Plus[Power[y,3],2],Plus[y,1],y,x]",
                "y**2-y+1+1/(y+1)",
                "(y**3+2)/(y+1)",
            ),
            (
                "PolynomialDivide[Plus[Power[x,-3],2],Plus[Power[x,-1],1],Power[x,-1],x]",
                "x**(-2)-1/x+1+1/(1/x+1)",
                "(x**(-3)+2)/(1/x+1)",
            ),
            (
                "PolynomialDivide[Plus[Power[x,Rational[3,2]],2],Plus[Power[x,Rational[1,2]],1],Power[x,Rational[1,2]],x]",
                "x-sqrt(x)+1+1/(sqrt(x)+1)",
                "(x**(3/2)+2)/(sqrt(x)+1)",
            ),
            ("PolynomialDivide[0,Plus[x,1],x]", "0", "0"),
        ] {
            let actual = ev
                .expr(&bela_language::term::parse(source).unwrap())
                .unwrap();
            let expected = bela_parsing::sympy::parse_expr(&c, expected).unwrap();
            assert_eq!(actual, expected, "{source}");
            let original = bela_parsing::sympy::parse_expr(&c, original).unwrap();
            assert!(
                c.cancel(&c.sub(&actual, &original).unwrap(), &[])
                    .unwrap()
                    .is_zero(),
                "{source}"
            );
        }
        for source in [
            "PolynomialDivide[Plus[x,Power[x,4]],Plus[Power[x,2],1],Power[x,2],x]",
            "PolynomialDivide[Sin[x],Plus[x,1],x]",
            "PolynomialDivide[Plus[x,Power[y,3]],Plus[y,1],y,x]",
            "PolynomialDivide[1,0,x]",
        ] {
            assert!(
                ev.expr(&bela_language::term::parse(source).unwrap())
                    .is_err(),
                "{source}"
            );
        }
    }

    #[test]
    fn monomial_sum_expansion_and_power_substitution() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (source, expected) in [
            (
                "ExpandToSum[Times[Plus[a,x],Plus[b,x]],x]",
                "a*b+(a+b)*x+x**2",
            ),
            (
                "ExpandToSum[Power[x,-1],Times[Plus[a,x],Plus[b,x]],x]",
                "a*b/x+a+b+x",
            ),
            (
                "ExpandToSum[Times[Power[x,Rational[1,2]],Plus[a,Times[b,x]]],x]",
                "a*sqrt(x)+b*x**(3/2)",
            ),
            (
                "SubstFor[Power[x,2],Plus[A,Times[B,Power[x,2]],Times[C,Power[x,4]]],x]",
                "A+B*x+C*x**2",
            ),
            (
                "SubstFor[Power[x,3],Plus[A,Times[B,Power[x,6]]],x]",
                "A+B*x**2",
            ),
            ("SubstFor[y,Plus[A,Times[B,y]],x]", "A+B*x"),
            (
                "SubstFor[Power[x,-1],Power[x,2],Plus[A,Times[B,Power[x,2]]],x]",
                "(A+B*x)/x",
            ),
            (
                "SubstFor[Sin[x],Times[Sin[x],Power[Cos[x],2]],x]",
                "x*(1-x**2)",
            ),
        ] {
            let actual = ev
                .expr(&bela_language::term::parse(source).unwrap())
                .unwrap();
            let expected = bela_parsing::sympy::parse_expr(&c, expected).unwrap();
            assert_eq!(actual, expected, "{source}");
        }
        for source in [
            "SubstFor[Power[x,2],Plus[A,Times[B,x]],x]",
            "SubstFor[Power[x,2],Plus[A,Times[B,Power[x,3]]],x]",
            "SubstFor[Power[x,2],Power[x,-2],x]",
            "SubstFor[Sin[x],Plus[x,Sin[x]],x]",
            "ExpandToSum[Power[Plus[1,x],4097],x]",
            "EqQ[0]",
            "NeQ[]",
            "EqQ[0,0,0]",
        ] {
            assert!(
                matches!(
                    ev.expr(&bela_language::term::parse(source).unwrap()),
                    Err(Fail::Unsupported(_))
                ),
                "{source}"
            );
        }
    }

    #[test]
    fn binomial_parts_respect_nonconstant_power_and_degree() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (source, expected) in [
            ("BinomialQ[x,x]", true),
            ("BinomialQ[Power[x,3],x,3]", true),
            ("BinomialQ[Power[x,3],x,2]", false),
            ("BinomialQ[Plus[a,Times[b,Power[x,n]]],x,n]", true),
            (
                "BinomialQ[Times[Power[x,-1],Plus[a,Times[b,x]]],x,-1]",
                true,
            ),
            (
                "BinomialQ[Times[Plus[1,Power[x,n]],Plus[1,Times[-1,Power[x,n]]]],x,Times[2,n]]",
                true,
            ),
            ("BinomialQ[Plus[x,Power[x,2]],x]", false),
            ("BinomialQ[Plus[1,x,Power[x,2]],x]", false),
            ("BinomialQ[Power[Plus[1,x],2],x]", false),
            ("BinomialQ[Power[x,x],x]", false),
            ("BinomialQ[Sin[x],x]", false),
            ("BinomialQ[0,x]", false),
            ("BinomialQ[a,x]", false),
            ("BinomialQ[List[],x]", true),
            ("BinomialQ[List[x,Plus[1,Power[x,3]]],x]", true),
            ("BinomialQ[List[x,Plus[1,Power[x,3]]],x,3]", false),
            ("BinomialQ[List[x,Power[Plus[1,x],2]],x]", false),
        ] {
            assert_eq!(
                ev.truth(&bela_language::term::parse(source).unwrap())
                    .unwrap(),
                expected,
                "{source}"
            );
        }
        let parts = ev
            .eval(
                &bela_language::term::parse(
                    "BinomialParts[Times[Plus[1,x],Plus[1,Times[-1,x]]],x]",
                )
                .unwrap(),
            )
            .unwrap();
        let Val::L(parts) = parts else {
            panic!("parts must be a list")
        };
        assert_eq!(parts.len(), 3);
        for (part, expected) in parts.iter().zip([1, -1, 2]) {
            let Val::E(part) = part else {
                panic!("part must be an expression")
            };
            assert_eq!(*part, c.integer(expected));
        }
        assert_eq!(
            ev.expr(&bela_language::term::parse("BinomialDegree[Plus[1,Power[x,-3]],x]").unwrap())
                .unwrap(),
            c.integer(-3)
        );
    }

    #[test]
    fn trinomial_parts_distinguish_quadratics_and_structural_squares() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (source, expected) in [
            ("TrinomialQ[Plus[1,x,Power[x,2]],x]", false),
            ("TrinomialQ[Plus[x,Power[x,2]],x]", false),
            ("TrinomialQ[Plus[1,Power[x,2],Power[x,4]],x]", true),
            ("TrinomialQ[Plus[Power[x,2],Power[x,4]],x]", true),
            ("TrinomialQ[Plus[1,Power[x,3],Power[x,6]],x]", true),
            ("TrinomialQ[Plus[1,Power[x,-2],Power[x,-4]],x]", true),
            ("TrinomialQ[Plus[1,Power[x,n],Power[x,Times[2,n]]],x]", true),
            ("TrinomialQ[Plus[1,Power[x,n],Power[x,Plus[n,1]]],x]", false),
            ("TrinomialQ[Plus[1,Power[x,3],Power[x,5]],x]", false),
            ("TrinomialQ[Plus[1,Power[x,4]],x]", false),
            ("TrinomialQ[Power[Plus[1,Power[x,2]],2],x]", false),
            ("TrinomialQ[Plus[1,Times[2,Power[x,2]],Power[x,4]],x]", true),
            ("TrinomialQ[List[],x]", true),
            (
                "TrinomialQ[List[Plus[1,Power[x,2],Power[x,4]],Plus[1,x,Power[x,2]]],x]",
                false,
            ),
        ] {
            assert_eq!(
                ev.truth(&bela_language::term::parse(source).unwrap())
                    .unwrap(),
                expected,
                "{source}"
            );
        }
        let parts = ev
            .eval(
                &bela_language::term::parse(
                    "TrinomialParts[Plus[1,Times[2,Power[x,3]],Times[4,Power[x,6]]],x]",
                )
                .unwrap(),
            )
            .unwrap();
        let Val::L(parts) = parts else {
            panic!("parts must be a list")
        };
        assert_eq!(parts.len(), 4);
        for (part, expected) in parts.iter().zip([1, 2, 4, 3]) {
            let Val::E(part) = part else {
                panic!("part must be an expression")
            };
            assert_eq!(*part, c.integer(expected));
        }
        assert_eq!(
            ev.expr(
                &bela_language::term::parse("TrinomialDegree[Plus[1,Power[x,-2],Power[x,-4]],x]")
                    .unwrap()
            )
            .unwrap(),
            c.integer(-2)
        );
    }

    #[test]
    fn free_factor_partition_and_rational_function_predicate() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (source, expected) in [
            ("FreeFactors[Times[a,Power[x,n],Plus[1,x]],x]", "a"),
            (
                "NonfreeFactors[Times[a,Power[x,n],Plus[1,x]],x]",
                "x**n*(1+x)",
            ),
            ("FreeFactors[Power[Times[a,x],n],x]", "1"),
            ("NonfreeFactors[Power[Times[a,x],n],x]", "(a*x)**n"),
            ("FreeFactors[a,x]", "a"),
            ("NonfreeFactors[a,x]", "1"),
            ("FreeFactors[0,x]", "0"),
            ("NonfreeFactors[0,x]", "1"),
            ("FreeFactors[Plus[a,x],x]", "1"),
            ("NonfreeFactors[Plus[a,x],x]", "a+x"),
        ] {
            assert_eq!(
                ev.expr(&bela_language::term::parse(source).unwrap())
                    .unwrap(),
                bela_parsing::sympy::parse_expr(&c, expected).unwrap(),
                "{source}"
            );
        }
        for (source, expected) in [
            ("RationalFunctionQ[x,x]", true),
            (
                "RationalFunctionQ[Times[Sqrt[b],Power[Plus[1,x],-3]],x]",
                true,
            ),
            (
                "RationalFunctionQ[Plus[1,Times[x,Power[Plus[1,Power[x,2]],-1]]],x]",
                true,
            ),
            ("RationalFunctionQ[Sqrt[x],x]", false),
            ("RationalFunctionQ[Power[x,n],x]", false),
            ("RationalFunctionQ[Sin[x],x]", false),
            ("RationalFunctionQ[List[a,b],x]", true),
            ("RationalFunctionQ[List[x],x]", false),
        ] {
            assert_eq!(
                ev.truth(&bela_language::term::parse(source).unwrap())
                    .unwrap(),
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn monomial_pole_normalization_is_exact_and_idempotent() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for source in [
            "1/(x**6-x**3)",
            "1/(a*x**2+b*x**5)**2",
            "(1+x)/(x**3+x**4)",
            "sqrt(x)/(x**4+2*x**6)",
            "1/(3*x**4)",
            "1/(1+x**2)",
            "1/sqrt(x**2+x**3)",
        ] {
            let input = bela_parsing::sympy::parse_expr(&c, source).unwrap();
            let normalized = crate::eval::normalize_monomial_poles(&c, &input, &x).unwrap();
            assert_eq!(
                crate::eval::normalize_monomial_poles(&c, &normalized, &x).unwrap(),
                normalized
            );
            let (un, ud) = c.numer_denom(&input).unwrap();
            let (vn, vd) = c.numer_denom(&normalized).unwrap();
            let residual = c
                .sub(&c.mul(vec![un, vd]).unwrap(), &c.mul(vec![vn, ud]).unwrap())
                .unwrap();
            assert!(c.expand(&residual).unwrap().is_zero(), "{source}");
        }
        let input = bela_parsing::sympy::parse_expr(&c, "1/(x**6-x**3)").unwrap();
        let expected = bela_parsing::sympy::parse_expr(&c, "1/(x**3*(x**3-1))").unwrap();
        assert_eq!(
            crate::eval::normalize_monomial_poles(&c, &input, &x).unwrap(),
            expected
        );
    }

    #[test]
    fn quadratic_predicate_excludes_monomials_and_scans_lists() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (source, expected) in [
            ("QuadraticQ[Plus[a,Times[b,x],Times[d,Power[x,2]]],x]", true),
            ("QuadraticQ[Plus[x,Power[x,2]],x]", true),
            ("QuadraticQ[Power[Plus[1,x],2],x]", true),
            ("QuadraticQ[Times[a,Power[x,2]],x]", false),
            ("QuadraticQ[Power[x,2],x]", false),
            ("QuadraticQ[Plus[1,x],x]", false),
            ("QuadraticQ[Plus[1,Power[x,3]],x]", false),
            ("QuadraticQ[Sqrt[x],x]", false),
            (
                "QuadraticQ[Plus[Times[Plus[1,x],Plus[1,Times[-1,x]]],Power[x,2]],x]",
                false,
            ),
            (
                "QuadraticQ[Plus[Power[Plus[1,Power[x,2]],2],Times[-1,Power[x,4]]],x]",
                true,
            ),
            ("QuadraticQ[List[],x]", true),
            (
                "QuadraticQ[List[Plus[1,Power[x,2]],Plus[x,Power[x,2]]],x]",
                true,
            ),
            ("QuadraticQ[List[Plus[1,Power[x,2]],Power[x,2]],x]", false),
        ] {
            assert_eq!(
                ev.truth(&bela_language::term::parse(source).unwrap())
                    .unwrap(),
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn polynomial_gcd_keeps_only_variable_dependent_factors() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (source, expected) in [
            (
                "PolyGCD[Times[6,x,Plus[1,Power[x,2]]],Times[9,Power[x,2]],x]",
                "x",
            ),
            (
                "PolyGCD[Times[a,Plus[1,x]],Times[Power[a,2],Power[Plus[1,x],2]],x]",
                "1+x",
            ),
            ("PolyGCD[Plus[b,Times[a,x]],Plus[b,Times[a,x]],x]", "a*x+b"),
            (
                "PolyGCD[Plus[1,Times[-1,Power[x,4]]],Plus[1,x,Power[x,2],Power[x,3]],x]",
                "1+x+x**2+x**3",
            ),
            ("PolyGCD[Plus[1,Power[x,2]],Power[x,6],x]", "1"),
            ("PolyGCD[Times[a,Power[x,3]],Times[a,Power[x,2]],x]", "x**2"),
            ("PolyGCD[0,0,x]", "1"),
            ("PolyGCD[0,Times[6,Plus[1,x]],x]", "1+x"),
        ] {
            assert_eq!(
                ev.expr(&bela_language::term::parse(source).unwrap())
                    .unwrap(),
                bela_parsing::sympy::parse_expr(&c, expected).unwrap(),
                "{source}"
            );
        }
        assert!(matches!(
            ev.expr(&bela_language::term::parse("PolyGCD[Sqrt[x],x,x]").unwrap()),
            Err(Fail::Unsupported(_))
        ));
    }

    #[test]
    fn finite_sum_uses_exact_unit_step_rational_endpoints() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![("k".into(), Val::E(c.integer(99)))],
            depth: 0,
        };
        for (source, expected) in [
            ("Sum[k,List[k,0,Times[3,Power[2,-1]]]]", "1"),
            ("Sum[k,List[k,Power[2,-1],2]]", "2"),
            ("Sum[k,List[k,-2,Times[-1,Power[2,-1]]]]", "-3"),
            ("Sum[k,List[k,2,Times[7,Power[2,-1]]]]", "5"),
            ("Sum[k,List[k,0,Times[-1,Power[2,-1]]]]", "0"),
            ("Sum[k,List[k,2,1]]", "0"),
            ("Sum[k,List[k,0,2]]", "3"),
            (
                "Sum[Times[Coeff[Plus[1,Times[2,x],Times[3,Power[x,2]],Times[4,Power[x,3]]],x,Times[2,k]],Power[x,Times[2,k]]],List[k,0,Times[3,Power[2,-1]]]]",
                "1+3*x**2",
            ),
            (
                "Sum[Times[Coeff[Plus[1,Times[2,x],Times[3,Power[x,2]],Times[4,Power[x,3]]],x,Plus[Times[2,k],1]],Power[x,Times[2,k]]],List[k,0,1]]",
                "2+4*x**2",
            ),
        ] {
            let term = bela_language::term::parse(source).unwrap();
            let actual = ev.expr(&term).unwrap();
            let expected = bela_parsing::sympy::parse_expr(&c, expected).unwrap();
            assert_eq!(actual, expected, "{source}");
            assert_eq!(ev.locals.len(), 1);
            assert_eq!(
                ev.expr(&bela_language::term::parse("k").unwrap()).unwrap(),
                c.integer(99)
            );
        }
        for source in [
            "Sum[k]",
            "Sum[k,List[k]]",
            "Sum[k,List[k,0,2,1]]",
            "Sum[k,List[k,0,n]]",
            "Sum[k,List[k,0,4096]]",
        ] {
            assert!(
                ev.expr(&bela_language::term::parse(source).unwrap())
                    .is_err(),
                "{source}"
            );
            assert_eq!(ev.locals.len(), 1);
        }
    }

    #[test]
    fn rational_sum_simpler_boundary() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        for (u, v, want) in [
            (-1, 1, false),
            (-2, 1, true),
            (1, -1, true),
            (0, -1, false),
            (2, 0, false),
            (-4, 10, true),
        ] {
            let t = bela_language::term::parse(&format!("SumSimplerQ[{u},{v}]")).unwrap();
            assert_eq!(ev.truth(&t).unwrap(), want, "{t:?}");
        }
    }
}
