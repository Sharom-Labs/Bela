//! Native simplification policy over existing engine rule packs.
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use bela_core::build::memo::Setting;

use bela_assumptions_checked::rewrite_guards::{Goal, prove, rational};
use bela_core::{
    Context, Error, Expr, Func, Node, Number, Result, WeakExpr,
    assume::{Fact, facts},
    build::power_options::Combine,
};
use bela_simplify::prelude::{
    GammasimpContext, KroneckersimpContext, RadsimpContext, SimplifyBesselContext,
};

use bela_result_traces::report::{
    Decision, Recorder, Report, Rewrite,
    evidence::{Claim, Evidence, refutes_simplification},
    traversal::{self, LocalRewrite},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Trig,
    Powers,
    Logs,
    Radicals,
    Rational,
    Gamma,
    Bessel,
    Kronecker,
    Piecewise,
    Components,
    /// The uncommon trigonometric functions (haversine, versine, ...):
    /// unfold them where the result is smaller by the weighted measure.
    UncommonTrig,
}

impl Kind {
    pub const ALL: [Self; 11] = [
        Self::Trig,
        Self::Powers,
        Self::Logs,
        Self::Radicals,
        Self::Rational,
        Self::Gamma,
        Self::Bessel,
        Self::Kronecker,
        Self::Piecewise,
        Self::Components,
        Self::UncommonTrig,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Trig => "trig",
            Self::Powers => "powers",
            Self::Logs => "logs",
            Self::Radicals => "radicals",
            Self::Rational => "rational",
            Self::Gamma => "gamma",
            Self::Bessel => "bessel",
            Self::Kronecker => "kronecker",
            Self::Piecewise => "piecewise",
            Self::Components => "components",
            Self::UncommonTrig => "uncommon_trig",
        }
    }

    pub const fn methods(self) -> &'static [&'static str] {
        match self {
            Self::Trig => &["matching", "fu"],
            Self::Powers => &["powsimp", "powdenest"],
            Self::Logs => &["logcombine"],
            Self::Radicals => &["sqrtdenest", "radsimp"],
            Self::Rational => &["cancel"],
            Self::Gamma => &["gammasimp", "combsimp"],
            Self::Bessel => &["besselsimp"],
            Self::Kronecker => &["kroneckersimp"],
            Self::Piecewise => &["piecewise"],
            Self::Components => &["recognize_dot"],
            Self::UncommonTrig => &["unfold"],
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Strategy {
    Passes,
    Search,
}

fn checked_kind(rule: &str) -> Kind {
    match rule {
        s if s.starts_with("piecewise.") => Kind::Piecewise,
        s if s.starts_with("radical.") => Kind::Radicals,
        "trans.log-product" | "trans.log-power" | "trans.log-exp" | "trans.exp-log" => Kind::Logs,
        "trans.nested-power" | "trans.combine-exp" | "trans.exp-quotient" => Kind::Powers,
        _ => Kind::Trig,
    }
}

// The legacy packs propose identities; this narrows their use to finite
// domains where they cannot fill a pole, change sheets or drop undefinedness.
// Unsupported nodes remain opaque rather than relying on sampling.
fn total(e: &Expr, fuel: &mut u16, depth: u8) -> bool {
    if *fuel == 0 || depth >= 48 {
        return false;
    }
    *fuel -= 1;
    if prove(Goal::TotalReal(e.clone())).is_some() {
        return true;
    }
    let mut child = |arg: &Expr| total(arg, fuel, depth + 1);
    match e.node() {
        Node::Add(a) | Node::Mul(a) => a.iter().all(child),
        // These functions are finite and real on every finite real input.
        // Recurse with this pack's guard: the narrower proof walker above
        // cannot infer the sign of every exact algebraic radicand.
        Node::Func(Func::Sin | Func::Cos | Func::Atan, a) => {
            matches!(&**a, [x] if child(x))
        }
        Node::Pow([base, exp]) if matches!(rational(exp), Some((n, 1)) if n > 0) => child(base),
        Node::Pow([base, exp]) if rational(exp).is_some() => {
            child(base) && facts(base).positive() == Some(true)
        }
        Node::Func(Func::Gamma | Func::Factorial | Func::Log, a) => {
            matches!(&**a, [x] if child(x) && facts(x).positive() == Some(true))
        }
        Node::Func(Func::Besselj | Func::Bessely | Func::Besseli | Func::Besselk, a) => {
            matches!(&**a, [p, x] if rational(p).is_some() && child(x) && facts(x).positive() == Some(true))
        }
        Node::Func(Func::KroneckerDelta, a) => a.len() == 2 && a.iter().all(child),
        _ => false,
    }
}

// Entire functions of finite complex symbols: sums, products, positive
// integer powers, and sin/cos/sinh/cosh/exp. If an input and a pack's result
// are both entire and agree on real inputs, they agree on all of C^n (the
// identity theorem), so the packs need no real-domain premise here. This is
// what admits native symbols, which range over the complex numbers.
fn entire(e: &Expr, fuel: &mut u16, depth: u8) -> bool {
    if *fuel == 0 || depth >= 48 {
        return false;
    }
    *fuel -= 1;
    let mut child = |arg: &Expr| entire(arg, fuel, depth + 1);
    match e.node() {
        Node::Add(a) | Node::Mul(a) => a.iter().all(child),
        Node::Pow([base, exp]) => matches!(rational(exp), Some((n, 1)) if n > 0) && child(base),
        Node::Func(Func::Sin | Func::Cos | Func::Sinh | Func::Cosh | Func::Exp, a) => {
            matches!(&**a, [x] if child(x))
        }
        // A plain symbol is an unrestricted finite complex value, as in the
        // solution checkers; one with facts must be known finite and complex.
        Node::Symbol(s) if s.given().iter().all(|f| *f == (Fact::Commutative, true)) => {
            s.subclass().is_none()
                && !s.is_wild()
                && !s.is_wild_function()
                && s.custom_assumptions().is_empty()
        }
        _ if e.args().is_empty() => {
            facts(e).complex() == Some(true) && facts(e).finite() == Some(true)
        }
        _ => false,
    }
}

fn uncommon_trig(d: &bela_core::defined_function::DefinedFunction) -> bool {
    d.family() == Some(bela_core::defined_function::UNCOMMON_TRIG)
}

/// The size measure simplification minimizes: the operation count, plus
/// each defined function's unfamiliarity cost per application, so a
/// haversine is kept or introduced only where it clearly shortens the
/// result.
pub fn measure(c: &Context, e: &Expr) -> i64 {
    if !bela_core::defined_function::any_defined() {
        return c.count_ops(e).max(0);
    }
    let extra: i64 = bela_core::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .filter_map(|n| match n.node() {
            Node::Apply(h, _) => h.defined_function().map(|d| i64::from(d.cost())),
            _ => None,
        })
        .sum();
    c.count_ops(e).max(0) + extra
}

fn is_total(e: &Expr) -> bool {
    total(e, &mut 256, 0) || entire(e, &mut 256, 0)
}

fn has_head(e: &Expr, heads: &[Func]) -> bool {
    bela_core::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(f, _) if heads.contains(f)))
}

/// The largest radical extension degree handed to the ported `radsimp`.
/// It rationalizes by multiplying conjugates, whose size grows with this
/// degree. Avoid oversized expansions before entering the first
/// potentially expensive primitive, which may not check the deadline
/// until it returns. Four square roots are degree 16.
const RADSIMP_DEGREE: u64 = 16;

/// An upper bound on the degree of the radical extension `e` uses: the
/// product, over distinct radicands, of the lcm of their root indices.
fn radical_degree(e: &Expr) -> u64 {
    let mut roots: Vec<(Expr, u64)> = Vec::new();
    for n in bela_core::traverse::post_order(std::slice::from_ref(e)) {
        let Node::Pow([base, exp]) = n.node() else {
            continue;
        };
        let q = match exp.as_number() {
            Some(Number::Rational(r)) => r
                .denom()
                .to_i64()
                .and_then(|q| u64::try_from(q).ok())
                .unwrap_or(u64::MAX),
            _ => continue,
        };
        match roots.iter_mut().find(|(b, _)| b == base) {
            Some((_, d)) => *d = lcm(*d, q),
            None => roots.push((base.clone(), q)),
        }
    }
    roots.iter().fold(1, |acc, (_, q)| acc.saturating_mul(*q))
}

fn lcm(a: u64, b: u64) -> u64 {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    (a / x).saturating_mul(b)
}

fn legacy(c: &Context, e: &Expr, kind: Kind, method: Option<&str>) -> Result<Option<Expr>> {
    use Kind::*;
    bela_core::interrupt::check()?;
    // Charge visits, not distinct nodes: many legacy routines flatten a
    // shared DAG into occurrences. A small budget must bound that input
    // work even for algorithms without their own finer checkpoints.
    let mut stack = vec![std::slice::from_ref(e).iter()];
    while let Some(level) = stack.last_mut() {
        if let Some(node) = level.next() {
            bela_core::interrupt::check_work()?;
            if !node.args().is_empty() {
                stack.push(node.args().iter());
            }
        } else {
            let _ = stack.pop();
        }
    }
    if kind == Components {
        return bela_vector_core::recognize_dot(c, e);
    }
    if kind == UncommonTrig {
        let unfolded = c.unfold_definitions(e, &uncommon_trig)?;
        if unfolded == *e {
            return Ok(None);
        }
        return Ok(Some(legacy(c, &unfolded, Trig, None)?.unwrap_or(unfolded)));
    }
    if kind == Piecewise || !is_total(e) {
        return Ok(None);
    }
    let result = match kind {
        Trig if has_head(
            e,
            &[Func::Sin, Func::Cos, Func::Sinh, Func::Cosh, Func::Tanh],
        ) =>
        {
            c.trigsimp(e, method.unwrap_or("matching"), false)
        }
        Powers if method == Some("powdenest") => c.powdenest_opts(e, false, false),
        Powers => bela_core::ext::simplify::powsimp(c, e, true, Combine::All, false),
        Logs if has_head(e, &[Func::Log]) => Ok(c.logcombine(e, false)),
        Radicals if method == Some("radsimp") && radical_degree(e) <= RADSIMP_DEGREE => {
            c.radsimp(e, false, 4)
        }
        Radicals if method == Some("sqrtdenest") => c.sqrtdenest(e, 3),
        Rational if matches!(e.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_)) => {
            c.cancel(e, &[])
        }
        Gamma if has_head(e, &[Func::Gamma, Func::Factorial]) => {
            if method == Some("combsimp") {
                c.combsimp(e)
            } else {
                c.gammasimp(e)
            }
        }
        Bessel
            if has_head(
                e,
                &[Func::Besselj, Func::Bessely, Func::Besseli, Func::Besselk],
            ) =>
        {
            c.besselsimp(e)
        }
        Kronecker if has_head(e, &[Func::KroneckerDelta]) => c.kroneckersimp(e),
        _ => return Ok(None),
    };
    match result {
        Ok(result) => Ok(is_total(&result).then_some(result)),
        Err(err @ Error::Foreign(_)) => Err(err),
        Err(_) => Ok(None),
    }
}

/// A selected rule family and its optional algorithm override.
pub type Pack = (Kind, Option<&'static str>);

/// The caller's custom methods (`simplify(method_custom=...)`): each
/// proposes a candidate for the whole expression, kept only when it does
/// not increase the cost.
pub trait CustomMethods {
    /// How many methods there are.
    fn count(&self) -> usize;
    /// The public name of method `i` (`custom.trig`).
    fn name(&self, i: usize) -> &'static str;
    /// Method `i`'s candidate for `e`, or None for no proposal.
    fn propose(&mut self, i: usize, e: &Expr) -> Result<Option<Expr>>;
}

/// No custom methods.
pub struct NoCustom;

impl CustomMethods for NoCustom {
    fn count(&self) -> usize {
        0
    }
    fn name(&self, _: usize) -> &'static str {
        unreachable!("no custom methods")
    }
    fn propose(&mut self, _: usize, _: &Expr) -> Result<Option<Expr>> {
        Ok(None)
    }
}

/// A custom method's name as a static string: names are few, and each
/// distinct one is kept once for the life of the process.
pub fn method_name(name: &str) -> &'static str {
    static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut names = NAMES.lock().expect("method names poisoned");
    if let Some(known) = names.iter().find(|n| **n == name) {
        return known;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.push(leaked);
    leaked
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    Checked,
    Legacy(usize, usize),
    Custom(usize),
    Search,
    Done,
}

/// Shared computation cursor. One unit is a completed checked sweep, an
/// existing pack invocation, or a bounded search. Updating the candidate
/// and accounting for the unit are one commit: interrupting a search never
/// adds work units that a work-only replay would commit differently.
pub struct Run {
    source: Expr,
    best: Expr,
    kinds: Vec<Pack>,
    strategy: Strategy,
    pack_source: Option<Expr>,
    phase: Phase,
    changed: bool,
    work_done: u64,
}

#[derive(Eq, PartialEq)]
pub enum Step {
    Smaller,
    NoChange,
    Stopped,
}

impl Run {
    pub fn new(source: Expr, kinds: Vec<Pack>, strategy: Strategy) -> Result<Self> {
        for (kind, method) in &kinds {
            if let Some(method) = method
                && !kind.methods().contains(method)
            {
                return Err(Error::InvalidArgument(format!(
                    "unknown method {method:?} for {}; valid choices: {}",
                    kind.name(),
                    kind.methods().join(", "),
                )));
            }
        }
        let phase = if source.needs_host() {
            Phase::Done
        } else {
            Phase::Checked
        };
        Ok(Self {
            best: source.clone(),
            source,
            kinds,
            strategy,
            pack_source: None,
            phase,
            changed: false,
            work_done: 0,
        })
    }

    pub fn expression(&self) -> &Expr {
        &self.best
    }

    pub fn work_done(&self) -> u64 {
        self.work_done
    }

    fn admits(&self, rule: &str) -> bool {
        self.kinds
            .iter()
            .any(|(k, m)| *k == checked_kind(rule) && (m.is_none() || *k == Kind::Piecewise))
    }

    /// Advance one unit. Observe wall time at unit boundaries, inside
    /// cooperative legacy rules and inside the e-graph watchdog.
    pub fn step(&mut self, work_limit: u64, deadline: Option<Instant>) -> Result<Step> {
        self.step_inner::<false>(
            work_limit,
            deadline,
            &mut None,
            |_, _| "",
            false,
            &mut NoCustom,
        )
    }

    fn checked_edge(&self, c: &Context, e: &Expr) -> Option<crate::rules::Edge> {
        let mut best = None;
        let mut bound = measure(c, e);
        for edge in [
            crate::rules::candidate(c, e),
            crate::transcendental::candidate(c, e),
        ]
        .into_iter()
        .flatten()
        {
            if self.admits(edge.rule) && edge.replay(c, e) && measure(c, &edge.value) < bound {
                bound = measure(c, &edge.value);
                best = Some(edge);
            }
        }
        best
    }

    fn step_inner<const OBSERVED: bool>(
        &mut self,
        work_limit: u64,
        deadline: Option<Instant>,
        recorder: &mut Option<Recorder<Evidence>>,
        method_name: impl Fn(Kind, &str) -> &'static str,
        check: bool,
        custom: &mut dyn CustomMethods,
    ) -> Result<Step> {
        // Phase transitions do not consume work and run no engine rules.
        if let Phase::Legacy(index, _) = self.phase
            && index == self.kinds.len()
            && custom.count() > 0
        {
            self.phase = Phase::Custom(0);
        }
        if matches!(self.phase, Phase::Legacy(index, _) if index == self.kinds.len())
            || matches!(self.phase, Phase::Custom(index) if index == custom.count())
        {
            self.phase = if self.changed {
                self.changed = false;
                Phase::Checked
            } else if self.strategy == Strategy::Search {
                Phase::Search
            } else {
                Phase::Done
            };
        }
        let now = Instant::now();
        if self.work_done >= work_limit || deadline.is_some_and(|d| now >= d) {
            return Ok(Step::Stopped);
        }
        let c = self.source.context();
        let size = |e: &Expr| measure(&c, e);
        let mut public_method = "checked";
        let mut rule = "simplify.checked";
        let mut rewrites = Vec::new();
        let mut origin = None;
        // The input a legacy pack was given; its unproved result is checked
        // against it before acceptance.
        let mut pack_input = None;
        let (proposal, next_phase) = match self.phase {
            Phase::Done => return Ok(Step::Stopped),
            Phase::Checked => {
                let next = if OBSERVED {
                    match traversal::replace_bottom_up(&self.best, |e| {
                        Ok(self.checked_edge(&c, e).map(|edge| LocalRewrite {
                            rule: edge.rule,
                            replacement: edge.value,
                            bindings: checked_bindings(e, edge.rule),
                            // The edge's proofs discharge its preconditions
                            // (`replay` re-checks them); none remain open.
                            conditions: Box::new([]),
                        }))
                    }) {
                        Ok((result, local)) => {
                            // Name the step after the rule that did the work,
                            // not the sweep that found it.
                            if let Some(first) =
                                local.iter().find(|r| !r.rule.starts_with("normalize."))
                            {
                                public_method = method_name(checked_kind(first.rule), first.rule);
                                rule = first.rule;
                            }
                            rewrites = local;
                            result
                        }
                        Err(Error::Unsupported(_)) => c
                            .replace_bottom_up_pure(&self.best, &mut |e| {
                                Ok(self.checked_edge(&c, e).map(|edge| edge.value))
                            })?,
                        Err(error) => return Err(error),
                    }
                } else {
                    c.replace_bottom_up_pure(&self.best, &mut |e| {
                        Ok(self.checked_edge(&c, e).map(|edge| edge.value))
                    })?
                };
                (Some(next), Phase::Legacy(0, 0))
            }
            Phase::Legacy(index, algorithm) => {
                let (kind, _) = self.kinds[index];
                let methods = if let Some(ref method) = self.kinds[index].1 {
                    std::slice::from_ref(method)
                } else {
                    kind.methods()
                };
                let Some(&method) = methods.get(algorithm) else {
                    return Err(Error::Runtime("rule pack has no algorithms".into()));
                };
                // Each alternative sees the same input to this pack. Keep
                // the smallest result seen so far, including mid-pack stops.
                if algorithm == 0 && methods.len() > 1 {
                    self.pack_source = Some(self.best.clone());
                }
                let input = self.pack_source.as_ref().unwrap_or(&self.best);
                if OBSERVED {
                    // The selected engine name is defined by this pack.
                    public_method = method_name(kind, method);
                    rule = "simplify.algorithm";
                    origin = Some(input.clone());
                }
                // Bound each pack invocation independently of the total
                // budget so a timed report can replay the same prefix with
                // exactly its completed work units.
                const PASS_CHECKPOINTS: usize = 4_096;
                let attempt = || {
                    bela_core::interrupt::with_work_limit(PASS_CHECKPOINTS, || {
                        legacy(&c, input, kind, Some(method))
                    })
                };
                let (proposal, exhausted) = if let Some(deadline) = deadline {
                    bela_core::interrupt::with_deadline(deadline, attempt)
                } else {
                    attempt()
                };
                let proposal = match proposal {
                    Err(err @ Error::Foreign(_)) => return Err(err),
                    _ if bela_core::interrupt::deadline_passed(deadline) => {
                        return Ok(Step::Stopped);
                    }
                    _ if exhausted => None,
                    result => result.ok().flatten(),
                };
                pack_input = Some(input.clone());
                let phase = if algorithm + 1 < methods.len() {
                    Phase::Legacy(index, algorithm + 1)
                } else {
                    self.pack_source = None;
                    Phase::Legacy(index + 1, 0)
                };
                (proposal, phase)
            }
            Phase::Custom(index) => {
                if OBSERVED {
                    public_method = custom.name(index);
                    rule = "simplify.custom";
                }
                (custom.propose(index, &self.best)?, Phase::Custom(index + 1))
            }
            Phase::Search => {
                if OBSERVED {
                    public_method = "search";
                    rule = "simplify.search";
                }
                let outcome = crate::search_with_packs(
                    &self.source,
                    &self.best,
                    &[],
                    crate::Options::default().nodes,
                    deadline,
                    |rule| self.admits(rule),
                );
                if outcome.stop == crate::Stop::Timeout {
                    return Ok(Step::Stopped);
                }
                (Some(outcome.value), Phase::Done)
            }
        };
        self.phase = next_phase;
        self.work_done += 1;
        let comparison = proposal.as_ref().map(|p| size(p).cmp(&size(&self.best)));
        // A custom candidate of equal cost is kept too (never larger); only
        // a strictly smaller one starts another round, so runs terminate.
        let accepted = comparison == Some(std::cmp::Ordering::Less)
            || (comparison == Some(std::cmp::Ordering::Equal)
                && (self.phase == Phase::Done || matches!(self.phase, Phase::Custom(_)))
                && proposal.as_ref().is_some_and(|p| *p != self.best));
        // The SymPy-ported packs return results without a proof (T0450 F3:
        // sqrtdenest once changed a value). Reject a candidate the cheap
        // certified point check refutes; an unrefuted one keeps the evidence
        // it has today, since passing the check proves nothing.
        let accepted = accepted
            && !pack_input
                .as_ref()
                .zip(proposal.as_ref())
                .is_some_and(|(input, p)| refutes_simplification(input, p));
        if OBSERVED {
            let size_after =
                usize::try_from(proposal.as_ref().map_or_else(|| size(&self.best), size))
                    .unwrap_or(usize::MAX);
            let elapsed = now.elapsed();
            let decision = if accepted {
                let after = proposal.as_ref().expect("accepted proposal").clone();
                if rewrites.is_empty() {
                    // Opaque algorithms and search produce a verified candidate
                    // as a whole. Keep the actual algorithm input where it
                    // differs from the incumbent (siblings of one pack).
                    let bindings = origin
                        .take()
                        .map(|e| vec![("input", e)])
                        .unwrap_or_default();
                    rewrites.push(Rewrite {
                        rule,
                        position: Box::new([]),
                        bindings: bindings.into_boxed_slice(),
                        before: self.best.clone(),
                        after: after.clone(),
                        conditions: Box::new([]),
                    });
                }
                let evidence =
                    check.then(|| Evidence::check(Claim::Simplification, &self.best, &after));
                Decision::Accepted {
                    after,
                    size_after,
                    rewrites: rewrites.into_boxed_slice(),
                    evidence,
                }
            } else {
                Decision::Rejected { size_after }
            };
            if let Some(recorder) = recorder {
                recorder.record(public_method, rule, elapsed, Box::new([]), decision);
            }
        }
        if accepted {
            self.best = proposal.expect("accepted proposal");
            if comparison == Some(std::cmp::Ordering::Less) {
                self.changed = true;
                return Ok(Step::Smaller);
            }
        }
        Ok(Step::NoChange)
    }
}

// The trigonometric square rule binds one shared angle. Other checked
// rules retain the matched subtree for independent matcher replay.
fn checked_bindings(e: &Expr, rule: &str) -> Box<[(&'static str, Expr)]> {
    if rule == "trans.pythagorean" {
        for term in e.args() {
            if let Node::Pow([base, _]) = term.node()
                && let Node::Func(Func::Sin | Func::Cos, args) = base.node()
                && let [x] = &**args
            {
                return Box::new([("angle", x.clone())]);
            }
        }
    }
    Box::new([("expression", e.clone())])
}

pub fn simplify_report(
    source: Expr,
    kinds: Vec<Pack>,
    method_name: fn(Kind, &str) -> &'static str,
    strategy: Strategy,
    work_limit: Option<u64>,
    time_limit: Option<Duration>,
    check: bool,
    custom: &mut dyn CustomMethods,
) -> Result<Report<Evidence>> {
    let size = usize::try_from(measure(&source.context(), &source)).unwrap_or(usize::MAX);
    let mut recorder = Some(Recorder::new(source.clone(), size));
    let mut run = Run::new(source.clone(), kinds, strategy)?;
    let deadline = deadline(time_limit)?;
    while run.step_inner::<true>(
        work_limit.unwrap_or(u64::MAX),
        deadline,
        &mut recorder,
        method_name,
        check,
        custom,
    )? != Step::Stopped
    {}
    let evidence = check.then(|| Evidence::check(Claim::Simplification, &source, &run.best));
    let mut report = recorder.expect("observed run").finish(evidence);
    report.work_done = Some(run.work_done);
    Ok(report)
}

fn deadline(time_limit: Option<Duration>) -> Result<Option<Instant>> {
    time_limit
        .map(|time| {
            Instant::now()
                .checked_add(time)
                .ok_or_else(|| Error::InvalidArgument("time_limit is too large".into()))
        })
        .transpose()
}

struct Fixed {
    expression: WeakExpr,
    kinds: Vec<Pack>,
    setting: Setting,
}

/// Mark live finished expressions for unrestricted passes. A mark must not
/// prolong an expression's lifetime or keep its native names reserved.
/// Budgeted and timed calls ignore marks so replay is independent of prior calls.
static FIXED: Mutex<VecDeque<Fixed>> = Mutex::new(VecDeque::new());

pub struct Outcome {
    pub expression: Expr,
    pub work_done: u64,
}

pub fn simplify(
    source: Expr,
    kinds: Vec<Pack>,
    strategy: Strategy,
    work_limit: Option<u64>,
    time_limit: Option<Duration>,
    custom: &mut dyn CustomMethods,
) -> Result<Outcome> {
    let mut run = Run::new(source, kinds, strategy)?;
    let can_mark = strategy == Strategy::Passes && !run.source.needs_host() && custom.count() == 0;
    let consult_marks = can_mark && work_limit.is_none() && time_limit.is_none();
    let setting = Setting::of(&run.source.context());
    if consult_marks
        && FIXED
            .lock()
            .expect("simplify marks poisoned")
            .iter()
            .any(|mark| {
                mark.setting == setting
                    && mark.kinds == run.kinds
                    && mark.expression.upgrade().is_some_and(|e| e == run.source)
            })
    {
        return Ok(Outcome {
            expression: run.source,
            work_done: 0,
        });
    }
    let deadline = deadline(time_limit)?;
    // A run that something cut short (an outer work budget, an interrupt)
    // is not a fixed point for unrestricted calls.
    let stamp = bela_core::build::func::eval_stamp();
    while run.step_inner::<false>(
        work_limit.unwrap_or(u64::MAX),
        deadline,
        &mut None,
        |_, _| "",
        false,
        custom,
    )? != Step::Stopped
    {}
    if can_mark
        && run.phase == Phase::Done
        && stamp.is_some()
        && bela_core::build::func::eval_stamp() == stamp
    {
        let mut fixed = FIXED.lock().expect("simplify marks poisoned");
        if fixed.len() >= 128 {
            fixed.pop_front();
        }
        fixed.push_back(Fixed {
            expression: run.best.downgrade(),
            kinds: run.kinds,
            setting,
        });
    }
    Ok(Outcome {
        expression: run.best,
        work_done: run.work_done,
    })
}
